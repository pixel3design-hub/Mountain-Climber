//! Turn bindings into the BGR buffers the pad shows. Device assets, not UI:
//! the editor renders its own previews in `src/ui`.

use image::{Rgba, RgbaImage};

use crate::core::action::icon_path;
use crate::core::anim::{self, Frames};
use crate::core::config::{Config, KeyBinding, Profile};
use crate::core::device::protocol;

/// Colour per key index, so a fresh profile is readable at a glance.
const TILE_COLORS: [(u8, u8, u8); 12] = [
    (64, 120, 200),
    (90, 160, 110),
    (200, 140, 60),
    (170, 90, 160),
    (80, 170, 180),
    (200, 90, 90),
    (120, 120, 200),
    (150, 170, 80),
    (200, 110, 150),
    (90, 140, 170),
    (170, 150, 90),
    (110, 110, 110),
];

/// What a key shows: one frame, or a loop of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyVisual {
    Still(Vec<u8>),
    Animated(Frames),
}

impl KeyVisual {
    pub fn first_frame(&self) -> &[u8] {
        match self {
            Self::Still(bgr) => bgr,
            Self::Animated(frames) => &frames.frames[0],
        }
    }
}

pub fn visuals(config: &Config, profile: &Profile) -> Vec<(u8, KeyVisual)> {
    let _ = config;
    (0..protocol::NUM_KEYS as u8)
        .map(|index| (index, visual(profile.binding(index), index)))
        .collect()
}

pub fn visuals_for_active(config: &Config) -> Vec<(u8, KeyVisual)> {
    visuals(config, config.active())
}

/// One key: the configured icon (animated when the file is), or a numbered
/// tile when there is none.
pub fn visual(binding: Option<&KeyBinding>, index: u8) -> KeyVisual {
    if let Some(name) = binding.and_then(|b| b.icon.as_deref()) {
        let path = icon_path(name);
        if let Some(frames) = anim::load(&path) {
            return KeyVisual::Animated(frames);
        }
        if let Ok(image) = image::open(&path) {
            return KeyVisual::Still(protocol::to_bgr(&image));
        }
    }
    KeyVisual::Still(fallback(index))
}

fn fallback(index: u8) -> Vec<u8> {
    let (r, g, b) = TILE_COLORS[index as usize % TILE_COLORS.len()];
    let mut canvas = RgbaImage::from_pixel(protocol::ICON, protocol::ICON, Rgba([r, g, b, 255]));

    // Thin light frame keeps neighbouring keys visually separate.
    for edge in 0..4 {
        for x in 0..protocol::ICON {
            canvas.put_pixel(x, edge, Rgba([235, 235, 240, 255]));
            canvas.put_pixel(x, protocol::ICON - 1 - edge, Rgba([235, 235, 240, 255]));
            canvas.put_pixel(edge, x, Rgba([235, 235, 240, 255]));
            canvas.put_pixel(protocol::ICON - 1 - edge, x, Rgba([235, 235, 240, 255]));
        }
    }

    let text = format!("{}", index + 1);
    draw_text(&mut canvas, &text);
    protocol::to_bgr(&image::DynamicImage::ImageRgba8(canvas))
}

/// 3x5 digit glyphs, scaled to fill the tile. No font dependency.
fn draw_text(canvas: &mut RgbaImage, text: &str) {
    const GLYPHS: [[u8; 5]; 10] = [
        [0b111, 0b101, 0b101, 0b101, 0b111],
        [0b010, 0b110, 0b010, 0b010, 0b111],
        [0b111, 0b001, 0b111, 0b100, 0b111],
        [0b111, 0b001, 0b111, 0b001, 0b111],
        [0b101, 0b101, 0b111, 0b001, 0b001],
        [0b111, 0b100, 0b111, 0b001, 0b111],
        [0b111, 0b100, 0b111, 0b101, 0b111],
        [0b111, 0b001, 0b001, 0b010, 0b010],
        [0b111, 0b101, 0b111, 0b101, 0b111],
        [0b111, 0b101, 0b111, 0b001, 0b111],
    ];
    let scale = 14u32;
    let glyph_width = 3 * scale;
    let gap = scale;
    let total = text.chars().count() as u32 * glyph_width
        + text.chars().count().saturating_sub(1) as u32 * gap;
    let mut x0 = (protocol::ICON - total) / 2;
    let y0 = (protocol::ICON - 5 * scale) / 2;
    for character in text.chars() {
        let Some(digit) = character.to_digit(10) else {
            continue;
        };
        let glyph = GLYPHS[digit as usize];
        for (row, bits) in glyph.iter().enumerate() {
            for column in 0..3u32 {
                if bits & (0b100 >> column) == 0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        canvas.put_pixel(
                            x0 + column * scale + dx,
                            y0 + row as u32 * scale + dy,
                            Rgba([250, 250, 252, 255]),
                        );
                    }
                }
            }
        }
        x0 += glyph_width + gap;
    }
}

/// The colour of the numbered fallback tile, shared with the UI preview.
pub fn tile_color(index: u8) -> (u8, u8, u8) {
    TILE_COLORS[index as usize % TILE_COLORS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_images_with_pad_sized_buffers() {
        let config = Config::default();
        let visuals = visuals_for_active(&config);
        assert_eq!(visuals.len(), 12);
        for (index, visual) in visuals {
            assert!(index < 12);
            assert_eq!(visual.first_frame().len(), protocol::PIXELS);
        }
    }

    #[test]
    fn fallback_tiles_differ_per_key() {
        let first = fallback(0);
        let second = fallback(1);
        assert_ne!(first, second);
    }

    #[test]
    fn missing_icon_falls_back_instead_of_panicking() {
        let binding = KeyBinding {
            index: 0,
            label: "x".into(),
            icon: Some("does-not-exist-anywhere.png".into()),
            action: crate::core::action::Action::None,
        };
        assert_eq!(visual(Some(&binding), 0), KeyVisual::Still(fallback(0)));
    }
}
