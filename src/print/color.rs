//! The color of the print: four values per printer and the adjustment of the
//! image that goes to a chosen printer.

use std::borrow::Cow;
use std::fmt;

use image::RgbImage;

/// How much one touch of the buttons moves a value.
pub const COLOR_STEP: i32 = 5;
/// The largest value, up or down.
pub const MAX_COLOR: i32 = 50;

/// The four things the operator can push, in the order of the page's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adjustment {
    Saturation,
    Cyan,
    Magenta,
    Yellow,
}

impl Adjustment {
    pub const ALL: [Adjustment; 4] = [
        Adjustment::Saturation,
        Adjustment::Cyan,
        Adjustment::Magenta,
        Adjustment::Yellow,
    ];

    /// The key in the file and the word in the log.
    pub fn key(self) -> &'static str {
        match self {
            Adjustment::Saturation => "saturation",
            Adjustment::Cyan => "cyan",
            Adjustment::Magenta => "magenta",
            Adjustment::Yellow => "yellow",
        }
    }

    /// The name on the page.
    pub fn label(self) -> &'static str {
        match self {
            Adjustment::Saturation => "Saturación",
            Adjustment::Cyan => "Cian",
            Adjustment::Magenta => "Magenta",
            Adjustment::Yellow => "Amarillo",
        }
    }

    fn index(self) -> usize {
        match self {
            Adjustment::Saturation => 0,
            Adjustment::Cyan => 1,
            Adjustment::Magenta => 2,
            Adjustment::Yellow => 3,
        }
    }
}

/// A value as the booth keeps it: from -50 to 50 in steps of 5, halves away
/// from zero. `None` for NaN.
pub fn tidy_color(value: f64) -> Option<i32> {
    if value.is_nan() {
        return None;
    }
    let step = f64::from(COLOR_STEP);
    let clamped = value.clamp(-f64::from(MAX_COLOR), f64::from(MAX_COLOR));
    Some((clamped / step).round() as i32 * COLOR_STEP)
}

/// The four values of one printer; each is always a multiple of 5 within
/// plus or minus 50, and 0 means "as it is".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrintColors {
    values: [i32; 4],
}

impl PrintColors {
    pub fn get(&self, which: Adjustment) -> i32 {
        self.values[which.index()]
    }

    /// Moves a value by `steps` touches, stopping at the ends; returns it.
    pub fn step(&mut self, which: Adjustment, steps: i32) -> i32 {
        let moved = self
            .get(which)
            .saturating_add(steps.saturating_mul(COLOR_STEP))
            .clamp(-MAX_COLOR, MAX_COLOR);
        self.values[which.index()] = moved;
        moved
    }

    /// Keeps `value` tidied; `false`, changing nothing, for NaN.
    pub fn set(&mut self, which: Adjustment, value: f64) -> bool {
        match tidy_color(value) {
            Some(tidy) => {
                self.values[which.index()] = tidy;
                true
            }
            None => false,
        }
    }

    /// Whether all four are 0, so the print goes out as it is.
    pub fn is_neutral(&self) -> bool {
        self.values == [0; 4]
    }
}

impl fmt::Display for PrintColors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, which) in Adjustment::ALL.into_iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            match self.get(which) {
                0 => write!(f, "{} 0", which.key())?,
                v => write!(f, "{} {v:+}", which.key())?,
            }
        }
        Ok(())
    }
}

/// A value as the page shows it: "+15", "0", "−15" (the minus is U+2212).
pub fn color_text(value: i32) -> String {
    match value {
        0 => "0".to_string(),
        v if v > 0 => format!("+{v}"),
        v => format!("\u{2212}{}", -v),
    }
}

/// Whether the "−" and the "+" buttons are enabled at `value`.
pub fn color_buttons(value: i32) -> (bool, bool) {
    (value > -MAX_COLOR, value < MAX_COLOR)
}

/// A table that maps each 8-bit value through `255 * (x / 255)^gamma`, with
/// gamma 2^(value / 50): a positive value darkens the channel (more ink).
fn ink_table(value: i32) -> [u8; 256] {
    let gamma = 2f64.powf(f64::from(value) / 50.0);
    let mut table = [0u8; 256];
    for (x, out) in table.iter_mut().enumerate() {
        let mapped = 255.0 * (x as f64 / 255.0).powf(gamma);
        *out = mapped.round().clamp(0.0, 255.0) as u8;
    }
    table
}

/// The image as the printer should get it: saturation first, then the inks
/// (R for cyan, G for magenta, B for yellow). The image itself when all four
/// values are 0.
pub fn adjust<'a>(image: &'a RgbImage, colors: &PrintColors) -> Cow<'a, RgbImage> {
    if colors.is_neutral() {
        return Cow::Borrowed(image);
    }
    let k = 1.0 + f64::from(colors.get(Adjustment::Saturation)) / 100.0;
    let saturate = k != 1.0;
    let tables = [
        ink_table(colors.get(Adjustment::Cyan)),
        ink_table(colors.get(Adjustment::Magenta)),
        ink_table(colors.get(Adjustment::Yellow)),
    ];
    let mut out = image.clone();
    for pixel in out.pixels_mut() {
        let mut rgb = pixel.0;
        if saturate {
            let [r, g, b] = rgb.map(f64::from);
            let y = 0.299 * r + 0.587 * g + 0.114 * b;
            rgb = [r, g, b].map(|c| (y + (c - y) * k).round().clamp(0.0, 255.0) as u8);
        }
        for (channel, table) in rgb.iter_mut().zip(&tables) {
            *channel = table[usize::from(*channel)];
        }
        pixel.0 = rgb;
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    /// Colors with each of `values` set as the file would set them.
    fn with(values: &[(Adjustment, f64)]) -> PrintColors {
        let mut colors = PrintColors::default();
        for &(which, value) in values {
            assert!(colors.set(which, value));
        }
        colors
    }

    #[test]
    fn steps_are_fives_from_minus_50_to_50() {
        let mut colors = PrintColors::default();
        assert_eq!(
            [1, 1, -3, -20, -1, 30].map(|steps| colors.step(Adjustment::Yellow, steps)),
            [5, 10, -5, -50, -50, 50]
        );
        assert_eq!(
            Adjustment::ALL.map(|which| colors.get(which)),
            [0, 0, 0, 50]
        );
        assert!(PrintColors::default().is_neutral() && !colors.is_neutral());
    }

    #[test]
    fn values_are_kept_as_multiples_of_5_from_minus_50_to_50() {
        let read = [
            52.0,
            12.0,
            13.0,
            12.5,
            -12.5,
            -52.0,
            7.0,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        assert_eq!(
            read.map(tidy_color),
            [50, 10, 15, 15, -15, -50, 5, 50, -50].map(Some)
        );
        assert_eq!(tidy_color(f64::NAN), None);
        let mut colors = with(&[(Adjustment::Cyan, 12.5)]);
        assert!(!colors.set(Adjustment::Cyan, f64::NAN));
        assert_eq!(colors.get(Adjustment::Cyan), 15);
    }

    #[test]
    fn values_show_their_sign() {
        assert_eq!(
            [15, 0, -15, 50, -50].map(color_text),
            ["+15", "0", "\u{2212}15", "+50", "\u{2212}50"]
        );
        assert_eq!(
            [-50, -45, 0, 45, 50].map(color_buttons),
            [
                (false, true),
                (true, true),
                (true, true),
                (true, true),
                (true, false)
            ]
        );
    }

    #[test]
    fn the_log_and_the_page_name_the_four() {
        let colors = with(&[
            (Adjustment::Saturation, 10.0),
            (Adjustment::Magenta, -15.0),
            (Adjustment::Yellow, 15.0),
        ]);
        assert_eq!(
            colors.to_string(),
            "saturation +10, cyan 0, magenta -15, yellow +15"
        );
        assert_eq!(
            Adjustment::ALL.map(Adjustment::key),
            ["saturation", "cyan", "magenta", "yellow"]
        );
        assert_eq!(
            Adjustment::ALL.map(Adjustment::label),
            ["Saturación", "Cian", "Magenta", "Amarillo"]
        );
    }

    #[test]
    fn all_at_zero_sends_the_print_untouched() {
        let print = RgbImage::from_fn(3, 2, |x, y| Rgb([x as u8 * 90, y as u8 * 120, 7]));
        let sent = adjust(&print, &PrintColors::default());
        assert!(matches!(sent, Cow::Borrowed(_)));
        assert_eq!(*sent, print);
    }

    /// The values to set, a pixel and what it becomes.
    type Case<'a> = (&'a [(Adjustment, f64)], [u8; 3], [u8; 3]);

    #[test]
    fn the_designs_examples() {
        use Adjustment::{Cyan, Magenta, Saturation, Yellow};
        let cases: [Case; 8] = [
            (&[(Yellow, 50.0)], [128, 128, 128], [128, 128, 64]),
            (&[(Yellow, 10.0)], [128, 128, 128], [128, 128, 116]),
            (&[(Yellow, -50.0)], [128, 128, 128], [128, 128, 181]),
            (&[(Saturation, 50.0)], [200, 100, 100], [235, 85, 85]),
            (&[(Saturation, -50.0)], [200, 100, 100], [165, 115, 115]),
            (
                &[(Saturation, 10.0), (Yellow, 15.0)],
                [240, 210, 60],
                [244, 211, 31],
            ),
            (&[(Cyan, 50.0)], [128, 128, 128], [64, 128, 128]),
            (&[(Magenta, 50.0)], [128, 128, 128], [128, 64, 128]),
        ];
        for (values, pixel, expected) in cases {
            let print = RgbImage::from_pixel(1, 1, Rgb(pixel));
            assert_eq!(
                adjust(&print, &with(values)).get_pixel(0, 0).0,
                expected,
                "{values:?}"
            );
        }
    }

    #[test]
    fn black_white_and_grays_stay_under_every_value() {
        let grays = RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3]));
        let ends = RgbImage::from_fn(2, 1, |x, _| Rgb([if x == 0 { 0 } else { 255 }; 3]));
        for step in -10..=10 {
            let value = f64::from(step * 5);
            let saturation = with(&[(Adjustment::Saturation, value)]);
            assert_eq!(*adjust(&grays, &saturation), grays, "saturation {value}");
            let all = with(&Adjustment::ALL.map(|which| (which, value)));
            assert_eq!(*adjust(&ends, &all), ends, "all four at {value}");
        }
    }

    #[test]
    fn each_ink_changes_only_its_channel() {
        let print = RgbImage::from_fn(16, 16, |x, y| {
            Rgb([(x * 16) as u8, (y * 16) as u8, (x * 8 + y * 8) as u8])
        });
        let inks = [Adjustment::Cyan, Adjustment::Magenta, Adjustment::Yellow];
        for (channel, which) in inks.into_iter().enumerate() {
            let sent = adjust(&print, &with(&[(which, 25.0)]));
            for (before, after) in print.pixels().zip(sent.pixels()) {
                for other in (0..3).filter(|&c| c != channel) {
                    assert_eq!(after.0[other], before.0[other], "{which:?}");
                }
                assert!(
                    after.0[channel] <= before.0[channel],
                    "{which:?}: more ink is a darker value"
                );
            }
        }
    }

    #[test]
    fn vivid_colors_stop_at_the_ends_under_saturation() {
        // At +50 this red goes past 255, and its green and blue below 0.
        let print = RgbImage::from_pixel(1, 1, Rgb([240, 20, 20]));
        let sent = adjust(&print, &with(&[(Adjustment::Saturation, 50.0)]));
        assert_eq!(sent.get_pixel(0, 0).0, [255, 0, 0]);
    }
}
