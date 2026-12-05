//! The seal CI appends to `photobooth.exe`: the last 80 bytes of a sealed file
//! are the version (32 bytes, ASCII, padded on the right with spaces), the
//! SHA-256 of every byte before the hash (32 bytes) and the marker (16 bytes).

use std::env::consts::EXE_SUFFIX;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use sha2::{Digest, Sha256};

use crate::event;

/// The length of the seal at the end of a sealed file.
pub const SEAL_LEN: usize = 80;
/// The last 16 bytes of a sealed file.
pub const MARKER: &[u8; 16] = b"PhotoBooth seal1";

const VERSION_LEN: usize = 32;
const HASH_LEN: usize = 32;

/// What a sealed file says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seal {
    pub version: String,
    pub hash: [u8; 32],
}

/// What checking a file against its seal found.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 8
pub enum FileState {
    Intact { version: String },
    Damaged,
    NotSealed,
    Missing,
    Unreadable(String),
}

/// The seal at the end of `bytes`, or `None` when they are shorter than the
/// seal or do not end with the marker.
pub fn read_seal(bytes: &[u8]) -> Option<Seal> {
    if bytes.len() < SEAL_LEN || !bytes.ends_with(MARKER) {
        return None;
    }
    let seal = &bytes[bytes.len() - SEAL_LEN..];
    let version = String::from_utf8_lossy(&seal[..VERSION_LEN])
        .trim_end_matches(' ')
        .to_string();
    let hash = seal[VERSION_LEN..VERSION_LEN + HASH_LEN]
        .try_into()
        .expect("the hash is 32 bytes");
    Some(Seal { version, hash })
}

/// Whether `bytes` are sealed and the hash in the seal matches everything
/// before it.
#[allow(dead_code)] // used from Task 8
pub fn check_bytes(bytes: &[u8]) -> FileState {
    let Some(seal) = read_seal(bytes) else {
        return FileState::NotSealed;
    };
    let hashed = &bytes[..bytes.len() - MARKER.len() - HASH_LEN];
    let actual: [u8; 32] = Sha256::digest(hashed).into();
    if actual == seal.hash {
        FileState::Intact {
            version: seal.version,
        }
    } else {
        FileState::Damaged
    }
}

/// The end of the name of a temporary copy, before it is renamed into place.
#[allow(dead_code)] // used from Task 8
pub const NEW_SUFFIX: &str = ".nuevo";

/// The name of the main program: `photobooth` (+ `.exe` on Windows).
pub fn main_name() -> String {
    format!("photobooth{EXE_SUFFIX}")
}

/// The name of the backup, beside the main program.
pub fn backup_name() -> String {
    format!("photobooth-respaldo{EXE_SUFFIX}")
}

/// The name the previous program takes while a reinstall replaces it.
#[allow(dead_code)] // used from Task 9
pub fn old_name() -> String {
    format!("photobooth-viejo{EXE_SUFFIX}")
}

/// Where the program and its backup are, all in the running file's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramFiles {
    /// The file that is running.
    pub running: PathBuf,
    /// Whether the running file is the backup.
    pub as_backup: bool,
    /// The main program (whatever its name, unless the backup is running).
    pub main: PathBuf,
    /// The backup.
    pub backup: PathBuf,
}

impl ProgramFiles {
    pub fn for_exe(exe: &Path) -> ProgramFiles {
        let beside = |name: String| exe.with_file_name(name);
        let as_backup = exe
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(&backup_name()));
        if as_backup {
            ProgramFiles {
                running: exe.to_path_buf(),
                as_backup,
                main: beside(main_name()),
                backup: exe.to_path_buf(),
            }
        } else {
            ProgramFiles {
                running: exe.to_path_buf(),
                as_backup,
                main: exe.to_path_buf(),
                backup: beside(backup_name()),
            }
        }
    }

    pub fn current() -> Result<ProgramFiles, String> {
        std::env::current_exe()
            .map(|exe| ProgramFiles::for_exe(&exe))
            .map_err(|e| e.to_string())
    }

    /// Where the running program goes while a reinstall replaces it.
    #[allow(dead_code)] // used from Task 9
    pub fn old(&self) -> PathBuf {
        self.running.with_file_name(old_name())
    }
}

/// The temporary copy of `target`: its name + `.nuevo`, in its folder.
#[allow(dead_code)] // used from Task 8
pub fn new_path(target: &Path) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(NEW_SUFFIX);
    target.with_file_name(name)
}

/// Reads `path` whole and checks it against its seal.
#[allow(dead_code)] // used from Task 8
pub fn check_file(path: &Path) -> FileState {
    match fs::read(path) {
        Ok(bytes) => check_bytes(&bytes),
        Err(e) if e.kind() == io::ErrorKind::NotFound => FileState::Missing,
        Err(e) => FileState::Unreadable(e.to_string()),
    }
}

/// The seal of the file at `path`, read from its last 80 bytes; `None` when
/// the file is not sealed.
pub fn seal_of_file(path: &Path) -> Result<Option<Seal>, String> {
    let read = || -> io::Result<Vec<u8>> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        if len < SEAL_LEN as u64 {
            return Ok(Vec::new());
        }
        file.seek(SeekFrom::Start(len - SEAL_LEN as u64))?;
        let mut tail = Vec::with_capacity(SEAL_LEN);
        file.read_to_end(&mut tail)?;
        Ok(tail)
    };
    read()
        .map(|tail| read_seal(&tail))
        .map_err(|e| e.to_string())
}

/// Whether both files are sealed and carry the same seal.
#[allow(dead_code)] // used from Task 8
pub fn same_build(a: &Path, b: &Path) -> bool {
    match (seal_of_file(a), seal_of_file(b)) {
        (Ok(Some(a)), Ok(Some(b))) => a == b,
        _ => false,
    }
}

/// "del 5 de diciembre de 2026 (5ad7492)" for a version like
/// "2026-12-05 5ad7492"; any other text as it is.
#[allow(dead_code)] // used from Task 8
pub fn version_phrase(version: &str) -> String {
    let parsed = version.split_once(' ').and_then(|(date, commit)| {
        let well_formed = commit.len() == 7 && commit.bytes().all(|b| b.is_ascii_hexdigit());
        let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
        well_formed.then(|| format!("del {} ({commit})", event::date_es(date)))
    });
    parsed.unwrap_or_else(|| version.to_string())
}

/// "Versión del 5 de diciembre de 2026 (5ad7492)".
#[allow(dead_code)] // used from Task 8
pub fn version_text(version: &str) -> String {
    format!("Versión {}", version_phrase(version))
}

/// The event screen's note when the program is damaged.
#[allow(dead_code)] // used from Task 9
pub const DAMAGED_NOTE: &str = "El programa está dañado. Toca «Mantenimiento» para revisarlo.";

/// The event screen's note when the backup is the program that runs.
#[allow(dead_code)] // used from Task 9
pub const BACKUP_NOTE: &str = "Estás usando el respaldo del programa. Toca «Mantenimiento» para revisar el programa principal.";

/// What the startup job found and did.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 9
pub struct Startup {
    /// A note for the event screen.
    pub note: Option<&'static str>,
    /// The backup, if one was tried.
    pub backup: Option<Result<(), String>>,
    /// Whether a leftover file is still there.
    pub leftovers: bool,
}

/// The startup job: deletes the leftovers, then keeps the backup up to date
/// while the main program runs and is intact.
#[allow(dead_code)] // used from Task 9
pub fn startup(files: &ProgramFiles) -> Startup {
    let leftovers = delete_leftovers(files);
    let mut result = Startup {
        note: None,
        backup: None,
        leftovers,
    };
    if files.as_backup {
        result.note = Some(BACKUP_NOTE);
        return result;
    }
    // Only a sealed program can be checked; a different seal from the backup's
    // means the backup is not this build.
    match seal_of_file(&files.running) {
        Ok(Some(_)) if !same_build(&files.running, &files.backup) => {}
        _ => return result,
    }
    match check_file(&files.running) {
        FileState::Intact { .. } => {
            let made = make_backup(files);
            match &made {
                Ok(()) => log::info!("Made the backup {}", files.backup.display()),
                Err(e) => log::warn!("Could not make the backup: {e}"),
            }
            result.backup = Some(made);
        }
        FileState::Damaged => {
            log::warn!("The program {} is damaged", files.running.display());
            result.note = Some(DAMAGED_NOTE);
        }
        _ => {}
    }
    result
}

/// Copies the running program over the backup, checked.
#[allow(dead_code)] // used from Task 8
pub fn make_backup(files: &ProgramFiles) -> Result<(), String> {
    copy_checked(&files.running, &files.backup)
}

/// Copies `from` to `new_path(to)`, checks that the copy is intact and renames
/// it over `to`. After any failure the copy is deleted and `to` is left alone.
#[allow(dead_code)] // used from Task 8
fn copy_checked(from: &Path, to: &Path) -> Result<(), String> {
    let copy = new_path(to);
    let done = || -> Result<(), String> {
        fs::copy(from, &copy).map_err(|e| e.to_string())?;
        match check_file(&copy) {
            FileState::Intact { .. } => {}
            _ => return Err("la copia salió dañada".to_string()),
        }
        fs::rename(&copy, to).map_err(|e| e.to_string())
    };
    let result = done();
    if result.is_err() {
        // Never a folder: `remove_file` refuses one. No copy yet is no failure.
        match fs::remove_file(&copy) {
            Ok(()) => log::info!("Deleted {}", copy.display()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => log::warn!("Could not delete {}: {e}", copy.display()),
        }
    }
    result
}

/// Deletes what a copy or a reinstall left behind: the old program and the
/// temporary copies. Never the running file. Whether one is still there.
#[allow(dead_code)] // used from Task 9
pub fn delete_leftovers(files: &ProgramFiles) -> bool {
    let mut left = false;
    for path in [files.old(), new_path(&files.main), new_path(&files.backup)] {
        if path == files.running || !path.exists() {
            continue;
        }
        match fs::remove_file(&path) {
            Ok(()) => log::info!("Deleted {}", path.display()),
            Err(e) => {
                log::warn!("Could not delete {}: {e}", path.display());
                left = true;
            }
        }
    }
    left
}

/// What "Revisar el programa" found.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 8
pub struct Checked {
    /// The running file.
    pub running: FileState,
    /// The backup when running as the main program, the main program when
    /// running as the backup, as found before any backup was made.
    pub other: FileState,
    /// Whether the two files are the same build.
    pub same_build: bool,
    /// The result of making the backup, when it was made.
    pub backup_made: Option<Result<(), String>>,
}

/// Checks both files fully. As the main program, an intact program makes the
/// backup unless the backup is intact and the same build.
#[allow(dead_code)] // used from Task 8
pub fn check_program(files: &ProgramFiles) -> Checked {
    let running = match check_file(&files.running) {
        FileState::Missing => {
            FileState::Unreadable("no se encontró el archivo del programa".into())
        }
        state => state,
    };
    let other_path = if files.as_backup {
        &files.main
    } else {
        &files.backup
    };
    let other = check_file(other_path);
    let same = same_build(&files.running, other_path);
    let up_to_date = matches!(other, FileState::Intact { .. }) && same;
    let backup_made =
        (!files.as_backup && matches!(running, FileState::Intact { .. }) && !up_to_date)
            .then(|| make_backup(files));
    match &backup_made {
        Some(Ok(())) => log::info!("Made the backup {}", files.backup.display()),
        Some(Err(e)) => log::warn!("Could not make the backup: {e}"),
        None => {}
    }
    Checked {
        running,
        other,
        same_build: same,
        backup_made,
    }
}

/// How a line of a result looks: good (green), a problem (red) or a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 8
pub enum Tone {
    Good,
    Problem,
    Note,
}

/// The lines the panel shows for a check, and whether it offers the reinstall.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 8
pub struct CheckMessage {
    pub lines: Vec<(String, Tone)>,
    pub offer_reinstall: bool,
}

const NOT_SEALED: &str =
    "Este programa no se puede revisar porque no es una copia descargada de GitHub.";

/// The result of a check in Spanish, by the two tables of the maintenance
/// design (decision 5). `windows` says whether "Reparar Windows" exists.
#[allow(dead_code)] // used from Task 8
pub fn check_message(checked: &Checked, as_backup: bool, windows: bool) -> CheckMessage {
    use FileState::{Damaged, Intact, Missing, NotSealed, Unreadable};
    use Tone::{Good, Note, Problem};
    let line = |text: &str, tone| (text.to_string(), tone);
    let mut lines = Vec::new();
    let mut offer_reinstall = false;
    match &checked.running {
        Unreadable(_) | Missing => {
            let why = match &checked.running {
                Unreadable(why) => why.as_str(),
                _ => "no se encontró el archivo del programa",
            };
            lines.push(line(
                &format!("No se pudo revisar el programa: {why}."),
                Problem,
            ));
        }
        NotSealed if as_backup => lines.push(line(NOT_SEALED, Note)),
        NotSealed => {
            if let Intact { version } = &checked.other {
                offer_reinstall = true;
                lines.push(line(
                    &format!("{NOT_SEALED} Si falla, toca «Reinstalar el programa» para poner el respaldo."),
                    Note,
                ));
                if !checked.same_build {
                    lines.push(other_build_line(version));
                }
            } else {
                lines.push(line(NOT_SEALED, Note));
            }
        }
        Damaged if as_backup => {
            if matches!(checked.other, Intact { .. }) {
                lines.push(line(
                    "El respaldo que estás usando está dañado. Ciérralo y abre photobooth.exe.",
                    Problem,
                ));
            } else {
                lines.push(line(
                    "El respaldo y el programa principal están dañados. Hay que descargar el programa otra vez.",
                    Problem,
                ));
            }
        }
        Damaged => {
            if let Intact { version } = &checked.other {
                offer_reinstall = true;
                lines.push(line(
                    "El programa está dañado. El respaldo está bien: toca «Reinstalar el programa».",
                    Problem,
                ));
                if !checked.same_build {
                    lines.push(other_build_line(version));
                }
            } else {
                // No good backup (missing, damaged, not sealed or unreadable).
                lines.push(line(
                    "El programa está dañado y no hay un respaldo bueno. Hay que descargar el programa otra vez.",
                    Problem,
                ));
            }
        }
        Intact { .. } if as_backup => {
            const USING: &str = "Estás usando el respaldo.";
            match &checked.other {
                Intact { .. } if checked.same_build => {
                    lines.push(line(
                        &format!("{USING} El programa principal está bien."),
                        Good,
                    ));
                    if windows {
                        lines.push(line("Si no abre, prueba «Reparar Windows».", Note));
                    }
                }
                Intact { version } => {
                    offer_reinstall = true;
                    lines.push(line(
                        &format!(
                            "{USING} El programa principal está bien, pero es otra versión: la {}. Si no abre, toca «Reinstalar el programa» para poner la versión de este respaldo en su lugar.",
                            version_phrase(version)
                        ),
                        Note,
                    ));
                }
                Damaged | Unreadable(_) => {
                    offer_reinstall = true;
                    lines.push(line(
                        &format!("{USING} El programa principal está dañado: toca «Reinstalar el programa»."),
                        Problem,
                    ));
                }
                Missing => {
                    offer_reinstall = true;
                    lines.push(line(
                        &format!(
                            "{USING} El programa principal no está: toca «Reinstalar el programa»."
                        ),
                        Problem,
                    ));
                }
                NotSealed => {
                    offer_reinstall = true;
                    lines.push(line(
                        &format!("{USING} El programa principal no se puede revisar: toca «Reinstalar el programa» para cambiarlo por el respaldo."),
                        Note,
                    ));
                }
            }
        }
        Intact { .. } => match &checked.backup_made {
            Some(Err(why)) => lines.push(line(
                &format!("El programa está bien, pero no se pudo hacer el respaldo: {why}."),
                Problem,
            )),
            Some(Ok(())) => {
                let text = match &checked.other {
                    Missing => "El programa está bien. No había respaldo, así que hice uno.",
                    Intact { .. } => {
                        "El programa está bien. El respaldo era de otra versión, así que lo actualicé."
                    }
                    _ => {
                        "El programa está bien. El respaldo estaba dañado, así que hice uno nuevo."
                    }
                };
                lines.push(line(text, Good));
            }
            None => lines.push(line("El programa está bien. El respaldo también.", Good)),
        },
    }
    CheckMessage {
        lines,
        offer_reinstall,
    }
}

/// "El respaldo es la versión del <fecha> (<commit>)."
fn other_build_line(version: &str) -> (String, Tone) {
    (
        format!("El respaldo es la versión {}.", version_phrase(version)),
        Tone::Note,
    )
}

/// The message a failed reinstall shows. `restored` is whether the old
/// program is back where it was.
#[allow(dead_code)] // used from Task 9
pub fn reinstall_failed(reason: &str, restored: bool) -> String {
    if restored {
        format!("No se pudo reinstalar el programa: {reason}. Todo quedó como estaba.")
    } else {
        format!(
            "No se pudo reinstalar el programa: {reason}. El programa anterior quedó como {}.",
            old_name()
        )
    }
}

/// Puts the good copy in place of the program: the running file itself when
/// it is the backup, else the backup. The target is the running file, or the
/// main program when the backup is running. Steps 1 to 5 of the design:
/// check the good file, clear `photobooth-viejo`, move the target there, copy
/// the good file over the target (checked), and put the old one back if that
/// fails. `Ok` is the target; `Err` is the whole message to show.
#[allow(dead_code)] // used from Task 9
pub fn reinstall(files: &ProgramFiles) -> Result<PathBuf, String> {
    let (good, target) = if files.as_backup {
        (&files.running, &files.main)
    } else {
        (&files.backup, &files.running)
    };
    let old = files.old();
    let name = good
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    log::info!("Reinstalling {} from {}", target.display(), good.display());

    // 1. The good file must be intact.
    let reason = match check_file(good) {
        FileState::Intact { .. } => None,
        FileState::Damaged => Some(format!("{name} está dañado")),
        FileState::Missing => Some(format!("no se encontró {name}")),
        FileState::NotSealed => Some(format!("{name} no se puede revisar")),
        FileState::Unreadable(text) => Some(text),
    };
    if let Some(reason) = reason {
        log::warn!("Reinstall stopped, the good copy is not usable: {reason}");
        return Err(reinstall_failed(&reason, true));
    }

    // 2. Clear the old copy of an earlier reinstall.
    match fs::remove_file(&old) {
        Ok(()) => log::info!("Deleted {}", old.display()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => {
            log::warn!("Reinstall stopped, could not delete {}: {e}", old.display());
            return Err(reinstall_failed(
                &format!("no se pudo borrar {}: {e}", old_name()),
                true,
            ));
        }
    }

    // 3. Move the target out of the way (a running program can be renamed).
    let had_target = target.exists();
    if had_target {
        if let Err(e) = fs::rename(target, &old) {
            log::warn!(
                "Reinstall stopped, could not rename {} to {}: {e}",
                target.display(),
                old.display()
            );
            return Err(reinstall_failed(&e.to_string(), true));
        }
        log::info!("Moved {} to {}", target.display(), old.display());
    }

    // 4. Copy the good file to the target, checked.
    match copy_checked(good, target) {
        Ok(()) => {
            log::info!("Reinstalled {}", target.display());
            Ok(target.clone())
        }
        Err(reason) => {
            log::warn!("Reinstall failed: {reason}");
            // 5. Put the old program back.
            if !had_target {
                return Err(reinstall_failed(&reason, true));
            }
            match fs::rename(&old, target) {
                Ok(()) => {
                    log::info!("Put {} back", target.display());
                    Err(reinstall_failed(&reason, true))
                }
                Err(e) => {
                    log::error!(
                        "Could not put {} back to {}: {e}",
                        old.display(),
                        target.display()
                    );
                    Err(reinstall_failed(&reason, false))
                }
            }
        }
    }
}

/// Starts `path` with this program's arguments in the current working folder
/// and does not wait for it.
#[allow(dead_code)] // used from Task 9
pub fn start_program(path: &Path) -> Result<(), String> {
    match std::process::Command::new(path)
        .args(std::env::args_os().skip(1))
        .spawn()
    {
        Ok(child) => {
            log::info!("Started {} (process {})", path.display(), child.id());
            Ok(())
        }
        Err(e) => {
            log::warn!("Could not start {}: {e}", path.display());
            Err(e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::env::consts::EXE_SUFFIX;
    use std::fs;

    const V1: &str = "2026-12-05 5ad7492";
    const V2: &str = "2026-12-06 1234567";

    /// `program` sealed as CI seals it: the version padded to 32 bytes, the
    /// SHA-256 of the program and the version, then the marker.
    fn sealed(program: &[u8], version: &str) -> Vec<u8> {
        let mut bytes = [program, format!("{version:<32}").as_bytes()].concat();
        let hash: [u8; 32] = Sha256::digest(&bytes).into();
        bytes.extend_from_slice(&hash);
        bytes.extend_from_slice(b"PhotoBooth seal1");
        bytes
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn the_test_seal_is_the_ci_seal() {
        let bytes = sealed(b"MZ", V1);
        assert_eq!(&bytes[2..34], b"2026-12-05 5ad7492              ");
        assert_eq!(
            hex(&bytes[34..66]),
            "c9fcf6da441d9e638b4cb7a99f776a6e337e0ee46c28f88d6b164ede6651dce3"
        );
        assert_eq!(&bytes[66..], MARKER);
    }

    #[test]
    fn a_sealed_file_is_intact_and_has_its_version() {
        let bytes = sealed(b"MZ program", V1);
        assert_eq!(
            check_bytes(&bytes),
            FileState::Intact { version: V1.into() }
        );
        assert_eq!(
            read_seal(&bytes).map(|seal| seal.version),
            Some(V1.to_string())
        );
    }

    #[test]
    fn one_changed_byte_is_damage() {
        let good = sealed(b"MZ program", V1);
        // In the program (0..10), the version (10..42) and the hash (42..74).
        for at in [0, 9, 10, 27, 41, 50, 73] {
            let mut bad = good.clone();
            bad[at] ^= 1;
            assert_eq!(check_bytes(&bad), FileState::Damaged, "byte {at}");
        }
    }

    #[test]
    fn without_the_marker_or_80_bytes_nothing_is_sealed() {
        assert_eq!(check_bytes(b""), FileState::NotSealed);
        assert_eq!(check_bytes(&[b' '; 79]), FileState::NotSealed);
        let mut bytes = sealed(b"MZ", V1);
        *bytes.last_mut().unwrap() = b'2';
        assert_eq!(
            (check_bytes(&bytes), read_seal(&bytes)),
            (FileState::NotSealed, None)
        );
    }

    #[test]
    fn the_version_reads_as_a_date_in_spanish() {
        assert_eq!(
            version_text(V1),
            "Versión del 5 de diciembre de 2026 (5ad7492)"
        );
        assert_eq!(
            version_phrase("2027-01-31 abcdef0"),
            "del 31 de enero de 2027 (abcdef0)"
        );
        for raw in [
            "2026-13-05 5ad7492",
            "2026-12-05",
            "2026-12-05 5ad749",
            "2026-12-05 5ad7492 x",
            "algo raro",
        ] {
            assert_eq!(version_text(raw), format!("Versión {raw}"));
        }
    }

    #[test]
    fn the_main_program_can_have_any_name() {
        for name in [main_name(), format!("photobooth (1){EXE_SUFFIX}")] {
            let exe = Path::new("booth").join(name);
            let files = ProgramFiles::for_exe(&exe);
            assert!(!files.as_backup);
            assert_eq!((&files.running, &files.main), (&exe, &exe));
            assert_eq!(files.backup, Path::new("booth").join(backup_name()));
            assert_eq!(files.old(), Path::new("booth").join(old_name()));
        }
    }

    #[test]
    fn the_backup_knows_where_the_main_program_is() {
        for name in [backup_name(), backup_name().to_uppercase()] {
            let exe = Path::new("booth").join(name);
            let files = ProgramFiles::for_exe(&exe);
            assert!(files.as_backup);
            assert_eq!(
                (&files.main, &files.backup),
                (&Path::new("booth").join(main_name()), &exe)
            );
        }
        assert_eq!(
            new_path(&Path::new("booth").join("photobooth-respaldo.exe")),
            Path::new("booth").join("photobooth-respaldo.exe.nuevo")
        );
    }

    #[test]
    fn a_file_on_disk_has_a_state() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("p");
        assert_eq!(check_file(&path), FileState::Missing);
        fs::write(&path, sealed(b"MZ", V1)).unwrap();
        assert_eq!(check_file(&path), FileState::Intact { version: V1.into() });
        assert!(matches!(check_file(dir.path()), FileState::Unreadable(_)));
    }

    #[test]
    fn same_build_compares_the_seals() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = dir.path().join(name);
            fs::write(&path, bytes).unwrap();
            path
        };
        let a = file("a", &sealed(b"MZ one", V1));
        let b = file("b", &sealed(b"MZ one", V1));
        let c = file("c", &sealed(b"MZ two", V2));
        let plain = file("plain", &[b'x'; 100]);
        assert!(same_build(&a, &b));
        assert!(!same_build(&a, &c));
        assert!(!same_build(&a, &dir.path().join("missing")));
        assert!(!same_build(&plain, &plain));
        assert_eq!(
            seal_of_file(&a).unwrap().map(|seal| seal.version),
            Some(V1.to_string())
        );
        assert_eq!(seal_of_file(&plain), Ok(None));
        assert_eq!(seal_of_file(&file("short", b"MZ")), Ok(None));
    }

    #[test]
    #[ignore = "CI runs it on the sealed photobooth.exe"]
    fn ci_sealed_exe_is_intact() {
        let path = std::env::var_os("PHOTOBOOTH_SEALED_EXE")
            .expect("PHOTOBOOTH_SEALED_EXE must name the sealed photobooth.exe");
        let path = Path::new(&path);
        let state = check_file(path);
        let FileState::Intact { version } = &state else {
            panic!("{} is not sealed and intact: {state:?}", path.display());
        };
        assert!(
            version_phrase(version).starts_with("del "),
            "the version is not a date: {version}"
        );
    }

    /// A folder holding the running program `name` with `bytes`.
    fn booth(dir: &Path, name: &str, bytes: &[u8]) -> ProgramFiles {
        let exe = dir.join(name);
        fs::write(&exe, bytes).unwrap();
        ProgramFiles::for_exe(&exe)
    }

    /// Sealed, then one byte of the program changed: the seal stays the same.
    fn damaged(program: &[u8], version: &str) -> Vec<u8> {
        let mut bytes = sealed(program, version);
        bytes[0] ^= 1;
        bytes
    }

    #[test]
    fn startup_leaves_an_unsealed_program_alone() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), b"MZ a local build");
        assert_eq!(
            startup(&files),
            Startup {
                note: None,
                backup: None,
                leftovers: false
            }
        );
        assert!(!files.backup.exists());
    }

    #[test]
    fn startup_compares_only_the_seals_of_the_same_build() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
        fs::write(&files.backup, damaged(b"MZ", V1)).unwrap();
        assert_eq!(
            startup(&files),
            Startup {
                note: None,
                backup: None,
                leftovers: false
            }
        );
        assert_eq!(fs::read(&files.backup).unwrap(), damaged(b"MZ", V1));
    }

    #[test]
    fn startup_backs_up_an_intact_program() {
        for old_backup in [None, Some(sealed(b"MZ old", V2))] {
            let dir = tempfile::tempdir().unwrap();
            let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
            if let Some(bytes) = &old_backup {
                fs::write(&files.backup, bytes).unwrap();
            }
            assert_eq!(
                startup(&files),
                Startup {
                    note: None,
                    backup: Some(Ok(())),
                    leftovers: false
                }
            );
            assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ", V1));
            assert!(!new_path(&files.backup).exists());
        }
    }

    #[test]
    fn a_damaged_program_gets_the_note_and_no_backup() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V2));
        fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
        assert_eq!(
            startup(&files),
            Startup {
                note: Some(DAMAGED_NOTE),
                backup: None,
                leftovers: false
            }
        );
        assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ", V1));
    }

    #[test]
    fn running_as_the_backup_gives_its_note() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &backup_name(), &sealed(b"MZ", V1));
        assert_eq!(
            startup(&files),
            Startup {
                note: Some(BACKUP_NOTE),
                backup: None,
                leftovers: false
            }
        );
        assert!(!files.main.exists());
    }

    #[test]
    fn a_backup_that_cannot_be_written_keeps_the_old_one() {
        // A folder in the copy's way stands for a folder the staff cannot write to.
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
        fs::write(&files.backup, sealed(b"MZ old", V2)).unwrap();
        fs::create_dir(new_path(&files.backup)).unwrap();
        assert!(matches!(startup(&files).backup, Some(Err(_))));
        assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ old", V2));
    }

    #[test]
    fn a_copy_that_fails_its_check_is_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
        fs::write(&files.backup, sealed(b"MZ old", V2)).unwrap();
        assert_eq!(
            make_backup(&files),
            Err("la copia salió dañada".to_string())
        );
        assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ old", V2));
        assert!(!new_path(&files.backup).exists());
    }

    #[test]
    fn leftovers_are_deleted_but_never_the_running_file() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
        let leftovers = [files.old(), new_path(&files.main), new_path(&files.backup)];
        for path in &leftovers {
            fs::write(path, b"x").unwrap();
        }
        assert!(!delete_leftovers(&files));
        assert!(leftovers.iter().all(|path| !path.exists()) && files.running.exists());
        // Someone opened photobooth-viejo itself: it stays.
        let files = booth(dir.path(), &old_name(), b"MZ");
        assert!(!delete_leftovers(&files));
        assert!(files.running.exists());
    }

    fn intact(version: &str) -> FileState {
        FileState::Intact {
            version: version.into(),
        }
    }

    fn checked(
        running: FileState,
        other: FileState,
        same_build: bool,
        backup_made: Option<Result<(), String>>,
    ) -> Checked {
        Checked {
            running,
            other,
            same_build,
            backup_made,
        }
    }

    fn lines(lines: &[(&str, Tone)]) -> Vec<(String, Tone)> {
        lines
            .iter()
            .map(|(text, tone)| (text.to_string(), *tone))
            .collect()
    }

    #[test]
    fn results_running_as_the_main_program() {
        use FileState::{Damaged, Missing, NotSealed, Unreadable};
        use Tone::{Good, Note, Problem};
        const REPLACED: &str =
            "El programa está bien. El respaldo estaba dañado, así que hice uno nuevo.";
        const USE_BACKUP: &str =
            "El programa está dañado. El respaldo está bien: toca «Reinstalar el programa».";
        const DOWNLOAD: &str = "El programa está dañado y no hay un respaldo bueno. Hay que descargar el programa otra vez.";
        let made = || Some(Ok(()));
        let rows = [
            (
                checked(intact(V1), intact(V1), true, None),
                lines(&[("El programa está bien. El respaldo también.", Good)]),
                false,
            ),
            (
                checked(intact(V1), Missing, false, made()),
                lines(&[(
                    "El programa está bien. No había respaldo, así que hice uno.",
                    Good,
                )]),
                false,
            ),
            (
                checked(intact(V1), Damaged, false, made()),
                lines(&[(REPLACED, Good)]),
                false,
            ),
            (
                checked(intact(V1), NotSealed, false, made()),
                lines(&[(REPLACED, Good)]),
                false,
            ),
            (
                checked(intact(V1), Unreadable("x".into()), false, made()),
                lines(&[(REPLACED, Good)]),
                false,
            ),
            (
                checked(intact(V1), intact(V2), false, made()),
                lines(&[(
                    "El programa está bien. El respaldo era de otra versión, así que lo actualicé.",
                    Good,
                )]),
                false,
            ),
            (
                checked(intact(V1), Missing, false, Some(Err("disco lleno".into()))),
                lines(&[(
                    "El programa está bien, pero no se pudo hacer el respaldo: disco lleno.",
                    Problem,
                )]),
                false,
            ),
            (
                checked(Damaged, intact(V1), true, None),
                lines(&[(USE_BACKUP, Problem)]),
                true,
            ),
            (
                checked(Damaged, intact(V2), false, None),
                lines(&[
                    (USE_BACKUP, Problem),
                    (
                        "El respaldo es la versión del 6 de diciembre de 2026 (1234567).",
                        Note,
                    ),
                ]),
                true,
            ),
            (
                checked(Damaged, Missing, false, None),
                lines(&[(DOWNLOAD, Problem)]),
                false,
            ),
            (
                checked(Damaged, Damaged, false, None),
                lines(&[(DOWNLOAD, Problem)]),
                false,
            ),
            (
                checked(NotSealed, intact(V1), false, None),
                lines(&[
                    (
                        "Este programa no se puede revisar porque no es una copia descargada de GitHub. Si falla, toca «Reinstalar el programa» para poner el respaldo.",
                        Note,
                    ),
                    (
                        "El respaldo es la versión del 5 de diciembre de 2026 (5ad7492).",
                        Note,
                    ),
                ]),
                true,
            ),
            (
                checked(NotSealed, Missing, false, None),
                lines(&[(
                    "Este programa no se puede revisar porque no es una copia descargada de GitHub.",
                    Note,
                )]),
                false,
            ),
            (
                checked(
                    Unreadable("acceso denegado".into()),
                    intact(V1),
                    false,
                    None,
                ),
                lines(&[("No se pudo revisar el programa: acceso denegado.", Problem)]),
                false,
            ),
        ];
        for (input, expected, offer) in rows {
            let message = check_message(&input, false, true);
            assert_eq!(
                (message.lines, message.offer_reinstall),
                (expected, offer),
                "{input:?}"
            );
        }
    }

    #[test]
    fn results_running_as_the_backup() {
        use FileState::{Damaged, Missing, NotSealed, Unreadable};
        use Tone::{Good, Note, Problem};
        const FINE: &str = "Estás usando el respaldo. El programa principal está bien.";
        const BROKEN: &str = "Estás usando el respaldo. El programa principal está dañado: toca «Reinstalar el programa».";
        let rows = [
            (
                checked(intact(V1), intact(V1), true, None),
                true,
                lines(&[
                    (FINE, Good),
                    ("Si no abre, prueba «Reparar Windows».", Note),
                ]),
                false,
            ),
            (
                checked(intact(V1), intact(V1), true, None),
                false,
                lines(&[(FINE, Good)]),
                false,
            ),
            (
                checked(intact(V1), intact(V2), false, None),
                true,
                lines(&[(
                    "Estás usando el respaldo. El programa principal está bien, pero es otra versión: la del 6 de diciembre de 2026 (1234567). Si no abre, toca «Reinstalar el programa» para poner la versión de este respaldo en su lugar.",
                    Note,
                )]),
                true,
            ),
            (
                checked(intact(V1), Damaged, false, None),
                true,
                lines(&[(BROKEN, Problem)]),
                true,
            ),
            (
                checked(intact(V1), Unreadable("x".into()), false, None),
                true,
                lines(&[(BROKEN, Problem)]),
                true,
            ),
            (
                checked(intact(V1), Missing, false, None),
                true,
                lines(&[(
                    "Estás usando el respaldo. El programa principal no está: toca «Reinstalar el programa».",
                    Problem,
                )]),
                true,
            ),
            (
                checked(intact(V1), NotSealed, false, None),
                true,
                lines(&[(
                    "Estás usando el respaldo. El programa principal no se puede revisar: toca «Reinstalar el programa» para cambiarlo por el respaldo.",
                    Note,
                )]),
                true,
            ),
            (
                checked(Damaged, intact(V1), false, None),
                true,
                lines(&[(
                    "El respaldo que estás usando está dañado. Ciérralo y abre photobooth.exe.",
                    Problem,
                )]),
                false,
            ),
            (
                checked(Damaged, Missing, false, None),
                true,
                lines(&[(
                    "El respaldo y el programa principal están dañados. Hay que descargar el programa otra vez.",
                    Problem,
                )]),
                false,
            ),
            (
                checked(NotSealed, intact(V1), false, None),
                true,
                lines(&[(
                    "Este programa no se puede revisar porque no es una copia descargada de GitHub.",
                    Note,
                )]),
                false,
            ),
            (
                checked(Unreadable("acceso denegado".into()), Missing, false, None),
                true,
                lines(&[("No se pudo revisar el programa: acceso denegado.", Problem)]),
                false,
            ),
        ];
        for (input, windows, expected, offer) in rows {
            let message = check_message(&input, true, windows);
            assert_eq!(
                (message.lines, message.offer_reinstall),
                (expected, offer),
                "{input:?}"
            );
        }
    }

    #[test]
    fn checking_the_main_program_makes_a_missing_backup_once() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &sealed(b"MZ", V1));
        assert_eq!(
            check_program(&files),
            checked(intact(V1), FileState::Missing, false, Some(Ok(())))
        );
        assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ", V1));
        assert_eq!(
            check_program(&files),
            checked(intact(V1), intact(V1), true, None)
        );
    }

    #[test]
    fn checking_a_damaged_program_makes_no_backup() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
        fs::write(&files.backup, sealed(b"MZ old", V2)).unwrap();
        assert_eq!(
            check_program(&files),
            checked(FileState::Damaged, intact(V2), false, None)
        );
        assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ old", V2));
    }

    #[test]
    fn checking_from_the_backup_makes_no_copy() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &backup_name(), &sealed(b"MZ", V1));
        assert_eq!(
            check_program(&files),
            checked(intact(V1), FileState::Missing, false, None)
        );
        assert!(!files.main.exists());
    }

    #[test]
    fn a_missing_program_file_cannot_be_checked() {
        let dir = tempfile::tempdir().unwrap();
        let files = ProgramFiles::for_exe(&dir.path().join(main_name()));
        let running = check_program(&files).running;
        assert_eq!(
            running,
            FileState::Unreadable("no se encontró el archivo del programa".into())
        );
    }

    #[test]
    fn reinstall_puts_the_backup_in_place_of_a_damaged_program() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
        fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
        assert_eq!(reinstall(&files), Ok(files.running.clone()));
        assert_eq!(fs::read(&files.running).unwrap(), sealed(b"MZ", V1));
        assert_eq!(fs::read(files.old()).unwrap(), damaged(b"MZ", V1));
        assert!(!new_path(&files.running).exists());
    }

    #[test]
    fn reinstall_keeps_the_running_files_name() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(
            dir.path(),
            &format!("photobooth (1){EXE_SUFFIX}"),
            &damaged(b"MZ", V1),
        );
        fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
        assert_eq!(reinstall(&files), Ok(files.running.clone()));
        assert_eq!(fs::read(&files.running).unwrap(), sealed(b"MZ", V1));
        assert!(!dir.path().join(main_name()).exists());
    }

    #[test]
    fn the_backup_brings_back_a_missing_main_program() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &backup_name(), &sealed(b"MZ", V1));
        assert_eq!(reinstall(&files), Ok(files.main.clone()));
        assert_eq!(fs::read(&files.main).unwrap(), sealed(b"MZ", V1));
        assert!(!files.old().exists());
    }

    #[test]
    fn reinstall_rechecks_the_good_file() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
        fs::write(&files.backup, damaged(b"MZ", V2)).unwrap();
        let damaged_backup = format!(
            "No se pudo reinstalar el programa: {} está dañado. Todo quedó como estaba.",
            backup_name()
        );
        assert_eq!(reinstall(&files), Err(damaged_backup));
        fs::remove_file(&files.backup).unwrap();
        let missing_backup = format!(
            "No se pudo reinstalar el programa: no se encontró {}. Todo quedó como estaba.",
            backup_name()
        );
        assert_eq!(reinstall(&files), Err(missing_backup));
        assert_eq!(fs::read(&files.running).unwrap(), damaged(b"MZ", V1));
        assert!(!files.old().exists());
    }

    #[test]
    fn reinstall_stops_when_the_old_copy_cannot_be_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
        fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
        fs::create_dir(files.old()).unwrap();
        let message = reinstall(&files).unwrap_err();
        let start = format!(
            "No se pudo reinstalar el programa: no se pudo borrar {}: ",
            old_name()
        );
        assert!(
            message.starts_with(&start) && message.ends_with(". Todo quedó como estaba."),
            "{message}"
        );
        assert_eq!(fs::read(&files.running).unwrap(), damaged(b"MZ", V1));
    }

    #[test]
    fn a_failed_copy_puts_the_old_program_back() {
        let dir = tempfile::tempdir().unwrap();
        let files = booth(dir.path(), &main_name(), &damaged(b"MZ", V1));
        fs::write(&files.backup, sealed(b"MZ", V1)).unwrap();
        fs::create_dir(new_path(&files.running)).unwrap();
        assert!(
            reinstall(&files)
                .unwrap_err()
                .ends_with(". Todo quedó como estaba.")
        );
        assert_eq!(fs::read(&files.running).unwrap(), damaged(b"MZ", V1));
        assert_eq!(fs::read(&files.backup).unwrap(), sealed(b"MZ", V1));
        assert!(!files.old().exists());
    }

    #[test]
    fn a_failed_reinstall_says_where_the_old_program_is() {
        assert_eq!(
            reinstall_failed("disco lleno", true),
            "No se pudo reinstalar el programa: disco lleno. Todo quedó como estaba."
        );
        assert_eq!(
            reinstall_failed("disco lleno", false),
            format!(
                "No se pudo reinstalar el programa: disco lleno. El programa anterior quedó como {}.",
                old_name()
            )
        );
    }
}
