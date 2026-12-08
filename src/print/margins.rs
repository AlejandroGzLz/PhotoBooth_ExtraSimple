//! The margin of each printer, kept in `impresoras.toml`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Context;

/// The file, beside the program, that remembers the margins.
#[allow(dead_code)] // used from Task 8
pub const MARGINS_FILE: &str = "impresoras.toml";
/// The largest margin, in millimeters.
#[allow(dead_code)] // used from Task 9
pub const MAX_MARGIN_MM: f32 = 5.0;
/// How much one touch of the margin buttons moves it, in millimeters.
pub const MARGIN_STEP_MM: f32 = 0.5;

/// A margin as the booth keeps it: from 0 to 5 mm in half millimeters.
/// `None` for NaN.
pub fn tidy_margin(value: f64) -> Option<f32> {
    if value.is_nan() {
        return None;
    }
    let step = f64::from(MARGIN_STEP_MM);
    let rounded = (value.clamp(0.0, f64::from(MAX_MARGIN_MM)) / step).round() * step;
    Some(rounded as f32)
}

/// The margin of each printer, by the name Windows lists it with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Margins {
    mm: BTreeMap<String, f32>,
}

impl Margins {
    /// The margin in millimeters; 0 for a printer never adjusted.
    #[allow(dead_code)] // used from Task 8
    pub fn get(&self, printer: &str) -> f32 {
        self.mm.get(printer).copied().unwrap_or(0.0)
    }

    /// Moves the margin by `steps` half millimeters, keeps it and returns it.
    #[allow(dead_code)] // used from Task 9
    pub fn step(&mut self, printer: &str, steps: i32) -> f32 {
        let moved = f64::from(self.get(printer)) + f64::from(steps) * f64::from(MARGIN_STEP_MM);
        let margin = tidy_margin(moved).unwrap_or(0.0);
        self.mm.insert(printer.to_string(), margin);
        margin
    }

    /// Reads the file's text: the margins and a warning for each value skipped.
    /// `Err` with the parser's message when the text is not TOML.
    pub fn from_toml(text: &str) -> Result<(Margins, Vec<String>), String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut margins = Margins::default();
        let mut warnings = Vec::new();
        match table.get("margins_mm") {
            None => {}
            Some(toml::Value::Table(printers)) => {
                for (name, value) in printers {
                    let number = match value {
                        toml::Value::Float(f) => Some(*f),
                        toml::Value::Integer(i) => Some(*i as f64),
                        _ => None,
                    };
                    match number.and_then(tidy_margin) {
                        Some(mm) => {
                            margins.mm.insert(name.clone(), mm);
                        }
                        None => warnings.push(format!(
                            "{MARGINS_FILE}: the margin of \"{name}\" is not a number; skipped"
                        )),
                    }
                }
            }
            Some(_) => warnings.push(format!(
                "{MARGINS_FILE}: margins_mm is not a table; skipped"
            )),
        }
        Ok((margins, warnings))
    }

    /// One `[margins_mm]` table with every printer.
    pub fn to_toml(&self) -> String {
        let printers: toml::Table = self
            .mm
            .iter()
            .map(|(name, mm)| (name.clone(), toml::Value::Float(f64::from(*mm))))
            .collect();
        let mut table = toml::Table::new();
        table.insert("margins_mm".into(), toml::Value::Table(printers));
        toml::to_string(&table).expect("a table of numbers always encodes")
    }

    /// The margins in `path`. A missing file is no margins and no warning; a
    /// file that cannot be read or is not TOML is no margins and a warning.
    #[allow(dead_code)] // used from Task 8
    pub fn load(path: &Path) -> (Margins, Vec<String>) {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (Margins::default(), vec![]);
            }
            Err(e) => {
                let warning = format!("{MARGINS_FILE}: could not read {}: {e}", path.display());
                return (Margins::default(), vec![warning]);
            }
        };
        Margins::from_toml(&text).unwrap_or_else(|e| {
            let warning = format!("{MARGINS_FILE}: {} is not valid TOML: {e}", path.display());
            (Margins::default(), vec![warning])
        })
    }

    /// Writes a temporary file next to `path` and renames it over the old one,
    /// so a crash never leaves half a file.
    #[allow(dead_code)] // used from Task 9
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".tmp");
        let temporary = PathBuf::from(temporary);
        std::fs::write(&temporary, self.to_toml())
            .with_context(|| format!("could not write {}", temporary.display()))?;
        std::fs::rename(&temporary, path)
            .with_context(|| format!("could not replace {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_printer_never_adjusted_has_no_margin() {
        assert_eq!(Margins::default().get("Canon G1010 series"), 0.0);
    }

    #[test]
    fn steps_are_half_millimeters_from_0_to_5() {
        let mut m = Margins::default();
        assert_eq!(
            [1, 1, -1, -3, 20, 1].map(|steps| m.step("Canon", steps)),
            [0.5, 1.0, 0.5, 0.0, 5.0, 5.0]
        );
        assert_eq!((m.get("Canon"), m.get("Epson")), (5.0, 0.0));
    }

    #[test]
    fn the_file_reads_as_the_design_shows() {
        let (m, warnings) =
            Margins::from_toml("[margins_mm]\n\"Canon G1010 series\" = 1.0\n").unwrap();
        assert_eq!((m.get("Canon G1010 series"), warnings.len()), (1.0, 0));
        let text = m.to_toml();
        assert!(
            text.contains("[margins_mm]") && text.contains("\"Canon G1010 series\" = 1.0"),
            "{text}"
        );
    }

    #[test]
    fn printer_names_round_trip_whatever_their_characters() {
        let names = [
            "Canon G1010 series",
            "Impresora de María (copia 1)",
            "HP \"Sala\" [2]",
            "EPSON L8050 Series.Fotos",
            "a=b # c",
        ];
        let mut m = Margins::default();
        for (steps, name) in (1..).zip(names) {
            m.step(name, steps);
        }
        assert_eq!(Margins::from_toml(&m.to_toml()).unwrap(), (m, vec![]));
    }

    #[test]
    fn odd_values_are_clamped_rounded_or_skipped() {
        let text = "[margins_mm]\na = 1\nb = -2.0\nc = 7.3\nd = 1.26\ne = inf\nf = nan\ng = \"2\"\nh = true\n";
        let (m, warnings) = Margins::from_toml(text).unwrap();
        let mut expected = Margins::default();
        for (name, steps) in [("a", 2), ("b", 0), ("c", 10), ("d", 3), ("e", 10)] {
            expected.step(name, steps);
        }
        assert_eq!(m, expected);
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        for name in ["\"f\"", "\"g\"", "\"h\""] {
            assert!(warnings.iter().any(|w| w.contains(name)), "{warnings:?}");
        }
        let (m, warnings) = Margins::from_toml("margins_mm = 3\n").unwrap();
        assert_eq!((m, warnings.len()), (Margins::default(), 1));
    }

    #[test]
    fn a_missing_file_gives_no_margins_and_no_warning() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            Margins::load(&dir.path().join(MARGINS_FILE)),
            (Margins::default(), vec![])
        );
    }

    #[test]
    fn an_invalid_or_unreadable_file_gives_no_margins_and_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(MARGINS_FILE);
        std::fs::write(&path, "[margins_mm\n").unwrap();
        let (m, warnings) = Margins::load(&path);
        assert_eq!((m, warnings.len()), (Margins::default(), 1));
        assert!(warnings[0].contains(MARGINS_FILE), "{warnings:?}");
        let folder = dir.path().join("carpeta");
        std::fs::create_dir(&folder).unwrap();
        let (m, warnings) = Margins::load(&folder);
        assert_eq!((m, warnings.len()), (Margins::default(), 1));
    }

    #[test]
    fn a_save_writes_every_margin_through_a_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(MARGINS_FILE);
        let mut m = Margins::default();
        m.step("Canon G1010 series", 2);
        m.save(&path).unwrap();
        m.step("EPSON L8050 Series", 1);
        m.save(&path).unwrap();
        assert_eq!(Margins::load(&path), (m, vec![]));
        assert!(!dir.path().join("impresoras.toml.tmp").exists());
    }

    #[test]
    fn a_save_that_fails_says_so_and_keeps_the_margin() {
        let dir = tempfile::tempdir().unwrap();
        let mut m = Margins::default();
        m.step("Canon G1010 series", 2);
        let error = m
            .save(&dir.path().join("no-existe").join(MARGINS_FILE))
            .unwrap_err();
        assert!(format!("{error:#}").contains(MARGINS_FILE), "{error:#}");
        assert_eq!(m.get("Canon G1010 series"), 1.0);
    }
}
