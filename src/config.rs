//! Settings from `photobooth.toml`. Every key is optional and read on its own:
//! a bad value falls back to that setting's default and is reported, and the
//! other settings still apply. Problems never stop the booth.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use serde::de::DeserializeOwned;

/// Looked for in the current folder when no `--config` is given.
pub const DEFAULT_FILE_NAME: &str = "photobooth.toml";

/// Every setting, in the order the example file lists them.
pub const KEYS: [&str; 11] = [
    "camera_index",
    "camera_width",
    "camera_height",
    "countdown_seconds",
    "processing_seconds",
    "output_dir",
    "templates_dir",
    "fullscreen",
    "mirror_preview",
    "sound",
    "print_command",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Which camera to use (see `--list-cameras`).
    pub camera_index: u32,
    /// Preferred camera resolution; the closest supported one is used.
    pub camera_width: u32,
    pub camera_height: u32,
    /// Seconds counted down before each photo.
    pub countdown_seconds: u64,
    /// Seconds "Procesando..." stays on screen.
    pub processing_seconds: u64,
    /// Where photos go: one folder per day, prints in that folder's `impresiones`.
    pub output_dir: PathBuf,
    /// The templates offered on the event screen.
    #[allow(dead_code)] // used from Task 15
    pub templates_dir: PathBuf,
    pub fullscreen: bool,
    /// Show the live preview like a mirror. Saved photos are never mirrored.
    pub mirror_preview: bool,
    /// Beeps during the countdown.
    #[allow(dead_code)] // used from Task 14
    pub sound: bool,
    /// Program and arguments run for each print; `{file}` becomes its path. Empty: no command.
    pub print_command: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            camera_index: 0,
            camera_width: 1920,
            camera_height: 1080,
            countdown_seconds: 5,
            processing_seconds: 20,
            output_dir: PathBuf::from("fotos"),
            templates_dir: PathBuf::from("plantillas"),
            fullscreen: true,
            mirror_preview: true,
            sound: true,
            print_command: Vec::new(),
        }
    }
}

impl Config {
    /// Reads the contents of a config file. `Err` only when the text is not TOML;
    /// otherwise each problem setting keeps its default and is described (in
    /// Spanish, naming the setting) in the returned list.
    pub fn from_toml_str(text: &str) -> anyhow::Result<(Config, Vec<String>)> {
        let mut table: toml::Table = toml::from_str(text).context("the file is not valid TOML")?;
        let mut problems = Vec::new();
        let mut config = Config::default();
        for key in KEYS {
            let Some(value) = table.remove(key) else {
                continue;
            };
            if let Err(problem) = config.apply(key, value) {
                problems.push(problem);
            }
        }
        for key in table.keys() {
            problems.push(match key.as_str() {
                "review_seconds" => {
                    "review_seconds ya no existe (ahora es processing_seconds)".to_string()
                }
                "print_template" => {
                    "print_template ya no existe (la plantilla se elige en la pantalla del evento)"
                        .to_string()
                }
                other => format!("{other} no es un ajuste conocido"),
            });
        }
        Ok((config, problems))
    }

    /// Sets one setting from its value; on `Err` the setting is left as it was.
    fn apply(&mut self, key: &str, value: toml::Value) -> Result<(), String> {
        match key {
            "camera_index" => self.camera_index = convert(key, value)?,
            "camera_width" => self.camera_width = at_least(key, convert(key, value)?, 1)?,
            "camera_height" => self.camera_height = at_least(key, convert(key, value)?, 1)?,
            "countdown_seconds" => {
                self.countdown_seconds = between(key, convert(key, value)?, 1, 10)?
            }
            "processing_seconds" => {
                self.processing_seconds = between(key, convert(key, value)?, 1, 60)?
            }
            "output_dir" => self.output_dir = convert(key, value)?,
            "templates_dir" => self.templates_dir = convert(key, value)?,
            "fullscreen" => self.fullscreen = convert(key, value)?,
            "mirror_preview" => self.mirror_preview = convert(key, value)?,
            "sound" => self.sound = convert(key, value)?,
            "print_command" => {
                let command: Vec<String> = convert(key, value)?;
                if command.first().is_some_and(|p| p.trim().is_empty()) {
                    return Err(
                        "print_command: el primer elemento debe ser el programa que imprime"
                            .to_string(),
                    );
                }
                self.print_command = command;
            }
            _ => unreachable!("{key} is not in KEYS"),
        }
        Ok(())
    }

    pub fn countdown(&self) -> Duration {
        Duration::from_secs(self.countdown_seconds)
    }

    pub fn processing(&self) -> Duration {
        Duration::from_secs(self.processing_seconds)
    }
}

fn convert<T: DeserializeOwned>(key: &str, value: toml::Value) -> Result<T, String> {
    value
        .try_into()
        .map_err(|_| format!("{key} no tiene un valor válido"))
}

fn between(key: &str, value: u64, min: u64, max: u64) -> Result<u64, String> {
    if (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{key} debe estar entre {min} y {max} (tiene {value})"
        ))
    }
}

fn at_least(key: &str, value: u32, min: u32) -> Result<u32, String> {
    if value >= min {
        Ok(value)
    } else {
        Err(format!("{key} debe ser al menos {min} (tiene {value})"))
    }
}

/// The settings in use, where they came from, and what went wrong reading them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedConfig {
    pub config: Config,
    /// The file the settings came from; `None` when the defaults are used.
    pub path: Option<PathBuf>,
    /// Shown on screen when the file could not be used in full.
    pub warning: Option<String>,
}

/// Loads `explicit`, or `photobooth.toml` from the current folder when it exists.
pub fn load(explicit: Option<&Path>) -> LoadedConfig {
    match explicit {
        Some(path) => load_from(path, true),
        None => load_from(Path::new(DEFAULT_FILE_NAME), false),
    }
}

fn load_from(path: &Path, must_exist: bool) -> LoadedConfig {
    let defaults = |warning: Option<String>| LoadedConfig {
        config: Config::default(),
        path: None,
        warning,
    };
    let text = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return defaults(must_exist.then(|| {
                format!(
                    "No se encontró el archivo de configuración {}. Se usa la configuración predeterminada.",
                    path.display()
                )
            }));
        }
        Err(e) => return defaults(Some(unreadable(path, &e.into()))),
        Ok(text) => text,
    };
    match Config::from_toml_str(&text) {
        Err(e) => defaults(Some(unreadable(path, &e))),
        Ok((config, problems)) => LoadedConfig {
            config,
            path: Some(path.to_path_buf()),
            warning: (!problems.is_empty()).then(|| {
                format!(
                    "Revisa {}: {}. En su lugar se usan los valores predeterminados.",
                    path.display(),
                    problems.join("; ")
                )
            }),
        },
    }
}

fn unreadable(path: &Path, error: &anyhow::Error) -> String {
    format!(
        "No se pudo leer el archivo de configuración {} ({error:#}). Se usa la configuración predeterminada.",
        path.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_design() {
        let c = Config::default();
        assert_eq!(
            (c.camera_index, c.camera_width, c.camera_height),
            (0, 1920, 1080)
        );
        assert_eq!((c.countdown_seconds, c.processing_seconds), (5, 20));
        assert_eq!(
            (c.output_dir, c.templates_dir),
            (PathBuf::from("fotos"), PathBuf::from("plantillas"))
        );
        assert!(c.fullscreen && c.mirror_preview && c.sound);
        assert!(c.print_command.is_empty());
    }

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(
            Config::from_toml_str("").unwrap(),
            (Config::default(), vec![])
        );
    }

    #[test]
    fn given_keys_override_the_defaults() {
        let (c, problems) = Config::from_toml_str(
            "countdown_seconds = 7\nsound = false\nprint_command = [\"lp\", \"{file}\"]",
        )
        .unwrap();
        let expected = Config {
            countdown_seconds: 7,
            sound: false,
            print_command: vec!["lp".into(), "{file}".into()],
            ..Config::default()
        };
        assert_eq!((c, problems), (expected, vec![]));
    }

    #[test]
    fn a_bad_value_uses_its_default_and_the_other_settings_still_apply() {
        for (text, key) in [
            ("countdown_seconds = 0", "countdown_seconds"),
            ("countdown_seconds = 11", "countdown_seconds"),
            ("processing_seconds = 0", "processing_seconds"),
            ("processing_seconds = 61", "processing_seconds"),
            ("camera_width = 0", "camera_width"),
            ("camera_height = 0", "camera_height"),
            ("camera_index = \"1\"", "camera_index"),
            ("sound = \"no\"", "sound"),
            ("output_dir = 5", "output_dir"),
            ("print_command = [\"\"]", "print_command"),
        ] {
            let (c, problems) =
                Config::from_toml_str(&format!("{text}\nfullscreen = false")).unwrap();
            assert_eq!(
                c,
                Config {
                    fullscreen: false,
                    ..Config::default()
                },
                "{text}"
            );
            assert_eq!(problems.len(), 1, "{text}: {problems:?}");
            assert!(problems[0].contains(key), "{text}: {problems:?}");
        }
    }

    #[test]
    fn removed_and_unknown_settings_are_ignored_and_named() {
        let (c, problems) = Config::from_toml_str(
            "review_seconds = 5\nprint_template = \"x.png\"\ncountdwn = 3\ncountdown_seconds = 4",
        )
        .unwrap();
        assert_eq!(
            c,
            Config {
                countdown_seconds: 4,
                ..Config::default()
            }
        );
        let all = problems.join(" ");
        for key in ["review_seconds", "print_template", "countdwn"] {
            assert!(all.contains(key), "{all}");
        }
    }

    #[test]
    fn text_that_is_not_toml_is_an_error() {
        assert!(Config::from_toml_str("countdown_seconds = ").is_err());
    }

    #[test]
    fn example_file_changes_nothing_as_shipped() {
        let text = include_str!("../photobooth.example.toml");
        assert_eq!(
            Config::from_toml_str(text).unwrap(),
            (Config::default(), vec![])
        );
    }

    #[test]
    fn example_file_uncommented_lists_every_setting_at_its_default() {
        let text = include_str!("../photobooth.example.toml");
        let settings: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("# "))
            .filter(|line| {
                line.split_once(" = ").is_some_and(|(key, _)| {
                    !key.is_empty() && key.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                })
            })
            .collect();
        let keys: Vec<&str> = settings
            .iter()
            .map(|line| line.split_once(" = ").unwrap().0)
            .collect();
        assert_eq!(keys, KEYS);
        assert_eq!(
            Config::from_toml_str(&settings.join("\n")).unwrap(),
            (Config::default(), vec![])
        );
    }

    #[test]
    fn durations() {
        let c = Config::default();
        assert_eq!(
            (c.countdown(), c.processing()),
            (Duration::from_secs(5), Duration::from_secs(20))
        );
    }

    #[test]
    fn missing_default_file_is_silent() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = load_from(&dir.path().join("photobooth.toml"), false);
        assert_eq!(
            (loaded.config, loaded.path, loaded.warning),
            (Config::default(), None, None)
        );
    }

    #[test]
    fn missing_explicit_file_warns() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = load(Some(&dir.path().join("party.toml")));
        assert_eq!(loaded.config, Config::default());
        assert!(loaded.warning.unwrap().contains("party.toml"));
    }

    #[test]
    fn load_keeps_good_settings_next_to_a_bad_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("photobooth.toml");
        std::fs::write(&path, "countdown_seconds = 99\ncamera_index = 2").unwrap();
        let loaded = load(Some(&path));
        assert_eq!(
            loaded.config,
            Config {
                camera_index: 2,
                ..Config::default()
            }
        );
        assert_eq!(loaded.path, Some(path));
        let warning = loaded.warning.unwrap();
        assert!(
            warning.contains("countdown_seconds") && warning.contains("photobooth.toml"),
            "{warning}"
        );
    }

    #[test]
    fn load_unreadable_file_warns_and_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("photobooth.toml");
        std::fs::write(&path, "countdown_seconds = ").unwrap();
        let loaded = load(Some(&path));
        assert_eq!((loaded.config, loaded.path), (Config::default(), None));
        assert!(loaded.warning.unwrap().contains("photobooth.toml"));
    }

    #[test]
    fn load_good_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("photobooth.toml");
        std::fs::write(&path, "processing_seconds = 7").unwrap();
        let loaded = load(Some(&path));
        assert_eq!(loaded.config.processing_seconds, 7);
        assert_eq!((loaded.path, loaded.warning), (Some(path), None));
    }
}
