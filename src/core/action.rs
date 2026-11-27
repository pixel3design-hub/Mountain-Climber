//! What a key does. Also the TOML shape: `action = { type = "command", run = "konsole" }`.

use serde::{Deserialize, Serialize};

use crate::core::audio;
use crate::core::config::{expand_home, icons_dir};
use crate::core::input::Injector;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    #[default]
    None,
    Keystroke {
        sequence: Vec<String>,
        #[serde(default)]
        delay_ms: u64,
        #[serde(default = "one")]
        repeat: u8,
    },
    Text {
        text: String,
    },
    #[serde(alias = "app")]
    Command {
        run: String,
    },
    Sound {
        file: String,
        #[serde(default)]
        volume: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sink: Option<String>,
    },
    Scene {
        profile: String,
    },
    Brightness {
        value: u8,
    },
}

fn one() -> u8 {
    1
}

/// The variants the editor offers, in menu order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    None,
    Keystroke,
    Text,
    Command,
    Sound,
    Scene,
    Brightness,
}

impl ActionKind {
    pub const ALL: [ActionKind; 7] = [
        ActionKind::None,
        ActionKind::Keystroke,
        ActionKind::Text,
        ActionKind::Command,
        ActionKind::Sound,
        ActionKind::Scene,
        ActionKind::Brightness,
    ];

    pub fn of(action: &Action) -> Self {
        match action {
            Action::None => Self::None,
            Action::Keystroke { .. } => Self::Keystroke,
            Action::Text { .. } => Self::Text,
            Action::Command { .. } => Self::Command,
            Action::Sound { .. } => Self::Sound,
            Action::Scene { .. } => Self::Scene,
            Action::Brightness { .. } => Self::Brightness,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Nessuna",
            Self::Keystroke => "Scorciatoia",
            Self::Text => "Testo",
            Self::Command => "Comando o app",
            Self::Sound => "Suono",
            Self::Scene => "Scena",
            Self::Brightness => "Luminosità",
        }
    }

    /// A fresh action of this kind, with the field the editor opens on.
    pub fn default_action(self) -> Action {
        match self {
            Self::None => Action::None,
            Self::Keystroke => Action::Keystroke {
                sequence: vec!["ctrl+alt+t".into()],
                delay_ms: 30,
                repeat: 1,
            },
            Self::Text => Action::Text {
                text: String::new(),
            },
            Self::Command => Action::Command { run: String::new() },
            Self::Sound => Action::Sound {
                file: String::new(),
                volume: None,
                sink: None,
            },
            Self::Scene => Action::Scene {
                profile: String::new(),
            },
            Self::Brightness => Action::Brightness { value: 75 },
        }
    }
}

impl std::fmt::Display for ActionKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

impl Action {
    /// One line for the key tile. Never touches hardware.
    pub fn summary(&self) -> String {
        match self {
            Self::None => String::new(),
            Self::Keystroke {
                sequence, repeat, ..
            } => {
                let keys = sequence.join(", ");
                if *repeat > 1 {
                    format!("{keys} ×{repeat}")
                } else {
                    keys
                }
            }
            Self::Text { text } => {
                let first: String = text.chars().take(24).collect();
                if text.chars().count() > 24 {
                    format!("\"{first}…\"")
                } else {
                    format!("\"{first}\"")
                }
            }
            Self::Command { run } => run.clone(),
            Self::Sound { file, .. } => match file.rsplit('/').next() {
                Some(name) => format!("♪ {name}"),
                None => file.clone(),
            },
            Self::Scene { profile } if profile.trim().is_empty() => "scegli scena".into(),
            Self::Scene { profile } => format!("→ {profile}"),
            Self::Brightness { value } => format!("{value}%"),
        }
    }
}

/// What the caller still has to do after an action ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done,
    SwitchScene(String),
    SetBrightness(u8),
    Failed(String),
}

pub fn execute(action: &Action, injector: &mut Injector) -> Outcome {
    match action {
        Action::None => Outcome::Done,
        Action::Keystroke {
            sequence,
            delay_ms,
            repeat,
        } => match injector.sequence(sequence, *delay_ms, (*repeat).max(1)) {
            Ok(()) => Outcome::Done,
            Err(err) => Outcome::Failed(err),
        },
        Action::Text { text } => match injector.type_text(text) {
            Ok(()) => Outcome::Done,
            Err(err) => Outcome::Failed(err),
        },
        Action::Command { run } => {
            if run.trim().is_empty() {
                return Outcome::Done;
            }
            match std::process::Command::new("sh").arg("-c").arg(run).spawn() {
                Ok(_) => Outcome::Done,
                Err(err) => Outcome::Failed(format!("comando `{run}`: {err}")),
            }
        }
        Action::Sound { file, volume, sink } => match audio::play(file, *volume, sink.as_deref()) {
            Ok(()) => Outcome::Done,
            Err(err) => Outcome::Failed(err),
        },
        Action::Scene { profile } => Outcome::SwitchScene(profile.clone()),
        Action::Brightness { value } => Outcome::SetBrightness(*value),
    }
}

/// Icon path resolution shared by the renderer.
pub fn icon_path(name: &str) -> std::path::PathBuf {
    if name.starts_with("~/") || name.starts_with('/') {
        expand_home(name).into()
    } else {
        // `scene/file.png` stays inside the icon library.
        icons_dir().join(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_roundtrip_keeps_every_variant() {
        let actions = vec![
            Action::None,
            Action::Keystroke {
                sequence: vec!["ctrl+s".into(), "ctrl+shift+t".into()],
                delay_ms: 40,
                repeat: 2,
            },
            Action::Text {
                text: "hello".into(),
            },
            Action::Command {
                run: "konsole".into(),
            },
            Action::Sound {
                file: "~/ping.oga".into(),
                volume: Some(80),
                sink: Some("alsa_output.pci-0000_00_1f.3.analog-stereo".into()),
            },
            Action::Scene {
                profile: "gaming".into(),
            },
            Action::Brightness { value: 25 },
        ];
        for action in actions {
            let encoded = toml::to_string(&action).unwrap();
            let back: Action = toml::from_str(&encoded).unwrap();
            assert_eq!(action, back, "roundtrip failed for {encoded}");
        }
    }

    #[test]
    fn command_is_written_as_the_documented_table() {
        let encoded = toml::to_string(&Action::Command {
            run: "konsole".into(),
        })
        .unwrap();
        assert!(encoded.contains("type = \"command\""), "{encoded}");
        assert!(encoded.contains("run = \"konsole\""), "{encoded}");
    }

    #[test]
    fn summary_is_short_and_readable() {
        assert_eq!(
            Action::Keystroke {
                sequence: vec!["ctrl+c".into()],
                delay_ms: 0,
                repeat: 1
            }
            .summary(),
            "ctrl+c"
        );
        assert_eq!(
            Action::Scene {
                profile: "dev".into()
            }
            .summary(),
            "→ dev"
        );
        assert_eq!(Action::None.summary(), "");
    }

    #[test]
    fn action_kind_maps_both_ways() {
        for kind in ActionKind::ALL {
            assert_eq!(ActionKind::of(&kind.default_action()), kind);
        }
    }
}
