//! Which key produces which character.
//!
//! `uinput` sends keycodes; the compositor turns them into characters. The app
//! does not decide anything about layouts: libxkbcommon compiles the very same
//! keymap the session already uses (it reads the environment the compositor
//! exports), and we only ask it where a character lives. Without this, typing
//! text would mean guessing a layout, which is exactly what an app must not do.

use std::collections::HashMap;
use std::ffi::{c_char, CString};

use xkbcommon_dl::{xkb_rule_names, XkbCommon};

use crate::core::input::KeyCode;

/// Which modifiers a key level needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Plain,
    Shift,
    AltGr,
    ShiftAltGr,
}

impl Level {
    pub fn modifiers(self) -> &'static [KeyCode] {
        match self {
            Level::Plain => &[],
            Level::Shift => &[KeyCode::KEY_LEFTSHIFT],
            Level::AltGr => &[KeyCode::KEY_RIGHTALT],
            Level::ShiftAltGr => &[KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_RIGHTALT],
        }
    }
}

pub struct Layout {
    chars: HashMap<char, (u16, Level)>,
    lib: &'static XkbCommon,
    context: *mut xkbcommon_dl::xkb_context,
    keymap: *mut xkbcommon_dl::xkb_keymap,
}

impl Drop for Layout {
    fn drop(&mut self) {
        unsafe {
            (self.lib.xkb_keymap_unref)(self.keymap);
            (self.lib.xkb_context_unref)(self.context);
        }
    }
}

impl Layout {
    /// The session's own keymap, as the desktop already configured it.
    pub fn detect() -> Option<Self> {
        Self::build(None, None)
    }

    /// Keycode and modifiers that produce `character`.
    pub fn lookup(&self, character: char) -> Option<(u16, Level)> {
        self.chars.get(&character).copied()
    }

    /// Only `detect()` and the tests build a map for explicit names.
    fn build(layout: Option<&str>, variant: Option<&str>) -> Option<Self> {
        let lib = xkbcommon_dl::xkbcommon_option()?;
        let layout = layout.map(CString::new).transpose().ok()?;
        let variant = variant.map(CString::new).transpose().ok()?;

        unsafe {
            let context =
                (lib.xkb_context_new)(xkbcommon_dl::xkb_context_flags::XKB_CONTEXT_NO_FLAGS);
            if context.is_null() {
                return None;
            }
            let names = xkb_rule_names {
                rules: std::ptr::null(),
                model: std::ptr::null(),
                layout: layout.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
                variant: variant.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
                options: std::ptr::null(),
            };
            let keymap = (lib.xkb_keymap_new_from_names)(
                context,
                &names,
                xkbcommon_dl::xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS,
            );
            if keymap.is_null() {
                (lib.xkb_context_unref)(context);
                return None;
            }

            let chars = build_map(lib, keymap);
            if chars.is_empty() {
                (lib.xkb_keymap_unref)(keymap);
                (lib.xkb_context_unref)(context);
                return None;
            }

            Some(Self {
                chars,
                lib,
                context,
                keymap,
            })
        }
    }
}

/// Scan every keycode and level of the first layout group. Duplicates keep the
/// first hit, which is the lowest level and therefore the plainest key.
unsafe fn build_map(
    lib: &XkbCommon,
    keymap: *mut xkbcommon_dl::xkb_keymap,
) -> HashMap<char, (u16, Level)> {
    let mut chars = HashMap::new();
    let min = (lib.xkb_keymap_min_keycode)(keymap);
    let max = (lib.xkb_keymap_max_keycode)(keymap);

    for keycode in min..=max {
        let levels = (lib.xkb_keymap_num_levels_for_key)(keymap, keycode, 0);
        for level in 0..levels.min(4) {
            let mut syms: *const u32 = std::ptr::null();
            let count =
                (lib.xkb_keymap_key_get_syms_by_level)(keymap, keycode, 0, level, &mut syms);
            for index in 0..count {
                let sym = *syms.add(index as usize);
                let mut buf = [0 as c_char; 16];
                let written = (lib.xkb_keysym_to_utf8)(sym, buf.as_mut_ptr(), buf.len());
                if written <= 1 {
                    // Dead keys and modifiers have no single-character output.
                    continue;
                }
                let text = std::str::from_utf8(std::slice::from_raw_parts(
                    buf.as_ptr() as *const u8,
                    written as usize - 1,
                ));
                let Ok(text) = text else { continue };
                let mut iter = text.chars();
                let (Some(character), None) = (iter.next(), iter.next()) else {
                    continue;
                };
                // XKB keycodes carry the historical +8 offset; evdev/uinput
                // want the raw linux keycode.
                chars
                    .entry(character)
                    .or_insert((keycode.saturating_sub(8) as u16, level_to_modifiers(level)));
            }
        }
    }

    chars
}

/// Standard xkb level order for four-level layouts.
fn level_to_modifiers(level: u32) -> Level {
    match level {
        1 => Level::Shift,
        2 => Level::AltGr,
        3 => Level::ShiftAltGr,
        _ => Level::Plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn us_layout_types_ascii_the_american_way() {
        let Some(layout) = Layout::build(Some("us"), None) else {
            eprintln!("libxkbcommon non disponibile: test saltato");
            return;
        };
        assert_eq!(layout.lookup('a'), Some((30, Level::Plain)), "KEY_A");
        assert_eq!(layout.lookup('A'), Some((30, Level::Shift)));
        assert_eq!(layout.lookup('1'), Some((2, Level::Plain)), "KEY_1");
        assert_eq!(layout.lookup('!'), Some((2, Level::Shift)));
        assert!(layout.lookup('à').is_none(), "not on a US layout");
    }

    #[test]
    fn italian_layout_has_its_own_accents() {
        let Some(layout) = Layout::build(Some("it"), None) else {
            eprintln!("libxkbcommon non disponibile: test saltato");
            return;
        };
        assert!(
            layout.lookup('à').is_some(),
            "à is a key on an Italian layout"
        );
        assert!(layout.lookup('è').is_some());
        // Letters keep their QWERTY positions.
        assert_eq!(layout.lookup('a'), Some((30, Level::Plain)));
    }

    #[test]
    fn unknown_layout_builds_nothing() {
        assert!(Layout::build(Some("questo-non-esiste"), None).is_none());
    }

    #[test]
    fn shift_and_altgr_use_the_right_modifiers() {
        assert_eq!(Level::Plain.modifiers(), &[]);
        assert_eq!(Level::Shift.modifiers(), &[KeyCode::KEY_LEFTSHIFT]);
        assert_eq!(Level::AltGr.modifiers(), &[KeyCode::KEY_RIGHTALT]);
        assert_eq!(
            Level::ShiftAltGr.modifiers(),
            &[KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_RIGHTALT]
        );
    }
}
