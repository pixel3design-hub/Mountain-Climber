//! Design tokens. The single place to change how the app looks: colours,
//! radii, spacing, type sizes. Nothing else in `src/ui` hardcodes them.

use std::sync::OnceLock;

use iced::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

impl Mode {
    /// KDE first (kdeglobals), then the usual environment hints, then dark.
    pub fn detect() -> Self {
        static MODE: OnceLock<Mode> = OnceLock::new();
        *MODE.get_or_init(|| {
            if let Ok(value) = std::env::var("MOUNTAIN_PAD_THEME") {
                match value.to_ascii_lowercase().as_str() {
                    "light" => return Mode::Light,
                    "dark" => return Mode::Dark,
                    _ => {}
                }
            }
            if let Ok(text) = std::fs::read_to_string(kdeglobals_path()) {
                if let Some(mode) = mode_from_kdeglobals(&text) {
                    return mode;
                }
            }
            match std::env::var("COLORSCHEME")
                .unwrap_or_default()
                .to_ascii_lowercase()
            {
                scheme if scheme.contains("light") => Mode::Light,
                _ => Mode::Dark,
            }
        })
    }
}

fn kdeglobals_path() -> std::path::PathBuf {
    dirs::config_dir().unwrap_or_default().join("kdeglobals")
}

/// Reads `[General] ColorScheme` and, failing that, the luminance of the
/// window background. Missing file means "no opinion".
fn mode_from_kdeglobals(text: &str) -> Option<Mode> {
    let mut section = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']']).to_string();
            continue;
        }
        if section == "General" {
            if let Some(value) = line.strip_prefix("ColorScheme=") {
                let value = value.to_ascii_lowercase();
                if value.contains("dark") {
                    return Some(Mode::Dark);
                }
                if value.contains("light") || value.contains("breeze") {
                    return Some(Mode::Light);
                }
            }
        }
        if section == "Colors:Window" {
            if let Some(value) = line.strip_prefix("BackgroundNormal=") {
                let parts: Vec<f32> = value
                    .split(',')
                    .filter_map(|part| part.trim().parse::<f32>().ok())
                    .collect();
                if parts.len() >= 3 {
                    let luminance =
                        (0.299 * parts[0] + 0.587 * parts[1] + 0.114 * parts[2]) / 255.0;
                    return Some(if luminance < 0.5 {
                        Mode::Dark
                    } else {
                        Mode::Light
                    });
                }
            }
        }
    }
    None
}

/// Every colour, size and gap the UI is allowed to use.
#[derive(Debug, Clone, Copy)]
pub struct Tokens {
    pub bg: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub border: Color,
    pub text: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub danger: Color,
    pub success: Color,
    pub radius_sm: f32,
    pub radius_md: f32,
    pub radius_lg: f32,
    pub gap_sm: f32,
    pub gap_md: f32,
    pub gap_lg: f32,
    pub font_sm: f32,
    pub font_md: f32,
    pub font_lg: f32,
    pub font_xl: f32,
}

impl Tokens {
    pub const fn dark() -> Self {
        Self {
            bg: Color::from_rgb(0.086, 0.094, 0.113),
            surface: Color::from_rgb(0.118, 0.129, 0.157),
            surface_alt: Color::from_rgb(0.149, 0.165, 0.200),
            border: Color::from_rgb(0.200, 0.220, 0.267),
            text: Color::from_rgb(0.910, 0.918, 0.941),
            text_muted: Color::from_rgb(0.604, 0.639, 0.698),
            accent: Color::from_rgb(0.298, 0.553, 1.0),
            accent_text: Color::from_rgb(1.0, 1.0, 1.0),
            danger: Color::from_rgb(0.898, 0.282, 0.302),
            success: Color::from_rgb(0.247, 0.725, 0.314),
            radius_sm: 6.0,
            radius_md: 10.0,
            radius_lg: 14.0,
            gap_sm: 6.0,
            gap_md: 10.0,
            gap_lg: 16.0,
            font_sm: 12.0,
            font_md: 14.0,
            font_lg: 16.0,
            font_xl: 22.0,
        }
    }

    pub const fn light() -> Self {
        Self {
            bg: Color::from_rgb(0.957, 0.961, 0.969),
            surface: Color::WHITE,
            surface_alt: Color::from_rgb(0.933, 0.941, 0.957),
            border: Color::from_rgb(0.847, 0.863, 0.894),
            text: Color::from_rgb(0.102, 0.114, 0.137),
            text_muted: Color::from_rgb(0.361, 0.392, 0.447),
            accent: Color::from_rgb(0.145, 0.388, 0.922),
            accent_text: Color::WHITE,
            danger: Color::from_rgb(0.788, 0.176, 0.192),
            success: Color::from_rgb(0.149, 0.545, 0.243),
            radius_sm: 6.0,
            radius_md: 10.0,
            radius_lg: 14.0,
            gap_sm: 6.0,
            gap_md: 10.0,
            gap_lg: 16.0,
            font_sm: 12.0,
            font_md: 14.0,
            font_lg: 16.0,
            font_xl: 22.0,
        }
    }

    pub fn for_mode(mode: Mode) -> Self {
        match mode {
            Mode::Dark => Self::dark(),
            Mode::Light => Self::light(),
        }
    }
}

pub fn tokens() -> Tokens {
    Tokens::for_mode(Mode::detect())
}

/// The iced theme built from the same tokens, so stock widgets (inputs,
/// pickers, sliders) match the custom ones.
pub fn theme() -> iced::Theme {
    let tokens = tokens();
    iced::Theme::custom(
        "mountain-climber",
        iced::theme::Palette {
            background: tokens.bg,
            text: tokens.text,
            primary: tokens.accent,
            success: tokens.success,
            warning: iced::Color::from_rgb(0.796, 0.541, 0.235),
            danger: tokens.danger,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kdeglobals_dark_scheme_is_recognised() {
        let text = "[General]\nColorScheme=BreezeDark\n";
        assert_eq!(mode_from_kdeglobals(text), Some(Mode::Dark));
    }

    #[test]
    fn kdeglobals_light_background_is_recognised() {
        let text = "[Colors:Window]\nBackgroundNormal=252,252,252\n";
        assert_eq!(mode_from_kdeglobals(text), Some(Mode::Light));
    }

    #[test]
    fn dark_background_is_recognised() {
        let text = "[Colors:Window]\nBackgroundNormal=18,20,24\n";
        assert_eq!(mode_from_kdeglobals(text), Some(Mode::Dark));
    }

    #[test]
    fn unknown_content_means_no_opinion() {
        assert_eq!(mode_from_kdeglobals("[General]\nFoo=1\n"), None);
    }
}
