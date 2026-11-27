//! Icon library: the images in the config folder, per scene or shared, plus
//! drag & drop and the desktop's file picker.

use iced::widget::{button, column, container, image, pick_list, row, text};
use iced::{Element, Length};

use crate::core::action::icon_path;
use crate::core::config::slug;
use crate::core::msg::Message;
use crate::core::state::AppState;
use crate::ui::style;
use crate::ui::theme::Tokens;
use crate::ui::widgets::profile_rail;

const PER_ROW: usize = 8;
/// Every library cell is the same square, whatever the image inside.
const CELL_PX: f32 = 52.0;
const ICON_PX: f32 = 44.0;
/// The library box keeps one width no matter how many icons there are.
const LIBRARY_W: f32 = 8.0 * CELL_PX + 9.0 * 6.0 + 16.0;

/// One entry of the scene selector: the shared folder or one profile's.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Scope {
    id: String,
    label: String,
}

impl std::fmt::Display for Scope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

pub fn view<'a>(tokens: Tokens, state: &'a AppState) -> Element<'a, Message> {
    let selected = state.selected_binding().and_then(|b| b.icon.clone());

    let mut scopes = vec![Scope {
        id: String::new(),
        label: "Tutte le scene".into(),
    }];
    scopes.extend(state.config.profiles.iter().map(|profile| Scope {
        id: profile.id.clone(),
        label: profile.name.clone(),
    }));
    let current = state.icon_scene.clone().unwrap_or_default();
    let scope = scopes
        .iter()
        .find(|scope| scope.id == current)
        .cloned()
        .unwrap_or_else(|| scopes[0].clone());

    let visible: Vec<&String> = state
        .icons
        .iter()
        .filter(|name| match &state.icon_scene {
            Some(scene) => !name.contains('/') || name.starts_with(&format!("{}/", slug(scene))),
            None => true,
        })
        .collect();

    let mut grid = column![].spacing(tokens.gap_sm);
    if visible.is_empty() {
        grid = grid.push(
            text("Nessuna icona. Trascina qui file PNG, JPG o GIF, oppure usa Sfoglia.")
                .size(tokens.font_sm)
                .color(tokens.text_muted),
        );
    }
    for chunk in visible.chunks(PER_ROW) {
        let mut line = row![].spacing(tokens.gap_sm);
        for name in chunk {
            let is_selected = selected.as_deref() == Some(name.as_str());
            let path = icon_path(name);
            // Animated files go through the frame cache so they get the same
            // 102x102 texture as everything else; a static one is read as is.
            let handle =
                crate::ui::anim::frame(&path, 0).unwrap_or_else(|| image::Handle::from_path(&path));
            line = line.push(
                button(
                    container(
                        image(handle)
                            .width(ICON_PX)
                            .height(ICON_PX)
                            .content_fit(iced::ContentFit::Contain),
                    )
                    .width(Length::Fixed(ICON_PX))
                    .height(Length::Fixed(ICON_PX))
                    .align_x(iced::Center)
                    .align_y(iced::Center),
                )
                .width(Length::Fixed(CELL_PX))
                .height(Length::Fixed(CELL_PX))
                .padding(2)
                .on_press(Message::ChooseIcon((*name).clone()))
                .style(style::tile(tokens, is_selected, false)),
            );
        }
        grid = grid.push(line);
    }

    let scope_picker: Element<'a, Message> = pick_list(scopes, Some(scope), |scope: Scope| {
        Message::SetIconScene(scope.id)
    })
    .text_size(tokens.font_sm)
    .padding(4)
    .width(Length::Fixed(220.0))
    .into();

    let toolbar = column![
        row![
            profile_rail::section_title(tokens, "Icona"),
            iced::widget::Space::new().width(Length::Fill),
            scope_picker,
        ]
        .align_y(iced::Center),
        row![
            button(text("Sfoglia…").size(tokens.font_sm))
                .padding([2, 8])
                .on_press(Message::PickIcon)
                .style(style::ghost(tokens)),
            button(text("Senza icona").size(tokens.font_sm))
                .padding([2, 8])
                .on_press(Message::ClearIcon)
                .style(style::ghost(tokens)),
            button(text("Aggiorna").size(tokens.font_sm))
                .padding([2, 8])
                .on_press(Message::RefreshIcons)
                .style(style::ghost(tokens)),
            button(text("Cartella").size(tokens.font_sm))
                .padding([2, 8])
                .on_press(Message::OpenConfigFolder)
                .style(style::ghost(tokens)),
        ]
        .spacing(tokens.gap_sm)
        .align_y(iced::Center),
    ]
    .spacing(tokens.gap_sm);

    let mut body = column![toolbar, grid].spacing(tokens.gap_sm);
    if let Some(name) = selected.as_deref() {
        let path = icon_path(name);
        let frames = crate::ui::anim::frame_count(&path);
        if frames > 1 {
            body = body.push(
                text(format!("▶ icona animata: {frames} fotogrammi"))
                    .size(tokens.font_sm)
                    .color(tokens.accent),
            );
        }
    }

    let styled = container(body)
        .padding(tokens.gap_sm)
        .width(Length::Fixed(LIBRARY_W))
        .style(style::inset(tokens));
    if state.drag_active {
        container(styled)
            .padding(2)
            .style(style::banner(tokens, false))
            .into()
    } else {
        styled.into()
    }
}
