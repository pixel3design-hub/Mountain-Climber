//! Application state. Plain data: no widget, no theme, no device handle.

use std::time::Instant;

use crate::core::config::{icon_library, Config};
use crate::core::device::{self, protocol};

#[derive(Debug, Clone)]
pub struct Toast {
    pub text: String,
    pub error: bool,
    pub born: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// Editing the selected key.
    Key,
    /// Managing profiles and app rules.
    Profiles,
}

pub struct AppState {
    pub config: Config,
    pub status: device::Status,
    pub selected: u8,
    pub panel: Panel,
    pub icons: Vec<String>,
    /// Scene folder new icons are imported into; `None` means the shared folder.
    pub icon_scene: Option<String>,
    pub apps: Vec<crate::core::apps::InstalledApp>,
    pub sinks: Vec<crate::core::audio::Sink>,
    /// Drives every animated preview in the UI.
    pub preview_ms: u64,
    pub active_app: Option<String>,
    /// Windows KWin reported: what the rule picker offers.
    pub open_windows: Vec<crate::core::active_window::WindowInfo>,
    pub detection: String,
    pub toasts: Vec<Toast>,
    pub uploading: Option<u8>,
    pub drag_active: bool,
    pub injector_ready: bool,
    pub injector_error: Option<String>,
    pub config_path: String,
    pub quit: bool,
}

impl AppState {
    pub fn new(config: Config, warning: Option<String>) -> Self {
        let mut toasts = Vec::new();
        if let Some(text) = warning {
            toasts.push(Toast {
                text,
                error: true,
                born: Instant::now(),
            });
        }
        Self {
            config,
            status: device::Status::Disconnected,
            selected: 0,
            panel: Panel::Key,
            icons: icon_library(),
            icon_scene: None,
            apps: crate::core::apps::installed(),
            sinks: crate::core::audio::sinks(),
            preview_ms: 0,
            active_app: None,
            open_windows: Vec::new(),
            detection: String::new(),
            toasts,
            uploading: None,
            drag_active: false,
            injector_ready: false,
            injector_error: None,
            config_path: crate::core::config::config_path().display().to_string(),
            quit: false,
        }
    }

    pub fn profile_id(&self) -> &str {
        &self.config.active().id
    }

    pub fn selected_binding(&self) -> Option<&crate::core::config::KeyBinding> {
        self.config.active_binding(self.selected)
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.toasts.push(Toast {
            text: text.into(),
            error: false,
            born: Instant::now(),
        });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.toasts.push(Toast {
            text: text.into(),
            error: true,
            born: Instant::now(),
        });
    }

    pub fn key_count(&self) -> u8 {
        protocol::NUM_KEYS as u8
    }
}
