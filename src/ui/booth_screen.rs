//! The guest screen: what the booth shows and does while guests use it.

use std::time::Instant;

use chrono::Local;
use eframe::egui::{self, Color32, Painter, Rect, pos2, vec2};
use image::RgbImage;

use super::{
    CameraHandle, ERROR_RED, EventText, LONG_TOAST, PHOTO_QUALITY, Phase, PhotoboothApp, Picture,
    Report, SOFT_WHITE, Session, centered_text, compose_print, cover_crop, fit_rect, label,
    send_to_printer, set_picture, shown_status, storage,
};
use crate::camera::CameraStatus;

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
                "Could not take the photo: the camera has no picture",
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
        }
        set_picture(&mut self.captured, ctx, "captured", &frame.image);
        let Some(session) = self.session.as_mut() else {
            return;
        };
        session.shots.push(frame.image.clone());
        let (dir, name, photo) = (
            self.output_dir.clone(),
            format!("{}_{shot}", session.base),
            frame.image,
        );
        let last_shot = shot >= self.booth.shots();
        let print_job =
            last_shot.then(|| (session.id, session.base.clone(), session.shots.clone()));
        self.spawn_job(ctx, "save photo", move |report| {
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
        if let Some((session, base, shots)) = print_job {
            let layout = self.layout.clone();
            let prints_dir = self.output_dir.join("prints");
            let command = self.config.print_command.clone();
            self.spawn_job(ctx, "print", move |report| {
                let photos: Vec<RgbImage> =
                    shots.iter().map(|shot| RgbImage::clone(shot)).collect();
                let print = compose_print(&layout, &photos, &EventText::default());
                let saved = storage::save_print(&prints_dir, &format!("{base}_print"), &print);
                let file_name = saved
                    .as_ref()
                    .ok()
                    .and_then(|path| path.file_name())
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                match &saved {
                    Ok(path) => log::info!("Saved {}", path.display()),
                    Err(e) => log::error!("{e:#}"),
                }
                report(Report::PrintReady {
                    session,
                    print,
                    saved: saved
                        .as_ref()
                        .map(|_| file_name.clone())
                        .map_err(|e| format!("{e:#}")),
                });
                if let Ok(path) = saved
                    && !command.is_empty()
                {
                    let result = send_to_printer(&command, &path).map_err(|e| format!("{e:#}"));
                    report(Report::Printed { file_name, result });
                }
            });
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
                centered_text(
                    painter,
                    pos2(x, band.top() + 0.13 * h),
                    format!("Photos are saved in: {}", self.output_dir.display()),
                    0.022 * h,
                    SOFT_WHITE,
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
            Phase::Processing { .. } => {
                let area = Rect::from_min_max(
                    pos2(screen.left(), content_top),
                    pos2(screen.right(), band.top()),
                )
                .shrink(0.02 * h);
                match &self.print {
                    Some(print) => {
                        let rect = fit_rect(vec2(print.width as f32, print.height as f32), area);
                        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                        painter.image(print.texture.id(), rect, uv, Color32::WHITE);
                    }
                    None => self.paint_photo(painter, self.captured.as_ref(), area, false),
                }
            }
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

    /// A camera picture cropped to the shape of the print's photo spots.
    fn paint_photo(&self, painter: &Painter, picture: Option<&Picture>, area: Rect, mirror: bool) {
        let Some(picture) = picture else {
            return;
        };
        let (spot_width, spot_height) = self.layout.photo_shape();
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
            &format!("Photo {shot} of {}", self.booth.shots()),
            0.05 * h,
            Color32::WHITE,
            Color32::from_black_alpha(150),
            screen.width(),
        );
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
        "a photo".to_string()
    } else {
        format!("{shots} photos")
    };
    format!("Press the button or tap the screen to take {what}")
}

fn paint_camera_status(painter: &Painter, screen: Rect, status: &CameraStatus) {
    let (w, h) = (screen.width(), screen.height());
    let at = |share: f32| pos2(screen.center().x, screen.top() + share * h);
    match status {
        CameraStatus::Failed { reason } => {
            centered_text(
                painter,
                at(0.30),
                "The camera is not working",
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
                "Is it plugged in? Close other apps that use the camera (Zoom, Teams, OBS...). Press C to try the next camera.",
                0.03 * h,
                Color32::WHITE,
                0.9 * w,
            );
            centered_text(
                painter,
                at(0.65),
                "Trying again every few seconds. Press the button to try now.",
                0.03 * h,
                Color32::WHITE,
                0.9 * w,
            );
        }
        _ => {
            centered_text(
                painter,
                screen.center(),
                "Starting camera...",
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
    fn idle_prompt_counts_the_photos() {
        assert_eq!(
            idle_prompt(3),
            "Press the button or tap the screen to take 3 photos"
        );
        assert_eq!(
            idle_prompt(1),
            "Press the button or tap the screen to take a photo"
        );
    }
}
