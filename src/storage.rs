//! Saving photos and prints as JPEG files, never overwriting anything.

use std::fs::{self, OpenOptions};
use std::io::{BufWriter, ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use chrono::NaiveDateTime;
use image::RgbImage;
use image::codecs::jpeg::{JpegEncoder, PixelDensity};

/// JPEG quality of each photo.
pub const PHOTO_QUALITY: u8 = 90;
/// JPEG quality of the print: it goes to paper, so keep more detail.
pub const PRINT_QUALITY: u8 = 95;
/// Prints are marked with the resolution templates are designed at, so a
/// 1200 x 1800 print comes out at 4x6 inches.
pub const PRINT_DPI: u16 = 300;

/// Most files with the same name we try before giving up.
const MAX_ATTEMPTS: u32 = 1000;
const PROBE_FILE: &str = ".photobooth-write-test";

/// `photobooth_YYYYMMDD_HHMMSS` for a session that started at `taken_at`.
pub fn base_name(taken_at: NaiveDateTime) -> String {
    taken_at.format("photobooth_%Y%m%d_%H%M%S").to_string()
}

/// `{base}.jpg` for the first attempt, `{base}_{n}.jpg` after that.
pub fn file_name(base: &str, attempt: u32) -> String {
    if attempt <= 1 {
        format!("{base}.jpg")
    } else {
        format!("{base}_{attempt}.jpg")
    }
}

/// Saves `image` in `dir` as a new file named after `base`, and returns its path.
pub fn save_jpeg(dir: &Path, base: &str, image: &RgbImage, quality: u8) -> anyhow::Result<PathBuf> {
    save(dir, base, image, quality, None)
}

/// Saves a print like [`save_jpeg`], at [`PRINT_QUALITY`] and marked
/// [`PRINT_DPI`].
pub fn save_print(dir: &Path, base: &str, image: &RgbImage) -> anyhow::Result<PathBuf> {
    save(
        dir,
        base,
        image,
        PRINT_QUALITY,
        Some(PixelDensity::dpi(PRINT_DPI)),
    )
}

fn save(
    dir: &Path,
    base: &str,
    image: &RgbImage,
    quality: u8,
    density: Option<PixelDensity>,
) -> anyhow::Result<PathBuf> {
    fs::create_dir_all(dir)
        .with_context(|| format!("could not create the folder {}", dir.display()))?;
    for attempt in 1..=MAX_ATTEMPTS {
        let path = dir.join(file_name(base, attempt));
        let file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(e).with_context(|| format!("could not create {}", path.display()));
            }
        };
        let written = write_jpeg(file, image, quality, density);
        if let Err(e) = written {
            let _ = fs::remove_file(&path);
            return Err(e).with_context(|| format!("could not write {}", path.display()));
        }
        return Ok(path);
    }
    bail!("too many files named {base} in {}", dir.display())
}

fn write_jpeg(
    file: fs::File,
    image: &RgbImage,
    quality: u8,
    density: Option<PixelDensity>,
) -> anyhow::Result<()> {
    let mut writer = BufWriter::new(file);
    let mut encoder = JpegEncoder::new_with_quality(&mut writer, quality);
    if let Some(density) = density {
        encoder.set_pixel_density(density);
    }
    image.write_with_encoder(encoder)?;
    writer.flush()?;
    writer
        .into_inner()
        .map_err(|e| e.into_error())?
        .sync_all()?;
    Ok(())
}

/// Makes sure photos can be saved in `dir`, creating it if needed.
pub fn check_writable(dir: &Path) -> anyhow::Result<()> {
    let probe = dir.join(PROBE_FILE);
    fs::create_dir_all(dir)
        .and_then(|()| fs::write(&probe, b"ok"))
        .and_then(|()| fs::remove_file(&probe))
        .with_context(|| format!("cannot save files in {}", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use image::{Rgb, RgbImage};

    fn sample() -> RgbImage {
        RgbImage::from_pixel(64, 48, Rgb([200, 30, 30]))
    }

    #[test]
    fn base_name_format() {
        let t = NaiveDate::from_ymd_opt(2026, 12, 4)
            .unwrap()
            .and_hms_opt(15, 30, 7)
            .unwrap();
        assert_eq!(base_name(t), "photobooth_20261204_153007");
    }

    #[test]
    fn file_name_first_and_later_attempts() {
        assert_eq!(file_name("b", 1), "b.jpg");
        assert_eq!(file_name("b", 2), "b_2.jpg");
    }

    #[test]
    fn save_creates_folder_and_writes_decodable_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("photos").join("prints");
        let path = save_jpeg(&out, "shot", &sample(), PHOTO_QUALITY).unwrap();
        assert_eq!(path, out.join("shot.jpg"));
        let decoded = image::open(&path).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (64, 48));
    }

    #[test]
    fn second_save_with_same_name_gets_suffix() {
        let dir = tempfile::tempdir().unwrap();
        let first = save_jpeg(dir.path(), "shot", &sample(), PHOTO_QUALITY).unwrap();
        let before = std::fs::read(&first).unwrap();
        let second = save_jpeg(dir.path(), "shot", &RgbImage::new(10, 10), PHOTO_QUALITY).unwrap();
        let third = save_jpeg(dir.path(), "shot", &sample(), PRINT_QUALITY).unwrap();
        assert_eq!(second, dir.path().join("shot_2.jpg"));
        assert_eq!(third, dir.path().join("shot_3.jpg"));
        assert_eq!(
            std::fs::read(&first).unwrap(),
            before,
            "first photo must not be overwritten"
        );
    }

    #[test]
    fn save_into_path_that_is_a_file_fails_with_path_in_message() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("photos");
        std::fs::write(&blocker, "not a folder").unwrap();
        let err = save_jpeg(&blocker, "shot", &sample(), PHOTO_QUALITY).unwrap_err();
        assert!(format!("{err:#}").contains("photos"), "{err:#}");
    }

    #[test]
    fn check_writable_creates_folder_and_leaves_no_probe() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("photos");
        check_writable(&out).unwrap();
        assert!(out.is_dir());
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
    }

    #[test]
    fn check_writable_fails_when_path_is_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("photos");
        std::fs::write(&blocker, "not a folder").unwrap();
        assert!(format!("{:#}", check_writable(&blocker).unwrap_err()).contains("photos"));
    }

    #[test]
    fn prints_are_marked_300_dpi() {
        let dir = tempfile::tempdir().unwrap();
        let path = save_print(dir.path(), "p", &RgbImage::new(12, 18)).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[6..11], b"JFIF\0");
        assert_eq!(bytes[13], 1, "density unit must be dots per inch");
        assert_eq!(&bytes[14..18], &[0x01, 0x2C, 0x01, 0x2C], "300 x 300 dpi");
    }
}
