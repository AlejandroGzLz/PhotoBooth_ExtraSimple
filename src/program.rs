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
}
