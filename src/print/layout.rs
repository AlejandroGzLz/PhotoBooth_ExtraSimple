//! Print templates: the included design, finding the photo spots, and the
//! text boxes and decoration color that go with them.
//!
//! A template is an image whose photo spots are large boxes of one solid color
//! (like gray placeholder boxes). Spots at the same height form a row, and
//! every spot in a row shows the same photo: a 4x6 page with two identical
//! strips takes three photos, not six.

use std::path::Path;

use anyhow::{anyhow, bail};
use image::RgbImage;

/// A photo spot, in template pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The size the included template and the text boxes are designed for: 4x6
/// inches at 300 dpi.
#[allow(dead_code)] // used from Task 15
pub const DESIGN_SIZE: (u32, u32) = (1200, 1800);

/// Where the two lines of event text go, in a template of `DESIGN_SIZE`: one
/// box per strip.
#[allow(dead_code)] // used from Task 15
pub const TEXT_BOXES: [Slot; 2] = [
    Slot {
        x: 108,
        y: 1385,
        width: 380,
        height: 168,
    },
    Slot {
        x: 708,
        y: 1385,
        width: 380,
        height: 168,
    },
];

/// A point on the template's decorative line, in a template of `DESIGN_SIZE`.
#[allow(dead_code)] // used from Task 15
pub const COLOR_SAMPLE_AT: (u32, u32) = (298, 1372);

/// Half the width and height of the patch whose average is the decoration
/// color: 11 x 3 pixels.
#[allow(dead_code)] // used from Task 15
const COLOR_PATCH_RADIUS: (u32, u32) = (5, 1);

/// The template that ships inside the program.
pub const INCLUDED_TEMPLATE_PNG: &[u8] = include_bytes!("../../assets/print-template.png");

/// The text boxes for a template of `width` x `height` pixels.
#[allow(dead_code)] // used from Task 5
pub fn text_boxes(width: u32, height: u32) -> [Slot; 2] {
    TEXT_BOXES.map(|b| Slot {
        x: b.x * width / DESIGN_SIZE.0,
        y: b.y * height / DESIGN_SIZE.1,
        width: b.width * width / DESIGN_SIZE.0,
        height: b.height * height / DESIGN_SIZE.1,
    })
}

/// The color of the template's decoration: the average of a small patch
/// around `COLOR_SAMPLE_AT` (moved with the template's size, clamped to the
/// image).
#[allow(dead_code)] // used from Task 15
pub fn decoration_color(template: &RgbImage) -> [u8; 3] {
    let (width, height) = template.dimensions();
    let center_x = COLOR_SAMPLE_AT.0 * width / DESIGN_SIZE.0;
    let center_y = COLOR_SAMPLE_AT.1 * height / DESIGN_SIZE.1;
    let (radius_x, radius_y) = COLOR_PATCH_RADIUS;
    let xs = center_x.saturating_sub(radius_x)..=(center_x + radius_x).min(width - 1);
    let ys = center_y.saturating_sub(radius_y)..=(center_y + radius_y).min(height - 1);
    let mut sums = [0u64; 3];
    let mut count = 0u64;
    for y in ys {
        for x in xs.clone() {
            for (sum, value) in sums.iter_mut().zip(template.get_pixel(x, y).0) {
                *sum += u64::from(value);
            }
            count += 1;
        }
    }
    sums.map(|sum| ((sum + count / 2) / count) as u8)
}

/// Names of the template images directly in `dir` (`.png`, `.jpg`, `.jpeg`,
/// any case), sorted by name ignoring case. Empty when `dir` cannot be read.
#[allow(dead_code)] // used from Task 15
pub fn template_files(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| {
            Path::new(name).extension().is_some_and(|ext| {
                ["png", "jpg", "jpeg"]
                    .iter()
                    .any(|wanted| ext.eq_ignore_ascii_case(wanted))
            })
        })
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// How a template is called on screen: its file name without the extension.
#[allow(dead_code)] // used from Task 15
pub fn template_label(file_name: &str) -> String {
    Path::new(file_name).file_stem().map_or_else(
        || file_name.to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    )
}

/// Colors tried as the spot color: the most common ones.
const CANDIDATE_COLORS: usize = 4;
/// A spot covers at least this share of the page...
const MIN_SHARE: f64 = 0.01;
/// ...and at most this share: a page-sized region is background.
const MAX_SHARE: f64 = 0.80;
/// A spot is a rectangle: its pixels fill most of its bounding box.
const MIN_FILL: f64 = 0.90;
/// How far a pixel may stray from the spot color (JPEG noise).
const TOLERANCE: u8 = 12;

/// Finds the photo spots in `template`, sorted top to bottom, left to right.
pub fn detect_slots(template: &RgbImage) -> Vec<Slot> {
    let mut best: Vec<Slot> = Vec::new();
    let mut best_area = 0;
    for color in candidate_colors(template) {
        let slots = solid_rectangles(template, color);
        let area: u64 = slots
            .iter()
            .map(|s| u64::from(s.width) * u64::from(s.height))
            .sum();
        if slots.len() > best.len() || (slots.len() == best.len() && area > best_area) {
            best = slots;
            best_area = area;
        }
    }
    best.sort_by_key(|s| (s.y, s.x));
    best
}

/// The mean colors of the most common 5-bit-per-channel buckets.
fn candidate_colors(image: &RgbImage) -> Vec<[u8; 3]> {
    let total = u64::from(image.width()) * u64::from(image.height());
    let mut buckets = vec![(0u64, [0u64; 3]); 1 << 15];
    for pixel in image.pixels() {
        let [r, g, b] = pixel.0;
        let key = (usize::from(r >> 3) << 10) | (usize::from(g >> 3) << 5) | usize::from(b >> 3);
        let (count, sums) = &mut buckets[key];
        *count += 1;
        for (sum, value) in sums.iter_mut().zip(pixel.0) {
            *sum += u64::from(value);
        }
    }
    let mut common: Vec<_> = buckets
        .into_iter()
        .filter(|&(count, _)| count > 0 && count as f64 >= MIN_SHARE * total as f64)
        .collect();
    common.sort_by_key(|&(count, _)| std::cmp::Reverse(count));
    common
        .into_iter()
        .take(CANDIDATE_COLORS)
        .map(|(count, sums)| sums.map(|sum| (sum / count) as u8))
        .collect()
}

/// Bounding boxes of the solid, rectangular regions close to `color`.
fn solid_rectangles(image: &RgbImage, color: [u8; 3]) -> Vec<Slot> {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let total = (width * height) as f64;
    let mask: Vec<bool> = image
        .pixels()
        .map(|p| {
            p.0.iter()
                .zip(color)
                .all(|(&a, b)| a.abs_diff(b) <= TOLERANCE)
        })
        .collect();
    let mut visited = vec![false; mask.len()];
    let mut stack = Vec::new();
    let mut slots = Vec::new();
    for start in 0..mask.len() {
        if !mask[start] || visited[start] {
            continue;
        }
        visited[start] = true;
        stack.push(start);
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (usize::MAX, usize::MAX, 0, 0);
        let mut count = 0usize;
        while let Some(i) = stack.pop() {
            let (x, y) = (i % width, i / width);
            count += 1;
            (min_x, max_x, min_y, max_y) = (min_x.min(x), max_x.max(x), min_y.min(y), max_y.max(y));
            let neighbors = [
                (x > 0).then(|| i - 1),
                (x + 1 < width).then(|| i + 1),
                (y > 0).then(|| i - width),
                (y + 1 < height).then(|| i + width),
            ];
            for j in neighbors.into_iter().flatten() {
                if mask[j] && !visited[j] {
                    visited[j] = true;
                    stack.push(j);
                }
            }
        }
        let (box_w, box_h) = (max_x - min_x + 1, max_y - min_y + 1);
        let box_area = (box_w * box_h) as f64;
        let share = box_area / total;
        if (MIN_SHARE..=MAX_SHARE).contains(&share) && count as f64 >= MIN_FILL * box_area {
            slots.push(Slot {
                x: min_x as u32,
                y: min_y as u32,
                width: box_w as u32,
                height: box_h as u32,
            });
        }
    }
    slots
}

/// Groups spots into rows (top to bottom, each left to right). Two spots share
/// a row when their vertical centers are closer than half the smaller height.
pub fn group_rows(slots: &[Slot]) -> Vec<Vec<Slot>> {
    let center = |s: &Slot| f64::from(s.y) + f64::from(s.height) / 2.0;
    let mut sorted = slots.to_vec();
    sorted.sort_by(|a, b| center(a).total_cmp(&center(b)));
    let mut rows: Vec<Vec<Slot>> = Vec::new();
    for slot in sorted {
        match rows.last_mut() {
            Some(row)
                if (center(&row[0]) - center(&slot)).abs()
                    < f64::from(row[0].height.min(slot.height)) / 2.0 =>
            {
                row.push(slot)
            }
            _ => rows.push(vec![slot]),
        }
    }
    for row in &mut rows {
        row.sort_by_key(|s| s.x);
    }
    rows
}

/// A template and its photo spots, grouped in rows. Never empty.
#[derive(Debug, Clone)]
pub struct Layout {
    pub template: RgbImage,
    pub rows: Vec<Vec<Slot>>,
}

impl Layout {
    pub fn from_template(template: RgbImage) -> anyhow::Result<Layout> {
        let slots = detect_slots(&template);
        if slots.is_empty() {
            bail!(
                "No se encontraron los espacios para las fotos (deben ser recuadros grandes de un solo color)"
            );
        }
        Ok(Layout {
            rows: group_rows(&slots),
            template,
        })
    }

    /// The template that ships inside the program.
    pub fn included() -> Layout {
        let template = image::load_from_memory(INCLUDED_TEMPLATE_PNG)
            .expect("the included template is a valid image")
            .to_rgb8();
        Layout::from_template(template).expect("the included template has photo spots")
    }

    /// Reads a template from a PNG or JPEG file.
    #[allow(dead_code)] // used from Task 15
    pub fn from_file(path: &Path) -> anyhow::Result<Layout> {
        let image = image::open(path)
            .map_err(|e| anyhow!("No se pudo abrir la plantilla {}: {e}", path.display()))?;
        Layout::from_template(image.to_rgb8())
    }

    /// The two text boxes, scaled to this template's size.
    #[allow(dead_code)] // used from Task 5
    pub fn text_boxes(&self) -> [Slot; 2] {
        text_boxes(self.template.width(), self.template.height())
    }

    /// Photos per session: one per row.
    pub fn shots(&self) -> u32 {
        self.rows.len() as u32
    }

    /// Width and height of the first photo spot: the shape the live preview
    /// and the photos on screen are cropped to.
    pub fn photo_shape(&self) -> (u32, u32) {
        let slot = self.rows[0][0];
        (slot.width, slot.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;
    use image::codecs::jpeg::JpegEncoder;

    const fn spot(x: u32, y: u32) -> Slot {
        Slot {
            x,
            y,
            width: 431,
            height: 430,
        }
    }

    /// The drawn template's spots, copied from the owner's design: two strips
    /// (cut apart at x = 600) with three photos each. Row by row, left then right.
    const DRAWN_SLOTS: [Slot; 6] = [
        spot(83, 15),
        spot(683, 15),
        spot(83, 461),
        spot(683, 461),
        spot(83, 907),
        spot(683, 907),
    ];

    const BACKGROUND: [u8; 3] = [246, 246, 246];
    const SPOT_GRAY: [u8; 3] = [160, 163, 166];
    const CUT_LINE: [u8; 3] = [120, 120, 120];
    const GOLD: [u8; 3] = [201, 162, 74];

    /// A plain drawing of a design: same photo spots, a dotted cut
    /// line, and two gold lines per strip around the space for event text.
    fn drawn_template() -> RgbImage {
        let (width, height) = DESIGN_SIZE;
        let mut template = RgbImage::from_pixel(width, height, Rgb(BACKGROUND));
        for slot in DRAWN_SLOTS {
            fill(&mut template, slot, SPOT_GRAY);
        }
        for y in (0..height).step_by(12) {
            fill(
                &mut template,
                Slot {
                    x: 599,
                    y,
                    width: 2,
                    height: 6,
                },
                CUT_LINE,
            );
        }
        for strip_x in [0, 600] {
            fill(
                &mut template,
                Slot {
                    x: strip_x + 100,
                    y: 1372,
                    width: 397,
                    height: 3,
                },
                GOLD,
            );
            fill(
                &mut template,
                Slot {
                    x: strip_x + 126,
                    y: 1565,
                    width: 344,
                    height: 3,
                },
                GOLD,
            );
        }
        template
    }

    fn fill(image: &mut RgbImage, area: Slot, color: [u8; 3]) {
        for y in area.y..(area.y + area.height).min(image.height()) {
            for x in area.x..(area.x + area.width).min(image.width()) {
                image.put_pixel(x, y, Rgb(color));
            }
        }
    }

    #[test]
    fn the_drawn_template_has_the_expected_geometry() {
        let t = drawn_template();
        assert_eq!(t.dimensions(), DESIGN_SIZE);
        let s = DRAWN_SLOTS[0];
        assert_eq!(
            s,
            Slot {
                x: 83,
                y: 15,
                width: 431,
                height: 430
            }
        );
        assert_eq!(t.get_pixel(s.x + 10, s.y + 10).0, [160, 163, 166]);
    }

    #[test]
    fn detects_drawn_spots_exactly() {
        assert_eq!(detect_slots(&drawn_template()), DRAWN_SLOTS.to_vec());
    }

    #[test]
    fn detects_spots_after_jpeg_compression() {
        let mut bytes = Vec::new();
        drawn_template()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, 85))
            .unwrap();
        let decoded = image::load_from_memory(&bytes).unwrap().to_rgb8();
        let found = detect_slots(&decoded);
        assert_eq!(found.len(), 6);
        for (got, want) in found.iter().zip(DRAWN_SLOTS) {
            for (a, b) in [
                (got.x, want.x),
                (got.y, want.y),
                (got.width, want.width),
                (got.height, want.height),
            ] {
                assert!(a.abs_diff(b) <= 2, "{got:?} vs {want:?}");
            }
        }
    }

    #[test]
    fn detects_spots_on_a_solid_background() {
        let mut t = RgbImage::from_pixel(600, 900, Rgb([255, 255, 255]));
        for y in 100..300 {
            for x in 50..250 {
                t.put_pixel(x, y, Rgb([90, 90, 90]));
            }
        }
        for y in 400..600 {
            for x in 50..250 {
                t.put_pixel(x, y, Rgb([90, 90, 90]));
            }
        }
        assert_eq!(
            detect_slots(&t),
            vec![
                Slot {
                    x: 50,
                    y: 100,
                    width: 200,
                    height: 200
                },
                Slot {
                    x: 50,
                    y: 400,
                    width: 200,
                    height: 200
                },
            ]
        );
    }

    #[test]
    fn no_spots_on_a_plain_image() {
        assert!(detect_slots(&RgbImage::from_pixel(300, 300, Rgb([255, 255, 255]))).is_empty());
    }

    #[test]
    fn rows_group_spots_at_the_same_height() {
        let rows = group_rows(&DRAWN_SLOTS);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.len() == 2 && r[0].x < r[1].x));
        assert!(rows[0][0].y < rows[1][0].y && rows[1][0].y < rows[2][0].y);
    }

    #[test]
    fn the_included_template_takes_three_square_photos() {
        let layout = Layout::included();
        assert_eq!(layout.template.dimensions(), DESIGN_SIZE);
        assert_eq!(layout.shots(), 3);
        assert_eq!(layout.photo_shape(), (431, 431));
        assert!(layout.rows.iter().all(|row| row.len() == 2));
    }

    #[test]
    fn text_boxes_scale_with_the_template() {
        assert_eq!(text_boxes(1200, 1800), TEXT_BOXES);
        assert_eq!(
            text_boxes(600, 900),
            [
                Slot {
                    x: 54,
                    y: 692,
                    width: 190,
                    height: 84
                },
                Slot {
                    x: 354,
                    y: 692,
                    width: 190,
                    height: 84
                }
            ]
        );
        assert_eq!(Layout::included().text_boxes(), TEXT_BOXES);
    }

    #[test]
    fn the_owners_decoration_is_gold() {
        assert_eq!(
            decoration_color(&Layout::included().template),
            [0xC7, 0xA3, 0x4F]
        );
    }

    #[test]
    fn decoration_is_sampled_where_the_line_is_at_any_size() {
        let mut template = RgbImage::from_pixel(600, 900, Rgb([255, 255, 255]));
        for x in 140..160 {
            for y in 684..=688 {
                template.put_pixel(x, y, Rgb([213, 124, 47]));
            }
        }
        assert_eq!(decoration_color(&template), [213, 124, 47]);
    }

    #[test]
    fn template_files_lists_images_sorted_by_name() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["b.png", "A.JPG", "c.jpeg", "notas.txt", "d.gif"] {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        std::fs::create_dir(dir.path().join("e.png")).unwrap();
        assert_eq!(template_files(dir.path()), ["A.JPG", "b.png", "c.jpeg"]);
        assert_eq!(
            template_files(&dir.path().join("missing")),
            Vec::<String>::new()
        );
    }

    #[test]
    fn template_labels_drop_the_extension() {
        assert_eq!(template_label("Boda dorada.png"), "Boda dorada");
        assert_eq!(template_label("XV.naranja.JPEG"), "XV.naranja");
    }

    #[test]
    fn from_file_reads_png_and_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("dorada.png");
        std::fs::write(&png, INCLUDED_TEMPLATE_PNG).unwrap();
        assert_eq!(Layout::from_file(&png).unwrap().shots(), 3);
        let jpeg = dir.path().join("dorada.jpg");
        Layout::included()
            .template
            .write_with_encoder(JpegEncoder::new_with_quality(
                std::fs::File::create(&jpeg).unwrap(),
                90,
            ))
            .unwrap();
        assert_eq!(Layout::from_file(&jpeg).unwrap().shots(), 3);
    }

    #[test]
    fn from_file_explains_problems_in_spanish() {
        let dir = tempfile::tempdir().unwrap();
        let missing = format!(
            "{:#}",
            Layout::from_file(&dir.path().join("no.png")).unwrap_err()
        );
        assert!(
            missing.contains("No se pudo abrir la plantilla"),
            "{missing}"
        );
        let plain = dir.path().join("blanca.png");
        RgbImage::from_pixel(120, 180, Rgb([255, 255, 255]))
            .save(&plain)
            .unwrap();
        let no_spots = format!("{:#}", Layout::from_file(&plain).unwrap_err());
        assert!(
            no_spots.contains("No se encontraron los espacios para las fotos"),
            "{no_spots}"
        );
    }
}
