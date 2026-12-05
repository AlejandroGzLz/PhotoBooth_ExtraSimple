//! The event screen's widgets, drawn the way `Evento.dc.html` shows them: the
//! form's rows and notes, the drop-down lists, the outlined and round buttons
//! and the keyboard focus.

use eframe::egui::{
    self, Align2, Color32, ComboBox, CornerRadius, FocusDirection, Id, Key, Modifiers, Painter,
    Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::font;

// The look of `Evento.dc.html`. Sizes are points; the window always measures
// at least 1280 x 720 points (see `ui_scale`).
pub(super) const GOLD: Color32 = Color32::from_rgb(0xC7, 0xA3, 0x4F);
pub(super) const GROUND: Color32 = Color32::from_rgb(0x1D, 0x13, 0x16);
pub(super) const IVORY: Color32 = Color32::from_rgb(0xF7, 0xEE, 0xDC);
pub(super) const FIELD_FILL: Color32 = Color32::from_rgb(0x2B, 0x1E, 0x22);
const FIELD_HOVER: Color32 = Color32::from_rgb(0x3A, 0x29, 0x2E);
pub(super) const FIELD_BORDER: Color32 = Color32::from_rgb(0x6E, 0x5A, 0x3A);
const BUTTON_BORDER: Color32 = Color32::from_rgb(0x8C, 0x74, 0x48);
const FOCUS: Color32 = Color32::from_rgb(0xE8, 0xCD, 0x86);

const LABEL_WIDTH: f32 = 190.0;
const LABEL_GAP: f32 = 20.0;
pub(super) const ROW_HEIGHT: f32 = 44.0;
/// Drop-down lists are this wide, whatever their entries. An open list's
/// menu grows to show a long entry whole.
const DROP_DOWN_WIDTH: f32 = 300.0;

/// `current` moved `step` places within `0..len`, stopping at the ends.
pub fn next_index(current: usize, len: usize, step: i32) -> usize {
    if len == 0 {
        return 0;
    }
    (current as i64 + i64::from(step)).clamp(0, len as i64 - 1) as usize
}

/// The look of egui's own widgets on the event screen: the text fields, the
/// drop-down lists and their menus.
pub(super) fn style(style: &mut egui::Style) {
    let visuals = &mut style.visuals;
    visuals.dark_mode = true;
    visuals.panel_fill = GROUND;
    visuals.window_fill = FIELD_FILL;
    visuals.window_stroke = Stroke::new(1.0, FIELD_BORDER);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.extreme_bg_color = FIELD_FILL;
    visuals.selection.bg_fill = FIELD_BORDER;
    visuals.selection.stroke = Stroke::new(1.0, IVORY);
    visuals.text_cursor.stroke = Stroke::new(2.0, IVORY);
    let widgets = &mut visuals.widgets;
    for (state, fill, border) in [
        (&mut widgets.inactive, FIELD_FILL, FIELD_BORDER),
        (&mut widgets.hovered, FIELD_HOVER, BUTTON_BORDER),
        (&mut widgets.active, FIELD_HOVER, BUTTON_BORDER),
        (&mut widgets.open, FIELD_FILL, BUTTON_BORDER),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, border);
        state.corner_radius = CornerRadius::same(8);
        state.fg_stroke = Stroke::new(1.5, IVORY);
        state.expansion = 0.0;
    }
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, IVORY);
    style.spacing.interact_size.y = ROW_HEIGHT;
    style.spacing.button_padding = vec2(12.0, 0.0);
}

/// One row of the form: its label in the label column, then its field.
pub(super) fn form_row<R>(ui: &mut Ui, name: &str, field: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let (_, rect) = ui.allocate_space(vec2(LABEL_WIDTH, ROW_HEIGHT));
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            name,
            font(21.0),
            IVORY,
        );
        ui.add_space(LABEL_GAP);
        field(ui)
    })
    .inner
}

/// A note, warning or error under a row, lined up with the fields.
pub(super) fn message(ui: &mut Ui, text: &str, color: Color32) {
    let indent = LABEL_WIDTH + LABEL_GAP;
    let width = (ui.available_width() - indent).clamp(120.0, 520.0);
    let galley = ui
        .painter()
        .layout(text.to_string(), font(16.0), color, width);
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), galley.size().y + 6.0));
    ui.painter()
        .galley(pos2(rect.left() + indent, rect.top() + 6.0), galley, color);
}

pub(super) fn text_width(ui: &Ui, text: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_string(), font(size), IVORY)
        .size()
        .x
}

/// A drop-down list [`DROP_DOWN_WIDTH`] wide showing the `chosen` entry's
/// label, cut short with "…" when it does not fit. `entries` gives the
/// entries in order; its argument is true on the frame the list opens, so
/// they can be read again first. Returns the entry picked with the pointer,
/// or with ArrowUp or ArrowDown on the focused, closed list.
pub(super) fn drop_down<T: Clone + PartialEq>(
    ui: &mut Ui,
    id_salt: &str,
    chosen: &T,
    label: impl Fn(&T) -> String,
    mut entries: impl FnMut(bool) -> Vec<T>,
) -> Option<T> {
    let ctx = ui.ctx().clone();
    // Whether the list showed on the last frame.
    let shown_id = ui.make_persistent_id((id_salt, "list shown"));
    let was_shown = ctx.data(|data| data.get_temp::<bool>(shown_id).unwrap_or(false));
    let mut picked: Option<(T, bool)> = None;
    // `ComboBox::width` is only the least width; a child as wide as the list
    // makes its text truncate instead of widening it.
    let size = vec2(DROP_DOWN_WIDTH, ROW_HEIGHT);
    let output = ui
        .allocate_ui(size, |ui| {
            ComboBox::from_id_salt(id_salt)
                .width(DROP_DOWN_WIDTH)
                .height(6.0 * ROW_HEIGHT)
                .truncate()
                .selected_text(RichText::new(label(chosen)).size(20.0).color(IVORY))
                .show_ui(ui, |ui| {
                    for entry in entries(!was_shown) {
                        let text = RichText::new(label(&entry)).size(20.0);
                        let item = ui.selectable_label(entry == *chosen, text);
                        if item.clicked() {
                            picked = Some((entry, item.has_focus()));
                            ui.close();
                        }
                    }
                })
        })
        .inner;
    ctx.data_mut(|data| data.insert_temp(shown_id, output.inner.is_some()));
    let button = output.response;
    // Esc closes the list, and egui drops the keyboard focus with it. Keep
    // the focus on the list, as browsers do, so the arrows still pick.
    if output.inner.is_some()
        && !ComboBox::is_open(&ctx, button.id)
        && ctx.input(|i| i.key_pressed(Key::Escape))
    {
        button.request_focus();
    }
    focus_outline(ui.painter(), &button, 8.0);
    if picked.is_none()
        && button.has_focus()
        && !ComboBox::is_open(&ctx, button.id)
        && let Some(step) = arrow_step(&ctx, Key::ArrowUp, Key::ArrowDown)
    {
        let entries = entries(false);
        let current = entries
            .iter()
            .position(|entry| entry == chosen)
            .unwrap_or(0);
        picked = entries
            .get(next_index(current, entries.len(), step))
            .map(|entry| (entry.clone(), true));
    }
    let (choice, by_keyboard) = picked?;
    if by_keyboard {
        button.request_focus();
    }
    Some(choice)
}

/// A button beside a field, as high as the row and as wide as its text at 18.
pub(super) fn side_button(ui: &mut Ui, id_salt: &str, text: &str) -> Response {
    let (_, rect) = ui.allocate_space(vec2(text_width(ui, text, 18.0) + 32.0, ROW_HEIGHT));
    let id = ui.make_persistent_id(id_salt);
    outline_button(ui, rect, id, text, 18.0, 8.0)
}

/// A button with a thin bronze border and no fill.
pub(super) fn outline_button(
    ui: &Ui,
    rect: Rect,
    id: Id,
    text: &str,
    size: f32,
    corner: f32,
) -> Response {
    outline_button_enabled(ui, rect, id, text, size, corner, true)
}

/// [`outline_button`] that can be off: then it takes no click, has no hover
/// fill and its text is dimmed.
pub(super) fn outline_button_enabled(
    ui: &Ui,
    rect: Rect,
    id: Id,
    text: &str,
    size: f32,
    corner: f32,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    let fill = if enabled && response.hovered() {
        FIELD_HOVER
    } else {
        Color32::TRANSPARENT
    };
    let color = if enabled {
        IVORY
    } else {
        IVORY.gamma_multiply(0.4)
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        corner,
        fill,
        Stroke::new(1.0, BUTTON_BORDER),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font(size),
        color,
    );
    focus_outline(painter, &response, corner);
    response
}

/// A gold button with dark text, such as "Comenzar evento": a lighter gold
/// when hovered; when off, dimmed and without a click.
pub(super) fn gold_button(
    ui: &Ui,
    rect: Rect,
    id: Id,
    text: &str,
    size: f32,
    enabled: bool,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    let fill = match (enabled, response.hovered()) {
        (false, _) => GOLD.gamma_multiply(0.4),
        (true, true) => Color32::from_rgb(0xD4, 0xB2, 0x62),
        (true, false) => GOLD,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font(size),
        GROUND,
    );
    focus_outline(painter, &response, 10.0);
    response
}

/// A row of round buttons, the chosen one ringed in ivory. Returns the item
/// clicked, or the one ArrowLeft or ArrowRight moved to from a focused button.
pub(super) fn choice_row<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    items: &[T],
    chosen: T,
    look: impl Fn(T) -> (&'static str, Color32, Option<Color32>),
) -> Option<T> {
    let mut picked = None;
    for (index, &item) in items.iter().enumerate() {
        if index > 0 {
            ui.add_space(12.0);
        }
        let (text, dot, ring) = look(item);
        let id = ui.make_persistent_id((name, index));
        let response = round_button(ui, id, text, dot, ring, item == chosen);
        if response.clicked() {
            picked = Some(item);
        }
        if response.has_focus()
            && let Some(step) = arrow_step(ui.ctx(), Key::ArrowLeft, Key::ArrowRight)
        {
            let next = next_index(index, items.len(), step);
            let next_id = ui.make_persistent_id((name, next));
            ui.memory_mut(|memory| memory.request_focus(next_id));
            picked = Some(items[next]);
        }
    }
    picked
}

/// A pill 44 high with a dot of the item's color and its name.
fn round_button(
    ui: &mut Ui,
    id: Id,
    text: &str,
    dot: Color32,
    ring: Option<Color32>,
    chosen: bool,
) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font(20.0), IVORY);
    // Border and padding come to 11 before the dot and 17 after the text,
    // whichever border the button has.
    let size = vec2(11.0 + 24.0 + 10.0 + galley.size().x + 17.0, ROW_HEIGHT);
    let (_, rect) = ui.allocate_space(size);
    let response = ui.interact(rect, id, Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 22.0, FIELD_HOVER);
    }
    let border = if chosen {
        Stroke::new(3.0, IVORY)
    } else {
        Stroke::new(1.0, FIELD_BORDER)
    };
    painter.rect_stroke(rect, 22.0, border, StrokeKind::Inside);
    let center = pos2(rect.left() + 11.0 + 12.0, rect.center().y);
    painter.circle_filled(center, 12.0, dot);
    if let Some(ring) = ring {
        painter.circle_stroke(center, 11.5, Stroke::new(1.0, ring));
    }
    let text_pos = pos2(
        center.x + 12.0 + 10.0,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_pos, galley, IVORY);
    focus_outline(painter, &response, 22.0);
    response
}

/// The keyboard focus: a gold outline 3 wide, 2 outside the widget.
pub(super) fn focus_outline(painter: &Painter, response: &Response, corner: f32) {
    if response.has_focus() {
        painter.rect_stroke(
            response.rect.expand(2.0),
            corner + 2.0,
            Stroke::new(3.0, FOCUS),
            StrokeKind::Outside,
        );
    }
}

/// -1 for `back`, 1 for `forward`, if one was pressed without modifiers. The
/// key is used up, and egui does not move the focus with it.
fn arrow_step(ctx: &egui::Context, back: Key, forward: Key) -> Option<i32> {
    let step = ctx.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, back) {
            Some(-1)
        } else if input.consume_key(Modifiers::NONE, forward) {
            Some(1)
        } else {
            None
        }
    })?;
    ctx.memory_mut(|memory| memory.move_focus(FocusDirection::None));
    Some(step)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_move_within_the_list() {
        assert_eq!(
            (
                next_index(0, 3, -1),
                next_index(0, 3, 1),
                next_index(2, 3, 1),
                next_index(0, 0, 1)
            ),
            (0, 1, 2, 0)
        );
    }
}
