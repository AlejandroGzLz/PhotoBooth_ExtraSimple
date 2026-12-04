//! The photobooth screen: live preview, countdown, photos and the print.

use std::path::{self, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use chrono::Local;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CursorIcon, FontId, Key, Painter, Pos2, Rect, TextureHandle,
    TextureOptions, Vec2, ViewportCommand, pos2, vec2,
};
use image::RgbImage;
use image::imageops::{self, FilterType};

use crate::camera::webcam::list_cameras;
use crate::camera::{CameraChoice, CameraHandle, CameraStatus, next_camera, opener_for};
use crate::config::{self, Config};
use crate::print::compose::{EventText, compose_print, cover_crop};
use crate::print::layout::Layout;
use crate::print::printer::send_to_printer;
use crate::session::{Action, Booth, Phase};
use crate::storage::{self, PHOTO_QUALITY};

/// Keys that work like the big button. USB arcade buttons usually send Space
/// or Enter; presentation clickers send PageDown, PageUp or the arrows.
pub const TRIGGER_KEYS: [Key; 6] = [
    Key::Space,
    Key::Enter,
    Key::PageDown,
    Key::PageUp,
    Key::ArrowRight,
    Key::ArrowDown,
];

/// A failed camera is tried again this often.
pub const AUTO_RETRY: Duration = Duration::from_secs(5);

/// A running camera that sends nothing new for this long counts as failed:
/// some drivers wait forever when the camera is unplugged.
pub const STALL_TIMEOUT: Duration = Duration::from_secs(5);

/// A camera still starting after this long counts as failed: some drivers
/// never answer. Longer on macOS, where the first start waits for the owner
/// to allow camera access.
pub const START_TIMEOUT: Duration = if cfg!(target_os = "macos") {
    Duration::from_secs(75)
} else {
    Duration::from_secs(20)
};

/// How long a restart waits for the old camera to let go of the device. A
/// camera stuck in its driver is left behind instead of freezing the screen.
const CAMERA_RELEASE_WAIT: Duration = Duration::from_secs(1);

/// How long messages stay at the bottom of the screen.
const INFO_TOAST: Duration = Duration::from_secs(3);
const LONG_TOAST: Duration = Duration::from_secs(8);
/// The screen is redrawn at least this often, for timers and messages.
const MIN_REPAINT: Duration = Duration::from_millis(250);
/// How long quitting waits for photos and prints that are still being saved.
const EXIT_WAIT: Duration = Duration::from_secs(10);

const ERROR_RED: Color32 = Color32::from_rgb(200, 30, 30);
const WARNING_YELLOW: Color32 = Color32::from_rgb(250, 204, 21);
const SOFT_WHITE: Color32 = Color32::from_rgb(190, 190, 190);

/// The largest rectangle with the image's shape that fits in `area`, centered.
pub fn fit_rect(image_size: Vec2, area: Rect) -> Rect {
    if image_size.x <= 0.0 || image_size.y <= 0.0 {
        return area;
    }
    let scale = (area.width() / image_size.x).min(area.height() / image_size.y);
    Rect::from_center_size(area.center(), image_size * scale)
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

/// The camera's state as the screen treats it, after `quiet_for` without
/// news from it: a running camera that sent nothing new for
/// [`STALL_TIMEOUT`], or one still starting after [`START_TIMEOUT`], counts
/// as failed.
pub fn effective_status(status: CameraStatus, quiet_for: Duration) -> CameraStatus {
    match status {
        CameraStatus::Running { .. } if quiet_for >= STALL_TIMEOUT => CameraStatus::Failed {
            reason: "The camera stopped sending pictures.".into(),
        },
        CameraStatus::Starting if quiet_for >= START_TIMEOUT => CameraStatus::Failed {
            reason: "The camera did not start.".into(),
        },
        status => status,
    }
}

/// Where in its list of picture formats a failed camera starts next time:
/// one further down when its stream `opened` but never `had_picture` (the
/// format is the likely problem), the same place otherwise (another format
/// does not help a missing, busy or unplugged camera).
pub fn format_skip_after_failure(skip: usize, opened: bool, had_picture: bool) -> usize {
    if opened && !had_picture {
        skip + 1
    } else {
        skip
    }
}

/// What the screen shows for the camera: while a failed camera is being
/// tried again, the failure stays on screen instead of flashing "Starting".
pub fn shown_status(status: CameraStatus, previous_failure: &Option<String>) -> CameraStatus {
    match (status, previous_failure) {
        (CameraStatus::Starting, Some(reason)) => CameraStatus::Failed {
            reason: reason.clone(),
        },
        (status, _) => status,
    }
}

/// `picture` ready for the graphics card, shrunk when a side is longer than
/// the card allows.
pub fn texture_image(picture: &RgbImage, max_side: usize) -> ColorImage {
    let (width, height) = picture.dimensions();
    let longest = width.max(height) as usize;
    if longest <= max_side || max_side == 0 {
        return ColorImage::from_rgb([width as usize, height as usize], picture.as_raw());
    }
    let scale = max_side as f64 / longest as f64;
    let side = |length: u32| ((f64::from(length) * scale).round() as u32).clamp(1, max_side as u32);
    let small = imageops::resize(picture, side(width), side(height), FilterType::Triangle);
    ColorImage::from_rgb(
        [small.width() as usize, small.height() as usize],
        small.as_raw(),
    )
}

/// Waits until every job has finished or `deadline` has passed, and returns
/// how many are still running.
pub fn wait_for_jobs(jobs: &mut Vec<JoinHandle<()>>, deadline: Instant) -> usize {
    loop {
        jobs.retain(|job| !job.is_finished());
        if jobs.is_empty() || Instant::now() >= deadline {
            return jobs.len();
        }
        thread::sleep(Duration::from_millis(20));
    }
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

/// Esc must be pressed twice, so a guest cannot close the booth by accident.
#[derive(Default)]
pub struct QuitGuard {
    last_press: Option<Instant>,
}

impl QuitGuard {
    pub const WINDOW: Duration = Duration::from_secs(2);

    /// True when the previous press was less than `WINDOW` ago.
    pub fn press(&mut self, now: Instant) -> bool {
        if let Some(last) = self.last_press
            && now.saturating_duration_since(last) < Self::WINDOW
        {
            return true;
        }
        self.last_press = Some(now);
        false
    }
}

/// What a background job tells the screen.
enum Report {
    PhotoSaved,
    SaveFailed(String),
    /// The print of session `session`, and its file name or why saving it failed.
    PrintReady {
        session: u64,
        print: RgbImage,
        saved: Result<String, String>,
    },
    Printed {
        file_name: String,
        result: Result<(), String>,
    },
}

struct Toast {
    text: String,
    error: bool,
    until: Instant,
}

/// One round of photos.
struct Session {
    id: u64,
    base: String,
    shots: Vec<Arc<RgbImage>>,
}

/// A picture uploaded to the graphics card, with the size of the original.
struct Picture {
    texture: TextureHandle,
    width: u32,
    height: u32,
}

/// What the keyboard and the pointer asked for this frame.
#[derive(Default)]
struct Input {
    quit: bool,
    toggle_fullscreen: bool,
    next_camera: bool,
    retry: bool,
    trigger: bool,
}

pub struct PhotoboothApp {
    config: Config,
    warnings: Vec<String>,
    layout: Arc<Layout>,
    output_dir: PathBuf,
    choice: CameraChoice,
    camera: Option<CameraHandle>,
    /// How far down its list of picture formats the webcam starts.
    format_skip: usize,
    camera_started_at: Instant,
    last_camera_activity: Instant,
    seen_running: bool,
    logged_status: Option<CameraStatus>,
    /// Why the camera failed, while it is being tried again.
    previous_failure: Option<String>,
    booth: Booth,
    quit_guard: QuitGuard,
    session: Option<Session>,
    sessions_started: u64,
    reports_tx: Sender<Report>,
    reports: Receiver<Report>,
    /// Photo and print jobs still running, so quitting can let them finish.
    jobs: Vec<JoinHandle<()>>,
    preview: Option<Picture>,
    preview_seq: Option<u64>,
    captured: Option<Picture>,
    print: Option<Picture>,
    save_problem: Option<String>,
    toast: Option<Toast>,
}

impl PhotoboothApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config: Config,
        warnings: Vec<String>,
        choice: CameraChoice,
        layout: Layout,
    ) -> PhotoboothApp {
        let output_dir =
            path::absolute(&config.output_dir).unwrap_or_else(|_| config.output_dir.clone());
        let save_problem = [output_dir.clone(), output_dir.join("prints")]
            .iter()
            .find_map(|dir| storage::check_writable(dir).err())
            .map(|e| format!("{e:#}"));
        if let Some(problem) = &save_problem {
            log::error!("Photos cannot be saved: {problem}");
        }
        let (reports_tx, reports) = mpsc::channel();
        let now = Instant::now();
        let mut app = PhotoboothApp {
            booth: Booth::new(layout.shots(), config.countdown(), config.processing()),
            config,
            warnings,
            layout: Arc::new(layout),
            output_dir,
            choice,
            camera: None,
            format_skip: 0,
            camera_started_at: now,
            last_camera_activity: now,
            seen_running: false,
            logged_status: None,
            previous_failure: None,
            quit_guard: QuitGuard::default(),
            session: None,
            sessions_started: 0,
            reports_tx,
            reports,
            jobs: Vec::new(),
            preview: None,
            preview_seq: None,
            captured: None,
            print: None,
            save_problem,
            toast: None,
        };
        app.start_camera(&cc.egui_ctx);
        app
    }

    fn start_camera(&mut self, ctx: &egui::Context) {
        log::info!("Starting the camera: {:?}", self.choice);
        let repaint = ctx.clone();
        let opener = opener_for(&self.choice, self.format_skip);
        self.camera = Some(CameraHandle::start(opener, move || {
            repaint.request_repaint()
        }));
        let now = Instant::now();
        self.camera_started_at = now;
        self.last_camera_activity = now;
        self.seen_running = false;
        self.preview_seq = None;
        self.preview = None;
    }

    /// Stops the camera, giving it [`CAMERA_RELEASE_WAIT`] to let go of the
    /// device so that it can be opened again.
    fn stop_camera(&mut self) {
        if let Some(old) = self.camera.take()
            && !old.stop(CAMERA_RELEASE_WAIT)
        {
            log::warn!("The camera did not stop in time; starting it again anyway");
        }
    }

    /// Stops the camera and starts it again with `self.choice`. After a
    /// failure, the screen keeps showing it until the camera runs again.
    fn restart_camera(&mut self, ctx: &egui::Context, status: &CameraStatus) {
        if let CameraStatus::Failed { reason } = status {
            self.format_skip = format_skip_after_failure(
                self.format_skip,
                self.seen_running,
                self.preview_seq.is_some(),
            );
            self.previous_failure = Some(reason.clone());
        } else {
            self.previous_failure = None;
        }
        self.stop_camera();
        self.start_camera(ctx);
    }

    /// Reads the camera: uploads a new frame for the preview and returns the
    /// status the screen should show, and whether there is a picture to take.
    fn observe_camera(&mut self, ctx: &egui::Context, now: Instant) -> (CameraStatus, bool) {
        let Some(camera) = &self.camera else {
            return (CameraStatus::Starting, false);
        };
        let raw = camera.status();
        let frame = camera.latest_frame();
        if matches!(raw, CameraStatus::Running { .. }) && !self.seen_running {
            self.seen_running = true;
            self.last_camera_activity = now;
            self.previous_failure = None;
        }
        if let Some(frame) = &frame
            && self.preview_seq != Some(frame.seq)
        {
            self.preview_seq = Some(frame.seq);
            self.last_camera_activity = now;
            set_picture(&mut self.preview, ctx, "preview", &frame.image);
        }
        let status = effective_status(
            raw,
            now.saturating_duration_since(self.last_camera_activity),
        );
        if self.logged_status.as_ref() != Some(&status) {
            match &status {
                CameraStatus::Starting => {}
                CameraStatus::Running { description } => {
                    log::info!("Camera running: {description}")
                }
                CameraStatus::Failed { reason } => log::warn!("Camera problem: {reason}"),
            }
            self.logged_status = Some(status.clone());
        }
        (status, frame.is_some())
    }

    fn show_toast(
        &mut self,
        text: impl Into<String>,
        error: bool,
        duration: Duration,
        now: Instant,
    ) {
        let text = text.into();
        if error {
            log::warn!("{text}");
        }
        self.toast = Some(Toast {
            text,
            error,
            until: now + duration,
        });
    }

    fn switch_to_next_camera(&mut self, ctx: &egui::Context, now: Instant) {
        let CameraChoice::Webcam {
            index,
            width,
            height,
        } = self.choice
        else {
            self.show_toast(
                "The test pattern is on. Start without --test-pattern to use a camera.",
                false,
                INFO_TOAST,
                now,
            );
            return;
        };
        let cameras = match list_cameras() {
            Ok(cameras) => cameras,
            Err(reason) => return self.show_toast(reason, true, LONG_TOAST, now),
        };
        let Some(next) = next_camera(&cameras, index).filter(|camera| camera.index != index) else {
            return self.show_toast("No other camera found", false, INFO_TOAST, now);
        };
        let text = format!(
            "Camera {index}: {name}. To start with it next time, set camera_index = {index} in {file}.",
            index = next.index,
            name = next.name,
            file = config::DEFAULT_FILE_NAME,
        );
        self.choice = CameraChoice::Webcam {
            index: next.index,
            width,
            height,
        };
        self.format_skip = 0;
        self.previous_failure = None;
        self.stop_camera();
        self.start_camera(ctx);
        self.show_toast(text, false, LONG_TOAST, now);
    }

    /// Runs `job` on its own thread; what it reports reaches the screen.
    fn spawn_job(
        &mut self,
        ctx: &egui::Context,
        name: &str,
        job: impl FnOnce(&dyn Fn(Report)) + Send + 'static,
    ) {
        let (sender, repaint) = (self.reports_tx.clone(), ctx.clone());
        let report = move |report: Report| {
            let _ = sender.send(report);
            repaint.request_repaint();
        };
        self.jobs.retain(|job| !job.is_finished());
        match thread::Builder::new()
            .name(name.into())
            .spawn(move || job(&report))
        {
            Ok(handle) => self.jobs.push(handle),
            Err(e) => self.save_problem = Some(format!("could not start saving ({e})")),
        }
    }

    fn take_photo(&mut self, ctx: &egui::Context, shot: u32, status: &CameraStatus, now: Instant) {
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

    fn handle_reports(&mut self, ctx: &egui::Context, now: Instant) {
        while let Ok(report) = self.reports.try_recv() {
            match report {
                Report::PhotoSaved => self.save_problem = None,
                Report::SaveFailed(reason) => self.save_problem = Some(reason),
                Report::PrintReady {
                    session,
                    print,
                    saved,
                } => {
                    if self
                        .session
                        .as_ref()
                        .is_some_and(|current| current.id == session)
                    {
                        set_picture(&mut self.print, ctx, "print", &print);
                    }
                    match saved {
                        Ok(file_name) => {
                            self.save_problem = None;
                            self.show_toast(
                                format!("Print saved: {file_name}"),
                                false,
                                INFO_TOAST,
                                now,
                            );
                        }
                        Err(reason) => self.save_problem = Some(reason),
                    }
                }
                Report::Printed { file_name, result } => match result {
                    Ok(()) => self.show_toast(
                        format!("Print saved: {file_name}. Sent to the printer."),
                        false,
                        INFO_TOAST,
                        now,
                    ),
                    Err(reason) => self.show_toast(reason, true, LONG_TOAST, now),
                },
            }
        }
    }

    fn paint(&self, painter: &Painter, screen: Rect, status: &CameraStatus, now: Instant) {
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
            Phase::Review { .. } => {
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
                centered_text(
                    painter,
                    band.center(),
                    "Press again for another round",
                    0.045 * h,
                    Color32::WHITE,
                    0.95 * screen.width(),
                );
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

    /// The warnings and the save problem, stacked at the top of the screen.
    fn layout_banners(
        &self,
        painter: &Painter,
        screen: Rect,
    ) -> Vec<(Rect, Arc<egui::Galley>, Color32, Color32)> {
        let size = (0.024 * screen.height()).round().max(1.0);
        let padding = (size * 0.4).round();
        let saving = self.save_problem.iter().map(|problem| {
            (
                format!("Photos are NOT being saved: {problem}"),
                ERROR_RED,
                Color32::WHITE,
            )
        });
        let warnings = self
            .warnings
            .iter()
            .map(|warning| (warning.clone(), WARNING_YELLOW, Color32::BLACK));
        let mut top = screen.top();
        saving
            .chain(warnings)
            .map(|(text, fill, color)| {
                let galley = painter.layout(
                    text,
                    FontId::proportional(size),
                    color,
                    screen.width() - 4.0 * padding,
                );
                let rect = Rect::from_min_size(
                    pos2(screen.left(), top),
                    vec2(screen.width(), galley.size().y + 2.0 * padding),
                );
                top = rect.bottom();
                (rect, galley, fill, color)
            })
            .collect()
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

impl eframe::App for PhotoboothApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let (status, has_frame) = self.observe_camera(&ctx, now);
        let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));

        // 1. Input.
        let input = read_input(&ctx);
        if input.quit {
            if self.quit_guard.press(now) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                self.show_toast("Press Esc again to quit", false, INFO_TOAST, now);
            }
        }
        if input.toggle_fullscreen {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!fullscreen));
        }
        let failed = matches!(status, CameraStatus::Failed { .. });
        if input.next_camera {
            self.switch_to_next_camera(&ctx, now);
        } else if (input.retry && !matches!(status, CameraStatus::Starting))
            || (input.trigger && failed)
        {
            self.restart_camera(&ctx, &status);
        } else if input.trigger && trigger_allowed(&status, has_frame) {
            self.booth.press(now);
        }

        // 2. Auto-retry.
        if failed && now.saturating_duration_since(self.camera_started_at) >= AUTO_RETRY {
            self.restart_camera(&ctx, &status);
        }
        let (status, _) = self.observe_camera(&ctx, now);

        // 3. Background results.
        self.handle_reports(&ctx, now);

        // 4. The session.
        if let Some(Action::TakePhoto { shot }) = self.booth.tick(now) {
            self.take_photo(&ctx, shot, &status, now);
        }

        // 5 and 6. The preview was uploaded by `observe_camera`; paint.
        self.paint(ui.painter(), ui.max_rect(), &status, now);

        if fullscreen {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        if self.booth.phase() != Phase::Idle {
            ctx.request_repaint();
        }
        ctx.request_repaint_after(MIN_REPAINT);
    }

    /// Lets photos and prints that are still being saved finish first.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let still_running = wait_for_jobs(&mut self.jobs, Instant::now() + EXIT_WAIT);
        if still_running > 0 {
            log::warn!("Quit while {still_running} photo or print job(s) were still running");
        }
    }
}

fn read_input(ctx: &egui::Context) -> Input {
    ctx.input(|i| {
        let mut input = Input {
            trigger: i.pointer.primary_pressed(),
            ..Input::default()
        };
        for event in &i.events {
            if let egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                ..
            } = event
            {
                match key {
                    Key::Escape => input.quit = true,
                    Key::F11 => input.toggle_fullscreen = true,
                    Key::C => input.next_camera = true,
                    Key::R => input.retry = true,
                    key if TRIGGER_KEYS.contains(key) => input.trigger = true,
                    _ => {}
                }
            }
        }
        input
    })
}

/// Uploads `picture` into `slot`, reusing its texture.
fn set_picture(slot: &mut Option<Picture>, ctx: &egui::Context, name: &str, picture: &RgbImage) {
    let image = texture_image(picture, ctx.input(|i| i.max_texture_side));
    let (width, height) = picture.dimensions();
    match slot {
        Some(existing) => {
            existing.texture.set(image, TextureOptions::LINEAR);
            existing.width = width;
            existing.height = height;
        }
        None => {
            *slot = Some(Picture {
                texture: ctx.load_texture(name, image, TextureOptions::LINEAR),
                width,
                height,
            });
        }
    }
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

fn font(size: f32) -> FontId {
    FontId::proportional(size.round().max(1.0))
}

/// Paints `text` centered on `center`, wrapped at `max_width`.
fn centered_text(
    painter: &Painter,
    center: Pos2,
    text: impl Into<String>,
    size: f32,
    color: Color32,
    max_width: f32,
) -> Rect {
    let galley = painter.layout(text.into(), font(size), color, max_width);
    let rect = Align2::CENTER_CENTER.anchor_size(center, galley.size());
    painter.galley(rect.min, galley, color);
    rect
}

/// Paints `text` on a rounded box centered on `center`.
fn label(
    painter: &Painter,
    center: Pos2,
    text: &str,
    size: f32,
    color: Color32,
    fill: Color32,
    max_width: f32,
) {
    let padding = (size * 0.4).round();
    let galley = painter.layout(
        text.to_owned(),
        font(size),
        color,
        max_width - 2.0 * padding,
    );
    let rect = Align2::CENTER_CENTER.anchor_size(center, galley.size());
    painter.rect_filled(rect.expand(padding), padding, fill);
    painter.galley(rect.min, galley, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    #[test]
    fn fit_rect_letterboxes_wide_image_in_square_area() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        assert_eq!(
            fit_rect(vec2(200.0, 100.0), area),
            Rect::from_min_size(pos2(0.0, 25.0), vec2(100.0, 50.0))
        );
    }

    #[test]
    fn fit_rect_pillarboxes_tall_image_in_wide_area() {
        let area = Rect::from_min_size(pos2(10.0, 0.0), vec2(200.0, 100.0));
        assert_eq!(
            fit_rect(vec2(50.0, 100.0), area),
            Rect::from_min_size(pos2(85.0, 0.0), vec2(50.0, 100.0))
        );
    }

    #[test]
    fn fit_rect_same_aspect_fills_area() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0));
        assert_eq!(fit_rect(vec2(1280.0, 720.0), area), area);
    }

    #[test]
    fn fit_rect_ignores_empty_images() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        assert_eq!(fit_rect(vec2(0.0, 100.0), area), area);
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
    fn quit_needs_two_presses_close_together() {
        let (mut g, t0) = (QuitGuard::default(), Instant::now());
        assert!(!g.press(t0));
        assert!(g.press(t0 + Duration::from_millis(1500)));
        let mut g = QuitGuard::default();
        assert!(!g.press(t0));
        assert!(!g.press(t0 + Duration::from_secs(3)));
        assert!(g.press(t0 + Duration::from_secs(4)));
    }
    #[test]
    fn a_running_camera_that_goes_quiet_counts_as_failed() {
        let running = CameraStatus::Running {
            description: "cam".into(),
        };
        assert_eq!(
            effective_status(running.clone(), Duration::from_secs(1)),
            running
        );
        assert_eq!(
            effective_status(running, STALL_TIMEOUT),
            CameraStatus::Failed {
                reason: "The camera stopped sending pictures.".into()
            }
        );
        assert_eq!(
            effective_status(
                CameraStatus::Starting,
                STALL_TIMEOUT + Duration::from_secs(1)
            ),
            CameraStatus::Starting
        );
    }

    #[test]
    fn a_camera_that_never_starts_counts_as_failed() {
        assert_eq!(
            effective_status(
                CameraStatus::Starting,
                START_TIMEOUT - Duration::from_secs(1)
            ),
            CameraStatus::Starting
        );
        assert_eq!(
            effective_status(CameraStatus::Starting, START_TIMEOUT),
            CameraStatus::Failed {
                reason: "The camera did not start.".into()
            }
        );
    }

    #[test]
    fn the_next_format_is_tried_only_when_a_stream_never_showed_a_picture() {
        // Opened, but no picture ever came: the format is the likely problem.
        assert_eq!(format_skip_after_failure(0, true, false), 1);
        // Pictures came, then it failed (unplugged): keep the format.
        assert_eq!(format_skip_after_failure(1, true, true), 1);
        // It could not open (missing or busy): keep the format.
        assert_eq!(format_skip_after_failure(1, false, false), 1);
    }

    #[test]
    fn oversized_pictures_are_shrunk_to_fit_a_texture() {
        let picture = RgbImage::from_pixel(100, 50, image::Rgb([1, 2, 3]));
        assert_eq!(texture_image(&picture, 40).resolution(), [40, 20]);
        assert_eq!(texture_image(&picture, 4096).resolution(), [100, 50]);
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
    #[test]
    fn a_retry_keeps_showing_the_failure() {
        let reason = Some("unplugged".to_string());
        assert_eq!(
            shown_status(CameraStatus::Starting, &reason),
            CameraStatus::Failed {
                reason: "unplugged".into()
            }
        );
        assert_eq!(
            shown_status(CameraStatus::Starting, &None),
            CameraStatus::Starting
        );
        let running = CameraStatus::Running {
            description: "cam".into(),
        };
        assert_eq!(shown_status(running.clone(), &reason), running);
    }
    #[test]
    fn quitting_waits_for_saves_but_not_forever() {
        let quick = thread::spawn(|| thread::sleep(Duration::from_millis(50)));
        let mut jobs = vec![quick];
        assert_eq!(
            wait_for_jobs(&mut jobs, Instant::now() + Duration::from_secs(5)),
            0
        );
        let stuck = thread::spawn(|| thread::sleep(Duration::from_secs(3)));
        let mut jobs = vec![stuck];
        let start = Instant::now();
        assert_eq!(
            wait_for_jobs(&mut jobs, start + Duration::from_millis(100)),
            1
        );
        assert!(start.elapsed() < Duration::from_secs(1));
    }
}
