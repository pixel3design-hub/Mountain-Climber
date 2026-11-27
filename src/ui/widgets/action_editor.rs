//! Editor for the selected key: label, icon, action.
//!
//! Layout rule: every control has a fixed width and every group has its own
//! box. Nothing stretches to the panel width, so the panel keeps its shape when
//! the action type changes.

use iced::widget::{
    button, column, container, pick_list, row, scrollable, slider, text, text_input,
};
use iced::{Element, Length};

use crate::core::action::{Action, ActionKind};
use crate::core::apps::InstalledApp;
use crate::core::audio::Sink;
use crate::core::msg::Message;
use crate::core::state::AppState;
use crate::ui::style;
use crate::ui::theme::Tokens;
use crate::ui::widgets::{icon_grid, profile_rail};

/// Widths, in one place, so the form lines up without ever growing.
const LABEL_W: f32 = 300.0;
const TEXT_W: f32 = 420.0;
const PICK_W: f32 = 300.0;
const TINY_PICK_W: f32 = 220.0;
const SLIDER_W: f32 = 150.0;

/// Dropdown entry for an installed application.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AppOption(InstalledApp);

impl std::fmt::Display for AppOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.label())
    }
}

/// Dropdown entry for an audio output; `None` is the system default.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SinkOption(Option<Sink>);

impl std::fmt::Display for SinkOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Some(sink) => f.write_str(&sink.label),
            None => f.write_str("Uscita predefinita"),
        }
    }
}

pub fn view<'a>(tokens: Tokens, state: &'a AppState) -> Element<'a, Message> {
    let Some(binding) = state.selected_binding() else {
        return text("Nessun tasto").into();
    };
    let kind = ActionKind::of(&binding.action);

    let header = row![
        profile_rail::section_title(tokens, "Tasto"),
        text(format!("M{}", state.selected + 1))
            .size(tokens.font_lg)
            .color(tokens.text),
        iced::widget::Space::new().width(Length::Fill),
        button(text("Prova").size(tokens.font_sm))
            .padding([4, 10])
            .on_press(Message::TestKey)
            .style(style::ghost(tokens)),
        button(text("Invia al pad").size(tokens.font_sm))
            .padding([4, 10])
            .on_press(Message::Push)
            .style(style::primary(tokens)),
    ]
    .spacing(tokens.gap_sm)
    .align_y(iced::Center);

    let label = field(
        tokens,
        "Etichetta",
        text_input("M1", &binding.label)
            .on_input(Message::SetLabel)
            .padding(6)
            .width(Length::Fixed(LABEL_W))
            .into(),
    );

    let action = group(
        tokens,
        "Azione",
        column![
            row![
                field(
                    tokens,
                    "Tipo",
                    pick_list(ActionKind::ALL, Some(kind), Message::SetActionKind)
                        .text_size(tokens.font_md)
                        .padding(6)
                        .width(Length::Fixed(TINY_PICK_W))
                        .into(),
                ),
                hint_inline(tokens, "Prova manda l'azione alla finestra attiva."),
            ]
            .spacing(tokens.gap_lg)
            .align_y(iced::Center),
            container(fields(tokens, state, &binding.action))
                .padding(tokens.gap_md)
                .width(Length::Shrink)
                .style(style::inset(tokens)),
        ]
        .spacing(tokens.gap_md),
    );

    let left = column![label, action].spacing(tokens.gap_lg);
    let right = icon_grid::view(tokens, state);

    let body = column![
        row![left, right].spacing(tokens.gap_lg).align_y(iced::Top),
        help(tokens),
    ]
    .spacing(tokens.gap_lg);

    container(
        column![
            header,
            container(scrollable(body).height(Length::Fill)).padding(iced::Padding {
                right: 18.0,
                ..iced::Padding::ZERO
            }),
        ]
        .spacing(tokens.gap_md),
    )
    .padding(tokens.gap_md)
    .style(style::panel(tokens))
    .height(Length::Fill)
    .into()
}

fn group<'a>(
    tokens: Tokens,
    title: &'a str,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![profile_rail::section_title(tokens, title), body.into()]
        .spacing(tokens.gap_sm)
        .into()
}

fn field<'a>(
    tokens: Tokens,
    label: &'a str,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    column![
        text(label).size(tokens.font_sm).color(tokens.text_muted),
        control,
    ]
    .spacing(2)
    .into()
}

fn hint<'a>(tokens: Tokens, label: &'a str) -> Element<'a, Message> {
    text(label)
        .size(tokens.font_sm)
        .color(tokens.text_muted)
        .into()
}

fn hint_inline<'a>(tokens: Tokens, label: &'a str) -> Element<'a, Message> {
    text(label)
        .size(tokens.font_sm)
        .color(tokens.text_muted)
        .into()
}

fn fields<'a>(tokens: Tokens, state: &'a AppState, action: &'a Action) -> Element<'a, Message> {
    match action {
        Action::None => hint(tokens, "Nessuna azione. Scegli un tipo per assegnarne una."),
        Action::Keystroke {
            sequence,
            delay_ms,
            repeat,
        } => column![
            field(
                tokens,
                "Sequenza (separata da virgole)",
                text_input("ctrl+shift+t, ctrl+s", &sequence.join(", "))
                    .on_input(Message::SetKeystroke)
                    .padding(6)
                    .width(Length::Fixed(TEXT_W))
                    .into(),
            ),
            row![
                field(
                    tokens,
                    "Ripetizioni",
                    row![
                        slider(1u8..=5u8, *repeat, Message::SetRepeat)
                            .width(Length::Fixed(SLIDER_W)),
                        text(format!("{repeat}×"))
                            .size(tokens.font_sm)
                            .color(tokens.text_muted),
                    ]
                    .spacing(tokens.gap_sm)
                    .align_y(iced::Center)
                    .into(),
                ),
                field(
                    tokens,
                    "Pausa dopo la sequenza",
                    row![
                        slider(
                            0u16..=250u16,
                            (*delay_ms).min(250) as u16,
                            Message::SetDelay
                        )
                        .width(Length::Fixed(SLIDER_W)),
                        text(format!("{delay_ms} ms"))
                            .size(tokens.font_sm)
                            .color(tokens.text_muted),
                    ]
                    .spacing(tokens.gap_sm)
                    .align_y(iced::Center)
                    .into(),
                ),
            ]
            .spacing(tokens.gap_lg)
            .align_y(iced::Top),
            hint(
                tokens,
                "Nomi: ctrl alt shift meta, lettere, 1-0, f1-f24, frecce, volumeup, playpause…",
            ),
        ]
        .spacing(tokens.gap_md)
        .into(),
        Action::Text { text: value } => column![
            field(
                tokens,
                "Testo da digitare",
                text_input("ciao", value)
                    .on_input(Message::SetText)
                    .padding(6)
                    .width(Length::Fixed(TEXT_W))
                    .into(),
            ),
            hint(
                tokens,
                "Il testo viene digitato con il layout di tastiera della sessione.",
            ),
        ]
        .spacing(tokens.gap_md)
        .into(),
        Action::Command { run } => {
            let apps: Vec<AppOption> = state.apps.iter().cloned().map(AppOption).collect();
            let picker: Element<'a, Message> =
                pick_list(apps, None::<AppOption>, |option: AppOption| {
                    Message::SetApp(option.0.id)
                })
                .text_size(tokens.font_sm)
                .padding(6)
                .width(Length::Fixed(PICK_W))
                .into();
            column![
                field(
                    tokens,
                    "Applicazione installata",
                    row![
                        picker,
                        button(text("Aggiorna").size(tokens.font_sm))
                            .padding([4, 8])
                            .on_press(Message::RefreshApps)
                            .style(style::ghost(tokens)),
                    ]
                    .spacing(tokens.gap_sm)
                    .align_y(iced::Center)
                    .into(),
                ),
                field(
                    tokens,
                    "Oppure un comando (eseguito con sh -c)",
                    text_input("konsole", run)
                        .on_input(Message::SetCommand)
                        .padding(6)
                        .width(Length::Fixed(TEXT_W))
                        .into(),
                ),
                hint(
                    tokens,
                    "Va bene qualunque cosa: app, script, URL con xdg-open."
                ),
            ]
            .spacing(tokens.gap_md)
            .into()
        }
        Action::Sound { file, volume, sink } => {
            let mut sinks: Vec<SinkOption> = vec![SinkOption(None)];
            sinks.extend(
                state
                    .sinks
                    .iter()
                    .cloned()
                    .map(|sink| SinkOption(Some(sink))),
            );
            let current = SinkOption(
                state
                    .sinks
                    .iter()
                    .find(|candidate| Some(&candidate.id) == sink.as_ref())
                    .cloned(),
            );

            let file_input: Element<'a, Message> = text_input("~/Music/ping.oga", file)
                .on_input(Message::SetSound)
                .padding(6)
                .width(Length::Fixed(TEXT_W))
                .into();
            let browse: Element<'a, Message> = button(text("Sfoglia…").size(tokens.font_sm))
                .padding([4, 8])
                .on_press(Message::PickSound)
                .style(style::ghost(tokens))
                .into();
            let sink_picker: Element<'a, Message> =
                pick_list(sinks, Some(current), |option: SinkOption| {
                    Message::SetSoundSink(option.0.map(|sink| sink.id).unwrap_or_default())
                })
                .text_size(tokens.font_sm)
                .padding(6)
                .width(Length::Fixed(PICK_W))
                .into();
            let refresh: Element<'a, Message> = button(text("Aggiorna").size(tokens.font_sm))
                .padding([4, 8])
                .on_press(Message::RefreshSinks)
                .style(style::ghost(tokens))
                .into();
            let volume_slider: Element<'a, Message> =
                slider(0u8..=100u8, volume.unwrap_or(100), Message::SetSoundVolume)
                    .width(Length::Fixed(SLIDER_W))
                    .into();

            column![
                field(
                    tokens,
                    "File audio",
                    row![file_input, browse]
                        .spacing(tokens.gap_sm)
                        .align_y(iced::Center)
                        .into(),
                ),
                field(
                    tokens,
                    "Uscita audio",
                    row![sink_picker, refresh]
                        .spacing(tokens.gap_sm)
                        .align_y(iced::Center)
                        .into(),
                ),
                field(
                    tokens,
                    "Volume",
                    row![
                        volume_slider,
                        text(format!("{}%", volume.unwrap_or(100)))
                            .size(tokens.font_sm)
                            .color(tokens.text_muted),
                    ]
                    .spacing(tokens.gap_sm)
                    .align_y(iced::Center)
                    .into(),
                ),
            ]
            .spacing(tokens.gap_md)
            .into()
        }
        Action::Scene { profile } => {
            let options: Vec<String> = state.config.profiles.iter().map(|p| p.id.clone()).collect();
            column![field(
                tokens,
                "Passa alla scena",
                pick_list(options, Some(profile.clone()), Message::SetScene)
                    .text_size(tokens.font_md)
                    .padding(6)
                    .width(Length::Fixed(TINY_PICK_W))
                    .into(),
            )]
            .into()
        }
        Action::Brightness { value } => column![field(
            tokens,
            "Luminosità schermi",
            row![
                slider(0u8..=100u8, *value, Message::SetActionBrightness)
                    .width(Length::Fixed(TINY_PICK_W))
                    .step(25u8),
                text(format!("{value}%"))
                    .size(tokens.font_sm)
                    .color(tokens.text_muted),
            ]
            .spacing(tokens.gap_sm)
            .align_y(iced::Center)
            .into(),
        )]
        .into(),
    }
}

/// Reference for the shortcut syntax, kept narrow so it does not turn into a
/// wall of text across the panel.
fn help<'a>(tokens: Tokens) -> Element<'a, Message> {
    column![
        iced::widget::rule::horizontal(1),
        text("Tasti riconosciuti nelle scorciatoie")
            .size(tokens.font_sm)
            .color(tokens.text_muted),
        text(
            "ctrl alt shift meta · a-z 0-9 · f1-f24 · enter tab esc space backspace delete insert \
             home end pageup pagedown up down left right · volumeup volumedown mute playpause \
             nextsong previoussong · minus equal comma dot slash semicolon apostrophe grave \
             leftbrace rightbrace backslash"
        )
        .size(tokens.font_sm)
        .color(tokens.text_muted)
        .width(Length::Fixed(760.0)),
        text("Sequenze: separa con virgole, es. ctrl+k, ctrl+s.")
            .size(tokens.font_sm)
            .color(tokens.text_muted),
    ]
    .spacing(tokens.gap_sm)
    .into()
}
