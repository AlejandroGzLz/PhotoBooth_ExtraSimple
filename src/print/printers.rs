//! What is kept for each printer in `impresoras.toml`: its four margins and
//! its seven print colors.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Context;

use super::color::{Adjustment, PrintColors};
use super::margins::{Margins, Side};

/// The file, beside the program, that remembers the printers' settings.
pub const PRINTERS_FILE: &str = "impresoras.toml";
/// A TOML number as `f64`; `None` for anything else.
fn number(value: &toml::Value) -> Option<f64> {
    match value {
        toml::Value::Float(f) => Some(*f),
        toml::Value::Integer(i) => Some(*i as f64),
        _ => None,
    }
}

/// What a change of the settings was about, for the "could not save" message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Margins,
    Colors,
}

/// Which kinds of change the last save could not keep. A failed save marks
/// only its own kind; a save that succeeds wrote both kinds and clears both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unsaved {
    #[allow(dead_code)] // used from Task 6
    pub margins: bool,
    pub colors: bool,
}

impl Unsaved {
    /// Notes how saving after `change` ended.
    pub fn record(&mut self, change: Change, saved: bool) {
        if saved {
            *self = Unsaved::default();
            return;
        }
        match change {
            Change::Margins => self.margins = true,
            Change::Colors => self.colors = true,
        }
    }
}

/// The margins and the colors of each printer, by the name Windows lists it
/// with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PrinterSettings {
    margins: BTreeMap<String, Margins>,
    colors: BTreeMap<String, PrintColors>,
}

impl PrinterSettings {
    /// The four margins; all 0 for a printer never adjusted.
    pub fn margins(&self, printer: &str) -> Margins {
        self.margins.get(printer).copied().unwrap_or_default()
    }

    /// Moves one side's margin by `steps` half millimeters, keeps the
    /// printer's entry even when it is back at 0, and returns the side's new
    /// value.
    pub fn step_margin(&mut self, printer: &str, side: Side, steps: i32) -> f32 {
        self.margins
            .entry(printer.to_string())
            .or_default()
            .step(side, steps)
    }

    /// The colors; all 0 for a printer never adjusted.
    pub fn colors(&self, printer: &str) -> PrintColors {
        self.colors.get(printer).copied().unwrap_or_default()
    }

    /// Moves one color by `steps`, keeps the printer's entry even when it is
    /// back at 0, and returns the new value.
    pub fn step_color(&mut self, printer: &str, which: Adjustment, steps: i32) -> i32 {
        self.colors
            .entry(printer.to_string())
            .or_default()
            .step(which, steps)
    }

    /// Reads the file's text: the settings and a warning for each value
    /// skipped. `Err` with the parser's message when the text is not TOML.
    pub fn from_toml(text: &str) -> Result<(PrinterSettings, Vec<String>), String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let mut settings = PrinterSettings::default();
        let mut warnings = Vec::new();
        match table.get("margins_mm") {
            None => {}
            Some(toml::Value::Table(printers)) => {
                for (name, entry) in printers {
                    let margins = match entry {
                        toml::Value::Table(keys) => {
                            let mut margins = Margins::default();
                            for (key, value) in keys {
                                let Some(side) = Side::ALL.into_iter().find(|s| s.key() == key)
                                else {
                                    warnings.push(format!(
                                        "{PRINTERS_FILE}: the margins of \"{name}\" have an unknown key \"{key}\"; skipped"
                                    ));
                                    continue;
                                };
                                if !number(value).is_some_and(|n| margins.set(side, n)) {
                                    warnings.push(format!(
                                        "{PRINTERS_FILE}: the {key} margin of \"{name}\" is not a number; skipped"
                                    ));
                                }
                            }
                            margins
                        }
                        // The old file: one number for the four sides.
                        value => match number(value) {
                            Some(mm) if !mm.is_nan() => Margins::uniform(mm as f32),
                            Some(_) => {
                                warnings.push(format!(
                                    "{PRINTERS_FILE}: the margin of \"{name}\" is not a number; skipped"
                                ));
                                continue;
                            }
                            None => {
                                warnings.push(format!(
                                    "{PRINTERS_FILE}: the margins of \"{name}\" are neither a number nor a table; skipped"
                                ));
                                continue;
                            }
                        },
                    };
                    settings.margins.insert(name.clone(), margins);
                }
            }
            Some(_) => warnings.push(format!(
                "{PRINTERS_FILE}: margins_mm is not a table; skipped"
            )),
        }
        match table.get("colors") {
            None => {}
            Some(toml::Value::Table(printers)) => {
                for (name, entry) in printers {
                    let toml::Value::Table(keys) = entry else {
                        warnings.push(format!(
                            "{PRINTERS_FILE}: the colors of \"{name}\" are not a table; skipped"
                        ));
                        continue;
                    };
                    let mut colors = PrintColors::default();
                    for (key, value) in keys {
                        let Some(which) = Adjustment::ALL.into_iter().find(|a| a.key() == key)
                        else {
                            warnings.push(format!(
                                "{PRINTERS_FILE}: the colors of \"{name}\" have an unknown key \"{key}\"; skipped"
                            ));
                            continue;
                        };
                        if !number(value).is_some_and(|n| colors.set(which, n)) {
                            warnings.push(format!(
                                "{PRINTERS_FILE}: the {key} of \"{name}\" is not a number; skipped"
                            ));
                        }
                    }
                    settings.colors.insert(name.clone(), colors);
                }
            }
            Some(_) => warnings.push(format!("{PRINTERS_FILE}: colors is not a table; skipped")),
        }
        Ok((settings, warnings))
    }

    /// The `[margins_mm."<printer>"]` and `[colors."<printer>"]` tables of
    /// every printer.
    pub fn to_toml(&self) -> String {
        let margins: toml::Table = self
            .margins
            .iter()
            .map(|(name, margins)| {
                let keys: toml::Table = Side::ALL
                    .into_iter()
                    .map(|side| {
                        (
                            side.key().to_string(),
                            toml::Value::Float(f64::from(margins.get(side))),
                        )
                    })
                    .collect();
                (name.clone(), toml::Value::Table(keys))
            })
            .collect();
        let colors: toml::Table = self
            .colors
            .iter()
            .map(|(name, colors)| {
                let keys: toml::Table = Adjustment::ALL
                    .into_iter()
                    .map(|which| {
                        (
                            which.key().to_string(),
                            toml::Value::Integer(i64::from(colors.get(which))),
                        )
                    })
                    .collect();
                (name.clone(), toml::Value::Table(keys))
            })
            .collect();
        let mut table = toml::Table::new();
        table.insert("margins_mm".into(), toml::Value::Table(margins));
        table.insert("colors".into(), toml::Value::Table(colors));
        toml::to_string(&table).expect("a table of numbers always encodes")
    }

    /// The settings in `path`. A missing file is no settings and no warning;
    /// a file that cannot be read or is not TOML is no settings and a warning.
    pub fn load(path: &Path) -> (PrinterSettings, Vec<String>) {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (PrinterSettings::default(), vec![]);
            }
            Err(e) => {
                let warning = format!("{PRINTERS_FILE}: could not read {}: {e}", path.display());
                return (PrinterSettings::default(), vec![warning]);
            }
        };
        PrinterSettings::from_toml(&text).unwrap_or_else(|e| {
            let warning = format!("{PRINTERS_FILE}: {} is not valid TOML: {e}", path.display());
            (PrinterSettings::default(), vec![warning])
        })
    }

    /// Writes a temporary file next to `path` and renames it over the old one,
    /// so a crash never leaves half a file.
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
    use crate::print::color::{Adjustment, PrintColors};
    use crate::print::margins::tests::sides;

    #[test]
    fn a_printer_never_adjusted_has_no_margin() {
        assert_eq!(
            PrinterSettings::default().margins("Canon G1010 series"),
            Margins::default()
        );
    }

    #[test]
    fn steps_are_half_millimeters_from_0_to_5() {
        let mut m = PrinterSettings::default();
        assert_eq!(
            [1, 1, -1, -3, 20, 1].map(|steps| m.step_margin("Canon", Side::Top, steps)),
            [0.5, 1.0, 0.5, 0.0, 5.0, 5.0]
        );
        assert_eq!(m.margins("Canon"), sides([5.0, 0.0, 0.0, 0.0]));
        assert_eq!(m.margins("Epson"), Margins::default());
    }

    #[test]
    fn todays_file_gives_four_equal_sides_and_is_written_as_tables() {
        let (settings, warnings) =
            PrinterSettings::from_toml("[margins_mm]\n\"Canon G1010 series\" = 2.0\n").unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(settings.margins("Canon G1010 series"), sides([2.0; 4]));
        assert_eq!(
            settings.colors("Canon G1010 series"),
            PrintColors::default()
        );
        let written = settings.to_toml();
        for line in [
            "[margins_mm.\"Canon G1010 series\"]",
            "top = 2.0",
            "bottom = 2.0",
            "left = 2.0",
            "right = 2.0",
        ] {
            assert!(written.lines().any(|l| l == line), "{line}: {written}");
        }
        assert!(
            !written.contains("\"Canon G1010 series\" = 2.0"),
            "{written}"
        );
        assert_eq!(
            PrinterSettings::from_toml(&written).unwrap(),
            (settings, vec![])
        );
    }

    #[test]
    fn the_file_reads_as_the_design_shows() {
        let text = "[colors.\"Canon G1010 series\"]\nbrightness = 0\ncontrast = 10\ncyan = 0\nmagenta = 0\nsaturation = 10\nshadows = 20\nyellow = 15\n\n[margins_mm.\"Canon G1010 series\"]\nbottom = 3.0\nleft = 1.5\nright = 3.0\ntop = 1.5\n";
        let (settings, warnings) = PrinterSettings::from_toml(text).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            settings.margins("Canon G1010 series").to_string(),
            "top 1.5, bottom 3.0, left 1.5, right 3.0 mm"
        );
        assert_eq!(
            settings
                .colors("Canon G1010 series")
                .get(Adjustment::Shadows),
            20
        );
        assert_eq!(
            PrinterSettings::from_toml(&settings.to_toml()).unwrap(),
            (settings, vec![])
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
        let mut m = PrinterSettings::default();
        for ((steps, name), side) in (1..).zip(names).zip(Side::ALL.into_iter().cycle()) {
            m.step_margin(name, side, steps);
        }
        assert_eq!(
            PrinterSettings::from_toml(&m.to_toml()).unwrap(),
            (m, vec![])
        );
    }

    #[test]
    fn odd_values_are_clamped_rounded_or_skipped() {
        let text = "[margins_mm]\na = 1\nb = -2.0\nc = 7.3\nd = 1.26\ne = inf\nf = nan\ng = \"2\"\nh = true\n";
        let (m, warnings) = PrinterSettings::from_toml(text).unwrap();
        let mut expected = PrinterSettings::default();
        for (name, steps) in [("a", 2), ("b", 0), ("c", 10), ("d", 3), ("e", 10)] {
            for side in Side::ALL {
                expected.step_margin(name, side, steps);
            }
        }
        assert_eq!(m, expected);
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        for name in ["\"f\"", "\"g\"", "\"h\""] {
            assert!(warnings.iter().any(|w| w.contains(name)), "{warnings:?}");
        }
        let (m, warnings) = PrinterSettings::from_toml("margins_mm = 3\n").unwrap();
        assert_eq!((m, warnings.len()), (PrinterSettings::default(), 1));
    }

    #[test]
    fn odd_margins_are_clamped_rounded_or_skipped() {
        let text = "[margins_mm]\na = 2.0\nb = nan\nc = \"2\"\nd = true\n\n[margins_mm.e]\ntop = 5.3\nbottom = -1\nleft = 1.26\nright = 1.24\n\n[margins_mm.f]\ntop = nan\nbottom = \"1\"\narriba = 2.0\nright = 1.5\n";
        let (settings, warnings) = PrinterSettings::from_toml(text).unwrap();
        let mut expected = PrinterSettings::default();
        for side in Side::ALL {
            expected.step_margin("a", side, 4);
        }
        for (side, steps) in Side::ALL.into_iter().zip([10, 0, 3, 2]) {
            expected.step_margin("e", side, steps);
        }
        expected.step_margin("f", Side::Right, 3);
        assert_eq!(
            settings, expected,
            "b, c and d are skipped; f's other sides are 0"
        );
        assert_eq!(warnings.len(), 6, "{warnings:?}");
        for word in [
            "\"b\"",
            "\"c\"",
            "\"d\"",
            "top margin",
            "bottom margin",
            "\"arriba\"",
        ] {
            assert!(
                warnings.iter().any(|w| w.contains(word)),
                "{word}: {warnings:?}"
            );
        }
        let (settings, warnings) = PrinterSettings::from_toml("margins_mm = 3\n").unwrap();
        assert_eq!((settings, warnings.len()), (PrinterSettings::default(), 1));
    }

    #[test]
    fn a_missing_file_gives_no_margins_and_no_warning() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            PrinterSettings::load(&dir.path().join(PRINTERS_FILE)),
            (PrinterSettings::default(), vec![])
        );
    }

    #[test]
    fn an_invalid_or_unreadable_file_gives_no_margins_and_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(PRINTERS_FILE);
        std::fs::write(&path, "[margins_mm\n").unwrap();
        let (m, warnings) = PrinterSettings::load(&path);
        assert_eq!((m, warnings.len()), (PrinterSettings::default(), 1));
        assert!(warnings[0].contains(PRINTERS_FILE), "{warnings:?}");
        let folder = dir.path().join("carpeta");
        std::fs::create_dir(&folder).unwrap();
        let (m, warnings) = PrinterSettings::load(&folder);
        assert_eq!((m, warnings.len()), (PrinterSettings::default(), 1));
    }

    #[test]
    fn a_save_writes_every_margin_through_a_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(PRINTERS_FILE);
        let mut m = PrinterSettings::default();
        m.step_margin("Canon G1010 series", Side::Top, 2);
        m.save(&path).unwrap();
        m.step_margin("EPSON L8050 Series", Side::Top, 1);
        m.save(&path).unwrap();
        assert_eq!(PrinterSettings::load(&path), (m, vec![]));
        assert!(!dir.path().join("impresoras.toml.tmp").exists());
    }

    #[test]
    fn the_colors_read_as_the_design_shows() {
        let todays = "[colors.\"Canon G1010 series\"]\nsaturation = 10\ncyan = 0\nmagenta = 0\nyellow = 15\n";
        let (settings, warnings) = PrinterSettings::from_toml(todays).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            settings.colors("Canon G1010 series").to_string(),
            "saturation +10, cyan 0, magenta 0, yellow +15, brightness 0, contrast 0, shadows 0"
        );
        let text = "[colors.\"Canon G1010 series\"]\nbrightness = 0\ncontrast = 10\ncyan = 0\nmagenta = 0\nsaturation = 10\nshadows = 20\nyellow = 15\n";
        let (settings, warnings) = PrinterSettings::from_toml(text).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            settings.colors("Canon G1010 series").to_string(),
            "saturation +10, cyan 0, magenta 0, yellow +15, brightness 0, contrast +10, shadows +20"
        );
        let written = settings.to_toml();
        // Whole lines, so that `contrast = 10.0` would not pass.
        for line in [
            "[colors.\"Canon G1010 series\"]",
            "saturation = 10",
            "brightness = 0",
            "contrast = 10",
            "shadows = 20",
            "yellow = 15",
        ] {
            assert!(written.lines().any(|l| l == line), "{line}: {written}");
        }
    }

    #[test]
    fn margins_and_colors_round_trip_together_whatever_the_names() {
        let names = [
            "Canon G1010 series",
            "Impresora de María (copia 1)",
            "HP \"Sala\" [2]",
            "EPSON L8050 Series.Fotos",
            "a=b # c",
        ];
        let mut settings = PrinterSettings::default();
        for (steps, name) in (1..).zip(names) {
            settings.step_margin(name, Side::ALL[steps as usize % 4], steps);
            settings.step_color(name, Adjustment::Yellow, steps);
            settings.step_color(name, Adjustment::Saturation, -steps);
            settings.step_color(name, Adjustment::Shadows, steps);
        }
        // Adjusted, then back at 0: still written, as a margin at 0 is.
        settings.step_color("Solo colores", Adjustment::Cyan, 1);
        settings.step_color("Solo colores", Adjustment::Cyan, -1);
        settings.step_margin("Solo márgenes", Side::Left, 1);
        settings.step_margin("Solo márgenes", Side::Left, -1);
        assert_eq!(
            PrinterSettings::from_toml(&settings.to_toml()).unwrap(),
            (settings, vec![])
        );
    }

    #[test]
    fn odd_colors_are_clamped_rounded_or_skipped() {
        let text = "[colors]\nc = 3\n\n[colors.a]\nsaturation = 52\ncyan = 12\nmagenta = 13.0\nyellow = 12.5\n\n[colors.b]\nyellow = -12.5\ncyan = nan\nmagenta = \"10\"\nbrillo = 5\n";
        let (settings, warnings) = PrinterSettings::from_toml(text).unwrap();
        let values = |name: &str| Adjustment::ALL.map(|which| settings.colors(name).get(which));
        assert_eq!(
            (values("a"), values("b"), values("c")),
            ([50, 10, 15, 15, 0, 0, 0], [0, 0, 0, -15, 0, 0, 0], [0; 7])
        );
        assert_eq!(warnings.len(), 4, "{warnings:?}");
        for word in ["\"c\"", "cyan", "magenta", "brillo"] {
            assert!(
                warnings.iter().any(|w| w.contains(word)),
                "{word}: {warnings:?}"
            );
        }
        let (settings, warnings) =
            PrinterSettings::from_toml("colors = 3\n[margins_mm]\np = 1.0\n").unwrap();
        assert_eq!(
            (settings.margins("p"), settings.colors("p"), warnings.len()),
            (sides([1.0; 4]), PrintColors::default(), 1)
        );
    }

    #[test]
    fn saving_one_kind_keeps_the_other() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(PRINTERS_FILE);
        let mut settings = PrinterSettings::default();
        settings.step_margin("Canon G1010 series", Side::Top, 2);
        settings.save(&path).unwrap();
        settings.step_color("Canon G1010 series", Adjustment::Yellow, 3);
        settings.save(&path).unwrap();
        let (mut read, warnings) = PrinterSettings::load(&path);
        let yellow = |s: &PrinterSettings| s.colors("Canon G1010 series").get(Adjustment::Yellow);
        assert_eq!(
            (
                read.margins("Canon G1010 series").get(Side::Top),
                yellow(&read),
                warnings.len()
            ),
            (1.0, 15, 0)
        );
        read.step_margin("Canon G1010 series", Side::Top, 1);
        read.save(&path).unwrap();
        assert_eq!(yellow(&PrinterSettings::load(&path).0), 15);
    }

    #[test]
    fn a_failed_save_shows_only_its_own_message_until_a_save_succeeds() {
        let mut unsaved = Unsaved::default();
        unsaved.record(Change::Colors, false);
        assert_eq!(
            unsaved,
            Unsaved {
                margins: false,
                colors: true
            }
        );
        unsaved.record(Change::Margins, false);
        assert_eq!(
            unsaved,
            Unsaved {
                margins: true,
                colors: true
            }
        );
        unsaved.record(Change::Colors, true);
        assert_eq!(
            unsaved,
            Unsaved::default(),
            "a save writes both kinds, so it clears both messages"
        );
    }

    #[test]
    fn a_save_that_fails_says_so_and_keeps_the_values() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = PrinterSettings::default();
        settings.step_margin("Canon G1010 series", Side::Top, 2);
        settings.step_color("Canon G1010 series", Adjustment::Yellow, 3);
        let error = settings
            .save(&dir.path().join("no-existe").join(PRINTERS_FILE))
            .unwrap_err();
        assert!(format!("{error:#}").contains(PRINTERS_FILE), "{error:#}");
        assert_eq!(settings.margins("Canon G1010 series").get(Side::Top), 1.0);
        assert_eq!(
            settings
                .colors("Canon G1010 series")
                .get(Adjustment::Yellow),
            15
        );
    }
}
