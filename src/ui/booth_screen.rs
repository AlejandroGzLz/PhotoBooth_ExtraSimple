//! The guest screen: what the booth shows and does while guests use it.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Vec2, epaint::Shadow, pos2, text::LayoutJob, vec2,
};
use image::RgbImage;

use super::backdrop::{Confetti, Fireworks, curtain_fabric, curtain_trim, ground};
use super::{
    CameraHandle, ERROR_RED, LONG_TOAST, PHOTO_QUALITY, Phase, PhotoboothApp, Picture,
    PrintProgress, PrintTarget, Report, SOFT_WHITE, Session, compose_print, cover_crop, fit_rect,
    label_box, print_error_message, print_target, send_print, set_picture, shown_status, storage,
    texture_image,
};
use crate::camera::CameraStatus;
use crate::event::Background;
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
        self.paint_scenery(painter, screen);
        let (h, s) = (screen.height(), design_scale(screen));
        let layout = booth_layout(screen, self.setup.layout.photo_shape());
        let banners = self.layout_banners(painter, screen);
        let phase = self.booth.phase();
        let camera_ready = matches!(status, CameraStatus::Running { .. }) && self.preview.is_some();
        let (live, mirror) = (self.preview.as_ref(), self.config.mirror_preview);
        match phase {
            Phase::Idle | Phase::Countdown { .. } if !camera_ready => {
                let shown = shown_status(status.clone(), &self.previous_failure);
                paint_camera_status(painter, screen, &shown);
            }
            Phase::Idle => {
                self.paint_frame(painter, layout.frame, live, mirror, s);
                let prompt = idle_prompt(self.booth.shots());
                paint_caption(painter, layout.caption, 0.0, prompt, 34.0 * s, s);
            }
            Phase::Countdown { shot, .. } => {
                self.paint_frame(painter, layout.frame, live, mirror, s);
                let number = self.booth.countdown_number(now);
                if let (Some(number), Some(left)) = (number, self.booth.countdown_left(now)) {
                    paint_dial(painter, layout.dial, number, ring_left(left), s);
                }
                self.paint_shot_number(painter, layout.caption, shot, s);
            }
            Phase::Captured { shot, .. } => {
                self.paint_frame(painter, layout.frame, self.captured.as_ref(), false, s);
                let alpha = (self.booth.flash_alpha(now) * 255.0).round() as u8;
                if alpha > 0 {
                    painter.rect_filled(screen, 0.0, Color32::from_white_alpha(alpha));
                }
                self.paint_shot_number(painter, layout.caption, shot, s);
            }
            Phase::Processing { .. } => self.paint_processing(painter, screen, now),
        }
        if let Some(toast) = self.toast.as_ref().filter(|toast| now < toast.until) {
            let fill = if toast.error {
                ERROR_RED
            } else {
                Color32::from_black_alpha(200)
            };
            let center = pos2(screen.center().x, screen.bottom() - 0.23 * h);
            let (pos, galley) = label_box(
                painter,
                center,
                &toast.text,
                0.03 * h,
                IVORY,
                fill,
                0.9 * screen.width(),
            );
            paint_shadowed(painter, pos, galley, IVORY, s);
        }
        for (rect, galley, fill, color) in banners {
            painter.rect_filled(rect, 0.0, fill);
            let pos = pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.top() + (rect.height() - galley.size().y) / 2.0,
            );
            paint_shadowed(painter, pos, galley, color, s);
        }
    }

    /// Gets the background ready for this frame: the ground's texture, a job
    /// that draws the curtain's fabric for the screen's size, or the confetti
    /// and fireworks moved on by the time since the last frame.
    pub(super) fn update_scenery(&mut self, ctx: &egui::Context, screen: Rect, now: Instant) {
        let background = self.setup.background;
        let festejo = matches!(self.booth.phase(), Phase::Processing { .. });
        let scenery = &mut self.scenery;
        if scenery
            .ground
            .as_ref()
            .is_none_or(|(made_for, _)| *made_for != background)
        {
            let texture = ctx.load_texture("ground", ground(background), TextureOptions::LINEAR);
            scenery.ground = Some((background, texture));
        }
        let dt = scenery.last_step.map_or(0.0, |last| {
            now.saturating_duration_since(last)
                .min(MAX_STEP)
                .as_secs_f32()
        });
        scenery.last_step = Some(now);
        // Stepped at the screen's size in points, which stays the same from
        // frame to frame: the fireworks make their stars again whenever the
        // size changes.
        match background {
            Background::RedCurtain => self.request_curtain(ctx, screen),
            Background::Confetti => {
                scenery.confetti.step(dt, screen.size(), festejo);
                ctx.request_repaint();
            }
            Background::Fireworks => {
                scenery.fireworks.step(dt, screen.size(), festejo);
                ctx.request_repaint();
            }
        }
    }

    /// Starts a job that draws the curtain's fabric, closed and open, at the
    /// screen's size in pixels, unless it is drawn or being drawn.
    fn request_curtain(&mut self, ctx: &egui::Context, screen: Rect) {
        let pixels = (screen.size() * ctx.pixels_per_point()).round();
        if pixels.x < 2.0 || pixels.y < 2.0 {
            return;
        }
        let size = [pixels.x as u32, pixels.y as u32];
        if !self.scenery.curtain.needs_job(size) {
            return;
        }
        let max_side = ctx.input(|i| i.max_texture_side);
        let spawned = self.spawn_job(ctx, "draw curtain", move |report| {
            let started = Instant::now();
            let [width, height] = size;
            let fabric = [0.0, 1.0]
                .map(|open| texture_image(&curtain_fabric(width, height, open), max_side));
            log::info!(
                "Drew the curtain at {width} x {height} in {:.1} s",
                started.elapsed().as_secs_f32()
            );
            report(Report::CurtainDrawn { size, fabric });
        });
        if spawned.is_err() {
            // Only a computer out of resources fails to start a thread. The
            // cache keeps waiting for this job, so no job is tried again on
            // every frame and the plain ground stays.
            log::warn!("The curtain stays plain");
        }
    }

    /// A curtain job ended: its fabric is kept if the screen still has the
    /// size it was drawn for.
    pub(super) fn curtain_drawn(
        &mut self,
        ctx: &egui::Context,
        size: [u32; 2],
        fabric: [ColorImage; 2],
    ) {
        if !self.scenery.curtain.finished(size) {
            log::info!("Dropped a curtain drawn for an earlier window size");
            return;
        }
        let [closed, open] = fabric;
        self.scenery.fabric = Some([
            ctx.load_texture("curtain closed", closed, TextureOptions::LINEAR),
            ctx.load_texture("curtain open", open, TextureOptions::LINEAR),
        ]);
    }

    /// The background over the whole screen: the curtain's fabric and its
    /// trim (the plain ground until the fabric is drawn), open during
    /// "Procesando…"; or the ground under the confetti or the fireworks.
    fn paint_scenery(&self, painter: &Painter, screen: Rect) {
        let scenery = &self.scenery;
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let open = matches!(self.booth.phase(), Phase::Processing { .. });
        let background = self.setup.background;
        if background == Background::RedCurtain
            && scenery.curtain.ready()
            && let Some([closed_fabric, open_fabric]) = &scenery.fabric
        {
            let fabric = if open { open_fabric } else { closed_fabric };
            painter.image(fabric.id(), screen, whole, Color32::WHITE);
            painter.extend(curtain_trim(screen, if open { 1.0 } else { 0.0 }));
            return;
        }
        if let Some((_, ground)) = &scenery.ground {
            painter.image(ground.id(), screen, whole, Color32::WHITE);
        }
        match background {
            Background::RedCurtain => {}
            Background::Confetti => painter.extend(scenery.confetti.shapes(screen.min)),
            Background::Fireworks => painter.extend(scenery.fireworks.shapes(screen.min)),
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

    /// The camera's frame: its shadow, `picture` in it cropped to the shape
    /// of the print's photo spots (flipped left to right with `mirror`), and
    /// its gold border.
    fn paint_frame(
        &self,
        painter: &Painter,
        frame: Rect,
        picture: Option<&Picture>,
        mirror: bool,
        s: f32,
    ) {
        let shadow = Shadow {
            offset: [0, (18.0 * s) as i8],
            blur: (50.0 * s) as u8,
            spread: 0,
            color: Color32::from_black_alpha(166),
        };
        painter.add(shadow.as_shape(frame, 0.0));
        if let Some(picture) = picture {
            let (spot_width, spot_height) = self.setup.layout.photo_shape();
            let crop = cover_crop(picture.width, picture.height, spot_width, spot_height);
            let uv = crop_uv(crop, picture.width, picture.height, mirror);
            painter.image(picture.texture.id(), frame, uv, Color32::WHITE);
        }
        painter.rect_stroke(frame, 0.0, Stroke::new(3.0 * s, GOLD), StrokeKind::Inside);
    }

    /// "Foto 1 de 3" under the frame.
    fn paint_shot_number(&self, painter: &Painter, caption: Rect, shot: u32, s: f32) {
        let text = format!("Foto {shot} de {}", self.booth.shots());
        paint_caption(painter, caption, 12.0 * s, text, 38.0 * s, s);
    }
}

/// What the booth screen keeps for its background between frames. The
/// background itself is chosen for the event ([`super::EventSetup`]).
pub struct Scenery {
    curtain: CurtainCache,
    /// The curtain's fabric, closed and open, drawn for the size `curtain`
    /// remembers as made.
    fabric: Option<[TextureHandle; 2]>,
    /// The plain ground of a background, stretched over the screen.
    ground: Option<(Background, TextureHandle)>,
    confetti: Confetti,
    fireworks: Fireworks,
    /// When the last frame was painted, to move the confetti and fireworks
    /// on by the time since.
    last_step: Option<Instant>,
}

impl Scenery {
    pub fn new() -> Scenery {
        // Fixed seeds: the motion need not differ from one run to the next.
        Scenery {
            curtain: CurtainCache::default(),
            fabric: None,
            ground: None,
            confetti: Confetti::new(1),
            fireworks: Fireworks::new(1),
            last_step: None,
        }
    }
}

/// Confetti and fireworks move on by the time since the last frame, but by
/// no more than this after a pause.
const MAX_STEP: Duration = Duration::from_millis(50);

/// Which curtain the screen wants and which is made, so that the slow fabric
/// is drawn by one job at a time, once per screen size.
#[derive(Default)]
pub struct CurtainCache {
    /// The size in pixels the screen last asked for.
    wanted: Option<[u32; 2]>,
    /// The size the fabric at hand was drawn for.
    made: Option<[u32; 2]>,
    running: bool,
}

impl CurtainCache {
    /// Remembers `size` as the one wanted. True, and a job counts as running,
    /// when no job runs and the curtain for `size` is not made yet.
    pub fn needs_job(&mut self, size: [u32; 2]) -> bool {
        self.wanted = Some(size);
        if self.running || self.made == Some(size) {
            return false;
        }
        self.running = true;
        true
    }

    /// The job ended with a curtain drawn for `size`: true to keep it, as it
    /// is the size wanted; false to drop one drawn for an old size.
    pub fn finished(&mut self, size: [u32; 2]) -> bool {
        self.running = false;
        let keep = self.wanted == Some(size);
        if keep {
            self.made = Some(size);
        }
        keep
    }

    /// Whether the curtain for the wanted size is made.
    pub fn ready(&self) -> bool {
        self.made.is_some() && self.made == self.wanted
    }
}

/// Where the start and the countdown put things.
pub struct BoothLayout {
    /// The camera's gold frame, in the shape of the print's photos.
    pub frame: Rect,
    /// The prompt, or "Foto 1 de 3", under the frame.
    pub caption: Rect,
    /// The countdown's dark circle, over the frame.
    pub dial: Rect,
}

/// `Telon-Inicio.dc.html` and `Telon-Cuenta.dc.html`, whose places the three
/// backgrounds share: the frame is `photo_shape` fitted and centered in
/// (405, 128, 470 x 470) of the design, the caption is (330, 612, 620 x 78)
/// and the dial is 300 x 300, centered on the frame.
pub fn booth_layout(screen: Rect, photo_shape: (u32, u32)) -> BoothLayout {
    let design = |x: f32, y: f32, w: f32, h: f32| {
        from_design(screen, Rect::from_min_size(pos2(x, y), vec2(w, h)))
    };
    let (width, height) = photo_shape;
    let frame = fit_rect(
        vec2(width as f32, height as f32),
        design(405.0, 128.0, 470.0, 470.0),
    );
    BoothLayout {
        frame,
        caption: design(330.0, 612.0, 620.0, 78.0),
        dial: Rect::from_center_size(frame.center(), Vec2::splat(300.0 * design_scale(screen))),
    }
}

/// The part of the countdown's ring still shown with `left` of the countdown
/// to go: full when a number appears, empty when its second ends. Counted in
/// whole milliseconds, as the number is.
pub fn ring_left(left: Duration) -> f32 {
    match left.as_millis() {
        0 => 0.0,
        millis => ((millis - 1) % 1000 + 1) as f32 / 1000.0,
    }
}

/// The countdown's dial in `dial`: a dark circle, the ring's track, from the
/// top and clockwise the `ring` part of the ring still shown, with round
/// ends, and the number.
fn paint_dial(painter: &Painter, dial: Rect, number: u64, ring: f32, s: f32) {
    let center = dial.center();
    painter.circle_filled(center, dial.width() / 2.0, DIAL);
    let radius = dial.width() / 2.0 * 141.0 / 150.0;
    let width = 6.0 * s;
    painter.circle_stroke(center, radius, Stroke::new(width, RING_TRACK));
    if ring > 0.0 {
        // A point every 3 degrees at most.
        let steps = (ring * 120.0).ceil() as usize;
        let arc: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let angle = TAU * ring * i as f32 / steps as f32 - FRAC_PI_2;
                center + radius * vec2(angle.cos(), angle.sin())
            })
            .collect();
        for end in [arc[0], arc[steps]] {
            painter.circle_filled(end, width / 2.0, RING);
        }
        painter.add(Shape::line(arc, Stroke::new(width, RING)));
    }
    // No shadow under the number, as in the mockup.
    let galley = painter.layout_no_wrap(number.to_string(), super::font(230.0 * s), NUMBER);
    let pos = center - vec2(0.0, 13.0 * s) - galley.size() / 2.0;
    painter.galley(pos, galley, NUMBER);
}

/// Paints `text` in ivory with the booth's text shadow, its lines wrapped
/// at the caption's width and centered in it, starting `down` below its top.
fn paint_caption(painter: &Painter, caption: Rect, down: f32, text: String, size: f32, s: f32) {
    let mut job = LayoutJob::simple(text, super::font(size), IVORY, caption.width());
    job.halign = Align::Center;
    let galley = painter.layout_job(job);
    // A centered galley has its origin in the middle of its lines.
    let pos = pos2(caption.center().x, caption.top() + down);
    paint_shadowed(painter, pos, galley, IVORY, s);
}

const IVORY: Color32 = Color32::from_rgb(0xF7, 0xEE, 0xDC);
const GOLD: Color32 = Color32::from_rgb(0xC7, 0xA3, 0x4F);
/// A red that reads on the dark backgrounds.
const ERROR_TEXT: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x80);
/// The countdown's circle: rgba(26, 4, 8, 0.58).
const DIAL: Color32 = Color32::from_rgba_unmultiplied_const(26, 4, 8, 148);
/// The countdown ring's track: the gold at 28 %.
const RING_TRACK: Color32 = Color32::from_rgba_unmultiplied_const(0xC7, 0xA3, 0x4F, 71);
const RING: Color32 = Color32::from_rgb(0xE3, 0xC5, 0x74);
const NUMBER: Color32 = Color32::from_rgb(0xF0, 0xD7, 0x8E);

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
    let (w, h, s) = (screen.width(), screen.height(), design_scale(screen));
    // Paints `text` wrapped at 90 % of the width, centered on `share` of the
    // screen's height, with the booth's text shadow.
    let paint = |share: f32, text: &str, size: f32, color: Color32| {
        let galley = painter.layout(text.to_owned(), super::font(size), color, 0.9 * w);
        let center = pos2(screen.center().x, screen.top() + share * h);
        paint_shadowed(painter, center - galley.size() / 2.0, galley, color, s);
    };
    match status {
        CameraStatus::Failed { reason } => {
            paint(0.30, "La cámara no funciona", 0.07 * h, IVORY);
            paint(0.40, reason, 0.03 * h, SOFT_WHITE);
            paint(
                0.55,
                "¿Está conectada? Cierra otras aplicaciones que usen la cámara (Zoom, Teams, OBS…). Presiona C para probar la siguiente cámara.",
                0.03 * h,
                IVORY,
            );
            paint(
                0.65,
                "Se vuelve a intentar cada pocos segundos. Presiona el botón para intentarlo ahora.",
                0.03 * h,
                IVORY,
            );
        }
        _ => paint(0.5, "Iniciando la cámara…", 0.05 * h, IVORY),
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
    fn the_ring_empties_during_each_second() {
        let ms = Duration::from_millis;
        assert_eq!(
            [
                ring_left(ms(5000)),
                ring_left(ms(4500)),
                ring_left(ms(4000)),
                ring_left(ms(250)),
                ring_left(ms(0))
            ],
            [1.0, 0.5, 1.0, 0.25, 0.0]
        );
    }

    #[test]
    fn the_booth_follows_the_mockup_on_a_1280_by_720_screen() {
        let l = booth_layout(rect(0.0, 0.0, 1280.0, 720.0), (1080, 1080));
        assert_close(l.frame, rect(405.0, 128.0, 470.0, 470.0));
        assert_close(l.caption, rect(330.0, 612.0, 620.0, 78.0));
        assert_close(l.dial, rect(490.0, 213.0, 300.0, 300.0));
    }

    #[test]
    fn the_booth_scales_and_centers_on_other_screens() {
        assert_close(
            booth_layout(rect(0.0, 0.0, 1920.0, 1080.0), (1080, 1080)).frame,
            rect(607.5, 192.0, 705.0, 705.0),
        );
        assert_close(
            booth_layout(rect(0.0, 0.0, 1024.0, 768.0), (1080, 1080)).frame,
            rect(324.0, 198.4, 376.0, 376.0),
        );
        let wide_photo = booth_layout(rect(0.0, 0.0, 1280.0, 720.0), (400, 300));
        assert_close(wide_photo.frame, rect(405.0, 186.75, 470.0, 352.5));
        assert_close(wide_photo.dial, rect(490.0, 213.0, 300.0, 300.0));
    }

    #[test]
    fn the_curtain_texture_is_made_once_per_size() {
        let mut cache = CurtainCache::default();
        assert!(cache.needs_job([1920, 1080]));
        assert!(!cache.needs_job([1920, 1080])); // one job at a time
        assert!(!cache.needs_job([1280, 720])); // the window changed size while it runs
        assert!(!cache.finished([1920, 1080])); // a result for the old size is dropped
        assert!(!cache.ready());
        assert!(cache.needs_job([1280, 720]));
        assert!(cache.finished([1280, 720]));
        assert!(cache.ready());
        assert!(!cache.needs_job([1280, 720])); // made once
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
