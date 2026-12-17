//! Where a print goes (the owner's print command, a chosen printer or
//! nowhere) and sending it there, how it is laid on the page, the bitmap
//! rows and strings the Windows printing code needs, the message shown when
//! printing fails, the installed printers, the printer's maintenance tool
//! and opening a folder.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, bail};
use image::{RgbImage, imageops};

use super::color::{PrintColors, adjust};
use super::margins::{Margins, Side};
use crate::storage::{PRINTS_DIR, newest_print};

/// Where a print is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintTarget {
    /// The owner's print command (program and arguments).
    Command(Vec<String>),
    /// A printer chosen by name.
    Printer(String),
    /// Nothing to print to; the print is only saved.
    Nowhere,
}

/// A non-empty print command wins, then the chosen printer.
pub fn print_target(command: &[String], printer: Option<&str>) -> PrintTarget {
    if !command.is_empty() {
        PrintTarget::Command(command.to_vec())
    } else if let Some(name) = printer {
        PrintTarget::Printer(name.to_string())
    } else {
        PrintTarget::Nowhere
    }
}

/// How an image sits on a page area: rotated or not, and the rectangle it
/// fills (offsets from the area's top left corner).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub rotate: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Fits an image on a page area without cropping. The image is rotated when
/// one of the two is landscape (wider than tall) and the other is not, then
/// scaled to fit keeping its shape (sides rounded to the nearest pixel) and
/// centered (offsets rounded down). Empty sizes place nothing.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn place_on_page(image: (u32, u32), area: (i32, i32)) -> Placement {
    let nothing = Placement {
        rotate: false,
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    };
    let (area_w, area_h) = (i64::from(area.0), i64::from(area.1));
    if image.0 == 0 || image.1 == 0 || area_w <= 0 || area_h <= 0 {
        return nothing;
    }
    let rotate = (image.0 > image.1) != (area_w > area_h);
    let (image_w, image_h) = if rotate {
        (i64::from(image.1), i64::from(image.0))
    } else {
        (i64::from(image.0), i64::from(image.1))
    };
    // Rounded integer division of `value * numerator / denominator`.
    let scaled = |value: i64, numerator: i64, denominator: i64| {
        (2 * value * numerator + denominator) / (2 * denominator)
    };
    let (width, height) = if image_w * area_h <= image_h * area_w {
        (scaled(image_w, area_h, image_h), area_h)
    } else {
        (area_w, scaled(image_h, area_w, image_w))
    };
    // Both sides are at most the area's, so they fit in an i32.
    Placement {
        rotate,
        x: ((area_w - width) / 2) as i32,
        y: ((area_h - height) / 2) as i32,
        width: width as i32,
        height: height as i32,
    }
}

/// A margin in millimeters as pixels at `dpi` dots per inch, rounded to the
/// nearest pixel. 0 when the resolution is not known (`dpi` of 0 or less).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn margin_pixels(mm: f32, dpi: i32) -> i32 {
    if dpi <= 0 {
        return 0;
    }
    (f64::from(mm) * f64::from(dpi) / 25.4).round() as i32
}

/// [`place_on_page`] on the area less `margin.0` pixels on the left and on
/// the right and `margin.1` on the top and on the bottom, its offsets moved
/// by the margin. `None` when that leaves less than half of the area's width
/// or of its height.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn place_with_margin(
    image: (u32, u32),
    area: (i32, i32),
    margin: (i32, i32),
) -> Option<Placement> {
    let (margin_x, margin_y) = (i64::from(margin.0.max(0)), i64::from(margin.1.max(0)));
    let inner_w = i64::from(area.0) - 2 * margin_x;
    let inner_h = i64::from(area.1) - 2 * margin_y;
    if inner_w * 2 < i64::from(area.0) || inner_h * 2 < i64::from(area.1) {
        return None;
    }
    // Both are at most the area's sides, so they fit in an i32.
    let placement = place_on_page(image, (inner_w as i32, inner_h as i32));
    Some(Placement {
        x: placement.x + margin_x as i32,
        y: placement.y + margin_y as i32,
        ..placement
    })
}

/// [`place_on_page`]'s place with the four margins applied, each moving only
/// its own edge inward and converted where it lands on the page: across with
/// `dpi.0`, down with `dpi.1`. Turned clockwise, the print's top margin goes
/// on the page's right, its right margin at the page's bottom, its bottom
/// margin on the page's left and its left margin at the page's top. An empty
/// place is returned as it is. `None` when the margins leave less than half
/// of the place's width or height.
#[allow(dead_code)] // used from Task 3
pub fn place_with_margins(
    image: (u32, u32),
    area: (i32, i32),
    dpi: (i32, i32),
    margins: &Margins,
) -> Option<Placement> {
    let place = place_on_page(image, area);
    if place.width <= 0 || place.height <= 0 {
        return Some(place);
    }
    let across = |side| i64::from(margin_pixels(margins.get(side), dpi.0));
    let down = |side| i64::from(margin_pixels(margins.get(side), dpi.1));
    // The pixels taken from the page's left, right, top and bottom edges.
    let (left, right, top, bottom) = if place.rotate {
        (
            across(Side::Bottom),
            across(Side::Top),
            down(Side::Left),
            down(Side::Right),
        )
    } else {
        (
            across(Side::Left),
            across(Side::Right),
            down(Side::Top),
            down(Side::Bottom),
        )
    };
    let width = i64::from(place.width) - left - right;
    let height = i64::from(place.height) - top - bottom;
    if width * 2 < i64::from(place.width) || height * 2 < i64::from(place.height) {
        return None;
    }
    // Both are at most the place's sides and the offsets stay inside it, so
    // they fit in an i32.
    Some(Placement {
        rotate: place.rotate,
        x: place.x + left as i32,
        y: place.y + top as i32,
        width: width as i32,
        height: height as i32,
    })
}

/// The end of the print's log line: the margins (or "without margins") and
/// where the print went.
#[allow(dead_code)] // used from Task 3
pub fn print_place_text(margins: Option<&Margins>, placement: &Placement) -> String {
    let start = match margins {
        Some(margins) => format!("margins {margins}"),
        None => "without margins".to_string(),
    };
    let turned = if placement.rotate { ", turned" } else { "" };
    format!(
        "{start}, print at ({}, {}) {} x {} px{turned}",
        placement.x, placement.y, placement.width, placement.height
    )
}

/// Width, height and top-down rows of BGR bytes (each row padded with zeros
/// to a multiple of 4 bytes), the way a Windows bitmap wants them. The image
/// is turned clockwise first when `rotate` is set.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn bgr_rows(image: &RgbImage, rotate: bool) -> (u32, u32, Vec<u8>) {
    let rotated;
    let image = if rotate {
        rotated = imageops::rotate90(image);
        &rotated
    } else {
        image
    };
    let (width, height) = image.dimensions();
    let stride = (width as usize * 3).next_multiple_of(4);
    let mut rows = vec![0u8; stride * height as usize];
    for (y, row) in image.rows().enumerate() {
        let (line, _) = rows[y * stride..].as_chunks_mut::<3>();
        for (pixel, out) in row.zip(line) {
            *out = [pixel[2], pixel[1], pixel[0]];
        }
    }
    (width, height, rows)
}

/// `text` as UTF-16 with a trailing 0, for Windows calls.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The message shown when printing fails. It names the printer when one was
/// chosen and says where the print was saved.
pub fn print_error_message(target: &PrintTarget, reason: &str, saved: &Path) -> String {
    let shown = match saved.file_name() {
        Some(name) => Path::new(PRINTS_DIR).join(name).display().to_string(),
        None => saved.display().to_string(),
    };
    match target {
        PrintTarget::Printer(name) => format!(
            "No se pudo imprimir en «{name}»: {reason}. La impresión quedó guardada en {shown}."
        ),
        _ => format!("No se pudo imprimir: {reason}. La impresión quedó guardada en {shown}."),
    }
}

/// Arguments for `rundll32` that open the printer's maintenance dialog.
/// `Command` quotes the printer name when it runs.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn maintenance_args(printer: &str) -> Vec<String> {
    ["printui.dll,PrintUIEntry", "/e", "/n", printer]
        .map(String::from)
        .to_vec()
}

/// The first path that is Canon's maintenance tool shortcut: a ".lnk" whose
/// name contains "ij printer assistant tool", ignoring case.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn find_maintenance_shortcut(paths: &[PathBuf]) -> Option<PathBuf> {
    paths
        .iter()
        .find(|path| {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            name.contains("ij printer assistant tool") && name.ends_with(".lnk")
        })
        .cloned()
}

/// The program and arguments that print `file`: every `{file}` in the
/// arguments becomes the file's path, or the path is added at the end when
/// no argument mentions `{file}`. `None` when no print command is set.
pub fn print_command_args(command: &[String], file: &Path) -> Option<(String, Vec<String>)> {
    let (program, args) = command.split_first()?;
    let path = file.display().to_string();
    let mut args: Vec<String> = args
        .iter()
        .map(|arg| arg.replace("{file}", &path))
        .collect();
    if !command[1..].iter().any(|arg| arg.contains("{file}")) {
        args.push(path);
    }
    Some((program.clone(), args))
}

/// Runs the print command for `file` and waits for it to finish. Does
/// nothing when no print command is set.
pub fn send_to_printer(command: &[String], file: &Path) -> anyhow::Result<()> {
    let Some((program, args)) = print_command_args(command, file) else {
        return Ok(());
    };
    let status = Command::new(&program)
        .args(&args)
        .stdin(Stdio::null())
        .status()
        .with_context(|| format!("No se pudo ejecutar el comando de impresión «{program}»"))?;
    if !status.success() {
        bail!("El comando de impresión «{program}» falló ({status})");
    }
    Ok(())
}

/// What `target` gets of `image`: a chosen printer gets it adjusted with
/// `colors` (borrowed when they are all 0); the print command and nowhere
/// get it as composed.
pub fn image_for<'a>(
    target: &PrintTarget,
    image: &'a RgbImage,
    colors: &PrintColors,
) -> Cow<'a, RgbImage> {
    match target {
        PrintTarget::Printer(_) => adjust(image, colors),
        _ => Cow::Borrowed(image),
    }
}

/// Sends a saved print to `target`: the print command gets the saved
/// `file`, a chosen printer gets `image` (the same print) adjusted with
/// `colors` through Windows, inside a margin of `margin_mm` on every side,
/// and `Nowhere` does nothing.
pub fn send_print(
    target: &PrintTarget,
    file: &Path,
    image: &RgbImage,
    margin_mm: f32,
    colors: &PrintColors,
) -> anyhow::Result<()> {
    match target {
        PrintTarget::Command(command) => send_to_printer(command, file),
        PrintTarget::Printer(name) => {
            print_directly(name, file, &image_for(target, image, colors), margin_mm)
        }
        PrintTarget::Nowhere => Ok(()),
    }
}

/// How a test print ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestPrintEnd {
    /// It went to the printer.
    Sent,
    /// No print has been saved yet.
    NoPrint,
    /// The newest print could not be read.
    Unreadable { file: String, reason: String },
    /// The printer did not take it.
    Failed { printer: String, reason: String },
}

/// Prints the newest saved print again on `printer`, with its margin and
/// colors, to see them on paper. Nothing is saved.
pub fn print_test(
    output_dir: &Path,
    printer: &str,
    margin_mm: f32,
    colors: &PrintColors,
) -> TestPrintEnd {
    let Some(path) = newest_print(output_dir) else {
        log::warn!("Test print: no saved print found");
        return TestPrintEnd::NoPrint;
    };
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    log::info!(
        "Test print: {} on {printer:?}, colors {colors}, margin {margin_mm} mm",
        path.display()
    );
    let image = match image::open(&path) {
        Ok(image) => image.to_rgb8(),
        Err(e) => {
            log::error!("Test print: could not read {}: {e}", path.display());
            return TestPrintEnd::Unreadable {
                file,
                reason: e.to_string(),
            };
        }
    };
    match send_print(
        &PrintTarget::Printer(printer.to_string()),
        &path,
        &image,
        margin_mm,
        colors,
    ) {
        Ok(()) => {
            log::info!("Test print: sent {file} to {printer:?}");
            TestPrintEnd::Sent
        }
        Err(e) => {
            let reason = format!("{e:#}");
            log::error!("Test print: could not print {file} on {printer:?}: {reason}");
            TestPrintEnd::Failed {
                printer: printer.to_string(),
                reason,
            }
        }
    }
}

/// Prints `image` on the printer called `name`, listed in Windows' print
/// queue under the saved file's name, inside a margin of `margin_mm`.
#[cfg(windows)]
fn print_directly(name: &str, file: &Path, image: &RgbImage, margin_mm: f32) -> anyhow::Result<()> {
    super::windows::print_image(name, &document_name(file), image, margin_mm)
}

#[cfg(not(windows))]
fn print_directly(
    _name: &str,
    _file: &Path,
    _image: &RgbImage,
    _margin_mm: f32,
) -> anyhow::Result<()> {
    bail!("imprimir directo solo funciona en Windows")
}

/// The name of a print job in Windows' print queue: "PhotoBooth" and the
/// saved file's name (the whole path when it has no file name).
#[cfg_attr(not(windows), allow(dead_code))]
fn document_name(file: &Path) -> String {
    match file.file_name() {
        Some(name) => format!("PhotoBooth {}", name.to_string_lossy()),
        None => format!("PhotoBooth {}", file.display()),
    }
}

/// The printers installed in Windows, sorted ignoring case. Empty on other
/// systems, and when Windows cannot list them (the reason is logged).
pub fn installed_printers() -> Vec<String> {
    #[cfg(windows)]
    {
        match super::windows::installed_printers() {
            Ok(mut printers) => {
                printers.sort_by_key(|name| name.to_lowercase());
                printers
            }
            Err(e) => {
                log::warn!("Could not list the printers: {e:#}");
                Vec::new()
            }
        }
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Windows' default printer, if it has one. `None` on other systems.
pub fn default_printer() -> Option<String> {
    #[cfg(windows)]
    {
        super::windows::default_printer()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Opens the printer's maintenance (cleaning, nozzle check…): Canon's IJ
/// Printer Assistant Tool from its Start menu shortcut, otherwise the chosen
/// printer's printing preferences, which hold Canon's Maintenance tab. Only
/// on Windows.
pub fn open_maintenance(printer: Option<&str>) -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        use super::windows::{open_with_shell, start_menu_shortcuts};
        if let Some(shortcut) = find_maintenance_shortcut(&start_menu_shortcuts()) {
            match open_with_shell(&shortcut) {
                Ok(()) => return Ok(()),
                Err(e) => log::warn!("Could not open {}: {e:#}", shortcut.display()),
            }
        }
        let Some(printer) = printer else {
            bail!("elige una impresora");
        };
        // Not waited for: the preferences stay open as long as the operator
        // likes.
        Command::new("rundll32")
            .args(maintenance_args(printer))
            .spawn()
            .context("Windows no pudo abrir las preferencias de la impresora (rundll32)")?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = printer;
        bail!("abrir el mantenimiento solo funciona en Windows")
    }
}

/// Creates `dir` if it is missing and opens it in the file browser
/// (Explorer on Windows, Finder on macOS).
pub fn open_folder(dir: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(dir)
        .with_context(|| format!("no se pudo crear la carpeta {}", dir.display()))?;
    #[cfg(windows)]
    {
        super::windows::open_with_shell(dir)
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let status = Command::new(opener)
            .arg(dir)
            .stdin(Stdio::null())
            .status()
            .with_context(|| format!("no se pudo ejecutar «{opener}»"))?;
        if !status.success() {
            bail!("«{opener}» falló ({status})");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::print::color::{Adjustment, PrintColors};
    use crate::print::margins::{Margins, Side, tests::sides};
    use image::{Rgb, RgbImage};
    use std::path::PathBuf;

    #[test]
    fn empty_command_means_no_printing() {
        let file = Path::new("/x/p.jpg");
        assert_eq!(print_command_args(&[], file), None);
    }

    #[test]
    fn placeholder_is_replaced_everywhere() {
        let file = Path::new("/x/p.jpg");
        let cmd = ["lp", "-t", "{file}", "--file={file}"].map(String::from);
        assert_eq!(
            print_command_args(&cmd, file),
            Some((
                "lp".into(),
                vec!["-t".into(), "/x/p.jpg".into(), "--file=/x/p.jpg".into()]
            ))
        );
    }

    #[test]
    fn path_is_appended_without_placeholder() {
        let file = Path::new("/x/p.jpg");
        assert_eq!(
            print_command_args(&["lp".to_string()], file),
            Some(("lp".into(), vec!["/x/p.jpg".into()]))
        );
    }

    #[test]
    fn missing_program_is_reported_by_name() {
        let file = Path::new("/x/p.jpg");
        let err = send_to_printer(&["no-such-printer-command-xyz".to_string()], file).unwrap_err();
        assert!(
            format!("{err:#}").contains(
                "No se pudo ejecutar el comando de impresión «no-such-printer-command-xyz»"
            )
        );
    }

    #[cfg(unix)]
    #[test]
    fn exit_status_is_checked() {
        let file = Path::new("/x/p.jpg");
        assert!(send_to_printer(&["true".to_string()], file).is_ok());
        assert!(
            format!(
                "{:#}",
                send_to_printer(&["false".to_string()], file).unwrap_err()
            )
            .contains("El comando de impresión «false» falló")
        );
    }

    #[test]
    fn the_print_command_wins_then_the_chosen_printer() {
        assert_eq!(
            print_target(&["lp".into()], Some("Canon")),
            PrintTarget::Command(vec!["lp".into()])
        );
        assert_eq!(
            print_target(&[], Some("Canon G1010 series")),
            PrintTarget::Printer("Canon G1010 series".into())
        );
        assert_eq!(print_target(&[], None), PrintTarget::Nowhere);
    }

    #[test]
    fn a_portrait_print_fills_a_portrait_page() {
        assert_eq!(
            place_on_page((1200, 1800), (4800, 7200)),
            Placement {
                rotate: false,
                x: 0,
                y: 0,
                width: 4800,
                height: 7200
            }
        );
    }

    #[test]
    fn a_landscape_page_rotates_the_print() {
        assert_eq!(
            place_on_page((1200, 1800), (7200, 4800)),
            Placement {
                rotate: true,
                x: 0,
                y: 0,
                width: 7200,
                height: 4800
            }
        );
    }

    #[test]
    fn other_shapes_are_centered_without_cropping() {
        assert_eq!(
            place_on_page((1200, 1800), (4760, 7000)),
            Placement {
                rotate: false,
                x: 46,
                y: 0,
                width: 4667,
                height: 7000
            }
        );
        assert_eq!(
            place_on_page((1200, 1800), (4800, 8000)),
            Placement {
                rotate: false,
                x: 0,
                y: 400,
                width: 4800,
                height: 7200
            }
        );
    }

    #[test]
    fn empty_sizes_place_nothing() {
        let nothing = Placement {
            rotate: false,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
        assert_eq!(place_on_page((0, 1800), (4800, 7200)), nothing);
        assert_eq!(place_on_page((1200, 1800), (0, 7200)), nothing);
        assert_eq!(place_on_page((1200, 1800), (4800, -1)), nothing);
    }

    #[test]
    fn bitmap_rows_are_bgr_and_padded_to_four_bytes() {
        let image = RgbImage::from_raw(3, 2, (1..=18).collect()).unwrap();
        assert_eq!(
            bgr_rows(&image, false),
            (
                3,
                2,
                vec![
                    3, 2, 1, 6, 5, 4, 9, 8, 7, 0, 0, 0, 12, 11, 10, 15, 14, 13, 18, 17, 16, 0, 0, 0
                ]
            )
        );
        assert_eq!(
            bgr_rows(&image, true),
            (
                2,
                3,
                vec![
                    12, 11, 10, 3, 2, 1, 0, 0, 15, 14, 13, 6, 5, 4, 0, 0, 18, 17, 16, 9, 8, 7, 0, 0
                ]
            )
        );
    }

    #[test]
    fn printer_names_keep_accents_and_spaces() {
        let name = "Impresora Añil (Copia 1)";
        let w = wide(name);
        assert_eq!(w.last(), Some(&0));
        assert_eq!(String::from_utf16(&w[..w.len() - 1]).unwrap(), name);
        assert_eq!(
            maintenance_args(name),
            ["printui.dll,PrintUIEntry", "/e", "/n", name]
        );
    }

    #[test]
    fn print_errors_name_the_printer_and_the_saved_file() {
        let saved = Path::new("fotos")
            .join("2026-12-04")
            .join("impresiones")
            .join("photobooth_20261204_210000_print.jpg");
        let shown = Path::new("impresiones")
            .join("photobooth_20261204_210000_print.jpg")
            .display()
            .to_string();
        let message = print_error_message(
            &PrintTarget::Printer("Canon G1010 series".into()),
            "la impresora no respondió",
            &saved,
        );
        assert_eq!(
            message,
            format!(
                "No se pudo imprimir en «Canon G1010 series»: la impresora no respondió. La impresión quedó guardada en {shown}."
            )
        );
        let message =
            print_error_message(&PrintTarget::Command(vec!["lp".into()]), "falló", &saved);
        assert!(message.starts_with("No se pudo imprimir: falló.") && message.contains(&shown));
    }

    #[test]
    fn the_maintenance_shortcut_is_found_regardless_of_case() {
        let start = PathBuf::from_iter([
            "ProgramData",
            "Microsoft",
            "Windows",
            "Start Menu",
            "Programs",
            "Canon Utilities",
        ]);
        let paths = vec![
            start.join("IJ Scan Utility.lnk"),
            start.join("canon ij printer assistant tool.LNK"),
            start.join("Léeme.txt"),
        ];
        assert_eq!(find_maintenance_shortcut(&paths), Some(paths[1].clone()));
        assert_eq!(find_maintenance_shortcut(&paths[..1]), None);
        assert_eq!(
            find_maintenance_shortcut(&[start.join("IJ Printer Assistant Tool.exe")]),
            None
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn printing_to_a_printer_needs_windows() {
        let dir = tempfile::tempdir().unwrap();
        let error = send_print(
            &PrintTarget::Printer("Canon".into()),
            &dir.path().join("p.jpg"),
            &RgbImage::new(4, 6),
            1.0,
            &PrintColors::default(),
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("Windows"));
        assert!(installed_printers().is_empty() && default_printer().is_none());
        assert!(open_maintenance(Some("Canon")).is_err());
    }

    #[test]
    fn only_a_chosen_printer_gets_the_colors() {
        let print = RgbImage::from_pixel(2, 3, Rgb([128, 128, 128]));
        let mut yellow = PrintColors::default();
        yellow.step(Adjustment::Yellow, 10);
        let canon = PrintTarget::Printer("Canon G1010 series".into());
        assert_eq!(
            image_for(&canon, &print, &yellow).get_pixel(1, 2).0,
            [128, 128, 64]
        );
        for other in [
            PrintTarget::Command(vec!["lp".into()]),
            PrintTarget::Nowhere,
        ] {
            assert!(
                matches!(image_for(&other, &print, &yellow), Cow::Borrowed(_)),
                "{other:?}"
            );
        }
        assert!(matches!(
            image_for(&canon, &print, &PrintColors::default()),
            Cow::Borrowed(_)
        ));
        assert_eq!(
            print.get_pixel(1, 2).0,
            [128, 128, 128],
            "the print itself never changes"
        );
    }

    /// `output_dir/2026-12-09/impresiones`, made.
    fn prints_folder(output_dir: &Path) -> PathBuf {
        let prints = output_dir.join("2026-12-09").join(PRINTS_DIR);
        fs::create_dir_all(&prints).unwrap();
        prints
    }

    #[test]
    fn a_test_print_without_prints_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let end = print_test(
            dir.path(),
            "Canon G1010 series",
            1.0,
            &PrintColors::default(),
        );
        assert_eq!(end, TestPrintEnd::NoPrint);
    }

    #[test]
    fn a_test_print_that_cannot_be_read_names_the_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            prints_folder(dir.path()).join("photobooth_20261209_153000_print.jpg"),
            b"no es un JPEG",
        )
        .unwrap();
        let end = print_test(
            dir.path(),
            "Canon G1010 series",
            1.0,
            &PrintColors::default(),
        );
        let TestPrintEnd::Unreadable { file, reason } = end else {
            panic!("{end:?}")
        };
        assert_eq!(file, "photobooth_20261209_153000_print.jpg");
        assert!(!reason.is_empty());
    }

    #[cfg(not(windows))]
    #[test]
    fn a_gray_print_reaches_the_printer() {
        // Saved by another program, in gray: read and converted like any print,
        // so here it fails only where printing does.
        let dir = tempfile::tempdir().unwrap();
        let path = prints_folder(dir.path()).join("photobooth_20261209_153000_print.jpg");
        image::GrayImage::from_pixel(12, 18, image::Luma([128]))
            .save(path)
            .unwrap();
        let end = print_test(
            dir.path(),
            "Canon G1010 series",
            1.0,
            &PrintColors::default(),
        );
        let TestPrintEnd::Failed { printer, reason } = end else {
            panic!("{end:?}")
        };
        assert_eq!(printer, "Canon G1010 series");
        assert!(reason.contains("Windows"), "{reason}");
    }

    #[test]
    fn nowhere_prints_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            send_print(
                &PrintTarget::Nowhere,
                &dir.path().join("p.jpg"),
                &RgbImage::new(4, 6),
                0.0,
                &PrintColors::default()
            )
            .is_ok()
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_printer_list_can_be_read() {
        let printers = installed_printers();
        let mut sorted = printers.clone();
        sorted.sort_by_key(|name| name.to_lowercase());
        assert_eq!(printers, sorted);
        assert!(default_printer().is_none_or(|name| !name.is_empty()));
    }

    #[test]
    fn print_jobs_are_named_after_the_file() {
        let saved = Path::new("fotos")
            .join("2026-12-04")
            .join("impresiones")
            .join("photobooth_20261204_210000_print.jpg");
        assert_eq!(
            document_name(&saved),
            "PhotoBooth photobooth_20261204_210000_print.jpg"
        );
        assert_eq!(document_name(Path::new("..")), "PhotoBooth ..");
    }

    #[test]
    fn no_margin_places_as_before() {
        for (image, area) in [
            ((1200, 1800), (1200, 1800)),
            ((1200, 1800), (4760, 7200)),
            ((1800, 1200), (1200, 1800)),
            ((1200, 1800), (7200, 4760)),
        ] {
            assert_eq!(
                place_with_margin(image, area, (0, 0)),
                Some(place_on_page(image, area))
            );
        }
    }

    #[test]
    fn a_margin_shrinks_and_centers() {
        let placed = |x, y, width, height| {
            Some(Placement {
                rotate: false,
                x,
                y,
                width,
                height,
            })
        };
        // 1 mm at 300 dpi.
        assert_eq!(margin_pixels(1.0, 300), 12);
        assert_eq!(
            place_with_margin((1200, 1800), (1200, 1800), (12, 12)),
            placed(12, 18, 1176, 1764)
        );
        // 1 mm at 600 dpi.
        assert_eq!(margin_pixels(1.0, 600), 24);
        assert_eq!(
            place_with_margin((1200, 1800), (2400, 3600), (24, 24)),
            placed(24, 36, 2352, 3528)
        );
    }

    #[test]
    fn a_margin_that_leaves_less_than_half_is_ignored() {
        assert_eq!(place_with_margin((1200, 1800), (100, 150), (26, 0)), None);
        assert!(place_with_margin((1200, 1800), (100, 150), (25, 0)).is_some());
        assert_eq!(place_with_margin((1200, 1800), (100, 150), (0, 38)), None);
    }

    #[test]
    fn margin_pixels_handle_odd_resolutions() {
        assert_eq!(
            [(1.0, 0), (1.0, -5), (0.0, 600), (5.0, 300), (1.0, 360)]
                .map(|(mm, dpi)| margin_pixels(mm, dpi)),
            [0, 0, 0, 59, 14]
        );
    }

    #[test]
    fn no_margins_place_as_before() {
        for (image, area) in [
            ((1200, 1800), (1200, 1800)),
            ((1200, 1800), (4760, 7200)),
            ((1800, 1200), (1200, 1800)),
            ((1200, 1800), (7200, 4760)),
        ] {
            for dpi in [(300, 300), (600, 300)] {
                assert_eq!(
                    place_with_margins(image, area, dpi, &Margins::default()),
                    Some(place_on_page(image, area))
                );
            }
        }
        let nothing = Placement {
            rotate: false,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        };
        assert_eq!(
            place_with_margins((1200, 1800), (0, 0), (300, 300), &Margins::uniform(2.0)),
            Some(nothing)
        );
    }

    #[test]
    fn the_designs_placements() {
        let at = |rotate, x, y, width, height| {
            Some(Placement {
                rotate,
                x,
                y,
                width,
                height,
            })
        };
        // A print of 1200 x 1800; the margins are top, bottom, left, right.
        let cases = [
            (
                (1200, 1800),
                (300, 300),
                [0.0; 4],
                at(false, 0, 0, 1200, 1800),
            ),
            (
                (1200, 1800),
                (300, 300),
                [1.5, 3.0, 1.5, 3.0],
                at(false, 18, 18, 1147, 1747),
            ),
            (
                (1800, 1200),
                (300, 300),
                [1.5, 3.0, 0.0, 0.0],
                at(true, 35, 0, 1747, 1200),
            ),
            (
                (1200, 1800),
                (600, 300),
                [1.0; 4],
                at(false, 24, 12, 1152, 1776),
            ),
            (
                (2550, 3300),
                (300, 300),
                [1.5, 3.0, 1.5, 3.0],
                at(false, 193, 18, 2147, 3247),
            ),
            ((100, 150), (300, 300), [0.0, 0.0, 2.5, 2.0], None),
            (
                (100, 150),
                (300, 300),
                [0.0, 0.0, 2.0, 2.0],
                at(false, 24, 0, 52, 150),
            ),
            // Turned, the top and bottom margins go across, at the first resolution.
            (
                (1800, 1200),
                (600, 300),
                [1.0, 1.0, 0.0, 0.0],
                at(true, 24, 0, 1752, 1200),
            ),
            // An unknown resolution means no margin on that axis.
            (
                (1200, 1800),
                (0, 300),
                [2.0; 4],
                at(false, 0, 24, 1200, 1752),
            ),
            (
                (1200, 1800),
                (300, -1),
                [2.0; 4],
                at(false, 24, 0, 1152, 1800),
            ),
        ];
        for (area, dpi, mm, expected) in cases {
            let margins = sides(mm);
            assert_eq!(
                place_with_margins((1200, 1800), area, dpi, &margins),
                expected,
                "{area:?} at {dpi:?}, {margins}"
            );
        }
    }

    #[test]
    fn each_margin_moves_only_its_own_edge() {
        // The page's edges: left, top, right, bottom. 2 mm is 24 px at 300 dpi.
        let edges = |p: Placement| (p.x, p.y, p.x + p.width, p.y + p.height);
        let only = |side| {
            let mut margins = Margins::default();
            margins.step(side, 4);
            margins
        };
        let upright = [
            (Side::Top, (0, 24, 1200, 1800)),
            (Side::Bottom, (0, 0, 1200, 1776)),
            (Side::Left, (24, 0, 1200, 1800)),
            (Side::Right, (0, 0, 1176, 1800)),
        ];
        for (side, expected) in upright {
            let placed =
                place_with_margins((1200, 1800), (1200, 1800), (300, 300), &only(side)).unwrap();
            assert_eq!(edges(placed), expected, "{side:?}");
        }
        // Turned clockwise: the print's top is the page's right, its right the
        // page's bottom, its bottom the page's left, its left the page's top.
        let turned = [
            (Side::Top, (0, 0, 1776, 1200)),
            (Side::Right, (0, 0, 1800, 1176)),
            (Side::Bottom, (24, 0, 1800, 1200)),
            (Side::Left, (0, 24, 1800, 1200)),
        ];
        for (side, expected) in turned {
            let placed =
                place_with_margins((1200, 1800), (1800, 1200), (300, 300), &only(side)).unwrap();
            assert!(placed.rotate);
            assert_eq!(edges(placed), expected, "{side:?} turned");
        }
    }

    #[test]
    fn the_print_line_names_the_margins_and_where_the_print_went() {
        let upright = Placement {
            rotate: false,
            x: 18,
            y: 18,
            width: 1147,
            height: 1747,
        };
        assert_eq!(
            print_place_text(Some(&sides([1.5, 3.0, 1.5, 3.0])), &upright),
            "margins top 1.5, bottom 3.0, left 1.5, right 3.0 mm, print at (18, 18) 1147 x 1747 px"
        );
        let turned = Placement {
            rotate: true,
            x: 35,
            y: 0,
            width: 1747,
            height: 1200,
        };
        assert_eq!(
            print_place_text(None, &turned),
            "without margins, print at (35, 0) 1747 x 1200 px, turned"
        );
    }
}
