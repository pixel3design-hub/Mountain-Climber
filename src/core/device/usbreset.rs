//! Software replug.
//!
//! When the pad's command interface loses its kernel driver, the only cure used
//! to be unplugging the cable. The USB device node is writable for the session
//! (our udev rule sets it to 0666), and `USBDEVFS_RESET` there makes the kernel
//! re-enumerate the device: drivers bind again and the hidraw nodes come back.
//!
//! sysfs `bind`/`unbind` would be more surgical but those files are root-only,
//! so they cannot be unlocked for an unprivileged app.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::core::device::protocol;

/// `_IO('U', 20)` from linux/usbdevice_fs.h.
const USBDEVFS_RESET: libc::c_ulong = 0x5514;

/// How many resets in a row before giving up and asking for the cable.
pub const MAX_ATTEMPTS: u8 = 3;
/// Minimum gap between two resets.
pub const MIN_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadUsb {
    pub node: PathBuf,
    pub bus: u16,
    pub dev: u16,
}

/// The pad as the kernel sees it, if it is plugged in at all.
pub fn find() -> Option<PadUsb> {
    find_in(Path::new("/sys/bus/usb/devices"))
}

pub(crate) fn find_in(root: &Path) -> Option<PadUsb> {
    let vendor = format!("{:04x}", protocol::VID);
    let product = format!("{:04x}", protocol::PID);

    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let dir = entry.path();
        // Interface entries (`1-2:1.0`) and hubs have no idVendor: skip them
        // instead of giving up on the whole directory.
        let Some(vendor_id) = read_trim(&dir.join("idVendor")) else {
            continue;
        };
        let Some(product_id) = read_trim(&dir.join("idProduct")) else {
            continue;
        };
        if vendor_id != vendor || product_id != product {
            continue;
        }
        let (Some(bus), Some(dev)) = (
            read_trim(&dir.join("busnum")).and_then(|v| v.parse::<u16>().ok()),
            read_trim(&dir.join("devnum")).and_then(|v| v.parse::<u16>().ok()),
        ) else {
            continue;
        };
        return Some(PadUsb {
            node: node_path(bus, dev),
            bus,
            dev,
        });
    }
    None
}

fn read_trim(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

pub(crate) fn node_path(bus: u16, dev: u16) -> PathBuf {
    PathBuf::from(format!("/dev/bus/usb/{bus:03}/{dev:03}"))
}

/// Reset the pad. The caller should wait a moment before reopening: the device
/// comes back with a new address.
pub fn reset() -> Result<(), String> {
    let pad = find().ok_or("DisplayPad non presente sul bus USB")?;
    reset_node(&pad)
}

pub(crate) fn reset_node(pad: &PadUsb) -> Result<(), String> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&pad.node)
        .map_err(|err| open_error(pad, err))?;

    let fd = std::os::fd::AsRawFd::as_raw_fd(&file);
    // SAFETY: the fd stays valid for the whole call, and USBDEVFS_RESET takes
    // no argument. There is no safe wrapper for this ioctl in libc.
    let result = unsafe { libc::ioctl(fd, USBDEVFS_RESET) };
    if result == -1 {
        let err = std::io::Error::last_os_error();
        return Err(match err.raw_os_error() {
            // The device is already re-enumerating: not a failure of ours.
            Some(libc::ENODEV) | Some(libc::EBUSY) => {
                format!("reset non necessario o già in corso ({err})")
            }
            _ => format!("reset rifiutato dal kernel ({err})"),
        });
    }
    Ok(())
}

fn open_error(pad: &PadUsb, err: std::io::Error) -> String {
    if err.kind() == std::io::ErrorKind::PermissionDenied {
        format!(
            "permesso negato su {}: installa 99-mountain-climber.rules e riattiva udev, poi riprova",
            pad.node.display()
        )
    } else {
        format!("{}: {err}", pad.node.display())
    }
}

/// Rate limit for the automatic recovery: a few tries, spaced out.
pub fn should_reset(attempts: u8, since_last: Duration) -> bool {
    attempts < MAX_ATTEMPTS && since_last >= MIN_INTERVAL
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_pad(name: &str, vendor: &str, product: &str, bus: &str, dev: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("mpad-usb-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("1-2");
        std::fs::create_dir_all(&dir).unwrap();
        for (file, value) in [
            ("idVendor", vendor),
            ("idProduct", product),
            ("busnum", bus),
            ("devnum", dev),
        ] {
            std::fs::write(dir.join(file), format!("{value}\n")).unwrap();
        }
        root
    }

    #[test]
    fn finds_the_pad_and_builds_the_node_path() {
        let root = fake_pad("find", "3282", "0009", "1", "9");
        let pad = find_in(&root).expect("pad found");
        assert_eq!(pad.bus, 1);
        assert_eq!(pad.dev, 9);
        assert_eq!(pad.node, PathBuf::from("/dev/bus/usb/001/009"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn skips_interface_entries_without_ids() {
        let root = fake_pad("siblings", "3282", "0009", "1", "9");
        // The real sysfs has entries like `1-2:1.0` next to the device.
        let interface = root.join("1-2:1.0").join("ep_81");
        std::fs::create_dir_all(&interface).unwrap();
        let pad = find_in(&root).expect("pad still found");
        assert_eq!(pad.node, PathBuf::from("/dev/bus/usb/001/009"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ignores_other_devices() {
        let root = fake_pad("other", "1234", "5678", "1", "2");
        assert_eq!(find_in(&root), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_sysfs_is_not_a_panic() {
        assert_eq!(find_in(Path::new("/nonexistent/sys/bus/usb")), None);
    }

    #[test]
    fn node_path_is_zero_padded() {
        assert_eq!(node_path(1, 9), PathBuf::from("/dev/bus/usb/001/009"));
        assert_eq!(node_path(12, 120), PathBuf::from("/dev/bus/usb/012/120"));
    }

    #[test]
    fn reset_without_a_node_reports_the_path() {
        let pad = PadUsb {
            node: PathBuf::from("/nonexistent/hidpad"),
            bus: 1,
            dev: 2,
        };
        let err = reset_node(&pad).unwrap_err();
        assert!(err.contains("/nonexistent/hidpad"), "{err}");
    }

    #[test]
    fn rate_limit_allows_three_tries_five_seconds_apart() {
        assert!(should_reset(0, Duration::from_secs(10)));
        assert!(!should_reset(0, Duration::from_secs(1)));
        assert!(should_reset(2, Duration::from_secs(6)));
        assert!(!should_reset(MAX_ATTEMPTS, Duration::from_secs(60)));
    }
}
