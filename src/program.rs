//! The seal CI appends to `photobooth.exe`: the last 80 bytes of a sealed file
//! are the version (32 bytes, ASCII, padded on the right with spaces), the
//! SHA-256 of every byte before the hash (32 bytes) and the marker (16 bytes).

use chrono::NaiveDate;
use sha2::{Digest, Sha256};

use crate::event;

/// The length of the seal at the end of a sealed file.
#[allow(dead_code)] // used from Task 2
pub const SEAL_LEN: usize = 80;
/// The last 16 bytes of a sealed file.
#[allow(dead_code)] // used from Task 2
pub const MARKER: &[u8; 16] = b"PhotoBooth seal1";

const VERSION_LEN: usize = 32;
const HASH_LEN: usize = 32;

/// What a sealed file says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)] // used from Task 2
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
#[allow(dead_code)] // used from Task 2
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

    const V1: &str = "2026-12-05 5ad7492";
    #[allow(dead_code)] // used from Task 3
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
}
