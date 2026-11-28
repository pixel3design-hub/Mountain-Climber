//! StatusNotifier tray. KDE native, no C dependencies (ksni is pure Rust).

use std::sync::mpsc::Sender;

use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;

use crate::Ui;

pub fn spawn(tx: Sender<Ui>) -> Option<ksni::blocking::Handle<Tray>> {
    Tray { tx }.spawn().ok()
}

pub struct Tray {
    tx: Sender<Ui>,
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "mountain-climber".into()
    }

    fn title(&self) -> String {
        "Mountain Climber".into()
    }

    fn icon_name(&self) -> String {
        "input-keyboard".into()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(Ui::ShowWindow);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        vec![
            StandardItem {
                label: "Mostra".into(),
                activate: Box::new(|tray: &mut Tray| {
                    let _ = tray.tx.send(Ui::ShowWindow);
                }),
                ..StandardItem::default()
            }
            .into(),
            StandardItem {
                label: "Invia icone al pad".into(),
                activate: Box::new(|tray: &mut Tray| {
                    let _ = tray.tx.send(Ui::Core(crate::core::msg::Message::Push));
                }),
                ..StandardItem::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: "Esci".into(),
                activate: Box::new(|tray: &mut Tray| {
                    let _ = tray.tx.send(Ui::Core(crate::core::msg::Message::Quit));
                }),
                ..StandardItem::default()
            }
            .into(),
        ]
    }
}
