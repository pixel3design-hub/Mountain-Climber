//! Installed applications, read from the freedesktop .desktop files.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;

/// Shortcut flags that stand for a file, URL, device or icon: dropped from `Exec`.
const FIELD_CODES: &[char] = &[
    'f', 'F', 'u', 'U', 'd', 'D', 'n', 'N', 'i', 'c', 'k', 'v', 'm',
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub exec: String,
    pub icon: Option<String>,
}

impl InstalledApp {
    // ponytail: used by the app picker in the UI layer, which lands after this module
    #[allow(dead_code)]
    pub fn label(&self) -> String {
        if self.name.is_empty() || self.name == self.id {
            self.id.clone()
        } else {
            format!("{} ({})", self.name, self.id)
        }
    }
}

/// Every launchable application, sorted by display name.
pub fn installed() -> Vec<InstalledApp> {
    scan(&data_dirs())
}

pub fn find(id: &str) -> Option<InstalledApp> {
    installed().into_iter().find(|app| app.id == id)
}

/// Application directories in lookup order: the user one first, then the system ones.
fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    let user = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local/share"))
        });
    if let Some(dir) = user {
        dirs.push(dir.join("applications"));
    }

    let system = std::env::var_os("XDG_DATA_DIRS")
        .filter(|value| !value.is_empty())
        .map_or_else(
            || "/usr/local/share:/usr/share".to_string(),
            |value| value.to_string_lossy().into_owned(),
        );
    dirs.extend(
        system
            .split(':')
            .filter(|dir| !dir.is_empty())
            .map(|dir| PathBuf::from(dir).join("applications")),
    );

    dirs
}

fn scan(dirs: &[PathBuf]) -> Vec<InstalledApp> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();

    for path in desktop_files(dirs) {
        let Some(stem) = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
        else {
            continue;
        };
        if !seen.insert(stem.clone()) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some(app) = parse(&stem, &text) {
            apps.push(app);
        }
    }

    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    apps
}

/// Every `*.desktop` file of the given directories, directories in order.
fn desktop_files(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
            if path.extension() == Some(OsStr::new("desktop")) && path.is_file() {
                files.push(path);
            }
        }
    }
    files
}

#[derive(Default)]
struct Entry {
    kind: Option<String>,
    name: Option<String>,
    name_it: Option<String>,
    name_it_it: Option<String>,
    exec: Option<String>,
    icon: Option<String>,
    no_display: bool,
    hidden: bool,
}

/// Parses one desktop file, returning `None` when it is not a launchable application.
pub(crate) fn parse(id: &str, text: &str) -> Option<InstalledApp> {
    let entry = read_entry(text);

    if entry.kind.as_deref() != Some("Application") || entry.no_display || entry.hidden {
        return None;
    }
    let exec = strip_field_codes(entry.exec.as_deref()?);
    if exec.is_empty() {
        return None;
    }

    Some(InstalledApp {
        id: id.to_string(),
        name: preferred_name(&entry).unwrap_or_else(|| id.to_string()),
        exec,
        icon: entry.icon,
    })
}

/// Only the `[Desktop Entry]` group is relevant; later groups are actions or drops.
fn read_entry(text: &str) -> Entry {
    let mut entry = Entry::default();
    let mut in_group = false;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            if in_group {
                break;
            }
            in_group = line == "[Desktop Entry]";
            continue;
        }
        if !in_group {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Type" => entry.kind = Some(value.to_string()),
            "Name" => entry.name = non_empty(value),
            "Name[it]" => entry.name_it = non_empty(value),
            "Name[it_IT]" => entry.name_it_it = non_empty(value),
            "Exec" => entry.exec = non_empty(value),
            "Icon" => entry.icon = non_empty(value),
            "NoDisplay" => entry.no_display = is_true(value),
            "Hidden" => entry.hidden = is_true(value),
            _ => {}
        }
    }

    entry
}

fn preferred_name(entry: &Entry) -> Option<String> {
    entry
        .name_it_it
        .clone()
        .or_else(|| entry.name_it.clone())
        .or_else(|| entry.name.clone())
}

fn non_empty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn is_true(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case("true")
}

/// Removes the `%x` field codes, turns `%%` into `%` and collapses whitespace,
/// so that the result can be handed to `sh -c`.
fn strip_field_codes(exec: &str) -> String {
    let mut out = String::with_capacity(exec.len());
    let mut chars = exec.chars();

    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some(code) if FIELD_CODES.contains(&code) => {}
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }

    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const BASIC: &str = "\
[Desktop Entry]
Type=Application
Name=Konsole
Name[it]=Konsole
Name[it_IT]=Konsole
Exec=/usr/bin/konsole
Icon=utilities-terminal
Terminal=true
";

    fn fixture(dir: &Path, name: &str, text: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(name), text).unwrap();
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mountain-apps-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn parses_a_regular_entry() {
        let app = parse("org.kde.konsole", BASIC).unwrap();
        assert_eq!(app.id, "org.kde.konsole");
        assert_eq!(app.name, "Konsole");
        assert_eq!(app.exec, "/usr/bin/konsole");
        assert_eq!(app.icon.as_deref(), Some("utilities-terminal"));
        assert_eq!(app.label(), "Konsole (org.kde.konsole)");
    }

    #[test]
    fn prefers_localized_name() {
        let text = "\
[Desktop Entry]
Type=Application
Name=Files
Name[it]=File
Name[it_IT]=File locali
Exec=nautilus
";
        assert_eq!(
            parse("org.gnome.Nautilus", text).unwrap().name,
            "File locali"
        );

        let text = text.replace("Name[it_IT]=File locali\n", "");
        assert_eq!(parse("org.gnome.Nautilus", &text).unwrap().name, "File");

        let text = text.replace("Name[it]=File\n", "");
        assert_eq!(parse("org.gnome.Nautilus", &text).unwrap().name, "Files");
    }

    #[test]
    fn falls_back_to_the_stem_without_a_name() {
        for text in [
            "[Desktop Entry]\nType=Application\nExec=foo\n",
            "[Desktop Entry]\nType=Application\nName=\nExec=foo\n",
        ] {
            let app = parse("mystery", text).unwrap();
            assert_eq!(app.name, "mystery");
            assert_eq!(app.label(), "mystery");
        }
    }

    #[test]
    fn strips_exec_field_codes() {
        let cases = [
            ("firefox %u", "firefox"),
            ("firefox  %U   --new-window", "firefox --new-window"),
            ("gimp %f", "gimp"),
            ("echo 100%% done", "echo 100% done"),
            ("editor %F %d %D %n %N %i %c %k %v %m", "editor"),
            ("sh -c \"printf '%s' hi\"", "sh -c \"printf '%s' hi\""),
        ];
        for (raw, expected) in cases {
            assert_eq!(strip_field_codes(raw), expected, "input: {raw}");
        }
    }

    #[test]
    fn keeps_the_terminal_flag_out_of_exec() {
        let text = "[Desktop Entry]\nType=Application\nName=Top\nExec=htop\nTerminal=true\n";
        assert_eq!(parse("htop", text).unwrap().exec, "htop");
    }

    #[test]
    fn filters_non_launchable_entries() {
        let cases = [
            "[Desktop Entry]\nType=Application\nName=Hidden\nExec=foo\nHidden=true\n",
            "[Desktop Entry]\nType=Application\nName=Quiet\nExec=foo\nNoDisplay=true\n",
            "[Desktop Entry]\nType=Link\nName=Link\nExec=foo\nURL=https://example.com\n",
            "[Desktop Entry]\nName=NoType\nExec=foo\n",
            "[Desktop Entry]\nType=Application\nName=NoExec\n",
            "\0garbage without groups\n",
        ];
        for text in cases {
            assert!(parse("app", text).is_none(), "should be filtered: {text}");
        }
    }

    #[test]
    fn ignores_actions_and_comments() {
        let text = "\
# a comment
Name=Outside
[Desktop Entry]
Type=Application
Name=Gio
Exec=gio
[Desktop Action new]
Name=New window
Exec=gio --new
";
        let app = parse("gio", text).unwrap();
        assert_eq!(app.name, "Gio");
        assert_eq!(app.exec, "gio");
    }

    #[test]
    fn first_directory_wins_and_entries_are_sorted() {
        let first = temp_dir("first");
        let second = temp_dir("second");
        fixture(
            &first,
            "zeta.desktop",
            "[Desktop Entry]\nType=Application\nName=alpha\nExec=z\n",
        );
        fixture(
            &first,
            "dupe.desktop",
            "[Desktop Entry]\nType=Application\nName=From user\nExec=user\n",
        );
        fixture(
            &second,
            "dupe.desktop",
            "[Desktop Entry]\nType=Application\nName=From system\nExec=system\n",
        );
        fixture(
            &second,
            "Beta.desktop",
            "[Desktop Entry]\nType=Application\nName=beta\nExec=b\n",
        );
        fixture(
            &second,
            "skip.txt",
            "[Desktop Entry]\nType=Application\nName=txt\nExec=t\n",
        );

        let apps = scan(&[first.clone(), second.clone(), temp_dir("missing")]);
        let names: Vec<&str> = apps.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["alpha", "beta", "From user"]);
        assert_eq!(find_in(&apps, "dupe").exec, "user");

        let _ = fs::remove_dir_all(&first);
        let _ = fs::remove_dir_all(&second);
    }

    fn find_in(apps: &[InstalledApp], id: &str) -> InstalledApp {
        apps.iter().find(|app| app.id == id).cloned().unwrap()
    }

    #[test]
    fn missing_directories_are_harmless() {
        assert!(scan(&[PathBuf::from("/nonexistent/mountain/applications")]).is_empty());
    }
}
