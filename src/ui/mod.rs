//! The photobooth's screens: the event screen, where the operator sets up the
//! event, and the booth screen, where guests take their photos.

use std::path::{self, Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate, NaiveDateTime};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CursorIcon, FontId, Key, Painter, PointerButton, Pos2, Rect,
    TextureHandle, TextureOptions, Vec2, ViewportCommand, pos2, vec2,
};
use image::RgbImage;
use image::imageops::{self, FilterType};

use crate::camera::webcam::list_cameras;
use crate::camera::{CameraChoice, CameraHandle, CameraStatus, next_camera, opener_for};
use crate::config::{self, Config};
use crate::event::{Background, back_to_event_screen, event_day};
use crate::print::compose::{EventText, compose_print, cover_crop};
use crate::print::layout::Layout;
use crate::print::printer::{
    PrintTarget, TestPrintEnd, print_error_message, print_target, send_print,
};
use crate::print::printers::{PRINTERS_FILE, PrinterSettings, Unsaved};
use crate::print::text::FONT;
use crate::program::{
    self, CheckMessage, ProgramFiles, Startup, check_message, check_program, seal_of_file,
    version_text,
};
use crate::repair::run_repair;
use crate::session::{Action, Booth, Phase};
use crate::sound;
use crate::storage::{self, CleanupReport, PHOTO_QUALITY};

mod backdrop;
mod booth_screen;
mod event_screen;
mod keyboard;
mod maintenance;
mod print_color;
mod print_margins;
mod touch;
mod widgets;
mod window;
use booth_screen::{
    Answer, CornerHint, CornerHold, Hold, Scenery, answer_question, booth_accepts_press,
    corner_spot, question_layout, sound_for, trigger_allowed,
};
use event_screen::EventScreen;
use maintenance::{
    LEFTOVER_GAP, MaintenancePanel, PanelAction, PanelPage, ProgramJob, RepairEvent, check_failure,
    show_panel,
};
use print_color::{ColorAction, TestPrint, cover_after_switch, show_color_panel};
use print_margins::{MarginsAction, show_margins_panel};
use touch::{Presses, Touches};
pub use window::viewport;
use window::{fullscreen_commands, loosen_taps, window_line};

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

/// The button on both screens that does what C does: it tries the next
/// camera (spec decision 16).
const TRY_ANOTHER_CAMERA: &str = "Probar otra cámara";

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
/// The booth screen's toast for the first Esc.
const ESC_TO_MENU: &str = "Presiona Esc otra vez para volver al menú";
const LONG_TOAST: Duration = Duration::from_secs(8);
/// The screen is redrawn at least this often, for timers and messages.
const MIN_REPAINT: Duration = Duration::from_millis(250);
/// How long quitting waits for photos and prints that are still being saved.
const EXIT_WAIT: Duration = Duration::from_secs(10);

const ERROR_RED: Color32 = Color32::from_rgb(200, 30, 30);
const WARNING_YELLOW: Color32 = Color32::from_rgb(250, 204, 21);
/// egui's default fonts with Crimson Pro first, so every text on screen is in
/// it; egui's own fonts stay after it for characters it lacks.
pub fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Crimson Pro".to_owned(),
        Arc::new(egui::FontData::from_static(FONT)),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "Crimson Pro".to_owned());
    fonts
}

const SOFT_WHITE: Color32 = Color32::from_rgb(190, 190, 190);

/// The largest rectangle with the image's shape that fits in `area`, centered.
pub fn fit_rect(image_size: Vec2, area: Rect) -> Rect {
    if image_size.x <= 0.0 || image_size.y <= 0.0 {
        return area;
    }
    let scale = (area.width() / image_size.x).min(area.height() / image_size.y);
    Rect::from_center_size(area.center(), image_size * scale)
}

/// The zoom that makes a window of `window_px` pixels measure at least
/// 1280 x 720 points with the mockups' proportions: `min(width / 1280,
/// height / 720)`, never below 0.5 (a minimized window).
pub fn ui_scale(window_px: Vec2) -> f32 {
    (window_px.x / 1280.0).min(window_px.y / 720.0).max(0.5)
}

/// Sets egui's zoom to [`ui_scale`] of the window, so both screens can use
/// the mockups' numbers as points.
fn fit_zoom(ctx: &egui::Context) {
    let window_px = ctx.content_rect().size() * ctx.pixels_per_point();
    let zoom = ui_scale(window_px) / ctx.native_pixels_per_point().unwrap_or(1.0);
    if (zoom - ctx.zoom_factor()).abs() > 0.001 {
        ctx.set_zoom_factor(zoom);
    }
}

/// The camera's state as the screen treats it, after `quiet_for` without
/// news from it: a running camera that sent nothing new for
/// [`STALL_TIMEOUT`], or one still starting after [`START_TIMEOUT`], counts
/// as failed.
pub fn effective_status(status: CameraStatus, quiet_for: Duration) -> CameraStatus {
    match status {
        CameraStatus::Running { .. } if quiet_for >= STALL_TIMEOUT => CameraStatus::Failed {
            reason: "La cámara dejó de enviar imágenes.".into(),
        },
        CameraStatus::Starting if quiet_for >= START_TIMEOUT => CameraStatus::Failed {
            reason: "La cámara no arrancó.".into(),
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
        /// The print is being sent to a printer or command.
        sending: bool,
    },
    /// The result of sending the print of session `session`; `Err` holds the
    /// whole message to show.
    Printed {
        session: u64,
        result: Result<(), String>,
    },
    /// The template of the event screen's choice number `generation`, or why
    /// it could not be used.
    TemplateLoaded {
        generation: u64,
        layout: Result<Arc<Layout>, String>,
    },
    /// The print preview for the template of choice number `generation`.
    PreviewReady {
        generation: u64,
        image: ColorImage,
    },
    /// The templates folder could not be opened; the whole message to show.
    FolderFailed(String),
    /// The printer's maintenance could not be opened; the whole message to
    /// show.
    MaintenanceFailed(String),
    /// How the test print on «Color de la impresión» ended.
    TestPrinted(TestPrintEnd),
    /// What "Revisar el programa" found.
    ProgramChecked(CheckMessage),
    /// What the startup job found and did.
    ProgramStartup(Startup),
    /// The reinstall ended: the program's new file, or the whole message to
    /// show.
    Reinstalled(Result<PathBuf, String>),
    /// A try at the leftover files ended; whether one is still there.
    LeftoversTried(bool),
    /// The Windows repair started, ended or could not start.
    Repair(RepairEvent),
    /// The cleanup of old photo folders ended.
    CleanedUp(CleanupReport),
    /// The curtain's fabric, closed and open, drawn for a screen of `size`
    /// pixels.
    CurtainDrawn {
        size: [u32; 2],
        fabric: [ColorImage; 2],
    },
}

/// How far the print of a session has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintState {
    Composing,
    Sending,
    Printed,
    Saved,
    Failed(String),
}

/// The print state of one session; reports of other sessions are ignored.
pub struct PrintProgress {
    session: u64,
    state: PrintState,
}

impl PrintProgress {
    pub fn new(session: u64) -> PrintProgress {
        PrintProgress {
            session,
            state: PrintState::Composing,
        }
    }

    /// Takes `state` if it is about this session; false otherwise.
    pub fn update(&mut self, session: u64, state: PrintState) -> bool {
        if session != self.session {
            return false;
        }
        self.state = state;
        true
    }

    pub fn state(&self) -> &PrintState {
        &self.state
    }

    /// The line to show under the time bar, and whether it is an error.
    pub fn status_text(&self) -> Option<(String, bool)> {
        match &self.state {
            PrintState::Composing => None,
            PrintState::Sending => Some(("Enviando a la impresora…".into(), false)),
            PrintState::Printed => Some(("¡Listo! Recoge tu foto en la impresora.".into(), false)),
            PrintState::Saved => Some(("Tu foto quedó guardada.".into(), false)),
            PrintState::Failed(message) => Some((message.clone(), true)),
        }
    }
}

/// Whether "Procesando…" shows a print failure, so that it is not a red
/// message as well: a failure of the `current` session (the one whose print
/// state the screen keeps) while the booth is in "Procesando…" or in the
/// pause after the last of its `shots` photos, which leads into it. A
/// release build often composes the print during that pause.
pub fn failure_shown_on_processing(current: bool, phase: Phase, shots: u32) -> bool {
    current
        && match phase {
            Phase::Captured { shot, .. } => shot >= shots,
            Phase::Processing { .. } => true,
            Phase::Idle | Phase::Countdown { .. } => false,
        }
}

/// Everything about the running event that the booth needs.
#[derive(Clone)]
pub struct EventSetup {
    pub layout: Arc<Layout>,
    pub text: EventText,
    pub printer: Option<String>,
    pub event_day: NaiveDate,
    pub background: Background,
}

impl EventSetup {
    /// The included template, no text, no chosen printer, the day `now` is in.
    pub fn default_for(now: NaiveDateTime) -> EventSetup {
        EventSetup {
            layout: Arc::new(Layout::included()),
            text: EventText::default(),
            printer: None,
            event_day: event_day(now),
            background: Background::default(),
        }
    }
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

/// What the keyboard and the pointer did this frame.
#[derive(Default)]
struct Input {
    quit: bool,
    toggle_fullscreen: bool,
    next_camera: bool,
    retry: bool,
    /// A trigger key: the guest button.
    trigger_key: bool,
    /// Where the primary button went down this frame, if it did; kept when
    /// it was let go in the same frame, as a quick tap on a touchscreen is.
    press: Option<Pos2>,
    /// Where the pointer is; in the frame a touch ends, where it ended.
    pointer: Option<Pos2>,
    /// Whether the primary button is down.
    down: bool,
    /// The presses for the on-screen keyboard: every finger's, and the
    /// mouse's (see [`Touches`]).
    presses: Presses,
}

/// What the presses and the guest button asked for on the booth screen this
/// frame.
struct BoothInput {
    /// The corner hold, whose ring shows.
    hold: Hold,
    /// Photos, or a retry of a camera that is not working.
    photos: bool,
    /// The next camera: "Probar otra cámara" was pressed.
    next_camera: bool,
}

/// Which screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// The operator sets up the event.
    Event,
    /// The guests take their photos.
    Booth,
}

pub struct PhotoboothApp {
    config: Config,
    warnings: Vec<String>,
    setup: EventSetup,
    output_dir: PathBuf,
    choice: CameraChoice,
    camera: Option<CameraHandle>,
    /// How far down its list of picture formats the webcam starts.
    format_skip: usize,
    camera_started_at: Instant,
    last_camera_activity: Instant,
    seen_running: bool,
    logged_status: Option<CameraStatus>,
    /// The last fullscreen state written to the log (see `log_window`).
    logged_fullscreen: Option<bool>,
    /// Why the camera failed, while it is being tried again.
    previous_failure: Option<String>,
    booth: Booth,
    screen: Screen,
    event: EventScreen,
    /// When "Comenzar evento" was pressed, for [`booth_screen::ENTRY_GRACE`].
    entered_booth_at: Instant,
    /// The operator's hold on the booth screen's top-right corner.
    corner: CornerHold,
    /// The hint about the corner, for a few seconds after "Comenzar evento".
    hint: CornerHint,
    /// When the question "¿Volver al menú?" opened, while it is
    /// open.
    question: Option<Instant>,
    /// The wall-clock time of the last start of the event or of a session.
    last_activity: NaiveDateTime,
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
    /// One texture per photo of the current session, in the order taken.
    shot_pictures: Vec<Picture>,
    progress: Option<PrintProgress>,
    save_problem: Option<String>,
    toast: Option<Toast>,
    /// The booth screen's background: the curtain's textures, the confetti
    /// and the fireworks.
    scenery: Scenery,
    /// The margins and the colors of each printer, from `impresoras.toml`.
    printers: PrinterSettings,
    /// The last change of a margin (or of the colors) could not be saved: it
    /// applies until the program closes, and the panel says so until a save
    /// succeeds.
    unsaved: Unsaved,
    /// The "Configuración" panel on the event screen.
    panel: MaintenancePanel,
    /// Where the test print, shared by «Color de la impresión» and «Márgenes de
    /// la impresión», is.
    test_print: TestPrint,
    /// The panel switched pages and a cover takes stray presses until they are
    /// quiet (see `cover_after_switch`).
    panel_shield: bool,
    /// Where the program and its backup are, or why that is not known.
    program: Result<ProgramFiles, String>,
    /// The fingers on the screen, to tell which presses count.
    touches: Touches,
}

impl PhotoboothApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config: Config,
        warnings: Vec<String>,
        choice: CameraChoice,
    ) -> PhotoboothApp {
        let output_dir =
            path::absolute(&config.output_dir).unwrap_or_else(|_| config.output_dir.clone());
        let templates_dir =
            path::absolute(&config.templates_dir).unwrap_or_else(|_| config.templates_dir.clone());
        let wall_clock = Local::now().naive_local();
        let setup = EventSetup::default_for(wall_clock);
        let event = EventScreen::new(templates_dir, setup.layout.clone());
        let (reports_tx, reports) = mpsc::channel();
        let now = Instant::now();
        let program = ProgramFiles::current();
        let version = match &program {
            Ok(files) => match seal_of_file(&files.running) {
                Ok(seal) => seal.map(|seal| version_text(&seal.version)),
                Err(e) => {
                    log::warn!("Could not read the program's version: {e}");
                    None
                }
            },
            Err(e) => {
                log::warn!("Could not find the program's own file: {e}");
                None
            }
        };
        let (printers, printer_warnings) = PrinterSettings::load(Path::new(PRINTERS_FILE));
        for warning in &printer_warnings {
            log::warn!("{warning}");
        }
        let mut app = PhotoboothApp {
            booth: Booth::new(
                setup.layout.shots(),
                config.countdown(),
                config.processing(),
            ),
            config,
            warnings,
            setup,
            output_dir,
            choice,
            camera: None,
            format_skip: 0,
            camera_started_at: now,
            last_camera_activity: now,
            seen_running: false,
            logged_status: None,
            logged_fullscreen: None,
            previous_failure: None,
            screen: Screen::Event,
            event,
            entered_booth_at: now,
            corner: CornerHold::default(),
            hint: CornerHint::default(),
            question: None,
            last_activity: wall_clock,
            quit_guard: QuitGuard::default(),
            session: None,
            sessions_started: 0,
            reports_tx,
            reports,
            jobs: Vec::new(),
            preview: None,
            preview_seq: None,
            captured: None,
            shot_pictures: Vec::new(),
            progress: None,
            print: None,
            save_problem: None,
            toast: None,
            scenery: Scenery::new(),
            printers,
            unsaved: Unsaved::default(),
            panel: MaintenancePanel::new(version),
            test_print: TestPrint::Ready,
            panel_shield: false,
            program,
            touches: Touches::default(),
        };
        cc.egui_ctx.set_fonts(fonts());
        cc.egui_ctx.all_styles_mut(widgets::style);
        loosen_taps(&cc.egui_ctx);
        app.start_camera(&cc.egui_ctx);
        app.restore_last_event(&cc.egui_ctx);
        app.start_program_startup(&cc.egui_ctx);
        app
    }

    /// Logs what the window is each time its fullscreen state is known to
    /// change, so a log shows the real size.
    fn log_window(&mut self, ctx: &egui::Context) {
        let Some(full) = ctx.input(|i| i.viewport().fullscreen) else {
            return;
        };
        if self.logged_fullscreen != Some(full) {
            let size_px = ctx.content_rect().size() * ctx.pixels_per_point();
            log::info!("{}", window_line(size_px, full));
            self.logged_fullscreen = Some(full);
        }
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

    /// C, or "Probar otra cámara": the next camera in the list starts, and a
    /// message says which one, or that there is no other.
    fn switch_to_next_camera(&mut self, ctx: &egui::Context, now: Instant) {
        log::info!("Looking for another camera");
        let CameraChoice::Webcam {
            index,
            width,
            height,
        } = self.choice
        else {
            self.show_toast(
                "Está activa la imagen de prueba. Abre la app sin --test-pattern para usar una cámara.",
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
            return self.show_toast("No se encontró otra cámara", false, INFO_TOAST, now);
        };
        let text = format!(
            "Cámara {index}: {name}. Para empezar con ella la próxima vez, pon camera_index = {index} en {file}.",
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
    /// `Err` says why the thread could not start.
    fn spawn_job(
        &mut self,
        ctx: &egui::Context,
        name: &str,
        job: impl FnOnce(&dyn Fn(Report)) + Send + 'static,
    ) -> Result<(), String> {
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
            Ok(handle) => {
                self.jobs.push(handle);
                Ok(())
            }
            Err(e) => {
                log::error!("Could not start the {name} job: {e}");
                Err(e.to_string())
            }
        }
    }

    /// Like [`Self::spawn_job`], but the thread is not kept in `jobs`, so
    /// quitting does not wait for it (the repair can take hours).
    fn spawn_detached(
        &self,
        ctx: &egui::Context,
        name: &str,
        job: impl FnOnce(&dyn Fn(Report)) + Send + 'static,
    ) -> Result<(), String> {
        let (sender, repaint) = (self.reports_tx.clone(), ctx.clone());
        let report = move |report: Report| {
            let _ = sender.send(report);
            repaint.request_repaint();
        };
        thread::Builder::new()
            .name(name.into())
            .spawn(move || job(&report))
            .map(drop)
            .map_err(|e| {
                log::error!("Could not start the {name} thread: {e}");
                e.to_string()
            })
    }

    /// Opens the "Configuración" panel. The form lets go of the keyboard
    /// first, so Tab reaches the panel's first button.
    fn open_maintenance(&mut self, ctx: &egui::Context) {
        self.event.close_keyboard();
        ctx.memory_mut(|memory| memory.stop_text_input());
        self.panel.open();
    }

    /// Shows the panel while it is open and does what the operator asked.
    fn show_maintenance(&mut self, ctx: &egui::Context, screen: Rect, presses: &Presses) {
        if self.panel.is_open() {
            match self.panel.page() {
                PanelPage::Colors => self.show_color_page(ctx, screen),
                PanelPage::Margins => self.show_margins_page(ctx, screen),
                PanelPage::Configuracion => self.show_configuration(ctx, screen),
            }
        }
        if self.panel_shield {
            self.panel_shield = cover_after_switch(ctx, screen, presses);
        }
    }

    /// The color page: one step of a value, the test print, or back.
    fn show_color_page(&mut self, ctx: &egui::Context, screen: Rect) {
        let Some(view) = self.color_view() else {
            self.panel.back();
            return;
        };
        match show_color_panel(ctx, screen, &view) {
            Some(ColorAction::Down(which)) => self.step_color(which, -1),
            Some(ColorAction::Up(which)) => self.step_color(which, 1),
            Some(ColorAction::Test) => self.start_test_print(ctx),
            Some(ColorAction::Back) => {
                self.panel.back();
                self.panel_shield = true;
            }
            None => {}
        }
    }

    /// The margins page: one step of a side, the test print, or back.
    fn show_margins_page(&mut self, ctx: &egui::Context, screen: Rect) {
        let Some(view) = self.margins_view() else {
            self.panel.back();
            return;
        };
        match show_margins_panel(ctx, screen, &view, self.print_preview()) {
            Some(MarginsAction::Down(side)) => self.step_margin(side, -1),
            Some(MarginsAction::Up(side)) => self.step_margin(side, 1),
            Some(MarginsAction::Test) => self.start_test_print(ctx),
            Some(MarginsAction::Back) => {
                self.panel.back();
                self.panel_shield = true;
            }
            None => {}
        }
    }

    /// «Configuración» itself.
    fn show_configuration(&mut self, ctx: &egui::Context, screen: Rect) {
        let view = self.panel.view(cfg!(windows));
        match show_panel(ctx, screen, &view, &self.printer_view()) {
            Some(PanelAction::Colors) => {
                self.panel.show(PanelPage::Colors);
                self.test_print.reopened();
                self.panel_shield = true;
            }
            Some(PanelAction::Margins) => {
                self.panel.show(PanelPage::Margins);
                self.test_print.reopened();
                self.panel_shield = true;
            }
            Some(PanelAction::PrinterMaintenance) => self.open_printer_maintenance(ctx),
            Some(PanelAction::Check) => self.check_program(ctx),
            Some(PanelAction::Reinstall) => self.reinstall_program(ctx),
            Some(PanelAction::Repair) => self.panel.repair_pressed(),
            Some(PanelAction::CancelRepair) => self.panel.repair_cancelled(),
            Some(PanelAction::StartRepair) => self.start_repair(ctx),
            Some(PanelAction::Close) if self.panel.close() => {
                ctx.memory_mut(|memory| memory.stop_text_input());
            }
            Some(PanelAction::Close) | None => {}
        }
    }

    /// "Revisar el programa": the check runs in the background, once at a time.
    fn check_program(&mut self, ctx: &egui::Context) {
        let files = match &self.program {
            Ok(files) => files.clone(),
            Err(e) => {
                self.panel.checked(check_failure(e));
                return;
            }
        };
        if !self.panel.start(ProgramJob::Check) {
            return;
        }
        log::info!("Checking the program");
        let spawned = self.spawn_job(ctx, "program check", move |report| {
            let checked = check_program(&files);
            report(Report::ProgramChecked(check_message(
                &checked,
                files.as_backup,
                cfg!(windows),
            )));
        });
        if let Err(e) = spawned {
            self.panel.checked(check_failure(&e));
            self.panel.finished(ProgramJob::Check);
        }
    }

    /// "Empezar la reparación": the repair runs in its own window; this
    /// thread only waits for it.
    fn start_repair(&mut self, ctx: &egui::Context) {
        if !self.panel.repair_confirmed() {
            return;
        }
        log::info!("Starting the Windows repair");
        let spawned = self.spawn_detached(ctx, "windows repair", move |report| {
            let result = run_repair(|| report(Report::Repair(RepairEvent::Started)));
            report(Report::Repair(RepairEvent::ended(result)));
        });
        if let Err(e) = spawned {
            self.panel.repair_event(RepairEvent::Failed(e));
        }
    }

    /// The repair's thread reported: the booth steps aside while the repair's
    /// window is open and comes back when it ends.
    fn repair_reported(&mut self, ctx: &egui::Context, event: RepairEvent) {
        log::info!("Windows repair: {event:?}");
        if event == RepairEvent::Started {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        self.panel.repair_event(event);
    }

    /// The startup job: the leftovers, then the backup.
    fn start_program_startup(&mut self, ctx: &egui::Context) {
        let Ok(files) = &self.program else {
            return;
        };
        let files = files.clone();
        if !self.panel.start(ProgramJob::Startup) {
            return;
        }
        let spawned = self.spawn_job(ctx, "program startup", move |report| {
            report(Report::ProgramStartup(program::startup(&files)));
        });
        if let Err(e) = spawned {
            log::warn!("The program's startup job did not start: {e}");
            self.panel.finished(ProgramJob::Startup);
        }
    }

    /// Tries the leftover files again when one is still there and it is time.
    fn try_leftovers(&mut self, ctx: &egui::Context, now: Instant) {
        if !self.panel.leftover_try_due(now) {
            return;
        }
        let Ok(files) = &self.program else {
            return;
        };
        let files = files.clone();
        if !self.panel.start(ProgramJob::Leftovers) {
            return;
        }
        let spawned = self.spawn_job(ctx, "program leftovers", move |report| {
            report(Report::LeftoversTried(program::delete_leftovers(&files)));
        });
        if let Err(e) = spawned {
            log::warn!("The leftovers job did not start: {e}");
            self.panel.finished(ProgramJob::Leftovers);
            self.leftovers_recorded(ctx, true, now);
        }
    }

    /// Records a try at the leftovers; the next one is due in a few seconds.
    fn leftovers_recorded(&mut self, ctx: &egui::Context, left: bool, now: Instant) {
        self.panel.leftovers_tried(left, now);
        if left {
            ctx.request_repaint_after(LEFTOVER_GAP);
        }
    }

    /// "Reinstalar el programa": the reinstall runs in the background.
    fn reinstall_program(&mut self, ctx: &egui::Context) {
        let Ok(files) = &self.program else {
            return;
        };
        let files = files.clone();
        if !self.panel.start(ProgramJob::Reinstall) {
            return;
        }
        log::info!("Reinstalling the program");
        let spawned = self.spawn_job(ctx, "program reinstall", move |report| {
            report(Report::Reinstalled(program::reinstall(&files)));
        });
        if let Err(e) = spawned {
            self.panel
                .reinstall_failed(program::reinstall_failed(&e, true));
            self.panel.finished(ProgramJob::Reinstall);
        }
    }

    /// The reinstall ended: close this program and open the new one, or say
    /// why not.
    fn reinstalled(&mut self, ctx: &egui::Context, result: Result<PathBuf, String>) {
        let target = match result {
            Ok(target) => target,
            Err(message) => {
                log::warn!("The reinstall failed: {message}");
                self.panel.reinstall_failed(message);
                self.panel.finished(ProgramJob::Reinstall);
                return;
            }
        };
        log::info!("Reinstalled the program as {}", target.display());
        // The new program needs the camera.
        self.stop_camera();
        match program::start_program(&target) {
            Ok(()) => {
                log::info!("Started the reinstalled program; closing this one");
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Err(e) => {
                log::warn!("Could not start the reinstalled program: {e}");
                self.panel.not_reopened();
                self.panel.finished(ProgramJob::Reinstall);
                self.start_camera(ctx);
            }
        }
    }

    /// Back to the event screen: the booth stops and the session in progress
    /// is dropped; its photos and print keep saving. The question closes and
    /// a hold on the corner is dropped.
    fn leave_booth(&mut self, ctx: &egui::Context) {
        log::info!("Back to the event screen");
        self.screen = Screen::Event;
        self.booth.reset();
        self.session = None;
        self.quit_guard = QuitGuard::default();
        self.question = None;
        self.corner = CornerHold::default();
        self.hint.end();
        self.clear_info_toast();
        self.event.reopen();
        ctx.request_repaint();
    }

    /// The presses and the guest button on the booth screen (spec decision
    /// 16). While the question is open they only answer it: "Volver al
    /// menú" leaves the booth, and the other answers close it.
    /// Otherwise the hold on the corner goes on and may open the question; a
    /// press on "Probar otra cámara" asks for the next camera; and a press
    /// elsewhere, a short tap in the corner or a trigger key asks for photos.
    fn booth_input(
        &mut self,
        ctx: &egui::Context,
        screen: Rect,
        input: &Input,
        status: &CameraStatus,
        now: Instant,
    ) -> BoothInput {
        let mut asked = BoothInput {
            hold: Hold::Nothing,
            photos: false,
            next_camera: false,
        };
        if self.screen != Screen::Booth {
            // A second Esc left the booth this frame.
            return asked;
        }
        if let Some(opened) = self.question {
            let layout = question_layout(screen);
            match answer_question(&layout, input.press, input.trigger_key, opened, now) {
                Answer::Back => {
                    log::info!("Volver al menú was pressed");
                    self.leave_booth(ctx);
                }
                Answer::Stay => {
                    log::info!("The question closed; the event goes on");
                    self.question = None;
                }
                Answer::None => {}
            }
            return asked;
        }
        let spot = corner_spot(screen);
        let pointer = input.press.or(input.pointer);
        asked.hold = self
            .corner
            .update(spot, pointer, input.down, input.press.is_some(), now);
        if asked.hold == Hold::Ask {
            log::info!("The corner was held: asking whether to go back to the event screen");
            self.question = Some(now);
            return asked;
        }
        let button = self.booth_camera_button(screen, status);
        asked.next_camera = input
            .press
            .zip(button)
            .is_some_and(|(press, button)| button.contains(press));
        let elsewhere = input.press.is_some_and(|press| !spot.contains(press));
        asked.photos =
            input.trigger_key || (elsewhere && !asked.next_camera) || asked.hold == Hold::Tap;
        asked
    }

    /// Removes a message that is not an error, which belongs to the screen
    /// that is going away.
    fn clear_info_toast(&mut self) {
        if self.toast.as_ref().is_some_and(|toast| !toast.error) {
            self.toast = None;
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
                    sending,
                } => {
                    if self
                        .session
                        .as_ref()
                        .is_some_and(|current| current.id == session)
                    {
                        set_picture(&mut self.print, ctx, "print", &print);
                    }
                    let state = match saved {
                        Ok(file_name) => {
                            self.save_problem = None;
                            log::info!("Print saved as {file_name}; sending: {sending}");
                            if sending {
                                PrintState::Sending
                            } else {
                                PrintState::Saved
                            }
                        }
                        Err(reason) => {
                            self.save_problem = Some(reason.clone());
                            PrintState::Failed(format!("No se pudo guardar la impresión: {reason}"))
                        }
                    };
                    self.apply_print_state(session, state, now);
                }
                Report::Printed { session, result } => {
                    let state = match result {
                        Ok(()) => {
                            log::info!("Print of session {session} was sent");
                            PrintState::Printed
                        }
                        Err(message) => PrintState::Failed(message),
                    };
                    self.apply_print_state(session, state, now);
                }
                Report::TemplateLoaded { generation, layout } => {
                    self.template_loaded(generation, layout)
                }
                Report::PreviewReady { generation, image } => {
                    self.preview_ready(ctx, generation, image)
                }
                Report::FolderFailed(message) => self.folder_failed(message),
                Report::MaintenanceFailed(message) => self.maintenance_failed(message),
                Report::TestPrinted(end) => self.test_print.end(end),
                Report::ProgramChecked(message) => {
                    for (line, _) in &message.lines {
                        log::info!("Program check: {line}");
                    }
                    self.panel.checked(message);
                    self.panel.finished(ProgramJob::Check);
                }
                Report::ProgramStartup(startup) => {
                    self.panel.finished(ProgramJob::Startup);
                    if let Some(note) = startup.note {
                        self.event.add_note(note);
                    }
                    match &startup.backup {
                        Some(Ok(())) => log::info!("The program's backup is up to date"),
                        Some(Err(e)) => log::warn!("The program's backup was not made: {e}"),
                        None => {}
                    }
                    self.leftovers_recorded(ctx, startup.leftovers, now);
                }
                Report::Reinstalled(result) => self.reinstalled(ctx, result),
                Report::LeftoversTried(left) => {
                    self.panel.finished(ProgramJob::Leftovers);
                    self.leftovers_recorded(ctx, left, now);
                }
                Report::Repair(event) => self.repair_reported(ctx, event),
                Report::CleanedUp(report) => self.cleanup_finished(report),
                Report::CurtainDrawn { size, fabric } => self.curtain_drawn(ctx, size, fabric),
            }
        }
    }

    /// Records the print state of `session`. A failure becomes a red message
    /// unless "Procesando…" shows it ([`failure_shown_on_processing`]).
    fn apply_print_state(&mut self, session: u64, state: PrintState, now: Instant) {
        let current = self.progress.as_mut().is_some_and(|progress| {
            let updated = progress.update(session, state.clone());
            if updated {
                log::info!("Print of session {session}: {:?}", progress.state());
            }
            updated
        });
        let shown = failure_shown_on_processing(current, self.booth.phase(), self.booth.shots());
        if let (PrintState::Failed(message), false) = (state, shown) {
            self.show_toast(message, true, LONG_TOAST, now);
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
                format!("Las fotos NO se están guardando: {problem}"),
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
}

impl eframe::App for PhotoboothApp {
    /// Background results are handled here, not in `ui`: eframe runs `logic`
    /// on every pass, also while the window is minimized (the repair's
    /// restore command must reach it), and runs `ui` only when it is shown.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        self.handle_reports(ctx, now);
        self.try_leftovers(ctx, now);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        fit_zoom(&ctx);
        self.log_window(&ctx);
        let now = Instant::now();
        let (status, has_frame) = self.observe_camera(&ctx, now);
        let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));

        // 1. Input. On the event screen the keyboard and the pointer belong
        // to the form: trigger keys and taps never start a session there, and
        // the camera keys only work while nothing has the keyboard. Esc that
        // closes the template list does not count towards quitting. On the
        // booth screen, see `booth_input`.
        let popup_open = egui::Popup::is_any_open(&ctx);
        let keyboard_free = !ctx.egui_wants_keyboard_input();
        let input = read_input(&ctx, &mut self.touches, now);
        let failed = matches!(status, CameraStatus::Failed { .. });
        let retry = input.retry && !matches!(status, CameraStatus::Starting);
        // The panel's Esc closes the panel (see `show_panel`), and while it is
        // open the form's keys are not the operator's.
        let panel_open = self.panel.is_open();
        let hold = match self.screen {
            Screen::Event => {
                if input.quit && !popup_open && !panel_open {
                    if self.quit_guard.press(now) {
                        log::info!("Esc was pressed twice; closing");
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    } else {
                        self.show_toast("Presiona Esc otra vez para salir", false, INFO_TOAST, now);
                    }
                }
                if keyboard_free && !panel_open {
                    if input.toggle_fullscreen {
                        for command in fullscreen_commands(fullscreen, ctx.zoom_factor()) {
                            ctx.send_viewport_cmd(command);
                        }
                    }
                    if input.next_camera {
                        self.switch_to_next_camera(&ctx, now);
                    } else if retry {
                        self.restart_camera(&ctx, &status);
                    }
                }
                Hold::Nothing
            }
            Screen::Booth => {
                if input.quit {
                    if self.quit_guard.press(now) {
                        self.leave_booth(&ctx);
                    } else {
                        self.show_toast(ESC_TO_MENU, false, INFO_TOAST, now);
                    }
                }
                if input.toggle_fullscreen {
                    for command in fullscreen_commands(fullscreen, ctx.zoom_factor()) {
                        ctx.send_viewport_cmd(command);
                    }
                }
                let asked = self.booth_input(&ctx, ui.max_rect(), &input, &status, now);
                let trigger = asked.photos && booth_accepts_press(self.entered_booth_at, now);
                let mut started = false;
                if input.next_camera || asked.next_camera {
                    self.switch_to_next_camera(&ctx, now);
                } else if retry || (trigger && failed) {
                    self.restart_camera(&ctx, &status);
                } else if trigger && trigger_allowed(&status, has_frame) && self.booth.press(now) {
                    started = true;
                    self.last_activity = Local::now().naive_local();
                }
                let in_corner = input
                    .press
                    .is_some_and(|press| corner_spot(ui.max_rect()).contains(press));
                self.hint
                    .update(now, in_corner, started, self.question.is_some());
                asked.hold
            }
        };

        // 2. Auto-retry.
        if failed && now.saturating_duration_since(self.camera_started_at) >= AUTO_RETRY {
            self.restart_camera(&ctx, &status);
        }
        let (status, _) = self.observe_camera(&ctx, now);

        // 3. The session.
        if let Some(action) = self.booth.tick(now) {
            if self.config.sound {
                sound::play(sound_for(action));
            }
            if let Action::TakePhoto { shot } = action {
                self.take_photo(&ctx, shot, &status, now);
            }
        }
        if self.screen == Screen::Booth
            && self.booth.phase() == Phase::Idle
            && back_to_event_screen(
                self.setup.event_day,
                self.last_activity,
                Local::now().naive_local(),
            )
        {
            log::info!("A new event day started while the booth was idle");
            self.event.new_day();
            self.leave_booth(&ctx);
        }

        // 5 and 6. The preview was uploaded by `observe_camera`; paint.
        match self.screen {
            Screen::Event => self.show_event_screen(ui, &status, &input.presses, now),
            Screen::Booth => {
                let screen = ui.max_rect();
                self.update_scenery(&ctx, screen, now);
                self.paint_booth(ui.painter(), screen, &status, hold, now);
            }
        }

        // The question is the operator's, who may have only a mouse.
        if fullscreen && self.screen == Screen::Booth && self.question.is_none() {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        // A session, the corner's ring and the question's time limit go on
        // without other input.
        if self.booth.phase() != Phase::Idle
            || self.corner.running()
            || self.question.is_some()
            || self.hint.since().is_some()
        {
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

/// What this frame's events asked for; `touches` follows the fingers.
fn read_input(ctx: &egui::Context, touches: &mut Touches, now: Instant) -> Input {
    ctx.input(|i| {
        let mut input = Input {
            pointer: i.pointer.interact_pos(),
            down: i.pointer.primary_down(),
            presses: touches.read(&i.events, now),
            ..Input::default()
        };
        for event in &i.events {
            match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => match key {
                    Key::Escape => input.quit = true,
                    Key::F11 => input.toggle_fullscreen = true,
                    Key::C => input.next_camera = true,
                    Key::R => input.retry = true,
                    key if TRIGGER_KEYS.contains(key) => input.trigger_key = true,
                    _ => {}
                },
                egui::Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } => {
                    input.press = input.press.or(Some(*pos));
                }
                _ => {}
            }
        }
        input
    })
}

/// Uploads `picture` into `slot`, reusing its texture.
fn set_picture(slot: &mut Option<Picture>, ctx: &egui::Context, name: &str, picture: &RgbImage) {
    let image = texture_image(picture, ctx.input(|i| i.max_texture_side));
    upload(slot, ctx, name, image, picture.dimensions());
}

/// Uploads `image` into `slot`, reusing its texture; `(width, height)` is the
/// size of the picture it shows.
fn upload(
    slot: &mut Option<Picture>,
    ctx: &egui::Context,
    name: &str,
    image: ColorImage,
    (width, height): (u32, u32),
) {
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

fn font(size: f32) -> FontId {
    FontId::proportional(size.round().max(1.0))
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
    let (pos, galley) = label_box(painter, center, text, size, color, fill, max_width);
    painter.galley(pos, galley, color);
}

/// Paints the rounded box of a [`label`] and returns its text, laid out, and
/// where the text goes.
fn label_box(
    painter: &Painter,
    center: Pos2,
    text: &str,
    size: f32,
    color: Color32,
    fill: Color32,
    max_width: f32,
) -> (Pos2, Arc<egui::Galley>) {
    let padding = (size * 0.4).round();
    let galley = painter.layout(
        text.to_owned(),
        font(size),
        color,
        max_width - 2.0 * padding,
    );
    let rect = Align2::CENTER_CENTER.anchor_size(center, galley.size());
    painter.rect_filled(rect.expand(padding), padding, fill);
    (rect.min, galley)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Background;
    use chrono::NaiveDate;
    use egui::{pos2, vec2};

    #[test]
    fn the_esc_toast_names_the_menu() {
        assert_eq!(ESC_TO_MENU, "Presiona Esc otra vez para volver al menú");
    }

    #[test]
    fn print_progress_ignores_other_sessions() {
        let mut progress = PrintProgress::new(2);
        assert!(!progress.update(1, PrintState::Failed("vieja".into())));
        assert_eq!(
            (progress.state(), progress.status_text()),
            (&PrintState::Composing, None)
        );
        assert!(progress.update(2, PrintState::Sending));
        assert_eq!(
            progress.status_text(),
            Some(("Enviando a la impresora…".into(), false))
        );
        progress.update(2, PrintState::Printed);
        assert_eq!(
            progress.status_text(),
            Some(("¡Listo! Recoge tu foto en la impresora.".into(), false))
        );
        progress.update(2, PrintState::Saved);
        assert_eq!(
            progress.status_text(),
            Some(("Tu foto quedó guardada.".into(), false))
        );
        progress.update(2, PrintState::Failed("No se pudo imprimir".into()));
        assert_eq!(
            progress.status_text(),
            Some(("No se pudo imprimir".into(), true))
        );
    }

    #[test]
    fn print_failures_are_toasted_unless_procesando_shows_them() {
        let t0 = Instant::now();
        let captured = |shot| Phase::Captured {
            shot,
            started_at: t0,
        };
        let processing = Phase::Processing { started_at: t0 };
        let next_countdown = Phase::Countdown {
            shot: 1,
            started_at: t0,
        };
        // (the current session's, phase, photos per session, shown on it)
        let cases = [
            // The last photo's pause leads into "Procesando…"; a release
            // build has often composed the print by then.
            (true, captured(3), 3, true),
            (true, processing, 3, true),
            (true, captured(1), 1, true),
            // Another session's.
            (false, processing, 3, false),
            (false, captured(3), 3, false),
            // After "Procesando…" ended, or back on the event screen.
            (true, Phase::Idle, 3, false),
            // During the next session's countdown, before its first photo.
            (true, next_countdown, 3, false),
            // An earlier photo's pause leads into a countdown.
            (true, captured(2), 3, false),
        ];
        for (current, phase, shots, shown) in cases {
            assert_eq!(
                failure_shown_on_processing(current, phase, shots),
                shown,
                "{current}, {phase:?}, {shots} photos"
            );
        }
    }

    #[test]
    fn the_default_setup_uses_the_included_template_and_the_event_day() {
        let setup = EventSetup::default_for(
            NaiveDate::from_ymd_opt(2026, 12, 5)
                .unwrap()
                .and_hms_opt(3, 0, 0)
                .unwrap(),
        );
        assert_eq!(
            setup.event_day,
            NaiveDate::from_ymd_opt(2026, 12, 4).unwrap()
        );
        assert_eq!(
            (
                setup.layout.shots(),
                setup.text.clone(),
                setup.printer.clone(),
                setup.background
            ),
            (3, EventText::default(), None, Background::RedCurtain)
        );
    }

    #[test]
    fn the_screens_use_crimson_pro_first() {
        let fonts = fonts();
        let proportional = &fonts.families[&egui::FontFamily::Proportional];
        assert_eq!(proportional[0], "Crimson Pro");
        assert!(proportional.len() > 1, "egui's fonts stay as fallbacks");
        assert!(fonts.font_data.contains_key("Crimson Pro"));
    }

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
                reason: "La cámara dejó de enviar imágenes.".into()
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
                reason: "La cámara no arrancó.".into()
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
    fn the_screens_scale_to_the_window() {
        assert_eq!(
            [
                ui_scale(vec2(1920.0, 1080.0)),
                ui_scale(vec2(1280.0, 720.0)),
                ui_scale(vec2(1024.0, 768.0)),
                ui_scale(vec2(0.0, 0.0))
            ],
            [1.5, 1.0, 0.8, 0.5]
        );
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
