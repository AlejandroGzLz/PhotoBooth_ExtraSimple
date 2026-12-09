//! Saving photos and prints as JPEG files, never overwriting anything.

use std::fs::{self, OpenOptions};
use std::io::{BufWriter, ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use chrono::{Months, NaiveDate, NaiveDateTime};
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
/// Folder inside a day folder that holds that day's prints.
pub const PRINTS_DIR: &str = "impresiones";
/// Day folders are named like this (`AAAA-MM-DD`).
const DAY_FORMAT: &str = "%Y-%m-%d";
/// Day folders older than this many months are deleted.
const KEEP_MONTHS: u32 = 12;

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
        .with_context(|| format!("no se pudo crear la carpeta {}", dir.display()))?;
    for attempt in 1..=MAX_ATTEMPTS {
        let path = dir.join(file_name(base, attempt));
        let file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(e).with_context(|| format!("no se pudo crear {}", path.display()));
            }
        };
        let written = write_jpeg(file, image, quality, density);
        if let Err(e) = written {
            let _ = fs::remove_file(&path);
            return Err(e).with_context(|| format!("no se pudo escribir {}", path.display()));
        }
        return Ok(path);
    }
    bail!(
        "hay demasiados archivos llamados {base} en {}",
        dir.display()
    )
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
        .with_context(|| format!("no se pueden guardar archivos en {}", dir.display()))
}

/// The folder of one event day: `output_dir/AAAA-MM-DD`.
pub fn day_dir(output_dir: &Path, day: NaiveDate) -> PathBuf {
    output_dir.join(day.format(DAY_FORMAT).to_string())
}

/// Where the prints of one event day go: `output_dir/AAAA-MM-DD/impresiones`.
pub fn prints_dir(output_dir: &Path, day: NaiveDate) -> PathBuf {
    day_dir(output_dir, day).join(PRINTS_DIR)
}

/// The date a day folder's name stands for: a real date written exactly as
/// `AAAA-MM-DD`.
fn day_of(name: &str) -> Option<NaiveDate> {
    let date = NaiveDate::parse_from_str(name, DAY_FORMAT).ok()?;
    (date.format(DAY_FORMAT).to_string() == name).then_some(date)
}

/// The names in `names` that are day folders, newest first.
#[allow(dead_code)] // used from Task 4
pub fn days_newest_first(names: &[String]) -> Vec<String> {
    let mut days: Vec<(NaiveDate, &String)> = names
        .iter()
        .filter_map(|name| day_of(name).map(|date| (date, name)))
        .collect();
    days.sort_by_key(|(date, _)| std::cmp::Reverse(*date));
    days.into_iter().map(|(_, name)| name.clone()).collect()
}

/// The greatest name that looks like a saved print: `photobooth_` first,
/// `.jpg` last. The names carry their date and time, so the greatest is the
/// newest.
#[allow(dead_code)] // used from Task 4
pub fn newest_print_name(names: &[String]) -> Option<String> {
    names
        .iter()
        .filter(|name| name.starts_with("photobooth_") && name.ends_with(".jpg"))
        .max()
        .cloned()
}

/// Names of the entries directly inside `dir` that are folders (or, with
/// `folders` false, files). A missing folder is silent; one that cannot be
/// listed for another reason holds nothing, with a warning.
fn entry_names(dir: &Path, folders: bool) -> Vec<String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Vec::new(),
        Err(e) => {
            log::warn!("could not list {}: {e}", dir.display());
            return Vec::new();
        }
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_type().is_ok_and(|kind| {
                if folders {
                    kind.is_dir()
                } else {
                    kind.is_file()
                }
            })
        })
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

/// The newest print saved under `output_dir`: the newest print of the newest
/// day folder that has one.
#[allow(dead_code)] // used from Task 4
pub fn newest_print(output_dir: &Path) -> Option<PathBuf> {
    let days = days_newest_first(&entry_names(output_dir, true));
    days.into_iter().find_map(|day| {
        let prints = output_dir.join(day).join(PRINTS_DIR);
        newest_print_name(&entry_names(&prints, false)).map(|name| prints.join(name))
    })
}

/// What the yearly cleanup should do with the folders it found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanupPlan {
    /// Delete these day folders (sorted; may be empty).
    Delete(Vec<String>),
    /// A folder is dated after today, so the computer's date is suspect.
    FutureFolder,
    /// Every folder is old, so the computer's date is suspect.
    AllOld,
}

/// Decides which of `names` are day folders to delete. A name counts only if
/// it is a real date written as `AAAA-MM-DD`. Today's folder never counts.
pub fn plan_cleanup(names: &[String], today: NaiveDate) -> CleanupPlan {
    let Some(cutoff) = today.checked_sub_months(Months::new(KEEP_MONTHS)) else {
        return CleanupPlan::Delete(Vec::new());
    };
    let mut old = Vec::new();
    let mut recent = false;
    for name in names {
        let Some(date) = day_of(name) else {
            continue;
        };
        if date > today {
            return CleanupPlan::FutureFolder;
        }
        if date < cutoff {
            old.push(name.clone());
        } else if date != today {
            recent = true;
        }
    }
    if !old.is_empty() && !recent {
        return CleanupPlan::AllOld;
    }
    old.sort();
    CleanupPlan::Delete(old)
}

/// The result of [`clean_old_days`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CleanupReport {
    /// Names of the day folders that were deleted.
    pub deleted: Vec<String>,
    /// A sentence for the operator, if there is something to tell.
    pub message: Option<String>,
}

/// Deletes the day folders in `output_dir` that are more than 12 months old,
/// unless the computer's date looks wrong. Only real folders directly inside
/// `output_dir` are looked at. One folder failing does not stop the rest.
pub fn clean_old_days(output_dir: &Path, today: NaiveDate) -> CleanupReport {
    let entries = match fs::read_dir(output_dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return CleanupReport::default(),
        Err(e) => {
            log::warn!(
                "could not look for old photos in {}: {e}",
                output_dir.display()
            );
            return CleanupReport::default();
        }
    };
    let names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    let old = match plan_cleanup(&names, today) {
        CleanupPlan::FutureFolder => {
            return CleanupReport {
                deleted: Vec::new(),
                message: Some(
                    "No se borraron fotos antiguas: hay carpetas con fecha posterior a hoy. \
                     Revisa la fecha de la computadora."
                        .to_string(),
                ),
            };
        }
        CleanupPlan::AllOld => {
            return CleanupReport {
                deleted: Vec::new(),
                message: Some(
                    "No se borraron fotos antiguas porque todas tienen más de un año. \
                     Revisa la fecha de la computadora."
                        .to_string(),
                ),
            };
        }
        CleanupPlan::Delete(old) => old,
    };
    let mut deleted = Vec::new();
    let mut sentences = Vec::new();
    let mut failures = Vec::new();
    for name in old {
        match fs::remove_dir_all(output_dir.join(&name)) {
            Ok(()) => deleted.push(name),
            Err(e) => failures.push(format!("No se pudo borrar {name}: {e}.")),
        }
    }
    match deleted.len() {
        0 => {}
        1 => sentences.push("Se borró 1 carpeta de fotos de hace más de un año.".to_string()),
        n => sentences.push(format!(
            "Se borraron {n} carpetas de fotos de hace más de un año."
        )),
    }
    sentences.extend(failures);
    let message = (!sentences.is_empty()).then(|| sentences.join(" "));
    CleanupReport { deleted, message }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let message = format!("{err:#}");
        assert!(message.contains("photos"), "{message}");
        assert!(message.contains("no se pudo crear la carpeta"), "{message}");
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
        let message = format!("{:#}", check_writable(&blocker).unwrap_err());
        assert!(message.contains("photos"), "{message}");
        assert!(
            message.contains("no se pueden guardar archivos en"),
            "{message}"
        );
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

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn day_folders() {
        let out = Path::new("fotos");
        assert_eq!(day_dir(out, day(2026, 12, 4)), out.join("2026-12-04"));
        assert_eq!(
            prints_dir(out, day(2026, 12, 4)),
            out.join("2026-12-04").join("impresiones")
        );
    }

    #[test]
    fn only_real_dates_count() {
        let list = names(&[
            "2026-11-20",
            "2025-01-01",
            "fiesta",
            "2025-13-01",
            "2025-1-01",
            "2025-02-30",
            "2025-01-01-copia",
        ]);
        assert_eq!(
            plan_cleanup(&list, day(2026, 12, 4)),
            CleanupPlan::Delete(names(&["2025-01-01"]))
        );
    }

    #[test]
    fn exactly_twelve_months_is_kept() {
        let list = names(&["2026-11-20", "2025-12-04", "2025-12-03"]);
        assert_eq!(
            plan_cleanup(&list, day(2026, 12, 4)),
            CleanupPlan::Delete(names(&["2025-12-03"]))
        );
    }

    #[test]
    fn a_folder_from_the_future_blocks_everything() {
        let list = names(&["2025-01-01", "2026-11-20", "2026-12-05"]);
        assert_eq!(
            plan_cleanup(&list, day(2026, 12, 4)),
            CleanupPlan::FutureFolder
        );
    }

    #[test]
    fn when_everything_is_old_nothing_is_deleted() {
        assert_eq!(
            plan_cleanup(&names(&["2024-05-01", "2025-01-01"]), day(2026, 12, 4)),
            CleanupPlan::AllOld
        );
        assert_eq!(
            plan_cleanup(&names(&["2026-12-04", "2025-01-01"]), day(2026, 12, 4)),
            CleanupPlan::AllOld
        );
    }

    #[test]
    fn todays_folder_never_counts() {
        assert_eq!(
            plan_cleanup(&names(&["2026-12-04"]), day(2026, 12, 4)),
            CleanupPlan::Delete(vec![])
        );
        assert_eq!(
            plan_cleanup(&[], day(2026, 12, 4)),
            CleanupPlan::Delete(vec![])
        );
        let list = names(&["2026-12-04", "2026-11-20", "2025-01-01"]);
        assert_eq!(
            plan_cleanup(&list, day(2026, 12, 4)),
            CleanupPlan::Delete(names(&["2025-01-01"]))
        );
    }

    #[test]
    fn leap_days() {
        let list = names(&["2028-01-10", "2027-02-27", "2027-02-28"]);
        assert_eq!(
            plan_cleanup(&list, day(2028, 2, 29)),
            CleanupPlan::Delete(names(&["2027-02-27"]))
        );
        let list = names(&["2025-02-10", "2024-02-29"]);
        assert_eq!(
            plan_cleanup(&list, day(2025, 3, 1)),
            CleanupPlan::Delete(names(&["2024-02-29"]))
        );
    }

    #[test]
    fn clean_old_days_deletes_only_old_day_folders() {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["2025-01-01", "2026-11-20", "fiesta"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        std::fs::write(dir.path().join("2025-01-01").join("photobooth_1.jpg"), b"x").unwrap();
        std::fs::write(dir.path().join("2024-01-01"), b"a file, not a folder").unwrap();
        let report = clean_old_days(dir.path(), day(2026, 12, 4));
        assert_eq!(report.deleted, ["2025-01-01"]);
        assert_eq!(
            report.message.as_deref(),
            Some("Se borró 1 carpeta de fotos de hace más de un año.")
        );
        assert!(!dir.path().join("2025-01-01").exists());
        assert!(dir.path().join("2026-11-20").is_dir() && dir.path().join("fiesta").is_dir());
        assert!(dir.path().join("2024-01-01").is_file());
    }

    #[test]
    fn clean_old_days_explains_a_blocked_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["2025-01-01", "2027-01-01"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        let report = clean_old_days(dir.path(), day(2026, 12, 4));
        assert!(report.deleted.is_empty() && dir.path().join("2025-01-01").is_dir());
        assert!(report.message.unwrap().contains("posterior a hoy"));
    }

    #[test]
    fn several_deleted_folders_use_the_plural() {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["2024-01-01", "2024-06-01", "2025-01-01", "2026-11-20"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        let report = clean_old_days(dir.path(), day(2026, 12, 4));
        assert_eq!(
            report.message.as_deref(),
            Some("Se borraron 3 carpetas de fotos de hace más de un año.")
        );
    }

    #[test]
    fn a_missing_photos_folder_needs_no_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            clean_old_days(&dir.path().join("fotos"), day(2026, 12, 4)),
            CleanupReport::default()
        );
    }

    #[test]
    fn the_newest_day_folders_come_first() {
        let list = names(&[
            "2026-12-08",
            "fiesta",
            "2026-12-09",
            "2025-13-01",
            "2026-12-9",
            "2026-02-30",
            "2026-12-10-copia",
            "2026-11-30",
        ]);
        assert_eq!(
            days_newest_first(&list),
            names(&["2026-12-09", "2026-12-08", "2026-11-30"])
        );
    }

    #[test]
    fn the_newest_print_is_the_greatest_name() {
        let list = names(&[
            "photobooth_20261209_153000_print.jpg",
            "photobooth_20261209_153000_print_2.jpg",
            "photobooth_20261209_120000_print.jpg",
            "notas.txt",
            "copia_photobooth_20261209_235959_print.jpg",
            "photobooth_20261209_235959_print.png",
        ]);
        assert_eq!(
            newest_print_name(&list).as_deref(),
            Some("photobooth_20261209_153000_print_2.jpg")
        );
        assert_eq!(newest_print_name(&names(&["notas.txt"])), None);
    }

    #[test]
    fn the_newest_print_comes_from_the_newest_day_that_has_one() {
        let dir = tempfile::tempdir().unwrap();
        let put = |day: &str, name: &str| {
            let prints = dir.path().join(day).join(PRINTS_DIR);
            std::fs::create_dir_all(&prints).unwrap();
            std::fs::write(prints.join(name), b"x").unwrap();
        };
        put("2026-12-08", "photobooth_20261208_200000_print.jpg");
        put("2026-12-09", "photobooth_20261209_153000_print.jpg");
        put("2026-12-09", "photobooth_20261209_153000_print_2.jpg");
        put("2026-12-10", "notas.txt"); // a newer day without prints
        put("fiesta", "photobooth_20261231_000000_print.jpg"); // not a day folder
        std::fs::create_dir_all(dir.path().join("2026-12-11")).unwrap(); // no impresiones
        // A folder named like a print is no print, and a file is no day folder.
        let fake = dir
            .path()
            .join("2026-12-12")
            .join(PRINTS_DIR)
            .join("photobooth_20261212_100000_print.jpg");
        std::fs::create_dir_all(fake).unwrap();
        std::fs::write(dir.path().join("2026-12-13"), b"a file").unwrap();
        let newest = dir
            .path()
            .join("2026-12-09")
            .join(PRINTS_DIR)
            .join("photobooth_20261209_153000_print_2.jpg");
        assert_eq!(newest_print(dir.path()), Some(newest));
        assert_eq!(newest_print(&dir.path().join("no-existe")), None);
    }
}
