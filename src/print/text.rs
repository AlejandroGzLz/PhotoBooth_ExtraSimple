//! The event text on the print: shaping, fitting and drawing in Crimson Pro.

use image::RgbImage;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use vello_cpu::kurbo::{Affine, BezPath};

use crate::print::layout::Slot;

/// Crimson Pro (SIL Open Font License, see `assets/fonts/OFL.txt`).
#[allow(dead_code)] // used from Task 12
pub const FONT: &[u8] = include_bytes!("../../assets/fonts/CrimsonPro.ttf");

/// The bottom of every line box, in font units. The font's descender is -220,
/// but `j` reaches -231 (and `g`, `y`, `¡`, `¿`, brackets -229), so a line
/// box that ended at -220 would clip them. The Spanish letters and punctuation
/// all stay above -231.
const LINE_BOTTOM: f32 = -231.0;

/// Pixels between two lines of text.
pub const LINE_GAP: u32 = 10;

/// Below this size (pixels per em) a line is hard to read on the print.
#[allow(dead_code)] // used from Task 15
pub const MIN_READABLE_SIZE: f32 = 32.0;

/// One line of text, sized to fit its area.
#[derive(Debug, Clone, PartialEq)]
pub struct FittedLine {
    pub text: String,
    /// Pixels per em.
    pub size: f32,
    pub area: Slot,
}

/// A shaped line, in font units.
struct Shaped {
    /// Glyph id and x position.
    glyphs: Vec<(GlyphId, i32)>,
    /// Left and right edge of the ink; both 0 when nothing is drawn.
    ink: (f32, f32),
}

impl Shaped {
    fn ink_width(&self) -> f32 {
        self.ink.1 - self.ink.0
    }
}

fn font_ref() -> FontRef<'static> {
    FontRef::new(FONT).expect("the embedded font is valid")
}

fn shape(text: &str) -> Shaped {
    let font = harfrust::Font::new(harfrust::font::Blob::from(FONT), 0)
        .expect("the embedded font is valid");
    let shaper_font = harfrust::ShaperFont::new(&font);
    let mut buffer = harfrust::Buffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    harfrust::shape(&shaper_font, &mut buffer, harfrust::ShapeOptions::new())
        .expect("the embedded font can shape text");

    let font = font_ref();
    let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    let mut x = 0;
    let mut glyphs = Vec::new();
    let mut ink: Option<(f32, f32)> = None;
    for (info, position) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
        let glyph = GlyphId::new(info.glyph_id);
        let at = x + position.x_offset;
        glyphs.push((glyph, at));
        x += position.x_advance;
        if let Some(bounds) = metrics.bounds(glyph)
            && bounds.x_max > bounds.x_min
        {
            let (left, right) = (bounds.x_min + at as f32, bounds.x_max + at as f32);
            ink = Some(match ink {
                Some((l, r)) => (l.min(left), r.max(right)),
                None => (left, right),
            });
        }
    }
    Shaped {
        glyphs,
        ink: ink.unwrap_or((0.0, 0.0)),
    }
}

/// The characters the font has no glyph for (whitespace excepted), each once,
/// in order.
pub fn missing_chars(text: &str) -> Vec<char> {
    let charmap = font_ref().charmap();
    let mut missing = Vec::new();
    for c in text.chars() {
        if !c.is_whitespace() && charmap.map(c).is_none() && !missing.contains(&c) {
            missing.push(c);
        }
    }
    missing
}

/// Where each of `count` lines goes in the text box: the whole box for one, two
/// halves with `LINE_GAP` between them for two.
pub fn line_areas(text_box: Slot, count: usize) -> Vec<Slot> {
    match count {
        0 => Vec::new(),
        1 => vec![text_box],
        _ => {
            let height = text_box.height.saturating_sub(LINE_GAP) / 2;
            (0..count as u32)
                .map(|i| Slot {
                    y: text_box.y + i * (height + LINE_GAP),
                    height,
                    ..text_box
                })
                .collect()
        }
    }
}

/// The width of the shaped ink of `text` at `size` pixels per em.
pub fn line_width(text: &str, size: f32) -> f32 {
    let upm = font_ref()
        .metrics(Size::unscaled(), LocationRef::default())
        .units_per_em as f32;
    shape(text).ink_width() * size / upm
}

/// Removes characters the font cannot draw, trims, drops lines left empty and
/// sizes each remaining line to the largest whole size that fits its area.
#[allow(dead_code)] // used from Task 5
pub fn fit_lines(lines: &[String], text_box: Slot) -> Vec<FittedLine> {
    let font = font_ref();
    let metrics = font.metrics(Size::unscaled(), LocationRef::default());
    let upm = metrics.units_per_em as f32;
    let line_box = metrics.ascent - LINE_BOTTOM;

    let texts: Vec<String> = lines
        .iter()
        .map(|line| {
            let missing = missing_chars(line);
            let kept: String = line.chars().filter(|c| !missing.contains(c)).collect();
            kept.trim().to_string()
        })
        .filter(|text| !text.is_empty())
        .collect();

    let areas = line_areas(text_box, texts.len());
    texts
        .into_iter()
        .zip(areas)
        .map(|(text, area)| {
            let by_height = area.height as f32 * upm / line_box;
            let em_width = line_width(&text, 1.0);
            let by_width = if em_width > 0.0 {
                area.width as f32 / em_width
            } else {
                f32::MAX
            };
            FittedLine {
                size: by_height.min(by_width).floor(),
                text,
                area,
            }
        })
        .collect()
}

/// Draws a skrifa outline as a `kurbo` path, flipping y and moving it right.
struct Pen<'a> {
    path: &'a mut BezPath,
    dx: f64,
}

impl Pen<'_> {
    fn point(&self, x: f32, y: f32) -> (f64, f64) {
        (x as f64 + self.dx, -(y as f64))
    }
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.path.move_to(p);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.point(x, y);
        self.path.line_to(p);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let (c, p) = (self.point(cx0, cy0), self.point(x, y));
        self.path.quad_to(c, p);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (c0, c1, p) = (self.point(cx0, cy0), self.point(cx1, cy1), self.point(x, y));
        self.path.curve_to(c0, c1, p);
    }
    fn close(&mut self) {
        self.path.close_path();
    }
}

/// Draws the lines in `color`, each centered in its area. Nothing outside the
/// areas changes.
#[allow(dead_code)] // used from Task 5
pub fn draw_lines(image: &mut RgbImage, lines: &[FittedLine], color: [u8; 3]) {
    let font = font_ref();
    let metrics = font.metrics(Size::unscaled(), LocationRef::default());
    let upm = metrics.units_per_em as f32;
    let outlines = font.outline_glyphs();

    for line in lines {
        let area = line.area;
        let (Ok(width), Ok(height)) = (u16::try_from(area.width), u16::try_from(area.height))
        else {
            continue;
        };
        if line.size < 1.0 || width == 0 || height == 0 {
            continue;
        }
        let scale = line.size / upm;
        let shaped = shape(&line.text);

        let mut path = BezPath::new();
        for (glyph, at) in &shaped.glyphs {
            if let Some(outline) = outlines.get(*glyph) {
                let mut pen = Pen {
                    path: &mut path,
                    dx: (*at as f32 * scale) as f64,
                };
                let settings = DrawSettings::unhinted(Size::new(line.size), LocationRef::default());
                if outline.draw(settings, &mut pen).is_err() {
                    log::warn!("could not draw a letter of the event text");
                }
            }
        }

        // The ink is centered horizontally; the font's line box vertically.
        let left = (area.width as f32 - shaped.ink_width() * scale) / 2.0 - shaped.ink.0 * scale;
        let line_box = (metrics.ascent - LINE_BOTTOM) * scale;
        let baseline = (area.height as f32 - line_box) / 2.0 + metrics.ascent * scale;

        let mut context = vello_cpu::RenderContext::new_with(
            width,
            height,
            vello_cpu::RenderSettings {
                num_threads: 0,
                ..Default::default()
            },
        );
        context.set_transform(Affine::translate((left as f64, baseline as f64)));
        context.set_paint(vello_cpu::color::OpaqueColor::<vello_cpu::color::Srgb>::WHITE);
        context.fill_path(&path);
        let mut pixmap = vello_cpu::Pixmap::new(width, height);
        let mut resources = vello_cpu::Resources::new();
        context.flush();
        context.render(&mut pixmap, &mut resources);

        for (n, pixel) in pixmap
            .data_as_u8_slice()
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
        {
            let alpha = pixel[3] as u32;
            if alpha == 0 {
                continue;
            }
            let x = area.x + n as u32 % width as u32;
            let y = area.y + n as u32 / width as u32;
            if x >= image.width() || y >= image.height() {
                continue;
            }
            let target = image.get_pixel_mut(x, y);
            for (channel, ink) in target.0.iter_mut().zip(color) {
                *channel =
                    ((*channel as u32 * (255 - alpha) + ink as u32 * alpha + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn text_box() -> Slot {
        Slot {
            x: 108,
            y: 1385,
            width: 380,
            height: 168,
        }
    }

    #[test]
    fn one_line_gets_the_whole_box_two_lines_split_it_with_a_gap() {
        assert_eq!(line_areas(text_box(), 0), vec![]);
        assert_eq!(line_areas(text_box(), 1), vec![text_box()]);
        assert_eq!(
            line_areas(text_box(), 2),
            vec![
                Slot {
                    x: 108,
                    y: 1385,
                    width: 380,
                    height: 79
                },
                Slot {
                    x: 108,
                    y: 1474,
                    width: 380,
                    height: 79
                }
            ]
        );
    }

    #[test]
    fn a_short_line_is_limited_by_the_box_height() {
        let fitted = fit_lines(&["Ana".into()], text_box());
        // 168 px × 1024 / (918 + 231) = 149.7
        assert_eq!(
            fitted,
            vec![FittedLine {
                text: "Ana".into(),
                size: 149.0,
                area: text_box()
            }]
        );
    }

    #[test]
    fn two_short_lines_are_limited_by_their_halves() {
        let fitted = fit_lines(&["Ana".into(), "Luis".into()], text_box());
        assert_eq!(
            fitted.iter().map(|l| l.size).collect::<Vec<_>>(),
            [70.0, 70.0]
        ); // 79 × 1024 / 1149 = 70.4
    }

    #[test]
    fn a_long_line_is_limited_by_the_box_width() {
        let text = "Boda de Ana y Luis";
        let fitted = &fit_lines(&[text.into()], text_box())[0];
        assert_eq!(fitted.size, 51.0); // ink 45..7593 units: 380 × 1024 / 7548 = 51.6
        assert!(line_width(text, fitted.size) <= 380.0);
        assert!(line_width(text, fitted.size + 1.0) > 380.0);
    }

    #[test]
    fn longer_text_never_gets_a_larger_size() {
        let mut previous = f32::MAX;
        for text in [
            "V",
            "Va",
            "Val",
            "Vale",
            "Valentina",
            "Valentina y",
            "Valentina y Fernando",
            "Valentina y Fernando 2026",
        ] {
            let size = fit_lines(&[text.into()], text_box())[0].size;
            assert!(size <= previous, "{text}: {size} > {previous}");
            previous = size;
        }
    }

    #[test]
    fn drawing_never_changes_a_pixel_outside_the_boxes() {
        let mut image = RgbImage::from_pixel(1200, 1800, Rgb([255, 255, 255]));
        let boxes = crate::print::layout::text_boxes(1200, 1800);
        for b in boxes {
            let lines = fit_lines(
                &["Valentina".into(), "Mis XV Años, ¡qué fiesta! jg".into()],
                b,
            );
            draw_lines(&mut image, &lines, [0x3B, 0x3B, 0x3B]);
        }
        let inside = |x: u32, y: u32, b: &Slot| {
            x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height
        };
        for (x, y, p) in image.enumerate_pixels() {
            if !boxes.iter().any(|b| inside(x, y, b)) {
                assert_eq!(p.0, [255, 255, 255], "({x}, {y})");
            }
        }
        for b in &boxes {
            assert!(
                image
                    .enumerate_pixels()
                    .any(|(x, y, p)| inside(x, y, b) && p.0 != [255, 255, 255])
            );
        }
    }

    #[test]
    fn ink_is_centered_horizontally_within_two_pixels() {
        let area = Slot {
            x: 100,
            y: 50,
            width: 380,
            height: 168,
        };
        for text in ["Ana", "Valentina", "Mis XV Años", "jy", "Fernando"] {
            let mut image = RgbImage::from_pixel(600, 300, Rgb([255, 255, 255]));
            draw_lines(&mut image, &fit_lines(&[text.into()], area), [0, 0, 0]);
            let inked: Vec<u32> = image
                .enumerate_pixels()
                .filter(|(_, _, p)| p.0 != [255, 255, 255])
                .map(|(x, _, _)| x)
                .collect();
            let (left, right) = (*inked.iter().min().unwrap(), *inked.iter().max().unwrap());
            let (margin_left, margin_right) = (left - area.x, area.x + area.width - 1 - right);
            assert!(
                margin_left.abs_diff(margin_right) <= 2,
                "{text}: {margin_left} vs {margin_right}"
            );
        }
    }

    #[test]
    fn the_font_line_box_is_centered_vertically() {
        // Size 149: the line box is 1149 × 149 / 1024 = 167.2 px; the baseline is 0.4 + 918 × 149 / 1024 = 134.0 px down.
        let area = Slot {
            x: 0,
            y: 0,
            width: 380,
            height: 168,
        };
        let mut image = RgbImage::from_pixel(380, 168, Rgb([255, 255, 255]));
        draw_lines(&mut image, &fit_lines(&["Ana".into()], area), [0, 0, 0]);
        let bottom = image
            .enumerate_pixels()
            .filter(|(_, _, p)| p.0[0] < 128)
            .map(|(_, y, _)| y)
            .max()
            .unwrap();
        assert!((bottom as f32 - 134.0).abs() <= 2.0, "{bottom}");
    }

    #[test]
    fn a_line_limited_by_width_is_centered_vertically() {
        // Long enough to be limited by the width, and no descenders, so the ink ends at the baseline.
        let area = Slot {
            x: 0,
            y: 0,
            width: 380,
            height: 168,
        };
        let fitted = fit_lines(&["Valentina Hernandez".into()], area);
        let size = fitted[0].size;
        assert!(size < 100.0, "{size}");
        let baseline = (168.0 - 1149.0 * size / 1024.0) / 2.0 + 918.0 * size / 1024.0;
        let mut image = RgbImage::from_pixel(380, 168, Rgb([255, 255, 255]));
        draw_lines(&mut image, &fitted, [0, 0, 0]);
        let bottom = image
            .enumerate_pixels()
            .filter(|(_, _, p)| p.0[0] < 128)
            .map(|(_, y, _)| y)
            .max()
            .unwrap();
        assert!(
            (bottom as f32 - baseline).abs() <= 2.0,
            "{bottom} vs {baseline}"
        );
    }

    #[test]
    fn descenders_are_not_cut_off() {
        // The same line drawn in an area 40 px taller sits exactly 20 px lower, so its ink must be the same.
        let ink = |line: &FittedLine| {
            let mut image = RgbImage::from_pixel(400, 300, Rgb([255, 255, 255]));
            draw_lines(&mut image, std::slice::from_ref(line), [0, 0, 0]);
            image.pixels().filter(|p| p.0 != [255, 255, 255]).count()
        };
        let cases: [&[&str]; 5] = [
            &["jg"],
            &["Gaby"],
            &["¡Hola!"],
            &["¿Qué?"],
            &["Ana", "Santiago"],
        ];
        for texts in cases {
            let texts: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
            for fitted in fit_lines(
                &texts,
                Slot {
                    x: 0,
                    y: 0,
                    width: 380,
                    height: 168,
                },
            ) {
                let taller = FittedLine {
                    area: Slot {
                        height: fitted.area.height + 40,
                        ..fitted.area
                    },
                    ..fitted.clone()
                };
                assert_eq!(ink(&fitted), ink(&taller), "{}", fitted.text);
            }
        }
    }

    #[test]
    fn the_line_box_holds_every_spanish_character() {
        let font = font_ref();
        let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
        let ascent = font
            .metrics(Size::unscaled(), LocationRef::default())
            .ascent;
        let text = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZáéíóúüñÁÉÍÓÚÜÑ0123456789.,;:¡!¿?'\"()-&@";
        for c in text.chars() {
            let glyph = font
                .charmap()
                .map(c)
                .unwrap_or_else(|| panic!("no glyph for {c}"));
            if let Some(bounds) = metrics.bounds(glyph) {
                assert!(bounds.y_min >= LINE_BOTTOM, "{c}: {}", bounds.y_min);
                assert!(bounds.y_max <= ascent, "{c}: {}", bounds.y_max);
            }
        }
    }

    #[test]
    fn missing_characters_are_reported_and_left_out() {
        assert_eq!(missing_chars("Ana 😀 y Luis 😀🎉"), ['😀', '🎉']);
        assert_eq!(
            missing_chars("Mis XV Años, ¡qué fiesta!"),
            Vec::<char>::new()
        );
        assert_eq!(fit_lines(&["Ana 😀".into()], text_box())[0].text, "Ana");
        let only_one = fit_lines(&["😀".into(), "Luis".into()], text_box());
        assert_eq!(only_one.len(), 1);
        assert_eq!(
            (only_one[0].text.as_str(), only_one[0].area),
            ("Luis", text_box())
        );
    }
}
