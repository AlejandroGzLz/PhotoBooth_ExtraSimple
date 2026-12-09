//! The «Color de la impresión» page of «Configuración»: the chosen printer's
//! four color values, each with «−» and «+», and «Imprimir prueba» with the
//! text that says how the test print went. What the page shows, the test
//! print's state, the page's layout and its drawing, and the cover that takes
//! stray presses after the panel switches pages.

use std::time::Duration;

use eframe::egui::{self, Align2, Id, Order, Rect, pos2, vec2};

use super::event_screen::NOTE;
use super::font;
use super::maintenance::{
    BUTTON_HEIGHT, BUTTON_WIDTH, CLOSE_WIDTH, COLUMN_GAP, GAP, ITEM_GAP, NAME_HEIGHT, PADDING_X,
    PADDING_Y, PANEL_WIDTH, PRINTER_WIDTH, PROGRAM_WIDTH, TEXT_GAP, TEXT_ROWS, TEXT_WIDTH,
    TITLE_HEIGHT, name_galley, row_items, show_framed, text_galley,
};
use super::touch::Presses;
use super::widgets::{IVORY, outline_button_enabled};
use crate::print::color::{Adjustment, PrintColors, color_buttons, color_text};
use crate::print::printer::TestPrintEnd;
use crate::program::Tone;

pub const COLOR_NOTE: &str = "Solo cambia lo que se manda a esta impresora: las fotos guardadas y la pantalla quedan igual. Si un color sale apagado en el papel, súbelo de 5 en 5. La saturación hace todos los colores más vivos o más apagados.";
pub const COLORS_UNSAVED: &str =
    "No se pudieron guardar los colores; se usarán hasta cerrar el programa.";
pub const TEST_READY: &str =
    "Imprime otra vez la última impresión con estos colores, para compararla con la anterior.";
pub const TEST_SENDING: &str = "Mandando la prueba a la impresora…";
pub const TEST_SENT: &str = "Se mandó la prueba a la impresora. Si un color sigue apagado, súbelo otros 5 y prueba de nuevo.";
pub const TEST_NO_PRINT: &str = "Todavía no hay impresiones para probar: toma primero una sesión.";

/// Where the test print is: ready to start, on its way to the printer, or
/// ended, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestPrint {
    Ready,
    Sending,
    Ended(TestPrintEnd),
}

impl TestPrint {
    /// The text beside «Imprimir prueba», and its tone.
    pub fn text(&self) -> (String, Tone) {
        match self {
            TestPrint::Ready => (TEST_READY.to_string(), Tone::Note),
            TestPrint::Sending => (TEST_SENDING.to_string(), Tone::Note),
            TestPrint::Ended(TestPrintEnd::Sent) => (TEST_SENT.to_string(), Tone::Good),
            TestPrint::Ended(TestPrintEnd::NoPrint) => (TEST_NO_PRINT.to_string(), Tone::Note),
            TestPrint::Ended(TestPrintEnd::Unreadable { file, reason }) => (
                format!("No se pudo leer la última impresión ({file}): {reason}."),
                Tone::Problem,
            ),
            TestPrint::Ended(TestPrintEnd::Failed { printer, reason }) => (
                format!("No se pudo imprimir la prueba en «{printer}»: {reason}."),
                Tone::Problem,
            ),
        }
    }

    /// Starts a test print; `false`, changing nothing, while one is on its way.
    pub fn start(&mut self) -> bool {
        if self.sending() {
            return false;
        }
        *self = TestPrint::Sending;
        true
    }

    /// The test print ended as `end` says.
    pub fn end(&mut self, end: TestPrintEnd) {
        *self = TestPrint::Ended(end);
    }

    /// Whether a test print is on its way, so «Imprimir prueba» is off.
    pub fn sending(&self) -> bool {
        matches!(self, TestPrint::Sending)
    }

    /// The page opened again: a finished test goes back to `Ready`, so its
    /// result is only in the log; one on its way keeps going and shows how it
    /// ended when it does.
    pub fn reopened(&mut self) {
        if matches!(self, TestPrint::Ended(_)) {
            *self = TestPrint::Ready;
        }
    }
}

/// What the page shows: the chosen printer's name and colors, whether the
/// last save of the colors failed, and the test print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorView {
    pub name: String,
    pub colors: PrintColors,
    pub unsaved: bool,
    pub test: TestPrint,
}

impl ColorView {
    /// The note at the top of the right column, and its tone. While the last
    /// save of the colors failed, the message that says so takes its place.
    pub fn note(&self) -> (&'static str, Tone) {
        if self.unsaved {
            (COLORS_UNSAVED, Tone::Problem)
        } else {
            (COLOR_NOTE, Tone::Note)
        }
    }
}

// The look of `Color-Impresion.dc.html`, in points; the other sizes are
// «Configuración»'s.
/// A row's label: «Saturación», «Cian», «Magenta» or «Amarillo».
pub const LABEL_WIDTH: f32 = 110.0;
/// A row's value, between its «−» and «+».
pub const VALUE_WIDTH: f32 = 80.0;
/// The most rows the note takes before «…».
pub const NOTE_ROWS: usize = 3;

/// The measured heights of the page's texts.
pub struct ColorParts {
    /// The note, or the failed save's message in its place.
    pub note: f32,
    /// The text beside «Imprimir prueba».
    pub test_text: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorLayout {
    pub panel: Rect,
    pub title: Rect,
    /// The chosen printer's name.
    pub name: Rect,
    /// For each of [`Adjustment::ALL`], in its order: the label, «−», the
    /// value and «+».
    pub rows: [[Rect; 4]; 4],
    pub note: Rect,
    /// «Imprimir prueba», and its text beside it.
    pub test: Rect,
    pub test_text: Rect,
    /// «Regresar».
    pub back: Rect,
}

/// Where everything goes: the page centered on `screen`, the title, then the
/// printer's name and the four rows on the left, beside the note and the test
/// row on the right, then «Regresar» at the bottom right, under the taller
/// column.
pub fn color_layout(screen: Rect, parts: &ColorParts) -> ColorLayout {
    // Positions relative to the page's top-left corner.
    let rect = |x: f32, y: f32, width: f32, height: f32| {
        Rect::from_min_size(pos2(x, y), vec2(width, height))
    };
    let title = rect(
        PADDING_X,
        PADDING_Y,
        PANEL_WIDTH - 2.0 * PADDING_X,
        TITLE_HEIGHT,
    );
    let top = title.bottom() + GAP;

    let name = rect(PADDING_X, top, PRINTER_WIDTH, NAME_HEIGHT);
    let mut y = name.bottom() + ITEM_GAP;
    let rows = Adjustment::ALL.map(|_| {
        let row = rect(PADDING_X, y, PRINTER_WIDTH, BUTTON_HEIGHT);
        y = row.bottom() + ITEM_GAP;
        row_items(
            row,
            [LABEL_WIDTH, BUTTON_HEIGHT, VALUE_WIDTH, BUTTON_HEIGHT],
        )
    });
    let left_bottom = y - ITEM_GAP;

    let x = PADDING_X + PRINTER_WIDTH + COLUMN_GAP;
    let note = rect(x, top, PROGRAM_WIDTH, parts.note);
    // The test row, as «Programa»'s rows are: the button and its text beside
    // it, both centered on the row.
    let row_top = note.bottom() + ITEM_GAP;
    let height = parts.test_text.max(BUTTON_HEIGHT);
    let test = rect(
        x,
        row_top + (height - BUTTON_HEIGHT) / 2.0,
        BUTTON_WIDTH,
        BUTTON_HEIGHT,
    );
    let test_text = rect(
        x + BUTTON_WIDTH + TEXT_GAP,
        row_top + (height - parts.test_text) / 2.0,
        TEXT_WIDTH,
        parts.test_text,
    );
    let right_bottom = row_top + height;

    let back = rect(
        PANEL_WIDTH - PADDING_X - CLOSE_WIDTH,
        left_bottom.max(right_bottom) + GAP,
        CLOSE_WIDTH,
        BUTTON_HEIGHT,
    );
    let size = vec2(PANEL_WIDTH, back.bottom() + PADDING_Y);
    let origin = (screen.center() - size / 2.0).to_vec2();
    let place = |r: Rect| r.translate(origin);
    ColorLayout {
        panel: Rect::from_min_size(origin.to_pos2(), size),
        title: place(title),
        name: place(name),
        rows: rows.map(|items| items.map(place)),
        note: place(note),
        test: place(test),
        test_text: place(test_text),
        back: place(back),
    }
}

/// What the operator did on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorAction {
    /// «−» on a row: 5 less.
    Down(Adjustment),
    /// «+» on a row: 5 more.
    Up(Adjustment),
    /// «Imprimir prueba».
    Test,
    /// «Regresar», Esc or a tap outside the page: back to «Configuración».
    Back,
}

/// Shows the page over the dimmed screen, framed as «Configuración» is:
/// «Regresar», Esc or a tap outside it go back. Tab goes through the rows'
/// «−» and «+», from «Saturación» to «Amarillo», then «Imprimir prueba», then
/// «Regresar».
pub(super) fn show_color_panel(
    ctx: &egui::Context,
    screen: Rect,
    view: &ColorView,
) -> Option<ColorAction> {
    let measure = ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        Id::unique("print color text"),
    ));
    let (note_text, note_tone) = view.note();
    let note = text_galley(
        &measure,
        &[(note_text.to_string(), note_tone)],
        PROGRAM_WIDTH,
        NOTE_ROWS,
    );
    let test_text = text_galley(&measure, &[view.test.text()], TEXT_WIDTH, TEXT_ROWS);
    let name = name_galley(&measure, &view.name);
    let parts = ColorParts {
        note: note.size().y,
        test_text: test_text.size().y,
    };
    let layout = color_layout(screen, &parts);
    let id = Id::unique("print color page");
    let (action, closing) = show_framed(ctx, id, screen, layout.panel, |ui, shift| {
        let at = |r: Rect| r.translate(shift);
        let painter = ui.painter();
        painter.text(
            at(layout.title).left_center(),
            Align2::LEFT_CENTER,
            "Color de la impresión",
            font(40.0),
            IVORY,
        );
        let name_row = at(layout.name);
        let top_left = pos2(name_row.left(), name_row.center().y - name.size().y / 2.0);
        painter.galley(top_left, name, IVORY);
        let mut action = None;
        for (which, items) in Adjustment::ALL.into_iter().zip(layout.rows) {
            let [label, down, value, up] = items.map(at);
            let amount = view.colors.get(which);
            let (less, more) = color_buttons(amount);
            painter.text(
                label.left_center(),
                Align2::LEFT_CENTER,
                which.label(),
                font(22.0),
                IVORY,
            );
            let id_down = id.with((which.key(), "down"));
            if outline_button_enabled(ui, down, id_down, "−", 34.0, 10.0, less).clicked() {
                action = Some(ColorAction::Down(which));
            }
            painter.text(
                value.center(),
                Align2::CENTER_CENTER,
                color_text(amount),
                font(26.0),
                IVORY,
            );
            let id_up = id.with((which.key(), "up"));
            if outline_button_enabled(ui, up, id_up, "+", 34.0, 10.0, more).clicked() {
                action = Some(ColorAction::Up(which));
            }
        }
        painter.galley(at(layout.note).min, note, NOTE);
        let test = outline_button_enabled(
            ui,
            at(layout.test),
            id.with("test"),
            "Imprimir prueba",
            22.0,
            10.0,
            !view.test.sending(),
        );
        if test.clicked() {
            action = Some(ColorAction::Test);
        }
        painter.galley(at(layout.test_text).min, test_text, NOTE);
        let back = outline_button_enabled(
            ui,
            at(layout.back),
            id.with("back"),
            "Regresar",
            22.0,
            10.0,
            true,
        );
        if back.clicked() {
            action = Some(ColorAction::Back);
        }
        action
    });
    action.or(closing.then_some(ColorAction::Back))
}

/// After the panel switched pages, covers the whole `screen`, unseen and
/// above the panel, while a finger may still press: a finger lifted after the
/// switch, or the mouse press Windows makes from a touch a frame or more
/// later, then reaches nothing on the page that just opened (its backdrop
/// would go back, and one of its buttons may lie where the old page's was).
/// Returns whether the screen is still covered: `false`, drawing nothing,
/// once `presses` are quiet (no finger down, none lifted lately). While it
/// is, the screen repaints every 50 ms, so that the cover comes down in time.
pub(super) fn cover_after_switch(ctx: &egui::Context, screen: Rect, presses: &Presses) -> bool {
    if presses.quiet {
        return false;
    }
    // An empty area, interactable as areas are, so it takes the presses on
    // the whole screen. It keeps one id: egui gives a new area no presses on
    // its first frame, and remembers one it has shown, so after its first use
    // the cover takes them at once.
    egui::Area::new(Id::unique("panel switch cover"))
        .order(Order::Tooltip)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(ctx, |ui| ui.expand_to_include_rect(screen));
    ctx.request_repaint_after(Duration::from_millis(50));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::print::color::{Adjustment, PrintColors};
    use crate::ui::maintenance::painter_at;
    use eframe::egui::{Order, Painter, Pos2, pos2, vec2};

    fn view(test: TestPrint) -> ColorView {
        ColorView {
            name: "Canon G1010 series".into(),
            colors: PrintColors::default(),
            unsaved: false,
            test,
        }
    }

    #[test]
    fn each_test_state_says_how_it_went() {
        let file = "photobooth_20261209_153000_print.jpg";
        let cases = [
            (
                TestPrint::Ready,
                "Imprime otra vez la última impresión con estos colores, para compararla con la anterior.",
                Tone::Note,
            ),
            (
                TestPrint::Sending,
                "Mandando la prueba a la impresora…",
                Tone::Note,
            ),
            (
                TestPrint::Ended(TestPrintEnd::Sent),
                "Se mandó la prueba a la impresora. Si un color sigue apagado, súbelo otros 5 y prueba de nuevo.",
                Tone::Good,
            ),
            (
                TestPrint::Ended(TestPrintEnd::NoPrint),
                "Todavía no hay impresiones para probar: toma primero una sesión.",
                Tone::Note,
            ),
            (
                TestPrint::Ended(TestPrintEnd::Unreadable {
                    file: file.into(),
                    reason: "no es un JPEG".into(),
                }),
                "No se pudo leer la última impresión (photobooth_20261209_153000_print.jpg): no es un JPEG.",
                Tone::Problem,
            ),
            (
                TestPrint::Ended(TestPrintEnd::Failed {
                    printer: "Canon G1010 series".into(),
                    reason: "la impresora no respondió".into(),
                }),
                "No se pudo imprimir la prueba en «Canon G1010 series»: la impresora no respondió.",
                Tone::Problem,
            ),
        ];
        for (state, text, tone) in cases {
            assert_eq!(state.text(), (text.to_string(), tone));
        }
    }

    #[test]
    fn one_test_at_a_time_and_reopening_forgets_a_finished_one() {
        let mut test = TestPrint::Ready;
        assert!(test.start());
        assert!(!test.start() && test.sending(), "one is on its way");
        test.reopened();
        assert_eq!(test, TestPrint::Sending, "a test on its way keeps going");
        test.end(TestPrintEnd::Sent);
        assert_eq!(test, TestPrint::Ended(TestPrintEnd::Sent));
        test.reopened();
        assert_eq!(test, TestPrint::Ready);
        test.end(TestPrintEnd::NoPrint);
        assert!(test.start(), "a finished test lets another start");
    }

    #[test]
    fn a_failed_save_takes_the_notes_place() {
        assert_eq!(view(TestPrint::Ready).note(), (COLOR_NOTE, Tone::Note));
        let unsaved = ColorView {
            unsaved: true,
            ..view(TestPrint::Ready)
        };
        assert_eq!(unsaved.note(), (COLORS_UNSAVED, Tone::Problem));
        assert_eq!(
            COLOR_NOTE,
            "Solo cambia lo que se manda a esta impresora: las fotos guardadas y la pantalla quedan igual. Si un color sale apagado en el papel, súbelo de 5 en 5. La saturación hace todos los colores más vivos o más apagados."
        );
        assert_eq!(
            COLORS_UNSAVED,
            "No se pudieron guardar los colores; se usarán hasta cerrar el programa."
        );
    }

    /// The page with its tallest texts: the 3-row note and the test's text at 4 rows.
    fn tallest(painter: &Painter) -> ColorParts {
        let note = [(COLOR_NOTE.to_string(), Tone::Note)];
        let long = [("palabra ".repeat(200), Tone::Problem)];
        ColorParts {
            note: text_galley(painter, &note, PROGRAM_WIDTH, NOTE_ROWS)
                .size()
                .y,
            test_text: text_galley(painter, &long, TEXT_WIDTH, TEXT_ROWS).size().y,
        }
    }

    #[test]
    fn the_page_fits_and_nothing_overlaps() {
        for (size, pixels_per_point) in [
            (vec2(1280.0, 720.0), 1.0),
            (vec2(1280.0, 960.0), 1.0),
            (vec2(1280.0, 720.0), 1.5),
            (vec2(1280.0, 960.0), 1.5),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let l = color_layout(screen, &tallest(&painter_at(screen, pixels_per_point)));
            assert!(
                screen.contains_rect(l.panel) && l.panel.width() == PANEL_WIDTH,
                "{size:?}: {:?}",
                l.panel
            );
            assert!((l.panel.center() - screen.center()).length() < 1.0);
            let buttons: Vec<Rect> = l
                .rows
                .iter()
                .flat_map(|row| [row[1], row[3]])
                .chain([l.test, l.back])
                .collect();
            assert!(
                buttons
                    .iter()
                    .all(|button| button.height() >= 64.0 && button.width() >= 64.0)
            );
            let all: Vec<Rect> = [l.title, l.name, l.note, l.test, l.test_text, l.back]
                .into_iter()
                .chain(l.rows.into_iter().flatten())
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
    fn the_page_sits_where_the_mockup_puts_it() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let l = color_layout(screen, &tallest(&painter_at(screen, 1.0)));
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        assert_eq!(l.panel, at(24.0, 90.0, 1232.0, 540.0));
        assert_eq!(l.title.min, pos2(60.0, 118.0));
        assert_eq!(l.name, at(60.0, 182.0, 360.0, 24.0));
        assert_eq!(l.rows.map(|row| row[0].top()), [220.0, 298.0, 376.0, 454.0]);
        assert_eq!(
            l.rows[0].map(|item| (item.left(), item.width(), item.height())),
            [
                (60.0, 110.0, 64.0),
                (180.0, 64.0, 64.0),
                (254.0, 80.0, 64.0),
                (344.0, 64.0, 64.0)
            ]
        );
        assert_eq!(l.note, at(460.0, 182.0, 760.0, 66.0));
        // The test row starts 14 under the note, at 262, and is 88 tall.
        assert_eq!(l.test_text, at(740.0, 262.0, 480.0, 88.0));
        assert_eq!(l.test, at(460.0, 274.0, 260.0, 64.0));
        assert_eq!(l.back, at(1100.0, 538.0, 120.0, 64.0));
    }

    #[test]
    fn the_texts_show_whole_at_both_scales() {
        let ended = |end| TestPrint::Ended(end);
        let states = [
            TestPrint::Ready,
            TestPrint::Sending,
            ended(TestPrintEnd::Sent),
            ended(TestPrintEnd::NoPrint),
            ended(TestPrintEnd::Unreadable {
                file: "photobooth_20261209_153000_print_2.jpg".into(),
                reason: "x".into(),
            }),
            ended(TestPrintEnd::Failed {
                printer: "Canon G1010 series".into(),
                reason: "x".into(),
            }),
        ];
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        for pixels_per_point in [1.0, 1.5] {
            let p = painter_at(screen, pixels_per_point);
            for state in &states {
                assert!(
                    !text_galley(&p, &[state.text()], TEXT_WIDTH, TEXT_ROWS).elided,
                    "{:?}",
                    state.text()
                );
            }
            for (text, rows) in [(COLOR_NOTE, NOTE_ROWS), (COLORS_UNSAVED, 1)] {
                let lines = [(text.to_string(), Tone::Note)];
                assert!(
                    !text_galley(&p, &lines, PROGRAM_WIDTH, rows).elided,
                    "{text}"
                );
            }
            for which in Adjustment::ALL {
                assert!(
                    p.layout_no_wrap(which.label().into(), font(22.0), IVORY)
                        .size()
                        .x
                        <= LABEL_WIDTH
                );
            }
            for value in [-50, 50] {
                assert!(
                    p.layout_no_wrap(color_text(value), font(26.0), IVORY)
                        .size()
                        .x
                        <= VALUE_WIDTH
                );
            }
            let long = name_galley(&p, &"Impresora de la sala de eventos ".repeat(4));
            assert!(
                long.elided && long.rows.len() == 1,
                "the name stays on one row"
            );
        }
    }

    #[test]
    fn after_a_switch_the_screen_is_covered_until_the_presses_are_quiet() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        for quiet in [false, true] {
            let ctx = egui::Context::default();
            let presses = Presses { at: vec![], quiet };
            let mut covering = None;
            // egui measures a new area on its first frame and uses that size after.
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| {
                    show_color_panel(ui.ctx(), screen, &view(TestPrint::Ready));
                    covering = Some(cover_after_switch(ui.ctx(), screen, &presses));
                })
                .drop_without_applying_deltas();
            }
            assert_eq!(covering, Some(!quiet));
            // Under the page (where «Color de la impresión» was) and on «Regresar».
            for spot in [pos2(240.0, 660.0), pos2(1160.0, 590.0)] {
                let covered =
                    ctx.layer_id_at(spot).map(|layer| layer.order) == Some(Order::Tooltip);
                assert_eq!(covered, !quiet, "{spot:?}");
            }
        }
    }
}
