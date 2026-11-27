//! Find the DisplayPad's hidraw nodes using sysfs only, no HID library.

use std::path::PathBuf;

use crate::core::device::protocol::{IF_CMD, IF_KBD};

const HID_ID: &str = "HID_ID=0003:00003282:00000009";

fn find(interface: u8) -> Option<PathBuf> {
    let marker = format!(":1.{interface}/");
    for entry in std::fs::read_dir("/sys/class/hidraw").ok()?.flatten() {
        let class_dir = entry.path();
        let Ok(device) = std::fs::canonicalize(class_dir.join("device")) else {
            continue;
        };
        let path = device.to_string_lossy().into_owned();
        // The interface number is the only thing separating the pad's HID
        // nodes, which all report the same HID_ID.
        if !path.contains(&marker) {
            continue;
        }
        let uevent = std::fs::read_to_string(device.join("uevent")).unwrap_or_default();
        if !uevent.contains(HID_ID) {
            continue;
        }
        return Some(PathBuf::from("/dev").join(entry.file_name()));
    }
    None
}

/// Interface 3: commands out, key reports in.
pub fn command_node() -> Option<PathBuf> {
    find(IF_CMD)
}

/// Interface 0: keyboard HID, only used to arm key reporting.
pub fn keyboard_node() -> Option<PathBuf> {
    find(IF_KBD)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Not a hardware test: without the pad both lookups return None and must
    /// not panic.
    #[test]
    fn lookups_are_infallible() {
        let _ = command_node();
        let _ = keyboard_node();
        for path in [command_node(), keyboard_node()].into_iter().flatten() {
            assert!(path.starts_with("/dev"));
        }
    }
}
