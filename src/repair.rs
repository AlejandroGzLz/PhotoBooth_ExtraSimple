//! "Reparar Windows": DISM, then SFC, in one console window run as
//! administrator.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Why the repair did not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepairError {
    /// The staff refused Windows' permission prompt.
    #[cfg_attr(not(windows), allow(dead_code))]
    Refused,
    /// Anything else, with the reason to show.
    Failed(String),
}

/// The `cmd.exe` command line: DISM, then SFC, joined with `&` (never `&&`,
/// so SFC runs even when DISM fails), in a window that stays open.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn repair_parameters() -> String {
    let steps = [
        "title Reparar Windows",
        "echo Paso 1 de 2: DISM repara la imagen de Windows. Puede tardar mucho, no cierres esta ventana.",
        "DISM /Online /Cleanup-Image /RestoreHealth",
        "echo.",
        "echo Paso 2 de 2: SFC revisa y repara los archivos de Windows.",
        "sfc /scannow",
        "echo.",
        "echo Listo. Reinicia la computadora. Ya puedes cerrar esta ventana.",
    ];
    format!("/k \"{}\"", steps.join(" & "))
}

/// `%SystemRoot%\System32\cmd.exe`, or plain `cmd.exe` without `SystemRoot`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn cmd_path(system_root: Option<&OsStr>) -> PathBuf {
    match system_root {
        Some(root) => Path::new(root).join("System32").join("cmd.exe"),
        None => PathBuf::from("cmd.exe"),
    }
}

/// Null-terminated UTF-16 for the Windows API.
#[cfg(windows)]
fn wide(text: &OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    text.encode_wide().chain(std::iter::once(0)).collect()
}

/// Runs the repair as administrator and blocks until its window closes.
/// `started` is called once Windows has started it.
#[cfg(windows)]
pub fn run_repair(started: impl FnOnce()) -> Result<(), RepairError> {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError};
    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SW_SHOWNORMAL};

    let verb = wide(OsStr::new("runas"));
    let file = wide(cmd_path(std::env::var_os("SystemRoot").as_deref()).as_os_str());
    let parameters = wide(OsStr::new(&repair_parameters()));

    // SAFETY: the buffers outlive the call; the struct is zeroed and then
    // given its size and the fields used; COM is balanced when it started.
    let (ok, code, process) = unsafe {
        let com = CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        // The owner keeps Windows' permission prompt in front instead of a
        // flashing taskbar button once the booth is minimized.
        info.hwnd = GetForegroundWindow();
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = parameters.as_ptr();
        info.nShow = SW_SHOWNORMAL;
        let ok = ShellExecuteExW(&mut info) != 0;
        let code = if ok { 0 } else { GetLastError() };
        if com >= 0 {
            CoUninitialize();
        }
        (ok, code, info.hProcess)
    };

    if !ok {
        if code == ERROR_CANCELLED {
            log::info!("the staff refused Windows' permission for the repair");
            return Err(RepairError::Refused);
        }
        let reason = std::io::Error::from_raw_os_error(code as i32).to_string();
        log::error!("the repair did not start: {reason}");
        return Err(RepairError::Failed(reason));
    }
    if process.is_null() {
        log::error!("the repair did not start: Windows gave no process");
        return Err(RepairError::Failed("Windows no abrió la ventana".into()));
    }
    log::info!("the repair started");
    started();
    // SAFETY: `process` is a valid handle that this function owns.
    unsafe {
        WaitForSingleObject(process, INFINITE);
        CloseHandle(process);
    }
    log::info!("the repair window closed");
    Ok(())
}

/// The repair only exists on Windows.
#[cfg(not(windows))]
pub fn run_repair(_started: impl FnOnce()) -> Result<(), RepairError> {
    Err(RepairError::Failed("solo funciona en Windows".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_repair_runs_dism_then_sfc_in_one_window() {
        let line = repair_parameters();
        assert_eq!(
            line,
            r#"/k "title Reparar Windows & echo Paso 1 de 2: DISM repara la imagen de Windows. Puede tardar mucho, no cierres esta ventana. & DISM /Online /Cleanup-Image /RestoreHealth & echo. & echo Paso 2 de 2: SFC revisa y repara los archivos de Windows. & sfc /scannow & echo. & echo Listo. Reinicia la computadora. Ya puedes cerrar esta ventana.""#
        );
        let inner = line
            .strip_prefix("/k \"")
            .and_then(|rest| rest.strip_suffix('"'))
            .unwrap();
        assert!(!inner.contains("&&"));
        assert!(inner.find("DISM /Online").unwrap() < inner.find("sfc /scannow").unwrap());
        assert!(
            inner
                .split(" & ")
                .last()
                .unwrap()
                .starts_with("echo Listo.")
        );
        assert!(inner.is_ascii() && !inner.contains(['<', '>', '|', '^', '(', ')', '"']));
    }

    #[test]
    fn cmd_is_found_under_system_root() {
        let root = OsStr::new(r"C:\Windows");
        assert_eq!(
            cmd_path(Some(root)),
            Path::new(root).join("System32").join("cmd.exe")
        );
        assert_eq!(cmd_path(None), PathBuf::from("cmd.exe"));
    }

    #[cfg(not(windows))]
    #[test]
    fn the_repair_needs_windows() {
        let result = run_repair(|| panic!("nothing starts"));
        assert_eq!(
            result,
            Err(RepairError::Failed("solo funciona en Windows".into()))
        );
    }
}
