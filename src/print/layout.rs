//! Print templates: finding the photo spots, and the built-in design.
//!
//! A template is an image whose photo spots are large boxes of one solid color
//! (like gray placeholder boxes). Spots at the same height form a row, and
//! every spot in a row shows the same photo: a 4x6 page with two identical
//! strips takes three photos, not six.

use std::path::Path;

use anyhow::bail;
use image::{Rgb, RgbImage};

/// A photo spot, in template pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// The built-in template: 4x6 inches at 300 dpi.
pub const BUILTIN_SIZE: (u32, u32) = (1200, 1800);

const fn spot(x: u32, y: u32) -> Slot {
    Slot {
        x,
        y,
        width: 431,
        height: 430,
    }
}

/// The built-in template's spots, copied from the owner's design: two strips
/// (cut apart at x = 600) with three photos each. Row by row, left then right.
pub const BUILTIN_SLOTS: [Slot; 6] = [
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

/// A plain version of the owner's design: same photo spots, a dotted cut
/// line, and two gold lines per strip around the space for event text.
pub fn builtin_template() -> RgbImage {
    let (width, height) = BUILTIN_SIZE;
    let mut template = RgbImage::from_pixel(width, height, Rgb(BACKGROUND));
    for slot in BUILTIN_SLOTS {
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
            bail!("no photo spots found (they must be large boxes of one solid color)");
        }
        Ok(Layout {
            rows: group_rows(&slots),
            template,
        })
    }

    pub fn builtin() -> Layout {
        Layout {
            template: builtin_template(),
            rows: group_rows(&BUILTIN_SLOTS),
        }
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

/// The template at `path`, or the built-in one with a warning when it cannot
/// be used. `None` means the built-in template.
pub fn load_layout(path: Option<&Path>) -> (Layout, Option<String>) {
    let Some(path) = path else {
        return (Layout::builtin(), None);
    };
    let loaded = image::open(path)
        .map_err(anyhow::Error::new)
        .and_then(|image| Layout::from_template(image.to_rgb8()));
    match loaded {
        Ok(layout) => (layout, None),
        Err(e) => (
            Layout::builtin(),
            Some(format!(
                "Problem with print template {}: {e:#}. Using the built-in template.",
                path.display()
            )),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::jpeg::JpegEncoder;

    #[test]
    fn builtin_template_has_the_owners_geometry() {
        let t = builtin_template();
        assert_eq!(t.dimensions(), BUILTIN_SIZE);
        let s = BUILTIN_SLOTS[0];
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
    fn detects_builtin_spots_exactly() {
        assert_eq!(detect_slots(&builtin_template()), BUILTIN_SLOTS.to_vec());
    }

    #[test]
    fn detects_spots_after_jpeg_compression() {
        let mut bytes = Vec::new();
        builtin_template()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, 85))
            .unwrap();
        let decoded = image::load_from_memory(&bytes).unwrap().to_rgb8();
        let found = detect_slots(&decoded);
        assert_eq!(found.len(), 6);
        for (got, want) in found.iter().zip(BUILTIN_SLOTS) {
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
        let rows = group_rows(&BUILTIN_SLOTS);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.len() == 2 && r[0].x < r[1].x));
        assert!(rows[0][0].y < rows[1][0].y && rows[1][0].y < rows[2][0].y);
    }

    #[test]
    fn builtin_layout_takes_three_square_photos() {
        let layout = Layout::builtin();
        assert_eq!(layout.shots(), 3);
        assert_eq!(layout.photo_shape(), (431, 430));
    }

    #[test]
    fn load_layout_falls_back_with_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("plain.png");
        RgbImage::from_pixel(100, 100, Rgb([255, 255, 255]))
            .save(&plain)
            .unwrap();
        for path in [dir.path().join("missing.png"), plain] {
            let (layout, warning) = load_layout(Some(&path));
            assert_eq!(layout.shots(), 3);
            assert!(
                warning
                    .unwrap()
                    .contains(path.file_name().unwrap().to_str().unwrap())
            );
        }
        assert!(load_layout(None).1.is_none());
    }

    #[test]
    fn load_layout_reads_a_custom_template() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("one-strip.png");
        let mut t = RgbImage::from_pixel(600, 1800, Rgb([240, 240, 240]));
        for (y0, y1) in [(20, 420), (440, 840)] {
            for y in y0..y1 {
                for x in 40..560 {
                    t.put_pixel(x, y, Rgb([128, 128, 128]));
                }
            }
        }
        t.save(&path).unwrap();
        let (layout, warning) = load_layout(Some(&path));
        assert_eq!((layout.shots(), warning), (2, None));
    }
}
