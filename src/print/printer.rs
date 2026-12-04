//! Sending a print to the printer with the owner's print command.

use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, bail};

/// The program and arguments that print `file`: every `{file}` in the
/// arguments becomes the file's path, or the path is added at the end when
/// no argument mentions `{file}`. `None` when no print command is set.
pub fn print_command_args(command: &[String], file: &Path) -> Option<(String, Vec<String>)> {
    let (program, args) = command.split_first()?;
    let path = file.display().to_string();
    let mut args: Vec<String> = args
        .iter()
        .map(|arg| arg.replace("{file}", &path))
        .collect();
    if !command[1..].iter().any(|arg| arg.contains("{file}")) {
        args.push(path);
    }
    Some((program.clone(), args))
}

/// Runs the print command for `file` and waits for it to finish. Does
/// nothing when no print command is set.
pub fn send_to_printer(command: &[String], file: &Path) -> anyhow::Result<()> {
    let Some((program, args)) = print_command_args(command, file) else {
        return Ok(());
    };
    let status = Command::new(&program)
        .args(&args)
        .stdin(Stdio::null())
        .status()
        .with_context(|| format!("Could not run the print command \"{program}\""))?;
    if !status.success() {
        bail!("The print command \"{program}\" failed ({status})");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_command_means_no_printing() {
        let file = Path::new("/x/p.jpg");
        assert_eq!(print_command_args(&[], file), None);
    }

    #[test]
    fn placeholder_is_replaced_everywhere() {
        let file = Path::new("/x/p.jpg");
        let cmd = ["lp", "-t", "{file}", "--file={file}"].map(String::from);
        assert_eq!(
            print_command_args(&cmd, file),
            Some((
                "lp".into(),
                vec!["-t".into(), "/x/p.jpg".into(), "--file=/x/p.jpg".into()]
            ))
        );
    }

    #[test]
    fn path_is_appended_without_placeholder() {
        let file = Path::new("/x/p.jpg");
        assert_eq!(
            print_command_args(&["lp".to_string()], file),
            Some(("lp".into(), vec!["/x/p.jpg".into()]))
        );
    }

    #[test]
    fn missing_program_is_reported_by_name() {
        let file = Path::new("/x/p.jpg");
        let err = send_to_printer(&["no-such-printer-command-xyz".to_string()], file).unwrap_err();
        assert!(format!("{err:#}").contains("no-such-printer-command-xyz"));
    }

    #[cfg(unix)]
    #[test]
    fn exit_status_is_checked() {
        let file = Path::new("/x/p.jpg");
        assert!(send_to_printer(&["true".to_string()], file).is_ok());
        assert!(
            format!(
                "{:#}",
                send_to_printer(&["false".to_string()], file).unwrap_err()
            )
            .contains("false")
        );
    }
}
