//! Command-line flags.

use std::path::PathBuf;

use clap::Parser;

#[derive(Debug, Parser)]
#[command(
    name = "photobooth",
    version,
    about = "Extra simple photobooth: plug in a webcam, press a button, get your photos and a print."
)]
pub struct Args {
    /// Config file to use (default: photobooth.toml in the current folder, if it exists)
    #[arg(long, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Use an animated test image instead of a webcam
    #[arg(long)]
    pub test_pattern: bool,

    /// Print the cameras this computer can see, then exit
    #[arg(long)]
    pub list_cameras: bool,

    /// Run in a window instead of fullscreen
    #[arg(long)]
    pub windowed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_definition_is_valid() {
        Args::command().debug_assert();
    }

    #[test]
    fn no_flags_means_defaults() {
        let args = Args::try_parse_from(["photobooth"]).unwrap();
        assert_eq!(args.config, None);
        assert!(!args.test_pattern && !args.list_cameras && !args.windowed);
    }

    #[test]
    fn all_flags_parse() {
        let args = Args::try_parse_from([
            "photobooth",
            "--config",
            "party.toml",
            "--test-pattern",
            "--list-cameras",
            "--windowed",
        ])
        .unwrap();
        assert_eq!(args.config, Some(PathBuf::from("party.toml")));
        assert!(args.test_pattern && args.list_cameras && args.windowed);
    }
}
