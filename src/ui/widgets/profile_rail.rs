//! Profile list plus the app rules that switch profiles automatically.

use iced::widget::{
    button, column, container, pick_list, row, scrollable, text, text_input, toggler,
};
use iced::{Element, Length};

use crate::core::active_window::WindowInfo;
use crate::core::msg::Message;
use crate::core::state::AppState;
use crate::ui::style;
use crate::ui::theme::Tokens;

pub fn view<'a>(tokens: Tokens, state: &'a AppState) -> Element<'a, Message> {
    let active = state.profile_id().to_string();

    let mut list = column![].spacing(2);
    for profile in &state.config.profiles {
        let is_active = profile.id == active;
        list = list.push(
            button(
                row![
                    text(&profile.name).size(tokens.font_md).width(Length::Fill),
                    text(format!("{} tasti", profile.keys_in_order().len()))
                        .size(tokens.font_sm)
                        .color(tokens.text_muted),
                ]
                .align_y(iced::Center),
            )
            .width(Length::Fill)
            .padding([6, 8])
            .on_press(Message::SelectProfile(profile.id.clone()))
            .style(style::tile(tokens, is_active, false)),
        );
    }

    let profiles_panel = container(
        column![
            section_title(tokens, "Profili"),
            list,
            row![
                small(tokens, "Nuovo", Message::NewProfile),
                small(tokens, "Duplica", Message::DuplicateProfile),
                button(text("Elimina").size(tokens.font_sm))
                    .padding([4, 8])
                    .on_press(Message::DeleteProfile)
                    .style(style::danger(tokens)),
            ]
            .spacing(tokens.gap_sm),
        ]
        .spacing(tokens.gap_md),
    )
    .padding(tokens.gap_md)
    .style(style::panel(tokens));

    let rules_panel = container(
        column![
            row![
                section_title(tokens, "Auto per app"),
                iced::widget::Space::new().width(Length::Fill),
                toggler(state.config.general.auto_profile)
                    .on_toggle(Message::ToggleAuto)
                    .size(18)
                    .text_size(tokens.font_sm),
            ]
            .align_y(iced::Center),
            text(match &state.active_app {
                Some(app) => format!("In primo piano: {app}"),
                None => "In primo piano: —".into(),
            })
            .size(tokens.font_sm)
            .color(tokens.text_muted),
            rules(tokens, state),
            window_picker(tokens, state),
            text(&state.detection)
                .size(tokens.font_sm)
                .color(tokens.text_muted),
        ]
        .spacing(tokens.gap_sm),
    )
    .padding(tokens.gap_md)
    .style(style::panel(tokens));

    container(scrollable(
        column![profiles_panel, rules_panel].spacing(tokens.gap_md),
    ))
    .width(Length::Fixed(264.0))
    .height(Length::Fill)
    .into()
}

/// Pick the window to capture, instead of relying on what happens to be
/// focused: clicking a button in this app always focuses this app.
fn window_picker<'a>(tokens: Tokens, state: &'_ AppState) -> Element<'a, Message> {
    if state.open_windows.is_empty() {
        return text("Nessuna finestra riportata da KWin (riconoscimento non attivo).")
            .size(tokens.font_sm)
            .color(tokens.text_muted)
            .into();
    }

    let options: Vec<WindowOption> = state
        .open_windows
        .iter()
        .cloned()
        .map(WindowOption)
        .collect();

    pick_list(options, None::<WindowOption>, |option: WindowOption| {
        Message::AddAppRule(option.0.class)
    })
    .placeholder("Scegli finestra…")
    .text_size(tokens.font_sm)
    .padding(4)
    .width(Length::Fill)
    .into()
}

/// Dropdown entry for an open window.
#[derive(Debug, Clone, PartialEq, Eq)]
struct WindowOption(WindowInfo);

impl std::fmt::Display for WindowOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let caption: String = self.0.caption.chars().take(26).collect();
        let ellipsis = if self.0.caption.chars().count() > 26 {
            "…"
        } else {
            ""
        };
        if caption.is_empty() {
            f.write_str(&self.0.class)
        } else {
            write!(f, "{} — {caption}{ellipsis}", self.0.class)
        }
    }
}

fn rules<'a>(tokens: Tokens, state: &'a AppState) -> Element<'a, Message> {
    let options: Vec<String> = state.config.profiles.iter().map(|p| p.id.clone()).collect();
    let mut list = column![].spacing(tokens.gap_sm);

    if state.config.app_rules.is_empty() {
        list = list.push(
            text("Nessuna regola: il profilo si cambia a mano.")
                .size(tokens.font_sm)
                .color(tokens.text_muted),
        );
    }

    for (index, rule) in state.config.app_rules.iter().enumerate() {
        list = list.push(
            column![
                row![
                    text_input("classe finestra", &rule.class)
                        .on_input(move |value| Message::SetRuleClass(index, value))
                        .size(tokens.font_sm)
                        .padding(4)
                        .width(Length::Fill),
                    button(text("×").size(tokens.font_md))
                        .padding([2, 8])
                        .on_press(Message::RemoveRule(index))
                        .style(style::ghost(tokens)),
                ]
                .spacing(tokens.gap_sm)
                .align_y(iced::Center),
                pick_list(options.clone(), Some(rule.profile.clone()), move |value| {
                    Message::SetRuleProfile(index, value)
                })
                .text_size(tokens.font_sm)
                .padding(4)
                .width(Length::Fill),
            ]
            .spacing(4),
        );
    }

    list.into()
}

pub fn section_title<'a>(tokens: Tokens, label: &'a str) -> Element<'a, Message> {
    text(label)
        .size(tokens.font_sm)
        .color(tokens.text_muted)
        .into()
}

fn small<'a>(tokens: Tokens, label: &'a str, message: Message) -> Element<'a, Message> {
    button(text(label).size(tokens.font_sm))
        .padding([4, 8])
        .on_press(message)
        .style(style::ghost(tokens))
        .into()
}
