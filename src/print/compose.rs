//! Filling a template's photo spots with the session's photos.

use image::RgbImage;
use image::imageops::{self, FilterType};

use super::layout::{Layout, Slot};
use super::text::{draw_lines, fit_lines};

/// Photos reach this many pixels past each spot's edge, so no sliver of the
/// spot color shows between photo and frame after rounding or printing.
pub const SLOT_BLEED: u32 = 2;

/// The largest centered region `(x, y, width, height)` of a `src_width` x
/// `src_height` picture with the shape of `dst_width` x `dst_height`: what
/// is left after trimming the sides (or top and bottom) so the picture fills
/// the destination without stretching.
pub fn cover_crop(
    src_width: u32,
    src_height: u32,
    dst_width: u32,
    dst_height: u32,
) -> (u32, u32, u32, u32) {
    if src_width == 0 || src_height == 0 || dst_width == 0 || dst_height == 0 {
        return (0, 0, src_width, src_height);
    }
    let (sw, sh, dw, dh) = (
        u64::from(src_width),
        u64::from(src_height),
        u64::from(dst_width),
        u64::from(dst_height),
    );
    // Rounded to the nearest pixel, never larger than the source nor empty.
    let scaled = |side: u64, num: u64, den: u64, max: u32| {
        ((side * num + den / 2) / den).clamp(1, u64::from(max)) as u32
    };
    let (width, height) = if sw * dh > sh * dw {
        // The source is wider than the destination: trim the sides.
        (scaled(sh, dw, dh, src_width), src_height)
    } else {
        // The source is taller (or the same shape): trim top and bottom.
        (src_width, scaled(sw, dh, dw, src_height))
    };
    (
        (src_width - width) / 2,
        (src_height - height) / 2,
        width,
        height,
    )
}

/// The event's text for the print: its lines (already trimmed) and the color
/// they are drawn in.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventText {
    pub lines: Vec<String>,
    pub color: [u8; 3],
}

/// The region of `photo` with the shape of a photo spot (`shape` is its width
/// and height), cut from the middle like `compose_print` does but neither
/// resized nor mirrored.
#[allow(dead_code)] // used from Task 13
pub fn crop_to_shape(photo: &RgbImage, shape: (u32, u32)) -> RgbImage {
    let (x, y, width, height) = cover_crop(photo.width(), photo.height(), shape.0, shape.1);
    imageops::crop_imm(photo, x, y, width, height).to_image()
}

/// The print: a copy of the template where every spot of row `i` shows
/// `shots[i]`, with the event's text in both text boxes. Rows without a shot
/// keep the template's spots.
pub fn compose_print(layout: &Layout, shots: &[RgbImage], text: &EventText) -> RgbImage {
    let mut print = layout.template.clone();
    let (page_width, page_height) = print.dimensions();
    for (row, shot) in layout.rows.iter().zip(shots) {
        for slot in row {
            let area = with_bleed(*slot, page_width, page_height);
            let (x, y, width, height) =
                cover_crop(shot.width(), shot.height(), area.width, area.height);
            let cropped = imageops::crop_imm(shot, x, y, width, height).to_image();
            let photo = imageops::resize(&cropped, area.width, area.height, FilterType::CatmullRom);
            imageops::replace(&mut print, &photo, i64::from(area.x), i64::from(area.y));
        }
    }
    for text_box in layout.text_boxes() {
        draw_lines(&mut print, &fit_lines(&text.lines, text_box), text.color);
    }
    print
}

/// `slot` grown by `SLOT_BLEED` on every side, kept inside the page.
fn with_bleed(slot: Slot, page_width: u32, page_height: u32) -> Slot {
    let x = slot.x.saturating_sub(SLOT_BLEED);
    let y = slot.y.saturating_sub(SLOT_BLEED);
    let right = (slot.x + slot.width + SLOT_BLEED).min(page_width);
    let bottom = (slot.y + slot.height + SLOT_BLEED).min(page_height);
    Slot {
        x,
        y,
        width: right - x,
        height: bottom - y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn cover_crop_cases() {
        assert_eq!(cover_crop(1920, 1080, 430, 430), (420, 0, 1080, 1080));
        assert_eq!(cover_crop(1080, 1920, 100, 100), (0, 420, 1080, 1080));
        assert_eq!(cover_crop(1280, 720, 1920, 1080), (0, 0, 1280, 720));
        assert_eq!(cover_crop(1920, 1080, 431, 430), (418, 0, 1083, 1080));
    }

    #[test]
    fn each_row_gets_its_photo_in_both_strips() {
        let layout = Layout::included();
        let colors = [[220, 20, 20], [20, 200, 20], [20, 20, 220]];
        let shots: Vec<RgbImage> = colors
            .iter()
            .map(|c| RgbImage::from_pixel(640, 480, Rgb(*c)))
            .collect();
        let print = compose_print(&layout, &shots, &EventText::default());
        assert_eq!(print.dimensions(), (1200, 1800));
        for (row, color) in layout.rows.iter().zip(colors) {
            for s in row {
                let px = print.get_pixel(s.x + s.width / 2, s.y + s.height / 2).0;
                assert!(
                    px.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 3),
                    "{s:?}: {px:?}"
                );
            }
        }
        assert_eq!(
            print.get_pixel(300, 1700),
            layout.template.get_pixel(300, 1700)
        );
    }

    #[test]
    fn rows_without_a_photo_keep_the_template() {
        let layout = Layout::included();
        let print = compose_print(
            &layout,
            &[RgbImage::from_pixel(64, 64, Rgb([0, 0, 0]))],
            &EventText::default(),
        );
        let s = layout.rows[2][0];
        assert_eq!(
            print.get_pixel(s.x + 5, s.y + 5),
            layout.template.get_pixel(s.x + 5, s.y + 5)
        );
    }

    fn changed_pixels(a: &RgbImage, b: &RgbImage) -> Vec<(u32, u32)> {
        a.enumerate_pixels()
            .filter(|(x, y, p)| *p != b.get_pixel(*x, *y))
            .map(|(x, y, _)| (x, y))
            .collect()
    }

    fn inside((x, y): &(u32, u32), b: &Slot) -> bool {
        *x >= b.x && *x < b.x + b.width && *y >= b.y && *y < b.y + b.height
    }

    #[test]
    fn the_event_text_is_drawn_in_both_strips_and_only_there() {
        let layout = Layout::included();
        let blank = compose_print(&layout, &[], &EventText::default());
        assert_eq!(blank, layout.template);
        let text = EventText {
            lines: vec!["Valentina".into(), "Mis XV Años".into()],
            color: [0x3B, 0x3B, 0x3B],
        };
        let changed = changed_pixels(&compose_print(&layout, &[], &text), &blank);
        let [left, right] = layout.text_boxes();
        assert!(
            changed
                .iter()
                .all(|p| inside(p, &left) || inside(p, &right))
        );
        let in_left: Vec<_> = changed
            .iter()
            .filter(|p| inside(p, &left))
            .map(|(x, y)| (x + 600, *y))
            .collect();
        let in_right: Vec<_> = changed
            .iter()
            .filter(|p| inside(p, &right))
            .copied()
            .collect();
        assert!(!in_left.is_empty());
        assert_eq!(in_left, in_right);
    }

    #[test]
    fn text_stays_inside_the_scaled_boxes_of_a_smaller_template() {
        let template = RgbImage::from_pixel(600, 900, Rgb([255, 255, 255]));
        let layout = Layout {
            template: template.clone(),
            rows: vec![vec![Slot {
                x: 40,
                y: 10,
                width: 200,
                height: 200,
            }]],
        };
        let text = EventText {
            lines: vec!["Valentina".into()],
            color: [0, 0, 0],
        };
        let changed = changed_pixels(&compose_print(&layout, &[], &text), &template);
        let boxes = layout.text_boxes();
        assert!(!changed.is_empty());
        assert!(changed.iter().all(|p| boxes.iter().any(|b| inside(p, b))));
    }

    #[test]
    fn square_originals_are_cut_from_the_middle_and_not_mirrored() {
        let mut frame = RgbImage::from_pixel(1920, 1080, Rgb([200, 0, 0]));
        for x in 960..1920 {
            for y in 0..1080 {
                frame.put_pixel(x, y, Rgb([0, 0, 200]));
            }
        }
        let square = crop_to_shape(&frame, (431, 431));
        assert_eq!(square.dimensions(), (1080, 1080));
        assert_eq!(square.get_pixel(10, 540).0, [200, 0, 0]);
        assert_eq!(square.get_pixel(1069, 540).0, [0, 0, 200]);
    }
}
