//! The view layer. It reads [`AppState`] and emits [`Message`]s; it owns no
//! logic and every visual decision comes from [`theme::Tokens`].

pub mod anim;
pub mod style;
pub mod theme;
pub mod widgets;

use iced::widget::{button, column, container, pick_list, row, slider, text, text_input, toggler};
use iced::{Element, Length};

use crate::core::device::Status;
use crate::core::msg::Message;
use crate::core::state::AppState;
use crate::ui::theme::Tokens;

pub fn view(state: &AppState) -> Element<'_, Message> {
    let tokens = theme::tokens();

    let body = row![
        widgets::profile_rail::view(tokens, state),
        container(
            column![
                key_grid(tokens, state),
                widgets::action_editor::view(tokens, state),
            ]
            .spacing(tokens.gap_lg),
        )
        .width(Length::Fill),
    ]
    .spacing(tokens.gap_lg)
    .height(Length::Fill);

    let root = column![header(tokens, state), body, footer(tokens, state)]
        .spacing(tokens.gap_md)
        .padding(tokens.gap_md);

    container(root)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(tokens.bg.into()),
            text_color: Some(tokens.text),
            ..container::Style::default()
        })
        .into()
}

fn header<'a>(tokens: Tokens, state: &'a AppState) -> Element<'a, Message> {
    let profiles: Vec<String> = state.config.profiles.iter().map(|p| p.id.clone()).collect();
    let active = state.profile_id().to_string();
    let name = state.config.active().name.clone();

    let status = match &state.status {
        Status::Ready => ("connesso", tokens.success),
        Status::Resetting => ("riavvio del pad…", tokens.accent),
        Status::Disconnected => ("non collegato", tokens.text_muted),
        Status::Error(err) => (err.as_str(), tokens.danger),
    };

    container(
        row![
            text("Mountain Climber")
                .size(tokens.font_xl)
                .color(tokens.text),
            container(text(status.0).size(tokens.font_sm).color(status.1))
                .padding([2, 8])
                .style(style::inset(tokens)),
            reset_button(tokens, state),
            iced::widget::Space::new().width(Length::Fill),
            pick_list(profiles, Some(active), Message::SelectProfile)
                .text_size(tokens.font_md)
                .padding(6),
            text_input("nome profilo", &name)
                .on_input(Message::SetProfileName)
                .size(tokens.font_md)
                .padding(6)
                .width(160),
            row![
                text("Luce").size(tokens.font_sm).color(tokens.text_muted),
                // Five levels, the ones the firmware is known to accept.
                slider(
                    0u8..=100u8,
                    state.config.general.brightness,
                    Message::SetBrightness
                )
                .width(110)
                .step(25u8),
                text(format!("{}%", state.config.general.brightness))
                    .size(tokens.font_sm)
                    .color(tokens.text_muted),
            ]
            .spacing(tokens.gap_sm)
            .align_y(iced::Center),
            toggler(state.config.general.auto_profile)
                .on_toggle(Message::ToggleAuto)
                .size(18)
                .text_size(tokens.font_sm),
        ]
        .spacing(tokens.gap_md)
        .align_y(iced::Center),
    )
    .padding(tokens.gap_md)
    .style(style::panel(tokens))
    .width(Length::Fill)
    .into()
}

/// Offered only when the pad is not healthy: it is the same path the automatic
/// recovery uses, so the icons come back afterwards.
fn reset_button<'a>(tokens: Tokens, state: &AppState) -> Element<'a, Message> {
    if state.status == Status::Ready {
        return iced::widget::Space::new().width(Length::Shrink).into();
    }
    button(text("Riavvia pad").size(tokens.font_sm))
        .padding([2, 8])
        .on_press(Message::ResetPad)
        .style(style::ghost(tokens))
        .into()
}

fn key_grid<'a>(tokens: Tokens, state: &'a AppState) -> Element<'a, Message> {
    let mut rows = column![].spacing(tokens.gap_md);
    for chunk in (0..state.key_count()).collect::<Vec<_>>().chunks(6) {
        let mut line = row![].spacing(tokens.gap_md);
        for index in chunk {
            line = line.push(widgets::key_tile::view(
                tokens,
                *index,
                state.config.active_binding(*index),
                state.selected == *index,
                state.uploading == Some(*index),
                state.preview_ms,
            ));
        }
        rows = rows.push(line);
    }
    rows.into()
}

fn footer<'a>(tokens: Tokens, state: &'a AppState) -> Element<'a, Message> {
    let mut line = row![].spacing(tokens.gap_sm).align_y(iced::Center);

    for (index, toast) in state.toasts.iter().enumerate() {
        line = line.push(
            container(
                row![
                    text(&toast.text).size(tokens.font_sm).color(tokens.text),
                    button(text("×").size(tokens.font_sm))
                        .padding([0, 6])
                        .on_press(Message::DismissToast(index))
                        .style(style::ghost(tokens)),
                ]
                .spacing(tokens.gap_sm)
                .align_y(iced::Center),
            )
            .padding([4, 8])
            .style(style::banner(tokens, toast.error)),
        );
    }

    if state.injector_error.is_some() {
        line = line.push(
            container(
                text(state.injector_error.clone().unwrap_or_default())
                    .size(tokens.font_sm)
                    .color(tokens.text),
            )
            .padding([4, 8])
            .style(style::banner(tokens, true)),
        );
    }

    container(
        column![
            line,
            text(format!("config: {}", state.config_path))
                .size(tokens.font_sm)
                .color(tokens.text_muted),
        ]
        .spacing(2),
    )
    .width(Length::Fill)
    .into()
}
