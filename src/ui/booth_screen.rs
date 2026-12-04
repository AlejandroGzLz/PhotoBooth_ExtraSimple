//! The guest screen: what the booth shows and does while guests use it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use eframe::egui::{
    self, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, epaint::Shadow, pos2,
    vec2,
};
use image::RgbImage;

use super::{
    CameraHandle, ERROR_RED, LONG_TOAST, PHOTO_QUALITY, Phase, PhotoboothApp, Picture,
    PrintProgress, PrintTarget, Report, SOFT_WHITE, Session, centered_text, compose_print,
    cover_crop, fit_rect, label, print_error_message, print_target, send_print, set_picture,
    shown_status, storage,
};
use crate::camera::CameraStatus;
use crate::print::compose::crop_to_shape;
use crate::session::Action;
use crate::sound::Sound;

impl PhotoboothApp {
    pub(super) fn take_photo(
        &mut self,
        ctx: &egui::Context,
        shot: u32,
        status: &CameraStatus,
        now: Instant,
    ) {
        let frame = match status {
            CameraStatus::Running { .. } => {
                self.camera.as_ref().and_then(CameraHandle::latest_frame)
            }
            _ => None,
        };
        let Some(frame) = frame else {
            self.booth.reset();
            self.session = None;
            self.show_toast(
                "No se pudo tomar la foto: la cámara no tiene imagen",
                true,
                LONG_TOAST,
                now,
            );
            return;
        };
        if shot == 1 || self.session.is_none() {
            self.sessions_started += 1;
            self.session = Some(Session {
                id: self.sessions_started,
                base: storage::base_name(Local::now().naive_local()),
                shots: Vec::new(),
            });
            self.print = None;
            self.shot_pictures.clear();
            self.progress = Some(PrintProgress::new(self.sessions_started));
        }
        let square = Arc::new(crop_to_shape(&frame.image, self.setup.layout.photo_shape()));
        set_picture(&mut self.captured, ctx, "captured", &square);
        let mut shot_picture = None;
        set_picture(&mut shot_picture, ctx, "shot", &square);
        self.shot_pictures.extend(shot_picture);
        let Some(session) = self.session.as_mut() else {
            return;
        };
        session.shots.push(square.clone());
        let (dir, name, photo) = (
            storage::day_dir(&self.output_dir, self.setup.event_day),
            format!("{}_{shot}", session.base),
            square,
        );
        let last_shot = shot >= self.booth.shots();
        let print_job =
            last_shot.then(|| (session.id, session.base.clone(), session.shots.clone()));
        let spawned = self.spawn_job(ctx, "save photo", move |report| {
            match storage::save_jpeg(&dir, &name, &photo, PHOTO_QUALITY) {
                Ok(path) => {
                    log::info!("Saved {}", path.display());
                    report(Report::PhotoSaved);
                }
                Err(e) => {
                    log::error!("{e:#}");
                    report(Report::SaveFailed(format!("{e:#}")));
                }
            }
        });
        if let Err(e) = spawned {
            self.save_problem = Some(format!("no se pudo empezar a guardar ({e})"));
        }
        if let Some((session, base, shots)) = print_job {
            let setup = self.setup.clone();
            let prints_dir = storage::prints_dir(&self.output_dir, setup.event_day);
            let target = print_target(&self.config.print_command, setup.printer.as_deref());
            let spawned = self.spawn_job(ctx, "print", move |report| {
                let photos: Vec<RgbImage> =
                    shots.iter().map(|shot| RgbImage::clone(shot)).collect();
                let print = compose_print(&setup.layout, &photos, &setup.text);
                let saved = storage::save_print(&prints_dir, &format!("{base}_print"), &print);
                match &saved {
                    Ok(path) => log::info!("Saved {}", path.display()),
                    Err(e) => log::error!("{e:#}"),
                }
                let sending = saved.is_ok() && target != PrintTarget::Nowhere;
                report(Report::PrintReady {
                    session,
                    print: print.clone(),
                    saved: match &saved {
                        Ok(path) => Ok(path
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default()),
                        Err(e) => Err(format!("{e:#}")),
                    },
                    sending,
                });
                if let (true, Ok(path)) = (sending, &saved) {
                    let result = send_print(&target, path, &print).map_err(|e| {
                        let message = print_error_message(&target, &format!("{e:#}"), path);
                        log::error!("{message}");
                        message
                    });
                    report(Report::Printed { session, result });
                }
            });
            if let Err(e) = spawned {
                self.save_problem = Some(format!("no se pudo empezar a guardar ({e})"));
            }
        }
    }

    pub(super) fn paint_booth(
        &self,
        painter: &Painter,
        screen: Rect,
        status: &CameraStatus,
        now: Instant,
    ) {
        painter.rect_filled(screen, 0.0, Color32::BLACK);
        let h = screen.height();
        let band = Rect::from_min_max(pos2(screen.left(), screen.bottom() - 0.17 * h), screen.max);
        let banners = self.layout_banners(painter, screen);
        let content_top = banners
            .last()
            .map_or(screen.top(), |(rect, ..)| rect.bottom());
        let phase = self.booth.phase();
        let camera_ready = matches!(status, CameraStatus::Running { .. }) && self.preview.is_some();
        match phase {
            Phase::Idle | Phase::Countdown { .. } if !camera_ready => {
                let shown = shown_status(status.clone(), &self.previous_failure);
                paint_camera_status(painter, screen, &shown);
            }
            Phase::Idle => {
                self.paint_photo(
                    painter,
                    self.preview.as_ref(),
                    screen,
                    self.config.mirror_preview,
                );
                painter.rect_filled(band, 0.0, Color32::from_black_alpha(170));
                let x = band.center().x;
                centered_text(
                    painter,
                    pos2(x, band.top() + 0.065 * h),
                    idle_prompt(self.booth.shots()),
                    0.045 * h,
                    Color32::WHITE,
                    0.95 * screen.width(),
                );
            }
            Phase::Countdown { shot, .. } => {
                self.paint_photo(
                    painter,
                    self.preview.as_ref(),
                    screen,
                    self.config.mirror_preview,
                );
                if let Some(number) = self.booth.countdown_number(now) {
                    painter.circle_filled(
                        screen.center(),
                        0.22 * h,
                        Color32::from_black_alpha(140),
                    );
                    centered_text(
                        painter,
                        screen.center(),
                        number.to_string(),
                        0.32 * h,
                        Color32::WHITE,
                        screen.width(),
                    );
                }
                self.paint_shot_number(painter, screen, content_top, shot);
            }
            Phase::Captured { shot, .. } => {
                self.paint_photo(painter, self.captured.as_ref(), screen, false);
                let alpha = (self.booth.flash_alpha(now) * 255.0).round() as u8;
                if alpha > 0 {
                    painter.rect_filled(screen, 0.0, Color32::from_white_alpha(alpha));
                }
                self.paint_shot_number(painter, screen, content_top, shot);
            }
            Phase::Processing { .. } => self.paint_processing(painter, screen, now),
        }
        if let Some(toast) = self.toast.as_ref().filter(|toast| now < toast.until) {
            let fill = if toast.error {
                ERROR_RED
            } else {
                Color32::from_black_alpha(200)
            };
            label(
                painter,
                pos2(screen.center().x, band.top() - 0.06 * h),
                &toast.text,
                0.03 * h,
                Color32::WHITE,
                fill,
                0.9 * screen.width(),
            );
        }
        for (rect, galley, fill, color) in banners {
            painter.rect_filled(rect, 0.0, fill);
            let pos = pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.top() + (rect.height() - galley.size().y) / 2.0,
            );
            painter.galley(pos, galley, color);
        }
    }

    /// "Procesando…": the session's photos, the print, the time left and the
    /// state of the print.
    fn paint_processing(&self, painter: &Painter, screen: Rect, now: Instant) {
        let s = design_scale(screen);
        let print_shape = self
            .print
            .as_ref()
            .map_or((1200, 1800), |print| (print.width, print.height));
        let layout = processing_layout(
            screen,
            self.setup.layout.photo_shape(),
            print_shape,
            self.shot_pictures.len().max(self.booth.shots() as usize),
        );
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let black = Color32::from_black_alpha(153);
        let text = |rect: Rect, text: &str, size: f32, color: Color32| {
            let galley = painter.layout_no_wrap(text.to_owned(), super::font(size), color);
            let pos = rect.center() - galley.size() / 2.0;
            paint_shadowed(painter, pos, galley, color, s);
        };
        text(layout.title, "Procesando…", 46.0 * s, IVORY);
        for (rect, picture) in layout.photos.iter().zip(&self.shot_pictures) {
            let shadow = Shadow {
                offset: [0, (12.0 * s) as i8],
                blur: (30.0 * s) as u8,
                spread: 0,
                color: black,
            };
            painter.add(shadow.as_shape(*rect, 0.0));
            painter.image(picture.texture.id(), *rect, uv, Color32::WHITE);
            painter.rect_stroke(*rect, 0.0, Stroke::new(2.0 * s, GOLD), StrokeKind::Inside);
        }
        match &self.print {
            Some(print) => {
                let shadow = Shadow {
                    offset: [0, (16.0 * s) as i8],
                    blur: (40.0 * s) as u8,
                    spread: 0,
                    color: black,
                };
                painter.add(shadow.as_shape(layout.print, 0.0));
                painter.image(print.texture.id(), layout.print, uv, Color32::WHITE);
            }
            None => text(layout.print, "Preparando tu impresión…", 22.0 * s, IVORY),
        }
        let corners = CornerRadius::same((5.0 * s) as u8);
        painter.rect_filled(layout.bar, corners, IVORY.gamma_multiply(0.18));
        let left = self.booth.processing_left(now).unwrap_or(0.0);
        if left > 0.0 {
            let mut fill = layout.bar;
            fill.set_width(layout.bar.width() * left);
            painter.rect_filled(fill, corners, GOLD);
        }
        let status = self.progress.as_ref().and_then(PrintProgress::status_text);
        if let Some((message, is_error)) = status {
            let color = if is_error { ERROR_TEXT } else { IVORY };
            text(layout.status, &message, 32.0 * s, color);
        }
    }

    /// A camera picture cropped to the shape of the print's photo spots.
    fn paint_photo(&self, painter: &Painter, picture: Option<&Picture>, area: Rect, mirror: bool) {
        let Some(picture) = picture else {
            return;
        };
        let (spot_width, spot_height) = self.setup.layout.photo_shape();
        let crop = cover_crop(picture.width, picture.height, spot_width, spot_height);
        let rect = fit_rect(vec2(crop.2 as f32, crop.3 as f32), area);
        let uv = crop_uv(crop, picture.width, picture.height, mirror);
        painter.image(picture.texture.id(), rect, uv, Color32::WHITE);
    }

    fn paint_shot_number(&self, painter: &Painter, screen: Rect, top: f32, shot: u32) {
        let h = screen.height();
        label(
            painter,
            pos2(screen.center().x, top + 0.06 * h),
            &format!("Foto {shot} de {}", self.booth.shots()),
            0.05 * h,
            Color32::WHITE,
            Color32::from_black_alpha(150),
            screen.width(),
        );
    }
}

const IVORY: Color32 = Color32::from_rgb(0xF7, 0xEE, 0xDC);
const GOLD: Color32 = Color32::from_rgb(0xC7, 0xA3, 0x4F);
/// A red that reads on the dark backgrounds.
const ERROR_TEXT: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x80);

/// The scale from the mockups' 1280 x 720 box to `screen`.
pub fn design_scale(screen: Rect) -> f32 {
    (screen.width() / 1280.0).min(screen.height() / 720.0)
}

/// A rect given in the mockups' 1280 x 720 box, scaled and placed inside that
/// box centered on the screen.
pub fn from_design(screen: Rect, design: Rect) -> Rect {
    let s = design_scale(screen);
    let origin = screen.center() - vec2(640.0, 360.0) * s;
    Rect::from_min_max(
        origin + design.min.to_vec2() * s,
        origin + design.max.to_vec2() * s,
    )
}

/// Where everything of the "Procesando…" screen goes.
pub struct ProcessingLayout {
    pub title: Rect,
    pub photos: Vec<Rect>,
    pub print: Rect,
    pub bar: Rect,
    pub status: Rect,
}

pub fn processing_layout(
    screen: Rect,
    photo_shape: (u32, u32),
    print_shape: (u32, u32),
    photos: usize,
) -> ProcessingLayout {
    let design = |x: f32, y: f32, w: f32, h: f32| {
        from_design(screen, Rect::from_min_size(pos2(x, y), vec2(w, h)))
    };
    let shape = |(w, h): (u32, u32)| vec2(w as f32, h as f32);
    let count = photos.max(1) as f32;
    let cell_width = (800.0 - 16.0 * (count - 1.0)) / count;
    let photos = (0..photos)
        .map(|i| {
            let x = 96.0 + i as f32 * (cell_width + 16.0);
            fit_rect(shape(photo_shape), design(x, 200.0, cell_width, 256.0))
        })
        .collect();
    ProcessingLayout {
        title: design(0.0, 128.0, 1280.0, 46.0),
        photos,
        print: fit_rect(shape(print_shape), design(928.0, 200.0, 256.0, 384.0)),
        bar: design(96.0, 486.0, 800.0, 10.0),
        status: design(96.0, 516.0, 800.0, 40.0),
    }
}

/// Paints a laid-out text with the booth's text shadow: black at 80 % just
/// below, then the text in `color`.
pub fn paint_shadowed(
    painter: &Painter,
    pos: Pos2,
    galley: Arc<egui::Galley>,
    color: Color32,
    s: f32,
) {
    painter.galley_with_override_text_color(
        pos + vec2(0.0, 2.0 * s),
        galley.clone(),
        Color32::from_black_alpha(204),
    );
    painter.galley_with_override_text_color(pos, galley, color);
}

/// How long the booth screen ignores presses after "Comenzar evento", so a
/// double click or a second Enter does not start a session.
pub const ENTRY_GRACE: Duration = Duration::from_secs(1);

/// Whether a press at `now` counts, the booth screen having shown at
/// `entered_at`.
pub fn booth_accepts_press(entered_at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(entered_at) >= ENTRY_GRACE
}

/// The sound that goes with an action of the session.
pub fn sound_for(action: Action) -> Sound {
    match action {
        Action::Number(_) => Sound::Beep,
        Action::TakePhoto { .. } => Sound::Shutter,
    }
}

/// Whether the button may start a session: only with a working camera that
/// has a picture to take.
pub fn trigger_allowed(status: &CameraStatus, has_frame: bool) -> bool {
    matches!(status, CameraStatus::Running { .. }) && has_frame
}

/// The `(x, y, width, height)` crop of a frame as texture coordinates, flipped
/// left to right when `mirror` is set.
pub fn crop_uv(
    crop: (u32, u32, u32, u32),
    frame_width: u32,
    frame_height: u32,
    mirror: bool,
) -> Rect {
    let (x, y, width, height) = crop;
    let (frame_width, frame_height) = (frame_width.max(1) as f32, frame_height.max(1) as f32);
    let (left, right) = (x as f32 / frame_width, (x + width) as f32 / frame_width);
    let (top, bottom) = (y as f32 / frame_height, (y + height) as f32 / frame_height);
    let (left, right) = if mirror { (right, left) } else { (left, right) };
    Rect::from_min_max(pos2(left, top), pos2(right, bottom))
}

/// The invitation shown while the booth waits.
pub fn idle_prompt(shots: u32) -> String {
    let what = if shots == 1 {
        "una foto".to_string()
    } else {
        format!("{shots} fotos")
    };
    format!("Presiona el botón o toca la pantalla para tomar {what}")
}

fn paint_camera_status(painter: &Painter, screen: Rect, status: &CameraStatus) {
    let (w, h) = (screen.width(), screen.height());
    let at = |share: f32| pos2(screen.center().x, screen.top() + share * h);
    match status {
        CameraStatus::Failed { reason } => {
            centered_text(
                painter,
                at(0.30),
                "La cámara no funciona",
                0.07 * h,
                Color32::WHITE,
                0.9 * w,
            );
            centered_text(
                painter,
                at(0.40),
                reason.as_str(),
                0.03 * h,
                SOFT_WHITE,
                0.9 * w,
            );
            centered_text(
                painter,
                at(0.55),
                "¿Está conectada? Cierra otras aplicaciones que usen la cámara (Zoom, Teams, OBS…). Presiona C para probar la siguiente cámara.",
                0.03 * h,
                Color32::WHITE,
                0.9 * w,
            );
            centered_text(
                painter,
                at(0.65),
                "Se vuelve a intentar cada pocos segundos. Presiona el botón para intentarlo ahora.",
                0.03 * h,
                Color32::WHITE,
                0.9 * w,
            );
        }
        _ => {
            centered_text(
                painter,
                screen.center(),
                "Iniciando la cámara…",
                0.05 * h,
                Color32::WHITE,
                0.9 * w,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Rect;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    fn assert_close(a: Rect, b: Rect) {
        assert!(
            (a.min - b.min).length() < 0.01 && (a.max - b.max).length() < 0.01,
            "{a:?} != {b:?}"
        );
    }

    #[test]
    fn processing_follows_the_mockup_on_a_1280_by_720_screen() {
        let l = processing_layout(rect(0.0, 0.0, 1280.0, 720.0), (1080, 1080), (1200, 1800), 3);
        assert_eq!(l.photos.len(), 3);
        for (photo, x) in l.photos.iter().zip([96.0, 368.0, 640.0]) {
            assert_close(*photo, rect(x, 200.0, 256.0, 256.0));
        }
        assert_close(l.title, rect(0.0, 128.0, 1280.0, 46.0));
        assert_close(l.print, rect(928.0, 200.0, 256.0, 384.0));
        assert_close(l.bar, rect(96.0, 486.0, 800.0, 10.0));
        assert_close(l.status, rect(96.0, 516.0, 800.0, 40.0));
    }

    #[test]
    fn processing_scales_and_centers_on_other_screens() {
        let wide = processing_layout(
            rect(0.0, 0.0, 1920.0, 1080.0),
            (1080, 1080),
            (1200, 1800),
            3,
        );
        assert_close(wide.print, rect(1392.0, 300.0, 384.0, 576.0));
        let square_ish = rect(0.0, 0.0, 1024.0, 768.0);
        let l = processing_layout(square_ish, (1080, 1080), (1200, 1800), 3);
        assert_close(l.photos[0], rect(76.8, 256.0, 204.8, 204.8));
        let mut all = l.photos.clone();
        all.extend([l.title, l.print, l.bar, l.status]);
        assert!(all.iter().all(|r| square_ish.contains_rect(*r)), "{all:?}");
    }

    #[test]
    fn other_photo_shapes_are_fitted_in_equal_cells() {
        let l = processing_layout(rect(0.0, 0.0, 1280.0, 720.0), (400, 300), (1200, 1800), 2);
        assert_close(l.photos[0], rect(121.333, 200.0, 341.333, 256.0));
        assert_close(l.photos[1], rect(529.333, 200.0, 341.333, 256.0));
    }

    #[test]
    fn numbers_beep_and_photos_click() {
        assert_eq!(sound_for(Action::Number(3)), Sound::Beep);
        assert_eq!(sound_for(Action::TakePhoto { shot: 1 }), Sound::Shutter);
    }

    #[test]
    fn trigger_needs_a_running_camera_with_a_picture() {
        let running = CameraStatus::Running {
            description: "cam".into(),
        };
        assert!(trigger_allowed(&running, true));
        assert!(!trigger_allowed(&running, false));
        assert!(!trigger_allowed(&CameraStatus::Starting, true));
        assert!(!trigger_allowed(
            &CameraStatus::Failed { reason: "x".into() },
            true
        ));
    }

    #[test]
    fn crop_uv_maps_and_mirrors() {
        let crop = (420, 0, 1080, 1080);
        let uv = crop_uv(crop, 1920, 1080, false);
        assert!((uv.min.x - 0.21875).abs() < 1e-6 && (uv.max.x - 0.78125).abs() < 1e-6);
        assert_eq!((uv.min.y, uv.max.y), (0.0, 1.0));
        let m = crop_uv(crop, 1920, 1080, true);
        assert_eq!((m.min.x, m.max.x), (uv.max.x, uv.min.x));
    }

    #[test]
    fn presses_right_after_starting_the_event_are_ignored() {
        let t0 = Instant::now();
        assert!(!booth_accepts_press(t0, t0 + Duration::from_millis(300)));
        assert!(booth_accepts_press(t0, t0 + ENTRY_GRACE));
    }

    #[test]
    fn idle_prompt_counts_the_photos() {
        assert_eq!(
            idle_prompt(3),
            "Presiona el botón o toca la pantalla para tomar 3 fotos"
        );
        assert_eq!(
            idle_prompt(1),
            "Presiona el botón o toca la pantalla para tomar una foto"
        );
    }
}
