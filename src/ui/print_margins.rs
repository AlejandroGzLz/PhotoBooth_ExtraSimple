//! The «Márgenes de la impresión» page of «Configuración»: the chosen
//! printer's four margins around a small picture of the print, each side with
//! «−» and «+», and «Imprimir prueba» with the text that says how the test
//! print went. What the page shows, its layout and its drawing.

use eframe::egui::{self, Align2, Id, Order, Rect, pos2, vec2};

use super::event_screen::NOTE;
use super::font;
use super::maintenance::{
    BUTTON_HEIGHT, BUTTON_WIDTH, ITEM_GAP, MARGIN_GAP, NAME_HEIGHT, PADDING_X, PRINTER_WIDTH,
    TEXT_ROWS, name_galley, panel_bottom, panel_top, show_framed, show_steps, text_galley,
};
use super::print_color::{TestPage, TestPrint};
use super::widgets::{FIELD_FILL, IVORY, outline_button_enabled};
use super::{Picture, fit_rect};
use crate::print::margins::{Margins, Side, margin_buttons, margin_text};
use crate::program::Tone;

pub const MARGINS_NOTE: &str = "Cada número mueve solo su orilla de la impresión, medio milímetro por toque. Si una orilla sale cortada en el papel, súbela; si sale con una línea blanca, bájala.";
pub const MARGINS_UNSAVED: &str =
    "No se pudieron guardar los márgenes; se usarán hasta cerrar el programa.";

/// What the page shows: the chosen printer's name and margins, whether the
/// last save of the margins failed, and the test print.
#[derive(Debug, Clone, PartialEq)]
pub struct MarginsView {
    pub name: String,
    pub margins: Margins,
    pub unsaved: bool,
    pub test: TestPrint,
}

impl MarginsView {
    /// The note in the right column, and its tone. While the last save of
    /// the margins failed, the message that says so takes its place.
    pub fn note(&self) -> (&'static str, Tone) {
        if self.unsaved {
            (MARGINS_UNSAVED, Tone::Problem)
        } else {
            (MARGINS_NOTE, Tone::Note)
        }
    }
}

// The look of `Margenes-Impresion.dc.html`, in points; the other sizes are
// «Configuración»'s.
/// A side: its label and its «−», value and «+» below it.
pub const SIDE_WIDTH: f32 = 252.0;
pub const SIDE_LABEL_HEIGHT: f32 = 24.0;
/// Between a side's label and its buttons.
pub const SIDE_LABEL_GAP: f32 = 8.0;
pub const SIDE_VALUE_WIDTH: f32 = 104.0;
/// The picture of the print, which the four sides surround.
pub const PICTURE_SIZE: egui::Vec2 = vec2(120.0, 180.0);
/// The right column: the note, «Imprimir prueba» and its text.
pub const RIGHT_WIDTH: f32 = 456.0;
/// The room the note and the test's text keep, four rows tall.
const TEXT_ROOM: f32 = 88.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarginsLayout {
    pub panel: Rect,
    pub title: Rect,
    /// The chosen printer's name.
    pub name: Rect,
    /// For each of [`Side::ALL`], in its order: the label's row, «−», the
    /// value and «+».
    pub sides: [[Rect; 4]; 4],
    pub picture: Rect,
    pub note: Rect,
    /// «Imprimir prueba», and its text under it.
    pub test: Rect,
    pub test_text: Rect,
    /// «Regresar».
    pub back: Rect,
}

/// Where everything goes: the page centered on `screen`; the four sides
/// around the picture on the left, the note, «Imprimir prueba» and its text
/// on the right, «Regresar» at the bottom right. Nothing depends on the
/// texts' heights.
pub fn margins_layout(screen: Rect) -> MarginsLayout {
    // Positions relative to the page's top-left corner.
    let rect = |x: f32, y: f32, width: f32, height: f32| {
        Rect::from_min_size(pos2(x, y), vec2(width, height))
    };
    let (title, top) = panel_top();
    let name = rect(PADDING_X, top, PRINTER_WIDTH, NAME_HEIGHT);
    let side = |x: f32, y: f32| {
        let buttons = y + SIDE_LABEL_HEIGHT + SIDE_LABEL_GAP;
        let step = rect(x, buttons, BUTTON_HEIGHT, BUTTON_HEIGHT);
        let value = rect(
            step.right() + MARGIN_GAP,
            buttons,
            SIDE_VALUE_WIDTH,
            BUTTON_HEIGHT,
        );
        let up = rect(
            value.right() + MARGIN_GAP,
            buttons,
            BUTTON_HEIGHT,
            BUTTON_HEIGHT,
        );
        [rect(x, y, SIDE_WIDTH, SIDE_LABEL_HEIGHT), step, value, up]
    };
    let sides = [
        side(242.0, 130.0),
        side(242.0, 434.0),
        side(PADDING_X, 282.0),
        side(448.0, 282.0),
    ];
    let picture = rect(308.0, 240.0, PICTURE_SIZE.x, PICTURE_SIZE.y);
    let right = 740.0;
    let note = rect(right, top, RIGHT_WIDTH, TEXT_ROOM);
    let test = rect(right, 194.0, BUTTON_WIDTH, BUTTON_HEIGHT);
    let test_text = rect(right, test.bottom() + ITEM_GAP, RIGHT_WIDTH, TEXT_ROOM);
    let (back, panel) = panel_bottom(screen, 530.0);
    let place = |r: Rect| r.translate(panel.min.to_vec2());
    MarginsLayout {
        panel,
        title: place(title),
        name: place(name),
        sides: sides.map(|items| items.map(place)),
        picture: place(picture),
        note: place(note),
        test: place(test),
        test_text: place(test_text),
        back: place(back),
    }
}

/// What the operator did on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarginsAction {
    /// «−» on a side: half a millimeter less.
    Down(Side),
    /// «+» on a side: half a millimeter more.
    Up(Side),
    /// «Imprimir prueba».
    Test,
    /// «Regresar», Esc or a tap outside the page: back to «Configuración».
    Back,
}

/// Shows the page over the dimmed screen, framed as «Configuración» is:
/// «Regresar», Esc or a tap outside it go back. Tab goes through the sides
/// «Arriba», «Izquierda», «Derecha» and «Abajo» (each «−» then «+»), then
/// «Imprimir prueba», then «Regresar». `preview` is the print's picture.
pub(super) fn show_margins_panel(
    ctx: &egui::Context,
    screen: Rect,
    view: &MarginsView,
    preview: Option<&Picture>,
) -> Option<MarginsAction> {
    let measure = ctx.layer_painter(egui::LayerId::new(
        Order::Foreground,
        Id::unique("print margins text"),
    ));
    let (note_text, note_tone) = view.note();
    let note = text_galley(
        &measure,
        &[(note_text.to_string(), note_tone)],
        RIGHT_WIDTH,
        TEXT_ROWS,
    );
    let test_text = text_galley(
        &measure,
        &[view.test.text(TestPage::Margins)],
        RIGHT_WIDTH,
        TEXT_ROWS,
    );
    let name = name_galley(&measure, &view.name);
    let layout = margins_layout(screen);
    let id = Id::unique("print margins page");
    let (action, closing) = show_framed(ctx, screen, layout.panel, |ui, shift| {
        let at = |r: Rect| r.translate(shift);
        let painter = ui.painter();
        painter.text(
            at(layout.title).left_center(),
            Align2::LEFT_CENTER,
            "Márgenes de la impresión",
            font(40.0),
            IVORY,
        );
        let name_row = at(layout.name);
        let top_left = pos2(name_row.left(), name_row.center().y - name.size().y / 2.0);
        painter.galley(top_left, name, IVORY);
        match preview {
            Some(picture) => {
                let size = vec2(picture.width as f32, picture.height as f32);
                let rect = fit_rect(size, at(layout.picture));
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                painter.image(picture.texture.id(), rect, uv, egui::Color32::WHITE);
            }
            None => {
                painter.rect_filled(at(layout.picture), 0.0, FIELD_FILL);
            }
        }
        let mut action = None;
        // The buttons are made in Tab's order: «Arriba», «Izquierda»,
        // «Derecha», «Abajo».
        for index in [0, 2, 3, 1] {
            let which = Side::ALL[index];
            let [label_at, down_at, value_at, up_at] = layout.sides[index].map(at);
            painter.text(
                label_at.center(),
                Align2::CENTER_CENTER,
                which.label(),
                font(22.0),
                IVORY,
            );
            let amount = view.margins.get(which);
            let (down, up) = show_steps(
                ui,
                [down_at, value_at, up_at],
                (id.with((which.key(), "down")), id.with((which.key(), "up"))),
                &margin_text(amount),
                margin_buttons(amount),
            );
            if down {
                action = Some(MarginsAction::Down(which));
            }
            if up {
                action = Some(MarginsAction::Up(which));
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
            action = Some(MarginsAction::Test);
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
            action = Some(MarginsAction::Back);
        }
        action
    });
    action.or(closing.then_some(MarginsAction::Back))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::print::margins::{Margins, Side};
    use crate::print::printer::TestPrintEnd;
    use crate::ui::maintenance::{PANEL_WIDTH, painter_at};
    use crate::ui::print_color::{
        MARGINS_TEST_SENT, TEST_SENDING, TEST_SENT, TestPage, TestPrint, cover_after_switch,
    };
    use crate::ui::touch::Presses;
    use eframe::egui::{Order, Pos2, pos2, vec2};

    fn view(test: TestPrint) -> MarginsView {
        MarginsView {
            name: "Canon G1010 series".into(),
            margins: Margins::default(),
            unsaved: false,
            test,
        }
    }

    #[test]
    fn a_failed_save_takes_the_notes_place() {
        assert_eq!(view(TestPrint::Ready).note(), (MARGINS_NOTE, Tone::Note));
        let unsaved = MarginsView {
            unsaved: true,
            ..view(TestPrint::Ready)
        };
        assert_eq!(unsaved.note(), (MARGINS_UNSAVED, Tone::Problem));
        assert_eq!(
            MARGINS_NOTE,
            "Cada número mueve solo su orilla de la impresión, medio milímetro por toque. Si una orilla sale cortada en el papel, súbela; si sale con una línea blanca, bájala."
        );
        assert_eq!(
            MARGINS_UNSAVED,
            "No se pudieron guardar los márgenes; se usarán hasta cerrar el programa."
        );
    }

    #[test]
    fn one_test_print_is_shared_by_the_two_pages() {
        // The app keeps one test print; each page shows it in its own words.
        let mut test = TestPrint::Ready;
        assert!(test.start(), "«Imprimir prueba» on the color page");
        test.reopened(); // then the margins page opens
        let margins = view(test.clone());
        assert!(margins.test.sending(), "«Imprimir prueba» is off here too");
        assert_eq!(margins.test.text(TestPage::Margins).0, TEST_SENDING);
        assert!(!test.start(), "one test at a time, whichever page sent it");
        test.end(TestPrintEnd::Sent);
        assert_eq!(test.text(TestPage::Margins).0, MARGINS_TEST_SENT);
        assert_eq!(test.text(TestPage::Colors).0, TEST_SENT);
        test.reopened();
        assert_eq!(
            test,
            TestPrint::Ready,
            "opening a page forgets a finished test"
        );
    }

    #[test]
    fn the_page_sits_where_the_mockup_puts_it() {
        let l = margins_layout(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0)));
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        assert_eq!(l.panel, at(24.0, 39.0, 1232.0, 642.0));
        assert_eq!(l.title.min, pos2(60.0, 67.0));
        assert_eq!(l.name, at(60.0, 131.0, 360.0, 24.0));
        // A side from (x, y): its label row, then «−», the value and «+» 8 under it.
        let side = |x: f32, y: f32| {
            [
                at(x, y, 252.0, 24.0),
                at(x, y + 32.0, 64.0, 64.0),
                at(x + 74.0, y + 32.0, 104.0, 64.0),
                at(x + 188.0, y + 32.0, 64.0, 64.0),
            ]
        };
        // In `Side::ALL`'s order: top, bottom, left, right.
        assert_eq!(
            l.sides,
            [
                side(266.0, 169.0),
                side(266.0, 473.0),
                side(60.0, 321.0),
                side(472.0, 321.0)
            ]
        );
        assert_eq!(l.picture, at(332.0, 279.0, 120.0, 180.0));
        assert_eq!(l.note, at(764.0, 131.0, 456.0, 88.0));
        assert_eq!(l.test, at(764.0, 233.0, 260.0, 64.0));
        assert_eq!(l.test_text, at(764.0, 311.0, 456.0, 88.0));
        assert_eq!(l.back, at(1100.0, 589.0, 120.0, 64.0));
    }

    #[test]
    fn the_page_fits_and_nothing_overlaps() {
        for size in [vec2(1280.0, 720.0), vec2(1280.0, 960.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let l = margins_layout(screen);
            assert!(
                screen.contains_rect(l.panel) && l.panel.width() == PANEL_WIDTH,
                "{size:?}: {:?}",
                l.panel
            );
            assert!((l.panel.center() - screen.center()).length() < 1.0);
            let buttons: Vec<Rect> = l
                .sides
                .iter()
                .flat_map(|side| [side[1], side[3]])
                .chain([l.test, l.back])
                .collect();
            assert!(
                buttons
                    .iter()
                    .all(|button| button.height() >= 64.0 && button.width() >= 64.0)
            );
            let all: Vec<Rect> = [
                l.title,
                l.name,
                l.picture,
                l.note,
                l.test,
                l.test_text,
                l.back,
            ]
            .into_iter()
            .chain(l.sides.into_iter().flatten())
            .collect();
            for (i, a) in all.iter().enumerate() {
                assert!(l.panel.contains_rect(*a), "{a:?}");
                for b in &all[i + 1..] {
                    assert!(!a.intersects(*b), "{a:?} and {b:?}");
                }
            }
        }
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
                let text = state.text(TestPage::Margins);
                assert!(
                    !text_galley(&p, std::slice::from_ref(&text), RIGHT_WIDTH, TEXT_ROWS).elided,
                    "{text:?}"
                );
            }
            for text in [MARGINS_NOTE, MARGINS_UNSAVED] {
                assert!(
                    !text_galley(
                        &p,
                        &[(text.to_string(), Tone::Note)],
                        RIGHT_WIDTH,
                        TEXT_ROWS
                    )
                    .elided,
                    "{text}"
                );
            }
            for side in Side::ALL {
                assert!(
                    p.layout_no_wrap(side.label().into(), font(22.0), IVORY)
                        .size()
                        .x
                        <= SIDE_WIDTH
                );
            }
            for mm in [0.0, 5.0] {
                assert!(
                    p.layout_no_wrap(margin_text(mm), font(26.0), IVORY)
                        .size()
                        .x
                        <= SIDE_VALUE_WIDTH
                );
            }
            assert_eq!(
                name_galley(&p, &"Impresora de la sala de eventos ".repeat(4))
                    .rows
                    .len(),
                1
            );
        }
    }

    #[test]
    fn after_a_switch_the_margins_page_is_covered_until_the_presses_are_quiet() {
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
                    show_margins_panel(ui.ctx(), screen, &view(TestPrint::Ready), None);
                    covering = Some(cover_after_switch(ui.ctx(), screen, &presses));
                })
                .drop_without_applying_deltas();
            }
            assert_eq!(covering, Some(!quiet));
            // Where «Márgenes de la impresión» was in «Configuración», and on «Regresar».
            for spot in [pos2(640.0, 640.0), pos2(1160.0, 620.0)] {
                let covered =
                    ctx.layer_id_at(spot).map(|layer| layer.order) == Some(Order::Tooltip);
                assert_eq!(covered, !quiet, "{spot:?}");
            }
        }
    }
}
