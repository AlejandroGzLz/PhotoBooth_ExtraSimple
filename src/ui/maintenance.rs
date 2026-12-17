//! The «Configuración» panel on the event screen. «Impresora»: the chosen
//! printer's maintenance. «Programa»: which buttons are
//! enabled, which texts show, one program job at a time, the repair's
//! confirmation and its events, and the leftover retries. Then the panel's
//! layout and its drawing, whose pieces (the frame, the title, the rows, the
//! button at the bottom right and the sizes) «Color de la impresión»
//! (`print_color.rs`) and «Márgenes de la impresión» (`print_margins.rs`), the
//! panel's two other pages, share.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Frame, Galley, Id, Modal, Order, Rect, Sense, Stroke,
    StrokeKind, Ui, Vec2, epaint::Shadow, pos2, text::LayoutJob, text::TextFormat,
    text::TextWrapping, vec2,
};

use super::booth_screen::DIM;
use super::event_screen::{CAMERA_READY, ERROR, NOTE};
use super::font;
use super::widgets::{GOLD, GROUND, IVORY, gold_button, outline_button_enabled};
use crate::print::printer::PrintTarget;
use crate::program::{CheckMessage, Tone};
use crate::repair::RepairError;

pub const CHECK_PROMPT: &str = "Revisa que el programa y su respaldo no estén dañados.";
pub const CHECKING: &str = "Revisando…";
pub const REINSTALL_TEXT: &str = "El programa se cerrará y se abrirá de nuevo. Las fotos, las plantillas y los ajustes no se tocan.";
pub const REINSTALLING: &str = "Reinstalando…";
pub const NOT_REOPENED: &str = "El programa quedó reinstalado, pero no se pudo abrir: cierra este programa y abre photobooth.exe con doble clic.";
pub const REPAIR_TEXT: &str = "Repara los archivos dañados de Windows con DISM y SFC. Tarda de 30 a 90 minutos o más y necesita internet.";
pub const REPAIR_CONFIRM: &str = "No uses la cabina mientras tanto y no apagues la computadora. Windows te pedirá permiso. Al terminar, reinicia la computadora.";
pub const REPAIR_RUNNING: &str =
    "La reparación está corriendo en la ventana «Reparar Windows». No apagues la computadora.";
pub const REPAIR_ENDED: &str =
    "Se cerró la ventana de la reparación. Si llegó a «Listo», reinicia la computadora.";
pub const REPAIR_REFUSED: &str = "Windows no dio permiso, así que la reparación no empezó.";

pub const NO_PRINTER_TEXT: &str = "No hay una impresora elegida. Elige una en la pantalla del evento para ajustar sus márgenes y su color.";
pub const COMMAND_TEXT: &str = "Se imprime con el comando de impresión de photobooth.toml, así que los márgenes y el color no aplican.";
pub const QUICK_CLEANING_TIP: &str = "Limpieza rápida sin computadora: mantén presionado el botón REANUDAR/CANCELAR de la impresora y suéltalo cuando la luz de alarma parpadee 1 vez.";

/// How many times the leftovers are tried in all (the startup job's try is the first).
const LEFTOVER_TRIES: u32 = 12;
/// The wait between two tries.
pub(super) const LEFTOVER_GAP: Duration = Duration::from_secs(5);

/// The jobs on the program's files; only one runs at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramJob {
    Startup,
    Check,
    Reinstall,
    Leftovers,
}

/// What the repair's thread reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepairEvent {
    Started,
    Ended,
    Refused,
    Failed(String),
}

impl RepairEvent {
    /// How the repair ended, as an event.
    pub fn ended(result: Result<(), RepairError>) -> RepairEvent {
        match result {
            Ok(()) => RepairEvent::Ended,
            Err(RepairError::Refused) => RepairEvent::Refused,
            Err(RepairError::Failed(reason)) => RepairEvent::Failed(reason),
        }
    }
}

/// A button and the text beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub enabled: bool,
    pub lines: Vec<(String, Tone)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairView {
    pub button: Button,
    /// Whether the two confirmation buttons show.
    pub confirm: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelView {
    pub version: Option<String>,
    pub check: Button,
    pub reinstall: Option<Button>,
    pub repair: Option<RepairView>,
    pub can_close: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RepairStage {
    Idle,
    /// The confirmation shows.
    Asking,
    /// Confirmed; the caller is starting the repair.
    Starting,
    Running,
}

/// The pages of the panel; each one replaces the others on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelPage {
    Configuracion,
    /// «Color de la impresión».
    Colors,
    /// «Márgenes de la impresión».
    Margins,
}

pub struct MaintenancePanel {
    version: Option<String>,
    open: bool,
    /// The page that shows.
    page: PanelPage,
    job: Option<ProgramJob>,
    result: Option<Vec<(String, Tone)>>,
    offer: bool,
    reinstall_failure: Option<String>,
    repair: RepairStage,
    repair_note: Option<(String, Tone)>,
    leftover_tries: u32,
    leftover_left: bool,
    last_try: Option<Instant>,
}

fn one(text: impl Into<String>, tone: Tone) -> Vec<(String, Tone)> {
    vec![(text.into(), tone)]
}

impl MaintenancePanel {
    /// `version` is the version line as shown, `None` for an unsealed program.
    pub fn new(version: Option<String>) -> MaintenancePanel {
        MaintenancePanel {
            version,
            open: false,
            page: PanelPage::Configuracion,
            job: None,
            result: None,
            offer: false,
            reinstall_failure: None,
            repair: RepairStage::Idle,
            repair_note: None,
            leftover_tries: 0,
            leftover_left: false,
            last_try: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the panel on «Configuración».
    pub fn open(&mut self) {
        self.open = true;
        self.page = PanelPage::Configuracion;
    }

    /// Switches to another page; the panel stays open.
    pub fn show(&mut self, page: PanelPage) {
        self.page = page;
    }

    /// Back from a page to «Configuración».
    pub fn back(&mut self) {
        self.page = PanelPage::Configuracion;
    }

    pub fn page(&self) -> PanelPage {
        self.page
    }

    /// Closes the panel; refused (`false`) while a reinstall runs.
    pub fn close(&mut self) -> bool {
        if self.job == Some(ProgramJob::Reinstall) {
            return false;
        }
        self.open = false;
        true
    }

    /// Starts a program job; `false`, changing nothing, while another runs.
    pub fn start(&mut self, job: ProgramJob) -> bool {
        if self.job.is_some() {
            return false;
        }
        self.job = Some(job);
        match job {
            ProgramJob::Check => {
                self.result = None;
                self.offer = false;
                self.reinstall_failure = None;
            }
            ProgramJob::Reinstall => self.reinstall_failure = None,
            ProgramJob::Startup | ProgramJob::Leftovers => {}
        }
        true
    }

    pub fn finished(&mut self, job: ProgramJob) {
        if self.job == Some(job) {
            self.job = None;
        }
    }

    pub fn checked(&mut self, message: CheckMessage) {
        self.result = Some(message.lines);
        self.offer = message.offer_reinstall;
        self.reinstall_failure = None;
    }

    /// The reinstall failed: its message replaces the reinstall's text.
    pub fn reinstall_failed(&mut self, message: String) {
        self.reinstall_failure = Some(message);
    }

    /// The program was reinstalled but did not open again.
    pub fn not_reopened(&mut self) {
        self.result = Some(one(NOT_REOPENED, Tone::Problem));
        self.offer = false;
        self.reinstall_failure = None;
    }

    pub fn repair_pressed(&mut self) {
        if self.repair == RepairStage::Idle {
            self.repair = RepairStage::Asking;
        }
    }

    pub fn repair_cancelled(&mut self) {
        if self.repair == RepairStage::Asking {
            self.repair = RepairStage::Idle;
        }
    }

    /// `true` once per confirmation; the caller then starts the repair.
    pub fn repair_confirmed(&mut self) -> bool {
        if self.repair != RepairStage::Asking {
            return false;
        }
        self.repair = RepairStage::Starting;
        self.repair_note = None;
        true
    }

    /// Any event but `Started` also opens the panel, so its message shows.
    pub fn repair_event(&mut self, event: RepairEvent) {
        let note = match event {
            RepairEvent::Started => {
                self.repair = RepairStage::Running;
                return;
            }
            RepairEvent::Ended => (REPAIR_ENDED.to_string(), Tone::Note),
            RepairEvent::Refused => (REPAIR_REFUSED.to_string(), Tone::Problem),
            RepairEvent::Failed(reason) => (
                format!("No se pudo empezar la reparación: {reason}."),
                Tone::Problem,
            ),
        };
        self.repair = RepairStage::Idle;
        self.repair_note = Some(note);
        self.open = true;
    }

    /// Records a try of the leftovers and whether something is still there.
    pub fn leftovers_tried(&mut self, left: bool, now: Instant) {
        self.leftover_tries += 1;
        self.leftover_left = left;
        self.last_try = Some(now);
    }

    pub fn leftover_try_due(&self, now: Instant) -> bool {
        self.leftover_left
            && self.leftover_tries < LEFTOVER_TRIES
            && self.job.is_none()
            && self
                .last_try
                .is_some_and(|last| now.saturating_duration_since(last) >= LEFTOVER_GAP)
    }

    /// What the panel shows; the repair only on Windows.
    pub fn view(&self, windows: bool) -> PanelView {
        let idle = self.job.is_none();
        let check_lines = if self.job == Some(ProgramJob::Check) {
            one(CHECKING, Tone::Note)
        } else {
            self.result
                .clone()
                .unwrap_or_else(|| one(CHECK_PROMPT, Tone::Note))
        };
        let reinstall = self.offer.then(|| Button {
            enabled: idle,
            lines: if self.job == Some(ProgramJob::Reinstall) {
                one(REINSTALLING, Tone::Note)
            } else if let Some(failure) = &self.reinstall_failure {
                one(failure.clone(), Tone::Problem)
            } else {
                one(REINSTALL_TEXT, Tone::Note)
            },
        });
        let repair = windows.then(|| {
            let (enabled, lines) = match self.repair {
                RepairStage::Asking => (false, one(REPAIR_CONFIRM, Tone::Note)),
                RepairStage::Starting => (false, one(REPAIR_TEXT, Tone::Note)),
                RepairStage::Running => (false, one(REPAIR_RUNNING, Tone::Note)),
                RepairStage::Idle => (
                    true,
                    match &self.repair_note {
                        Some((text, tone)) => one(text.clone(), *tone),
                        None => one(REPAIR_TEXT, Tone::Note),
                    },
                ),
            };
            RepairView {
                button: Button { enabled, lines },
                confirm: self.repair == RepairStage::Asking,
            }
        });
        PanelView {
            version: self.version.clone(),
            check: Button {
                enabled: idle,
                lines: check_lines,
            },
            reinstall,
            repair,
            can_close: self.job != Some(ProgramJob::Reinstall),
        }
    }
}

/// The result when the check could not run: only a problem, no offer.
pub fn check_failure(reason: &str) -> CheckMessage {
    CheckMessage {
        lines: vec![(
            format!("No se pudo revisar el programa: {reason}."),
            Tone::Problem,
        )],
        offer_reinstall: false,
    }
}

/// Where the prints go, as «Impresora» tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrinterChoice {
    /// A printer chosen on the event screen, with no print command: its name
    /// shows.
    Printer(String),
    /// «No imprimir» is chosen.
    NoPrinter,
    /// The print command of `photobooth.toml` wins over the chosen printer.
    Command,
}

/// The choice as the event screen's choice and the print command leave it.
pub fn printer_choice(target: &PrintTarget) -> PrinterChoice {
    match target {
        PrintTarget::Printer(name) => PrinterChoice::Printer(name.clone()),
        PrintTarget::Nowhere => PrinterChoice::NoPrinter,
        PrintTarget::Command(_) => PrinterChoice::Command,
    }
}

impl PrinterChoice {
    /// The text that says why there is nothing to adjust, shown as a note;
    /// none for a printer.
    pub fn text(&self) -> Option<&'static str> {
        match self {
            PrinterChoice::Printer(_) => None,
            PrinterChoice::NoPrinter => Some(NO_PRINTER_TEXT),
            PrinterChoice::Command => Some(COMMAND_TEXT),
        }
    }
}

/// What «Impresora» shows; it comes from the event screen, not from the
/// panel's jobs.
#[derive(Debug, Clone, PartialEq)]
pub struct PrinterView {
    pub choice: PrinterChoice,
    /// Whether «Mantenimiento de la impresora» and the tip show (Windows).
    pub maintenance: bool,
    /// Why the printer's maintenance did not open.
    pub maintenance_error: Option<String>,
}

// The look of `Configuracion.dc.html`, in points.
pub const PANEL_WIDTH: f32 = 1232.0;
pub const PADDING_X: f32 = 36.0;
pub const PADDING_Y: f32 = 28.0;
/// Between the title and the columns, and between the columns and «Cerrar».
pub const GAP: f32 = 20.0;
pub const COLUMN_GAP: f32 = 40.0;
pub const PRINTER_WIDTH: f32 = 360.0;
pub const PROGRAM_WIDTH: f32 = 760.0;
/// «Programa»'s buttons, with their texts `TEXT_GAP` beside them.
pub const BUTTON_WIDTH: f32 = 260.0;
pub const TEXT_GAP: f32 = 20.0;
pub const TEXT_WIDTH: f32 = 480.0;
/// Between the items of a column.
pub const ITEM_GAP: f32 = 14.0;
/// Between «Programa»'s rows.
pub const ROW_GAP: f32 = 16.0;
pub const BUTTON_HEIGHT: f32 = 64.0;
/// One row of Crimson Pro in egui at 40, 28, 22 and 20 points.
pub const TITLE_HEIGHT: f32 = 44.0;
pub const HEADING_HEIGHT: f32 = 31.0;
pub const NAME_HEIGHT: f32 = 24.0;
pub const VERSION_HEIGHT: f32 = 22.0;
/// Between the items of a row of [`row_items`].
pub const MARGIN_GAP: f32 = 10.0;
/// «Cancelar», beside «Empezar la reparación».
pub const SHORT_BUTTON_WIDTH: f32 = 200.0;
pub const CLOSE_WIDTH: f32 = 120.0;
/// The most rows a text takes before «…»: the check's and the printer
/// maintenance's error take more than the others.
pub const TEXT_ROWS: usize = 4;
pub const CHECK_ROWS: usize = 5;
pub const ERROR_ROWS: usize = 5;
/// The columns' headings.
const HEADING: Color32 = Color32::from_rgb(0xE8, 0xCD, 0x86);

pub fn tone_color(tone: Tone) -> Color32 {
    match tone {
        Tone::Good => CAMERA_READY,
        Tone::Problem => ERROR,
        Tone::Note => NOTE,
    }
}

/// `lines` one under the other in their tones: 20 points, `width` wide, at
/// most `max_rows` rows and then "…".
pub fn text_galley(
    painter: &egui::Painter,
    lines: &[(String, Tone)],
    width: f32,
    max_rows: usize,
) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    job.wrap.max_rows = max_rows;
    job.wrap.overflow_character = Some('…');
    for (index, (text, tone)) in lines.iter().enumerate() {
        let text = if index + 1 < lines.len() {
            format!("{text}\n")
        } else {
            text.clone()
        };
        job.append(
            &text,
            0.0,
            TextFormat::simple(font(20.0), tone_color(*tone)),
        );
    }
    painter.layout_job(job)
}

/// The chosen printer's name: 22 points in ivory, on one row of
/// [`PRINTER_WIDTH`], a longer name ending in "…".
pub fn name_galley(painter: &egui::Painter, name: &str) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(name.to_string(), font(22.0), IVORY);
    // One row and "…", breaking anywhere, as egui advises for one row.
    job.wrap = TextWrapping::truncate_at_width(PRINTER_WIDTH);
    painter.layout_job(job)
}

/// Which rows show, with the texts' measured heights.
pub struct PanelParts {
    pub version: bool,
    pub check_text: f32,
    pub reinstall_text: Option<f32>,
    pub repair_text: Option<f32>,
    /// Whether the repair's two confirmation buttons show.
    pub confirm: bool,
    pub printer: PrinterParts,
}

/// Which of «Impresora»'s items show, with the texts' measured heights.
pub struct PrinterParts {
    /// A printer is chosen: its name shows.
    pub chosen: bool,
    /// The text that says why there is nothing to adjust; only without a
    /// printer, in the name's place.
    pub text: Option<f32>,
    /// «Mantenimiento de la impresora» and what goes under it (Windows).
    pub maintenance: Option<MaintenanceParts>,
}

/// The heights under «Mantenimiento de la impresora»: its error, if any, and
/// the tip.
pub struct MaintenanceParts {
    pub error: Option<f32>,
    pub tip: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanelLayout {
    pub panel: Rect,
    pub title: Rect,
    pub printer: PrinterLayout,
    pub program_heading: Rect,
    pub version: Option<Rect>,
    pub check: Rect,
    pub check_text: Rect,
    pub reinstall: Option<Rect>,
    pub reinstall_text: Option<Rect>,
    /// «Color de la impresión», in «Cerrar»'s row; only with a printer chosen.
    pub colors: Option<Rect>,
    /// «Márgenes de la impresión», beside «Color de la impresión».
    pub margins: Option<Rect>,
    pub repair: Option<Rect>,
    pub repair_text: Option<Rect>,
    pub start_repair: Option<Rect>,
    pub cancel_repair: Option<Rect>,
    pub close: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrinterLayout {
    pub heading: Rect,
    pub name: Option<Rect>,
    pub text: Option<Rect>,
    pub maintenance: Option<Rect>,
    pub error: Option<Rect>,
    pub tip: Option<Rect>,
}

impl PrinterLayout {
    fn translate(self, by: Vec2) -> PrinterLayout {
        let at = |r: Rect| r.translate(by);
        PrinterLayout {
            heading: at(self.heading),
            name: self.name.map(at),
            text: self.text.map(at),
            maintenance: self.maintenance.map(at),
            error: self.error.map(at),
            tip: self.tip.map(at),
        }
    }
}

/// Where everything goes: the panel centered on `screen`, the title, then
/// «Impresora» and «Programa» side by side, then «Cerrar» at the bottom
/// right, under the taller column.
pub fn panel_layout(screen: Rect, parts: &PanelParts) -> PanelLayout {
    // Positions relative to the panel's top-left corner.
    let rect = |x: f32, y: f32, width: f32, height: f32| {
        Rect::from_min_size(pos2(x, y), vec2(width, height))
    };
    let (title, top) = panel_top();
    let (printer, printer_bottom) = printer_layout(top, &parts.printer);

    let x = PADDING_X + PRINTER_WIDTH + COLUMN_GAP;
    let program_heading = rect(x, top, PROGRAM_WIDTH, HEADING_HEIGHT);
    let mut y = program_heading.bottom() + ITEM_GAP;
    let version = parts.version.then(|| {
        let version = rect(x, y, PROGRAM_WIDTH, VERSION_HEIGHT);
        y = version.bottom() + ITEM_GAP;
        version
    });
    let row = |text_height: f32, y: &mut f32| {
        let (button, text, height) = button_row(x, *y, text_height);
        *y += height + ROW_GAP;
        (button, text)
    };
    let (check, check_text) = row(parts.check_text, &mut y);
    let reinstall = parts.reinstall_text.map(|height| row(height, &mut y));
    let repair = parts.repair_text.map(|height| row(height, &mut y));
    let (start_repair, cancel_repair) = if parts.confirm {
        let start = rect(x, y, BUTTON_WIDTH, BUTTON_HEIGHT);
        let cancel = rect(
            x + BUTTON_WIDTH + TEXT_GAP,
            y,
            SHORT_BUTTON_WIDTH,
            BUTTON_HEIGHT,
        );
        y += BUTTON_HEIGHT + ROW_GAP;
        (Some(start), Some(cancel))
    } else {
        (None, None)
    };
    let program_bottom = y - ROW_GAP;

    let (close, panel) = panel_bottom(screen, printer_bottom.max(program_bottom));
    let colors = parts.printer.chosen.then(|| {
        Rect::from_min_size(
            pos2(PADDING_X, close.top()),
            vec2(PRINTER_WIDTH, BUTTON_HEIGHT),
        )
    });
    let margins = parts.printer.chosen.then(|| {
        Rect::from_min_size(
            pos2(PADDING_X + PRINTER_WIDTH + COLUMN_GAP, close.top()),
            vec2(PRINTER_WIDTH, BUTTON_HEIGHT),
        )
    });
    let origin = panel.min.to_vec2();
    let place = |r: Rect| r.translate(origin);
    PanelLayout {
        panel,
        title: place(title),
        printer: printer.translate(origin),
        program_heading: place(program_heading),
        version: version.map(place),
        check: place(check),
        check_text: place(check_text),
        reinstall: reinstall.map(|(button, _)| place(button)),
        reinstall_text: reinstall.map(|(_, text)| place(text)),
        colors: colors.map(place),
        margins: margins.map(place),
        repair: repair.map(|(button, _)| place(button)),
        repair_text: repair.map(|(_, text)| place(text)),
        start_repair: start_repair.map(place),
        cancel_repair: cancel_repair.map(place),
        close: place(close),
    }
}

/// «Impresora» from `top`, relative to the panel, and where it ends: its
/// items one under the other, `ITEM_GAP` apart.
fn printer_layout(top: f32, parts: &PrinterParts) -> (PrinterLayout, f32) {
    let mut y = top;
    let mut item = |height: f32| {
        let rect = Rect::from_min_size(pos2(PADDING_X, y), vec2(PRINTER_WIDTH, height));
        y = rect.bottom() + ITEM_GAP;
        rect
    };
    let heading = item(HEADING_HEIGHT);
    let name = parts.chosen.then(|| item(NAME_HEIGHT));
    let text = parts.text.map(&mut item);
    let (maintenance, error, tip) = match parts.maintenance {
        Some(MaintenanceParts { error, tip }) => {
            let button = item(BUTTON_HEIGHT);
            let error = error.map(&mut item);
            (Some(button), error, Some(item(tip)))
        }
        None => (None, None, None),
    };
    let layout = PrinterLayout {
        heading,
        name,
        text,
        maintenance,
        error,
        tip,
    };
    (layout, y - ITEM_GAP)
}

/// A row's four items, left to right, `MARGIN_GAP` apart, each as wide as
/// `widths` says and as tall as `row`: a label, «−», the value and «+».
/// «Color de la impresión»'s rows are made of them.
pub fn row_items(row: Rect, widths: [f32; 4]) -> [Rect; 4] {
    let mut x = row.left();
    widths.map(|width| {
        let item = Rect::from_min_size(pos2(x, row.top()), vec2(width, row.height()));
        x = item.right() + MARGIN_GAP;
        item
    })
}

/// A button at `x` and its text `TEXT_GAP` beside it, both centered on a row
/// from `top` as tall as the taller of the two: «Programa»'s rows and
/// «Imprimir prueba»'s. Returns the button, the text and the row's height.
pub fn button_row(x: f32, top: f32, text_height: f32) -> (Rect, Rect, f32) {
    let height = text_height.max(BUTTON_HEIGHT);
    let button = Rect::from_min_size(
        pos2(x, top + (height - BUTTON_HEIGHT) / 2.0),
        vec2(BUTTON_WIDTH, BUTTON_HEIGHT),
    );
    let text = Rect::from_min_size(
        pos2(
            x + BUTTON_WIDTH + TEXT_GAP,
            top + (height - text_height) / 2.0,
        ),
        vec2(TEXT_WIDTH, text_height),
    );
    (button, text, height)
}

/// A panel's title, relative to the panel's top-left corner, and where its
/// columns start, `GAP` under it.
pub fn panel_top() -> (Rect, f32) {
    let title = Rect::from_min_size(
        pos2(PADDING_X, PADDING_Y),
        vec2(PANEL_WIDTH - 2.0 * PADDING_X, TITLE_HEIGHT),
    );
    (title, title.bottom() + GAP)
}

/// A panel's bottom-right button («Cerrar», «Regresar») `GAP` under its
/// columns, which end at `bottom`, and the panel itself, `PADDING_Y` under
/// the button and centered on `screen`. The button is relative to the
/// panel's top-left corner, as `bottom` is; the panel is on the screen.
pub fn panel_bottom(screen: Rect, bottom: f32) -> (Rect, Rect) {
    let button = Rect::from_min_size(
        pos2(PANEL_WIDTH - PADDING_X - CLOSE_WIDTH, bottom + GAP),
        vec2(CLOSE_WIDTH, BUTTON_HEIGHT),
    );
    let size = vec2(PANEL_WIDTH, button.bottom() + PADDING_Y);
    (
        button,
        Rect::from_min_size(screen.center() - size / 2.0, size),
    )
}

/// What the operator did in the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelAction {
    /// «Mantenimiento de la impresora».
    PrinterMaintenance,
    /// «Color de la impresión».
    Colors,
    /// «Márgenes de la impresión».
    Margins,
    Check,
    Reinstall,
    /// "Reparar Windows": ask first.
    Repair,
    /// "Empezar la reparación".
    StartRepair,
    /// "Cancelar" the repair's question.
    CancelRepair,
    Close,
}

/// «Impresora»'s texts, laid out to be measured and drawn.
struct PrinterTexts {
    /// The chosen printer's name.
    name: Option<Arc<Galley>>,
    /// Why there is nothing to adjust, without a printer.
    text: Option<Arc<Galley>>,
    error: Option<Arc<Galley>>,
    tip: Option<Arc<Galley>>,
}

impl PrinterTexts {
    fn new(painter: &egui::Painter, printer: &PrinterView) -> PrinterTexts {
        let galley = |text: &str, tone: Tone, rows: usize| {
            text_galley(painter, &[(text.to_string(), tone)], PRINTER_WIDTH, rows)
        };
        let name = match &printer.choice {
            PrinterChoice::Printer(name) => Some(name_galley(painter, name)),
            PrinterChoice::NoPrinter | PrinterChoice::Command => None,
        };
        let error = printer
            .maintenance_error
            .as_deref()
            .filter(|_| printer.maintenance)
            .map(|error| galley(error, Tone::Problem, ERROR_ROWS));
        PrinterTexts {
            name,
            text: printer
                .choice
                .text()
                .map(|text| galley(text, Tone::Note, TEXT_ROWS)),
            error,
            tip: printer
                .maintenance
                .then(|| galley(QUICK_CLEANING_TIP, Tone::Note, TEXT_ROWS)),
        }
    }

    fn parts(&self) -> PrinterParts {
        PrinterParts {
            chosen: self.name.is_some(),
            text: self.text.as_ref().map(|text| text.size().y),
            maintenance: self.tip.as_ref().map(|tip| MaintenanceParts {
                error: self.error.as_ref().map(|error| error.size().y),
                tip: tip.size().y,
            }),
        }
    }
}

/// Shows the panel over the dimmed screen: the operator's tap outside it or
/// Esc closes it, as «Cerrar» does. Tab goes through «Impresora»'s buttons,
/// then «Programa»'s, then «Cerrar».
pub(super) fn show_panel(
    ctx: &egui::Context,
    screen: Rect,
    view: &PanelView,
    printer: &PrinterView,
) -> Option<PanelAction> {
    let measure = ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        Id::unique("panel text"),
    ));
    let printer_texts = PrinterTexts::new(&measure, printer);
    let check_text = text_galley(&measure, &view.check.lines, TEXT_WIDTH, CHECK_ROWS);
    let reinstall_text = view
        .reinstall
        .as_ref()
        .map(|button| text_galley(&measure, &button.lines, TEXT_WIDTH, TEXT_ROWS));
    let repair_text = view
        .repair
        .as_ref()
        .map(|repair| text_galley(&measure, &repair.button.lines, TEXT_WIDTH, TEXT_ROWS));
    let parts = PanelParts {
        version: view.version.is_some(),
        check_text: check_text.size().y,
        reinstall_text: reinstall_text.as_ref().map(|galley| galley.size().y),
        repair_text: repair_text.as_ref().map(|galley| galley.size().y),
        confirm: view.repair.as_ref().is_some_and(|repair| repair.confirm),
        printer: printer_texts.parts(),
    };
    let layout = panel_layout(screen, &parts);
    let id = panel_id();
    let (action, closing) = show_framed(ctx, screen, layout.panel, |ui, shift| {
        let at = |r: Rect| r.translate(shift);
        let painter = ui.painter();
        painter.text(
            at(layout.title).left_center(),
            Align2::LEFT_CENTER,
            "Configuración",
            font(40.0),
            IVORY,
        );
        for (rect, heading) in [
            (layout.printer.heading, "Impresora"),
            (layout.program_heading, "Programa"),
        ] {
            painter.text(
                at(rect).left_center(),
                Align2::LEFT_CENTER,
                heading,
                font(28.0),
                HEADING,
            );
        }
        let mut action = show_printer(ui, id, &layout.printer.translate(shift), printer_texts);
        if let Some(rect) = layout.colors {
            let colors = outline_button_enabled(
                ui,
                at(rect),
                id.with("colors"),
                "Color de la impresión",
                22.0,
                10.0,
                view.can_close,
            );
            if colors.clicked() {
                action = Some(PanelAction::Colors);
            }
        }
        if let Some(rect) = layout.margins {
            let margins = outline_button_enabled(
                ui,
                at(rect),
                id.with("margins"),
                "Márgenes de la impresión",
                22.0,
                10.0,
                view.can_close,
            );
            if margins.clicked() {
                action = Some(PanelAction::Margins);
            }
        }
        if let (Some(version), Some(rect)) = (&view.version, layout.version) {
            painter.text(
                at(rect).left_center(),
                Align2::LEFT_CENTER,
                version,
                font(20.0),
                NOTE,
            );
        }
        painter.galley(at(layout.check_text).min, check_text, NOTE);
        let check = outline_button_enabled(
            ui,
            at(layout.check),
            id.with("check"),
            "Revisar el programa",
            22.0,
            10.0,
            view.check.enabled,
        );
        if check.clicked() {
            action = Some(PanelAction::Check);
        }
        if let (Some(button), Some(rect), Some(text)) =
            (&view.reinstall, layout.reinstall, layout.reinstall_text)
        {
            if let Some(galley) = reinstall_text {
                painter.galley(at(text).min, galley, NOTE);
            }
            let reinstall = gold_button(
                ui,
                at(rect),
                id.with("reinstall"),
                "Reinstalar el programa",
                22.0,
                button.enabled,
            );
            if reinstall.clicked() {
                action = Some(PanelAction::Reinstall);
            }
        }
        if let (Some(repair), Some(rect), Some(text)) =
            (&view.repair, layout.repair, layout.repair_text)
        {
            if let Some(galley) = repair_text {
                painter.galley(at(text).min, galley, NOTE);
            }
            let button = outline_button_enabled(
                ui,
                at(rect),
                id.with("repair"),
                "Reparar Windows",
                22.0,
                10.0,
                repair.button.enabled,
            );
            if button.clicked() {
                action = Some(PanelAction::Repair);
            }
            if let (Some(start), Some(cancel)) = (layout.start_repair, layout.cancel_repair) {
                let start = gold_button(
                    ui,
                    at(start),
                    id.with("start repair"),
                    "Empezar la reparación",
                    22.0,
                    true,
                );
                if start.clicked() {
                    action = Some(PanelAction::StartRepair);
                }
                let cancel = outline_button_enabled(
                    ui,
                    at(cancel),
                    id.with("cancel repair"),
                    "Cancelar",
                    22.0,
                    10.0,
                    true,
                );
                if cancel.clicked() {
                    action = Some(PanelAction::CancelRepair);
                }
            }
        }
        let close = outline_button_enabled(
            ui,
            at(layout.close),
            id.with("close"),
            "Cerrar",
            22.0,
            10.0,
            view.can_close,
        );
        if close.clicked() {
            action = Some(PanelAction::Close);
        }
        action
    });
    action.or(closing.then_some(PanelAction::Close))
}

/// Draws «Impresora» under its heading, at `layout`, and makes its buttons:
/// «Mantenimiento de la impresora».
fn show_printer(
    ui: &Ui,
    id: Id,
    layout: &PrinterLayout,
    texts: PrinterTexts,
) -> Option<PanelAction> {
    let painter = ui.painter();
    let mut action = None;
    if let (Some(galley), Some(rect)) = (texts.name, layout.name) {
        let top_left = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
        painter.galley(top_left, galley, IVORY);
    }
    if let (Some(galley), Some(rect)) = (texts.text, layout.text) {
        painter.galley(rect.min, galley, NOTE);
    }
    if let Some(rect) = layout.maintenance {
        let maintenance = outline_button_enabled(
            ui,
            rect,
            id.with("printer maintenance"),
            "Mantenimiento de la impresora",
            22.0,
            10.0,
            true,
        );
        if maintenance.clicked() {
            action = Some(PanelAction::PrinterMaintenance);
        }
    }
    if let (Some(galley), Some(rect)) = (texts.error, layout.error) {
        painter.galley(rect.min, galley, ERROR);
    }
    if let (Some(galley), Some(rect)) = (texts.tip, layout.tip) {
        painter.galley(rect.min, galley, NOTE);
    }
    action
}

/// Draws a row of [`row_items`]: its label (22 points), then its steps.
/// Returns whether «−» and «+» were clicked. «Color de la impresión»'s rows
/// are drawn this way.
pub(super) fn show_stepper(
    ui: &Ui,
    items: [Rect; 4],
    ids: (Id, Id),
    label: &str,
    value: &str,
    enabled: (bool, bool),
) -> (bool, bool) {
    let [label_at, down_at, value_at, up_at] = items;
    ui.painter().text(
        label_at.left_center(),
        Align2::LEFT_CENTER,
        label,
        font(22.0),
        IVORY,
    );
    show_steps(ui, [down_at, value_at, up_at], ids, value, enabled)
}

/// Draws «−» (34 points), the value (26 points, centered) and «+», the
/// buttons enabled as `enabled` says, with the ids `ids`. Returns whether
/// «−» and «+» were clicked.
pub(super) fn show_steps(
    ui: &Ui,
    items: [Rect; 3],
    ids: (Id, Id),
    value: &str,
    enabled: (bool, bool),
) -> (bool, bool) {
    let [down_at, value_at, up_at] = items;
    let down = outline_button_enabled(ui, down_at, ids.0, "−", 34.0, 10.0, enabled.0);
    ui.painter().text(
        value_at.center(),
        Align2::CENTER_CENTER,
        value,
        font(26.0),
        IVORY,
    );
    let up = outline_button_enabled(ui, up_at, ids.1, "+", 34.0, 10.0, enabled.1);
    (down.clicked(), up.clicked())
}

/// The panel's id: its modal area's, whichever page shows, and the root of
/// «Configuración»'s buttons' ids.
fn panel_id() -> Id {
    Id::unique("maintenance panel")
}

/// Shows a page of the panel at `panel` over the dimmed `screen`, framed as
/// `Configuracion.dc.html` frames it: its fill, its gold border, its rounded
/// corners and its shadow. `contents` draws the rest, getting the shift from
/// `panel` to where egui put the panel. Also returns whether the panel should
/// close: Esc, or a tap outside it.
///
/// «Configuración», «Color de la impresión» and «Márgenes de la impresión» are
/// one modal area, so a switch between them shows the next page whole at once: egui fades an area
/// in when it was not shown the frame before, and lays a new one out unseen on
/// its first frame. Opening the panel still fades it in. egui does not keep
/// the area on the screen: it would go by the size of the page shown before
/// and move the next one for a frame. The layouts keep the panel on the
/// screen.
pub(super) fn show_framed<R>(
    ctx: &egui::Context,
    screen: Rect,
    panel: Rect,
    contents: impl FnOnce(&Ui, Vec2) -> R,
) -> (R, bool) {
    let id = panel_id();
    let area = Modal::default_area(id)
        .anchor(Align2::LEFT_TOP, panel.min - screen.min)
        .constrain(false);
    let modal = Modal::new(id)
        .backdrop_color(DIM)
        .frame(Frame::NONE)
        .area(area)
        .show(ctx, |ui| {
            // Takes the taps on the panel, so they are not taps on the backdrop.
            let (placed, _) = ui.allocate_exact_size(panel.size(), Sense::hover());
            let painter = ui.painter();
            let corner = CornerRadius::from(14.0);
            let shadow = Shadow {
                offset: [0, 18],
                blur: 50,
                spread: 0,
                color: Color32::from_black_alpha(166),
            };
            painter.add(shadow.as_shape(placed, corner));
            painter.rect(
                placed,
                corner,
                GROUND,
                Stroke::new(2.0, GOLD),
                StrokeKind::Inside,
            );
            contents(ui, placed.min - panel.min)
        });
    let closing = modal.should_close();
    (modal.inner, closing)
}

/// A painter that lays text out at `pixels_per_point`, for the tests of both
/// pages: 1.5 is the booth, whose 1920 × 1080 screen is zoomed to 1280 × 720
/// points. A new scale takes hold at the start of a pass, so one pass runs
/// first, and a galley shows it was laid out at that scale.
#[cfg(test)]
pub(super) fn painter_at(screen: Rect, pixels_per_point: f32) -> egui::Painter {
    let ctx = egui::Context::default();
    ctx.set_fonts(super::fonts());
    ctx.set_pixels_per_point(pixels_per_point);
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .drop_without_applying_deltas();
    let painter = egui::Painter::new(ctx, egui::LayerId::background(), screen);
    let galley = text_galley(&painter, &one(CHECKING, Tone::Note), TEXT_WIDTH, 1);
    assert_eq!(galley.pixels_per_point, pixels_per_point);
    painter
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program::{Checked, FileState, check_message};
    use eframe::egui::{LayerId, Painter, Pos2};

    fn text(text: &str, tone: Tone) -> Vec<(String, Tone)> {
        vec![(text.to_string(), tone)]
    }

    fn offer() -> CheckMessage {
        CheckMessage {
            lines: text("El programa está dañado.", Tone::Problem),
            offer_reinstall: true,
        }
    }

    #[test]
    fn only_one_program_job_runs_at_a_time() {
        let mut panel = MaintenancePanel::new(None);
        assert!(panel.start(ProgramJob::Startup));
        assert!(!panel.start(ProgramJob::Check));
        assert_eq!(
            panel.view(false).check,
            Button {
                enabled: false,
                lines: text(CHECK_PROMPT, Tone::Note)
            }
        );
        panel.finished(ProgramJob::Startup);
        assert!(panel.view(false).check.enabled);
        assert!(panel.start(ProgramJob::Check));
        assert!(!panel.start(ProgramJob::Check));
        assert_eq!(
            panel.view(false).check,
            Button {
                enabled: false,
                lines: text(CHECKING, Tone::Note)
            }
        );
    }

    #[test]
    fn a_check_shows_its_result_and_may_offer_the_reinstall() {
        let mut panel =
            MaintenancePanel::new(Some("Versión del 5 de diciembre de 2026 (5ad7492)".into()));
        panel.start(ProgramJob::Check);
        panel.checked(offer());
        panel.finished(ProgramJob::Check);
        let view = panel.view(false);
        assert_eq!(
            view.version.as_deref(),
            Some("Versión del 5 de diciembre de 2026 (5ad7492)")
        );
        assert_eq!(
            view.check,
            Button {
                enabled: true,
                lines: text("El programa está dañado.", Tone::Problem)
            }
        );
        assert_eq!(
            view.reinstall,
            Some(Button {
                enabled: true,
                lines: text(REINSTALL_TEXT, Tone::Note)
            })
        );
        panel.start(ProgramJob::Check);
        assert_eq!(panel.view(false).reinstall, None);
    }

    #[test]
    fn close_is_refused_while_reinstalling() {
        let mut panel = MaintenancePanel::new(None);
        panel.open();
        panel.start(ProgramJob::Check);
        panel.checked(offer());
        panel.finished(ProgramJob::Check);
        assert!(panel.start(ProgramJob::Reinstall));
        let view = panel.view(false);
        assert!(!view.can_close && !view.check.enabled);
        assert_eq!(
            view.reinstall,
            Some(Button {
                enabled: false,
                lines: text(REINSTALLING, Tone::Note)
            })
        );
        assert!(!panel.close() && panel.is_open());
        let failed = "No se pudo reinstalar el programa: x. Todo quedó como estaba.";
        panel.reinstall_failed(failed.into());
        panel.finished(ProgramJob::Reinstall);
        let view = panel.view(false);
        assert!(view.can_close);
        assert_eq!(
            view.reinstall,
            Some(Button {
                enabled: true,
                lines: text(failed, Tone::Problem)
            })
        );
        assert!(panel.close() && !panel.is_open());
    }

    #[test]
    fn a_reinstalled_program_that_did_not_open_says_so() {
        let mut panel = MaintenancePanel::new(None);
        panel.start(ProgramJob::Check);
        panel.checked(offer());
        panel.finished(ProgramJob::Check);
        panel.start(ProgramJob::Reinstall);
        panel.not_reopened();
        panel.finished(ProgramJob::Reinstall);
        let view = panel.view(false);
        assert_eq!(
            (view.check.lines, view.reinstall, view.can_close),
            (text(NOT_REOPENED, Tone::Problem), None, true)
        );
    }

    #[test]
    fn a_repair_result_becomes_an_event() {
        assert_eq!(RepairEvent::ended(Ok(())), RepairEvent::Ended);
        assert_eq!(
            RepairEvent::ended(Err(RepairError::Refused)),
            RepairEvent::Refused
        );
        assert_eq!(
            RepairEvent::ended(Err(RepairError::Failed("x".into()))),
            RepairEvent::Failed("x".into())
        );
    }

    #[test]
    fn the_repair_asks_first_and_reports_how_it_went() {
        let mut panel = MaintenancePanel::new(None);
        assert_eq!(panel.view(false).repair, None);
        let repair = |panel: &MaintenancePanel| panel.view(true).repair.unwrap();
        assert_eq!(
            repair(&panel),
            RepairView {
                button: Button {
                    enabled: true,
                    lines: text(REPAIR_TEXT, Tone::Note)
                },
                confirm: false
            }
        );
        assert!(!panel.repair_confirmed());
        panel.repair_pressed();
        assert_eq!(
            repair(&panel),
            RepairView {
                button: Button {
                    enabled: false,
                    lines: text(REPAIR_CONFIRM, Tone::Note)
                },
                confirm: true
            }
        );
        panel.repair_cancelled();
        assert!(!repair(&panel).confirm && !panel.repair_confirmed());
        panel.repair_pressed();
        assert!(panel.repair_confirmed());
        assert!(!panel.repair_confirmed());
        assert!(!repair(&panel).button.enabled);
        panel.repair_event(RepairEvent::Started);
        assert_eq!(
            repair(&panel).button,
            Button {
                enabled: false,
                lines: text(REPAIR_RUNNING, Tone::Note)
            }
        );
        panel.repair_event(RepairEvent::Ended);
        assert_eq!(
            repair(&panel).button,
            Button {
                enabled: true,
                lines: text(REPAIR_ENDED, Tone::Note)
            }
        );
        assert!(panel.is_open());
        panel.repair_pressed();
        panel.repair_confirmed();
        panel.repair_event(RepairEvent::Refused);
        assert_eq!(
            repair(&panel).button.lines,
            text(REPAIR_REFUSED, Tone::Problem)
        );
        panel.repair_pressed();
        panel.repair_confirmed();
        panel.repair_event(RepairEvent::Failed("Acceso denegado. (os error 5)".into()));
        let failed = "No se pudo empezar la reparación: Acceso denegado. (os error 5).";
        assert_eq!(repair(&panel).button.lines, text(failed, Tone::Problem));
    }

    #[test]
    fn leftovers_are_tried_for_about_a_minute() {
        let mut panel = MaintenancePanel::new(None);
        let start = Instant::now();
        panel.leftovers_tried(true, start);
        assert!(!panel.leftover_try_due(start + Duration::from_millis(4900)));
        assert!(panel.start(ProgramJob::Check));
        assert!(!panel.leftover_try_due(start + Duration::from_secs(5)));
        panel.finished(ProgramJob::Check);
        let mut now = start;
        for _ in 2..=12 {
            now += Duration::from_secs(5);
            assert!(panel.leftover_try_due(now));
            assert!(panel.start(ProgramJob::Leftovers));
            panel.leftovers_tried(true, now);
            panel.finished(ProgramJob::Leftovers);
        }
        assert!(!panel.leftover_try_due(now + Duration::from_secs(60)));
        let mut done = MaintenancePanel::new(None);
        done.leftovers_tried(false, start);
        assert!(!done.leftover_try_due(start + Duration::from_secs(60)));
    }

    #[test]
    fn a_check_that_cannot_run_says_why() {
        assert_eq!(
            check_failure("sin permiso"),
            CheckMessage {
                lines: text(
                    "No se pudo revisar el programa: sin permiso.",
                    Tone::Problem
                ),
                offer_reinstall: false,
            }
        );
    }

    fn painter(screen: Rect) -> Painter {
        let ctx = egui::Context::default();
        ctx.set_fonts(super::super::fonts());
        Painter::new(ctx, LayerId::background(), screen)
    }

    /// The panel at its fullest (spec decision 6), with the texts measured.
    fn fullest(painter: &Painter) -> PanelParts {
        let long = [("palabra ".repeat(200), Tone::Problem)];
        let height = |lines: &[(String, Tone)], width, rows| {
            text_galley(painter, lines, width, rows).size().y
        };
        PanelParts {
            version: true,
            check_text: height(&long, TEXT_WIDTH, CHECK_ROWS),
            reinstall_text: Some(height(&long, TEXT_WIDTH, TEXT_ROWS)),
            repair_text: Some(height(&long, TEXT_WIDTH, TEXT_ROWS)),
            confirm: true,
            printer: PrinterParts {
                chosen: true,
                text: None,
                maintenance: Some(MaintenanceParts {
                    error: Some(height(&long, PRINTER_WIDTH, ERROR_ROWS)),
                    tip: height(
                        &[(QUICK_CLEANING_TIP.into(), Tone::Note)],
                        PRINTER_WIDTH,
                        TEXT_ROWS,
                    ),
                }),
            },
        }
    }

    #[test]
    fn texts_stop_at_their_rows() {
        let p = painter(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
        let long = [("palabra ".repeat(200), Tone::Note)];
        for (width, rows) in [
            (TEXT_WIDTH, TEXT_ROWS),
            (TEXT_WIDTH, CHECK_ROWS),
            (PRINTER_WIDTH, ERROR_ROWS),
        ] {
            let galley = text_galley(&p, &long, width, rows);
            assert!(galley.elided && galley.rows.len() == rows && galley.size().x <= width);
        }
        assert_eq!((TEXT_ROWS, CHECK_ROWS, ERROR_ROWS), (4, 5, 5));
    }

    #[test]
    fn the_fullest_panel_fits_and_nothing_overlaps() {
        // At 1 pixel per point and at the booth's 1.5.
        for (size, pixels_per_point) in [
            (vec2(1280.0, 720.0), 1.0),
            (vec2(1280.0, 960.0), 1.0),
            (vec2(1280.0, 720.0), 1.5),
            (vec2(1280.0, 960.0), 1.5),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let l = panel_layout(screen, &fullest(&painter_at(screen, pixels_per_point)));
            assert!(
                screen.contains_rect(l.panel) && l.panel.width() == PANEL_WIDTH,
                "{size:?} at {pixels_per_point}: {:?}",
                l.panel
            );
            assert!((l.panel.center() - screen.center()).length() < 1.0);
            let p = &l.printer;
            let buttons = [
                p.maintenance,
                l.colors,
                l.margins,
                Some(l.check),
                l.reinstall,
                l.repair,
                l.start_repair,
                l.cancel_repair,
                Some(l.close),
            ]
            .map(Option::unwrap);
            assert!(buttons.iter().all(|button| button.height() >= 64.0));
            let printer = [
                p.heading,
                p.name.unwrap(),
                p.maintenance.unwrap(),
                p.error.unwrap(),
                p.tip.unwrap(),
            ];
            let program = [
                l.program_heading,
                l.version.unwrap(),
                l.check,
                l.check_text,
                l.reinstall.unwrap(),
                l.reinstall_text.unwrap(),
                l.repair.unwrap(),
                l.repair_text.unwrap(),
                l.start_repair.unwrap(),
                l.cancel_repair.unwrap(),
            ];
            let right = printer.iter().map(|r| r.right()).fold(f32::MIN, f32::max);
            let left = program.iter().map(|r| r.left()).fold(f32::MAX, f32::min);
            assert!(
                left - right >= 40.0,
                "the columns are {} apart",
                left - right
            );
            let all: Vec<Rect> = [l.title, l.close, l.colors.unwrap(), l.margins.unwrap()]
                .into_iter()
                .chain(printer)
                .chain(program)
                .collect();
            for (i, a) in all.iter().enumerate() {
                assert!(l.panel.contains_rect(*a), "{a:?} at {pixels_per_point}");
                for b in &all[i + 1..] {
                    assert!(!a.intersects(*b), "{a:?} and {b:?} at {pixels_per_point}");
                }
            }
        }
    }

    #[test]
    fn the_panel_without_a_printer_fits_and_nothing_overlaps() {
        // The note (three rows) takes the printer name's place and neither
        // «Color de la impresión» nor «Márgenes de la impresión» shows;
        // «Programa» is as full as in the fullest panel.
        for (size, pixels_per_point) in [
            (vec2(1280.0, 720.0), 1.0),
            (vec2(1280.0, 960.0), 1.0),
            (vec2(1280.0, 720.0), 1.5),
            (vec2(1280.0, 960.0), 1.5),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let painter = painter_at(screen, pixels_per_point);
            let mut parts = fullest(&painter);
            parts.printer.chosen = false;
            parts.printer.text = Some(
                text_galley(
                    &painter,
                    &[(NO_PRINTER_TEXT.to_string(), Tone::Note)],
                    PRINTER_WIDTH,
                    TEXT_ROWS,
                )
                .size()
                .y,
            );
            let l = panel_layout(screen, &parts);
            assert!(
                screen.contains_rect(l.panel) && l.panel.width() == PANEL_WIDTH,
                "{size:?} at {pixels_per_point}: {:?}",
                l.panel
            );
            assert!((l.panel.center() - screen.center()).length() < 1.0);
            let p = &l.printer;
            assert!(p.name.is_none() && l.colors.is_none() && l.margins.is_none());
            let buttons = [
                p.maintenance,
                Some(l.check),
                l.reinstall,
                l.repair,
                l.start_repair,
                l.cancel_repair,
                Some(l.close),
            ]
            .map(Option::unwrap);
            assert!(buttons.iter().all(|button| button.height() >= 64.0));
            let printer = [
                p.heading,
                p.text.unwrap(),
                p.maintenance.unwrap(),
                p.error.unwrap(),
                p.tip.unwrap(),
            ];
            let program = [
                l.program_heading,
                l.version.unwrap(),
                l.check,
                l.check_text,
                l.reinstall.unwrap(),
                l.reinstall_text.unwrap(),
                l.repair.unwrap(),
                l.repair_text.unwrap(),
                l.start_repair.unwrap(),
                l.cancel_repair.unwrap(),
            ];
            let right = printer.iter().map(|r| r.right()).fold(f32::MIN, f32::max);
            let left = program.iter().map(|r| r.left()).fold(f32::MAX, f32::min);
            assert!(
                left - right >= 40.0,
                "the columns are {} apart",
                left - right
            );
            let all: Vec<Rect> = [l.title, l.close]
                .into_iter()
                .chain(printer)
                .chain(program)
                .collect();
            for (i, a) in all.iter().enumerate() {
                assert!(l.panel.contains_rect(*a), "{a:?} at {pixels_per_point}");
                for b in &all[i + 1..] {
                    assert!(!a.intersects(*b), "{a:?} and {b:?} at {pixels_per_point}");
                }
            }
        }
    }

    #[test]
    fn the_columns_sit_where_the_mockup_puts_them() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let l = panel_layout(screen, &fullest(&painter(screen)));
        // «Programa» is the taller column now: 479, and 204 around it.
        assert_eq!(
            l.panel,
            Rect::from_min_size(pos2(24.0, 18.5), vec2(1232.0, 683.0))
        );
        let p = &l.printer;
        assert_eq!(
            p.heading,
            Rect::from_min_size(pos2(60.0, 110.5), vec2(360.0, 31.0))
        );
        assert_eq!(
            p.name,
            Some(Rect::from_min_size(pos2(60.0, 155.5), vec2(360.0, 24.0)))
        );
        assert_eq!(p.text, None, "nothing to say with a printer chosen");
        assert_eq!(
            p.maintenance,
            Some(Rect::from_min_size(pos2(60.0, 193.5), vec2(360.0, 64.0)))
        );
        assert_eq!(
            (l.program_heading.left(), l.check.left(), l.check.width()),
            (460.0, 460.0, 260.0)
        );
        assert_eq!((l.check_text.left(), l.check_text.width()), (740.0, 480.0));
        let (start, cancel) = (l.start_repair.unwrap(), l.cancel_repair.unwrap());
        assert_eq!(
            (start.left(), cancel.left(), cancel.width()),
            (460.0, 740.0, 200.0)
        );
        assert_eq!(
            l.close,
            Rect::from_min_size(pos2(1100.0, 609.5), vec2(120.0, 64.0))
        );
    }

    #[test]
    fn every_check_result_shows_whole_with_the_longest_date() {
        let reason = "Acceso denegado. (os error 5)";
        let states = || {
            [
                FileState::Intact {
                    version: "2026-09-30 abcdef0".into(),
                },
                FileState::Damaged,
                FileState::NotSealed,
                FileState::Missing,
                FileState::Unreadable(reason.into()),
            ]
        };
        let mut results = Vec::new();
        for running in states() {
            for other in states() {
                for same_build in [false, true] {
                    for backup_made in [None, Some(Ok(())), Some(Err(reason.to_string()))] {
                        for (as_backup, windows) in
                            [(false, false), (false, true), (true, false), (true, true)]
                        {
                            let checked = Checked {
                                running: running.clone(),
                                other: other.clone(),
                                same_build,
                                backup_made: backup_made.clone(),
                            };
                            results.push(check_message(&checked, as_backup, windows).lines);
                        }
                    }
                }
            }
        }
        assert_eq!(results.len(), 600);
        // At 1 pixel per point and at the booth's 1.5.
        for pixels_per_point in [1.0, 1.5] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
            let p = painter_at(screen, pixels_per_point);
            for lines in &results {
                assert!(
                    !text_galley(&p, lines, TEXT_WIDTH, CHECK_ROWS).elided,
                    "at {pixels_per_point}: {lines:?}"
                );
            }
        }
    }

    #[test]
    fn the_fixed_texts_show_whole_at_the_booths_scale_too() {
        let printer = [QUICK_CLEANING_TIP, NO_PRINTER_TEXT, COMMAND_TEXT];
        let program = [
            CHECK_PROMPT,
            CHECKING,
            REINSTALL_TEXT,
            REINSTALLING,
            NOT_REOPENED,
            REPAIR_TEXT,
            REPAIR_CONFIRM,
            REPAIR_RUNNING,
            REPAIR_ENDED,
            REPAIR_REFUSED,
        ];
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        for pixels_per_point in [1.0, 1.5] {
            let p = painter_at(screen, pixels_per_point);
            for (width, texts) in [(PRINTER_WIDTH, &printer[..]), (TEXT_WIDTH, &program[..])] {
                for line in texts {
                    let galley = text_galley(&p, &text(line, Tone::Note), width, TEXT_ROWS);
                    assert!(!galley.elided, "at {pixels_per_point}: {line}");
                }
            }
        }
    }

    #[test]
    fn a_long_printer_name_stays_on_one_row() {
        let p = painter(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
        let long = name_galley(&p, &"Impresora de la sala de eventos ".repeat(4));
        assert!(long.elided && long.rows.len() == 1 && long.size().x <= PRINTER_WIDTH);
        assert!(!name_galley(&p, "Canon G1010 series").elided);
    }

    #[test]
    fn the_printer_column_says_why_nothing_can_be_adjusted() {
        let canon = PrintTarget::Printer("Canon G1010 series".into());
        assert_eq!(
            printer_choice(&canon),
            PrinterChoice::Printer("Canon G1010 series".into())
        );
        assert_eq!(printer_choice(&canon).text(), None);
        assert_eq!(
            printer_choice(&PrintTarget::Nowhere).text(),
            Some(NO_PRINTER_TEXT)
        );
        let command = PrintTarget::Command(vec!["lp".into(), "{file}".into()]);
        assert_eq!(printer_choice(&command).text(), Some(COMMAND_TEXT));
        assert_eq!(
            NO_PRINTER_TEXT,
            "No hay una impresora elegida. Elige una en la pantalla del evento para ajustar sus márgenes y su color."
        );
        assert_eq!(
            COMMAND_TEXT,
            "Se imprime con el comando de impresión de photobooth.toml, así que los márgenes y el color no aplican."
        );
    }

    #[test]
    fn without_a_printer_the_column_says_why_where_the_name_was() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let mut parts = fullest(&painter(screen));
        parts.printer.chosen = false;
        parts.printer.text = Some(66.0);
        let p = panel_layout(screen, &parts).printer;
        assert_eq!(p.name, None);
        assert_eq!(
            p.text.map(|text| text.top()),
            Some(p.heading.bottom() + ITEM_GAP)
        );
        assert_eq!(
            p.maintenance.unwrap().top(),
            p.text.unwrap().bottom() + ITEM_GAP
        );
    }

    #[test]
    fn the_color_button_sits_left_in_the_bottom_row_with_a_printer_only() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let mut parts = fullest(&painter(screen));
        let l = panel_layout(screen, &parts);
        assert_eq!(
            l.colors,
            Some(Rect::from_min_size(pos2(60.0, 609.5), vec2(360.0, 64.0)))
        );
        assert_eq!(l.colors.unwrap().top(), l.close.top());
        parts.printer.chosen = false;
        assert_eq!(panel_layout(screen, &parts).colors, None);
    }

    #[test]
    fn the_margins_button_sits_beside_the_color_button() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let mut parts = fullest(&painter(screen));
        let l = panel_layout(screen, &parts);
        assert_eq!(
            l.margins,
            Some(Rect::from_min_size(pos2(460.0, 609.5), vec2(360.0, 64.0)))
        );
        assert_eq!(l.margins.unwrap().top(), l.close.top());
        parts.printer.chosen = false;
        assert_eq!(panel_layout(screen, &parts).margins, None);
    }

    #[test]
    fn the_color_page_keeps_the_panel_open() {
        let mut panel = MaintenancePanel::new(None);
        panel.open();
        panel.show(PanelPage::Colors);
        assert!(
            panel.is_open() && panel.page() == PanelPage::Colors,
            "the form's keys stay blocked"
        );
        panel.back();
        assert!(panel.is_open() && panel.page() == PanelPage::Configuracion);
        panel.show(PanelPage::Colors);
        assert!(panel.close());
        panel.open();
        assert_eq!(
            panel.page(),
            PanelPage::Configuracion,
            "«Configuración» opens on its own page"
        );
    }

    #[test]
    fn the_margins_page_keeps_the_panel_open() {
        let mut panel = MaintenancePanel::new(None);
        panel.open();
        panel.show(PanelPage::Margins);
        assert!(
            panel.is_open() && panel.page() == PanelPage::Margins,
            "the form's keys stay blocked"
        );
        panel.back();
        assert!(panel.is_open() && panel.page() == PanelPage::Configuracion);
        panel.show(PanelPage::Margins);
        assert!(panel.close());
        panel.open();
        assert_eq!(
            panel.page(),
            PanelPage::Configuracion,
            "«Configuración» opens on its own page"
        );
    }

    #[test]
    fn jobs_report_into_configuracion_while_the_color_page_shows() {
        let mut panel = MaintenancePanel::new(None);
        panel.open();
        assert!(panel.start(ProgramJob::Check));
        panel.show(PanelPage::Colors);
        panel.checked(offer());
        panel.finished(ProgramJob::Check);
        panel.back();
        let view = panel.view(false);
        assert_eq!(view.check.lines, offer().lines);
        assert!(view.reinstall.is_some_and(|button| button.enabled));
    }

    #[test]
    fn jobs_report_into_configuracion_while_the_margins_page_shows() {
        let mut panel = MaintenancePanel::new(None);
        panel.open();
        assert!(panel.start(ProgramJob::Check));
        panel.show(PanelPage::Margins);
        panel.checked(offer());
        panel.finished(ProgramJob::Check);
        panel.back();
        let view = panel.view(false);
        assert_eq!(view.check.lines, offer().lines);
        assert!(view.reinstall.is_some_and(|button| button.enabled));
    }
}
