//! Filling a template's photo spots with the session's photos.

use image::RgbImage;
use image::imageops::{self, FilterType};

use super::layout::{Layout, Slot};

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

/// The print: a copy of the template where every spot of row `i` shows
/// `shots[i]`. Rows without a shot keep the template's spots.
pub fn compose_print(layout: &Layout, shots: &[RgbImage]) -> RgbImage {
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
        let print = compose_print(&layout, &shots);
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
        let print = compose_print(&layout, &[RgbImage::from_pixel(64, 64, Rgb([0, 0, 0]))]);
        let s = layout.rows[2][0];
        assert_eq!(
            print.get_pixel(s.x + 5, s.y + 5),
            layout.template.get_pixel(s.x + 5, s.y + 5)
        );
    }
}
