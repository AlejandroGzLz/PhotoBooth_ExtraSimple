//! Windows' own printing (GDI), the printer list, the default printer, and
//! opening files and folders with the shell. `printer.rs` wraps these for
//! every system.
//!
//! Every Win32 call's result is checked. Each call runs with the thread's
//! last error cleared first, so the code read after a failure is that call's
//! (0 when it set none).

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::{fs, iter, slice};

use anyhow::bail;
use image::RgbImage;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, GetLastError, SetLastError};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDCW, DIB_RGB_COLORS, DeleteDC, GDI_ERROR,
    GetDeviceCaps, HALFTONE, HDC, HORZRES, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT, PHYSICALOFFSETX,
    PHYSICALOFFSETY, PHYSICALWIDTH, SRCCOPY, SetBrushOrgEx, SetStretchBltMode, StretchDIBits,
    VERTRES,
};
use windows_sys::Win32::Graphics::Printing::{
    EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL,
    PRINTER_INFO_4W,
};
use windows_sys::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::margins::Margins;
use super::printer::{bgr_rows, place_on_page, place_with_margins, print_place_text, wide};

/// How deep under the Start menu's program folders shortcuts are looked for
/// (1 would be only the files directly in them).
const SHORTCUT_LEVELS: u32 = 4;

/// The names of the local printers and the printer connections, in the
/// order Windows lists them.
pub fn installed_printers() -> anyhow::Result<Vec<String>> {
    // Level 4 (PRINTER_INFO_4W) holds just the names, and is quick.
    const LEVEL: u32 = 4;
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut needed, mut count) = (0, 0);
    // SAFETY: with no buffer (null, 0 bytes) the call only writes the bytes
    // it needs and a count, into two live locals.
    let (listed, error) = with_last_error(|| unsafe {
        EnumPrintersW(flags, null(), LEVEL, null_mut(), 0, &mut needed, &mut count)
    });
    if listed != 0 || needed == 0 {
        if listed == 0 {
            log::warn!("EnumPrintersW failed (error {error}); no printers listed");
        }
        return Ok(Vec::new());
    }
    // `needed` bytes, aligned for the PRINTER_INFO_4W that start the buffer.
    let mut buffer = vec![0u64; needed.div_ceil(8) as usize];
    let size = needed;
    // SAFETY: `buffer` holds at least `size` bytes, is aligned for
    // PRINTER_INFO_4W, and outlives the call; the counters are live locals.
    let (listed, error) = with_last_error(|| unsafe {
        EnumPrintersW(
            flags,
            null(),
            LEVEL,
            buffer.as_mut_ptr().cast(),
            size,
            &mut needed,
            &mut count,
        )
    });
    if listed == 0 {
        bail!("EnumPrintersW failed (error {error})");
    }
    let count = count as usize;
    if count > size_of_val(buffer.as_slice()) / size_of::<PRINTER_INFO_4W>() {
        bail!("EnumPrintersW listed {count} printers, more than its buffer holds");
    }
    // SAFETY: Windows wrote `count` PRINTER_INFO_4W at the start of `buffer`
    // (they fit, checked above), which is aligned for them.
    let infos = unsafe { slice::from_raw_parts(buffer.as_ptr().cast::<PRINTER_INFO_4W>(), count) };
    let names = infos
        .iter()
        .filter(|info| !info.pPrinterName.is_null())
        .map(|info| {
            let name = info.pPrinterName;
            // SAFETY: Windows wrote each name into `buffer`, which is still
            // alive, as a string that ends with a 0.
            let name = unsafe {
                let len = (0..).take_while(|&i| *name.add(i) != 0).count();
                slice::from_raw_parts(name, len)
            };
            String::from_utf16_lossy(name)
        })
        .filter(|name| !name.is_empty())
        .collect();
    Ok(names)
}

/// Windows' default printer, if it has one.
pub fn default_printer() -> Option<String> {
    let mut size = 0;
    // SAFETY: with no buffer the call fails on purpose and only writes the
    // characters the name needs (its 0 included) into a live local.
    let (_, error) = with_last_error(|| unsafe { GetDefaultPrinterW(null_mut(), &mut size) });
    if size == 0 {
        // ERROR_FILE_NOT_FOUND: there is no default printer.
        if error != ERROR_FILE_NOT_FOUND {
            log::warn!("GetDefaultPrinterW failed (error {error})");
        }
        return None;
    }
    let mut buffer = vec![0u16; size as usize];
    // SAFETY: `buffer` holds `size` characters and outlives the call.
    let (found, error) =
        with_last_error(|| unsafe { GetDefaultPrinterW(buffer.as_mut_ptr(), &mut size) });
    if found == 0 {
        log::warn!("GetDefaultPrinterW failed (error {error})");
        return None;
    }
    let len = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len])).filter(|name| !name.is_empty())
}

/// Prints `image` on one page of `printer`, with the printer's own default
/// settings (paper, paper type, borderless), as `document` in Windows' print
/// queue, inside `margins`. Done when the job is
/// in the queue. On a failure the document is aborted; the printer's device
/// context is always deleted.
pub fn print_image(
    printer: &str,
    document: &str,
    image: &RgbImage,
    margins: &Margins,
) -> anyhow::Result<()> {
    // Dropped in reverse order: the document is aborted (unless it ended)
    // before the device context is deleted.
    let dc = PrinterDc::open(printer)?;
    let job = Document::start(&dc, document)?;
    job.print_page(printer, image, margins)?;
    job.end()
}

/// Opens `path` as a double click in Explorer would: a folder in Explorer,
/// a shortcut's program.
pub fn open_with_shell(path: &Path) -> anyhow::Result<()> {
    // The shell finds a full path more surely than a relative one.
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let file: Vec<u16> = full
        .as_os_str()
        .encode_wide()
        .chain(iter::once(0))
        .collect();
    let verb = wide("open");
    // SAFETY: `verb` and `file` end with a 0 and outlive the call; no owner
    // window, parameters or working folder (null).
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    // Not a real handle: a number, above 32 on success, else the error.
    let code = result as isize;
    if code <= 32 {
        bail!(
            "Windows no pudo abrir {} (ShellExecuteW, error {code})",
            path.display()
        );
    }
    Ok(())
}

/// The `.lnk` files up to [`SHORTCUT_LEVELS`] levels under the Start menu's
/// program folders: all users' first, then the current user's.
pub fn start_menu_shortcuts() -> Vec<PathBuf> {
    let mut shortcuts = Vec::new();
    for base in ["ProgramData", "APPDATA"] {
        if let Some(base) = std::env::var_os(base) {
            let programs = Path::new(&base).join(r"Microsoft\Windows\Start Menu\Programs");
            add_shortcuts(&programs, SHORTCUT_LEVELS, &mut shortcuts);
        }
    }
    shortcuts
}

/// Adds the `.lnk` files up to `levels` deep under `dir` (1: only the files
/// directly in it). Unreadable folders are skipped.
fn add_shortcuts(dir: &Path, levels: u32, shortcuts: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if levels > 1 {
                add_shortcuts(&path, levels - 1, shortcuts);
            }
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"))
        {
            shortcuts.push(path);
        }
    }
}

/// A printer's device context, deleted when dropped.
struct PrinterDc(HDC);

impl PrinterDc {
    /// Opens `printer` with its own default settings.
    fn open(printer: &str) -> anyhow::Result<PrinterDc> {
        let device = wide(printer);
        // SAFETY: `device` ends with a 0 and outlives the call; no driver,
        // port or settings (null: the printer's own defaults).
        let (hdc, error) =
            with_last_error(|| unsafe { CreateDCW(null(), device.as_ptr(), null(), null()) });
        if hdc.is_null() {
            bail!("Windows no encontró la impresora (CreateDCW, error {error})");
        }
        Ok(PrinterDc(hdc))
    }
}

impl Drop for PrinterDc {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateDCW and is not used after this.
        let (deleted, error) = with_last_error(|| unsafe { DeleteDC(self.0) });
        if deleted == 0 {
            log::warn!("DeleteDC failed (error {error})");
        }
    }
}

/// A document being printed, aborted when dropped before it ended.
struct Document<'a> {
    dc: &'a PrinterDc,
    ended: bool,
}

impl<'a> Document<'a> {
    /// Starts a document called `name` in Windows' print queue.
    fn start(dc: &'a PrinterDc, name: &str) -> anyhow::Result<Document<'a>> {
        let name = wide(name);
        let info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: name.as_ptr(),
            ..Default::default()
        };
        // SAFETY: `info` and the name it points to (ending with a 0) outlive
        // the call; no output file or data type (null).
        let (job, error) = with_last_error(|| unsafe { StartDocW(dc.0, &info) });
        if job <= 0 {
            bail!("Windows no pudo empezar el documento (StartDocW, error {error})");
        }
        Ok(Document { dc, ended: false })
    }

    /// Draws `image` on a new page, in its no-margin place (`place_on_page`'s)
    /// with each edge moved in by its own margin and stretched to fill what is
    /// left (see `place_with_margins`; turned when the page is landscape), and
    /// ends the page.
    fn print_page(&self, printer: &str, image: &RgbImage, margins: &Margins) -> anyhow::Result<()> {
        let hdc = self.dc.0;
        // SAFETY: `hdc` is a printer DC with a document started.
        let (started, error) = with_last_error(|| unsafe { StartPage(hdc) });
        if started <= 0 {
            bail!("Windows no pudo empezar la página (StartPage, error {error})");
        }
        // SAFETY: GetDeviceCaps only reads a setting of a live DC.
        let caps = |index: u32| unsafe { GetDeviceCaps(hdc, index as i32) };
        let (width, height) = (caps(HORZRES), caps(VERTRES));
        let dpi = (caps(LOGPIXELSX), caps(LOGPIXELSY));
        let (placement, margins) =
            match place_with_margins(image.dimensions(), (width, height), dpi, margins) {
                Some(placement) => (placement, Some(margins)),
                None => {
                    log::warn!(
                        "Margins {margins} leave too little of the page; printing without them"
                    );
                    (place_on_page(image.dimensions(), (width, height)), None)
                }
            };
        log::info!(
            "Printer {printer:?}: printable area {width} x {height} px, paper {} x {} px, \
             printable area offset ({}, {}) px, {} x {} dpi, {}",
            caps(PHYSICALWIDTH),
            caps(PHYSICALHEIGHT),
            caps(PHYSICALOFFSETX),
            caps(PHYSICALOFFSETY),
            dpi.0,
            dpi.1,
            print_place_text(margins, &placement),
        );
        if placement.width == 0 || placement.height == 0 {
            bail!("Windows no informó el tamaño de la hoja (GetDeviceCaps: {width} × {height})");
        }
        let (bitmap_width, bitmap_height, rows) = bgr_rows(image, placement.rotate);
        let (Ok(source_width), Ok(source_height)) =
            (i32::try_from(bitmap_width), i32::try_from(bitmap_height))
        else {
            bail!("la impresión es demasiado grande ({bitmap_width} × {bitmap_height} píxeles)");
        };
        let bitmap = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: source_width,
                // Negative: the rows go from the top down.
                biHeight: -source_height,
                biPlanes: 1,
                biBitCount: 24,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // Halftone stretches photos best. Without it the print only looks
        // coarser, so a failure here is logged and printing goes on.
        // SAFETY: sets a mode of a live DC.
        let (mode, error) = with_last_error(|| unsafe { SetStretchBltMode(hdc, HALFTONE) });
        if mode == 0 {
            log::warn!("SetStretchBltMode failed (error {error}); printing anyway");
        }
        // Halftone needs the brush origin set after the mode.
        // SAFETY: sets the brush origin of a live DC; the old one is not
        // wanted (null).
        let (moved, error) = with_last_error(|| unsafe { SetBrushOrgEx(hdc, 0, 0, null_mut()) });
        if moved == 0 {
            log::warn!("SetBrushOrgEx failed (error {error}); printing anyway");
        }
        // SAFETY: `rows` holds `source_height` rows of `source_width` 24-bit
        // pixels, each row padded to 4 bytes, as `bitmap` says; both outlive
        // the call.
        let (lines, error) = with_last_error(|| unsafe {
            StretchDIBits(
                hdc,
                placement.x,
                placement.y,
                placement.width,
                placement.height,
                0,
                0,
                source_width,
                source_height,
                rows.as_ptr().cast(),
                &bitmap,
                DIB_RGB_COLORS,
                SRCCOPY,
            )
        });
        // A negative count is no failure: Windows gives one for mirrored
        // content, and this bitmap is top-down.
        if lines == 0 || lines == GDI_ERROR {
            bail!("Windows no pudo enviar la página (StretchDIBits, error {error})");
        }
        // SAFETY: `hdc` has a page started.
        let (ended, error) = with_last_error(|| unsafe { EndPage(hdc) });
        if ended <= 0 {
            bail!("Windows no pudo terminar la página (EndPage, error {error})");
        }
        Ok(())
    }

    /// Ends the document: the job goes to the print queue.
    fn end(mut self) -> anyhow::Result<()> {
        // SAFETY: the DC has this document started, with its page ended.
        let (ended, error) = with_last_error(|| unsafe { EndDoc(self.dc.0) });
        if ended <= 0 {
            bail!("Windows no pudo terminar el documento (EndDoc, error {error})");
        }
        self.ended = true;
        Ok(())
    }
}

impl Drop for Document<'_> {
    fn drop(&mut self) {
        if self.ended {
            return;
        }
        // SAFETY: the DC has this document started and not ended.
        let (aborted, error) = with_last_error(|| unsafe { AbortDoc(self.dc.0) });
        if aborted <= 0 {
            log::warn!("AbortDoc failed (error {error})");
        }
    }
}

/// Runs one Win32 call with the thread's last error cleared, and returns
/// its result with the error code it left: 0 when the call set none, rather
/// than an older call's error.
fn with_last_error<T>(call: impl FnOnce() -> T) -> (T, u32) {
    // SAFETY: SetLastError only writes this thread's last-error code.
    unsafe { SetLastError(0) };
    let result = call();
    // SAFETY: GetLastError only reads this thread's last-error code.
    (result, unsafe { GetLastError() })
}
