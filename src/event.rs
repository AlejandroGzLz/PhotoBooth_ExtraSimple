//! The pure rules of an event: the event day, the two text lines, the colors,
//! the guests' background and what the event screen remembers.

use std::path::Path;
use std::time::Duration;

use anyhow::Context;
use chrono::{Datelike, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

/// The most characters one line of event text may have.
#[allow(dead_code)] // used from Task 15
pub const MAX_LINE_CHARS: usize = 40;
/// How long the booth must sit idle on a new event day before it goes back to
/// the event screen.
#[allow(dead_code)] // used from Task 15
pub const IDLE_BEFORE_NEW_DAY: Duration = Duration::from_secs(2 * 60 * 60);
/// The file that remembers the last event, next to the app.
#[allow(dead_code)] // used from Task 16
pub const LAST_EVENT_FILE: &str = "ultimo-evento.toml";

/// The date of the event `now` belongs to: the day changes at 6 a.m., so a
/// party that runs past midnight stays on the evening's date.
#[allow(dead_code)] // used from Task 13
pub fn event_day(now: NaiveDateTime) -> NaiveDate {
    (now - chrono::Duration::hours(6)).date()
}

/// The lines to print: each trimmed, cut to `MAX_LINE_CHARS` characters and
/// trimmed again, empty ones dropped, order kept.
#[allow(dead_code)] // used from Task 15
pub fn event_lines(first: &str, second: &str) -> Vec<String> {
    [first, second]
        .into_iter()
        .map(cut_line)
        .filter(|line| !line.is_empty())
        .collect()
}

fn cut_line(text: &str) -> String {
    let cut: String = text.trim().chars().take(MAX_LINE_CHARS).collect();
    cut.trim().to_string()
}

/// The three text colors of the print.
#[allow(dead_code)] // used from Task 15
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextColor {
    Naranja,
    Dorado,
    GrisOscuro,
}

#[allow(dead_code)] // used from Task 15
impl TextColor {
    pub const ALL: [TextColor; 3] = [TextColor::Naranja, TextColor::Dorado, TextColor::GrisOscuro];

    pub fn rgb(self) -> [u8; 3] {
        match self {
            TextColor::Naranja => [0xD5, 0x7C, 0x2F],
            TextColor::Dorado => [0xC7, 0xA3, 0x4F],
            TextColor::GrisOscuro => [0x3B, 0x3B, 0x3B],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TextColor::Naranja => "Naranja",
            TextColor::Dorado => "Dorado",
            TextColor::GrisOscuro => "Gris oscuro",
        }
    }
}

/// The closest text color to `rgb`, if it is within 60 (Euclidean RGB distance).
#[allow(dead_code)] // used from Task 15
pub fn suggest_color(rgb: [u8; 3]) -> Option<TextColor> {
    let distance_squared = |color: TextColor| -> i32 {
        color
            .rgb()
            .iter()
            .zip(rgb)
            .map(|(&a, b)| (i32::from(a) - i32::from(b)).pow(2))
            .sum()
    };
    TextColor::ALL
        .into_iter()
        .min_by_key(|&color| distance_squared(color))
        .filter(|&color| distance_squared(color) <= 60 * 60)
}

/// The guests' screen background.
#[allow(dead_code)] // used from Task 13
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    #[default]
    RedCurtain,
    Confetti,
    Fireworks,
}

#[allow(dead_code)] // used from Task 13
impl Background {
    pub const ALL: [Background; 3] = [
        Background::RedCurtain,
        Background::Confetti,
        Background::Fireworks,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Background::RedCurtain => "Telón rojo",
            Background::Confetti => "Confeti",
            Background::Fireworks => "Fuegos artificiales",
        }
    }
}

/// A date like "viernes 4 de diciembre de 2026".
#[allow(dead_code)] // used from Task 16
pub fn long_date_es(day: NaiveDate) -> String {
    const WEEKDAYS: [&str; 7] = [
        "lunes",
        "martes",
        "miércoles",
        "jueves",
        "viernes",
        "sábado",
        "domingo",
    ];
    const MONTHS: [&str; 12] = [
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ];
    format!(
        "{} {} de {} de {}",
        WEEKDAYS[day.weekday().num_days_from_monday() as usize],
        day.day(),
        MONTHS[day.month0() as usize],
        day.year()
    )
}

/// Whether the booth should return to the event screen: it is a new event day
/// and nothing happened for `IDLE_BEFORE_NEW_DAY`. A clock set back never
/// counts as idle time.
#[allow(dead_code)] // used from Task 15
pub fn back_to_event_screen(
    event_day_now: NaiveDate,
    last_activity: NaiveDateTime,
    now: NaiveDateTime,
) -> bool {
    let idle = now - last_activity;
    event_day(now) != event_day_now
        && idle >= chrono::Duration::from_std(IDLE_BEFORE_NEW_DAY).expect("two hours fit")
}

/// What the event screen remembers between runs.
#[allow(dead_code)] // used from Task 16
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastEvent {
    /// A file name in the templates folder; `None` is the included template.
    pub template: Option<String>,
    pub line1: String,
    pub line2: String,
    pub color: TextColor,
    pub background: Background,
    /// `None` means "No imprimir".
    pub printer: Option<String>,
    /// The event day as `%Y-%m-%d`.
    pub event_day: String,
}

#[allow(dead_code)] // used from Task 16
impl LastEvent {
    /// The remembered event, or `None` if the file is missing or unreadable.
    pub fn load(path: &Path) -> Option<LastEvent> {
        let text = std::fs::read_to_string(path).ok()?;
        toml::from_str(&text).ok()
    }

    /// Writes a temporary file next to `path` and renames it over the old one,
    /// so a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let text = toml::to_string(self).context("could not encode the last event")?;
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".tmp");
        let temporary = std::path::PathBuf::from(temporary);
        std::fs::write(&temporary, text)
            .with_context(|| format!("could not write {}", temporary.display()))?;
        std::fs::rename(&temporary, path)
            .with_context(|| format!("could not replace {}", path.display()))
    }

    /// Both lines, only when this event is from `today`'s event day.
    pub fn lines_for(&self, today: NaiveDate) -> Option<(String, String)> {
        let saved = NaiveDate::parse_from_str(&self.event_day, "%Y-%m-%d").ok()?;
        (saved == today).then(|| (cut_chars(&self.line1), cut_chars(&self.line2)))
    }
}

fn cut_chars(text: &str) -> String {
    text.chars().take(MAX_LINE_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveDateTime};

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }
    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> NaiveDateTime {
        day(y, m, d).and_hms_opt(h, min, 0).unwrap()
    }
    fn sample() -> LastEvent {
        LastEvent {
            template: Some("Boda naranja.png".into()),
            line1: "Valentina".into(),
            line2: "Mis XV años".into(),
            color: TextColor::Naranja,
            background: Background::Fireworks,
            printer: Some("Canon G1010 series".into()),
            event_day: "2026-12-04".into(),
        }
    }

    #[test]
    fn the_event_day_changes_at_six_in_the_morning() {
        assert_eq!(event_day(at(2026, 12, 5, 5, 59)), day(2026, 12, 4));
        assert_eq!(event_day(at(2026, 12, 5, 6, 0)), day(2026, 12, 5));
        assert_eq!(event_day(at(2026, 12, 4, 23, 30)), day(2026, 12, 4));
    }

    #[test]
    fn lines_are_trimmed_and_empty_ones_dropped() {
        assert_eq!(
            event_lines("  Valentina ", "Mis XV años"),
            ["Valentina", "Mis XV años"]
        );
        assert_eq!(event_lines("", "Mis XV años"), ["Mis XV años"]);
        assert_eq!(event_lines("Valentina", "   "), ["Valentina"]);
        assert_eq!(event_lines(" ", ""), Vec::<String>::new());
    }

    #[test]
    fn long_lines_are_cut_to_the_limit() {
        assert_eq!(event_lines(&"ñ".repeat(45), "")[0].chars().count(), 40);
    }

    #[test]
    fn a_cut_line_does_not_end_in_a_space() {
        let line = format!("{} y más texto", "a".repeat(39));
        assert_eq!(event_lines(&line, ""), ["a".repeat(39)]);
    }

    #[test]
    fn the_three_colors() {
        assert_eq!(
            TextColor::ALL.map(TextColor::rgb),
            [[0xD5, 0x7C, 0x2F], [0xC7, 0xA3, 0x4F], [0x3B, 0x3B, 0x3B]]
        );
        assert_eq!(
            TextColor::ALL.map(TextColor::label),
            ["Naranja", "Dorado", "Gris oscuro"]
        );
    }

    #[test]
    fn the_three_backgrounds() {
        assert_eq!(
            Background::ALL.map(Background::label),
            ["Telón rojo", "Confeti", "Fuegos artificiales"]
        );
        assert_eq!(Background::default(), Background::RedCurtain);
    }

    #[test]
    fn color_suggestions() {
        assert_eq!(suggest_color([0xC7, 0xA3, 0x4F]), Some(TextColor::Dorado));
        assert_eq!(suggest_color([220, 130, 40]), Some(TextColor::Naranja));
        assert_eq!(suggest_color([59, 59, 119]), Some(TextColor::GrisOscuro)); // exactly 60 away
        assert_eq!(suggest_color([59, 59, 120]), None); // 61 away
        assert_eq!(suggest_color([30, 90, 200]), None);
    }

    #[test]
    fn long_date_in_spanish() {
        for (d, text) in [
            (day(2026, 12, 4), "viernes 4 de diciembre de 2026"),
            (day(2026, 12, 5), "sábado 5 de diciembre de 2026"),
            (day(2026, 12, 2), "miércoles 2 de diciembre de 2026"),
            (day(2027, 1, 1), "viernes 1 de enero de 2027"),
            (day(2026, 3, 2), "lunes 2 de marzo de 2026"),
            (day(2028, 2, 29), "martes 29 de febrero de 2028"),
            (day(2026, 9, 13), "domingo 13 de septiembre de 2026"),
        ] {
            assert_eq!(long_date_es(d), text);
        }
    }

    #[test]
    fn back_to_the_event_screen_only_after_two_idle_hours_on_a_new_day() {
        let event = day(2026, 12, 4);
        assert!(!back_to_event_screen(
            event,
            at(2026, 12, 4, 22, 0),
            at(2026, 12, 5, 3, 0)
        )); // same event day
        assert!(!back_to_event_screen(
            event,
            at(2026, 12, 5, 5, 0),
            at(2026, 12, 5, 6, 30)
        )); // new day, 1 h 30 idle
        assert!(back_to_event_screen(
            event,
            at(2026, 12, 5, 4, 30),
            at(2026, 12, 5, 6, 30)
        )); // new day, 2 h idle
        assert!(back_to_event_screen(
            event,
            at(2026, 12, 5, 1, 0),
            at(2026, 12, 11, 19, 0)
        )); // laptop closed for days
        assert!(!back_to_event_screen(
            event,
            at(2026, 12, 5, 5, 40),
            at(2026, 12, 5, 6, 30)
        )); // party past 6 a.m.
        assert!(!back_to_event_screen(
            event,
            at(2026, 12, 5, 10, 0),
            at(2026, 12, 5, 8, 0)
        )); // clock set back
    }

    #[test]
    fn the_last_event_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LAST_EVENT_FILE);
        sample().save(&path).unwrap();
        assert_eq!(LastEvent::load(&path), Some(sample()));
        let no_printer = LastEvent {
            printer: None,
            template: None,
            ..sample()
        };
        no_printer.save(&path).unwrap();
        assert_eq!(LastEvent::load(&path), Some(no_printer));
    }

    #[test]
    fn a_missing_or_broken_last_event_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LAST_EVENT_FILE);
        assert_eq!(LastEvent::load(&path), None);
        for text in ["color = 5", "esto no es toml ="] {
            std::fs::write(&path, text).unwrap();
            assert_eq!(LastEvent::load(&path), None, "{text}");
        }
    }

    #[test]
    fn lines_are_restored_only_on_the_same_event_day() {
        let last = sample();
        assert_eq!(
            last.lines_for(day(2026, 12, 4)),
            Some(("Valentina".into(), "Mis XV años".into()))
        );
        assert_eq!(last.lines_for(day(2026, 12, 5)), None);
        assert_eq!(
            LastEvent {
                event_day: "mañana".into(),
                ..sample()
            }
            .lines_for(day(2026, 12, 4)),
            None
        );
    }
}
