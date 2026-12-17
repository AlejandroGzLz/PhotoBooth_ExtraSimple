//! The color of the print: seven values per printer and the adjustment of the
//! image that goes to a chosen printer.

use std::borrow::Cow;
use std::fmt;

use image::RgbImage;

/// How much one touch of the buttons moves a value.
pub const COLOR_STEP: i32 = 5;
/// The largest value, up or down.
pub const MAX_COLOR: i32 = 50;

/// The seven things the operator can push, in the order of the page's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adjustment {
    Saturation,
    Cyan,
    Magenta,
    Yellow,
    Brightness,
    Contrast,
    Shadows,
}

impl Adjustment {
    pub const ALL: [Adjustment; 7] = [
        Adjustment::Saturation,
        Adjustment::Cyan,
        Adjustment::Magenta,
        Adjustment::Yellow,
        Adjustment::Brightness,
        Adjustment::Contrast,
        Adjustment::Shadows,
    ];

    /// The key in the file and the word in the log.
    pub fn key(self) -> &'static str {
        match self {
            Adjustment::Saturation => "saturation",
            Adjustment::Cyan => "cyan",
            Adjustment::Magenta => "magenta",
            Adjustment::Yellow => "yellow",
            Adjustment::Brightness => "brightness",
            Adjustment::Contrast => "contrast",
            Adjustment::Shadows => "shadows",
        }
    }

    /// The name on the page.
    pub fn label(self) -> &'static str {
        match self {
            Adjustment::Saturation => "Saturación",
            Adjustment::Cyan => "Cian",
            Adjustment::Magenta => "Magenta",
            Adjustment::Yellow => "Amarillo",
            Adjustment::Brightness => "Brillo",
            Adjustment::Contrast => "Contraste",
            Adjustment::Shadows => "Sombras",
        }
    }

    fn index(self) -> usize {
        match self {
            Adjustment::Saturation => 0,
            Adjustment::Cyan => 1,
            Adjustment::Magenta => 2,
            Adjustment::Yellow => 3,
            Adjustment::Brightness => 4,
            Adjustment::Contrast => 5,
            Adjustment::Shadows => 6,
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

/// The seven values of one printer; each is always a multiple of 5 within
/// plus or minus 50, and 0 means "as it is".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrintColors {
    values: [i32; 7],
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

    /// Whether all seven are 0, so the print goes out as it is.
    pub fn is_neutral(&self) -> bool {
        self.values == [0; 7]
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

/// A table that maps each 8-bit value of one channel through the three tones
/// and then the channel's ink, in `f64`, each step only when its own value is
/// not 0. Brightness b: x^(2^(-b/50)); contrast c, with a = 2^(c/50):
/// x^a / (x^a + (1-x)^a); shadows s: x - (s/50) x (1-x)^3; the ink v:
/// x^(2^(v/50)) (a positive ink value darkens the channel: more ink).
fn tone_table(ink: i32, brightness: i32, contrast: i32, shadows: i32) -> [u8; 256] {
    let mut table = [0u8; 256];
    for (value, out) in table.iter_mut().enumerate() {
        let mut x = value as f64 / 255.0;
        if brightness != 0 {
            x = x.powf(2f64.powf(-f64::from(brightness) / 50.0));
        }
        if contrast != 0 {
            let a = 2f64.powf(f64::from(contrast) / 50.0);
            let (high, low) = (x.powf(a), (1.0 - x).powf(a));
            x = high / (high + low);
        }
        if shadows != 0 {
            x -= f64::from(shadows) / 50.0 * x * (1.0 - x).powi(3);
        }
        let gamma = 2f64.powf(f64::from(ink) / 50.0);
        *out = (255.0 * x.powf(gamma)).round().clamp(0.0, 255.0) as u8;
    }
    table
}

/// The image as the printer should get it: saturation first, then, per
/// channel, brightness, contrast, shadows and the ink (R for cyan, G for
/// magenta, B for yellow). The image itself when all seven values are 0.
pub fn adjust<'a>(image: &'a RgbImage, colors: &PrintColors) -> Cow<'a, RgbImage> {
    if colors.is_neutral() {
        return Cow::Borrowed(image);
    }
    let k = 1.0 + f64::from(colors.get(Adjustment::Saturation)) / 100.0;
    let saturate = k != 1.0;
    let (brightness, contrast, shadows) = (
        colors.get(Adjustment::Brightness),
        colors.get(Adjustment::Contrast),
        colors.get(Adjustment::Shadows),
    );
    let tables = [Adjustment::Cyan, Adjustment::Magenta, Adjustment::Yellow]
        .map(|ink| tone_table(colors.get(ink), brightness, contrast, shadows));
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
            [0, 0, 0, 50, 0, 0, 0]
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
    fn the_log_and_the_page_name_the_seven() {
        use Adjustment::{Contrast, Magenta, Saturation, Shadows, Yellow};
        let colors = with(&[
            (Saturation, 10.0),
            (Magenta, -15.0),
            (Yellow, 15.0),
            (Contrast, 10.0),
            (Shadows, 20.0),
        ]);
        assert_eq!(
            colors.to_string(),
            "saturation +10, cyan 0, magenta -15, yellow +15, brightness 0, contrast +10, shadows +20"
        );
        assert_eq!(
            Adjustment::ALL.map(Adjustment::key),
            [
                "saturation",
                "cyan",
                "magenta",
                "yellow",
                "brightness",
                "contrast",
                "shadows"
            ]
        );
        assert_eq!(
            Adjustment::ALL.map(Adjustment::label),
            [
                "Saturación",
                "Cian",
                "Magenta",
                "Amarillo",
                "Brillo",
                "Contraste",
                "Sombras"
            ]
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
        use Adjustment::{Brightness, Contrast, Cyan, Magenta, Saturation, Shadows, Yellow};
        let cases: [Case; 21] = [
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
            (&[(Brightness, 50.0)], [128, 128, 128], [181, 181, 181]),
            (&[(Brightness, 10.0)], [128, 128, 128], [140, 140, 140]),
            (&[(Brightness, -50.0)], [128, 128, 128], [64, 64, 64]),
            (&[(Contrast, 50.0)], [64, 128, 191], [26, 128, 229]),
            (&[(Contrast, 20.0)], [64, 128, 191], [49, 128, 206]),
            (&[(Contrast, -50.0)], [64, 128, 191], [93, 128, 162]),
            (&[(Shadows, 50.0)], [25, 64, 128], [7, 37, 112]),
            (&[(Shadows, 20.0)], [25, 64, 128], [18, 53, 122]),
            (&[(Shadows, -50.0)], [25, 64, 128], [43, 91, 144]),
            (&[(Shadows, 50.0)], [191, 230, 250], [188, 230, 250]),
            (
                &[(Brightness, 10.0), (Contrast, 20.0), (Shadows, 20.0)],
                [40, 128, 200],
                [26, 139, 222],
            ),
            (
                &[(Shadows, 20.0), (Yellow, 15.0)],
                [40, 40, 40],
                [30, 30, 19],
            ),
            (
                &[(Saturation, 10.0), (Contrast, 20.0), (Yellow, 15.0)],
                [240, 210, 60],
                [251, 226, 19],
            ),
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
            assert_eq!(*adjust(&ends, &all), ends, "all seven at {value}");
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

    #[test]
    fn with_the_new_three_at_zero_the_inks_are_as_before() {
        let grays = RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3]));
        for step in -10..=10 {
            let value = step * 5;
            let inks = [Adjustment::Cyan, Adjustment::Magenta, Adjustment::Yellow];
            let sent = adjust(&grays, &with(&inks.map(|which| (which, f64::from(value)))));
            let gamma = 2f64.powf(f64::from(value) / 50.0);
            for (x, pixel) in sent.pixels().enumerate() {
                let before = (255.0 * (x as f64 / 255.0).powf(gamma)).round() as u8;
                assert_eq!(pixel.0, [before; 3], "inks at {value}, gray {x}");
            }
        }
    }

    #[test]
    fn the_tones_keep_black_white_and_the_order_of_the_grays() {
        let grays = RgbImage::from_fn(256, 1, |x, _| Rgb([x as u8; 3]));
        let rising = |sent: &RgbImage, what: &str| {
            let channels: Vec<[u8; 3]> = sent.pixels().map(|p| p.0).collect();
            assert_eq!((channels[0], channels[255]), ([0; 3], [255; 3]), "{what}");
            for pair in channels.windows(2) {
                assert!((0..3).all(|c| pair[0][c] <= pair[1][c]), "{what}: {pair:?}");
            }
            channels
        };
        for which in [
            Adjustment::Brightness,
            Adjustment::Contrast,
            Adjustment::Shadows,
        ] {
            for step in -10..=10 {
                let what = format!("{which:?} {}", step * 5);
                let sent = adjust(&grays, &with(&[(which, f64::from(step * 5))]));
                let channels = rising(&sent, &what);
                assert!(
                    channels.iter().all(|[r, g, b]| r == g && g == b),
                    "{what}: a gray stays gray"
                );
            }
        }
        for value in [-50.0, 50.0] {
            let all = with(&Adjustment::ALL.map(|which| (which, value)));
            rising(&adjust(&grays, &all), &format!("all seven at {value}"));
        }
    }
}
