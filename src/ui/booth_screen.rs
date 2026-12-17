//! The guest screen: what the booth shows and does while guests use it.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, Shape, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Vec2, epaint::Shadow, pos2, text::LayoutJob, vec2,
};
use image::RgbImage;

use super::backdrop::{Confetti, Fireworks, curtain_fabric, curtain_trim, ground};
use super::{
    CameraHandle, ERROR_RED, LONG_TOAST, PHOTO_QUALITY, Phase, PhotoboothApp, Picture,
    PrintProgress, PrintTarget, Report, SOFT_WHITE, Session, TRY_ANOTHER_CAMERA, compose_print,
    cover_crop, fit_rect, label_box, print_error_message, print_target, send_print, set_picture,
    shown_status, storage, texture_image,
};
use crate::camera::CameraStatus;
use crate::event::Background;
use crate::print::color::PrintColors;
use crate::print::compose::crop_to_shape;
use crate::print::margins::Margins;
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
            let (margins, colors) = match &target {
                PrintTarget::Printer(name) => (
                    Margins::uniform(self.printers.margin(name)),
                    self.printers.colors(name),
                ),
                _ => (Margins::default(), PrintColors::default()),
            };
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
                    if let PrintTarget::Printer(name) = &target {
                        log::info!("Printer {name:?}: colors {colors}");
                    }
                    let result =
                        send_print(&target, path, &print, &margins, &colors).map_err(|e| {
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

    /// The booth screen: the background; what the phase shows, or the
    /// camera's message and its button; the toast and the banners; then the
    /// ring of the corner `hold` and, over everything, the question.
    pub(super) fn paint_booth(
        &self,
        painter: &Painter,
        screen: Rect,
        status: &CameraStatus,
        hold: Hold,
        now: Instant,
    ) {
        self.paint_scenery(painter, screen);
        let (h, s) = (screen.height(), design_scale(screen));
        let layout = booth_layout(screen, self.setup.layout.photo_shape());
        let banners = self.layout_banners(painter, screen);
        let live = self.preview.as_ref();
        let mirror = self.config.mirror_preview;
        let live_mirror = mirrored(OnScreen::Live, mirror);
        let camera_button = self.booth_camera_button(screen, status);
        match (self.booth.phase(), self.camera_message(status)) {
            (_, Some(shown)) => paint_camera_status(painter, screen, &shown),
            (Phase::Idle, None) => {
                self.paint_frame(painter, layout.frame, live, live_mirror, s);
                let prompt = idle_prompt(self.booth.shots());
                paint_caption(painter, layout.caption, 0.0, prompt, 34.0 * s, s);
            }
            (Phase::Countdown { shot, .. }, None) => {
                self.paint_frame(painter, layout.frame, live, live_mirror, s);
                let number = self.booth.countdown_number(now);
                if let (Some(number), Some(left)) = (number, self.booth.countdown_left(now)) {
                    paint_dial(painter, layout.dial, number, ring_left(left), s);
                }
                self.paint_shot_number(painter, layout.caption, shot, s);
            }
            (Phase::Captured { shot, .. }, None) => {
                let frozen = self.captured.as_ref();
                self.paint_frame(
                    painter,
                    layout.frame,
                    frozen,
                    mirrored(OnScreen::Frozen, mirror),
                    s,
                );
                let alpha = (self.booth.flash_alpha(now) * 255.0).round() as u8;
                if alpha > 0 {
                    painter.rect_filled(screen, 0.0, Color32::from_white_alpha(alpha));
                }
                self.paint_shot_number(painter, layout.caption, shot, s);
            }
            (Phase::Processing { .. }, None) => self.paint_processing(painter, screen, now),
        }
        if let Some(button) = camera_button {
            paint_camera_button(painter, button, s);
        }
        if let Some(toast) = self.toast.as_ref().filter(|toast| now < toast.until) {
            let fill = if toast.error {
                ERROR_RED
            } else {
                Color32::from_black_alpha(200)
            };
            // Under "Probar otra cámara" while it shows.
            let from_bottom = if camera_button.is_some() { 0.10 } else { 0.23 };
            let center = pos2(screen.center().x, screen.bottom() - from_bottom * h);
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
        if let Some(elapsed) = self
            .hint
            .since()
            .map(|since| now.saturating_duration_since(since).as_secs_f32())
            && let Some(fade) = hint_fade(elapsed)
        {
            paint_hint(painter, screen, fade, elapsed);
        }
        if let Hold::Ring(share) = hold {
            paint_hold(painter, corner_spot(screen), share, s);
        }
        if self.question.is_some() {
            paint_question(painter, screen);
        }
    }

    /// The camera's state that the booth screen shows instead of its
    /// picture, at the start and in the countdown while the camera is not
    /// ready: "Iniciando la cámara…" or the message that it is not working.
    fn camera_message(&self, status: &CameraStatus) -> Option<CameraStatus> {
        let camera_ready = matches!(status, CameraStatus::Running { .. }) && self.preview.is_some();
        let waiting = matches!(self.booth.phase(), Phase::Idle | Phase::Countdown { .. });
        (waiting && !camera_ready).then(|| shown_status(status.clone(), &self.previous_failure))
    }

    /// "Probar otra cámara" while the booth screen shows it: with the message
    /// that the camera is not working. Its painting, its presses and the
    /// toast's place all ask this, so they never disagree.
    pub(super) fn booth_camera_button(&self, screen: Rect, status: &CameraStatus) -> Option<Rect> {
        let failed = matches!(
            self.camera_message(status),
            Some(CameraStatus::Failed { .. })
        );
        failed.then(|| camera_button(screen))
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
        let mirror = self.config.mirror_preview;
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
            let photo_uv = crop_uv(
                (0, 0, picture.width, picture.height),
                picture.width,
                picture.height,
                mirrored(OnScreen::Photo, mirror),
            );
            painter.image(picture.texture.id(), *rect, photo_uv, Color32::WHITE);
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
                let print_uv = crop_uv(
                    (0, 0, print.width, print.height),
                    print.width,
                    print.height,
                    mirrored(OnScreen::Print, mirror),
                );
                painter.image(print.texture.id(), layout.print, print_uv, Color32::WHITE);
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
            let (pos, galley) =
                layout_status(painter, screen, layout.status, &message, is_error, color);
            paint_shadowed(painter, pos, galley, color, s);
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

/// The countdown's dial in `dial`: a dark circle, its ring with the `ring`
/// part still shown, and the number.
fn paint_dial(painter: &Painter, dial: Rect, number: u64, ring: f32, s: f32) {
    let center = dial.center();
    painter.circle_filled(center, dial.width() / 2.0, DIAL);
    let radius = dial.width() / 2.0 * 141.0 / 150.0;
    paint_ring(painter, center, radius, 6.0 * s, ring);
    // No shadow under the number, as in the mockup.
    let galley = painter.layout_no_wrap(number.to_string(), super::font(230.0 * s), NUMBER);
    let pos = center - vec2(0.0, 13.0 * s) - galley.size() / 2.0;
    painter.galley(pos, galley, NUMBER);
}

/// The countdown's ring around `center`, also the corner hold's: its track,
/// and from the top and clockwise the `share` of it in gold, with round
/// ends. The track and the arc occupy the same band, `radius` plus or minus
/// half of `width`.
fn paint_ring(painter: &Painter, center: Pos2, radius: f32, width: f32, share: f32) {
    for shape in ring_shapes(center, radius, width, share) {
        painter.add(shape);
    }
}

/// The shapes of `paint_ring`. epaint paints a circle's stroke outside its
/// radius, but a line's stroke centered on it, so the track's circle is
/// drawn half a width inside to share the arc's band.
fn ring_shapes(center: Pos2, radius: f32, width: f32, share: f32) -> Vec<Shape> {
    let mut shapes = vec![Shape::circle_stroke(
        center,
        radius - width / 2.0,
        Stroke::new(width, RING_TRACK),
    )];
    if share > 0.0 {
        // A point every 3 degrees at most.
        let steps = (share * 120.0).ceil() as usize;
        let arc: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let angle = TAU * share * i as f32 / steps as f32 - FRAC_PI_2;
                center + radius * vec2(angle.cos(), angle.sin())
            })
            .collect();
        for end in [arc[0], arc[steps]] {
            shapes.push(Shape::circle_filled(end, width / 2.0, RING));
        }
        shapes.push(Shape::line(arc, Stroke::new(width, RING)));
    }
    shapes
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
/// The screen behind the question: rgba(12, 3, 6, 0.62).
pub(super) const DIM: Color32 = Color32::from_rgba_unmultiplied_const(12, 3, 6, 158);
/// The question's panel, and the text on its gold button.
const PANEL: Color32 = Color32::from_rgb(0x1D, 0x13, 0x16);
/// The border of an outlined button, as on the event screen.
const BUTTON_BORDER: Color32 = Color32::from_rgb(0x8C, 0x74, 0x48);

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

/// How far above the screen's bottom a print failure under the bar ends at
/// the latest, in design points.
const STATUS_MARGIN: f32 = 24.0;

/// The print's state under the bar of "Procesando…", laid out in `color`,
/// and where it goes. A short state is one line in 32 points, centered in
/// `status`, as in the mockup. A failure can be long (it names the printer,
/// the reason and the saved file), so it is wrapped to the status column in
/// 22 points, each line centered and the first at the column's top, and
/// ends [`STATUS_MARGIN`] above the screen's bottom at the latest: a longer
/// one gets smaller type, down to 16 points, and is cut there with "…" if
/// even that does not fit. Sizes are design points.
fn layout_status(
    painter: &Painter,
    screen: Rect,
    status: Rect,
    message: &str,
    is_error: bool,
    color: Color32,
) -> (Pos2, Arc<egui::Galley>) {
    let s = design_scale(screen);
    if !is_error {
        let galley = painter.layout_no_wrap(message.to_owned(), super::font(32.0 * s), color);
        return (status.center() - galley.size() / 2.0, galley);
    }
    let room = screen.bottom() - STATUS_MARGIN * s - status.top();
    let wrapped = |size: f32, max_rows: usize| {
        let font = super::font(size * s);
        let mut job = LayoutJob::simple(message.to_owned(), font, color, status.width());
        job.halign = Align::Center;
        job.wrap.max_rows = max_rows;
        painter.layout_job(job)
    };
    let mut size = 22.0;
    let mut galley = wrapped(size, usize::MAX);
    while galley.size().y > room && size > 16.0 {
        size -= 1.0;
        galley = wrapped(size, usize::MAX);
    }
    if galley.size().y > room {
        let fitting = galley.rows.iter().take_while(|row| row.max_y() <= room);
        galley = wrapped(size, fitting.count());
    }
    // A centered galley has its origin in the middle of its lines.
    (pos2(status.center().x, status.top()), galley)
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

/// What the screen paints from the camera or from its pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnScreen {
    /// The live view.
    Live,
    /// The frozen picture right after a shot.
    Frozen,
    /// One of the session's photos on "Procesando…".
    Photo,
    /// The print on "Procesando…": never mirrored.
    Print,
}

/// Whether `what` is painted flipped left to right: the camera's picture
/// is, with `mirror_preview`, wherever the screen shows it; the print never.
pub fn mirrored(what: OnScreen, mirror_preview: bool) -> bool {
    mirror_preview && what != OnScreen::Print
}

/// The question's title.
pub const QUESTION_TITLE: &str = "¿Volver al menú?";
/// The question's button that goes back.
pub const BACK_TO_MENU: &str = "Volver al menú";
/// The last line of the camera message.
pub const RETRY_NOW: &str =
    "Se vuelve a intentar cada pocos segundos. Toca la pantalla para intentarlo ahora.";

/// The invitation shown while the booth waits.
pub fn idle_prompt(shots: u32) -> String {
    let what = if shots == 1 {
        "una foto".to_string()
    } else {
        format!("{shots} fotos")
    };
    format!("Toca la pantalla para tomar {what}")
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
            // "Probar otra cámara" (see `camera_button`) does what C does.
            paint(
                0.55,
                "¿Está conectada? Cierra otras aplicaciones que usen la cámara (Zoom, Teams, OBS…).",
                0.03 * h,
                IVORY,
            );
            paint(0.65, RETRY_NOW, 0.03 * h, IVORY);
        }
        _ => paint(0.5, "Iniciando la cámara…", 0.05 * h, IVORY),
    }
}

// The way back to the event screen by touch, and the camera button (spec
// decision 16, `Volver.dc.html`).

/// A hold on the corner spot lifted before this long was a tap; held on, it
/// shows its ring from then.
const TAP_LIMIT: Duration = Duration::from_secs(1);
/// How long the corner spot is held before the question shows.
const HOLD_TIME: Duration = Duration::from_secs(5);
/// The question closes by itself after this long without an answer.
const QUESTION_TIMEOUT: Duration = Duration::from_secs(15);

/// Where the operator holds to go back to the event screen: the screen's own
/// top-right corner, 120 x 120 of the design, scaled. On screens of other
/// proportions it is still the screen's corner, outside the centered design.
pub fn corner_spot(screen: Rect) -> Rect {
    let side = 120.0 * design_scale(screen);
    Rect::from_min_max(
        pos2(screen.right() - side, screen.top()),
        pos2(screen.right(), screen.top() + side),
    )
}

/// What a hold on the corner spot means in a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hold {
    /// Nothing to show or do.
    Nothing,
    /// A short tap in the spot ended: it takes photos, as a press anywhere
    /// else does.
    Tap,
    /// The ring shows, this share of it filled.
    Ring(f32),
    /// Held long enough: the question opens. Once per hold.
    Ask,
}

/// A hold on the corner spot, followed frame by frame.
#[derive(Default)]
pub struct CornerHold {
    /// When the press in the spot began, while the hold goes on: the button
    /// stays down in the spot and the question has not been asked.
    since: Option<Instant>,
}

impl CornerHold {
    /// One frame of the hold on `spot`. `pointer` is where the pointer is
    /// (where it went down, in a frame it did), `down` whether the primary
    /// button is down, and `pressed` whether it went down this frame.
    ///
    /// A press in the spot starts a hold. While the button stays down there,
    /// the hold is `Nothing` for [`TAP_LIMIT`], then a `Ring` that fills
    /// until [`HOLD_TIME`], when it is `Ask` once. Leaving the spot cancels
    /// it. Lifted before [`TAP_LIMIT`] it is a `Tap`; lifted later, or after
    /// it was cancelled, `Nothing`.
    pub fn update(
        &mut self,
        spot: Rect,
        pointer: Option<Pos2>,
        down: bool,
        pressed: bool,
        now: Instant,
    ) -> Hold {
        let in_spot = pointer.is_some_and(|pointer| spot.contains(pointer));
        if pressed {
            self.since = in_spot.then_some(now);
        }
        let Some(since) = self.since else {
            return Hold::Nothing;
        };
        let held = now.saturating_duration_since(since);
        if in_spot && down && held < HOLD_TIME {
            return match held.checked_sub(TAP_LIMIT) {
                None => Hold::Nothing,
                Some(ring) => {
                    Hold::Ring(ring.as_secs_f32() / (HOLD_TIME - TAP_LIMIT).as_secs_f32())
                }
            };
        }
        // The hold ends: it asks, the button was lifted or the spot left.
        self.since = None;
        match (in_spot, down) {
            (true, true) => Hold::Ask,
            (true, false) if held < TAP_LIMIT => Hold::Tap,
            _ => Hold::Nothing,
        }
    }

    /// Whether a hold goes on, so that its ring fills without other input.
    pub fn running(&self) -> bool {
        self.since.is_some()
    }
}

/// Where the question's parts go.
pub struct QuestionLayout {
    /// The panel, over the dimmed screen.
    pub panel: Rect,
    /// "¿Volver al menú?"
    pub title: Rect,
    /// "Volver al menú".
    pub back: Rect,
    /// "Seguir con el evento".
    pub stay: Rect,
}

/// `Volver.dc.html`: the panel is (280, 241, 720 x 238) of the design, the
/// title (330, 283, 620 x 46), and the buttons are 302 x 72 at (330, 361)
/// and (648, 361).
pub fn question_layout(screen: Rect) -> QuestionLayout {
    let design = |x: f32, y: f32, w: f32, h: f32| {
        from_design(screen, Rect::from_min_size(pos2(x, y), vec2(w, h)))
    };
    QuestionLayout {
        panel: design(280.0, 241.0, 720.0, 238.0),
        title: design(330.0, 283.0, 620.0, 46.0),
        back: design(330.0, 361.0, 302.0, 72.0),
        stay: design(648.0, 361.0, 302.0, 72.0),
    }
}

/// How the question was answered in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Not answered: it stays open.
    None,
    /// Back to the event screen.
    Back,
    /// It closes, and the event goes on.
    Stay,
}

/// The answer to the question that opened at `opened`, from this frame's
/// `press` and the guest button, in this order: a press on "Volver al
/// menú" goes back; a press on "Seguir con el evento" or outside
/// the panel, the guest button, or [`QUESTION_TIMEOUT`] without an answer
/// closes it. A press on the title or the panel's margins does nothing.
pub fn answer_question(
    layout: &QuestionLayout,
    press: Option<Pos2>,
    guest_button: bool,
    opened: Instant,
    now: Instant,
) -> Answer {
    if let Some(press) = press {
        if layout.back.contains(press) {
            return Answer::Back;
        }
        if layout.stay.contains(press) || !layout.panel.contains(press) {
            return Answer::Stay;
        }
    }
    if guest_button || now.saturating_duration_since(opened) >= QUESTION_TIMEOUT {
        return Answer::Stay;
    }
    Answer::None
}

/// "Probar otra cámara" on the booth screen: 300 x 56 of the design, centered
/// across, its center at 80 % of the screen's height, under the message that
/// the camera is not working.
pub fn camera_button(screen: Rect) -> Rect {
    Rect::from_center_size(
        pos2(screen.center().x, screen.top() + 0.8 * screen.height()),
        vec2(300.0, 56.0) * design_scale(screen),
    )
}

/// "Probar otra cámara" in `button`, on the dial's dark color so that it
/// shows on every background.
fn paint_camera_button(painter: &Painter, button: Rect, s: f32) {
    let border = Stroke::new(1.0 * s, BUTTON_BORDER);
    painter.rect(button, 10.0 * s, DIAL, border, StrokeKind::Inside);
    let text = TRY_ANOTHER_CAMERA.to_owned();
    let galley = painter.layout_no_wrap(text, super::font(24.0 * s), IVORY);
    paint_shadowed(
        painter,
        button.center() - galley.size() / 2.0,
        galley,
        IVORY,
        s,
    );
}

/// The hold's ring over the corner `spot`, the `share` of it filled: a dark
/// disc, and the countdown's ring around its center.
fn paint_hold(painter: &Painter, spot: Rect, share: f32, s: f32) {
    let center = spot.center();
    painter.circle_filled(center, 52.0 * s, DIAL);
    paint_ring(painter, center, 40.0 * s, 6.0 * s, share);
}

/// The hint's text, under its arrow toward the corner.
pub const HINT_TEXT: &str = "Mantén presionada esta esquina para regresar al menú";

/// How long the hint takes to fade in.
const HINT_FADE_IN: f32 = 0.4;
/// When the hint starts to fade out, and when it is gone, in seconds after
/// "Comenzar evento".
const HINT_FADE_OUT: f32 = 5.0;
const HINT_END: f32 = 5.6;
/// The pulsing ring's period, in seconds.
const HINT_PULSE: f32 = 1.4;

/// The hint's opacity `elapsed` seconds after "Comenzar evento": in over
/// 0.4 s, full until 5.0 s, out by 5.6 s, then `None`.
pub fn hint_fade(elapsed: f32) -> Option<f32> {
    if elapsed >= HINT_END {
        None
    } else if elapsed < HINT_FADE_IN {
        Some((elapsed / HINT_FADE_IN).max(0.0))
    } else if elapsed <= HINT_FADE_OUT {
        Some(1.0)
    } else {
        Some((HINT_END - elapsed) / (HINT_END - HINT_FADE_OUT))
    }
}

/// The hint on the booth screen: since when it shows, until it ends.
#[derive(Debug, Default)]
pub struct CornerHint {
    since: Option<Instant>,
}

impl CornerHint {
    /// "Comenzar evento" opened the booth screen at `now`.
    pub fn start(&mut self, now: Instant) {
        self.since = Some(now);
    }

    /// The booth screen was left.
    pub fn end(&mut self) {
        self.since = None;
    }

    /// When the hint began, while it shows.
    pub fn since(&self) -> Option<Instant> {
        self.since
    }

    /// One frame: a press in the corner, a session that started or the
    /// question end the hint at once, and so does the end of its fade;
    /// otherwise its opacity.
    pub fn update(
        &mut self,
        now: Instant,
        corner_pressed: bool,
        session_started: bool,
        question_open: bool,
    ) -> Option<f32> {
        let since = self.since?;
        if corner_pressed || session_started || question_open {
            self.since = None;
            return None;
        }
        let fade = hint_fade(now.saturating_duration_since(since).as_secs_f32());
        if fade.is_none() {
            self.since = None;
        }
        fade
    }
}

/// The pulsing ring `elapsed` seconds in: its radius in design points and
/// its stroke's opacity. It grows and fades every 1.4 s, fast at first.
pub fn hint_pulse(elapsed: f32) -> (f32, f32) {
    let t = (elapsed % HINT_PULSE) / HINT_PULSE;
    let e = 1.0 - (1.0 - t) * (1.0 - t);
    (48.0 * (0.85 + 0.45 * e), 0.9 * (1.0 - e))
}

/// Where the hint's parts go, in screen points.
pub struct HintLayout {
    pub scale: f32,
    pub ring_center: Pos2,
    pub ring_radius: f32,
    /// The arrow's cubic curve: start, two controls, end.
    pub arrow: [Pos2; 4],
    /// The arrow's head: two lines meeting at the second point.
    pub head: [Pos2; 3],
    /// The label's box, `text_height` being its text's height.
    pub label: Rect,
}

/// The hint's parts, placed from the screen's own top-right corner like the
/// corner spot, in the design's units times its scale.
pub fn hint_layout(screen: Rect, text_height: f32) -> HintLayout {
    let (tr, s) = (screen.right_top(), design_scale(screen));
    let at = |x: f32, y: f32| tr + vec2(x, y) * s;
    HintLayout {
        scale: s,
        ring_center: at(-60.0, 60.0),
        ring_radius: 38.0 * s,
        arrow: [
            at(-220.0, 196.0),
            at(-200.0, 140.0),
            at(-152.0, 108.0),
            at(-96.0, 96.0),
        ],
        head: [at(-117.0, 89.0), at(-96.0, 96.0), at(-112.0, 111.0)],
        label: Rect::from_min_size(
            at(-387.0, 200.0),
            vec2(360.0 * s, (16.0 + 18.0) * s + text_height),
        ),
    }
}

/// The hint's two rings, as the mockup's `border-box` circles with a 4
/// point border: the still one, whose outer radius is `ring_radius`, and the
/// pulse, whose outer radius is `pulse` design points and whose border
/// scales with it (4 times `pulse / 48`). `colors` are the still ring's
/// fill, its stroke and the pulse's stroke. epaint paints a circle's stroke
/// outside its radius, so each circle is drawn one border inside its outer
/// edge.
fn hint_rings(l: &HintLayout, pulse: f32, colors: [Color32; 3]) -> [Shape; 2] {
    let s = l.scale;
    let [fill, still, pulsing] = colors;
    let border = 4.0 * pulse / 48.0 * s;
    [
        Shape::Circle(egui::epaint::CircleShape {
            center: l.ring_center,
            radius: l.ring_radius - 4.0 * s,
            fill,
            stroke: Stroke::new(4.0 * s, still),
        }),
        Shape::circle_stroke(
            l.ring_center,
            pulse * s - border,
            Stroke::new(border, pulsing),
        ),
    ]
}

/// The hint at the top-right corner: a ring that pulses, an arrow from the
/// label toward it, and the label. All of it at `fade` opacity.
fn paint_hint(painter: &Painter, screen: Rect, fade: f32, elapsed: f32) {
    let s = design_scale(screen);
    let faded = |color: Color32, opacity: f32| color.gamma_multiply(fade * opacity);
    let mut job = LayoutJob::simple(
        HINT_TEXT.to_owned(),
        super::font(30.0 * s),
        faded(IVORY, 1.0),
        316.0 * s,
    );
    job.halign = Align::Center;
    let galley = painter.layout_job(job);
    let l = hint_layout(screen, galley.size().y);
    let s = l.scale;

    let light = Color32::from_rgb(0xE8, 0xCD, 0x86);
    let (radius, opacity) = hint_pulse(elapsed);
    for shape in hint_rings(
        &l,
        radius,
        [faded(GOLD, 0.18), faded(GOLD, 1.0), faded(light, opacity)],
    ) {
        painter.add(shape);
    }

    let stroke = Stroke::new(5.0 * s, faded(light, 1.0));
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        l.arrow,
        false,
        Color32::TRANSPARENT,
        stroke,
    ));
    painter.add(Shape::line(l.head.to_vec(), stroke));
    for end in [l.arrow[0], l.head[0], l.head[2]] {
        painter.circle_filled(end, 2.5 * s, stroke.color);
    }

    let corner = CornerRadius::from(14.0 * s);
    let shadow = Shadow {
        offset: [0, (12.0 * s) as i8],
        blur: (34.0 * s) as u8,
        spread: 0,
        color: faded(Color32::BLACK, 0.6),
    };
    painter.add(shadow.as_shape(l.label, corner));
    painter.rect(
        l.label,
        corner,
        faded(PANEL, 0.94),
        Stroke::new(2.0 * s, faded(GOLD, 1.0)),
        StrokeKind::Inside,
    );
    painter.galley(
        pos2(l.label.center().x, l.label.top() + 16.0 * s),
        galley,
        IVORY,
    );
}

/// The question, over everything (`Volver.dc.html`): the screen dimmed, and
/// a panel asking "¿Volver al menú?" with its two buttons.
fn paint_question(painter: &Painter, screen: Rect) {
    let (l, s) = (question_layout(screen), design_scale(screen));
    painter.rect_filled(screen, 0.0, DIM);
    let corner = CornerRadius::from(14.0 * s);
    let shadow = Shadow {
        offset: [0, (18.0 * s) as i8],
        blur: (50.0 * s) as u8,
        spread: 0,
        color: Color32::from_black_alpha(166),
    };
    painter.add(shadow.as_shape(l.panel, corner));
    painter.rect(
        l.panel,
        corner,
        PANEL,
        Stroke::new(2.0 * s, GOLD),
        StrokeKind::Inside,
    );
    let text = |rect: Rect, text: &str, size: f32, color: Color32| {
        let font = super::font(size * s);
        painter.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
    };
    text(l.title, QUESTION_TITLE, 40.0, IVORY);
    let border = Stroke::new(1.0 * s, BUTTON_BORDER);
    painter.rect(
        l.back,
        10.0 * s,
        Color32::TRANSPARENT,
        border,
        StrokeKind::Inside,
    );
    text(l.back, BACK_TO_MENU, 24.0, IVORY);
    painter.rect_filled(l.stay, 10.0 * s, GOLD);
    text(l.stay, "Seguir con el evento", 26.0, PANEL);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Rect;
    use std::path::Path;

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
    fn the_hint_fades_in_stays_and_fades_out() {
        let fade = |t: f32| hint_fade(t).map(|a| (a * 1000.0).round() / 1000.0);
        assert_eq!(
            [0.0, 0.2, 0.4, 5.0, 5.3].map(fade),
            [Some(0.0), Some(0.5), Some(1.0), Some(1.0), Some(0.5)]
        );
        assert_eq!((fade(5.6), fade(9.0)), (None, None));
    }

    #[test]
    fn the_hint_ends_at_once() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        for (corner, session, question) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let mut hint = CornerHint::default();
            hint.start(t0);
            assert_eq!(hint.update(at(1000), false, false, false), Some(1.0));
            assert_eq!(hint.update(at(1100), corner, session, question), None);
            assert_eq!(hint.update(at(1200), false, false, false), None);
        }
        let mut hint = CornerHint::default();
        hint.start(t0);
        assert_eq!(hint.update(at(5600), false, false, false), None);
        assert_eq!(hint.since(), None);
        // The next "Comenzar evento" shows it again; leaving the booth screen ends it.
        hint.start(at(9000));
        assert!(hint.update(at(9200), false, false, false).is_some());
        hint.end();
        assert_eq!(hint.since(), None);
    }

    #[test]
    fn a_tap_the_entry_guard_ignores_keeps_the_hint() {
        let t0 = Instant::now();
        let mut hint = CornerHint::default();
        hint.start(t0);
        let half = t0 + Duration::from_millis(500);
        assert!(!booth_accepts_press(t0, half));
        assert_eq!(hint.update(half, false, false, false), Some(1.0));
    }

    /// The smallest and largest distance from `center` of the vertices
    /// epaint makes of `shape`, without feathering.
    fn painted_band(shape: &Shape, center: Pos2) -> (f32, f32) {
        use eframe::egui::epaint::{Mesh, TessellationOptions, Tessellator};
        let options = TessellationOptions {
            feathering: false,
            ..Default::default()
        };
        let mut tessellator = Tessellator::new(1.0, options, [1, 1], Vec::new());
        let mut mesh = Mesh::default();
        tessellator.tessellate_shape(shape.clone(), &mut mesh);
        assert!(!mesh.vertices.is_empty());
        mesh.vertices
            .iter()
            .map(|v| (v.pos - center).length())
            .fold((f32::MAX, 0.0), |(lo, hi), d| (lo.min(d), hi.max(d)))
    }

    fn assert_band(shape: &Shape, center: Pos2, inner: f32, outer: f32) {
        let (lo, hi) = painted_band(shape, center);
        assert!(
            (lo - inner).abs() < 0.05 && (hi - outer).abs() < 0.05,
            "band {lo}..{hi}, expected {inner}..{outer}"
        );
    }

    #[test]
    fn the_hint_rings_are_the_mockups_bands() {
        let c = Color32::WHITE;
        for (screen, s) in [
            (rect(0.0, 0.0, 1280.0, 720.0), 1.0),
            (rect(0.0, 0.0, 1920.0, 1080.0), 1.5),
        ] {
            let l = hint_layout(screen, 99.0);
            // The still ring: 76 wide, a 4 border, from radius 34 to 38.
            let rings = hint_rings(&l, 48.0, [c; 3]);
            assert_band(&rings[0], l.ring_center, 34.0 * s, 38.0 * s);
            // The pulse at scale k: from 44k to 48k.
            for k in [0.85, 1.0, 1.3] {
                let rings = hint_rings(&l, 48.0 * k, [c; 3]);
                assert_band(&rings[1], l.ring_center, 44.0 * k * s, 48.0 * k * s);
            }
        }
    }

    #[test]
    fn the_countdown_track_and_arc_share_one_band() {
        let center = pos2(100.0, 100.0);
        let shapes = ring_shapes(center, 60.0, 6.0, 0.5);
        assert_band(&shapes[0], center, 57.0, 63.0);
        // The arc is the last shape: a line centered on the radius.
        assert_band(shapes.last().unwrap(), center, 57.0, 63.0);
    }

    #[test]
    fn the_ring_pulses_every_1_4_seconds() {
        let close = |(r, a): (f32, f32), (er, ea): (f32, f32)| {
            (r - er).abs() < 1e-3 && (a - ea).abs() < 1e-3
        };
        assert!(close(hint_pulse(0.0), (40.8, 0.9)));
        assert!(close(hint_pulse(0.7), (57.0, 0.225)));
        assert!(close(hint_pulse(1.4), (40.8, 0.9)));
        assert!(close(hint_pulse(2.1), (57.0, 0.225)));
    }

    #[test]
    fn the_hint_sits_at_the_top_right_corner() {
        let l = hint_layout(rect(0.0, 0.0, 1280.0, 720.0), 99.0);
        assert_eq!((l.ring_center, l.ring_radius), (pos2(1220.0, 60.0), 38.0));
        assert_eq!(
            l.arrow,
            [
                pos2(1060.0, 196.0),
                pos2(1080.0, 140.0),
                pos2(1128.0, 108.0),
                pos2(1184.0, 96.0)
            ]
        );
        assert_eq!(
            l.head,
            [pos2(1163.0, 89.0), pos2(1184.0, 96.0), pos2(1168.0, 111.0)]
        );
        assert_eq!(l.label, rect(893.0, 200.0, 360.0, 133.0));
        let l = hint_layout(rect(0.0, 0.0, 1920.0, 1080.0), 148.5);
        assert_eq!((l.ring_center, l.ring_radius), (pos2(1830.0, 90.0), 57.0));
        assert_eq!(l.label, rect(1339.5, 300.0, 540.0, 199.5));
        // Screens of other shapes: the hint follows the real corner.
        assert_eq!(
            hint_layout(rect(0.0, 0.0, 1280.0, 1024.0), 99.0).ring_center,
            pos2(1220.0, 60.0)
        );
        assert_eq!(
            hint_layout(rect(0.0, 0.0, 1600.0, 720.0), 99.0).ring_center,
            pos2(1540.0, 60.0)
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

    /// About 80 characters, as a printer's reason may be.
    const REASON: &str =
        "la impresora no respondió a tiempo; revisa que esté encendida y que tenga papel";

    /// A print failure as the print job words it: for the printer "Canon
    /// G1010 series", with a print saved in the event day's folder.
    fn print_failure(reason: &str) -> String {
        let saved = Path::new("fotos")
            .join("2026-12-05")
            .join("impresiones")
            .join("photobooth_20261205_052037_print.jpg");
        let printer = PrintTarget::Printer("Canon G1010 series".into());
        print_error_message(&printer, reason, &saved)
    }

    fn status_rect(screen: Rect) -> Rect {
        processing_layout(screen, (1080, 1080), (1200, 1800), 3).status
    }

    /// The print's state as "Procesando…" lays it out on `screen`, in memory
    /// with the app's fonts: its size, where it is and whether it was cut.
    fn status_on(screen: Rect, message: &str, is_error: bool) -> (f32, Rect, bool) {
        let ctx = egui::Context::default();
        ctx.set_fonts(super::super::fonts());
        let painter = Painter::new(ctx, egui::LayerId::background(), screen);
        let status = status_rect(screen);
        let (pos, galley) = layout_status(&painter, screen, status, message, is_error, IVORY);
        let size = galley.job.sections[0].format.font_id.size;
        (size, galley.rect.translate(pos.to_vec2()), galley.elided)
    }

    /// `text` is inside the status column, starts at its top and ends the
    /// margin above the screen's bottom.
    fn assert_in_column(screen: Rect, text: Rect) {
        let status = status_rect(screen);
        assert!(
            status.left() <= text.left() && text.right() <= status.right(),
            "{text:?} leaves the column {status:?}"
        );
        assert_eq!(text.top(), status.top());
        let bottom = screen.bottom() - STATUS_MARGIN * design_scale(screen);
        assert!(text.bottom() <= bottom, "{text:?} runs past {bottom}");
    }

    const SCREENS: [Rect; 2] = [
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1280.0, 720.0)),
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1920.0, 1080.0)),
    ];

    #[test]
    fn a_print_failure_wraps_in_the_status_column_above_the_bottom() {
        let message = print_failure(REASON);
        for screen in SCREENS {
            let (size, text, cut) = status_on(screen, &message, true);
            assert_in_column(screen, text);
            assert_eq!((size, cut), (22.0 * design_scale(screen), false));
        }
    }

    #[test]
    fn a_very_long_print_failure_gets_smaller_then_is_cut_at_the_bottom() {
        // (reasons in the message, in smaller type, cut)
        for (reasons, smaller, cut) in [(4, false, false), (8, true, false), (20, true, true)] {
            let message = print_failure(&vec![REASON; reasons].join("; "));
            for screen in SCREENS {
                let s = design_scale(screen);
                let (size, text, was_cut) = status_on(screen, &message, true);
                assert_in_column(screen, text);
                if smaller {
                    assert!(16.0 * s <= size && size < 22.0 * s, "{reasons}: {size}");
                } else {
                    assert_eq!(size, 22.0 * s, "{reasons}");
                }
                assert_eq!(was_cut, cut, "{reasons}: {size}");
                if cut {
                    assert_eq!(size, 16.0 * s);
                }
            }
        }
    }

    #[test]
    fn a_short_print_state_keeps_its_one_line_in_the_middle() {
        let screen = SCREENS[0];
        let status = status_rect(screen);
        let message = "¡Listo! Recoge tu foto en la impresora.";
        let (size, text, _) = status_on(screen, message, false);
        assert_eq!(size, 32.0);
        assert!(status.contains_rect(text), "{text:?}");
        assert!((text.center() - status.center()).length() < 0.5, "{text:?}");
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
    fn the_picture_is_mirrored_wherever_the_camera_shows() {
        use OnScreen::*;
        for what in [Live, Frozen, Photo] {
            assert!(mirrored(what, true), "{what:?}");
        }
        assert!(!mirrored(Print, true));
        for what in [Live, Frozen, Photo, Print] {
            assert!(!mirrored(what, false), "{what:?}");
        }
        // A whole photo, flipped.
        assert_eq!(
            crop_uv((0, 0, 1080, 1080), 1080, 1080, true),
            Rect::from_min_max(pos2(1.0, 0.0), pos2(0.0, 1.0))
        );
    }

    #[test]
    fn the_way_back_is_called_the_menu() {
        assert_eq!(
            (QUESTION_TITLE, BACK_TO_MENU),
            ("¿Volver al menú?", "Volver al menú")
        );
        assert_eq!(
            RETRY_NOW,
            "Se vuelve a intentar cada pocos segundos. Toca la pantalla para intentarlo ahora."
        );
    }

    #[test]
    fn idle_prompt_counts_the_photos() {
        assert_eq!(idle_prompt(3), "Toca la pantalla para tomar 3 fotos");
        assert_eq!(idle_prompt(1), "Toca la pantalla para tomar una foto");
    }

    #[test]
    fn the_corner_spot_is_the_screens_top_right_corner() {
        assert_close(
            corner_spot(rect(0.0, 0.0, 1280.0, 720.0)),
            rect(1160.0, 0.0, 120.0, 120.0),
        );
        assert_close(
            corner_spot(rect(0.0, 0.0, 1920.0, 1080.0)),
            rect(1740.0, 0.0, 180.0, 180.0),
        );
        assert_close(
            corner_spot(rect(0.0, 0.0, 1024.0, 768.0)),
            rect(928.0, 0.0, 96.0, 96.0),
        );
    }

    #[test]
    fn holding_the_corner_for_five_seconds_asks_once() {
        let (spot, inside) = (rect(1160.0, 0.0, 120.0, 120.0), Some(pos2(1220.0, 60.0)));
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut hold = CornerHold::default();
        assert_eq!(hold.update(spot, inside, true, true, at(0)), Hold::Nothing);
        assert_eq!(
            hold.update(spot, inside, true, false, at(900)),
            Hold::Nothing
        );
        assert_eq!(
            hold.update(spot, inside, true, false, at(3000)),
            Hold::Ring(0.5)
        );
        assert_eq!(hold.update(spot, inside, true, false, at(5000)), Hold::Ask);
        assert_eq!(
            hold.update(spot, inside, true, false, at(5100)),
            Hold::Nothing
        );
        assert_eq!(
            hold.update(spot, inside, false, false, at(5200)),
            Hold::Nothing
        );
    }

    #[test]
    fn a_short_tap_in_the_corner_takes_photos_when_lifted() {
        let (spot, inside) = (rect(1160.0, 0.0, 120.0, 120.0), Some(pos2(1220.0, 60.0)));
        let t0 = Instant::now();
        let mut hold = CornerHold::default();
        assert_eq!(hold.update(spot, inside, true, true, t0), Hold::Nothing);
        assert_eq!(
            hold.update(spot, inside, false, false, t0 + Duration::from_millis(400)),
            Hold::Tap
        );
        assert_eq!(
            hold.update(spot, None, false, false, t0 + Duration::from_millis(500)),
            Hold::Nothing
        );
    }

    #[test]
    fn a_tap_pressed_and_lifted_within_one_frame_in_the_corner_takes_photos() {
        let (spot, inside) = (rect(1160.0, 0.0, 120.0, 120.0), Some(pos2(1220.0, 60.0)));
        let t0 = Instant::now();
        let mut hold = CornerHold::default();
        // A quick touch: the frame sees the press, and the button already up.
        assert_eq!(hold.update(spot, inside, false, true, t0), Hold::Tap);
        assert_eq!(
            hold.update(spot, None, false, false, t0 + Duration::from_millis(16)),
            Hold::Nothing
        );
        // The same outside the corner is no hold: that press takes photos by itself.
        let outside = Some(pos2(600.0, 300.0));
        assert_eq!(
            hold.update(spot, outside, false, true, t0 + Duration::from_millis(100)),
            Hold::Nothing
        );
    }

    #[test]
    fn lifting_or_leaving_the_corner_early_cancels() {
        let (spot, inside, outside) = (
            rect(1160.0, 0.0, 120.0, 120.0),
            Some(pos2(1220.0, 60.0)),
            Some(pos2(600.0, 300.0)),
        );
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut hold = CornerHold::default();
        // Lifted after 2 s.
        hold.update(spot, inside, true, true, at(0));
        assert_eq!(
            hold.update(spot, inside, true, false, at(2000)),
            Hold::Ring(0.25)
        );
        assert_eq!(
            hold.update(spot, inside, false, false, at(2100)),
            Hold::Nothing
        );
        // Slid out of the corner, and back in.
        hold.update(spot, inside, true, true, at(3000));
        assert_eq!(
            hold.update(spot, outside, true, false, at(3300)),
            Hold::Nothing
        );
        assert_eq!(
            hold.update(spot, inside, true, false, at(9000)),
            Hold::Nothing
        );
        assert_eq!(
            hold.update(spot, inside, false, false, at(9100)),
            Hold::Nothing
        );
        // Pressed outside the corner.
        assert_eq!(
            hold.update(spot, outside, true, true, at(10_000)),
            Hold::Nothing
        );
        assert_eq!(
            hold.update(spot, inside, true, false, at(16_000)),
            Hold::Nothing
        );
    }

    #[test]
    fn the_question_follows_the_mockup() {
        let l = question_layout(rect(0.0, 0.0, 1280.0, 720.0));
        assert_close(l.panel, rect(280.0, 241.0, 720.0, 238.0));
        assert_close(l.title, rect(330.0, 283.0, 620.0, 46.0));
        assert_close(l.back, rect(330.0, 361.0, 302.0, 72.0));
        assert_close(l.stay, rect(648.0, 361.0, 302.0, 72.0));
        assert_close(
            question_layout(rect(0.0, 0.0, 1920.0, 1080.0)).panel,
            rect(420.0, 361.5, 1080.0, 357.0),
        );
    }

    #[test]
    fn the_question_closes_without_photos_unless_the_operator_goes_back() {
        let l = question_layout(rect(0.0, 0.0, 1280.0, 720.0));
        let t0 = Instant::now();
        let answer = |press: Option<Pos2>, button: bool, ms: u64| {
            answer_question(&l, press, button, t0, t0 + Duration::from_millis(ms))
        };
        assert_eq!(answer(Some(pos2(480.0, 397.0)), false, 0), Answer::Back);
        assert_eq!(answer(Some(pos2(800.0, 397.0)), false, 0), Answer::Stay);
        assert_eq!(answer(Some(pos2(100.0, 600.0)), false, 0), Answer::Stay); // outside the panel
        assert_eq!(answer(Some(pos2(640.0, 300.0)), false, 0), Answer::None); // the title
        assert_eq!(answer(None, true, 0), Answer::Stay); // the guest button
        assert_eq!(answer(None, false, 14_900), Answer::None);
        assert_eq!(answer(None, false, 15_000), Answer::Stay);
    }

    #[test]
    fn the_camera_button_sits_under_the_camera_message() {
        assert_close(
            camera_button(rect(0.0, 0.0, 1280.0, 720.0)),
            rect(490.0, 548.0, 300.0, 56.0),
        );
        assert_close(
            camera_button(rect(0.0, 0.0, 1920.0, 1080.0)),
            rect(735.0, 822.0, 450.0, 84.0),
        );
    }
}
