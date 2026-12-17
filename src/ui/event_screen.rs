//! The event screen: the operator picks the template, the text, its color,
//! the guests' background and the printer, checks the preview and starts the
//! event. The screen starts with what the last event chose.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use chrono::{Local, NaiveDate};
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, Id, Margin, Painter, Pos2, Rect, ScrollArea,
    Stroke, TextEdit, Ui, UiBuilder, Vec2, ViewportCommand,
    epaint::{RectShape, Shadow},
    pos2, vec2,
};

use super::booth_screen::{OnScreen, crop_uv, mirrored};
use super::keyboard::{Keyboard, Shown, draw_field, keep_covering, wants_keyboard};
use super::maintenance::{PrinterView, printer_choice};
use super::print_color::ColorView;
use super::print_margins::MarginsView;
use super::touch::Presses;
use super::widgets::{
    FIELD_BORDER, FIELD_FILL, GROUND, IVORY, ROW_HEIGHT, choice_row, drop_down, focus_outline,
    form_row, gold_button, message, outline_button, side_button, text_width,
};
use super::{
    ERROR_RED, EventSetup, PhotoboothApp, Picture, QuitGuard, Report, Screen, TRY_ANOTHER_CAMERA,
    compose_print, cover_crop, fit_rect, font, label, shown_status, texture_image, upload,
};
use crate::camera::CameraStatus;
use crate::event::{
    Background, LAST_EVENT_FILE, LastEvent, MAX_LINE_CHARS, TextColor, event_day, event_lines,
    long_date_es, suggest_color,
};
use crate::print::color::Adjustment;
use crate::print::compose::EventText;
use crate::print::layout::{
    Layout, Slot, TEXT_BOXES, decoration_color, template_files, template_label,
};
use crate::print::margins::Side;
use crate::print::printer::{
    PrintTarget, TestPrintEnd, default_printer, installed_printers, open_folder, open_maintenance,
    print_target, print_test,
};
use crate::print::printers::{Change, PRINTERS_FILE};
use crate::print::text::{MIN_READABLE_SIZE, fit_lines, missing_chars};
use crate::session::Booth;
use crate::storage::{self, CleanupReport, clean_old_days};

// The look of `Evento.dc.html`, besides its widgets' (in `widgets`). Sizes
// are points; the window always measures at least 1280 x 720 points (see
// `ui_scale`).
pub(super) const NOTE: Color32 = Color32::from_rgb(0xCB, 0xBD, 0xA9);
const WARNING: Color32 = Color32::from_rgb(0xE8, 0xCD, 0x86);
pub(super) const ERROR: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x80);
pub(super) const CAMERA_READY: Color32 = Color32::from_rgb(0x5B, 0xBF, 0x7A);
/// The date and folder lines.
const DAY_TEXT: Color32 = Color32::from_rgb(0xE6, 0xDA, 0xCA);

const MARGIN_Y: f32 = 40.0;
const MARGIN_X: f32 = 48.0;
const COLUMN_GAP: f32 = 48.0;
const ASIDE_WIDTH: f32 = 300.0;
const PREVIEW_SIZE: Vec2 = vec2(280.0, 420.0);
/// Between the print preview and the camera view.
const CAMERA_GAP: f32 = 20.0;
const CAMERA_SIDE: f32 = 120.0;
/// "Probar otra cámara" is this tall, and this far under the camera view or
/// its state.
const CAMERA_BUTTON_HEIGHT: f32 = 44.0;
const CAMERA_BUTTON_GAP: f32 = 16.0;
/// What goes under the print preview: the camera view and its button.
const UNDER_PREVIEW: f32 = CAMERA_GAP + CAMERA_SIDE + CAMERA_BUTTON_GAP + CAMERA_BUTTON_HEIGHT;
const ROW_GAP: f32 = 12.0;
const START_HEIGHT: f32 = 64.0;
/// Focus outlines reach this far outside their widget: 2 away, 3 wide.
const OUTLINE_REACH: f32 = 5.0;

/// How the included template is called in the list.
const INCLUDED_TEMPLATE: &str = "Plantilla sin logos (incluida)";
/// How printing nowhere is called in the printer list.
const NO_PRINTER: &str = "No imprimir";
const NEW_DAY_NOTE: &str = "Empezó un nuevo día: escribe el texto del nuevo evento.";
const RESTORED_TEXT_NOTE: &str = "Texto recuperado del evento de hoy. Cámbialo si es otro evento.";

/// What the event screen starts with: the last event's choices, as far as
/// they still apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choices {
    /// A file in the templates folder; `None` is the included template.
    pub template: Option<String>,
    /// `None`: the color the template suggests (Dorado when it suggests none).
    pub color: Option<TextColor>,
    pub background: Background,
    /// `None` is "No imprimir".
    pub printer: Option<String>,
    pub line1: String,
    pub line2: String,
    /// The lines hold text from earlier on the same event day.
    pub restored_text: bool,
    /// What could not be kept, for the operator.
    pub notes: Vec<String>,
}

/// The choices the event screen starts with, from the `last` event:
/// - its template if it is still among `templates`, with its color; otherwise
///   the included template, with the color it suggests (a note says so);
/// - its background;
/// - its printer if it is still among `printers`, or its "No imprimir";
///   otherwise [`fallback_printer`] (a note says so when its printer is gone);
/// - its lines when it is from `today`'s event day.
///
/// Without a last event: the included template, "Telón rojo", the fallback
/// printer and empty lines.
pub fn initial_choices(
    last: Option<&LastEvent>,
    templates: &[String],
    printers: &[String],
    default_printer: Option<&str>,
    today: NaiveDate,
) -> Choices {
    let mut notes = Vec::new();
    let (template, color) = match last {
        None => (None, None),
        Some(last) => match &last.template {
            None => (None, Some(last.color)),
            Some(file) if templates.contains(file) => (Some(file.clone()), Some(last.color)),
            Some(file) => {
                notes.push(format!(
                    "La plantilla «{}» ya no está en la carpeta de plantillas; se eligió la plantilla incluida.",
                    template_label(file)
                ));
                (None, None)
            }
        },
    };
    let printer = match last.map(|last| &last.printer) {
        Some(Some(name)) if printers.contains(name) => Some(name.clone()),
        Some(None) => None,
        remembered => {
            let fallback = fallback_printer(printers, default_printer);
            if let Some(Some(name)) = remembered {
                notes.push(format!(
                    "La impresora «{name}» ya no está instalada; se eligió «{}».",
                    fallback.as_deref().unwrap_or(NO_PRINTER)
                ));
            }
            fallback
        }
    };
    let (line1, line2) = last
        .and_then(|last| last.lines_for(today))
        .unwrap_or_default();
    let restored_text = !(line1.trim().is_empty() && line2.trim().is_empty());
    Choices {
        template,
        color,
        background: last.map_or_else(Background::default, |last| last.background),
        printer,
        line1,
        line2,
        restored_text,
        notes,
    }
}

/// The printer used when none is remembered or the remembered one is gone:
/// Windows' default if it is installed and not virtual, otherwise the only
/// installed printer that is not virtual, otherwise none ("No imprimir").
fn fallback_printer(printers: &[String], default_printer: Option<&str>) -> Option<String> {
    if let Some(name) = default_printer
        && printers.iter().any(|printer| printer == name)
        && !is_virtual_printer(name)
    {
        return Some(name.to_string());
    }
    let mut real = printers.iter().filter(|name| !is_virtual_printer(name));
    match (real.next(), real.next()) {
        (Some(only), None) => Some(only.clone()),
        _ => None,
    }
}

/// Whether `name` is a printer that makes a file or a fax instead of a print:
/// ignoring case, it contains "pdf", "xps" or "onenote", or is "fax". Such a
/// printer is never chosen by itself: printing to it opens a Save dialog
/// behind the fullscreen booth, so nothing prints.
pub fn is_virtual_printer(name: &str) -> bool {
    let name = name.to_lowercase();
    ["pdf", "xps", "onenote"]
        .iter()
        .any(|word| name.contains(word))
        || name == "fax"
}

/// The note under the printer list: the print command from `photobooth.toml`
/// wins over the list; on Windows, no real printer means prints are only
/// saved. Virtual printers ([`is_virtual_printer`]) do not count: Windows
/// almost always has "Microsoft Print to PDF".
pub fn printer_notice(
    printers: &[String],
    command: &[String],
    windows: bool,
) -> Option<&'static str> {
    if !command.is_empty() {
        Some("Se usa el comando de impresión de photobooth.toml.")
    } else if windows && printers.iter().all(|name| is_virtual_printer(name)) {
        Some("No hay impresoras instaladas: las impresiones solo se guardarán.")
    } else {
        None
    }
}

/// "Hoy es" and the event day written out, so a wrong clock shows.
pub fn date_line(day: NaiveDate) -> String {
    format!("Hoy es {}", long_date_es(day))
}

/// Where the photos of the event day go.
pub fn folder_line(output_dir: &Path, day: NaiveDate) -> String {
    format!(
        "Las fotos se guardan en: {}",
        storage::day_dir(output_dir, day).display()
    )
}

/// What to tell the operator under each text field: the characters the print
/// cannot show, and a line that will print smaller than `MIN_READABLE_SIZE`.
/// The lines `fit_lines` returns belong, in order, to the fields that still
/// have text once those characters are removed.
pub fn field_warnings(line1: &str, line2: &str, text_box: Slot) -> [Vec<String>; 2] {
    let mut fitted = fit_lines(&event_lines(line1, line2), text_box).into_iter();
    [line1, line2].map(|field| {
        let mut warnings = Vec::new();
        let Some(line) = event_lines(field, "").pop() else {
            return warnings;
        };
        let missing = missing_chars(&line);
        if !missing.is_empty() {
            let chars: Vec<String> = missing.iter().map(char::to_string).collect();
            warnings.push(format!(
                "Estos caracteres no se pueden imprimir: {}",
                chars.join(" ")
            ));
        }
        let printed = line
            .chars()
            .any(|c| !c.is_whitespace() && !missing.contains(&c));
        if printed
            && fitted
                .next()
                .is_some_and(|fitted| fitted.size < MIN_READABLE_SIZE)
        {
            warnings.push("La línea es muy larga; se imprimirá pequeña.".to_string());
        }
        warnings
    })
}

/// Where the print preview goes in `aside`: centered at its top,
/// [`PREVIEW_SIZE`], but shorter when banners leave the aside short, so the
/// camera view and its button still fit under it.
pub fn preview_rect(aside: Rect) -> Rect {
    let height = (aside.height() - UNDER_PREVIEW).clamp(0.0, PREVIEW_SIZE.y);
    Rect::from_min_size(
        pos2(aside.center().x - PREVIEW_SIZE.x / 2.0, aside.top()),
        vec2(PREVIEW_SIZE.x, height),
    )
}

/// The top of "Probar otra cámara": 16 under the camera view, or under its
/// state when a long failure reason runs lower, but inside the aside. A
/// reason too long even at the smallest type runs past its room, and the
/// button then comes closer to it.
pub fn camera_button_top(aside: Rect, camera: Rect, text_bottom: f32) -> f32 {
    let under = camera.bottom().max(text_bottom) + CAMERA_BUTTON_GAP;
    under.min(aside.bottom() - CAMERA_BUTTON_HEIGHT)
}

/// Keeps the print preview up to date with one job at a time: a change while
/// a job runs gets its own job right after.
#[derive(Default)]
pub struct Refresh {
    /// The inputs changed since the last job started.
    changed: bool,
    running: bool,
}

impl Refresh {
    /// The template, the text or its color changed.
    pub fn changed(&mut self) {
        self.changed = true;
    }

    /// Whether to start a job now: none runs and the inputs changed since the
    /// last one started. When true, the job counts as running.
    pub fn start(&mut self) -> bool {
        if self.running || !self.changed {
            return false;
        }
        self.running = true;
        self.changed = false;
        true
    }

    /// The running job ended.
    pub fn finished(&mut self) {
        self.running = false;
    }
}

/// The chosen template, while it loads and after.
enum TemplateLoad {
    Loading,
    Ready(Arc<Layout>),
    Failed(String),
}

/// What the event screen shows and keeps while the app runs.
pub(super) struct EventScreen {
    templates_dir: PathBuf,
    /// The template files in `templates_dir`, as last read.
    templates: Vec<String>,
    /// The chosen file in `templates_dir`; `None` is the included template.
    template: Option<String>,
    /// Counts the template choices; a load or preview for an older one is
    /// dropped.
    generation: u64,
    load: TemplateLoad,
    line1: String,
    line2: String,
    warnings: [Vec<String>; 2],
    color: TextColor,
    background: Background,
    /// Shown under the first line until the event starts.
    note: Option<String>,
    /// "Texto recuperado…" shows under the lines until the event starts.
    restored_text: bool,
    /// What the last event's choices could not keep; shown until the event
    /// starts.
    notes: Vec<String>,
    folder_error: Option<String>,
    /// The installed printers, read at startup.
    printers: Vec<String>,
    /// The chosen printer; `None` is "No imprimir".
    printer: Option<String>,
    maintenance_error: Option<String>,
    /// The next load of the chosen template keeps `color`: the remembered
    /// template keeps its remembered color.
    keep_color: bool,
    /// A cleanup of old photo folders is running.
    cleaning: bool,
    /// What the last cleanup did or why it did nothing, and in which color.
    cleanup: Option<(String, Color32)>,
    refresh: Refresh,
    preview: Option<Picture>,
    /// The pixels per point the preview is made for.
    preview_ppp: f32,
    /// Put the cursor in the first line on the next frame.
    focus_first_line: bool,
    /// The on-screen keyboard while it shows, and the line it types into.
    keyboard: Option<(usize, Keyboard)>,
    /// The keyboard closed while a finger may still press its place, which
    /// stays covered (see [`keep_covering`]).
    keyboard_shield: bool,
    /// Each line's text field and where it can be tapped, as last drawn.
    line_fields: [Option<(Id, Rect)>; 2],
}

impl EventScreen {
    /// Starts with the included template, already loaded as `included`, the
    /// color its decoration suggests and "No imprimir".
    pub(super) fn new(templates_dir: PathBuf, included: Arc<Layout>) -> EventScreen {
        let color =
            suggest_color(decoration_color(&included.template)).unwrap_or(TextColor::Dorado);
        let mut refresh = Refresh::default();
        refresh.changed();
        EventScreen {
            templates: template_files(&templates_dir),
            templates_dir,
            template: None,
            generation: 0,
            load: TemplateLoad::Ready(included),
            line1: String::new(),
            line2: String::new(),
            warnings: Default::default(),
            color,
            background: Background::default(),
            note: None,
            restored_text: false,
            notes: Vec::new(),
            folder_error: None,
            printers: Vec::new(),
            printer: None,
            maintenance_error: None,
            keep_color: false,
            cleaning: false,
            cleanup: None,
            refresh,
            preview: None,
            preview_ppp: 0.0,
            focus_first_line: true,
            keyboard: None,
            keyboard_shield: false,
            line_fields: [None; 2],
        }
    }

    /// The screen shows again: the cursor goes back to the first line, and
    /// the on-screen keyboard is closed.
    pub(super) fn reopen(&mut self) {
        self.focus_first_line = true;
        self.keyboard = None;
    }

    /// Closes the on-screen keyboard, if it is open.
    pub(super) fn close_keyboard(&mut self) {
        self.keyboard = None;
    }

    /// Shows `note` under the form until the event starts, once.
    pub(super) fn add_note(&mut self, note: &str) {
        if !self.notes.iter().any(|n| n == note) {
            self.notes.push(note.to_string());
        }
    }

    /// A new event day: the text belonged to the last event.
    pub(super) fn new_day(&mut self) {
        self.line1.clear();
        self.line2.clear();
        self.text_changed();
        self.restored_text = false;
        self.note = Some(NEW_DAY_NOTE.to_string());
        self.keyboard = None;
    }

    fn line(&self, field: usize) -> &str {
        if field == 0 { &self.line1 } else { &self.line2 }
    }

    fn line_mut(&mut self, field: usize) -> &mut String {
        if field == 0 {
            &mut self.line1
        } else {
            &mut self.line2
        }
    }

    fn text(&self) -> EventText {
        EventText {
            lines: event_lines(&self.line1, &self.line2),
            color: self.color.rgb(),
        }
    }

    fn text_changed(&mut self) {
        self.warnings = field_warnings(&self.line1, &self.line2, TEXT_BOXES[0]);
        self.refresh.changed();
    }

    /// Why "Comenzar evento" cannot be pressed now, and in which color.
    fn start_blocked(&self) -> Option<(String, Color32)> {
        match &self.load {
            TemplateLoad::Ready(_) => None,
            TemplateLoad::Loading => Some(("Espera: se está cargando la plantilla.".into(), NOTE)),
            TemplateLoad::Failed(reason) => {
                Some((format!("Elige otra plantilla: {reason}"), ERROR))
            }
        }
    }

    /// The line field `field` wants the keyboard (see [`wants_keyboard`]): the
    /// on-screen keyboard opens for it, unless it is already open for it.
    fn open_keyboard(&mut self, field: usize) {
        if self
            .keyboard
            .as_ref()
            .is_none_or(|(open, _)| *open != field)
        {
            self.keyboard = Some((field, Keyboard::open_for(self.line(field))));
        }
    }

    /// The on-screen keyboard while it is open (see [`Keyboard::show`]), after
    /// the fields are drawn, with this frame's `presses`. After it closes, its
    /// place stays covered while a finger may still press there (see
    /// [`keep_covering`]).
    fn on_screen_keyboard(
        &mut self,
        ctx: &egui::Context,
        screen: Rect,
        presses: &Presses,
        now: Instant,
    ) {
        if let Some((field, mut keyboard)) = self.keyboard.take()
            && let Some((id, _)) = self.line_fields[field]
        {
            let fields = self
                .line_fields
                .map(|drawn| drawn.map_or(Rect::NOTHING, |(_, rect)| rect));
            match keyboard.show(ctx, screen, id, self.line(field), &fields, presses, now) {
                Shown::Open => self.keyboard = Some((field, keyboard)),
                Shown::Typed(line) => {
                    *self.line_mut(field) = line;
                    self.text_changed();
                    self.keyboard = Some((field, keyboard));
                }
                Shown::Closed(typed) => {
                    if let Some(line) = typed {
                        *self.line_mut(field) = line;
                        self.text_changed();
                    }
                    self.keyboard_shield = true;
                }
            }
        }
        if self.keyboard.is_none() && self.keyboard_shield {
            self.keyboard_shield = keep_covering(ctx, screen, presses);
        }
    }
}

/// The template list's entries: the included template, then the files.
fn template_entries(templates: &[String]) -> Vec<Option<String>> {
    std::iter::once(None)
        .chain(templates.iter().cloned().map(Some))
        .collect()
}

fn entry_label(entry: Option<&str>) -> String {
    entry.map_or_else(|| INCLUDED_TEMPLATE.to_string(), template_label)
}

/// The printer list's entries: the printers, then "No imprimir".
fn printer_entries(printers: &[String]) -> Vec<Option<String>> {
    printers
        .iter()
        .cloned()
        .map(Some)
        .chain(std::iter::once(None))
        .collect()
}

/// The start row's three buttons, placed from the right, 16 apart: "Comenzar
/// evento" takes what is left, then "Configuración" and "Salir".
pub(super) fn start_row(row: Rect, configuration_width: f32, quit_width: f32) -> [Rect; 3] {
    let quit = Rect::from_min_max(pos2(row.right() - quit_width, row.top()), row.max);
    let configuration = Rect::from_min_max(
        pos2(quit.left() - 16.0 - configuration_width, row.top()),
        pos2(quit.left() - 16.0, row.bottom()),
    );
    let start = Rect::from_min_max(row.min, pos2(configuration.left() - 16.0, row.bottom()));
    [start, configuration, quit]
}

fn printer_label(entry: Option<&str>) -> &str {
    entry.unwrap_or(NO_PRINTER)
}

impl PhotoboothApp {
    /// Lays out the event screen and does what the operator asks on it;
    /// `presses` are this frame's presses for the on-screen keyboard.
    pub(super) fn show_event_screen(
        &mut self,
        ui: &mut Ui,
        status: &CameraStatus,
        presses: &Presses,
        now: Instant,
    ) {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0.0, GROUND);
        let banners = self.layout_banners(ui.painter(), screen);
        let top = banners
            .last()
            .map_or(screen.top(), |(rect, ..)| rect.bottom());
        let main = Rect::from_min_max(
            pos2(screen.left() + MARGIN_X, top + MARGIN_Y),
            pos2(screen.right() - MARGIN_X, screen.bottom() - MARGIN_Y),
        );
        let aside = Rect::from_min_max(pos2(main.right() - ASIDE_WIDTH, main.top()), main.max);
        let form = Rect::from_min_max(main.min, pos2(aside.left() - COLUMN_GAP, main.bottom()));

        // The bottom of the form, above the start row: the notes and what the
        // cleanup did, why "Comenzar evento" is off, then the date and folder
        // lines.
        let start_row =
            Rect::from_min_max(pos2(form.left(), form.bottom() - START_HEIGHT), form.max);
        let day = event_day(Local::now().naive_local());
        let notes = self.event.notes.iter().map(|note| (note.clone(), NOTE));
        let texts: Vec<(String, f32, Color32)> = notes
            .chain(self.event.cleanup.clone())
            .chain(self.event.start_blocked())
            .map(|(text, color)| (text, 16.0, color))
            .chain([
                (date_line(day), 19.0, DAY_TEXT),
                (folder_line(&self.output_dir, day), 19.0, DAY_TEXT),
            ])
            .collect();
        let galleys: Vec<_> = texts
            .into_iter()
            .map(|(text, size, color)| {
                let galley = ui.painter().layout(text, font(size), color, form.width());
                (galley, color)
            })
            .collect();
        let height: f32 = galleys.iter().map(|(galley, _)| galley.size().y).sum();
        let mut y = start_row.top() - 14.0 - height;
        let fields = Rect::from_min_max(form.min, pos2(form.right(), y - ROW_GAP));

        self.show_fields(ui, fields);
        for (galley, color) in galleys {
            let height = galley.size().y;
            ui.painter().galley(pos2(form.left(), y), galley, color);
            y += height;
        }
        self.show_start_row(ui, start_row, now);
        let camera_button = self.paint_aside(ui.painter(), aside, status);
        self.show_camera_button(ui, camera_button, now);

        if let Some(toast) = self.toast.as_ref().filter(|toast| now < toast.until) {
            let fill = if toast.error {
                ERROR_RED
            } else {
                Color32::from_black_alpha(220)
            };
            label(
                ui.painter(),
                pos2(form.center().x, start_row.top() - 40.0),
                &toast.text,
                20.0,
                Color32::WHITE,
                fill,
                form.width(),
            );
        }
        for (rect, galley, fill, color) in banners {
            ui.painter().rect_filled(rect, 0.0, fill);
            ui.painter()
                .galley(rect.center() - galley.size() / 2.0, galley, color);
        }
        // Over the start row while it shows; "Listo" closes it.
        self.event.on_screen_keyboard(&ctx, screen, presses, now);
        self.show_maintenance(&ctx, screen, presses);
        self.refresh_preview(&ctx);
    }

    /// The form's rows, in a scroll area in case they do not fit.
    fn show_fields(&mut self, ui: &mut Ui, area: Rect) {
        // The clip area leaves room for the focus outlines around the edges.
        let builder = UiBuilder::new().max_rect(area.expand(OUTLINE_REACH + 1.0));
        ui.scope_builder(builder, |ui| {
            ScrollArea::vertical()
                .id_salt("event form")
                .auto_shrink(false)
                .content_margin(Margin::same((OUTLINE_REACH + 1.0) as i8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    self.form_rows(ui);
                });
        });
    }

    fn form_rows(&mut self, ui: &mut Ui) {
        let (_, title) = ui.allocate_space(vec2(ui.available_width(), 44.0));
        ui.painter().text(
            title.left_center(),
            Align2::LEFT_CENTER,
            "Configuración del evento",
            font(40.0),
            IVORY,
        );
        ui.add_space(18.0);

        form_row(ui, "Plantilla:", |ui| {
            self.template_list(ui);
            ui.add_space(12.0);
            let text = "Abrir carpeta de plantillas";
            if side_button(ui, "open templates folder", text).clicked() {
                self.open_templates_folder(ui.ctx());
            }
        });
        match &self.event.load {
            TemplateLoad::Loading => message(ui, "Cargando la plantilla…", NOTE),
            TemplateLoad::Failed(reason) => message(ui, reason, ERROR),
            TemplateLoad::Ready(_) => {}
        }
        if let Some(error) = &self.event.folder_error {
            message(ui, error, ERROR);
        }

        for (field, name) in ["Texto 1era línea:", "Texto 2da línea:"]
            .into_iter()
            .enumerate()
        {
            ui.add_space(ROW_GAP);
            form_row(ui, name, |ui| self.line_field(ui, field));
            if field == 0
                && let Some(note) = &self.event.note
            {
                message(ui, note, NOTE);
            }
            for warning in &self.event.warnings[field] {
                message(ui, warning, WARNING);
            }
        }
        if self.event.restored_text {
            message(ui, RESTORED_TEXT_NOTE, NOTE);
        }

        ui.add_space(ROW_GAP);
        let picked = form_row(ui, "Color del texto:", |ui| {
            choice_row(
                ui,
                "text color",
                &TextColor::ALL,
                self.event.color,
                |color| {
                    let [r, g, b] = color.rgb();
                    let ring = (color == TextColor::GrisOscuro)
                        .then_some(Color32::from_rgb(0x8A, 0x8A, 0x8A));
                    (color.label(), Color32::from_rgb(r, g, b), ring)
                },
            )
        });
        if let Some(color) = picked
            && color != self.event.color
        {
            self.event.color = color;
            self.event.refresh.changed();
        }

        ui.add_space(ROW_GAP);
        let picked = form_row(ui, "Fondo:", |ui| {
            choice_row(
                ui,
                "background",
                &Background::ALL,
                self.event.background,
                |background| {
                    let (dot, ring) = match background {
                        Background::RedCurtain => (Color32::from_rgb(0x8E, 0x14, 0x24), None),
                        Background::Confetti => (Color32::from_rgb(0x1C, 0x5E, 0x5B), None),
                        Background::Fireworks => (
                            Color32::from_rgb(0x1A, 0x23, 0x50),
                            Some(Color32::from_rgb(0x5A, 0x64, 0x96)),
                        ),
                    };
                    (background.label(), dot, ring)
                },
            )
        });
        if let Some(background) = picked {
            self.event.background = background;
        }

        ui.add_space(ROW_GAP);
        form_row(ui, "Impresora:", |ui| {
            self.printer_list(ui);
        });
        let command = &self.config.print_command;
        if let Some(notice) = printer_notice(&self.event.printers, command, cfg!(windows)) {
            // Without a command, the notice is that nothing will print.
            let color = if command.is_empty() { WARNING } else { NOTE };
            message(ui, notice, color);
        }
    }

    /// The template drop-down; the folder is read again each time it opens.
    fn template_list(&mut self, ui: &mut Ui) {
        let event = &mut self.event;
        let picked = drop_down(
            ui,
            "template",
            &event.template,
            |entry| entry_label(entry.as_deref()),
            |opened| {
                if opened {
                    event.templates = template_files(&event.templates_dir);
                }
                template_entries(&event.templates)
            },
        );
        if let Some(choice) = picked {
            self.choose_template(ui.ctx(), choice, false);
        }
    }

    /// The printer drop-down: the installed printers, then "No imprimir".
    fn printer_list(&mut self, ui: &mut Ui) {
        let event = &mut self.event;
        let picked = drop_down(
            ui,
            "printer",
            &event.printer,
            |entry| printer_label(entry.as_deref()).to_string(),
            |_| printer_entries(&event.printers),
        );
        if let Some(choice) = picked
            && choice != event.printer
        {
            log::info!("Printer chosen: {}", choice.as_deref().unwrap_or("none"));
            event.printer = choice;
        }
    }

    /// A text field for one line of the print. A tap or click on it opens the
    /// on-screen keyboard for it, and an open keyboard follows the focus to it.
    /// A tap on the keyboard leaves it the focus (see [`draw_field`]).
    fn line_field(&mut self, ui: &mut Ui, field: usize) {
        let text = self.event.line_mut(field);
        let frame = egui::Frame::new()
            .fill(FIELD_FILL)
            .stroke(Stroke::new(1.0, FIELD_BORDER))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(12, 0));
        let ctx = ui.ctx().clone();
        let response = draw_field(&ctx, || {
            ui.add(
                TextEdit::singleline(text)
                    .id_salt(("line", field))
                    .char_limit(MAX_LINE_CHARS)
                    .font(font(22.0))
                    .text_color(IVORY)
                    .frame(frame)
                    .desired_width(420.0)
                    .min_size(vec2(420.0, ROW_HEIGHT))
                    .align(Align2::LEFT_CENTER),
            )
        });
        if response.changed() {
            self.event.text_changed();
        }
        if field == 0 && self.event.focus_first_line {
            self.event.focus_first_line = false;
            response.request_focus();
        }
        if wants_keyboard(&response, self.event.keyboard.is_some()) {
            self.event.open_keyboard(field);
        }
        self.event.line_fields[field] = Some((response.id, response.interact_rect));
        focus_outline(ui.painter(), &response, 8.0);
    }

    /// Starts the event screen with the last event's choices, as far as they
    /// still apply (see [`initial_choices`]), and loads its template.
    pub(super) fn restore_last_event(&mut self, ctx: &egui::Context) {
        let path = Path::new(LAST_EVENT_FILE);
        let last = LastEvent::load(path);
        match &last {
            Some(_) => log::info!("Starting with the last event from {}", path.display()),
            None => log::info!("No last event in {}", path.display()),
        }
        let printers = installed_printers();
        let choices = initial_choices(
            last.as_ref(),
            &self.event.templates,
            &printers,
            default_printer().as_deref(),
            self.setup.event_day,
        );
        for note in &choices.notes {
            log::warn!("{note}");
        }
        log::info!(
            "Printers: {:?}; chosen: {}",
            printers,
            choices.printer.as_deref().unwrap_or("none")
        );
        let event = &mut self.event;
        event.printers = printers;
        event.printer = choices.printer;
        event.background = choices.background;
        if let Some(color) = choices.color {
            event.color = color;
        }
        event.line1 = choices.line1;
        event.line2 = choices.line2;
        event.text_changed();
        event.restored_text = choices.restored_text;
        event.notes = choices.notes;
        if let Some(file) = choices.template {
            self.choose_template(ctx, Some(file), choices.color.is_some());
        }
    }

    /// Loads `choice` in a job, unless it is already chosen and did not fail.
    /// With `keep_color`, the loaded template keeps the chosen color instead
    /// of the one it suggests.
    fn choose_template(&mut self, ctx: &egui::Context, choice: Option<String>, keep_color: bool) {
        if choice == self.event.template && !matches!(self.event.load, TemplateLoad::Failed(_)) {
            return;
        }
        let path = choice
            .as_ref()
            .map(|name| self.event.templates_dir.join(name));
        log::info!(
            "Loading the template {}",
            path.as_ref().map_or_else(
                || "included in the app".to_string(),
                |path| path.display().to_string()
            )
        );
        self.event.template = choice;
        self.event.generation += 1;
        self.event.load = TemplateLoad::Loading;
        self.event.preview = None;
        self.event.keep_color = keep_color;
        let generation = self.event.generation;
        let spawned = self.spawn_job(ctx, "load template", move |report| {
            let layout = match &path {
                Some(path) => Layout::from_file(path),
                None => Ok(Layout::included()),
            };
            report(Report::TemplateLoaded {
                generation,
                layout: layout.map(Arc::new).map_err(|e| format!("{e:#}")),
            });
        });
        if let Err(e) = spawned {
            let message = format!("No se pudo cargar la plantilla ({e})");
            log::error!("{message}");
            self.event.load = TemplateLoad::Failed(message);
        }
    }

    /// A template finished loading; results for an older choice are dropped.
    pub(super) fn template_loaded(&mut self, generation: u64, layout: Result<Arc<Layout>, String>) {
        if generation != self.event.generation {
            log::info!("Dropped a template loaded for an earlier choice");
            return;
        }
        let keep_color = std::mem::take(&mut self.event.keep_color);
        match layout {
            Ok(layout) => {
                log::info!("Template loaded: {} photo(s)", layout.shots());
                if !keep_color
                    && let Some(color) = suggest_color(decoration_color(&layout.template))
                {
                    self.event.color = color;
                }
                self.event.load = TemplateLoad::Ready(layout);
                self.event.refresh.changed();
            }
            Err(message) => {
                log::error!("{message}");
                self.event.load = TemplateLoad::Failed(message);
            }
        }
    }

    fn open_templates_folder(&mut self, ctx: &egui::Context) {
        self.event.folder_error = None;
        let dir = self.event.templates_dir.clone();
        log::info!("Opening the templates folder {}", dir.display());
        let spawned = self.spawn_job(ctx, "open templates folder", move |report| {
            if let Err(e) = open_folder(&dir) {
                report(Report::FolderFailed(format!(
                    "No se pudo abrir la carpeta de plantillas: {e:#}."
                )));
            }
        });
        if let Err(e) = spawned {
            self.folder_failed(format!("No se pudo abrir la carpeta de plantillas: {e}."));
        }
    }

    pub(super) fn folder_failed(&mut self, message: String) {
        log::error!("{message}");
        self.event.folder_error = Some(message);
    }

    /// What the panel's «Impresora» shows: the printer chosen here (the print
    /// command wins over it), and the printer's maintenance on Windows.
    pub(super) fn printer_view(&self) -> PrinterView {
        let target = print_target(&self.config.print_command, self.event.printer.as_deref());
        PrinterView {
            choice: printer_choice(&target),
            maintenance: cfg!(windows),
            maintenance_error: self.event.maintenance_error.clone(),
        }
    }

    /// Moves one side of the chosen printer's margins by `steps` half
    /// millimeters and saves every margin. Does nothing unless prints go to a
    /// chosen printer.
    pub(super) fn step_margin(&mut self, side: Side, steps: i32) {
        let target = print_target(&self.config.print_command, self.event.printer.as_deref());
        let PrintTarget::Printer(name) = target else {
            return;
        };
        self.printers.step_margin(&name, side, steps);
        let margins = self.printers.margins(&name);
        match self.printers.save(Path::new(PRINTERS_FILE)) {
            Ok(()) => {
                self.unsaved.record(Change::Margins, true);
                log::info!("Printer {name:?}: margins {margins}, saved in {PRINTERS_FILE}");
            }
            Err(e) => {
                self.unsaved.record(Change::Margins, false);
                log::error!("Printer {name:?}: margins {margins}, not saved: {e:#}");
            }
        }
    }

    /// What «Márgenes de la impresión» shows, when prints go to a chosen
    /// printer.
    pub(super) fn margins_view(&self) -> Option<MarginsView> {
        let target = print_target(&self.config.print_command, self.event.printer.as_deref());
        let PrintTarget::Printer(name) = target else {
            return None;
        };
        Some(MarginsView {
            margins: self.printers.margins(&name),
            name,
            unsaved: self.unsaved.margins,
            test: self.test_print.clone(),
        })
    }

    /// The event screen's print preview, once there is one.
    pub(super) fn print_preview(&self) -> Option<&Picture> {
        self.event.preview.as_ref()
    }

    /// What «Color de la impresión» shows, when prints go to a chosen printer.
    pub(super) fn color_view(&self) -> Option<ColorView> {
        let target = print_target(&self.config.print_command, self.event.printer.as_deref());
        let PrintTarget::Printer(name) = target else {
            return None;
        };
        Some(ColorView {
            colors: self.printers.colors(&name),
            name,
            unsaved: self.unsaved.colors,
            test: self.test_print.clone(),
        })
    }

    /// Moves one of the chosen printer's colors by `steps` and saves every
    /// setting. Does nothing unless prints go to a chosen printer.
    pub(super) fn step_color(&mut self, which: Adjustment, steps: i32) {
        let target = print_target(&self.config.print_command, self.event.printer.as_deref());
        let PrintTarget::Printer(name) = target else {
            return;
        };
        self.printers.step_color(&name, which, steps);
        let colors = self.printers.colors(&name);
        match self.printers.save(Path::new(PRINTERS_FILE)) {
            Ok(()) => {
                self.unsaved.record(Change::Colors, true);
                log::info!("Printer {name:?}: colors {colors}, saved in {PRINTERS_FILE}");
            }
            Err(e) => {
                self.unsaved.record(Change::Colors, false);
                log::error!("Printer {name:?}: colors {colors}, not saved: {e:#}");
            }
        }
    }

    /// «Imprimir prueba»: prints the newest saved print again on the chosen
    /// printer, in the background, one test at a time.
    pub(super) fn start_test_print(&mut self, ctx: &egui::Context) {
        let target = print_target(&self.config.print_command, self.event.printer.as_deref());
        let PrintTarget::Printer(name) = target else {
            return;
        };
        if !self.test_print.start() {
            return;
        }
        let output_dir = self.output_dir.clone();
        let margins = self.printers.margins(&name);
        let colors = self.printers.colors(&name);
        let printer = name.clone();
        let spawned = self.spawn_job(ctx, "test print", move |report| {
            report(Report::TestPrinted(print_test(
                &output_dir,
                &printer,
                &margins,
                &colors,
            )));
        });
        if let Err(reason) = spawned {
            self.test_print.end(TestPrintEnd::Failed {
                printer: name,
                reason,
            });
        }
    }

    /// Opens the printer's maintenance tool for the chosen printer (Windows).
    pub(super) fn open_printer_maintenance(&mut self, ctx: &egui::Context) {
        self.event.maintenance_error = None;
        let printer = self.event.printer.clone();
        log::info!(
            "Opening the printer maintenance; chosen printer: {}",
            printer.as_deref().unwrap_or("none")
        );
        let spawned = self.spawn_job(ctx, "open printer maintenance", move |report| {
            if let Err(e) = open_maintenance(printer.as_deref()) {
                report(Report::MaintenanceFailed(format!(
                    "No se pudo abrir el mantenimiento de la impresora: {e:#}."
                )));
            }
        });
        if let Err(e) = spawned {
            self.maintenance_failed(format!(
                "No se pudo abrir el mantenimiento de la impresora: {e}."
            ));
        }
    }

    pub(super) fn maintenance_failed(&mut self, message: String) {
        log::error!("{message}");
        self.event.maintenance_error = Some(message);
    }

    /// Starts a preview job when the inputs changed and none is running.
    fn refresh_preview(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point();
        if (ppp - self.event.preview_ppp).abs() > 0.001 {
            // Made for the new size, so it stays sharp.
            self.event.preview_ppp = ppp;
            self.event.refresh.changed();
        }
        let TemplateLoad::Ready(layout) = &self.event.load else {
            return;
        };
        if !self.event.refresh.start() {
            return;
        }
        let layout = layout.clone();
        let text = self.event.text();
        let generation = self.event.generation;
        let (width, height) = layout.template.dimensions();
        let shown = fit_rect(
            vec2(width as f32, height as f32),
            Rect::from_min_size(Pos2::ZERO, PREVIEW_SIZE),
        )
        .size()
            * ppp;
        let max_side =
            (shown.max_elem().round() as usize).clamp(1, ctx.input(|i| i.max_texture_side));
        let spawned = self.spawn_job(ctx, "preview", move |report| {
            let print = compose_print(&layout, &[], &text);
            report(Report::PreviewReady {
                generation,
                image: texture_image(&print, max_side),
            });
        });
        if spawned.is_err() {
            self.event.refresh.finished();
        }
    }

    /// A preview job ended; its picture shows unless the template changed.
    pub(super) fn preview_ready(
        &mut self,
        ctx: &egui::Context,
        generation: u64,
        image: ColorImage,
    ) {
        self.event.refresh.finished();
        if generation == self.event.generation {
            let [width, height] = image.resolution();
            let size = (width as u32, height as u32);
            upload(&mut self.event.preview, ctx, "print preview", image, size);
        }
    }

    /// "Comenzar evento", "Configuración" and "Salir", in the order Tab
    /// reaches them.
    fn show_start_row(&mut self, ui: &mut Ui, row: Rect, now: Instant) {
        let configuration_width = text_width(ui, "Configuración", 22.0) + 56.0;
        let quit_width = text_width(ui, "Salir", 22.0) + 56.0;
        let [start, configuration, quit] = start_row(row, configuration_width, quit_width);
        let ready = matches!(self.event.load, TemplateLoad::Ready(_));
        let id = ui.make_persistent_id("start event");
        if gold_button(ui, start, id, "Comenzar evento", 30.0, ready).clicked() {
            self.start_event(ui.ctx(), now);
        }
        let id = ui.make_persistent_id("configuration");
        if outline_button(ui, configuration, id, "Configuración", 22.0, 10.0).clicked() {
            log::info!("Configuración was pressed");
            self.open_maintenance(ui.ctx());
        }
        let id = ui.make_persistent_id("quit");
        if outline_button(ui, quit, id, "Salir", 22.0, 10.0).clicked() {
            log::info!("Salir was pressed");
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    /// "Probar otra cámara" with its top-left corner at `top_left`: it does
    /// what C does. Always there, as a camera that works can still be the
    /// wrong one, such as a laptop's own.
    fn show_camera_button(&mut self, ui: &mut Ui, top_left: Pos2, now: Instant) {
        let size = vec2(
            text_width(ui, TRY_ANOTHER_CAMERA, 20.0) + 56.0,
            CAMERA_BUTTON_HEIGHT,
        );
        let id = ui.make_persistent_id("try another camera");
        let rect = Rect::from_min_size(top_left, size);
        if outline_button(ui, rect, id, TRY_ANOTHER_CAMERA, 20.0, 10.0).clicked() {
            self.switch_to_next_camera(ui.ctx(), now);
        }
    }

    /// Hands the screen to the guests with the event as chosen.
    fn start_event(&mut self, ctx: &egui::Context, now: Instant) {
        let TemplateLoad::Ready(layout) = &self.event.load else {
            return;
        };
        let wall_clock = Local::now().naive_local();
        let day = event_day(wall_clock);
        self.setup = EventSetup {
            layout: layout.clone(),
            text: self.event.text(),
            printer: self.event.printer.clone(),
            event_day: day,
            background: self.event.background,
        };
        self.booth = Booth::new(
            self.setup.layout.shots(),
            self.config.countdown(),
            self.config.processing(),
        );
        log::info!(
            "Event started for {}: template {}, lines {:?}, color {}, background {}, printer {}",
            self.setup.event_day,
            entry_label(self.event.template.as_deref()),
            self.setup.text.lines,
            self.event.color.label(),
            self.setup.background.label(),
            self.setup.printer.as_deref().unwrap_or("none"),
        );
        self.remember_event(day);
        self.check_folders(day);
        self.clean_old_folders(ctx, day);
        self.event.note = None;
        self.event.restored_text = false;
        self.event.notes.clear();
        self.screen = Screen::Booth;
        self.entered_booth_at = now;
        self.hint.start(now);
        self.last_activity = wall_clock;
        self.quit_guard = QuitGuard::default();
        self.clear_info_toast();
        ctx.memory_mut(|memory| memory.stop_text_input());
    }

    /// Writes the event's choices to `ultimo-evento.toml`, for the next start.
    fn remember_event(&self, day: NaiveDate) {
        let event = &self.event;
        let last = LastEvent {
            template: event.template.clone(),
            line1: event.line1.clone(),
            line2: event.line2.clone(),
            color: event.color,
            background: event.background,
            printer: event.printer.clone(),
            event_day: day.format("%Y-%m-%d").to_string(),
        };
        if let Err(e) = last.save(Path::new(LAST_EVENT_FILE)) {
            log::error!("Could not remember the event: {e:#}");
        }
    }

    /// Checks that the day's photos and prints can be saved. When they cannot,
    /// the red banner says so on both screens.
    fn check_folders(&mut self, day: NaiveDate) {
        self.save_problem = [
            storage::day_dir(&self.output_dir, day),
            storage::prints_dir(&self.output_dir, day),
        ]
        .iter()
        .find_map(|dir| storage::check_writable(dir).err())
        .map(|e| format!("{e:#}"));
        if let Some(problem) = &self.save_problem {
            log::error!("Photos cannot be saved: {problem}");
        }
    }

    /// Deletes the day folders more than a year older than `day` in a job;
    /// what it did shows on the event screen. A cleanup still running is left
    /// to finish and report.
    fn clean_old_folders(&mut self, ctx: &egui::Context, day: NaiveDate) {
        if self.event.cleaning {
            log::info!("The last cleanup of old photos is still running");
            return;
        }
        self.event.cleanup = None;
        self.event.cleaning = true;
        let output_dir = self.output_dir.clone();
        let spawned = self.spawn_job(ctx, "clean up old photos", move |report| {
            report(Report::CleanedUp(clean_old_days(&output_dir, day)));
        });
        if let Err(e) = spawned {
            self.cleanup_finished(CleanupReport {
                deleted: Vec::new(),
                message: Some(format!(
                    "No se pudo empezar a borrar las fotos antiguas ({e})."
                )),
            });
        }
    }

    /// The cleanup of old photos ended: its message shows on the event screen.
    pub(super) fn cleanup_finished(&mut self, report: CleanupReport) {
        self.event.cleaning = false;
        for name in &report.deleted {
            log::info!("Deleted the old photo folder {name}");
        }
        let Some(message) = report.message else {
            return;
        };
        // Without a deleted folder, the message is about a problem.
        let color = if report.deleted.is_empty() {
            log::warn!("{message}");
            WARNING
        } else {
            log::info!("{message}");
            NOTE
        };
        self.event.cleanup = Some((message, color));
    }

    /// The print preview, and under it the camera and its state. Returns the
    /// top-left corner of "Probar otra cámara" (see [`camera_button_top`]).
    fn paint_aside(&self, painter: &Painter, aside: Rect, status: &CameraStatus) -> Pos2 {
        let preview = preview_rect(aside);
        match &self.event.preview {
            Some(picture) => {
                let rect = fit_rect(vec2(picture.width as f32, picture.height as f32), preview);
                let shadow = Shadow {
                    offset: [0, 14],
                    blur: 36,
                    spread: 0,
                    color: Color32::from_black_alpha(140),
                };
                painter.add(shadow.as_shape(rect, 0.0));
                let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
                painter.image(picture.texture.id(), rect, uv, Color32::WHITE);
            }
            None => {
                painter.rect_filled(preview, 0.0, FIELD_FILL);
                if matches!(self.event.load, TemplateLoad::Loading) {
                    painter.text(
                        preview.center(),
                        Align2::CENTER_CENTER,
                        "Cargando la plantilla…",
                        font(18.0),
                        NOTE,
                    );
                }
            }
        }

        let camera = Rect::from_min_size(
            pos2(preview.left(), preview.bottom() + CAMERA_GAP),
            Vec2::splat(CAMERA_SIDE),
        );
        let shown = shown_status(status.clone(), &self.previous_failure);
        let picture = self
            .preview
            .as_ref()
            .filter(|_| matches!(shown, CameraStatus::Running { .. }));
        match picture {
            Some(picture) => {
                let crop = cover_crop(picture.width, picture.height, 1, 1);
                let uv = crop_uv(
                    crop,
                    picture.width,
                    picture.height,
                    mirrored(OnScreen::Live, self.config.mirror_preview),
                );
                painter.add(
                    RectShape::filled(camera, CornerRadius::same(6), Color32::WHITE)
                        .with_texture(picture.texture.id(), uv),
                );
            }
            None => {
                painter.rect_filled(camera, 6.0, FIELD_FILL);
            }
        }
        let (dot, text, color) = match &shown {
            CameraStatus::Failed { reason } => (ERROR, reason.as_str(), ERROR),
            CameraStatus::Running { .. } if picture.is_some() => {
                (CAMERA_READY, "Cámara lista", IVORY)
            }
            _ => (WARNING, "Iniciando la cámara…", IVORY),
        };
        let text_left = camera.right() + 16.0 + 12.0 + 8.0;
        let width = preview.right() - text_left;
        // A long failure reason gets smaller type, down to 12, to fit beside
        // and under the camera view, above "Probar otra cámara".
        let room = aside.bottom() - camera.top() - CAMERA_BUTTON_GAP - CAMERA_BUTTON_HEIGHT;
        let layout = |size: f32| painter.layout(text.to_string(), font(size), color, width);
        let galley = [20.0, 18.0, 16.0, 14.0]
            .into_iter()
            .map(layout)
            .find(|galley| galley.size().y <= room)
            .unwrap_or_else(|| layout(12.0));
        let top = if galley.size().y <= CAMERA_SIDE {
            camera.center().y - galley.size().y / 2.0
        } else {
            camera.top()
        };
        let first_row = galley
            .rows
            .first()
            .map_or(galley.size().y / 2.0, |row| row.rect().center().y);
        let button_top = camera_button_top(aside, camera, top + galley.size().y);
        painter.circle_filled(pos2(camera.right() + 16.0 + 6.0, top + first_row), 6.0, dot);
        // Whatever still does not fit stops at the button.
        painter.with_clip_rect(aside.with_max_y(button_top)).galley(
            pos2(text_left, top),
            galley,
            color,
        );
        pos2(camera.left(), button_top)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::LastEvent;
    use chrono::NaiveDate;
    use std::path::Path;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }
    #[test]
    fn a_note_is_added_once() {
        let mut event = EventScreen::new(PathBuf::from("plantillas"), Arc::new(Layout::included()));
        event.add_note(crate::program::DAMAGED_NOTE);
        event.add_note(crate::program::DAMAGED_NOTE);
        assert_eq!(event.notes, vec![crate::program::DAMAGED_NOTE.to_string()]);
    }

    #[test]
    fn the_start_row_puts_configuration_between_start_and_quit() {
        let row = Rect::from_min_max(pos2(48.0, 616.0), pos2(884.0, 680.0));
        assert_eq!(
            start_row(row, 196.0, 101.0),
            [
                Rect::from_min_max(pos2(48.0, 616.0), pos2(555.0, 680.0)),
                Rect::from_min_max(pos2(571.0, 616.0), pos2(767.0, 680.0)),
                Rect::from_min_max(pos2(783.0, 616.0), pos2(884.0, 680.0)),
            ]
        );
    }

    fn last() -> LastEvent {
        LastEvent {
            template: Some("Boda naranja.png".into()),
            line1: "Ana".into(),
            line2: "Luis".into(),
            color: TextColor::Naranja,
            background: Background::Fireworks,
            printer: Some("Canon G1010 series".into()),
            event_day: "2026-12-04".into(),
        }
    }
    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn everything_is_remembered_on_the_same_event_day() {
        let c = initial_choices(
            Some(&last()),
            &strings(&["Boda naranja.png"]),
            &strings(&["Canon G1010 series", "Microsoft Print to PDF"]),
            Some("Microsoft Print to PDF"),
            day(2026, 12, 4),
        );
        assert_eq!(
            c,
            Choices {
                template: Some("Boda naranja.png".into()),
                color: Some(TextColor::Naranja),
                background: Background::Fireworks,
                printer: Some("Canon G1010 series".into()),
                line1: "Ana".into(),
                line2: "Luis".into(),
                restored_text: true,
                notes: vec![]
            }
        );
    }

    #[test]
    fn the_color_is_remembered_with_the_included_template() {
        let included = LastEvent {
            template: None,
            ..last()
        };
        let c = initial_choices(
            Some(&included),
            &[],
            &strings(&["Canon G1010 series"]),
            None,
            day(2026, 12, 4),
        );
        assert_eq!(
            (c.template, c.color, c.notes),
            (None, Some(TextColor::Naranja), vec![])
        );
    }

    #[test]
    fn the_next_event_starts_with_empty_lines() {
        let c = initial_choices(
            Some(&last()),
            &strings(&["Boda naranja.png"]),
            &strings(&["Canon G1010 series"]),
            None,
            day(2026, 12, 11),
        );
        assert_eq!(
            (c.line1.as_str(), c.line2.as_str(), c.restored_text),
            ("", "", false)
        );
        assert_eq!(
            (c.template.as_deref(), c.printer.as_deref()),
            (Some("Boda naranja.png"), Some("Canon G1010 series"))
        );
    }

    #[test]
    fn a_missing_template_falls_back_to_the_included_one_with_a_note() {
        let c = initial_choices(
            Some(&last()),
            &[],
            &strings(&["Canon G1010 series"]),
            None,
            day(2026, 12, 4),
        );
        assert_eq!((c.template, c.color), (None, None));
        assert_eq!(
            c.notes,
            [
                "La plantilla «Boda naranja» ya no está en la carpeta de plantillas; se eligió la plantilla incluida."
            ]
        );
    }

    #[test]
    fn a_missing_printer_falls_back_to_the_default_with_a_note() {
        let renamed = "Canon G1010 series (Copia 1)";
        let c = initial_choices(
            Some(&last()),
            &strings(&["Boda naranja.png"]),
            &strings(&[renamed]),
            Some(renamed),
            day(2026, 12, 4),
        );
        assert_eq!(c.printer.as_deref(), Some(renamed));
        assert_eq!(
            c.notes,
            [format!(
                "La impresora «Canon G1010 series» ya no está instalada; se eligió «{renamed}»."
            )]
        );
        let c = initial_choices(
            Some(&last()),
            &strings(&["Boda naranja.png"]),
            &[],
            None,
            day(2026, 12, 4),
        );
        assert_eq!(c.printer, None);
        assert_eq!(
            c.notes,
            ["La impresora «Canon G1010 series» ya no está instalada; se eligió «No imprimir»."]
        );
    }

    #[test]
    fn a_remembered_no_printer_stays() {
        let no_printer = LastEvent {
            printer: None,
            ..last()
        };
        let c = initial_choices(
            Some(&no_printer),
            &strings(&["Boda naranja.png"]),
            &strings(&["Canon G1010 series"]),
            Some("Canon G1010 series"),
            day(2026, 12, 4),
        );
        assert_eq!((c.printer, c.notes), (None, vec![]));
    }

    #[test]
    fn without_a_last_event_the_defaults_apply() {
        let c = initial_choices(
            None,
            &strings(&["Boda naranja.png"]),
            &strings(&["Canon G1010 series"]),
            Some("Canon G1010 series"),
            day(2026, 12, 4),
        );
        assert_eq!(
            c,
            Choices {
                template: None,
                color: None,
                background: Background::RedCurtain,
                printer: Some("Canon G1010 series".into()),
                line1: String::new(),
                line2: String::new(),
                restored_text: false,
                notes: vec![]
            }
        );
    }

    #[test]
    fn a_virtual_default_printer_is_never_chosen_by_itself() {
        let pdf = "Microsoft Print to PDF";
        let c = initial_choices(
            None,
            &[],
            &strings(&["Canon G1010 series", pdf]),
            Some(pdf),
            day(2026, 12, 4),
        );
        assert_eq!(c.printer.as_deref(), Some("Canon G1010 series"));
        let c = initial_choices(
            None,
            &[],
            &strings(&["Canon G1010 series", "Epson L3250", pdf]),
            Some(pdf),
            day(2026, 12, 4),
        );
        assert_eq!(c.printer, None);
        for name in [
            pdf,
            "Microsoft XPS Document Writer",
            "OneNote (Desktop)",
            "Fax",
        ] {
            assert!(is_virtual_printer(name), "{name}");
        }
        assert!(!is_virtual_printer("Canon G1010 series"));
    }

    #[test]
    fn the_default_printer_wins_among_real_printers() {
        let c = initial_choices(
            None,
            &[],
            &strings(&["Canon G1010 series", "Epson L3250"]),
            Some("Epson L3250"),
            day(2026, 12, 4),
        );
        assert_eq!(c.printer.as_deref(), Some("Epson L3250"));
    }

    #[test]
    fn a_remembered_virtual_printer_that_is_still_installed_stays() {
        let pdf = "Microsoft Print to PDF";
        let remembered = LastEvent {
            printer: Some(pdf.into()),
            ..last()
        };
        let c = initial_choices(
            Some(&remembered),
            &strings(&["Boda naranja.png"]),
            &strings(&["Canon G1010 series", pdf]),
            Some("Canon G1010 series"),
            day(2026, 12, 4),
        );
        assert_eq!((c.printer.as_deref(), c.notes), (Some(pdf), vec![]));
    }

    #[test]
    fn a_remembered_blank_text_is_not_marked_as_restored() {
        let blank = LastEvent {
            line1: String::new(),
            line2: "  ".into(),
            ..last()
        };
        let c = initial_choices(
            Some(&blank),
            &strings(&["Boda naranja.png"]),
            &strings(&["Canon G1010 series"]),
            None,
            day(2026, 12, 4),
        );
        assert!(!c.restored_text);
    }

    #[test]
    fn printer_notices() {
        assert_eq!(
            printer_notice(&[], &strings(&["lp"]), false),
            Some("Se usa el comando de impresión de photobooth.toml.")
        );
        assert_eq!(
            printer_notice(&[], &[], true),
            Some("No hay impresoras instaladas: las impresiones solo se guardarán.")
        );
        assert_eq!(printer_notice(&strings(&["Canon"]), &[], true), None);
        assert_eq!(printer_notice(&[], &[], false), None);
    }

    #[test]
    fn only_virtual_printers_count_as_no_printers() {
        assert_eq!(
            printer_notice(&strings(&["Microsoft Print to PDF", "Fax"]), &[], true),
            Some("No hay impresoras instaladas: las impresiones solo se guardarán.")
        );
        assert_eq!(
            printer_notice(
                &strings(&["Microsoft Print to PDF", "Canon G1010 series"]),
                &[],
                true
            ),
            None
        );
    }

    #[test]
    fn date_and_folder_lines() {
        assert_eq!(
            date_line(day(2026, 12, 4)),
            "Hoy es viernes 4 de diciembre de 2026"
        );
        let out = Path::new("fotos");
        assert_eq!(
            folder_line(out, day(2026, 12, 4)),
            format!(
                "Las fotos se guardan en: {}",
                out.join("2026-12-04").display()
            )
        );
    }

    #[test]
    fn warnings_name_unprintable_characters_and_tiny_lines() {
        let b = TEXT_BOXES[0];
        let [first, second] =
            field_warnings("Valentina Guadalupe Hernández Rodríguez", "Ana 😀", b);
        assert_eq!(first, ["La línea es muy larga; se imprimirá pequeña."]);
        assert_eq!(second, ["Estos caracteres no se pueden imprimir: 😀"]);
        assert_eq!(
            field_warnings("Ana", "", b),
            [Vec::<String>::new(), Vec::new()]
        );
        assert_eq!(
            field_warnings("", "Valentina Guadalupe Hernández Rodríguez", b)[1],
            ["La línea es muy larga; se imprimirá pequeña."]
        );
    }

    #[test]
    fn the_preview_gets_shorter_when_banners_take_room() {
        // On a 1280 x 720 screen the aside is 300 wide at the right, ends 40
        // above the bottom and starts 40 below the banners.
        let aside = |top: f32| Rect::from_min_max(pos2(932.0, top), pos2(1232.0, 680.0));
        let preview =
            |top: f32, height: f32| Rect::from_min_size(pos2(942.0, top), vec2(280.0, height));
        assert_eq!(preview_rect(aside(40.0)), preview(40.0, 420.0)); // no banner
        assert_eq!(preview_rect(aside(73.0)), preview(73.0, 407.0)); // one banner, 33 high
        assert_eq!(preview_rect(aside(600.0)), preview(600.0, 0.0));
    }

    #[test]
    fn the_camera_button_goes_under_the_camera_state_inside_the_aside() {
        let aside = |top: f32| Rect::from_min_max(pos2(932.0, top), pos2(1232.0, 680.0));
        let camera = |top: f32| Rect::from_min_size(pos2(942.0, top), Vec2::splat(120.0));
        // No banner: 16 under the camera view, or under a reason running lower.
        assert_eq!(camera_button_top(aside(40.0), camera(480.0), 552.0), 616.0);
        assert_eq!(camera_button_top(aside(40.0), camera(480.0), 610.0), 626.0);
        // A banner: a reason too long even at 12 runs past its room, and the
        // button keeps inside the aside, closer to it.
        assert_eq!(camera_button_top(aside(73.0), camera(500.0), 630.0), 636.0);
    }

    #[test]
    fn previews_run_one_at_a_time_and_always_catch_up() {
        let mut refresh = Refresh::default();
        assert!(!refresh.start()); // nothing changed yet
        refresh.changed();
        assert!(refresh.start());
        assert!(!refresh.start()); // one at a time
        refresh.changed();
        refresh.changed();
        refresh.finished();
        assert!(refresh.start()); // the newest inputs get their own preview
        refresh.finished();
        assert!(!refresh.start());
    }
}
