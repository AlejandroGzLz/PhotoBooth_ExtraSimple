//! The window: how it opens, what leaving fullscreen asks for, the log line
//! that says what it is, and the tap rules.

use std::sync::Arc;

use eframe::egui::{self, Vec2, vec2};

/// The size of the window when it is not fullscreen, in pixels.
pub const WINDOWED_SIZE: Vec2 = vec2(1280.0, 720.0);

/// A tap that slides this many points still counts as a click (egui's own is 6).
pub const MAX_CLICK_DIST: f32 = 14.0;

/// A tap that lasts this many seconds still counts as a click (egui's own is 0.8).
pub const MAX_CLICK_DURATION: f64 = 3.0;

/// The window's icon: the camera on the red square, 256 pixels. If the file
/// inside the program cannot be read, the window gets no icon of its own
/// (never egui's).
pub fn window_icon() -> Arc<egui::IconData> {
    match eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")) {
        Ok(icon) => Arc::new(icon),
        Err(err) => {
            log::warn!("The window icon could not be read: {err}");
            Arc::new(egui::IconData::default())
        }
    }
}

/// The window's first settings. A fullscreen window gets no inner size: on
/// Windows the size shrinks it.
pub fn viewport(fullscreen: bool) -> egui::ViewportBuilder {
    let builder = egui::ViewportBuilder::default()
        .with_title("PhotoBooth")
        .with_icon(window_icon())
        .with_fullscreen(fullscreen);
    if fullscreen {
        builder
    } else {
        builder.with_inner_size(WINDOWED_SIZE)
    }
}

/// What F11 sends. `fullscreen` is the window's state now. Leaving asks for
/// 1280 x 720 pixels, which are `WINDOWED_SIZE / zoom` points.
pub fn fullscreen_commands(fullscreen: bool, zoom: f32) -> Vec<egui::ViewportCommand> {
    if fullscreen {
        vec![
            egui::ViewportCommand::Fullscreen(false),
            egui::ViewportCommand::InnerSize(WINDOWED_SIZE / zoom),
        ]
    } else {
        vec![egui::ViewportCommand::Fullscreen(true)]
    }
}

/// The log line that says what the window is.
pub fn window_line(size_px: Vec2, fullscreen: bool) -> String {
    format!(
        "Window: {} x {} pixels, {}",
        size_px.x.round(),
        size_px.y.round(),
        if fullscreen { "fullscreen" } else { "windowed" }
    )
}

/// Makes a tap forgive a sloppy finger: a bigger slide and a longer hold
/// still count as a click.
pub fn loosen_taps(ctx: &egui::Context) {
    ctx.options_mut(|o| {
        o.input_options.max_click_dist = MAX_CLICK_DIST;
        o.input_options.max_click_duration = MAX_CLICK_DURATION;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, Rect, pos2};

    #[test]
    fn fullscreen_opens_without_an_inner_size() {
        let full = viewport(true);
        assert_eq!((full.fullscreen, full.inner_size), (Some(true), None));
        assert_eq!(full.title.as_deref(), Some("PhotoBooth"));
        let windowed = viewport(false);
        assert_eq!(
            (windowed.fullscreen, windowed.inner_size),
            (Some(false), Some(vec2(1280.0, 720.0)))
        );
    }

    #[test]
    fn the_icon_file_holds_eight_sizes() {
        let ico: &[u8] = include_bytes!("../../assets/icon.ico");
        assert_eq!(&ico[..4], &[0, 0, 1, 0]);
        let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
        let mut sizes = vec![];
        for entry in ico[6..6 + 16 * count].chunks(16) {
            let size = if entry[0] == 0 {
                256
            } else {
                u32::from(entry[0])
            };
            let length = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
            let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
            let image = image::load_from_memory(&ico[offset..offset + length]).unwrap();
            assert_eq!((image.width(), image.height()), (size, size));
            sizes.push(size);
        }
        assert_eq!(sizes, [16, 20, 24, 32, 40, 48, 64, 256]);
    }

    #[test]
    fn the_window_icon_is_256_pixels() {
        let icon = window_icon();
        assert_eq!(
            (icon.width, icon.height, icon.rgba.len()),
            (256, 256, 256 * 256 * 4)
        );
        // Transparent outside the rounded square, solid in the middle.
        assert_eq!(icon.rgba[3], 0);
        assert_eq!(icon.rgba[(128 * 256 + 128) * 4 + 3], 255);
        assert!(viewport(true).icon.is_some());
    }

    #[test]
    fn leaving_fullscreen_asks_for_1280_by_720_pixels() {
        use egui::ViewportCommand::{Fullscreen, InnerSize};
        // On the booth the zoom is 1.5: 853.3 × 480 points are 1280 × 720 pixels.
        assert_eq!(
            fullscreen_commands(true, 1.5),
            vec![
                Fullscreen(false),
                InnerSize(vec2(1280.0 / 1.5, 720.0 / 1.5))
            ]
        );
        assert_eq!(
            fullscreen_commands(true, 1.0),
            vec![Fullscreen(false), InnerSize(vec2(1280.0, 720.0))]
        );
        assert_eq!(fullscreen_commands(false, 1.5), vec![Fullscreen(true)]);
    }

    #[test]
    fn the_log_says_what_the_window_is() {
        assert_eq!(
            window_line(vec2(1920.0, 1080.0), true),
            "Window: 1920 x 1080 pixels, fullscreen"
        );
        assert_eq!(
            window_line(vec2(1279.6, 720.2), false),
            "Window: 1280 x 720 pixels, windowed"
        );
    }

    /// Whether a button is clicked by a press at its center that slides `slide`
    /// points to the right and lets go there `hold` seconds later, in a new
    /// context with the program's tap rules (`loose`) or egui's own.
    fn tapped(loose: bool, slide: f32, hold: f64) -> bool {
        let ctx = egui::Context::default();
        if loose {
            loosen_taps(&ctx);
        }
        let button = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 100.0));
        let (from, to) = (button.center(), button.center() + vec2(slide, 0.0));
        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let frames = [
            (0.0, egui::Event::PointerMoved(from)),
            (0.0, press(from, true)),
            (hold / 2.0, egui::Event::PointerMoved(to)),
            (hold, press(to, false)),
        ];
        let mut clicked = false;
        for (time, event) in frames {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))),
                time: Some(time),
                events: vec![event],
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                clicked |= ui
                    .put(button, egui::Button::new("Comenzar evento"))
                    .clicked();
            })
            .drop_without_applying_deltas();
        }
        clicked
    }

    #[test]
    fn taps_forgive_a_slide_and_a_long_hold() {
        let ctx = egui::Context::default();
        loosen_taps(&ctx);
        ctx.options(|o| {
            assert_eq!(
                (
                    o.input_options.max_click_dist,
                    o.input_options.max_click_duration
                ),
                (14.0, 3.0)
            )
        });
        assert!(tapped(true, 10.0, 0.1));
        assert!(tapped(true, 0.0, 2.0));
        assert!(tapped(true, 10.0, 2.0));
        // egui's own rules would not count them.
        assert!(tapped(false, 0.0, 0.1));
        assert!(!tapped(false, 10.0, 0.1));
        assert!(!tapped(false, 0.0, 2.0));
    }
}
