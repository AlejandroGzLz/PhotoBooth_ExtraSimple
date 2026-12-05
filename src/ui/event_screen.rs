//! The event screen: the operator picks the template, the text, its color and
//! the guests' background, checks the preview and starts the event.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use chrono::Local;
use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, Margin, Painter, Pos2, Rect, ScrollArea,
    Sense, Stroke, TextEdit, Ui, UiBuilder, Vec2, ViewportCommand,
    epaint::{RectShape, Shadow},
    pos2, vec2,
};

use super::booth_screen::crop_uv;
use super::widgets::{
    FIELD_BORDER, FIELD_FILL, GROUND, IVORY, ROW_HEIGHT, choice_row, drop_down, focus_outline,
    form_row, message, outline_button, text_width,
};
use super::{
    ERROR_RED, EventSetup, PhotoboothApp, Picture, QuitGuard, Report, Screen, compose_print,
    cover_crop, fit_rect, font, label, shown_status, texture_image, upload,
};
use crate::camera::CameraStatus;
use crate::event::{Background, MAX_LINE_CHARS, TextColor, event_day, event_lines, suggest_color};
use crate::print::compose::EventText;
use crate::print::layout::{
    Layout, Slot, TEXT_BOXES, decoration_color, template_files, template_label,
};
use crate::print::printer::open_folder;
use crate::print::text::{MIN_READABLE_SIZE, fit_lines, missing_chars};
use crate::session::Booth;

// The look of `Evento.dc.html`, besides its widgets' (in `widgets`). Sizes
// are points; the window always measures at least 1280 x 720 points (see
// `ui_scale`).
const GOLD: Color32 = Color32::from_rgb(0xC7, 0xA3, 0x4F);
const NOTE: Color32 = Color32::from_rgb(0xCB, 0xBD, 0xA9);
const WARNING: Color32 = Color32::from_rgb(0xE8, 0xCD, 0x86);
const ERROR: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x80);
const CAMERA_READY: Color32 = Color32::from_rgb(0x5B, 0xBF, 0x7A);

const MARGIN_Y: f32 = 40.0;
const MARGIN_X: f32 = 48.0;
const COLUMN_GAP: f32 = 48.0;
const ASIDE_WIDTH: f32 = 300.0;
const PREVIEW_SIZE: Vec2 = vec2(280.0, 420.0);
const CAMERA_SIDE: f32 = 120.0;
const ROW_GAP: f32 = 12.0;
const START_HEIGHT: f32 = 64.0;
/// Focus outlines reach this far outside their widget: 2 away, 3 wide.
const OUTLINE_REACH: f32 = 5.0;

/// How the included template is called in the list.
const INCLUDED_TEMPLATE: &str = "Plantilla sin logos (incluida)";
const NEW_DAY_NOTE: &str = "Empezó un nuevo día: escribe el texto del nuevo evento.";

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
    folder_error: Option<String>,
    refresh: Refresh,
    preview: Option<Picture>,
    /// The pixels per point the preview is made for.
    preview_ppp: f32,
    /// Put the cursor in the first line on the next frame.
    focus_first_line: bool,
}

impl EventScreen {
    /// Starts with the included template, already loaded as `included`, and
    /// the color its decoration suggests.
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
            folder_error: None,
            refresh,
            preview: None,
            preview_ppp: 0.0,
            focus_first_line: true,
        }
    }

    /// The screen shows again: the cursor goes back to the first line.
    pub(super) fn reopen(&mut self) {
        self.focus_first_line = true;
    }

    /// A new event day: the text belonged to the last event.
    pub(super) fn new_day(&mut self) {
        self.line1.clear();
        self.line2.clear();
        self.text_changed();
        self.note = Some(NEW_DAY_NOTE.to_string());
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

impl PhotoboothApp {
    /// Lays out the event screen and does what the operator asks on it.
    pub(super) fn show_event_screen(&mut self, ui: &mut Ui, status: &CameraStatus, now: Instant) {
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

        // The bottom of the form: why "Comenzar evento" is off, then its row.
        let start_row =
            Rect::from_min_max(pos2(form.left(), form.bottom() - START_HEIGHT), form.max);
        let mut fields_bottom = start_row.top() - 14.0;
        let blocked = self.event.start_blocked().map(|(text, color)| {
            let galley = ui.painter().layout(text, font(16.0), color, form.width());
            fields_bottom -= galley.size().y;
            (pos2(form.left(), fields_bottom), galley, color)
        });
        let fields = Rect::from_min_max(form.min, pos2(form.right(), fields_bottom - ROW_GAP));

        self.show_fields(ui, fields);
        if let Some((pos, galley, color)) = blocked {
            ui.painter().galley(pos, galley, color);
        }
        self.show_start_row(ui, start_row, now);
        self.paint_aside(ui.painter(), aside, status);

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
            let (_, rect) = ui.allocate_space(vec2(text_width(ui, text, 18.0) + 32.0, ROW_HEIGHT));
            let id = ui.make_persistent_id("open templates folder");
            if outline_button(ui, rect, id, text, 18.0, 8.0).clicked() {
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
            self.choose_template(ui.ctx(), choice);
        }
    }

    /// A text field for one line of the print.
    fn line_field(&mut self, ui: &mut Ui, field: usize) {
        let text = if field == 0 {
            &mut self.event.line1
        } else {
            &mut self.event.line2
        };
        let frame = egui::Frame::new()
            .fill(FIELD_FILL)
            .stroke(Stroke::new(1.0, FIELD_BORDER))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(12, 0));
        let response = ui.add(
            TextEdit::singleline(text)
                .id_salt(("line", field))
                .char_limit(MAX_LINE_CHARS)
                .font(font(22.0))
                .text_color(IVORY)
                .frame(frame)
                .desired_width(420.0)
                .min_size(vec2(420.0, ROW_HEIGHT))
                .align(Align2::LEFT_CENTER),
        );
        if response.changed() {
            self.event.text_changed();
        }
        if field == 0 && self.event.focus_first_line {
            self.event.focus_first_line = false;
            response.request_focus();
        }
        focus_outline(ui.painter(), &response, 8.0);
    }

    /// Loads `choice` in a job, unless it is already chosen and did not fail.
    fn choose_template(&mut self, ctx: &egui::Context, choice: Option<String>) {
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
        match layout {
            Ok(layout) => {
                log::info!("Template loaded: {} photo(s)", layout.shots());
                if let Some(color) = suggest_color(decoration_color(&layout.template)) {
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

    /// "Comenzar evento" and "Salir".
    fn show_start_row(&mut self, ui: &mut Ui, row: Rect, now: Instant) {
        let quit_width = text_width(ui, "Salir", 22.0) + 56.0;
        let quit = Rect::from_min_max(pos2(row.right() - quit_width, row.top()), row.max);
        let start = Rect::from_min_max(row.min, pos2(quit.left() - 16.0, row.bottom()));
        let ready = matches!(self.event.load, TemplateLoad::Ready(_));
        let sense = if ready {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(start, ui.make_persistent_id("start event"), sense);
        let fill = match (ready, response.hovered()) {
            (false, _) => GOLD.gamma_multiply(0.4),
            (true, true) => Color32::from_rgb(0xD4, 0xB2, 0x62),
            (true, false) => GOLD,
        };
        ui.painter().rect_filled(start, 10.0, fill);
        ui.painter().text(
            start.center(),
            Align2::CENTER_CENTER,
            "Comenzar evento",
            font(30.0),
            GROUND,
        );
        focus_outline(ui.painter(), &response, 10.0);
        if response.clicked() {
            self.start_event(ui.ctx(), now);
        }
        let id = ui.make_persistent_id("quit");
        if outline_button(ui, quit, id, "Salir", 22.0, 10.0).clicked() {
            log::info!("Salir was pressed");
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    /// Hands the screen to the guests with the event as chosen.
    fn start_event(&mut self, ctx: &egui::Context, now: Instant) {
        let TemplateLoad::Ready(layout) = &self.event.load else {
            return;
        };
        let wall_clock = Local::now().naive_local();
        self.setup = EventSetup {
            layout: layout.clone(),
            text: self.event.text(),
            printer: None,
            event_day: event_day(wall_clock),
            background: self.event.background,
        };
        self.booth = Booth::new(
            self.setup.layout.shots(),
            self.config.countdown(),
            self.config.processing(),
        );
        log::info!(
            "Event started for {}: template {}, lines {:?}, color {}, background {}",
            self.setup.event_day,
            entry_label(self.event.template.as_deref()),
            self.setup.text.lines,
            self.event.color.label(),
            self.setup.background.label(),
        );
        self.event.note = None;
        self.screen = Screen::Booth;
        self.entered_booth_at = now;
        self.last_activity = wall_clock;
        self.quit_guard = QuitGuard::default();
        self.clear_info_toast();
        ctx.memory_mut(|memory| memory.stop_text_input());
    }

    /// The print preview, and under it the camera and its state.
    fn paint_aside(&self, painter: &Painter, aside: Rect, status: &CameraStatus) {
        let preview = Rect::from_min_size(
            pos2(aside.center().x - PREVIEW_SIZE.x / 2.0, aside.top()),
            PREVIEW_SIZE,
        );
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
            pos2(preview.left(), preview.bottom() + 20.0),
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
                    self.config.mirror_preview,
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
        // and under the camera view.
        let room = aside.bottom() - camera.top();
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
        painter.circle_filled(pos2(camera.right() + 16.0 + 6.0, top + first_row), 6.0, dot);
        painter
            .with_clip_rect(aside)
            .galley(pos2(text_left, top), galley, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
