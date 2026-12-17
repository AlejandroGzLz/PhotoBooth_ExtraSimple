//! The «Color de la impresión» page of «Configuración»: the chosen printer's
//! seven color values, in two columns, each with «−» and «+», and «Imprimir prueba» with the
//! text that says how the test print went. What the page shows, the test
//! print's state, the page's layout and its drawing, and the cover that takes
//! stray presses after the panel switches pages.

use std::time::Duration;

use eframe::egui::{self, Align2, Id, Order, Rect, pos2, vec2};

use super::event_screen::NOTE;
use super::font;
use super::maintenance::{
    BUTTON_HEIGHT, BUTTON_WIDTH, COLUMN_GAP, ITEM_GAP, NAME_HEIGHT, PADDING_X, PRINTER_WIDTH,
    PROGRAM_WIDTH, TEXT_GAP, TEXT_ROWS, TEXT_WIDTH, name_galley, panel_bottom, panel_top,
    row_items, show_framed, show_stepper, text_galley,
};
use super::touch::Presses;
use super::widgets::{IVORY, outline_button_enabled};
use crate::print::color::{Adjustment, PrintColors, color_buttons, color_text};
use crate::print::printer::TestPrintEnd;
use crate::program::Tone;

pub const COLOR_NOTE: &str = "Solo cambia lo que se manda a esta impresora: las fotos guardadas y la pantalla quedan igual. Si un color sale apagado, súbelo de 5 en 5. Si los negros salen grises, sube «Sombras»; si toda la foto se ve plana, sube «Contraste».";
pub const COLORS_UNSAVED: &str =
    "No se pudieron guardar los colores; se usarán hasta cerrar el programa.";
pub const TEST_READY: &str =
    "Imprime otra vez la última impresión con estos colores, para compararla con la anterior.";
pub const TEST_SENDING: &str = "Mandando la prueba a la impresora…";
pub const TEST_SENT: &str =
    "Se mandó la prueba a la impresora. Si todavía falta, sube o baja otros 5 y prueba de nuevo.";
pub const TEST_NO_PRINT: &str = "Todavía no hay impresiones para probar: toma primero una sesión.";

pub const MARGINS_TEST_READY: &str =
    "Imprime otra vez la última impresión con estos márgenes, para compararla con la anterior.";
pub const MARGINS_TEST_SENT: &str = "Se mandó la prueba a la impresora. Si una orilla sigue cortada o con línea blanca, muévela otro medio milímetro y prueba de nuevo.";

/// The page that shows the test print, which says how it went in its own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestPage {
    Colors,
    Margins,
}

/// Where the test print is: ready to start, on its way to the printer, or
/// ended, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestPrint {
    Ready,
    Sending,
    Ended(TestPrintEnd),
}

impl TestPrint {
    /// The text beside «Imprimir prueba» on `page`, and its tone.
    pub fn text(&self, page: TestPage) -> (String, Tone) {
        let margins = page == TestPage::Margins;
        match self {
            TestPrint::Ready if margins => (MARGINS_TEST_READY.to_string(), Tone::Note),
            TestPrint::Ended(TestPrintEnd::Sent) if margins => {
                (MARGINS_TEST_SENT.to_string(), Tone::Good)
            }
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
/// A row's label: «Saturación», «Cian», «Magenta», «Amarillo», «Brillo»,
/// «Contraste» or «Sombras».
pub const LABEL_WIDTH: f32 = 110.0;
/// A row's value, between its «−» and «+».
pub const VALUE_WIDTH: f32 = 80.0;
/// The most rows the note takes before «…».
pub const NOTE_ROWS: usize = 3;
/// The room the note keeps, three rows tall, so nothing moves with its text.
const NOTE_ROOM: f32 = 66.0;
/// The room the test's text keeps, four rows tall.
const TEST_TEXT_ROOM: f32 = 88.0;
/// The rows in the left column; the others make the second, under the note.
const LEFT_ROWS: usize = 4;
/// From one row's top to the next.
const ROW_STEP: f32 = BUTTON_HEIGHT + ITEM_GAP;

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
    pub rows: [[Rect; 4]; 7],
    pub note: Rect,
    /// «Imprimir prueba», and its text beside it.
    pub test: Rect,
    pub test_text: Rect,
    /// «Regresar».
    pub back: Rect,
}

/// Where everything goes: the page centered on `screen`, the title, then the
/// printer's name and the first four rows (up to «Amarillo») on the left,
/// beside the note on the right; under the note, the other three rows
/// (from «Brillo») in the right column, level with the first three, and
/// «Imprimir prueba» with its text level with «Amarillo»; then «Regresar» at
/// the bottom right. The texts' heights size only their own rectangles.
pub fn color_layout(screen: Rect, parts: &ColorParts) -> ColorLayout {
    // Positions relative to the page's top-left corner.
    let rect = |x: f32, y: f32, width: f32, height: f32| {
        Rect::from_min_size(pos2(x, y), vec2(width, height))
    };
    let (title, top) = panel_top();

    let name = rect(PADDING_X, top, PRINTER_WIDTH, NAME_HEIGHT);
    let x = PADDING_X + PRINTER_WIDTH + COLUMN_GAP;
    let note = rect(x, top, PROGRAM_WIDTH, parts.note);
    let first_row = top + NOTE_ROOM + ITEM_GAP;
    let rows = std::array::from_fn(|i| {
        let (column, line) = if i < LEFT_ROWS {
            (PADDING_X, i)
        } else {
            (x, i - LEFT_ROWS)
        };
        let row = rect(
            column,
            first_row + line as f32 * ROW_STEP,
            PRINTER_WIDTH,
            BUTTON_HEIGHT,
        );
        row_items(
            row,
            [LABEL_WIDTH, BUTTON_HEIGHT, VALUE_WIDTH, BUTTON_HEIGHT],
        )
    });
    let row_top = rows[LEFT_ROWS - 1][0].top();
    let test = rect(x, row_top, BUTTON_WIDTH, BUTTON_HEIGHT);
    // A text no taller than the button is centered on it; a taller one starts
    // at the button's top.
    let text_top = row_top + ((BUTTON_HEIGHT - parts.test_text) / 2.0).max(0.0);
    let test_text = rect(
        test.right() + TEXT_GAP,
        text_top,
        TEXT_WIDTH,
        parts.test_text,
    );
    let bottom = row_top + TEST_TEXT_ROOM;

    let (back, panel) = panel_bottom(screen, bottom);
    let place = |r: Rect| r.translate(panel.min.to_vec2());
    ColorLayout {
        panel,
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
/// «−» and «+», from «Saturación» to «Sombras», then «Imprimir prueba», then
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
    let test_text = text_galley(
        &measure,
        &[view.test.text(TestPage::Colors)],
        TEXT_WIDTH,
        TEXT_ROWS,
    );
    let name = name_galley(&measure, &view.name);
    let parts = ColorParts {
        note: note.size().y,
        test_text: test_text.size().y,
    };
    let layout = color_layout(screen, &parts);
    let id = Id::unique("print color page");
    let (action, closing) = show_framed(ctx, screen, layout.panel, |ui, shift| {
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
            let amount = view.colors.get(which);
            let (down, up) = show_stepper(
                ui,
                items.map(at),
                (id.with((which.key(), "down")), id.with((which.key(), "up"))),
                which.label(),
                &color_text(amount),
                color_buttons(amount),
            );
            if down {
                action = Some(ColorAction::Down(which));
            }
            if up {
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
    use crate::print::margins::Margins;
    use crate::ui::booth_screen::DIM;
    use crate::ui::maintenance::{
        Button, PANEL_WIDTH, PanelView, PrinterChoice, PrinterView, RepairView, painter_at,
        show_panel,
    };
    use crate::ui::print_margins::{MarginsView, show_margins_panel};
    use crate::ui::widgets::{GOLD, GROUND};
    use eframe::egui::epaint::RectShape;
    use eframe::egui::{Color32, CornerRadius, Order, Painter, Pos2, Shape, pos2, vec2};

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
                "Se mandó la prueba a la impresora. Si todavía falta, sube o baja otros 5 y prueba de nuevo.",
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
            assert_eq!(state.text(TestPage::Colors), (text.to_string(), tone));
        }
    }

    #[test]
    fn the_margins_page_says_ready_and_sent_in_its_own_words() {
        let ready = TestPrint::Ready;
        assert_eq!(
            ready.text(TestPage::Margins),
            (MARGINS_TEST_READY.to_string(), Tone::Note)
        );
        let sent = TestPrint::Ended(TestPrintEnd::Sent);
        assert_eq!(
            sent.text(TestPage::Margins),
            (MARGINS_TEST_SENT.to_string(), Tone::Good)
        );
        for other in [TestPrint::Sending, TestPrint::Ended(TestPrintEnd::NoPrint)] {
            assert_eq!(other.text(TestPage::Margins), other.text(TestPage::Colors));
        }
        assert_eq!(
            MARGINS_TEST_READY,
            "Imprime otra vez la última impresión con estos márgenes, para compararla con la anterior."
        );
        assert_eq!(
            MARGINS_TEST_SENT,
            "Se mandó la prueba a la impresora. Si una orilla sigue cortada o con línea blanca, muévela otro medio milímetro y prueba de nuevo."
        );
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
            "Solo cambia lo que se manda a esta impresora: las fotos guardadas y la pantalla quedan igual. Si un color sale apagado, súbelo de 5 en 5. Si los negros salen grises, sube «Sombras»; si toda la foto se ve plana, sube «Contraste»."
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
        assert_eq!(l.panel, at(24.0, 57.0, 1232.0, 606.0));
        assert_eq!(l.title.min, pos2(60.0, 85.0));
        assert_eq!(l.name, at(60.0, 149.0, 360.0, 24.0));
        let tops = l.rows.map(|row| row[0].top());
        assert_eq!(
            tops,
            [229.0, 307.0, 385.0, 463.0, 229.0, 307.0, 385.0],
            "the columns' rows are level"
        );
        let items = |row: [Rect; 4]| row.map(|item| (item.left(), item.width(), item.height()));
        assert_eq!(
            items(l.rows[0]),
            [
                (60.0, 110.0, 64.0),
                (180.0, 64.0, 64.0),
                (254.0, 80.0, 64.0),
                (344.0, 64.0, 64.0)
            ]
        );
        assert_eq!(
            items(l.rows[4]),
            [
                (460.0, 110.0, 64.0),
                (580.0, 64.0, 64.0),
                (654.0, 80.0, 64.0),
                (744.0, 64.0, 64.0)
            ]
        );
        assert_eq!(l.note, at(460.0, 149.0, 760.0, 66.0));
        assert_eq!(
            l.test,
            at(460.0, 463.0, 260.0, 64.0),
            "level with «Amarillo»"
        );
        assert_eq!(l.test_text, at(740.0, 463.0, 480.0, 88.0));
        assert_eq!(l.back, at(1100.0, 571.0, 120.0, 64.0));
    }

    #[test]
    fn nothing_moves_when_the_texts_change() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let tall = color_layout(screen, &tallest(&painter_at(screen, 1.0)));
        let short = color_layout(
            screen,
            &ColorParts {
                note: 22.0,
                test_text: 22.0,
            },
        );
        let fixed = |l: &ColorLayout| {
            (
                l.panel,
                l.title,
                l.name,
                l.rows,
                l.test,
                l.back,
                l.note.min,
                l.test_text.left(),
            )
        };
        assert_eq!(fixed(&short), fixed(&tall));
        // A short text is centered on «Imprimir prueba»; a tall one starts at its top.
        assert_eq!(
            (short.test_text.top(), tall.test_text.top()),
            (484.0, 463.0)
        );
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
                    !text_galley(&p, &[state.text(TestPage::Colors)], TEXT_WIDTH, TEXT_ROWS).elided,
                    "{:?}",
                    state.text(TestPage::Colors)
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

    /// One frame of the program's own order: the page, then the cover. Returns
    /// what the page returned.
    fn page_frame(
        ctx: &egui::Context,
        screen: Rect,
        quiet: bool,
        events: Vec<egui::Event>,
    ) -> Option<ColorAction> {
        let presses = Presses { at: vec![], quiet };
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let mut action = None;
        ctx.run_ui(input, |ui| {
            action = show_color_panel(ui.ctx(), screen, &view(TestPrint::Ready));
            cover_after_switch(ui.ctx(), screen, &presses);
        })
        .drop_without_applying_deltas();
        action
    }

    fn pointer_press(at: Pos2, pressed: bool) -> Vec<egui::Event> {
        let button = egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        if pressed {
            vec![egui::Event::PointerMoved(at), button]
        } else {
            vec![button]
        }
    }

    /// A press and a release on `at`, in two frames; what the release frame returned.
    fn tap(ctx: &egui::Context, screen: Rect, quiet: bool, at: Pos2) -> Option<ColorAction> {
        let down = page_frame(ctx, screen, quiet, pointer_press(at, true));
        assert_eq!(down, None);
        page_frame(ctx, screen, quiet, pointer_press(at, false))
    }

    #[test]
    fn a_press_on_regresar_goes_back_only_once_the_cover_is_down() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let regresar = pos2(1160.0, 590.0);
        // Covered: the press goes nowhere, frame after frame.
        let ctx = egui::Context::default();
        for _ in 0..4 {
            page_frame(&ctx, screen, false, vec![]);
        }
        for _ in 0..3 {
            assert_eq!(tap(&ctx, screen, false, regresar), None);
        }
        // Quiet from the start: the same press goes back.
        let ctx = egui::Context::default();
        for _ in 0..4 {
            page_frame(&ctx, screen, true, vec![]);
        }
        assert_eq!(tap(&ctx, screen, true, regresar), Some(ColorAction::Back));
        // In one context: covered, then the presses turn quiet.
        let ctx = egui::Context::default();
        for _ in 0..4 {
            page_frame(&ctx, screen, false, vec![]);
        }
        assert_eq!(tap(&ctx, screen, false, regresar), None);
        // The cover is gone after one quiet frame, so the next press goes back.
        page_frame(&ctx, screen, true, vec![]);
        assert_eq!(tap(&ctx, screen, true, regresar), Some(ColorAction::Back));
    }

    /// «Configuración» at its fullest, as `maintenance`'s tests measure it:
    /// taller than the screen under the color page's top, so a panel kept on
    /// the screen by the size of the page before would move the color page.
    fn fullest_configuracion() -> (PanelView, PrinterView) {
        let long = || vec![("palabra ".repeat(200), Tone::Problem)];
        let panel = PanelView {
            version: Some("Versión del 5 de diciembre de 2026 (5ad7492)".into()),
            check: Button {
                enabled: true,
                lines: long(),
            },
            reinstall: Some(Button {
                enabled: true,
                lines: long(),
            }),
            repair: Some(RepairView {
                button: Button {
                    enabled: false,
                    lines: long(),
                },
                confirm: true,
            }),
            can_close: true,
        };
        let printer = PrinterView {
            choice: PrinterChoice::Printer("Canon G1010 series".into()),
            maintenance: true,
            maintenance_error: Some("palabra ".repeat(200)),
        };
        (panel, printer)
    }

    /// What one frame painted: the color over the whole screen (the dimmed
    /// backdrop) and the panel's frame (its 2-point border with corner 14),
    /// each `None` when it was not painted.
    fn painted(output: &egui::FullOutput, screen: Rect) -> (Option<Color32>, Option<RectShape>) {
        let rects: Vec<&RectShape> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Rect(rect) => Some(rect),
                _ => None,
            })
            .collect();
        let backdrop = rects.iter().find(|r| r.rect == screen).map(|r| r.fill);
        let frame = rects
            .iter()
            .find(|r| r.stroke.width == 2.0 && r.corner_radius == CornerRadius::same(14))
            .map(|r| (*r).clone());
        (backdrop, frame)
    }

    #[test]
    fn switching_pages_neither_fades_nor_moves_the_panel() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let ctx = egui::Context::default();
        ctx.set_fonts(super::super::fonts());
        let (configuracion, printer) = fullest_configuracion();
        let color = view(TestPrint::Ready);
        let margins_view = MarginsView {
            name: "Canon G1010 series".into(),
            margins: Margins::default(),
            unsaved: false,
            test: TestPrint::Ready,
        };
        // «Configuración» opens from the event screen, then the color page
        // replaces it, then «Configuración» comes back, then the margins page:
        // half a second each.
        let pages = [0, 1, 0, 2].map(|page| [page; 30]).concat();
        let frames: Vec<_> = pages
            .into_iter()
            .map(|page| {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let output = ctx.run_ui(input, |ui| match page {
                    1 => {
                        show_color_panel(ui.ctx(), screen, &color);
                    }
                    2 => {
                        show_margins_panel(ui.ctx(), screen, &margins_view, None);
                    }
                    _ => {
                        show_panel(ui.ctx(), screen, &configuracion, &printer);
                    }
                });
                let frame = painted(&output, screen);
                output.drop_without_applying_deltas();
                frame
            })
            .collect();
        // Opening from the event screen fades in, as it always has.
        let (opening, _) = &frames[1];
        assert!(
            opening.is_some_and(|fill| fill.a() < DIM.a()),
            "{opening:?}"
        );
        // The first frame after a switch shows the next page whole: the screen
        // fully dimmed, the frame in its colors and where the page stays.
        for first in [30, 60, 90] {
            let (backdrop, frame) = &frames[first];
            assert_eq!(*backdrop, Some(DIM), "frame {first}");
            let frame = frame.as_ref().expect("the page's frame is painted");
            assert_eq!(
                (frame.fill, frame.stroke.color),
                (GROUND, GOLD),
                "frame {first}"
            );
            let settled = frames[first + 29].1.as_ref().unwrap();
            assert_eq!(frame.rect, settled.rect, "frame {first}");
        }
        let color_page = Rect::from_min_size(pos2(24.0, 57.0), vec2(1232.0, 606.0));
        assert_eq!(frames[30].1.as_ref().unwrap().rect, color_page);
        let margins_page = Rect::from_min_size(pos2(24.0, 39.0), vec2(1232.0, 642.0));
        assert_eq!(frames[90].1.as_ref().unwrap().rect, margins_page);
    }
}
