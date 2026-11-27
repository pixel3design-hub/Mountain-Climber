//! One key on the pad: preview, label, action summary.

use iced::widget::{button, column, container, image, text};
use iced::{Border, Color, Element, Length};

use crate::core::config::KeyBinding;
use crate::core::msg::Message;
use crate::core::render;
use crate::ui::style;
use crate::ui::theme::Tokens;

/// Tall enough for the preview, the label and the action summary.
const TILE_HEIGHT: f32 = 118.0;

pub fn view<'a>(
    tokens: Tokens,
    index: u8,
    binding: Option<&KeyBinding>,
    selected: bool,
    uploading: bool,
    elapsed_ms: u64,
) -> Element<'a, Message> {
    let label = binding
        .map(|binding| binding.label.clone())
        .filter(|label| !label.trim().is_empty())
        .unwrap_or_else(|| format!("M{}", index + 1));
    let summary = binding
        .map(|binding| binding.action.summary())
        .unwrap_or_default();

    // Every tile is the same height and keeps the summary line, empty or not:
    // a tile that grows would move the whole grid.
    let body = column![
        preview(tokens, index, binding, elapsed_ms),
        text(label).size(tokens.font_md),
        text(summary)
            .size(tokens.font_sm)
            .color(if uploading {
                tokens.accent
            } else {
                tokens.text_muted
            })
            .width(Length::Fill)
            .align_x(iced::Center),
    ]
    .spacing(tokens.gap_sm)
    .align_x(iced::Center)
    .width(Length::Fill);

    button(
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(iced::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(TILE_HEIGHT))
    .padding([tokens.gap_sm, tokens.gap_sm])
    .on_press(Message::SelectKey(index))
    .style(style::tile(tokens, selected, uploading))
    .into()
}

fn preview<'a>(
    tokens: Tokens,
    index: u8,
    binding: Option<&KeyBinding>,
    elapsed_ms: u64,
) -> Element<'a, Message> {
    if let Some(name) = binding.and_then(|binding| binding.icon.as_deref()) {
        let path = crate::core::action::icon_path(name);
        if path.exists() {
            if let Some(frame) = crate::ui::anim::frame(&path, elapsed_ms) {
                return image(frame)
                    .width(56)
                    .height(56)
                    .content_fit(iced::ContentFit::Contain)
                    .into();
            }
            return image(image::Handle::from_path(path))
                .width(56)
                .height(56)
                .content_fit(iced::ContentFit::Contain)
                .into();
        }
    }

    let (r, g, b) = render::tile_color(index);
    container(
        text(index + 1)
            .size(22)
            .color(Color::from_rgb(0.94, 0.95, 0.97)),
    )
    .width(56)
    .height(56)
    .align_x(iced::Center)
    .align_y(iced::Center)
    .style(move |_| container::Style {
        background: Some(Color::from_rgb8(r, g, b).into()),
        border: Border {
            color: Color::from_rgb8(235, 235, 240),
            width: 1.0,
            radius: tokens.radius_sm.into(),
        },
        ..container::Style::default()
    })
    .into()
}
