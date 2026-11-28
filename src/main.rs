//! Shell: owns the device, the tray, the active-window watcher and the action
//! worker, and translates `core::Effect` into their calls. The UI never sees
//! any of this.

mod core;
mod tray;
mod ui;

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use iced::window;
use iced::{Element, Subscription, Task};

use crate::core::action::{self, Action, Outcome};
use crate::core::config::{self, Config};
use crate::core::device::{Event, Pad, Status};
use crate::core::dialogs;
use crate::core::msg::{Message, Pick};
use crate::core::state::AppState;
use crate::core::update::{update as core_update, Effect};

#[derive(Debug, Clone)]
pub enum Ui {
    Core(Message),
    Window(window::Id, window::Event),
    ShowWindow,
}

#[derive(Debug, Clone, Default)]
struct Options {
    preview: bool,
}

struct App {
    state: AppState,
    pad: Option<Pad>,
    window: crate::core::active_window::ActiveWindow,
    actions: Actions,
    internal_rx: Receiver<Ui>,
    internal_tx: Sender<Ui>,
    window_id: Option<window::Id>,
    _tray: Option<ksni::blocking::Handle<tray::Tray>>,
}

impl App {
    fn new(options: Options) -> Self {
        let (config, warning) = Config::load();
        let mut state = AppState::new(config, warning);
        let pad = if options.preview {
            None
        } else {
            Some(Pad::spawn())
        };
        let active = crate::core::active_window::spawn();
        let (internal_tx, internal_rx) = mpsc::channel();
        let actions = Actions::spawn(internal_tx.clone());
        let tray = if options.preview {
            None
        } else {
            tray::spawn(internal_tx.clone())
        };

        if options.preview {
            state.config = preview_config();
            state.icons = state.icons.clone();
        } else if let Some(pad) = &pad {
            pad.show(core::render::visuals_for_active(&state.config));
            pad.brightness(state.config.general.brightness);
        }
        state.detection = "ricerca finestra attiva…".into();

        Self {
            state,
            pad,
            window: active,
            actions,
            internal_rx,
            internal_tx,
            window_id: None,
            _tray: tray,
        }
    }
}

/// Icon preview only needs plausible content, never a device.
fn preview_config() -> Config {
    let mut config = Config::default();
    config.general.brightness = 60;
    let samples = [
        (
            "Term",
            Action::Command {
                run: "konsole".into(),
            },
        ),
        (
            "Salva",
            Action::Keystroke {
                sequence: vec!["ctrl+s".into()],
                delay_ms: 30,
                repeat: 1,
            },
        ),
        (
            "Copia",
            Action::Keystroke {
                sequence: vec!["ctrl+c".into()],
                delay_ms: 30,
                repeat: 1,
            },
        ),
        (
            "Musica",
            Action::Text {
                text: "play".into(),
            },
        ),
        (
            "Ping",
            Action::Sound {
                file: "~/Music/ping.oga".into(),
                volume: Some(70),
                sink: None,
            },
        ),
        ("Luce", Action::Brightness { value: 30 }),
    ];
    for (index, (label, action)) in samples.iter().enumerate() {
        let binding = config.active_mut().binding_mut(index as u8);
        binding.label = (*label).to_string();
        binding.action = action.clone();
    }
    config.active_mut().binding_mut(6).action = Action::Scene {
        profile: "desktop".into(),
    };
    config.active_mut().binding_mut(6).label = "Scena".into();
    config
}

fn update(app: &mut App, message: Ui) -> Task<Ui> {
    match message {
        Ui::Window(id, event) => on_window(app, id, event),
        Ui::ShowWindow => {
            let Some(id) = app.window_id else {
                return Task::none();
            };
            Task::batch([window::minimize(id, false), window::gain_focus(id)])
        }
        Ui::Core(message) => {
            let tick = matches!(message, Message::Tick);
            let mut pending = Vec::new();
            if tick {
                collect(app, &mut pending);
            }
            pending.push(message);

            let mut task = Task::none();
            for message in pending {
                let effects = core_update(&mut app.state, message);
                task = Task::batch([task, apply(app, effects)]);
            }
            if app.state.quit {
                return iced::exit();
            }
            task
        }
    }
}

fn collect(app: &mut App, pending: &mut Vec<Message>) {
    if let Some(pad) = &app.pad {
        while let Ok(event) = pad.events().try_recv() {
            pending.push(Message::Device(event));
        }
    }
    while let Ok(event) = app.window.events().try_recv() {
        match event {
            crate::core::active_window::Event::Focused(class) => {
                pending.push(Message::AppFocused(class))
            }
            crate::core::active_window::Event::Note(note) => pending.push(Message::Detection(note)),
            crate::core::active_window::Event::Windows(windows) => {
                pending.push(Message::WindowsReported(windows))
            }
        }
    }
    while let Ok(message) = app.internal_rx.try_recv() {
        if let Ui::Core(message) = message {
            pending.push(message);
        }
    }
}

fn apply(app: &mut App, effects: Vec<Effect>) -> Task<Ui> {
    for effect in effects {
        match effect {
            Effect::Store => {
                if let Err(err) = app.state.config.save() {
                    app.state.error(err);
                }
            }
            Effect::PushProfile => {
                if let Some(pad) = &app.pad {
                    pad.show(core::render::visuals_for_active(&app.state.config));
                }
            }
            Effect::PushKey(index) => {
                if let Some(pad) = &app.pad {
                    let visual =
                        core::render::visual(app.state.config.active_binding(index), index);
                    pad.show_one(index, visual);
                }
            }
            Effect::Brightness(value) => {
                if let Some(pad) = &app.pad {
                    pad.brightness(value);
                }
            }
            Effect::Press(index) => {
                if let Some(binding) = app.state.config.active_binding(index) {
                    let action = binding.action.clone();
                    if action != Action::None {
                        app.actions.run(action);
                    }
                }
            }
            Effect::PickFile(pick) => {
                let tx = app.internal_tx.clone();
                let kind = match pick {
                    Pick::Icon => dialogs::Kind::Image,
                    Pick::Sound => dialogs::Kind::Audio,
                };
                std::thread::Builder::new()
                    .name("mountain-climber-dialog".into())
                    .spawn(move || match dialogs::open_file(kind, None) {
                        Ok(Some(path)) => {
                            let _ = tx.send(Ui::Core(Message::FilePicked(
                                pick,
                                Some(path.to_string_lossy().into_owned()),
                            )));
                        }
                        Ok(None) => {}
                        Err(err) => {
                            let _ = tx.send(Ui::Core(Message::ActionFailed(err)));
                        }
                    })
                    .ok();
            }
            Effect::ResetPad => {
                if let Some(pad) = &app.pad {
                    pad.reset();
                } else {
                    let _ = core::device::usbreset::reset();
                }
            }
            Effect::ReloadIcons => app.state.icons = config::icon_library(),
            Effect::OpenConfigFolder => {
                let _ = std::process::Command::new("xdg-open")
                    .arg(config::config_dir())
                    .spawn();
            }
            Effect::Quit => app.state.quit = true,
        }
    }
    Task::none()
}

fn on_window(app: &mut App, id: window::Id, event: window::Event) -> Task<Ui> {
    app.window_id = Some(id);
    match event {
        window::Event::CloseRequested => window::minimize(id, true),
        window::Event::FileDropped(path) => {
            let paths = vec![path.to_string_lossy().into_owned()];
            update(app, Ui::Core(Message::DragActive(false)))
                .chain(update(app, Ui::Core(Message::ImportIcons(paths))))
        }
        window::Event::FileHovered(_) => update(app, Ui::Core(Message::DragActive(true))),
        window::Event::FilesHoveredLeft => update(app, Ui::Core(Message::DragActive(false))),
        _ => Task::none(),
    }
}

fn view(app: &App) -> Element<'_, Ui> {
    ui::view(&app.state).map(Ui::Core)
}

fn subscription(_app: &App) -> Subscription<Ui> {
    Subscription::batch([
        iced::time::every(Duration::from_millis(30)).map(|_| Ui::Core(Message::Tick)),
        window::events().map(|(id, event)| Ui::Window(id, event)),
    ])
}

/// Runs actions off the UI thread; the injector is created once, on demand.
struct Actions {
    queue: Sender<Action>,
}

impl Actions {
    fn spawn(tx: Sender<Ui>) -> Self {
        let (queue, receiver) = mpsc::channel::<Action>();
        std::thread::Builder::new()
            .name("mountain-climber-actions".into())
            .spawn(move || {
                let mut injector = core::input::Injector::new();
                let error = injector.last_error().map(str::to_string);
                let _ = tx.send(Ui::Core(Message::InjectorReady(
                    injector.available(),
                    error,
                )));
                while let Ok(action) = receiver.recv() {
                    let outcome = action::execute(&action, &mut injector);
                    let message = match outcome {
                        Outcome::Done => continue,
                        Outcome::Failed(err) => Message::ActionFailed(err),
                        Outcome::SwitchScene(profile) => Message::SceneFromAction(profile),
                        Outcome::SetBrightness(value) => Message::SetBrightness(value),
                    };
                    let _ = tx.send(Ui::Core(message));
                }
            })
            .expect("spawn action thread");
        Self { queue }
    }

    fn run(&self, action: Action) {
        let _ = self.queue.send(action);
    }
}

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut options = Options::default();

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--version" | "-V" => {
                println!("mountain-climber {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--help" | "-h" => {
                println!(
                    "mountain-climber {}\n\n  mountain-climber                 interfaccia grafica\n  mountain-climber --minimized     parte nell'area di notifica\n  mountain-climber --ui-preview    interfaccia con dati finti, senza pad\n  mountain-climber --ctl show      invia le icone del profilo attivo\n  mountain-climber --ctl keys      stampa i tasti premuti\n  mountain-climber --ctl brightness N\n  mountain-climber --ctl apps      applicazioni viste dal selettore\n  mountain-climber --ctl sinks     uscite audio viste dal selettore\n  mountain-climber --ctl config    profili e regole caricati dal file\n  mountain-climber --ctl reset     riavvia il pad via USB (niente cavo)\n  mountain-climber --ctl type TESTO   digita il testo nella finestra attiva\n  mountain-climber --check-kwin    diagnostica il riconoscimento app\n\nConfig: {}",
                    env!("CARGO_PKG_VERSION"),
                    core::config::config_path().display()
                );
                return Ok(());
            }
            "--ui-preview" => options.preview = true,
            "--ctl" => {
                let command = args.get(index + 1).cloned().unwrap_or_default();
                let value = args.get(index + 2).cloned();
                return match ctl(&command, value.as_deref()) {
                    Ok(()) => Ok(()),
                    Err(err) => {
                        eprintln!("{err}");
                        std::process::exit(1);
                    }
                };
            }
            "--check-kwin" => {
                return match core::active_window::diagnose() {
                    Ok(()) => {
                        println!("KWin: agente caricato");
                        Ok(())
                    }
                    Err(err) => {
                        eprintln!("KWin: {err}");
                        std::process::exit(1);
                    }
                };
            }
            "--minimized" => {}
            other => eprintln!("argomento ignorato: {other}"),
        }
        index += 1;
    }

    let minimized = args.iter().any(|arg| arg == "--minimized");

    iced::application(move || App::new(options.clone()), update, view)
        .title("Mountain Climber")
        .theme(app_theme)
        .subscription(subscription)
        .exit_on_close_request(false)
        .window(window::Settings {
            size: iced::Size::new(1180.0, 780.0),
            min_size: Some(iced::Size::new(980.0, 620.0)),
            visible: !minimized,
            icon: window_icon(),
            ..window::Settings::default()
        })
        .run()
}

/// The running app owns the pad and registers this bus name for the KWin agent.
fn app_is_running() -> bool {
    use zbus::blocking::fdo::DBusProxy;
    let Ok(connection) = zbus::blocking::Connection::session() else {
        return false;
    };
    match DBusProxy::new(&connection) {
        Ok(bus) => bus
            .name_has_owner(
                "cc.pixel3.MountainClimber"
                    .try_into()
                    .expect("valid bus name"),
            )
            .unwrap_or(false),
        Err(_) => false,
    }
}

/// Software replug: reset the device and wait for its command interface to
/// come back, so no cable is needed.
fn reset_pad() -> Result<(), String> {
    if app_is_running() {
        return Err(
            "Mountain Climber è aperta: usa il pulsante \"Riavvia pad\" nella finestra, \
             così ricarica anche le icone"
                .into(),
        );
    }
    core::device::usbreset::reset()?;
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if core::device::hidraw::command_node().is_some() {
            println!("pad riavviato");
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("il pad non è tornato entro 10 s; scollegalo e ricollegalo".into())
}

/// Headless commands, useful for scripts and for checking the pad without the GUI.
fn ctl(command: &str, value: Option<&str>) -> Result<(), String> {
    if command == "reset" {
        return reset_pad();
    }

    if command == "type" {
        // Diagnostic: type into whatever has focus, with the session layout.
        let text = value.unwrap_or("prova à è € @");
        let mut injector = core::input::Injector::new();
        if let Some(err) = injector.last_error() {
            return Err(err.to_string());
        }
        // The compositor opens a brand-new uinput device asynchronously; events
        // sent before it does are lost.
        std::thread::sleep(Duration::from_millis(900));
        let result = injector.type_text(text);
        std::thread::sleep(Duration::from_millis(400));
        return result;
    }

    if command == "config" {
        let (config, warning) = Config::load();
        if let Some(warning) = warning {
            println!("attenzione: {warning}");
        }
        println!("profili: {}", config.profiles.len());
        for profile in &config.profiles {
            println!(
                "  {} ({}) - {} tasti",
                profile.id,
                profile.name,
                profile.keys.len()
            );
        }
        println!("regole: {}", config.app_rules.len());
        for rule in &config.app_rules {
            println!("  {} -> {}", rule.class, rule.profile);
        }
        return Ok(());
    }

    let pad = Pad::spawn();
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut ready = false;
    while !ready {
        if Instant::now() > deadline {
            return Err("il pad non risponde".into());
        }
        while let Ok(event) = pad.events().try_recv() {
            match event {
                Event::Status(Status::Ready) => ready = true,
                Event::Status(Status::Error(err)) => return Err(err),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    match command {
        "show" => {
            let (config, _) = Config::load();
            pad.show(core::render::visuals_for_active(&config));
            std::thread::sleep(Duration::from_secs(4));
        }
        "keys" => {
            println!("premi i tasti, Ctrl+C per uscire");
            loop {
                while let Ok(event) = pad.events().try_recv() {
                    if let Event::Key(key) = event {
                        println!("M{}", key + 1);
                    }
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        "apps" => {
            let apps = core::apps::installed();
            println!("{} applicazioni installate", apps.len());
            for app in apps.iter().take(10) {
                println!("  {} -> {}", app.label(), app.exec);
            }
        }
        "sinks" => {
            let sinks = core::audio::sinks();
            println!("{} uscite audio", sinks.len());
            for sink in sinks {
                println!("  {} ({})", sink.label, sink.id);
            }
        }
        "brightness" => {
            let percent: u8 = value.and_then(|v| v.parse().ok()).unwrap_or(50);
            pad.brightness(percent.min(100));
            std::thread::sleep(Duration::from_millis(500));
        }
        other => return Err(format!("comando sconosciuto: {other}")),
    }
    pad.stop();
    Ok(())
}

/// The window/taskbar icon: the same PNG the packages install.
fn window_icon() -> Option<window::Icon> {
    const ICON: &[u8] = include_bytes!("../icon.png");
    let image = image::load_from_memory(ICON).ok()?.to_rgba8();
    let small = image::imageops::resize(&image, 256, 256, image::imageops::FilterType::Lanczos3);
    window::icon::from_rgba(small.into_raw(), 256, 256).ok()
}

fn app_theme(_app: &App) -> iced::Theme {
    ui::theme::theme()
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    #[test]
    fn the_window_icon_decodes() {
        assert!(window_icon().is_some(), "icon.png must decode");
    }
}
