//! The config file: one TOML with general settings, profiles and app rules.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::action::Action;

pub const NUM_KEYS: u8 = 12;

pub fn config_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("mountain-climber");
    // The app used to be called Mountain Pad. Anyone who ran that version keeps
    // their scenes and icons.
    migrate_from(&base.join("mountain-pad"), &dir);
    dir
}

fn migrate_from(old: &std::path::Path, new: &std::path::Path) {
    if new.exists() || !old.is_dir() {
        return;
    }
    let _ = copy_tree(old, new);
}

fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)?.flatten() {
        let source = entry.path();
        let target = to.join(entry.file_name());
        if source.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn icons_dir() -> PathBuf {
    config_dir().join("icons")
}

pub fn expand_home(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest).to_string_lossy().into_owned();
        }
    }
    path.to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct General {
    pub active_profile: String,
    pub brightness: u8,
    pub auto_profile: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            active_profile: "desktop".into(),
            brightness: 75,
            auto_profile: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyBinding {
    pub index: u8,
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default)]
    pub action: Action,
}

impl KeyBinding {
    pub fn empty(index: u8) -> Self {
        Self {
            index,
            label: format!("M{}", index + 1),
            icon: None,
            action: Action::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default, rename = "key")]
    pub keys: Vec<KeyBinding>,
}

impl Profile {
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            keys: (0..NUM_KEYS).map(KeyBinding::empty).collect(),
        }
    }

    pub fn binding(&self, index: u8) -> Option<&KeyBinding> {
        self.keys.iter().find(|key| key.index == index)
    }

    pub fn binding_mut(&mut self, index: u8) -> &mut KeyBinding {
        if !self.keys.iter().any(|key| key.index == index) {
            self.keys.push(KeyBinding::empty(index));
        }
        self.keys
            .iter_mut()
            .find(|key| key.index == index)
            .expect("just inserted")
    }

    pub fn keys_in_order(&self) -> Vec<&KeyBinding> {
        (0..NUM_KEYS)
            .filter_map(|index| self.binding(index))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRule {
    pub class: String,
    pub profile: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub general: General,
    #[serde(default, rename = "profile", skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    // Empty lists must not be written as `app_rule = []`: that makes
    // `[[app_rule]]` below it a duplicate key, and hand-editing the file is a
    // documented thing to do.
    #[serde(default, rename = "app_rule", skip_serializing_if = "Vec::is_empty")]
    pub app_rules: Vec<AppRule>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: General::default(),
            profiles: vec![Profile::new("desktop", "Desktop")],
            app_rules: Vec::new(),
        }
    }
}

impl Config {
    /// Never fails: a broken file is kept as `config.toml.bak` and replaced by
    /// defaults, and the reason travels back for the UI to show.
    pub fn load() -> (Self, Option<String>) {
        let path = config_path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return (Self::default(), None);
        };
        match toml::from_str::<Self>(&text) {
            Ok(mut config) => {
                config.normalize();
                (config, None)
            }
            Err(err) => {
                let backup = path.with_extension("toml.bak");
                let _ = std::fs::copy(&path, &backup);
                (
                    Self::default(),
                    Some(format!(
                        "config.toml non leggibile ({err}); salvato in {}",
                        backup.display()
                    )),
                )
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = config_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = config_path();
        let tmp = path.with_extension("toml.tmp");
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    pub fn profile_mut(&mut self, id: &str) -> Option<&mut Profile> {
        self.profiles.iter_mut().find(|profile| profile.id == id)
    }

    /// The active profile, or the first one: there is always one.
    pub fn active(&self) -> &Profile {
        let id = &self.general.active_profile;
        self.profile(id).unwrap_or_else(|| &self.profiles[0])
    }

    pub fn active_mut(&mut self) -> &mut Profile {
        let id = self.general.active_profile.clone();
        if self.profile(&id).is_none() {
            self.normalize();
        }
        let id = self.general.active_profile.clone();
        match self.profiles.iter().position(|profile| profile.id == id) {
            Some(position) => &mut self.profiles[position],
            None => &mut self.profiles[0],
        }
    }

    pub fn active_binding(&self, index: u8) -> Option<&KeyBinding> {
        self.active().binding(index)
    }

    pub fn set_action(&mut self, profile: &str, index: u8, action: Action) {
        if let Some(profile) = self.profile_mut(profile) {
            profile.binding_mut(index).action = action;
        }
    }

    pub fn profile_for_app(&self, class: &str) -> Option<&str> {
        let class = class.to_ascii_lowercase();
        // KDE app ids are reverse-DNS: `org.kde.konsole` is "konsole" to
        // everybody typing a rule by hand, so both forms match.
        let short = class.rsplit('.').next().unwrap_or(&class).to_string();
        self.app_rules
            .iter()
            .find(|rule| {
                let pattern = rule.class.to_ascii_lowercase();
                glob_match(&pattern, &class) || glob_match(&pattern, &short)
            })
            .map(|rule| rule.profile.as_str())
    }

    pub fn unique_id(&self, base: &str) -> String {
        let base = slug(base);
        if self.profile(&base).is_none() {
            return base;
        }
        for suffix in 2.. {
            let candidate = format!("{base}-{suffix}");
            if self.profile(&candidate).is_none() {
                return candidate;
            }
        }
        unreachable!()
    }

    /// Fill in anything the file left out, so the rest of the app can assume
    /// twelve keys per profile and a valid active id.
    pub fn normalize(&mut self) {
        if self.profiles.is_empty() {
            self.profiles.push(Profile::new("desktop", "Desktop"));
        }

        let mut seen = std::collections::HashSet::new();
        for profile in &mut self.profiles {
            profile.id = slug(&profile.id);
            if profile.id.is_empty() {
                profile.id = "profile".into();
            }
            let mut unique = profile.id.clone();
            let mut suffix = 2;
            while !seen.insert(unique.clone()) {
                unique = format!("{}-{suffix}", profile.id);
                suffix += 1;
            }
            profile.id = unique;
            if profile.name.trim().is_empty() {
                profile.name = profile.id.clone();
            }

            profile.keys.retain(|key| key.index < NUM_KEYS);
            for index in 0..NUM_KEYS {
                profile.binding_mut(index);
            }
            profile.keys.sort_by_key(|key| key.index);
            let mut kept = std::collections::HashSet::new();
            profile.keys.retain(|key| kept.insert(key.index));
        }

        let ids: Vec<String> = self.profiles.iter().map(|p| p.id.clone()).collect();
        if !ids.contains(&self.general.active_profile) {
            self.general.active_profile = ids[0].clone();
        }
        self.general.brightness = self.general.brightness.min(100);
        self.app_rules
            .retain(|rule| ids.contains(&rule.profile) && !rule.class.trim().is_empty());
    }
}

/// Glob with `*` only; enough for `jetbrains-*` style rules.
pub fn glob_match(pattern: &str, value: &str) -> bool {
    if !pattern.contains('*') {
        return pattern == value;
    }
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut rest = value;
    for (position, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        match rest.find(part) {
            Some(at) if position == 0 => {
                if at != 0 {
                    return false;
                }
                rest = &rest[at + part.len()..];
            }
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    match parts.last() {
        Some(last) if !last.is_empty() && !pattern.ends_with('*') => value.ends_with(last),
        _ => true,
    }
}

pub fn slug(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

/// Icon file names available in the icon library, sorted.
/// Entries inside a scene folder come back as `scene-name/file.png`.
pub fn icon_library() -> Vec<String> {
    let mut names = scan_icons(&icons_dir(), "");
    if let Ok(entries) = std::fs::read_dir(icons_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(folder) = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
            else {
                continue;
            };
            names.extend(scan_icons(&path, &format!("{folder}/")));
        }
    }
    names.sort();
    names
}

fn scan_icons(dir: &std::path::Path, prefix: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let extension = path.extension()?.to_str()?.to_ascii_lowercase();
            if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
                return None;
            }
            let name = path.file_name()?.to_string_lossy();
            Some(format!("{prefix}{name}"))
        })
        .collect()
}

/// Where imported icons land: the scene folder when one is selected, so every
/// profile can carry its own set.
pub fn import_icons(paths: &[PathBuf], scene: Option<&str>) -> Result<usize, String> {
    let dir = match scene {
        Some(scene) => icons_dir().join(slug(scene)),
        None => icons_dir(),
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut copied = 0;
    for path in paths {
        let Some(name) = path.file_name() else {
            continue;
        };
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
            continue;
        }
        if std::fs::copy(path, dir.join(name)).is_ok() {
            copied += 1;
        }
    }
    Ok(copied)
}

/// The library name of a path that already lives inside the icon library,
/// e.g. `icons/firefox.png` -> `firefox.png`, `icons/dev/x.png` -> `dev/x.png`.
pub fn icon_name_for(path: &std::path::Path) -> Option<String> {
    let root = icons_dir();
    let relative = path.strip_prefix(&root).ok()?;
    let mut parts = relative.components();
    let first = parts.next()?;
    let name = match parts.next() {
        Some(second) => format!(
            "{}/{}",
            first.as_os_str().to_string_lossy(),
            second.as_os_str().to_string_lossy()
        ),
        None => first.as_os_str().to_string_lossy().into_owned(),
    };
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_has_twelve_keys_and_a_valid_active_profile() {
        let config = Config::default();
        assert_eq!(config.profiles.len(), 1);
        assert_eq!(config.active().keys_in_order().len(), 12);
        assert_eq!(config.general.active_profile, "desktop");
    }

    #[test]
    fn toml_roundtrip_matches_the_documented_shape() {
        let mut config = Config::default();
        config.set_action(
            "desktop",
            3,
            Action::Command {
                run: "konsole".into(),
            },
        );
        config.app_rules.push(AppRule {
            class: "kitty".into(),
            profile: "desktop".into(),
        });
        let text = toml::to_string_pretty(&config).unwrap();
        assert!(text.contains("[[profile]]"), "{text}");
        assert!(text.contains("[[profile.key]]"), "{text}");
        assert!(text.contains("[[app_rule]]"), "{text}");
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(config, back);
    }

    #[test]
    fn normalize_repairs_a_broken_file() {
        let mut config = Config {
            general: General {
                active_profile: "missing".into(),
                brightness: 250,
                auto_profile: true,
            },
            profiles: vec![Profile {
                id: "Bad Id!".into(),
                name: String::new(),
                keys: vec![
                    KeyBinding::empty(20),
                    KeyBinding::empty(2),
                    KeyBinding::empty(2),
                ],
            }],
            app_rules: vec![AppRule {
                class: "x".into(),
                profile: "nope".into(),
            }],
        };
        config.normalize();
        assert_eq!(config.general.active_profile, "bad-id");
        assert_eq!(config.general.brightness, 100);
        assert_eq!(config.profiles[0].keys.len(), 12);
        assert!(config.app_rules.is_empty());
    }

    #[test]
    fn app_rules_match_exactly_and_with_globs() {
        let mut config = Config::default();
        config.app_rules.push(AppRule {
            class: "kitty".into(),
            profile: "desktop".into(),
        });
        config.app_rules.push(AppRule {
            class: "jetbrains-*".into(),
            profile: "desktop".into(),
        });
        assert_eq!(config.profile_for_app("Kitty"), Some("desktop"));
        assert_eq!(config.profile_for_app("jetbrains-idea"), Some("desktop"));
        assert_eq!(config.profile_for_app("firefox"), None);
        // Reverse-DNS ids match on their last segment too.
        assert_eq!(config.profile_for_app("org.kde.kitty"), Some("desktop"));
    }

    #[test]
    fn glob_matching() {
        assert!(glob_match("kitty", "kitty"));
        assert!(!glob_match("kitty", "kitty-2"));
        assert!(glob_match("jetbrains-*", "jetbrains-idea"));
        assert!(glob_match("*idea*", "jetbrains-idea-ce"));
        assert!(glob_match("*", "anything"));
        assert!(!glob_match("*idea", "idea-ce"));
    }

    #[test]
    fn scene_folders_are_listed_with_their_prefix() {
        let root = std::env::temp_dir().join(format!("mpad-icons-{}", std::process::id()));
        let scene = root.join("dev");
        std::fs::create_dir_all(&scene).unwrap();
        std::fs::write(root.join("shared.png"), b"x").unwrap();
        std::fs::write(scene.join("editor.gif"), b"x").unwrap();
        std::fs::write(scene.join("notes.txt"), b"x").unwrap();

        let mut names = scan_icons(&root, "");
        names.extend(scan_icons(&scene, "dev/"));
        names.sort();

        assert_eq!(
            names,
            vec!["dev/editor.gif".to_string(), "shared.png".to_string()]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_path_inside_the_library_keeps_its_scene() {
        let root = icons_dir();
        assert_eq!(
            icon_name_for(&root.join("dev").join("editor.png")).as_deref(),
            Some("dev/editor.png")
        );
        assert_eq!(
            icon_name_for(&root.join("shared.png")).as_deref(),
            Some("shared.png")
        );
        assert_eq!(
            icon_name_for(std::path::Path::new("/tmp/elsewhere.png")),
            None
        );
    }

    #[test]
    fn slug_is_safe() {
        assert_eq!(slug("Bad Id!"), "bad-id");
        assert_eq!(slug("  "), "");
    }

    #[test]
    fn unique_ids_get_suffixes() {
        let config = Config::default();
        assert_eq!(config.unique_id("dev"), "dev");
        assert_eq!(config.unique_id("desktop"), "desktop-2");
    }
}
