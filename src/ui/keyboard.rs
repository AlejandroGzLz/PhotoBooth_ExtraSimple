//! The event screen's on-screen keyboard (spec decision 16, `Teclado.dc.html`),
//! so a booth with only a touchscreen can type the event text: its keys, what
//! they type, where they go and how they look.

use std::iter;
use std::ops::Range;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, Event, Id, LayerId, Order, Painter, PointerButton, Rect, Response,
    Sense, Stroke, StrokeKind, SurrenderFocusOn,
    epaint::Shadow,
    pos2,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
    vec2,
};

use super::event_screen::{GOLD, NOTE};
use super::font;
use super::widgets::{FIELD_BORDER, FIELD_FILL, GROUND, IVORY};
use crate::event::MAX_LINE_CHARS;

// The look of `Teclado.dc.html`. Sizes are points.
const PANEL_HEIGHT: f32 = 290.0;
const PANEL: Color32 = Color32::from_rgb(0x14, 0x0D, 0x0F);
const PANEL_SHADOW: Shadow = Shadow {
    offset: [0, -12],
    blur: 30,
    spread: 0,
    color: Color32::from_black_alpha(128),
};
/// The rows start under the panel's top border (1) and padding (16).
const ROWS_TOP: f32 = 17.0;
/// The rows are a block this wide, centered.
const ROWS_WIDTH: f32 = 1000.0;
const KEY_HEIGHT: f32 = 56.0;
/// Between two keys, across and down.
const KEY_GAP: f32 = 10.0;
const KEY_RADIUS: f32 = 8.0;

/// Two taps on Mayús this close together lock it.
const DOUBLE_TAP: Duration = Duration::from_millis(500);

/// A key of the on-screen keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A letter, digit or sign as the key reads without Mayús and ´: `'a'`,
    /// `'ñ'`, `'?'`.
    Char(char),
    /// "Mayús".
    Shift,
    /// "´": the next vowel gets an accent.
    Accent,
    /// "123": the page of digits and signs.
    Signs,
    /// "abc": back to the letters.
    Letters,
    /// "Borrar".
    Delete,
    /// "espacio".
    Space,
    /// "Listo": the keyboard closes.
    Done,
}

/// How a key is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Dark with a bronze border and ivory text.
    Plain,
    /// Like `Plain`, with muted text.
    Muted,
    /// Bronze, while Mayús is on for one letter or ´ is on.
    On,
    /// Gold: "Listo", and Mayús while locked.
    Gold,
}

/// One key as drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyCap {
    pub key: Key,
    /// What the key reads now.
    pub label: String,
    /// Its share of the row (the mockup's `flex`).
    pub grow: f32,
    /// The size of its label.
    pub size: f32,
    pub look: Look,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Letters,
    Signs,
}

/// Mayús.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shift {
    Off,
    /// For the next letter.
    Once,
    /// Until Mayús is tapped again.
    Locked,
}

/// The on-screen keyboard: its page, Mayús and ´.
#[derive(Debug, Clone)]
pub struct Keyboard {
    page: Page,
    shift: Shift,
    /// The next vowel gets an accent.
    accent: bool,
    /// When Mayús was last tapped, while that tap can still be the first of
    /// two.
    shift_tapped: Option<Instant>,
}

impl Keyboard {
    /// The letters page, for a field holding `line`: an empty line starts
    /// with Mayús on for one letter.
    pub fn open_for(line: &str) -> Keyboard {
        Keyboard {
            page: Page::Letters,
            shift: if line.is_empty() {
                Shift::Once
            } else {
                Shift::Off
            },
            accent: false,
            shift_tapped: None,
        }
    }

    /// The keys as they show now, row by row.
    pub fn rows(&self) -> [Vec<KeyCap>; 4] {
        self.keys()
            .map(|row| row.into_iter().map(|key| self.cap(key)).collect())
    }

    /// Taps `key` on a field holding `line` with `selection` selected, in
    /// characters and sorted (start = end for a plain cursor). Returns the new
    /// line and the cursor's place in characters, or `None` when the line does
    /// not change.
    pub fn press(
        &mut self,
        key: Key,
        line: &str,
        selection: Range<usize>,
        now: Instant,
    ) -> Option<(String, usize)> {
        if key == Key::Shift {
            self.tap_shift(now);
            return None;
        }
        // A full line takes no more, and the keyboard stays as it was.
        let edit = match key {
            Key::Char(c) => Some(insert(line, selection, &self.typed(c))?),
            Key::Space => Some(insert(line, selection, " ")?),
            Key::Delete => delete(line, selection),
            _ => None,
        };
        // Any key but Mayús comes between two taps on Mayús. ´ toggles
        // itself; every other key turns it off.
        self.shift_tapped = None;
        self.accent = key == Key::Accent && !self.accent;
        match key {
            Key::Char(c) if c.is_alphabetic() && self.shift == Shift::Once => {
                self.shift = Shift::Off;
            }
            Key::Delete
                if self.shift == Shift::Off
                    && edit.as_ref().is_some_and(|(line, _)| line.is_empty()) =>
            {
                self.shift = Shift::Once;
            }
            Key::Signs => self.page = Page::Signs,
            Key::Letters => self.page = Page::Letters,
            _ => {}
        }
        edit
    }

    /// Mayús: two taps within [`DOUBLE_TAP`] with no other key between them
    /// lock it; a tap while locked turns it off and is never the first of
    /// two; any other tap switches between off and on for one letter.
    fn tap_shift(&mut self, now: Instant) {
        let second = self
            .shift_tapped
            .is_some_and(|first| now.saturating_duration_since(first) <= DOUBLE_TAP);
        (self.shift, self.shift_tapped) = match self.shift {
            Shift::Locked => (Shift::Off, None),
            _ if second => (Shift::Locked, None),
            Shift::Off => (Shift::Once, Some(now)),
            Shift::Once => (Shift::Off, Some(now)),
        };
    }

    /// What the key of `c` types now: with ´, a e i o u get their accent;
    /// with Mayús, letters are uppercase.
    fn typed(&self, c: char) -> String {
        let c = match (self.accent, c) {
            (true, 'a') => 'á',
            (true, 'e') => 'é',
            (true, 'i') => 'í',
            (true, 'o') => 'ó',
            (true, 'u') => 'ú',
            _ => c,
        };
        if self.shift == Shift::Off {
            c.to_string()
        } else {
            c.to_uppercase().collect()
        }
    }

    /// The keys of the page that shows, row by row.
    fn keys(&self) -> [Vec<Key>; 4] {
        let ([first, second, third], switch, corner) = match self.page {
            Page::Letters => (
                ["qwertyuiop", "asdfghjklñ", "zxcvbnm"],
                Key::Signs,
                Key::Accent,
            ),
            Page::Signs => (
                ["1234567890", "-/:;()&@\"'", ".,¿?¡!#"],
                Key::Letters,
                Key::Char('ü'),
            ),
        };
        let chars = |row: &'static str| row.chars().map(Key::Char);
        [
            chars(first).collect(),
            chars(second).collect(),
            iter::once(Key::Shift)
                .chain(chars(third))
                .chain([Key::Delete])
                .collect(),
            vec![switch, corner, Key::Space, Key::Done],
        ]
    }

    /// `key` as it shows now.
    fn cap(&self, key: Key) -> KeyCap {
        let (label, grow, size, look) = match key {
            Key::Char(c) => (self.typed(c), 1.0, 26.0, Look::Plain),
            Key::Shift => {
                let look = match self.shift {
                    Shift::Off => Look::Plain,
                    Shift::Once => Look::On,
                    Shift::Locked => Look::Gold,
                };
                ("Mayús".into(), 1.5, 20.0, look)
            }
            Key::Accent => {
                let look = if self.accent { Look::On } else { Look::Plain };
                ("´".into(), 1.0, 30.0, look)
            }
            Key::Signs => ("123".into(), 1.5, 20.0, Look::Plain),
            Key::Letters => ("abc".into(), 1.5, 20.0, Look::Plain),
            Key::Delete => ("Borrar".into(), 1.5, 20.0, Look::Plain),
            Key::Space => ("espacio".into(), 5.0, 20.0, Look::Muted),
            Key::Done => ("Listo".into(), 2.5, 24.0, Look::Gold),
        };
        KeyCap {
            key,
            label,
            grow,
            size,
            look,
        }
    }
}

/// `line` with the characters in `selection` replaced by `text`, and the
/// cursor's place after `text`; `None` when the line would pass
/// [`MAX_LINE_CHARS`] characters.
fn insert(line: &str, selection: Range<usize>, text: &str) -> Option<(String, usize)> {
    let bytes = byte_range(line, selection);
    let typed = format!("{}{text}{}", &line[..bytes.start], &line[bytes.end..]);
    if typed.chars().count() > MAX_LINE_CHARS {
        return None;
    }
    let cursor = line[..bytes.start].chars().count() + text.chars().count();
    Some((typed, cursor))
}

/// `line` without the characters in `selection`, or else without the one
/// before the cursor, and the cursor's place; `None` at the start of the line.
fn delete(line: &str, selection: Range<usize>) -> Option<(String, usize)> {
    let mut bytes = byte_range(line, selection);
    if bytes.is_empty() {
        bytes.start -= line[..bytes.start].chars().next_back()?.len_utf8();
    }
    let cursor = line[..bytes.start].chars().count();
    Some((
        format!("{}{}", &line[..bytes.start], &line[bytes.end..]),
        cursor,
    ))
}

/// The bytes of the characters `chars` of `line`, kept within the line.
fn byte_range(line: &str, chars: Range<usize>) -> Range<usize> {
    let byte = |char_index: usize| {
        line.char_indices()
            .nth(char_index)
            .map_or(line.len(), |(byte, _)| byte)
    };
    let start = byte(chars.start);
    start..byte(chars.end).max(start)
}

/// The keyboard's panel: the bottom of `screen`, across its width.
pub fn keyboard_panel(screen: Rect) -> Rect {
    Rect::from_min_max(
        pos2(screen.left(), screen.bottom() - PANEL_HEIGHT),
        screen.max,
    )
}

/// Where the keys of `rows` go on `panel`: each row's width, less its gaps,
/// is shared out by the keys' `grow`.
pub fn key_rects(panel: Rect, rows: &[Vec<KeyCap>; 4]) -> [Vec<Rect>; 4] {
    let left = panel.center().x - ROWS_WIDTH / 2.0;
    let mut top = panel.top() + ROWS_TOP;
    rows.each_ref().map(|row| {
        let gaps = KEY_GAP * row.len().saturating_sub(1) as f32;
        let unit = (ROWS_WIDTH - gaps) / row.iter().map(|key| key.grow).sum::<f32>();
        let mut x = left;
        let rects = row
            .iter()
            .map(|key| {
                let rect = Rect::from_min_size(pos2(x, top), vec2(key.grow * unit, KEY_HEIGHT));
                x = rect.right() + KEY_GAP;
                rect
            })
            .collect();
        top += KEY_HEIGHT + KEY_GAP;
        rects
    })
}

/// What the keyboard did in a frame.
#[derive(Debug, PartialEq)]
pub(super) enum Shown {
    /// It still shows, and the line is as it was.
    Open,
    /// A key changed the line to this one.
    Typed(String),
    /// It is gone: "Listo", the real keyboard or a press elsewhere closed it.
    Closed,
}

impl Keyboard {
    /// The keyboard for one frame, open for the text field `id` that holds
    /// `line` and was drawn this frame with [`draw_field`]; the fields can be
    /// tapped at `fields` (spec decision 16). It closes with "Listo", when the
    /// real keyboard types, and when a press lands outside it and the fields;
    /// that key or press still does what it would. A key tapped types into
    /// the field at its cursor or over its selection.
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        screen: Rect,
        id: Id,
        line: &str,
        fields: &[Rect],
        now: Instant,
    ) -> Shown {
        let panel = keyboard_panel(screen);
        if ctx.input(|input| closed_by(&input.events, panel, fields)) {
            return Shown::Closed;
        }
        let Some(key) = show_panel(ctx, panel, &self.rows()) else {
            return Shown::Open;
        };
        if key == Key::Done {
            return Shown::Closed;
        }
        // The keys show their new labels at once.
        ctx.request_repaint();
        let selection = field_selection(ctx, id, line);
        let Some((line, cursor)) = self.press(key, line, selection, now) else {
            return Shown::Open;
        };
        place_cursor(ctx, id, cursor);
        Shown::Typed(line)
    }
}

/// Whether this frame's `events` close the keyboard: the real keyboard
/// pressed a key or typed, or a press landed outside `panel` and `fields`.
fn closed_by(events: &[Event], panel: Rect, fields: &[Rect]) -> bool {
    events.iter().any(|event| match event {
        Event::Key { pressed: true, .. } | Event::Text(_) => true,
        Event::PointerButton {
            pos, pressed: true, ..
        } => !panel.contains(*pos) && !fields.iter().any(|field| field.contains(*pos)),
        _ => false,
    })
}

/// Shows the keyboard on `panel` and returns the key clicked. The panel is
/// its own layer above the screen, so what lies under it cannot be tapped.
/// The keys sense clicks only: they never hold the focus, and Tab never lands
/// on them.
fn show_panel(ctx: &egui::Context, panel: Rect, rows: &[Vec<KeyCap>; 4]) -> Option<Key> {
    let layer = panel_layer();
    egui::Area::new(layer.id)
        .order(layer.order)
        .fixed_pos(panel.min)
        // Kept on the panel: egui guesses an area's size on its first frame,
        // and keeping that guess on screen would move the area up over the
        // rows above the panel.
        .constrain(false)
        .show(ctx, |ui| {
            ui.expand_to_include_rect(panel);
            let painter = ui.painter();
            painter.add(PANEL_SHADOW.as_shape(panel, 0.0));
            painter.rect_filled(panel, 0.0, PANEL);
            painter.hline(
                panel.x_range(),
                panel.top() + 0.5,
                Stroke::new(1.0, FIELD_BORDER),
            );
            let mut clicked = None;
            for (row, (caps, rects)) in rows.iter().zip(key_rects(panel, rows)).enumerate() {
                for (index, (cap, rect)) in caps.iter().zip(rects).enumerate() {
                    let id = ui.make_persistent_id((row, index));
                    let response = ui.interact(rect, id, Sense::CLICK);
                    paint_key(painter, rect, cap);
                    if response.clicked() {
                        clicked = Some(cap.key);
                    }
                }
            }
            clicked
        })
        .inner
}

/// A key as `Teclado.dc.html` draws it.
fn paint_key(painter: &Painter, rect: Rect, cap: &KeyCap) {
    let border = Stroke::new(1.0, FIELD_BORDER);
    let (fill, stroke, text) = match cap.look {
        Look::Plain => (FIELD_FILL, border, IVORY),
        Look::Muted => (FIELD_FILL, border, NOTE),
        Look::On => (FIELD_BORDER, Stroke::NONE, IVORY),
        Look::Gold => (GOLD, Stroke::NONE, GROUND),
    };
    painter.rect(rect, KEY_RADIUS, fill, stroke, StrokeKind::Inside);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        &cap.label,
        font(cap.size),
        text,
    );
}

/// The panel's layer: an area of its own, above the screen.
fn panel_layer() -> LayerId {
    LayerId::new(Order::Foreground, Id::unique("on-screen keyboard"))
}

/// Draws a text field the keyboard types into with `draw`, so that a tap on
/// the panel leaves the field its focus, and with it its cursor, outline and
/// selection.
///
/// egui takes the focus from a field as it draws it in the frame of a click
/// elsewhere. As egui's own completion popup does (`text_edit/completion.rs`),
/// the field does not give it up while the pointer is on the panel. The
/// panel's layer exists only while the keyboard shows.
pub(super) fn draw_field<R>(ctx: &egui::Context, draw: impl FnOnce() -> R) -> R {
    let on_panel = ctx
        .pointer_interact_pos()
        .and_then(|pos| ctx.layer_id_at(pos))
        == Some(panel_layer());
    let surrender = ctx.options(|options| options.input_options.surrender_focus_on);
    if on_panel {
        ctx.options_mut(|options| {
            options.input_options.surrender_focus_on = SurrenderFocusOn::Never;
        });
    }
    let drawn = draw();
    ctx.options_mut(|options| options.input_options.surrender_focus_on = surrender);
    drawn
}

/// Whether the text field drawn with `field` wants the keyboard, `open` or
/// not. A tap or a click opens it for the field; Space and Enter, which egui
/// can count as a click on a focused widget, never do. While it is open, it
/// follows the focus, however the field took it: a tap, a long press, a drag.
pub(super) fn wants_keyboard(field: &Response, open: bool) -> bool {
    field.clicked_by(PointerButton::Primary) || open && field.has_focus()
}

/// The selection of the text field `id` in characters, sorted (start = end
/// for a plain cursor); the end of `line` when the field has none.
fn field_selection(ctx: &egui::Context, id: Id, line: &str) -> Range<usize> {
    match TextEditState::load(ctx, id).and_then(|state| state.cursor.char_range()) {
        Some(selection) => {
            let range = selection.as_sorted_char_range();
            range.start.0..range.end.0
        }
        None => {
            let end = line.chars().count();
            end..end
        }
    }
}

/// Puts the cursor of the text field `id` before character `cursor`.
fn place_cursor(ctx: &egui::Context, id: Id, cursor: usize) {
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(CCursorRange::one(CCursor::new(cursor))));
    state.store(ctx, id);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(x, y), vec2(w, h))
    }

    fn assert_close(a: Rect, b: Rect) {
        assert!(
            (a.min - b.min).length() < 0.01 && (a.max - b.max).length() < 0.01,
            "{a:?} vs {b:?}"
        );
    }

    fn labels(keyboard: &Keyboard) -> Vec<Vec<String>> {
        keyboard
            .rows()
            .iter()
            .map(|row| row.iter().map(|key| key.label.clone()).collect())
            .collect()
    }

    /// Taps `key` with the cursor at the end of `line`, as the event screen would.
    fn tap(keyboard: &mut Keyboard, line: &mut String, key: Key, at: Instant) {
        let end = line.chars().count();
        if let Some((typed, cursor)) = keyboard.press(key, line, end..end, at) {
            assert_eq!(cursor, typed.chars().count());
            *line = typed;
        }
    }

    #[test]
    fn the_keyboard_follows_the_mockup() {
        let panel = keyboard_panel(rect(0.0, 0.0, 1280.0, 720.0));
        assert_close(panel, rect(0.0, 430.0, 1280.0, 290.0));
        let keyboard = Keyboard::open_for("Valentina");
        let rows = [
            "q w e r t y u i o p",
            "a s d f g h j k l ñ",
            "Mayús z x c v b n m Borrar",
            "123 ´ espacio Listo",
        ];
        assert_eq!(
            labels(&keyboard),
            rows.map(|row| row.split(' ').map(String::from).collect::<Vec<_>>())
        );
        let keys = key_rects(panel, &keyboard.rows());
        assert_close(keys[0][0], rect(140.0, 447.0, 91.0, 56.0));
        assert_close(keys[1][9], rect(1049.0, 513.0, 91.0, 56.0));
        assert_close(keys[2][0], rect(140.0, 579.0, 138.0, 56.0));
        assert_close(keys[3][2], rect(402.5, 645.0, 485.0, 56.0));
        assert_close(keys[3][3], rect(897.5, 645.0, 242.5, 56.0));
    }

    #[test]
    fn keys_type_at_the_cursor_and_replace_the_selection() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::open_for("Mis XV Años");
        // The selection and the cursor count characters: "ñ" is two bytes.
        assert_eq!(
            keyboard.press(Key::Char('s'), "Mis XV Años", 9..9, t0),
            Some(("Mis XV Añsos".into(), 10))
        );
        assert_eq!(
            keyboard.press(Key::Char('n'), "Mis XV Años", 7..11, t0),
            Some(("Mis XV n".into(), 8))
        );
        assert_eq!(
            keyboard.press(Key::Space, "Años", 0..0, t0),
            Some((" Años".into(), 1))
        );
    }

    #[test]
    fn borrar_deletes_the_selection_or_the_character_before_the_cursor() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::open_for("Años");
        assert_eq!(
            keyboard.press(Key::Delete, "Años", 2..2, t0),
            Some(("Aos".into(), 1))
        );
        assert_eq!(
            keyboard.press(Key::Delete, "Años", 1..3, t0),
            Some(("As".into(), 1))
        );
        assert_eq!(keyboard.press(Key::Delete, "Años", 0..0, t0), None);
    }

    #[test]
    fn a_full_line_takes_no_more() {
        let t0 = Instant::now();
        let full = "a".repeat(40);
        let mut keyboard = Keyboard::open_for(&full);
        assert_eq!(keyboard.press(Key::Char('b'), &full, 40..40, t0), None);
        assert_eq!(keyboard.press(Key::Space, &full, 0..0, t0), None);
        assert_eq!(
            keyboard.press(Key::Char('b'), &full, 0..1, t0),
            Some((format!("b{}", "a".repeat(39)), 1))
        );
    }

    #[test]
    fn an_empty_line_starts_with_a_capital() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::open_for("");
        assert_eq!(labels(&keyboard)[0][0], "Q");
        let mut line = String::new();
        for key in [Key::Char('m'), Key::Char('i'), Key::Char('s')] {
            tap(&mut keyboard, &mut line, key, t0);
        }
        assert_eq!(line, "Mis");
        for _ in 0..3 {
            tap(&mut keyboard, &mut line, Key::Delete, t0);
        }
        assert_eq!(labels(&keyboard)[0][0], "Q");
    }

    #[test]
    fn mayus_once_for_a_letter_and_twice_quickly_to_stay() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut keyboard = Keyboard::open_for("x");
        let mut line = "x".to_string();
        let mut taps = |keyboard: &mut Keyboard, keys: &[(Key, u64)]| {
            for &(key, ms) in keys {
                tap(keyboard, &mut line, key, at(ms));
            }
        };
        // Once: the next letter, not the space before it.
        taps(
            &mut keyboard,
            &[
                (Key::Shift, 0),
                (Key::Space, 100),
                (Key::Char('v'), 200),
                (Key::Char('v'), 300),
            ],
        );
        // Twice within 0.5 s: locked until tapped again.
        taps(&mut keyboard, &[(Key::Shift, 1000), (Key::Shift, 1400)]);
        assert_eq!(keyboard.rows()[2][0].look, Look::Gold);
        taps(
            &mut keyboard,
            &[(Key::Char('x'), 1500), (Key::Char('v'), 1600)],
        );
        // Unlocking is never the first of two taps.
        taps(&mut keyboard, &[(Key::Shift, 1700), (Key::Shift, 1800)]);
        assert_eq!(keyboard.rows()[2][0].look, Look::On);
        // Two slow taps: on, then off.
        taps(&mut keyboard, &[(Key::Shift, 4000), (Key::Char('v'), 4100)]);
        // A letter between two taps: twice once.
        taps(
            &mut keyboard,
            &[
                (Key::Shift, 5000),
                (Key::Char('a'), 5100),
                (Key::Shift, 5200),
                (Key::Char('b'), 5300),
                (Key::Char('c'), 5400),
            ],
        );
        assert_eq!(line, "x VvXVvABc");
    }

    #[test]
    fn the_accent_key_marks_the_next_vowel() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::open_for("x");
        let mut line = "x".to_string();
        tap(&mut keyboard, &mut line, Key::Accent, t0);
        assert_eq!(
            (labels(&keyboard)[0][2].as_str(), keyboard.rows()[3][1].look),
            ("é", Look::On)
        );
        tap(&mut keyboard, &mut line, Key::Char('e'), t0);
        assert_eq!(labels(&keyboard)[0][2], "e");
        // Tapping ´ again cancels it, and so does a key that is not a vowel; Mayús does not.
        for key in [
            Key::Accent,
            Key::Accent,
            Key::Char('a'),
            Key::Accent,
            Key::Char('n'),
            Key::Char('o'),
            Key::Accent,
            Key::Shift,
            Key::Char('u'),
        ] {
            tap(&mut keyboard, &mut line, key, t0);
        }
        assert_eq!(line, "xéanoÚ");
    }

    #[test]
    fn the_signs_page_has_the_digits_and_the_signs() {
        let t0 = Instant::now();
        let mut keyboard = Keyboard::open_for("x");
        keyboard.press(Key::Signs, "x", 1..1, t0);
        let rows = keyboard.rows();
        let typed: String = rows
            .iter()
            .flatten()
            .filter_map(|key| match key.key {
                Key::Char(c) => Some(c),
                _ => None,
            })
            .collect();
        for c in "0123456789.,:;-/&@#'\"()¡!¿?ü".chars() {
            assert!(typed.contains(c), "{c} is missing");
        }
        assert_eq!(rows[3][0].label, "abc");
        keyboard.press(Key::Letters, "x", 1..1, t0);
        assert_eq!(keyboard.rows()[3][0].label, "123");
    }

    #[test]
    fn a_real_key_or_a_press_elsewhere_closes_the_keyboard() {
        let panel = keyboard_panel(screen());
        let fields = [
            rect(258.0, 158.0, 420.0, 44.0),
            rect(258.0, 214.0, 420.0, 44.0),
        ];
        let closes = |event: Event| closed_by(&[event], panel, &fields);
        let pointer = |x: f32, y: f32, pressed: bool| Event::PointerButton {
            pos: pos2(x, y),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let key = |pressed: bool| Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        // A press on the panel or on either field keeps it open.
        assert!(!closes(pointer(640.0, 600.0, true)));
        assert!(!closes(pointer(300.0, 236.0, true)));
        // A press elsewhere, a key or text from the real keyboard close it.
        assert!(closes(pointer(900.0, 330.0, true)));
        assert!(closes(key(true)));
        assert!(closes(Event::Text("a".into())));
        // Releases do not.
        assert!(!closes(pointer(900.0, 330.0, false)));
        assert!(!closes(key(false)));
    }

    fn screen() -> Rect {
        rect(0.0, 0.0, 1280.0, 720.0)
    }

    fn field_id() -> Id {
        Id::unique("text field")
    }

    /// One frame of a screen in memory: a text field holding `line`, then the
    /// keyboard open for it, as the event screen draws them. Returns whether
    /// the field had the focus as it was drawn.
    fn frame(
        ctx: &egui::Context,
        keyboard: &mut Keyboard,
        line: &mut String,
        events: Vec<Event>,
    ) -> bool {
        let input = egui::RawInput {
            screen_rect: Some(screen()),
            events,
            ..Default::default()
        };
        let mut focused = false;
        ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            let field = draw_field(&ctx, || {
                ui.add(egui::TextEdit::singleline(line).id(field_id()))
            });
            focused = field.has_focus();
            let fields = [field.interact_rect];
            match keyboard.show(&ctx, screen(), field.id, line, &fields, Instant::now()) {
                Shown::Open => {}
                Shown::Typed(typed) => *line = typed,
                Shown::Closed => panic!("the keyboard closed"),
            }
        })
        .drop_without_applying_deltas();
        focused
    }

    /// The operator has tapped the field: it has the focus, and the keyboard
    /// shows (egui measures a new area on its first frame).
    fn start(ctx: &egui::Context, keyboard: &mut Keyboard, line: &mut String) {
        ctx.memory_mut(|memory| memory.request_focus(field_id()));
        for _ in 0..2 {
            frame(ctx, keyboard, line, vec![]);
        }
    }

    /// The pointer moves to `spot`, presses and lets go, a frame each.
    /// Returns whether the field had the focus as it was drawn in all three.
    fn tap_at(
        ctx: &egui::Context,
        keyboard: &mut Keyboard,
        line: &mut String,
        spot: egui::Pos2,
    ) -> bool {
        let button = |pressed| Event::PointerButton {
            pos: spot,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut focused = true;
        for event in [Event::PointerMoved(spot), button(true), button(false)] {
            focused &= frame(ctx, keyboard, line, vec![event]);
        }
        focused
    }

    /// Where the keys show now, row by row.
    fn spots(keyboard: &Keyboard) -> [Vec<Rect>; 4] {
        key_rects(keyboard_panel(screen()), &keyboard.rows())
    }

    /// Taps `key`; see [`tap_at`].
    fn tap_key(ctx: &egui::Context, keyboard: &mut Keyboard, line: &mut String, key: Key) -> bool {
        let rows = keyboard.rows();
        let spots = spots(keyboard);
        let (_, spot) = rows
            .iter()
            .flatten()
            .zip(spots.iter().flatten())
            .find(|(cap, _)| cap.key == key)
            .expect("the key shows");
        tap_at(ctx, keyboard, line, spot.center())
    }

    /// Between the first two keys of the top row.
    fn gap(keyboard: &Keyboard) -> egui::Pos2 {
        let q = spots(keyboard)[0][0];
        pos2(q.right() + KEY_GAP / 2.0, q.center().y)
    }

    /// The operator selects all of `line` in the field.
    fn select_all(ctx: &egui::Context, line: &str) {
        let mut state = TextEditState::load(ctx, field_id()).unwrap_or_default();
        let end = CCursor::new(line.chars().count());
        state
            .cursor
            .set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
        state.store(ctx, field_id());
    }

    #[test]
    fn taps_on_the_keyboard_keep_the_selection_for_the_next_key() {
        // A tap on the panel is a click away from the field: as egui draws the
        // field in that click's frame, it takes the focus from it and cuts its
        // selection down to the cursor.
        let ctx = egui::Context::default();
        let mut line = "Luis".to_string();
        let mut keyboard = Keyboard::open_for(&line);
        start(&ctx, &mut keyboard, &mut line);
        select_all(&ctx, &line);
        frame(&ctx, &mut keyboard, &mut line, vec![]);
        tap_key(&ctx, &mut keyboard, &mut line, Key::Char('m'));
        assert_eq!(line, "m");

        // Mayús and a tap between two keys keep it as well.
        select_all(&ctx, &line);
        frame(&ctx, &mut keyboard, &mut line, vec![]);
        tap_key(&ctx, &mut keyboard, &mut line, Key::Shift);
        let between = gap(&keyboard);
        tap_at(&ctx, &mut keyboard, &mut line, between);
        tap_key(&ctx, &mut keyboard, &mut line, Key::Char('p'));
        assert_eq!(line, "P");
    }

    /// One frame of a lone text field holding `line`, with the keyboard `open`
    /// or not: whether the field wants the keyboard, and where the field is.
    fn lone_field(
        ctx: &egui::Context,
        line: &mut String,
        open: bool,
        events: Vec<Event>,
    ) -> (bool, Rect) {
        let input = egui::RawInput {
            screen_rect: Some(screen()),
            events,
            ..Default::default()
        };
        let mut wants = (false, Rect::NOTHING);
        ctx.run_ui(input, |ui| {
            let field = ui.add(egui::TextEdit::singleline(line).id(field_id()));
            wants = (wants_keyboard(&field, open), field.interact_rect);
        })
        .drop_without_applying_deltas();
        wants
    }

    fn key_press(key: egui::Key) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn space_and_enter_never_open_the_keyboard() {
        // egui counts Space and Enter on a focused widget as a click on it,
        // and the guest button sends one of them.
        let ctx = egui::Context::default();
        let mut line = "Ana".to_string();
        ctx.memory_mut(|memory| memory.request_focus(field_id()));
        let (_, field) = lone_field(&ctx, &mut line, false, vec![]);
        for key in [egui::Key::Space, egui::Key::Enter] {
            ctx.memory_mut(|memory| memory.request_focus(field_id()));
            lone_field(&ctx, &mut line, false, vec![]);
            assert!(ctx.memory(|memory| memory.has_focus(field_id())));
            let (wants, _) = lone_field(&ctx, &mut line, false, vec![key_press(key)]);
            assert!(!wants, "{key:?}");
        }
        // A tap on the field opens it.
        let spot = field.center();
        let button = |pressed| Event::PointerButton {
            pos: spot,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        lone_field(&ctx, &mut line, false, vec![Event::PointerMoved(spot)]);
        lone_field(&ctx, &mut line, false, vec![button(true)]);
        assert!(lone_field(&ctx, &mut line, false, vec![button(false)]).0);
    }

    #[test]
    fn the_field_keeps_the_focus_through_every_tap_on_the_keyboard() {
        // Drawn without the focus, even for one frame, the field would show
        // no cursor, no outline and no selection, and the IME would go off.
        let ctx = egui::Context::default();
        let mut line = "Luis".to_string();
        let mut keyboard = Keyboard::open_for(&line);
        start(&ctx, &mut keyboard, &mut line);
        assert!(tap_key(&ctx, &mut keyboard, &mut line, Key::Char('m')));
        let between = gap(&keyboard);
        assert!(tap_at(&ctx, &mut keyboard, &mut line, between));
        assert!(tap_key(&ctx, &mut keyboard, &mut line, Key::Shift));
        assert_eq!(line, "Luism");
    }

    /// Two text fields and the keyboard in memory, wired as the event screen
    /// wires them: each field drawn with `draw_field` and asked
    /// `wants_keyboard`, then the keyboard.
    struct TwoFields {
        ctx: egui::Context,
        lines: [String; 2],
        keyboard: Option<(usize, Keyboard)>,
        /// Where the fields were last drawn.
        spots: [Rect; 2],
    }

    impl TwoFields {
        fn new(lines: [&str; 2]) -> TwoFields {
            let mut fields = TwoFields {
                ctx: egui::Context::default(),
                lines: lines.map(String::from),
                keyboard: None,
                spots: [Rect::NOTHING; 2],
            };
            fields.frame(vec![]);
            fields
        }

        fn id(field: usize) -> Id {
            Id::unique(("line field", field))
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = egui::RawInput {
                screen_rect: Some(screen()),
                events,
                ..Default::default()
            };
            let ctx = self.ctx.clone();
            ctx.run_ui(input, |ui| {
                for field in 0..2 {
                    let line = &mut self.lines[field];
                    let response = draw_field(&ctx, || {
                        ui.add(egui::TextEdit::singleline(line).id(Self::id(field)))
                    });
                    if wants_keyboard(&response, self.keyboard.is_some())
                        && self.open_for() != Some(field)
                    {
                        self.keyboard = Some((field, Keyboard::open_for(&self.lines[field])));
                    }
                    self.spots[field] = response.interact_rect;
                }
                if let Some((field, mut keyboard)) = self.keyboard.take() {
                    let line = &self.lines[field];
                    let now = Instant::now();
                    match keyboard.show(&ctx, screen(), Self::id(field), line, &self.spots, now) {
                        Shown::Open => {}
                        Shown::Typed(line) => self.lines[field] = line,
                        Shown::Closed => return,
                    }
                    self.keyboard = Some((field, keyboard));
                }
            })
            .drop_without_applying_deltas();
        }

        /// The pointer moves to `from`, presses, moves to `to` and lets go
        /// there, a frame each; then two frames without input, so that a
        /// keyboard just opened shows.
        fn gesture(&mut self, from: egui::Pos2, to: egui::Pos2) {
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(from)]);
            self.frame(vec![button(from, true)]);
            self.frame(vec![Event::PointerMoved(to)]);
            self.frame(vec![button(to, false)]);
            self.frame(vec![]);
            self.frame(vec![]);
        }

        fn tap(&mut self, spot: egui::Pos2) {
            self.gesture(spot, spot);
        }

        fn tap_key(&mut self, key: Key) {
            let (_, keyboard) = self.keyboard.as_ref().expect("the keyboard shows");
            let rows = keyboard.rows();
            let spots = key_rects(keyboard_panel(screen()), &rows);
            let (_, spot) = rows
                .iter()
                .flatten()
                .zip(spots.iter().flatten())
                .find(|(cap, _)| cap.key == key)
                .expect("the key shows");
            self.tap(spot.center());
        }

        fn open_for(&self) -> Option<usize> {
            self.keyboard.as_ref().map(|(field, _)| *field)
        }

        /// What the key at `row` and `index` reads.
        fn label(&self, row: usize, index: usize) -> String {
            let (_, keyboard) = self.keyboard.as_ref().expect("the keyboard shows");
            keyboard.rows()[row][index].label.clone()
        }
    }

    #[test]
    fn the_keyboard_follows_the_focus_to_the_other_field() {
        let mut screen = TwoFields::new(["Ana", ""]);
        let [first, second] = screen.spots;
        // A tap on the first field opens the keyboard for it.
        screen.tap(first.center());
        assert_eq!(screen.open_for(), Some(0));
        // A tap on it again keeps the keyboard as it is, here on its signs.
        screen.tap_key(Key::Signs);
        screen.tap(first.center());
        assert_eq!(
            (screen.open_for(), screen.label(3, 0)),
            (Some(0), "abc".into())
        );
        // A press on the other field that moves along it before letting go
        // is no tap, but the field takes the focus: the keyboard follows it,
        // opened again for that line.
        screen.gesture(second.left_center() + vec2(10.0, 0.0), second.center());
        assert_eq!(screen.open_for(), Some(1));
        assert_eq!(
            (screen.label(0, 0), screen.label(3, 0)),
            ("Q".into(), "123".into())
        );
        screen.tap_key(Key::Char('l'));
        assert_eq!(screen.lines, ["Ana".to_string(), "L".to_string()]);
    }

    #[test]
    fn the_panel_covers_its_place_and_nothing_above_it() {
        let ctx = egui::Context::default();
        let (panel, rows) = (keyboard_panel(screen()), Keyboard::open_for("").rows());
        // egui measures a new area on its first frame and uses that size after.
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(screen()),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                show_panel(ui.ctx(), panel, &rows);
            })
            .drop_without_applying_deltas();
        }
        let order_at = |y: f32| ctx.layer_id_at(pos2(640.0, y)).map(|layer| layer.order);
        assert_eq!(order_at(431.0), Some(Order::Foreground));
        // The event screen's rows just above the panel can still be tapped.
        assert_ne!(order_at(429.0), Some(Order::Foreground));
    }
}
