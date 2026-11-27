//! Every interaction the UI can produce, and nothing else. The UI layer builds
//! these values; it never mutates state directly.

use crate::core::action::ActionKind;
use crate::core::device::Event;

/// What the user is picking from the desktop's file dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Icon,
    Sound,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// 30 ms heartbeat: drains device events, tray commands, toasts.
    Tick,

    Device(Event),
    AppFocused(Option<String>),
    WindowsReported(Vec<crate::core::active_window::WindowInfo>),
    SceneFromAction(String),
    ActionFailed(String),
    InjectorReady(bool, Option<String>),
    Detection(String),

    SelectKey(u8),
    ShowPanel(bool),
    SelectProfile(String),
    SetProfileName(String),
    NewProfile,
    DuplicateProfile,
    DeleteProfile,

    SetLabel(String),
    ChooseIcon(String),
    ClearIcon,
    PickIcon,
    PickSound,
    FilePicked(Pick, Option<String>),
    SetIconScene(String),
    ImportIcons(Vec<String>),
    DragActive(bool),
    RefreshIcons,

    SetActionKind(ActionKind),
    SetKeystroke(String),
    SetDelay(u16),
    SetRepeat(u8),
    SetText(String),
    SetCommand(String),
    SetApp(String),
    RefreshApps,
    SetSound(String),
    SetSoundVolume(u8),
    SetSoundSink(String),
    RefreshSinks,
    SetScene(String),
    SetActionBrightness(u8),
    TestKey,

    Push,
    ResetPad,
    SetBrightness(u8),
    ToggleAuto(bool),
    /// Add a rule for this window class, taken from the open-window picker.
    AddAppRule(String),
    SetRuleClass(usize, String),
    SetRuleProfile(usize, String),
    RemoveRule(usize),

    OpenConfigFolder,
    DismissToast(usize),
    Quit,
}
