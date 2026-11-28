//! `update`: the only place state changes. Returns the side effects the shell
//! (`main.rs`) has to perform, so this stays testable without iced or hardware.

use crate::core::action::Action;
use crate::core::apps;
use crate::core::audio;
use crate::core::config::{
    icon_library, icon_name_for, import_icons, slug, AppRule, Profile, NUM_KEYS,
};
use crate::core::device;
use crate::core::msg::{Message, Pick};
use crate::core::state::{AppState, Panel};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Ask the desktop for a file (runs on a worker thread in the shell).
    PickFile(Pick),
    /// Persist the config to disk.
    Store,
    /// Upload every key of the active profile to the pad.
    PushProfile,
    /// Upload one key of the active profile.
    PushKey(u8),
    Brightness(u8),
    /// A key was pressed: execute its action.
    Press(u8),
    /// Software replug of the pad.
    ResetPad,
    /// Rescan the icon library.
    ReloadIcons,
    OpenConfigFolder,
    Quit,
}

pub fn update(state: &mut AppState, message: Message) -> Vec<Effect> {
    if trace()
        && !matches!(
            message,
            Message::Tick | Message::Device(_) | Message::AppFocused(_)
        )
    {
        eprintln!("msg: {message:?}");
    }
    match message {
        Message::Tick => {
            state
                .toasts
                .retain(|toast| toast.born.elapsed().as_secs() < 6);
            // Clock for the animated previews in the UI.
            state.preview_ms = state.preview_ms.wrapping_add(30);
            Vec::new()
        }
        Message::Device(event) => on_device(state, event),
        Message::AppFocused(class) => on_app_focused(state, class),
        Message::SceneFromAction(profile) => {
            if state.config.profile(&profile).is_some() {
                state.config.general.active_profile = profile;
                state.notify("Scena cambiata");
                vec![Effect::Store, Effect::PushProfile]
            } else {
                state.error(format!("Scena `{profile}` inesistente"));
                Vec::new()
            }
        }
        Message::ActionFailed(err) => {
            state.error(err);
            Vec::new()
        }
        Message::Detection(note) => {
            state.detection = note;
            Vec::new()
        }
        Message::InjectorReady(ok, err) => {
            state.injector_ready = ok;
            state.injector_error = err;
            Vec::new()
        }

        Message::SelectKey(index) => {
            state.selected = index.min(NUM_KEYS - 1);
            state.panel = Panel::Key;
            Vec::new()
        }
        Message::ShowPanel(profiles) => {
            state.panel = if profiles {
                Panel::Profiles
            } else {
                Panel::Key
            };
            Vec::new()
        }
        Message::SelectProfile(id) => {
            if state.config.profile(&id).is_some() {
                state.icon_scene = Some(id.clone());
                state.config.general.active_profile = id;
                vec![Effect::Store, Effect::PushProfile]
            } else {
                Vec::new()
            }
        }
        Message::SetProfileName(name) => {
            let profile = state.config.active_mut();
            if !name.trim().is_empty() {
                profile.name = name;
            }
            vec![Effect::Store]
        }
        Message::NewProfile => {
            let id = state.config.unique_id("nuovo");
            let profile = Profile::new(&id, "Nuovo profilo");
            state.config.profiles.push(profile);
            state.config.general.active_profile = id.clone();
            ensure_scene_folder(&id);
            state.icon_scene = Some(id);
            vec![Effect::Store, Effect::PushProfile]
        }
        Message::DuplicateProfile => {
            let source = state.config.active().clone();
            let id = state.config.unique_id(&format!("{}-copia", source.id));
            let mut copy = source;
            copy.id = id.clone();
            copy.name = format!("{} copia", copy.name);
            state.config.profiles.push(copy);
            state.config.general.active_profile = id.clone();
            ensure_scene_folder(&id);
            state.icon_scene = Some(id);
            vec![Effect::Store, Effect::PushProfile]
        }
        Message::DeleteProfile => {
            if state.config.profiles.len() < 2 {
                state.error("Serve almeno un profilo");
                return Vec::new();
            }
            let id = state.config.active().id.clone();
            state.config.profiles.retain(|profile| profile.id != id);
            state.config.normalize();
            vec![Effect::Store, Effect::PushProfile]
        }

        Message::SetLabel(text) => {
            let index = state.selected;
            state.config.active_mut().binding_mut(index).label = text;
            vec![Effect::Store]
        }
        Message::ChooseIcon(name) => {
            let index = state.selected;
            state.config.active_mut().binding_mut(index).icon = Some(name);
            vec![Effect::Store, Effect::PushKey(index)]
        }
        Message::ClearIcon => {
            let index = state.selected;
            state.config.active_mut().binding_mut(index).icon = None;
            vec![Effect::Store, Effect::PushKey(index)]
        }
        Message::ImportIcons(paths) => {
            let paths: Vec<std::path::PathBuf> = paths.into_iter().map(Into::into).collect();
            let scene = state.icon_scene.clone();
            match import_icons(&paths, scene.as_deref()) {
                Ok(0) => {
                    state.error("Nessuna immagine importata");
                    Vec::new()
                }
                Ok(count) => {
                    state.notify(format!("{count} icone importate"));
                    vec![Effect::ReloadIcons]
                }
                Err(err) => {
                    state.error(err);
                    Vec::new()
                }
            }
        }
        Message::PickIcon => vec![Effect::PickFile(Pick::Icon)],
        Message::PickSound => vec![Effect::PickFile(Pick::Sound)],
        Message::FilePicked(pick, path) => on_file_picked(state, pick, path),
        Message::SetIconScene(scene) => {
            state.icon_scene = if scene.trim().is_empty() {
                None
            } else {
                Some(scene)
            };
            Vec::new()
        }
        Message::DragActive(active) => {
            state.drag_active = active;
            Vec::new()
        }
        Message::RefreshIcons => vec![Effect::ReloadIcons],

        Message::SetActionKind(kind) => {
            set_action(state, kind.default_action());
            vec![Effect::Store]
        }
        Message::SetKeystroke(raw) => {
            let sequence: Vec<String> = raw
                .split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect();
            let index = state.selected;
            let binding = state.config.active_mut().binding_mut(index);
            if let Action::Keystroke {
                sequence: current, ..
            } = &mut binding.action
            {
                *current = sequence;
            }
            vec![Effect::Store]
        }
        Message::SetDelay(delay) => {
            with_keystroke(state, |sequence, delay_ms, repeat| {
                let _ = (sequence, repeat);
                *delay_ms = u64::from(delay);
            });
            vec![Effect::Store]
        }
        Message::SetRepeat(repeat) => {
            with_keystroke(state, |sequence, delay_ms, current| {
                let _ = (sequence, delay_ms);
                *current = repeat.max(1);
            });
            vec![Effect::Store]
        }
        Message::SetText(text) => {
            set_action(state, Action::Text { text });
            vec![Effect::Store]
        }
        Message::SetCommand(run) => {
            set_action(state, Action::Command { run });
            vec![Effect::Store]
        }
        // Look in the list the picker showed first: that is what the user
        // clicked, and it keeps the behaviour the same on machines whose
        // .desktop files changed since the app started.
        Message::SetApp(id) => match state
            .apps
            .iter()
            .find(|app| app.id == id)
            .cloned()
            .or_else(|| apps::find(&id))
        {
            Some(app) => {
                set_action(state, Action::Command { run: app.exec });
                state.notify(app.name);
                vec![Effect::Store]
            }
            None => {
                state.error(format!("applicazione `{id}` non trovata"));
                Vec::new()
            }
        },
        Message::RefreshApps => {
            state.apps = apps::installed();
            state.notify(format!("{} applicazioni", state.apps.len()));
            Vec::new()
        }
        Message::SetSound(file) => {
            let (volume, sink) = match state.selected_binding().map(|b| &b.action) {
                Some(Action::Sound { volume, sink, .. }) => (*volume, sink.clone()),
                _ => (None, None),
            };
            set_action(state, Action::Sound { file, volume, sink });
            vec![Effect::Store]
        }
        Message::SetSoundVolume(volume) => {
            let index = state.selected;
            let binding = state.config.active_mut().binding_mut(index);
            if let Action::Sound {
                volume: current, ..
            } = &mut binding.action
            {
                *current = Some(volume.min(100));
            }
            vec![Effect::Store]
        }
        Message::SetSoundSink(sink) => {
            let index = state.selected;
            let binding = state.config.active_mut().binding_mut(index);
            if let Action::Sound { sink: current, .. } = &mut binding.action {
                *current = if sink.trim().is_empty() {
                    None
                } else {
                    Some(sink)
                };
            }
            vec![Effect::Store]
        }
        Message::RefreshSinks => {
            state.sinks = audio::sinks();
            state.notify(format!("{} uscite audio", state.sinks.len()));
            Vec::new()
        }
        Message::SetScene(profile) => {
            set_action(state, Action::Scene { profile });
            vec![Effect::Store]
        }
        Message::SetActionBrightness(value) => {
            set_action(
                state,
                Action::Brightness {
                    value: value.min(100),
                },
            );
            vec![Effect::Store]
        }
        Message::TestKey => vec![Effect::Press(state.selected)],

        Message::Push => vec![Effect::PushProfile],
        Message::ResetPad => vec![Effect::ResetPad],
        Message::SetBrightness(value) => {
            state.config.general.brightness = value.min(100);
            vec![Effect::Store, Effect::Brightness(value.min(100))]
        }
        Message::ToggleAuto(enabled) => {
            state.config.general.auto_profile = enabled;
            vec![Effect::Store]
        }
        Message::WindowsReported(windows) => {
            state.open_windows = windows;
            Vec::new()
        }
        Message::AddAppRule(class) => {
            if class.trim().is_empty() {
                state.error("Scegli una finestra dall'elenco");
                return Vec::new();
            }
            add_rule(state, class);
            vec![Effect::Store]
        }
        Message::SetRuleClass(index, class) => {
            if let Some(rule) = state.config.app_rules.get_mut(index) {
                rule.class = class;
            }
            vec![Effect::Store]
        }
        Message::SetRuleProfile(index, profile) => {
            if let Some(rule) = state.config.app_rules.get_mut(index) {
                rule.profile = profile;
            }
            vec![Effect::Store]
        }
        Message::RemoveRule(index) => {
            if index < state.config.app_rules.len() {
                state.config.app_rules.remove(index);
            }
            vec![Effect::Store]
        }

        Message::OpenConfigFolder => vec![Effect::OpenConfigFolder],
        Message::DismissToast(index) => {
            if index < state.toasts.len() {
                state.toasts.remove(index);
            }
            Vec::new()
        }
        Message::Quit => {
            state.quit = true;
            vec![Effect::Quit]
        }
    }
}

fn on_file_picked(state: &mut AppState, pick: Pick, path: Option<String>) -> Vec<Effect> {
    let Some(path) = path else {
        return Vec::new();
    };
    let path = std::path::PathBuf::from(path);
    match pick {
        Pick::Sound => {
            let index = state.selected;
            let binding = state.config.active_mut().binding_mut(index);
            if let Action::Sound { file, .. } = &mut binding.action {
                *file = path.to_string_lossy().into_owned();
            } else {
                let (volume, sink) = match state.selected_binding().map(|b| &b.action) {
                    Some(Action::Sound { volume, sink, .. }) => (*volume, sink.clone()),
                    _ => (None, None),
                };
                state.config.active_mut().binding_mut(index).action = Action::Sound {
                    file: path.to_string_lossy().into_owned(),
                    volume,
                    sink,
                };
            }
            vec![Effect::Store]
        }
        Pick::Icon => {
            let Some(file_name) = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
            else {
                state.error("file senza nome");
                return Vec::new();
            };
            // Already in the library: use it, never copy it onto itself.
            if let Some(existing) = icon_name_for(&path) {
                let index = state.selected;
                state.config.active_mut().binding_mut(index).icon = Some(existing);
                return vec![Effect::Store, Effect::PushKey(index)];
            }
            let scene = state.icon_scene.clone();
            match import_icons(&[path], scene.as_deref()) {
                Ok(0) => {
                    state.error("icona non importata (formato non supportato?)");
                    Vec::new()
                }
                Ok(_) => {
                    let stored = match &scene {
                        Some(scene) => format!("{}/{file_name}", slug(scene)),
                        None => file_name,
                    };
                    let index = state.selected;
                    state.config.active_mut().binding_mut(index).icon = Some(stored);
                    state.icons = icon_library();
                    vec![Effect::Store, Effect::PushKey(index)]
                }
                Err(err) => {
                    state.error(err);
                    Vec::new()
                }
            }
        }
    }
}

fn on_device(state: &mut AppState, event: device::Event) -> Vec<Effect> {
    match event {
        device::Event::Status(status) => {
            let was_ready = state.status == device::Status::Ready;
            state.status = status.clone();
            match status {
                device::Status::Ready => {
                    state.uploading = None;
                    if !was_ready {
                        state.notify("DisplayPad connesso");
                    }
                }
                device::Status::Disconnected => state.uploading = None,
                device::Status::Resetting => {
                    state.uploading = None;
                    if !was_ready {
                        state.notify("pad in riavvio…");
                    }
                }
                device::Status::Error(err) => {
                    state.uploading = None;
                    state.error(err);
                }
            }
            Vec::new()
        }
        device::Event::Key(index) => vec![Effect::Press(index)],
        device::Event::Uploaded(index) => {
            state.uploading = Some(index);
            Vec::new()
        }
        device::Event::UploadsDone => {
            state.uploading = None;
            Vec::new()
        }
    }
}

fn on_app_focused(state: &mut AppState, class: Option<String>) -> Vec<Effect> {
    if trace() {
        eprintln!(
            "focus: {class:?} active={} auto={} rules={:?}",
            state.config.general.active_profile,
            state.config.general.auto_profile,
            state
                .config
                .app_rules
                .iter()
                .map(|rule| (rule.class.clone(), rule.profile.clone()))
                .collect::<Vec<_>>()
        );
    }
    state.active_app = class.clone();
    if !state.config.general.auto_profile {
        return Vec::new();
    }
    let Some(class) = class else {
        return Vec::new();
    };
    let Some(profile) = state.config.profile_for_app(&class).map(str::to_string) else {
        return Vec::new();
    };
    if profile == state.config.general.active_profile {
        return Vec::new();
    }
    state.config.general.active_profile = profile.clone();
    state.notify(format!("Profilo `{profile}` per {class}"));
    vec![Effect::Store, Effect::PushProfile]
}

/// Each scene gets its own icon folder, so "icons per scene" is a folder, not a
/// convention the user has to invent.
fn trace() -> bool {
    std::env::var_os("MOUNTAIN_CLIMBER_TRACE").is_some()
}

fn ensure_scene_folder(profile: &str) {
    let _ = std::fs::create_dir_all(crate::core::config::icons_dir().join(slug(profile)));
}

fn add_rule(state: &mut AppState, class: String) {
    let profile = state.config.active().id.clone();
    let class = class.to_ascii_lowercase();
    if let Some(existing) = state
        .config
        .app_rules
        .iter_mut()
        .find(|rule| rule.class == class)
    {
        existing.profile = profile;
        state.notify(format!("Regola aggiornata per {class}"));
        return;
    }
    state.config.app_rules.push(AppRule {
        class: class.clone(),
        profile,
    });
    state.config.normalize();
    state.notify(format!("Regola aggiunta per {class}"));
}

fn set_action(state: &mut AppState, action: Action) {
    let index = state.selected;
    let profile = state.config.general.active_profile.clone();
    state.config.set_action(&profile, index, action);
}

fn with_keystroke(state: &mut AppState, edit: impl FnOnce(&mut Vec<String>, &mut u64, &mut u8)) {
    let index = state.selected;
    let binding = state.config.active_mut().binding_mut(index);
    if let Action::Keystroke {
        sequence,
        delay_ms,
        repeat,
    } = &mut binding.action
    {
        edit(sequence, delay_ms, repeat);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::action::ActionKind;
    use crate::core::config::Config;

    fn state() -> AppState {
        AppState::new(Config::default(), None)
    }

    #[test]
    fn selecting_a_key_switches_the_panel_but_never_goes_out_of_range() {
        let mut state = state();
        update(&mut state, Message::ShowPanel(true));
        update(&mut state, Message::SelectKey(99));
        assert_eq!(state.selected, 11);
        assert_eq!(state.panel, Panel::Key);
    }

    #[test]
    fn editing_an_action_stores_and_keeps_the_right_field() {
        let mut state = state();
        update(&mut state, Message::SelectKey(2));
        update(&mut state, Message::SetActionKind(ActionKind::Keystroke));
        update(&mut state, Message::SetKeystroke("ctrl+k, ctrl+s".into()));
        update(&mut state, Message::SetDelay(55));

        let action = &state.config.active_binding(2).unwrap().action;
        assert_eq!(
            action,
            &Action::Keystroke {
                sequence: vec!["ctrl+k".into(), "ctrl+s".into()],
                delay_ms: 55,
                repeat: 1
            }
        );
    }

    #[test]
    fn icon_choice_repushes_only_that_key() {
        let mut state = state();
        update(&mut state, Message::SelectKey(4));
        let effects = update(&mut state, Message::ChooseIcon("firefox.png".into()));
        assert_eq!(effects, vec![Effect::Store, Effect::PushKey(4)]);
        assert_eq!(
            state.config.active_binding(4).unwrap().icon.as_deref(),
            Some("firefox.png")
        );
    }

    #[test]
    fn app_rules_drive_profile_switching() {
        let mut state = state();
        state.config.profiles.push(Profile::new("dev", "Dev"));
        state.config.app_rules.push(AppRule {
            class: "kitty".into(),
            profile: "dev".into(),
        });

        let effects = update(&mut state, Message::AppFocused(Some("kitty".into())));
        assert_eq!(state.config.general.active_profile, "dev");
        assert_eq!(effects, vec![Effect::Store, Effect::PushProfile]);

        // Same app again: nothing to do, no upload storm.
        assert!(update(&mut state, Message::AppFocused(Some("kitty".into()))).is_empty());
        // Unknown app keeps the current profile.
        assert!(update(&mut state, Message::AppFocused(Some("firefox".into()))).is_empty());
        assert_eq!(state.config.general.active_profile, "dev");
    }

    #[test]
    fn auto_profile_off_means_no_switching() {
        let mut state = state();
        state.config.profiles.push(Profile::new("dev", "Dev"));
        state.config.app_rules.push(AppRule {
            class: "kitty".into(),
            profile: "dev".into(),
        });
        update(&mut state, Message::ToggleAuto(false));
        update(&mut state, Message::AppFocused(Some("kitty".into())));
        assert_eq!(state.config.general.active_profile, "desktop");
    }

    #[test]
    fn adding_a_rule_from_the_window_picker_uses_the_active_profile() {
        let mut state = state();
        update(&mut state, Message::AddAppRule("Kate".into()));
        assert_eq!(state.config.app_rules.len(), 1);
        assert_eq!(state.config.app_rules[0].class, "kate");
        assert_eq!(state.config.app_rules[0].profile, "desktop");
    }

    #[test]
    fn adding_the_same_window_twice_updates_the_rule() {
        let mut state = state();
        state.config.profiles.push(Profile::new("dev", "Dev"));
        update(&mut state, Message::AddAppRule("kate".into()));
        update(&mut state, Message::SelectProfile("dev".into()));
        update(&mut state, Message::AddAppRule("kate".into()));
        assert_eq!(state.config.app_rules.len(), 1);
        assert_eq!(state.config.app_rules[0].profile, "dev");
    }

    #[test]
    fn delete_profile_keeps_at_least_one() {
        let mut state = state();
        update(&mut state, Message::DeleteProfile);
        assert_eq!(state.config.profiles.len(), 1);
        assert!(!state.toasts.is_empty());
    }

    #[test]
    fn duplicate_creates_a_new_active_profile() {
        let mut state = state();
        update(&mut state, Message::DuplicateProfile);
        assert_eq!(state.config.profiles.len(), 2);
        assert_eq!(state.config.active().id, "desktop-copia");
    }

    #[test]
    fn scene_action_on_unknown_profile_fails_softly() {
        let mut state = state();
        update(&mut state, Message::SceneFromAction("nope".into()));
        assert_eq!(state.config.general.active_profile, "desktop");
        assert_eq!(state.toasts.len(), 1);
    }

    #[test]
    fn picking_a_sound_file_fills_the_sound_action() {
        let mut state = state();
        update(&mut state, Message::SelectKey(1));
        update(&mut state, Message::SetActionKind(ActionKind::Sound));
        update(
            &mut state,
            Message::FilePicked(Pick::Sound, Some("/tmp/ping.oga".into())),
        );
        match &state.config.active_binding(1).unwrap().action {
            Action::Sound { file, .. } => assert_eq!(file, "/tmp/ping.oga"),
            other => panic!("unexpected action {other:?}"),
        }
    }

    #[test]
    fn choosing_an_app_writes_its_command_line() {
        let mut state = state();
        state.apps = vec![crate::core::apps::InstalledApp {
            id: "org.kde.konsole".into(),
            name: "Konsole".into(),
            exec: "konsole".into(),
            icon: None,
        }];
        update(&mut state, Message::SelectKey(0));
        update(&mut state, Message::SetApp("org.kde.konsole".into()));
        assert_eq!(
            state.config.active_binding(0).unwrap().action,
            Action::Command {
                run: "konsole".into()
            }
        );
    }

    #[test]
    fn sound_sink_and_volume_are_stored() {
        let mut state = state();
        update(&mut state, Message::SelectKey(2));
        update(&mut state, Message::SetActionKind(ActionKind::Sound));
        update(&mut state, Message::SetSoundVolume(40));
        update(&mut state, Message::SetSoundSink("alsa_output.hdmi".into()));
        match &state.config.active_binding(2).unwrap().action {
            Action::Sound { volume, sink, .. } => {
                assert_eq!(*volume, Some(40));
                assert_eq!(sink.as_deref(), Some("alsa_output.hdmi"));
            }
            other => panic!("unexpected action {other:?}"),
        }
    }

    #[test]
    fn key_press_reaches_the_shell_as_a_press_effect() {
        let mut state = state();
        let effects = update(
            &mut state,
            Message::Device(crate::core::device::Event::Key(3)),
        );
        assert_eq!(effects, vec![Effect::Press(3)]);
    }
}
