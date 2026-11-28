//! Inject keys through /dev/uinput, the one way that works on Wayland and X11.
//! Needs the udev rule shipped in `resources/`.

pub mod layout;

use std::thread;
use std::time::Duration;

use evdev::uinput::VirtualDevice;
pub use evdev::KeyCode;
use evdev::{AttributeSet, EventType, InputEvent};

use crate::core::input::layout::Layout;

pub struct Injector {
    device: Option<VirtualDevice>,
    last_error: Option<String>,
    /// The session's keyboard layout; `None` falls back to the US table below.
    layout: Option<Layout>,
}

impl Injector {
    pub fn new() -> Self {
        let mut keys = AttributeSet::<KeyCode>::new();
        for (_, code, _) in KEY_TABLE {
            keys.insert(*code);
        }
        for (_, code, _) in TEXT_TABLE {
            keys.insert(*code);
        }
        // Every modifier we may press, including AltGr: uinput silently drops
        // key events for codes the device did not declare.
        for modifier in [
            KeyCode::KEY_LEFTSHIFT,
            KeyCode::KEY_RIGHTSHIFT,
            KeyCode::KEY_LEFTCTRL,
            KeyCode::KEY_RIGHTCTRL,
            KeyCode::KEY_LEFTALT,
            KeyCode::KEY_RIGHTALT,
            KeyCode::KEY_LEFTMETA,
        ] {
            keys.insert(modifier);
        }

        let built = VirtualDevice::builder()
            .and_then(|mut builder| {
                builder = builder.name("mountain-climber virtual keyboard");
                builder.with_keys(&keys)
            })
            .and_then(|builder| builder.build());

        let layout = Layout::detect();
        match built {
            Ok(device) => Self {
                device: Some(device),
                last_error: None,
                layout,
            },
            Err(err) => Self {
                device: None,
                last_error: Some(format!(
                    "tastiera virtuale non disponibile ({err}): serve la regola udev per /dev/uinput"
                )),
                layout,
            },
        }
    }

    pub fn available(&self) -> bool {
        self.device.is_some()
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Parse `ctrl+shift+t` and tap it.
    pub fn combo(&mut self, combo: &str, delay_ms: u64) -> Result<(), String> {
        let Some(device) = self.device.as_mut() else {
            return Err(self
                .last_error
                .clone()
                .unwrap_or_else(|| "tastiera virtuale non disponibile".into()));
        };
        let parts: Vec<&str> = combo
            .split('+')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        if parts.is_empty() {
            return Err("scorciatoia vuota".into());
        }
        let (last, modifiers) = parts.split_last().expect("non-empty");
        let mut codes = Vec::new();
        for modifier in modifiers {
            codes.push(lookup(modifier).ok_or_else(|| format!("tasto sconosciuto: {modifier}"))?);
        }
        let key = lookup(last).ok_or_else(|| format!("tasto sconosciuto: {last}"))?;

        let mut events = Vec::new();
        for code in &codes {
            events.push(key_event(*code, 1));
        }
        events.push(key_event(key, 1));
        events.push(key_event(key, 0));
        for code in codes.iter().rev() {
            events.push(key_event(*code, 0));
        }
        device.emit(&events).map_err(|e| e.to_string())?;
        if delay_ms > 0 {
            thread::sleep(Duration::from_millis(delay_ms));
        }
        Ok(())
    }

    /// Several combos, one after the other, repeated `repeat` times.
    pub fn sequence(&mut self, combos: &[String], delay_ms: u64, repeat: u8) -> Result<(), String> {
        for _ in 0..repeat.max(1) {
            for combo in combos {
                self.combo(combo, delay_ms)?;
            }
        }
        Ok(())
    }

    /// Type literal text using a US layout.
    pub fn type_text(&mut self, text: &str) -> Result<(), String> {
        let Some(device) = self.device.as_mut() else {
            return Err(self
                .last_error
                .clone()
                .unwrap_or_else(|| "tastiera virtuale non disponibile".into()));
        };

        for character in text.chars() {
            let (code, modifiers) = resolve(self.layout.as_ref(), character)
                .ok_or_else(|| format!("carattere non digitabile: {character:?}"))?;

            let mut events = Vec::new();
            for modifier in modifiers {
                events.push(key_event(*modifier, 1));
            }
            events.push(key_event(code, 1));
            events.push(key_event(code, 0));
            for modifier in modifiers.iter().rev() {
                events.push(key_event(*modifier, 0));
            }
            device.emit(&events).map_err(|e| e.to_string())?;
            thread::sleep(Duration::from_millis(6));
        }
        Ok(())
    }
}

impl Default for Injector {
    fn default() -> Self {
        Self::new()
    }
}

fn key_event(code: KeyCode, value: i32) -> InputEvent {
    InputEvent::new(EventType::KEY.0, code.0, value)
}

/// Names accepted in `keys = "..."`, plus the modifiers.
pub static KEY_TABLE: &[(&str, KeyCode, bool)] = &[
    ("ctrl", KeyCode::KEY_LEFTCTRL, false),
    ("control", KeyCode::KEY_LEFTCTRL, false),
    ("alt", KeyCode::KEY_LEFTALT, false),
    ("shift", KeyCode::KEY_LEFTSHIFT, false),
    ("meta", KeyCode::KEY_LEFTMETA, false),
    ("super", KeyCode::KEY_LEFTMETA, false),
    ("win", KeyCode::KEY_LEFTMETA, false),
    ("enter", KeyCode::KEY_ENTER, false),
    ("return", KeyCode::KEY_ENTER, false),
    ("tab", KeyCode::KEY_TAB, false),
    ("space", KeyCode::KEY_SPACE, false),
    ("esc", KeyCode::KEY_ESC, false),
    ("escape", KeyCode::KEY_ESC, false),
    ("backspace", KeyCode::KEY_BACKSPACE, false),
    ("delete", KeyCode::KEY_DELETE, false),
    ("insert", KeyCode::KEY_INSERT, false),
    ("home", KeyCode::KEY_HOME, false),
    ("end", KeyCode::KEY_END, false),
    ("pageup", KeyCode::KEY_PAGEUP, false),
    ("pagedown", KeyCode::KEY_PAGEDOWN, false),
    ("up", KeyCode::KEY_UP, false),
    ("down", KeyCode::KEY_DOWN, false),
    ("left", KeyCode::KEY_LEFT, false),
    ("right", KeyCode::KEY_RIGHT, false),
    ("menu", KeyCode::KEY_MENU, false),
    ("capslock", KeyCode::KEY_CAPSLOCK, false),
    ("print", KeyCode::KEY_SYSRQ, false),
    ("playpause", KeyCode::KEY_PLAYPAUSE, false),
    ("nextsong", KeyCode::KEY_NEXTSONG, false),
    ("previoussong", KeyCode::KEY_PREVIOUSSONG, false),
    ("stop", KeyCode::KEY_STOPCD, false),
    ("volumeup", KeyCode::KEY_VOLUMEUP, false),
    ("volumedown", KeyCode::KEY_VOLUMEDOWN, false),
    ("mute", KeyCode::KEY_MUTE, false),
    ("micmute", KeyCode::KEY_MICMUTE, false),
    ("brightnessup", KeyCode::KEY_BRIGHTNESSUP, false),
    ("brightnessdown", KeyCode::KEY_BRIGHTNESSDOWN, false),
    ("a", KeyCode::KEY_A, false),
    ("b", KeyCode::KEY_B, false),
    ("c", KeyCode::KEY_C, false),
    ("d", KeyCode::KEY_D, false),
    ("e", KeyCode::KEY_E, false),
    ("f", KeyCode::KEY_F, false),
    ("g", KeyCode::KEY_G, false),
    ("h", KeyCode::KEY_H, false),
    ("i", KeyCode::KEY_I, false),
    ("j", KeyCode::KEY_J, false),
    ("k", KeyCode::KEY_K, false),
    ("l", KeyCode::KEY_L, false),
    ("m", KeyCode::KEY_M, false),
    ("n", KeyCode::KEY_N, false),
    ("o", KeyCode::KEY_O, false),
    ("p", KeyCode::KEY_P, false),
    ("q", KeyCode::KEY_Q, false),
    ("r", KeyCode::KEY_R, false),
    ("s", KeyCode::KEY_S, false),
    ("t", KeyCode::KEY_T, false),
    ("u", KeyCode::KEY_U, false),
    ("v", KeyCode::KEY_V, false),
    ("w", KeyCode::KEY_W, false),
    ("x", KeyCode::KEY_X, false),
    ("y", KeyCode::KEY_Y, false),
    ("z", KeyCode::KEY_Z, false),
    ("0", KeyCode::KEY_0, false),
    ("1", KeyCode::KEY_1, false),
    ("2", KeyCode::KEY_2, false),
    ("3", KeyCode::KEY_3, false),
    ("4", KeyCode::KEY_4, false),
    ("5", KeyCode::KEY_5, false),
    ("6", KeyCode::KEY_6, false),
    ("7", KeyCode::KEY_7, false),
    ("8", KeyCode::KEY_8, false),
    ("9", KeyCode::KEY_9, false),
    ("minus", KeyCode::KEY_MINUS, false),
    ("equal", KeyCode::KEY_EQUAL, false),
    ("comma", KeyCode::KEY_COMMA, false),
    ("dot", KeyCode::KEY_DOT, false),
    ("slash", KeyCode::KEY_SLASH, false),
    ("semicolon", KeyCode::KEY_SEMICOLON, false),
    ("apostrophe", KeyCode::KEY_APOSTROPHE, false),
    ("grave", KeyCode::KEY_GRAVE, false),
    ("leftbrace", KeyCode::KEY_LEFTBRACE, false),
    ("rightbrace", KeyCode::KEY_RIGHTBRACE, false),
    ("backslash", KeyCode::KEY_BACKSLASH, false),
    ("f1", KeyCode::KEY_F1, false),
    ("f2", KeyCode::KEY_F2, false),
    ("f3", KeyCode::KEY_F3, false),
    ("f4", KeyCode::KEY_F4, false),
    ("f5", KeyCode::KEY_F5, false),
    ("f6", KeyCode::KEY_F6, false),
    ("f7", KeyCode::KEY_F7, false),
    ("f8", KeyCode::KEY_F8, false),
    ("f9", KeyCode::KEY_F9, false),
    ("f10", KeyCode::KEY_F10, false),
    ("f11", KeyCode::KEY_F11, false),
    ("f12", KeyCode::KEY_F12, false),
    ("f13", KeyCode::KEY_F13, false),
    ("f14", KeyCode::KEY_F14, false),
    ("f15", KeyCode::KEY_F15, false),
    ("f16", KeyCode::KEY_F16, false),
    ("f17", KeyCode::KEY_F17, false),
    ("f18", KeyCode::KEY_F18, false),
    ("f19", KeyCode::KEY_F19, false),
    ("f20", KeyCode::KEY_F20, false),
    ("f21", KeyCode::KEY_F21, false),
    ("f22", KeyCode::KEY_F22, false),
    ("f23", KeyCode::KEY_F23, false),
    ("f24", KeyCode::KEY_F24, false),
];

/// Printable ASCII on a US layout, used only if libxkbcommon is missing.
static TEXT_TABLE: &[(char, KeyCode, bool)] = &[
    (' ', KeyCode::KEY_SPACE, false),
    ('a', KeyCode::KEY_A, false),
    ('b', KeyCode::KEY_B, false),
    ('c', KeyCode::KEY_C, false),
    ('d', KeyCode::KEY_D, false),
    ('e', KeyCode::KEY_E, false),
    ('f', KeyCode::KEY_F, false),
    ('g', KeyCode::KEY_G, false),
    ('h', KeyCode::KEY_H, false),
    ('i', KeyCode::KEY_I, false),
    ('j', KeyCode::KEY_J, false),
    ('k', KeyCode::KEY_K, false),
    ('l', KeyCode::KEY_L, false),
    ('m', KeyCode::KEY_M, false),
    ('n', KeyCode::KEY_N, false),
    ('o', KeyCode::KEY_O, false),
    ('p', KeyCode::KEY_P, false),
    ('q', KeyCode::KEY_Q, false),
    ('r', KeyCode::KEY_R, false),
    ('s', KeyCode::KEY_S, false),
    ('t', KeyCode::KEY_T, false),
    ('u', KeyCode::KEY_U, false),
    ('v', KeyCode::KEY_V, false),
    ('w', KeyCode::KEY_W, false),
    ('x', KeyCode::KEY_X, false),
    ('y', KeyCode::KEY_Y, false),
    ('z', KeyCode::KEY_Z, false),
    ('A', KeyCode::KEY_A, true),
    ('B', KeyCode::KEY_B, true),
    ('C', KeyCode::KEY_C, true),
    ('D', KeyCode::KEY_D, true),
    ('E', KeyCode::KEY_E, true),
    ('F', KeyCode::KEY_F, true),
    ('G', KeyCode::KEY_G, true),
    ('H', KeyCode::KEY_H, true),
    ('I', KeyCode::KEY_I, true),
    ('J', KeyCode::KEY_J, true),
    ('K', KeyCode::KEY_K, true),
    ('L', KeyCode::KEY_L, true),
    ('M', KeyCode::KEY_M, true),
    ('N', KeyCode::KEY_N, true),
    ('O', KeyCode::KEY_O, true),
    ('P', KeyCode::KEY_P, true),
    ('Q', KeyCode::KEY_Q, true),
    ('R', KeyCode::KEY_R, true),
    ('S', KeyCode::KEY_S, true),
    ('T', KeyCode::KEY_T, true),
    ('U', KeyCode::KEY_U, true),
    ('V', KeyCode::KEY_V, true),
    ('W', KeyCode::KEY_W, true),
    ('X', KeyCode::KEY_X, true),
    ('Y', KeyCode::KEY_Y, true),
    ('Z', KeyCode::KEY_Z, true),
    ('0', KeyCode::KEY_0, false),
    ('1', KeyCode::KEY_1, false),
    ('2', KeyCode::KEY_2, false),
    ('3', KeyCode::KEY_3, false),
    ('4', KeyCode::KEY_4, false),
    ('5', KeyCode::KEY_5, false),
    ('6', KeyCode::KEY_6, false),
    ('7', KeyCode::KEY_7, false),
    ('8', KeyCode::KEY_8, false),
    ('9', KeyCode::KEY_9, false),
    (')', KeyCode::KEY_0, true),
    ('!', KeyCode::KEY_1, true),
    ('@', KeyCode::KEY_2, true),
    ('#', KeyCode::KEY_3, true),
    ('$', KeyCode::KEY_4, true),
    ('%', KeyCode::KEY_5, true),
    ('^', KeyCode::KEY_6, true),
    ('&', KeyCode::KEY_7, true),
    ('*', KeyCode::KEY_8, true),
    ('(', KeyCode::KEY_9, true),
    ('-', KeyCode::KEY_MINUS, false),
    ('_', KeyCode::KEY_MINUS, true),
    ('=', KeyCode::KEY_EQUAL, false),
    ('+', KeyCode::KEY_EQUAL, true),
    ('[', KeyCode::KEY_LEFTBRACE, false),
    ('{', KeyCode::KEY_LEFTBRACE, true),
    (']', KeyCode::KEY_RIGHTBRACE, false),
    ('}', KeyCode::KEY_RIGHTBRACE, true),
    ('\\', KeyCode::KEY_BACKSLASH, false),
    ('|', KeyCode::KEY_BACKSLASH, true),
    (';', KeyCode::KEY_SEMICOLON, false),
    (':', KeyCode::KEY_SEMICOLON, true),
    ('\'', KeyCode::KEY_APOSTROPHE, false),
    ('"', KeyCode::KEY_APOSTROPHE, true),
    ('`', KeyCode::KEY_GRAVE, false),
    ('~', KeyCode::KEY_GRAVE, true),
    (',', KeyCode::KEY_COMMA, false),
    ('<', KeyCode::KEY_COMMA, true),
    ('.', KeyCode::KEY_DOT, false),
    ('>', KeyCode::KEY_DOT, true),
    ('/', KeyCode::KEY_SLASH, false),
    ('?', KeyCode::KEY_SLASH, true),
    ('\n', KeyCode::KEY_ENTER, false),
    ('\t', KeyCode::KEY_TAB, false),
];

pub fn lookup(name: &str) -> Option<KeyCode> {
    let lowered = name.trim().to_ascii_lowercase();
    KEY_TABLE
        .iter()
        .find(|(candidate, _, _)| *candidate == lowered)
        .map(|(_, code, _)| *code)
}

/// Keycode and modifiers for a character: the layout decides, with the US table
/// as the fallback when libxkbcommon is not available.
fn resolve(layout: Option<&Layout>, character: char) -> Option<(KeyCode, &'static [KeyCode])> {
    match layout {
        Some(layout) => layout
            .lookup(character)
            .map(|(code, level)| (KeyCode::new(code), level.modifiers())),
        None => lookup_char(character).map(|(code, shift)| {
            let modifiers = if shift {
                crate::core::input::layout::Level::Shift.modifiers()
            } else {
                crate::core::input::layout::Level::Plain.modifiers()
            };
            (code, modifiers)
        }),
    }
}

fn lookup_char(character: char) -> Option<(KeyCode, bool)> {
    TEXT_TABLE
        .iter()
        .find(|(candidate, _, _)| *candidate == character)
        .map(|(_, code, shift)| (*code, *shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combos() {
        assert_eq!(lookup("ctrl"), Some(KeyCode::KEY_LEFTCTRL));
        assert_eq!(lookup("KEY_F13"), None, "names are not evdev codes");
        assert_eq!(lookup("f13"), Some(KeyCode::KEY_F13));
        assert_eq!(lookup("VolumeUp"), Some(KeyCode::KEY_VOLUMEUP));
        assert_eq!(lookup("nope"), None);
    }

    #[test]
    fn text_covers_ascii() {
        for character in 32u8..127 {
            let character = character as char;
            assert!(
                lookup_char(character).is_some(),
                "missing mapping for {character:?}"
            );
        }
        assert_eq!(lookup_char('A'), Some((KeyCode::KEY_A, true)));
        assert_eq!(lookup_char('a'), Some((KeyCode::KEY_A, false)));
        assert!(lookup_char('è').is_none());
    }

    #[test]
    fn every_named_key_is_unique() {
        let mut seen = std::collections::HashSet::new();
        for (name, _, _) in KEY_TABLE {
            assert!(seen.insert(*name), "duplicate name {name}");
        }
    }
}
