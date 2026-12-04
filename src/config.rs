//! Settings from `photobooth.toml`. Every key is optional; problems never stop the booth.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, bail};
use serde::Deserialize;

/// Looked for in the current folder when no `--config` is given.
pub const DEFAULT_FILE_NAME: &str = "photobooth.toml";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Which camera to use (see `--list-cameras`).
    pub camera_index: u32,
    /// Preferred camera resolution; the closest supported one is used.
    pub camera_width: u32,
    pub camera_height: u32,
    /// Seconds counted down before each photo.
    pub countdown_seconds: u64,
    /// Seconds the finished print stays on screen.
    pub review_seconds: u64,
    /// Where photos go; prints go to its `prints` subfolder.
    pub output_dir: PathBuf,
    pub fullscreen: bool,
    /// Show the live preview like a mirror. Saved photos are never mirrored.
    pub mirror_preview: bool,
    /// Print design; `None` uses the built-in one.
    pub print_template: Option<PathBuf>,
    /// Program and arguments run for each print; `{file}` becomes its path. Empty: no printing.
    pub print_command: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            camera_index: 0,
            camera_width: 1920,
            camera_height: 1080,
            countdown_seconds: 3,
            review_seconds: 5,
            output_dir: PathBuf::from("photos"),
            fullscreen: true,
            mirror_preview: true,
            print_template: None,
            print_command: Vec::new(),
        }
    }
}

impl Config {
    /// Parses and validates the contents of a config file.
    pub fn from_toml_str(text: &str) -> anyhow::Result<Config> {
        let config: Config = toml::from_str(text).context("the file could not be read")?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        check_range("countdown_seconds", self.countdown_seconds, 1, 10)?;
        check_range("review_seconds", self.review_seconds, 1, 30)?;
        check_range("camera_width", self.camera_width.into(), 1, u64::MAX)?;
        check_range("camera_height", self.camera_height.into(), 1, u64::MAX)?;
        if self
            .print_command
            .first()
            .is_some_and(|program| program.trim().is_empty())
        {
            bail!("print_command: the first item must be the program to run");
        }
        Ok(())
    }

    pub fn countdown(&self) -> Duration {
        Duration::from_secs(self.countdown_seconds)
    }

    pub fn review(&self) -> Duration {
        Duration::from_secs(self.review_seconds)
    }
}

fn check_range(key: &str, value: u64, min: u64, max: u64) -> anyhow::Result<()> {
    if value < min || value > max {
        if max == u64::MAX {
            bail!("{key} must be at least {min} (got {value})");
        }
        bail!("{key} must be between {min} and {max} (got {value})");
    }
    Ok(())
}

/// The settings in use, where they came from, and what went wrong reading them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedConfig {
    pub config: Config,
    /// The file the settings came from; `None` when the defaults are used.
    pub path: Option<PathBuf>,
    /// Shown on screen when the file could not be used.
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
    let result = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == ErrorKind::NotFound && !must_exist => {
            return LoadedConfig {
                config: Config::default(),
                path: None,
                warning: None,
            };
        }
        Err(e) => Err(anyhow::Error::new(e)),
        Ok(text) => Config::from_toml_str(&text),
    };
    match result {
        Ok(config) => LoadedConfig {
            config,
            path: Some(path.to_path_buf()),
            warning: None,
        },
        Err(e) => LoadedConfig {
            config: Config::default(),
            path: None,
            warning: Some(format!(
                "Problem with config file {}: {e:#}. Using default settings.",
                path.display()
            )),
        },
    }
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
        assert_eq!((c.countdown_seconds, c.review_seconds), (3, 5));
        assert_eq!(c.output_dir, PathBuf::from("photos"));
        assert!(c.fullscreen && c.mirror_preview);
        assert_eq!((c.print_template, c.print_command), (None, vec![]));
    }

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::from_toml_str("").unwrap(), Config::default());
    }

    #[test]
    fn partial_file_overrides_only_given_keys() {
        let c = Config::from_toml_str(
            "countdown_seconds = 5\nfullscreen = false\nprint_command = [\"lp\", \"{file}\"]",
        )
        .unwrap();
        let expected = Config {
            countdown_seconds: 5,
            fullscreen: false,
            print_command: vec!["lp".into(), "{file}".into()],
            ..Config::default()
        };
        assert_eq!(c, expected);
    }

    #[test]
    fn unknown_key_is_rejected() {
        let err = Config::from_toml_str("countdown = 5").unwrap_err();
        assert!(format!("{err:#}").contains("countdown"));
    }

    #[test]
    fn wrong_type_is_rejected() {
        assert!(Config::from_toml_str("countdown_seconds = \"3\"").is_err());
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        for (text, key) in [
            ("countdown_seconds = 0", "countdown_seconds"),
            ("countdown_seconds = 11", "countdown_seconds"),
            ("review_seconds = 0", "review_seconds"),
            ("review_seconds = 31", "review_seconds"),
            ("camera_width = 0", "camera_width"),
            ("camera_height = 0", "camera_height"),
            ("print_command = [\"\"]", "print_command"),
        ] {
            let err = Config::from_toml_str(text).unwrap_err();
            assert!(format!("{err:#}").contains(key), "{text}: {err:#}");
        }
    }

    #[test]
    fn example_file_documents_the_defaults() {
        let text = include_str!("../photobooth.example.toml");
        assert_eq!(Config::from_toml_str(text).unwrap(), Config::default());
    }

    #[test]
    fn durations() {
        let c = Config::default();
        assert_eq!(
            (c.countdown(), c.review()),
            (Duration::from_secs(3), Duration::from_secs(5))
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
    fn load_bad_file_warns_and_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("photobooth.toml");
        std::fs::write(&path, "countdown_seconds = 99").unwrap();
        let loaded = load(Some(&path));
        assert_eq!((loaded.config, loaded.path), (Config::default(), None));
        let warning = loaded.warning.unwrap();
        assert!(
            warning.contains("countdown_seconds") && warning.contains("photobooth.toml"),
            "{warning}"
        );
    }

    #[test]
    fn load_good_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("photobooth.toml");
        std::fs::write(&path, "review_seconds = 7").unwrap();
        let loaded = load(Some(&path));
        assert_eq!(loaded.config.review_seconds, 7);
        assert_eq!((loaded.path, loaded.warning), (Some(path), None));
    }
}
