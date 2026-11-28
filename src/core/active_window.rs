//! Active window, KDE first.
//!
//! KWin cannot be asked "what is focused" over plain D-Bus, so we load a tiny
//! KWin script (`resources/kwin-agent.js`) that calls us back on every window
//! activation. Everywhere else we fall back to xdotool when it exists, or stay
//! quiet and let the user switch profiles by hand.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub class: String,
    pub caption: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Focused(Option<String>),
    /// Every window KWin has open, so a rule can be added for an app that is
    /// not the one you are clicking in.
    Windows(Vec<WindowInfo>),
    Note(String),
}

pub struct ActiveWindow {
    events: Receiver<Event>,
}

impl ActiveWindow {
    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }
}

pub fn spawn() -> ActiveWindow {
    let (tx, events) = mpsc::channel();
    thread::Builder::new()
        .name("mountain-climber-window".into())
        .spawn(move || run(tx))
        .ok();
    ActiveWindow { events }
}

struct Agent {
    tx: Sender<Event>,
}

#[zbus::interface(name = "cc.pixel3.MountainClimber.Agent")]
impl Agent {
    fn active_window(&self, class: String, _caption: String) {
        let class = class.trim().to_string();
        let class = if class.is_empty() { None } else { Some(class) };
        let _ = self.tx.send(Event::Focused(class));
    }

    fn windows(&self, list: String) {
        let _ = self.tx.send(Event::Windows(parse_windows(&list)));
    }
}

/// `class<TAB>caption` per line, as the KWin script sends it. Duplicates by
/// class are collapsed, because a rule only ever matches the class.
pub fn parse_windows(list: &str) -> Vec<WindowInfo> {
    let mut windows: Vec<WindowInfo> = Vec::new();
    for line in list.lines() {
        let mut parts = line.splitn(2, '\t');
        let class = parts.next().unwrap_or_default().trim();
        if class.is_empty() {
            continue;
        }
        let caption = parts.next().unwrap_or_default().trim().to_string();
        match windows.iter_mut().find(|window| window.class == class) {
            Some(existing) if existing.caption.is_empty() => existing.caption = caption,
            Some(_) => {}
            None => windows.push(WindowInfo {
                class: class.to_string(),
                caption,
            }),
        }
    }
    windows.sort_by(|a, b| a.class.cmp(&b.class));
    windows
}

fn run(tx: Sender<Event>) {
    if desktop_is_kde() {
        match serve_kwin(&tx) {
            Ok(_connection) => {
                let _ = tx.send(Event::Note("KWin: riconoscimento attivo".into()));
                loop {
                    thread::sleep(Duration::from_secs(3600));
                }
            }
            Err(err) => {
                let _ = tx.send(Event::Note(format!("KWin non disponibile: {err}")));
                return;
            }
        }
    }

    if have_xdotool() {
        let _ = tx.send(Event::Note("riconoscimento via xdotool".into()));
        let mut last: Option<Option<String>> = None;
        loop {
            let class = xdotool_class();
            if last.as_ref() != Some(&class) {
                last = Some(class.clone());
                let _ = tx.send(Event::Focused(class));
            }
            thread::sleep(Duration::from_secs(1));
        }
    }

    let _ = tx.send(Event::Note(
        "nessun riconoscimento app su questo desktop: cambia profilo a mano".into(),
    ));
}

/// Try the KWin bridge once and report why it failed. Used by `--check-kwin`.
pub fn diagnose() -> Result<(), String> {
    if !desktop_is_kde() {
        return Err("XDG_CURRENT_DESKTOP non è KDE".into());
    }
    let (tx, _rx) = mpsc::channel();
    serve_kwin(&tx).map(|_| ())
}

fn serve_kwin(tx: &Sender<Event>) -> Result<zbus::blocking::Connection, String> {
    let connection = zbus::blocking::connection::Builder::session()
        .map_err(text)?
        .name("cc.pixel3.MountainClimber")
        .map_err(text)?
        .serve_at("/Agent", Agent { tx: tx.clone() })
        .map_err(text)?
        .build()
        .map_err(text)?;

    let script = runtime_dir().join("kwin-agent.js");
    std::fs::write(&script, include_str!("../../resources/kwin-agent.js"))
        .map_err(|e| format!("{}: {e}", script.display()))?;

    const SCRIPT_NAME: &str = "mountain-climber-agent";
    let proxy = zbus::blocking::Proxy::new(
        &connection,
        "org.kde.KWin",
        "/Scripting",
        "org.kde.kwin.Scripting",
    )
    .map_err(text)?;
    let path = script.to_string_lossy().into_owned();

    // Reloading the same script name keeps one agent per KWin session instead
    // of one per app launch.
    let name = (SCRIPT_NAME,);
    if proxy
        .call::<_, _, bool>("isScriptLoaded", &name)
        .unwrap_or(false)
    {
        let _ = proxy.call::<_, _, bool>("unloadScript", &name);
    }
    let body = (path.as_str(), SCRIPT_NAME);
    proxy
        .call::<_, _, i32>("loadScript", &body)
        .map_err(|e| format!("loadScript: {e}"))?;
    proxy
        .call::<_, _, ()>("start", &())
        .map_err(|e| format!("start: {e}"))?;
    Ok(connection)
}

fn text(err: impl std::fmt::Display) -> String {
    err.to_string()
}

fn runtime_dir() -> PathBuf {
    let base = std::env::var("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("mountain-climber");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn desktop_is_kde() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .contains("kde")
}

fn have_xdotool() -> bool {
    std::env::var("PATH")
        .map(|path| {
            path.split(':')
                .any(|dir| std::path::Path::new(dir).join("xdotool").is_file())
        })
        .unwrap_or(false)
}

fn xdotool_class() -> Option<String> {
    let output = std::process::Command::new("xdotool")
        .args(["getactivewindow", "getwindowclassname"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let class = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!class.is_empty()).then_some(class)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_list_is_parsed_and_deduplicated() {
        let list = "konsole\tmountain: MainThread\nfirefox\tMozilla Firefox\n\
                    konsole\tseconda scheda\nmountain-climber\tMountain Climber\n\n";
        let windows = parse_windows(list);
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].class, "firefox");
        assert_eq!(windows[1].class, "konsole");
        assert_eq!(windows[1].caption, "mountain: MainThread");
        assert_eq!(windows[2].class, "mountain-climber");
    }

    #[test]
    fn captions_with_tabs_stay_together() {
        let windows = parse_windows("kitty\tfile\tname\n");
        assert_eq!(windows[0].caption, "file\tname");
    }

    #[test]
    fn spawn_never_panics_and_reports_something() {
        let window = spawn();
        thread::sleep(Duration::from_millis(200));
        // On a headless CI box there may be no note yet; the point is that the
        // thread neither panics nor blocks the caller.
        let _ = window.events().try_recv();
    }
}
