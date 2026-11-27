//! Widget styles. Every function here reads only [`Tokens`], so a design change
//! never reaches into the view code.

use iced::widget::{button, container};
use iced::{Border, Color, Shadow, Theme, Vector};

use crate::ui::theme::Tokens;

fn border(width: f32, color: Color, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

pub fn panel(tokens: Tokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(tokens.surface.into()),
        border: border(1.0, tokens.border, tokens.radius_lg),
        text_color: Some(tokens.text),
        ..container::Style::default()
    }
}

pub fn inset(tokens: Tokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(tokens.surface_alt.into()),
        border: border(0.0, Color::TRANSPARENT, tokens.radius_md),
        text_color: Some(tokens.text),
        ..container::Style::default()
    }
}

pub fn banner(tokens: Tokens, error: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let color = if error { tokens.danger } else { tokens.success };
        container::Style {
            background: Some(Color { a: 0.14, ..color }.into()),
            border: border(1.0, Color { a: 0.45, ..color }, tokens.radius_md),
            text_color: Some(tokens.text),
            ..container::Style::default()
        }
    }
}

pub fn tile(
    tokens: Tokens,
    selected: bool,
    busy: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = if selected || hovered {
            tokens.surface_alt
        } else {
            tokens.surface
        };
        let border_color = if selected {
            tokens.accent
        } else if busy {
            Color {
                a: 0.55,
                ..tokens.accent
            }
        } else {
            tokens.border
        };
        button::Style {
            background: Some(background.into()),
            text_color: tokens.text,
            border: border(
                if selected || busy { 2.0 } else { 1.0 },
                border_color,
                tokens.radius_md,
            ),
            shadow: if selected {
                Shadow {
                    color: Color {
                        a: 0.35,
                        ..tokens.accent
                    },
                    offset: Vector::ZERO,
                    blur_radius: 12.0,
                }
            } else {
                Shadow::default()
            },
            snap: false,
        }
    }
}

pub fn primary(tokens: Tokens) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if hovered {
                    Color {
                        a: 0.92,
                        ..tokens.accent
                    }
                } else {
                    tokens.accent
                }
                .into(),
            ),
            text_color: tokens.accent_text,
            border: border(0.0, Color::TRANSPARENT, tokens.radius_sm),
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// Low-emphasis button for toolbar and list actions.
pub fn ghost(tokens: Tokens) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if hovered {
                    tokens.surface_alt
                } else {
                    Color::TRANSPARENT
                }
                .into(),
            ),
            text_color: if hovered {
                tokens.text
            } else {
                tokens.text_muted
            },
            border: border(
                1.0,
                if hovered {
                    tokens.border
                } else {
                    Color::TRANSPARENT
                },
                tokens.radius_sm,
            ),
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

pub fn danger(tokens: Tokens) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if hovered {
                    Color {
                        a: 0.85,
                        ..tokens.danger
                    }
                } else {
                    Color {
                        a: 0.16,
                        ..tokens.danger
                    }
                }
                .into(),
            ),
            text_color: if hovered { Color::WHITE } else { tokens.danger },
            border: border(1.0, tokens.danger, tokens.radius_sm),
            shadow: Shadow::default(),
            snap: false,
        }
    }
}
