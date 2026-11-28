//! The desktop's own file picker, so the app never invents a file browser.
//!
//! Two subprocesses are supported: `kdialog` (the KDE native dialog, present on
//! every Plasma install) and `zenity` (GTK). No new dependencies, no toolkit
//! linkage: if neither binary exists the caller gets an error and shows its own
//! message.
//!
//! [`open_file`] is **blocking**: it spawns the dialog and waits for it. Call it
//! from a worker thread, never from the GUI thread.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Audio,
    /// Not wired to an action yet.
    #[allow(dead_code)]
    Any,
}

/// Which picker to drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    KDialog,
    Zenity,
}

const TITLE: &str = "Mountain Climber";

impl Tool {
    /// Tried in this order: the KDE native dialog first on Plasma.
    const ALL: [Tool; 2] = [Tool::KDialog, Tool::Zenity];

    fn binary(self) -> &'static str {
        match self {
            Tool::KDialog => "kdialog",
            Tool::Zenity => "zenity",
        }
    }
}

/// Glob list for the dialog filter, `None` for "show everything".
fn filter(kind: Kind) -> Option<(&'static str, &'static str)> {
    match kind {
        Kind::Image => Some(("Immagini", "*.png *.jpg *.jpeg *.gif *.webp")),
        Kind::Audio => Some(("Audio", "*.wav *.oga *.ogg *.opus *.mp3 *.flac *.m4a")),
        Kind::Any => None,
    }
}

/// Arguments for `tool`, without the binary name.
fn args(tool: Tool, kind: Kind, start_dir: &Path) -> Vec<String> {
    let dir = without_trailing_separator(start_dir);
    match tool {
        Tool::KDialog => {
            let mut args = vec![
                "--title".to_string(),
                TITLE.to_string(),
                "--getopenfilename".to_string(),
                dir,
            ];
            if let Some((_, globs)) = filter(kind) {
                args.push(globs.to_string());
            }
            args
        }
        Tool::Zenity => {
            let mut args = vec!["--file-selection".to_string(), format!("--title={TITLE}")];
            if let Some((label, globs)) = filter(kind) {
                args.push(format!("--file-filter={label} | {globs}"));
            }
            // Root already ends with a separator: no second slash.
            let sep = if dir.ends_with('/') { "" } else { "/" };
            args.push(format!("--filename={dir}{sep}"));
            args
        }
    }
}

fn without_trailing_separator(dir: &Path) -> String {
    let text = dir.to_string_lossy().into_owned();
    if text.len() > 1 {
        text.trim_end_matches('/').to_string()
    } else {
        text
    }
}

/// Where the dialog opens: the caller's hint, then `$HOME`, then `/`.
fn start_dir(hint: Option<&Path>) -> PathBuf {
    hint.map(Path::to_path_buf)
        .or_else(|| env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Interprets one dialog run. Exit code 1 is a cancel for both tools.
fn parse_output(status_ok: bool, stdout: &str) -> Result<Option<PathBuf>, String> {
    if !status_ok {
        return Ok(None);
    }
    let path = stdout.trim();
    if path.is_empty() {
        return Ok(None);
    }
    Ok(Some(PathBuf::from(path)))
}

/// `Ok(None)` means the user cancelled. Blocking: use a worker thread.
pub fn open_file(kind: Kind, start_dir_hint: Option<&Path>) -> Result<Option<PathBuf>, String> {
    let dir = start_dir(start_dir_hint);
    let mut failure = String::from("nessun dialogo disponibile");

    for tool in Tool::ALL {
        if !on_path(tool.binary()) {
            continue;
        }
        let output = match Command::new(tool.binary())
            .args(args(tool, kind, &dir))
            .output()
        {
            Ok(output) => output,
            Err(err) => {
                failure = format!("{} non avviato: {err}", tool.binary());
                continue;
            }
        };
        let code = output.status.code();
        if code == Some(0) || code == Some(1) {
            let text = String::from_utf8_lossy(&output.stdout);
            return parse_output(code == Some(0), &text);
        }
        failure = format!("{} terminato con stato {:?}", tool.binary(), output.status);
    }

    Err(failure)
}

/// Whether `kdialog` or `zenity` is on `PATH`.
#[allow(dead_code)] // the UI shows "no picker" only once it asks
pub fn available() -> bool {
    Tool::ALL.iter().any(|tool| on_path(tool.binary()))
}

/// PATH lookup done in-process, so no `which` subprocess per call.
fn on_path(binary: &str) -> bool {
    let Some(path) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path).any(|dir| {
        let candidate = dir.join(binary);
        candidate.is_file()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        PathBuf::from("/home/utente")
    }

    #[test]
    fn kdialog_image_gets_title_dir_and_globs() {
        assert_eq!(
            args(Tool::KDialog, Kind::Image, &dir()),
            vec![
                "--title",
                "Mountain Climber",
                "--getopenfilename",
                "/home/utente",
                "*.png *.jpg *.jpeg *.gif *.webp",
            ]
        );
    }

    #[test]
    fn kdialog_audio_filter() {
        assert_eq!(
            args(Tool::KDialog, Kind::Audio, &dir()).last().unwrap(),
            "*.wav *.oga *.ogg *.opus *.mp3 *.flac *.m4a"
        );
    }

    #[test]
    fn kdialog_any_has_no_filter_argument() {
        assert_eq!(
            args(Tool::KDialog, Kind::Any, &dir()),
            vec![
                "--title",
                "Mountain Climber",
                "--getopenfilename",
                "/home/utente",
            ]
        );
    }

    #[test]
    fn zenity_image_gets_filter_and_trailing_slash() {
        assert_eq!(
            args(Tool::Zenity, Kind::Image, &dir()),
            vec![
                "--file-selection",
                "--title=Mountain Climber",
                "--file-filter=Immagini | *.png *.jpg *.jpeg *.gif *.webp",
                "--filename=/home/utente/",
            ]
        );
    }

    #[test]
    fn zenity_any_has_no_filter_and_root_keeps_one_slash() {
        let root = PathBuf::from("/");
        assert_eq!(
            args(Tool::Zenity, Kind::Any, &root),
            vec![
                "--file-selection",
                "--title=Mountain Climber",
                "--filename=/",
            ]
        );
    }

    #[test]
    fn empty_stdout_is_a_cancel() {
        assert_eq!(parse_output(true, "\n"), Ok(None));
        assert_eq!(parse_output(true, ""), Ok(None));
    }

    #[test]
    fn exit_code_one_is_a_cancel() {
        assert_eq!(parse_output(false, ""), Ok(None));
        assert_eq!(parse_output(false, "/tmp/x.png\n"), Ok(None));
    }

    #[test]
    fn picked_path_loses_the_newline() {
        assert_eq!(
            parse_output(true, "/tmp/una foto.png\n"),
            Ok(Some(PathBuf::from("/tmp/una foto.png")))
        );
    }

    #[test]
    fn available_never_panics() {
        // Only reads the environment: must answer, never panic.
        let both = [Tool::KDialog, Tool::Zenity]
            .iter()
            .any(|tool| on_path(tool.binary()));
        assert_eq!(available(), both);
    }

    #[test]
    fn start_dir_prefers_the_hint() {
        assert_eq!(start_dir(Some(&dir())), dir());
    }

    #[test]
    fn trailing_separator_is_dropped() {
        assert_eq!(without_trailing_separator(&dir()), "/home/utente");
        assert_eq!(
            without_trailing_separator(Path::new("/home/utente/")),
            "/home/utente"
        );
        assert_eq!(without_trailing_separator(Path::new("/")), "/");
    }
}
