//! The event screen's on-screen keyboard (spec decision 16, `Teclado.dc.html`),
//! so a booth with only a touchscreen can type the event text: its keys, what
//! they type, where they go and how they look. A key types when a finger
//! touches it (decision 2 of the booth feedback design).

use std::iter;
use std::ops::Range;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, Event, Id, LayerId, Order, Painter, PointerButton, Pos2, Rect, Response,
    Stroke, StrokeKind, SurrenderFocusOn,
    epaint::Shadow,
    pos2,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
    vec2,
};

use super::event_screen::NOTE;
use super::font;
use super::touch::Presses;
use super::widgets::{FIELD_BORDER, FIELD_FILL, GOLD, GROUND, IVORY};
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

/// A key that types shows the `On` look this long, so a finger sees it was
/// taken.
const FLASH: Duration = Duration::from_millis(150);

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

/// The on-screen keyboard: its page, Mayús and ´, and the keys that flash.
#[derive(Debug, Clone)]
pub struct Keyboard {
    page: Page,
    shift: Shift,
    /// The next vowel gets an accent.
    accent: bool,
    /// When Mayús was last tapped, while that tap can still be the first of
    /// two.
    shift_tapped: Option<Instant>,
    /// The keys pressed lately, and when: each flashes for [`FLASH`].
    flashes: Vec<(Key, Instant)>,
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
            flashes: Vec::new(),
        }
    }

    /// The keys as they show now, row by row.
    pub fn rows(&self) -> [Vec<KeyCap>; 4] {
        self.keys()
            .map(|row| row.into_iter().map(|key| self.cap(key)).collect())
    }

    /// The keys as they show at `now`: [`Self::rows`], with every key pressed
    /// less than [`FLASH`] before `now` in the `On` look.
    pub fn rows_at(&self, now: Instant) -> [Vec<KeyCap>; 4] {
        let mut rows = self.rows();
        for cap in rows.iter_mut().flatten() {
            let flashing = self
                .flashes
                .iter()
                .any(|&(key, at)| key == cap.key && now.saturating_duration_since(at) < FLASH);
            if flashing {
                cap.look = Look::On;
            }
        }
        rows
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

/// The row and index of the key nearest to `pos` among `rects` (see
/// [`key_rects`]), so that the gaps belong to the nearest key: the distance
/// is 0 inside a key, and a tie goes to the key that comes first. `None` when
/// `pos` is outside the keys' area: the smallest rectangle around every key,
/// grown by half a gap on each side.
pub fn key_at(pos: Pos2, rects: &[Vec<Rect>; 4]) -> Option<(usize, usize)> {
    let keys = || {
        rects.iter().enumerate().flat_map(|(row, rects)| {
            rects
                .iter()
                .enumerate()
                .map(move |(index, rect)| ((row, index), *rect))
        })
    };
    let area = keys()
        .fold(Rect::NOTHING, |area, (_, rect)| area.union(rect))
        .expand(KEY_GAP / 2.0);
    if !area.contains(pos) {
        return None;
    }
    // `min_by` keeps the first of equal keys.
    keys()
        .min_by(|(_, a), (_, b)| {
            a.distance_sq_to_pos(pos)
                .total_cmp(&b.distance_sq_to_pos(pos))
        })
        .map(|(key, _)| key)
}

/// What the keyboard did in a frame.
#[derive(Debug, PartialEq)]
pub(super) enum Shown {
    /// It still shows, and the line is as it was.
    Open,
    /// A key changed the line to this one.
    Typed(String),
    /// It is gone: «Listo», the real keyboard or a press elsewhere closed it.
    /// It carries the line as the keys of that frame left it, when they
    /// changed it before the keyboard closed.
    Closed(Option<String>),
}

impl Keyboard {
    /// The keyboard for one frame, open for the text field `id` that holds
    /// `line` and was drawn this frame with [`draw_field`]; the fields can be
    /// pressed at `fields`. A key types at the moment it is pressed (decision
    /// 2 of the booth feedback design): each of `presses`, in order, on the
    /// line and the keys as the presses before it left them. A press on a key,
    /// or in a gap next to it (see [`key_at`]), types that key into the field
    /// at its cursor or over its selection; one on a field, or on the panel
    /// beside the keys, does nothing. The keyboard closes with «Listo», when a
    /// press lands outside it and the fields, and when the real keyboard
    /// types; that key or press still does what it would.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        screen: Rect,
        id: Id,
        line: &str,
        fields: &[Rect],
        presses: &Presses,
        now: Instant,
    ) -> Shown {
        if ctx.input(|input| closed_by(&input.events)) {
            return Shown::Closed(None);
        }
        let panel = keyboard_panel(screen);
        // The line as the keys of this frame left it, once one changed it.
        let mut typed: Option<String> = None;
        let mut pressed = false;
        for &pos in &presses.at {
            // The panel covers what is under it, a field too.
            if !panel.contains(pos) {
                if fields.iter().any(|field| field.contains(pos)) {
                    continue;
                }
                return Shown::Closed(typed);
            }
            let rows = self.rows();
            let Some((row, index)) = key_at(pos, &key_rects(panel, &rows)) else {
                continue;
            };
            let key = rows[row][index].key;
            if key == Key::Done {
                return Shown::Closed(typed);
            }
            pressed = true;
            let current = typed.as_deref().unwrap_or(line);
            let selection = field_selection(ctx, id, current);
            if let Some((edited, cursor)) = self.press(key, current, selection, now) {
                place_cursor(ctx, id, cursor);
                typed = Some(edited);
            }
            // Mayús and ´ show their own state instead.
            if !matches!(key, Key::Shift | Key::Accent) {
                self.flashes.push((key, now));
            }
        }
        self.flashes
            .retain(|&(_, at)| now.saturating_duration_since(at) < FLASH);
        show_panel(ctx, panel, &self.rows_at(now));
        if pressed {
            // The field and the keys show what the keys did at once.
            ctx.request_repaint();
        }
        let flash_left = self
            .flashes
            .iter()
            .map(|&(_, at)| FLASH.saturating_sub(now.saturating_duration_since(at)))
            .min();
        if let Some(left) = flash_left {
            ctx.request_repaint_after(left);
        }
        typed.map_or(Shown::Open, Shown::Typed)
    }
}

/// Whether this frame's `events` close the keyboard: the real keyboard
/// pressed a key or typed. Presses are [`Keyboard::show`]'s own business.
fn closed_by(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::Key { pressed: true, .. } | Event::Text(_)))
}

/// Draws the keyboard on `panel` with the keys of `rows`. The panel is its
/// own layer above the screen, so what lies under it cannot be tapped. The
/// keys sense nothing ([`Keyboard::show`] reads the presses): they never hold
/// the focus, and Tab never lands on them.
fn show_panel(ctx: &egui::Context, panel: Rect, rows: &[Vec<KeyCap>; 4]) {
    panel_area(ctx, panel, |ui| {
        let painter = ui.painter();
        painter.add(PANEL_SHADOW.as_shape(panel, 0.0));
        painter.rect_filled(panel, 0.0, PANEL);
        painter.hline(
            panel.x_range(),
            panel.top() + 0.5,
            Stroke::new(1.0, FIELD_BORDER),
        );
        for (caps, rects) in rows.iter().zip(key_rects(panel, rows)) {
            for (cap, rect) in caps.iter().zip(rects) {
                paint_key(painter, rect, cap);
            }
        }
    });
}

/// Covers the keyboard's place on `screen`, unseen: an empty area on the
/// panel's layer, which takes the presses there as the keyboard did.
pub(super) fn cover_panel(ctx: &egui::Context, screen: Rect) {
    panel_area(ctx, keyboard_panel(screen), |_| {});
}

/// After the keyboard closed, keeps its place covered (see [`cover_panel`])
/// while a finger may still press there: a finger lifted after «Listo», or
/// the mouse press Windows makes from a touch, then reaches nothing under it.
/// Returns whether the place is still covered: `false` once `presses` are
/// quiet (no finger down, none lifted lately). While it is, the screen
/// repaints every 50 ms, so that the cover comes down in time.
pub(super) fn keep_covering(ctx: &egui::Context, screen: Rect, presses: &Presses) -> bool {
    if presses.quiet {
        return false;
    }
    cover_panel(ctx, screen);
    ctx.request_repaint_after(Duration::from_millis(50));
    true
}

/// The panel's area, on `panel`, with `contents`. It is interactable, so it
/// takes the presses on its place: what lies under it cannot be tapped.
fn panel_area(ctx: &egui::Context, panel: Rect, contents: impl FnOnce(&mut egui::Ui)) {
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
            contents(ui);
        });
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
/// panel's layer exists only while the keyboard shows or its place is
/// covered (see [`keep_covering`]).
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
    use crate::ui::touch::Touches;
    use eframe::egui::{TouchDeviceId, TouchId, TouchPhase};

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
    fn a_real_key_or_text_closes_the_keyboard() {
        let key = |pressed| Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(closed_by(&[key(true)]));
        assert!(closed_by(&[Event::Text("a".into())]));
        assert!(!closed_by(&[key(false)]));
        // Presses are the keyboard's own business now.
        assert!(!closed_by(&[pointer(pos2(900.0, 330.0), true)]));
    }

    fn screen() -> Rect {
        rect(0.0, 0.0, 1280.0, 720.0)
    }

    fn field_id() -> Id {
        Id::unique("text field")
    }

    /// A finger's touch, as egui-winit sends it.
    fn touch(id: u64, phase: TouchPhase, pos: Pos2) -> Event {
        Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(id),
            phase,
            pos,
            force: None,
        }
    }

    /// The primary button going down or up at `pos`.
    fn pointer(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Where `key` shows on `keyboard` now.
    fn key_rect(keyboard: &Keyboard, key: Key) -> Rect {
        let rows = keyboard.rows();
        let rects = key_rects(keyboard_panel(screen()), &rows);
        let (_, rect) = rows
            .iter()
            .flatten()
            .zip(rects.iter().flatten())
            .find(|(cap, _)| cap.key == key)
            .expect("the key shows");
        *rect
    }

    /// On the panel, outside the keys' area: left of the top row.
    fn beside() -> Pos2 {
        let panel = keyboard_panel(screen());
        let top_row = key_rects(panel, &Keyboard::open_for("").rows())[0][0];
        pos2(panel.left() + 20.0, top_row.center().y)
    }

    /// Where the bench's text field is.
    const FIELD: Rect = Rect::from_min_max(pos2(258.0, 158.0), pos2(678.0, 202.0));

    /// The event screen's wiring in memory, as `on_screen_keyboard` does it: one
    /// field holding `line`, the keyboard open for it, the shield after it
    /// closes, and under «Listo» a button that counts its clicks. Time starts at
    /// `t0` and moves only with `wait`.
    struct Bench {
        ctx: egui::Context,
        line: String,
        keyboard: Option<Keyboard>,
        shield: bool,
        touches: Touches,
        t0: Instant,
        elapsed: Duration,
        /// Where «Listo» is, and the button under it.
        listo: Rect,
        under_listo: usize,
    }

    impl Bench {
        /// The field holds `line` and has the focus, and the keyboard shows
        /// (two empty frames: egui measures a new area on its first).
        fn new(line: &str) -> Bench {
            let keyboard = Keyboard::open_for(line);
            let mut bench = Bench {
                ctx: egui::Context::default(),
                line: line.to_string(),
                listo: key_rect(&keyboard, Key::Done),
                keyboard: Some(keyboard),
                shield: false,
                touches: Touches::default(),
                t0: Instant::now(),
                elapsed: Duration::ZERO,
                under_listo: 0,
            };
            bench
                .ctx
                .memory_mut(|memory| memory.request_focus(field_id()));
            for _ in 0..2 {
                bench.frame(vec![]);
            }
            bench
        }

        fn now(&self) -> Instant {
            self.t0 + self.elapsed
        }

        fn wait(&mut self, ms: u64) {
            self.elapsed += Duration::from_millis(ms);
        }

        /// One frame. Returns whether the field had the focus as it was drawn.
        fn frame(&mut self, events: Vec<Event>) -> bool {
            let now = self.now();
            let presses = self.touches.read(&events, now);
            let input = egui::RawInput {
                screen_rect: Some(screen()),
                time: Some(self.elapsed.as_secs_f64()),
                events,
                ..Default::default()
            };
            let mut focused = false;
            let ctx = self.ctx.clone();
            ctx.run_ui(input, |ui| {
                let ctx = ui.ctx().clone();
                if ui.put(self.listo, egui::Button::new("debajo")).clicked() {
                    self.under_listo += 1;
                }
                let field = draw_field(&ctx, || {
                    ui.put(
                        FIELD,
                        egui::TextEdit::singleline(&mut self.line).id(field_id()),
                    )
                });
                focused = field.has_focus();
                if let Some(keyboard) = &mut self.keyboard {
                    match keyboard.show(
                        &ctx,
                        screen(),
                        field.id,
                        &self.line,
                        &[FIELD],
                        &presses,
                        now,
                    ) {
                        Shown::Open => {}
                        Shown::Typed(line) => self.line = line,
                        Shown::Closed(typed) => {
                            if let Some(line) = typed {
                                self.line = line;
                            }
                            self.keyboard = None;
                            self.shield = true;
                        }
                    }
                }
                if self.keyboard.is_none() && self.shield {
                    self.shield = keep_covering(&ctx, screen(), &presses);
                }
            })
            .drop_without_applying_deltas();
            focused
        }

        /// A finger touches `pos` (one frame). With `pointer` it is the only
        /// finger, so egui-winit adds `PointerMoved` and a primary press after it.
        fn touch_down(&mut self, id: u64, pos: Pos2, pointer: bool) {
            let mut events = vec![touch(id, TouchPhase::Start, pos)];
            if pointer {
                events.extend([Event::PointerMoved(pos), self::pointer(pos, true)]);
            }
            self.frame(events);
        }

        /// The finger moves to `pos`; with `pointer`, also `PointerMoved`.
        fn touch_move(&mut self, id: u64, pos: Pos2, pointer: bool) {
            let mut events = vec![touch(id, TouchPhase::Move, pos)];
            if pointer {
                events.push(Event::PointerMoved(pos));
            }
            self.frame(events);
        }

        /// The finger lifts at `pos`; with `pointer`, egui-winit adds the
        /// release and `PointerGone`.
        fn touch_up(&mut self, id: u64, pos: Pos2, pointer: bool) {
            let mut events = vec![touch(id, TouchPhase::End, pos)];
            if pointer {
                events.extend([self::pointer(pos, false), Event::PointerGone]);
            }
            self.frame(events);
        }

        /// The mouse moves to `pos`, presses and lets go, a frame each, at the
        /// same time. Returns whether the field had the focus in all three.
        fn click(&mut self, pos: Pos2) -> bool {
            let mut focused = true;
            for event in [
                Event::PointerMoved(pos),
                pointer(pos, true),
                pointer(pos, false),
            ] {
                focused &= self.frame(vec![event]);
            }
            focused
        }

        /// The center of `key` as the keyboard shows it now.
        fn spot(&self, key: Key) -> Pos2 {
            let keyboard = self.keyboard.as_ref().expect("the keyboard shows");
            key_rect(keyboard, key).center()
        }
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
        let mut bench = Bench::new("Luis");
        select_all(&bench.ctx, &bench.line);
        bench.frame(vec![]);
        bench.click(bench.spot(Key::Char('m')));
        assert_eq!(bench.line, "m");

        // Mayús and a tap beside the keys keep it as well.
        select_all(&bench.ctx, &bench.line);
        bench.frame(vec![]);
        bench.click(bench.spot(Key::Shift));
        bench.click(beside());
        bench.click(bench.spot(Key::Char('p')));
        assert_eq!(bench.line, "P");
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
        let mut bench = Bench::new("Luis");
        assert!(bench.click(bench.spot(Key::Char('m'))));
        assert!(bench.click(beside()));
        assert!(bench.click(bench.spot(Key::Shift)));
        assert_eq!(bench.line, "Luism");
    }

    /// Two text fields and the keyboard in memory, wired as the event screen
    /// wires them: each field drawn with `draw_field` and asked
    /// `wants_keyboard`, then the keyboard.
    struct TwoFields {
        ctx: egui::Context,
        lines: [String; 2],
        keyboard: Option<(usize, Keyboard)>,
        touches: Touches,
        /// Where the fields were last drawn.
        spots: [Rect; 2],
    }

    impl TwoFields {
        fn new(lines: [&str; 2]) -> TwoFields {
            let mut fields = TwoFields {
                ctx: egui::Context::default(),
                lines: lines.map(String::from),
                keyboard: None,
                touches: Touches::default(),
                spots: [Rect::NOTHING; 2],
            };
            fields.frame(vec![]);
            fields
        }

        fn id(field: usize) -> Id {
            Id::unique(("line field", field))
        }

        fn frame(&mut self, events: Vec<Event>) {
            let now = Instant::now();
            let presses = self.touches.read(&events, now);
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
                    let id = Self::id(field);
                    match keyboard.show(&ctx, screen(), id, line, &self.spots, &presses, now) {
                        Shown::Open => {}
                        Shown::Typed(line) => self.lines[field] = line,
                        Shown::Closed(_) => return,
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
            self.tap(key_rect(keyboard, key).center());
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
        let (panel, rows) = (keyboard_panel(screen()), Keyboard::open_for("").rows());
        // The keyboard, and the shield after it closes, each in a context of
        // its own.
        let keyboard = |ctx: &egui::Context| show_panel(ctx, panel, &rows);
        let shield = |ctx: &egui::Context| cover_panel(ctx, screen());
        let draws: [&dyn Fn(&egui::Context); 2] = [&keyboard, &shield];
        for draw in draws {
            let ctx = egui::Context::default();
            // egui measures a new area on its first frame and uses that size after.
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(screen()),
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| draw(ui.ctx()))
                    .drop_without_applying_deltas();
            }
            let order_at = |y: f32| ctx.layer_id_at(pos2(640.0, y)).map(|layer| layer.order);
            assert_eq!(order_at(431.0), Some(Order::Foreground));
            // The event screen's rows just above the panel can still be tapped.
            assert_ne!(order_at(429.0), Some(Order::Foreground));
        }
    }

    #[test]
    fn a_touch_types_its_key_once() {
        let mut bench = Bench::new("");
        let (q, w) = (bench.spot(Key::Char('q')), bench.spot(Key::Char('w')));
        bench.touch_down(1, q, true);
        assert_eq!(bench.line, "Q");
        bench.click(w); // the mouse while the finger is down
        assert_eq!(bench.line, "Q");
        bench.wait(80);
        bench.touch_up(1, q, true);
        bench.wait(100);
        bench.click(q); // Windows' own press and release for the touch
        assert_eq!(bench.line, "Q");
        bench.wait(600);
        bench.click(w);
        assert_eq!(bench.line, "Qw");
    }

    #[test]
    fn listo_never_reaches_what_was_under_it() {
        let mut bench = Bench::new("Ana");
        let listo = bench.spot(Key::Done);
        bench.touch_down(1, listo, true);
        assert!(bench.keyboard.is_none(), "«Listo» closes at the touch");
        bench.wait(80);
        bench.touch_up(1, listo, true);
        bench.wait(100);
        bench.click(listo); // Windows' own press and release for the touch
        assert_eq!(bench.under_listo, 0);
        bench.wait(600);
        bench.click(listo);
        assert_eq!((bench.under_listo, bench.line.as_str()), (1, "Ana"));
    }

    #[test]
    fn a_held_or_slid_press_types_once() {
        let mut bench = Bench::new("");
        let a = bench.spot(Key::Char('a'));
        bench.touch_down(1, a, true);
        bench.wait(2000);
        bench.touch_move(1, a, true);
        bench.touch_up(1, a, true);
        assert_eq!(bench.line, "A");
        bench.wait(600);
        let s = bench.spot(Key::Char('s'));
        bench.touch_down(2, s, true);
        bench.touch_move(2, s + vec2(20.0, 0.0), true);
        bench.touch_up(2, s + vec2(20.0, 0.0), true);
        assert_eq!(bench.line, "As");
        // The mouse, held 2 s.
        bench.wait(600);
        let d = bench.spot(Key::Char('d'));
        bench.frame(vec![Event::PointerMoved(d), pointer(d, true)]);
        bench.wait(2000);
        bench.frame(vec![pointer(d, false)]);
        assert_eq!(bench.line, "Asd");
    }

    #[test]
    fn two_fingers_in_one_frame_type_in_order() {
        let mut bench = Bench::new("");
        let (h, o) = (bench.spot(Key::Char('h')), bench.spot(Key::Char('o')));
        bench.frame(vec![
            touch(1, TouchPhase::Start, h),
            Event::PointerMoved(h),
            pointer(h, true),
            touch(2, TouchPhase::Start, o),
        ]);
        assert_eq!(bench.line, "Ho");
    }

    #[test]
    fn a_second_finger_types_while_the_first_is_down() {
        let mut bench = Bench::new("");
        let (a, s) = (bench.spot(Key::Char('a')), bench.spot(Key::Char('s')));
        bench.touch_down(1, a, true);
        bench.wait(100);
        bench.touch_down(2, s, false);
        assert_eq!(bench.line, "As");
    }

    #[test]
    fn the_gaps_belong_to_the_nearest_key() {
        let rects = key_rects(keyboard_panel(screen()), &Keyboard::open_for("").rows());
        let q = rects[0][0];
        let (x, y) = (q.center().x, q.center().y);
        assert_eq!(key_at(q.center(), &rects), Some((0, 0)));
        assert_eq!(key_at(pos2(q.right() + 3.0, y), &rects), Some((0, 0)));
        assert_eq!(key_at(pos2(q.right() + 7.0, y), &rects), Some((0, 1)));
        assert_eq!(key_at(pos2(x, q.bottom() + 4.0), &rects), Some((0, 0)));
        assert_eq!(key_at(pos2(x, q.bottom() + 6.0), &rects), Some((1, 0)));
        assert_eq!(key_at(pos2(q.left() - 4.0, y), &rects), Some((0, 0)));
        assert_eq!(key_at(pos2(q.left() - 6.0, y), &rects), None);
        assert_eq!(key_at(pos2(x, q.top() - 6.0), &rects), None);
        assert_eq!(key_at(pos2(20.0, y), &rects), None);
    }

    #[test]
    fn taps_between_keys_and_beside_them() {
        let mut bench = Bench::new("Ana");
        let q = bench.spot(Key::Char('q'));
        let w = bench.spot(Key::Char('w'));
        // Nearer «w» than «q» in the gap between them.
        bench.click(pos2(w.x - 46.0, q.y));
        assert_eq!(bench.line, "Anaw");
        bench.click(beside());
        assert_eq!(bench.line, "Anaw");
        assert!(bench.keyboard.is_some());
    }

    #[test]
    fn a_press_on_the_field_keeps_the_keyboard_and_one_elsewhere_closes_it() {
        let mut bench = Bench::new("Ana");
        bench.click(FIELD.center());
        assert!(bench.keyboard.is_some());
        bench.touch_down(1, pos2(900.0, 330.0), true);
        assert!(bench.keyboard.is_none());
        assert_eq!(bench.line, "Ana");
    }

    #[test]
    fn mayus_double_tap_counts_between_presses() {
        // Two presses 450 ms apart lock Mayús.
        let mut bench = Bench::new("Ana");
        let (shift, b) = (bench.spot(Key::Shift), bench.spot(Key::Char('b')));
        bench.touch_down(1, shift, true);
        bench.wait(300);
        bench.touch_up(1, shift, true);
        bench.wait(150);
        bench.touch_down(2, shift, true);
        bench.touch_up(2, shift, true);
        bench.wait(600);
        bench.click(b);
        bench.click(b);
        assert_eq!(bench.line, "AnaBB");
        // Presses 550 ms apart are two single taps, though the second came
        // 100 ms after the first lifted.
        let mut bench = Bench::new("Ana");
        bench.touch_down(1, shift, true);
        bench.wait(450);
        bench.touch_up(1, shift, true);
        bench.wait(100);
        bench.touch_down(2, shift, true);
        bench.touch_up(2, shift, true);
        bench.wait(600);
        bench.click(b);
        bench.click(b);
        assert_eq!(bench.line, "Anabb");
    }

    #[test]
    fn keys_in_one_frame_follow_each_other() {
        // The first key fills the line, so the second finds it full.
        let full = "x".repeat(39);
        let mut bench = Bench::new(&full);
        let (a, b) = (bench.spot(Key::Char('a')), bench.spot(Key::Char('b')));
        bench.frame(vec![
            touch(1, TouchPhase::Start, a),
            touch(2, TouchPhase::Start, b),
        ]);
        assert_eq!(bench.line, format!("{full}a"));
        // «123» turns the page, so the next key is read on the signs page.
        let mut bench = Bench::new("");
        let (signs, q) = (bench.spot(Key::Signs), bench.spot(Key::Char('q')));
        bench.frame(vec![
            touch(1, TouchPhase::Start, signs),
            touch(2, TouchPhase::Start, q),
        ]);
        assert_eq!(bench.line, "1");
    }

    #[test]
    fn a_pressed_key_flashes_for_150_ms() {
        let mut bench = Bench::new("Ana");
        let a = bench.spot(Key::Char('a'));
        bench.touch_down(1, a, true);
        let keyboard = bench.keyboard.clone().expect("the keyboard shows");
        let look =
            |after: u64| keyboard.rows_at(bench.now() + Duration::from_millis(after))[1][0].look;
        assert_eq!(
            [look(0), look(149), look(150)],
            [Look::On, Look::On, Look::Plain]
        );
        // Mayús shows its state, never a flash.
        bench.touch_up(1, a, true);
        bench.wait(600);
        let shift = bench.spot(Key::Shift);
        bench.click(shift);
        let keyboard = bench.keyboard.clone().expect("the keyboard shows");
        assert_eq!(keyboard.rows_at(bench.now()), keyboard.rows());
        // On for one letter, Mayús looks as a flash would; off, it does not.
        // So do ´, tapped on and off.
        bench.wait(600);
        bench.click(shift);
        let accent = bench.spot(Key::Accent);
        bench.click(accent);
        bench.click(accent);
        let keyboard = bench.keyboard.clone().expect("the keyboard shows");
        let rows = keyboard.rows();
        assert_eq!(
            (rows[2][0].look, rows[3][1].look),
            (Look::Plain, Look::Plain)
        );
        assert_eq!(keyboard.rows_at(bench.now()), rows);
    }
}
