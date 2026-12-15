//! System tray icon and its menu.

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    ToggleWindow,
    TogglePause,
    Next,
    SetRepeat(String),
    Help,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    show_item: MenuItem,
    play_pause_item: MenuItem,
    next_item: MenuItem,
    help_item: MenuItem,
    quit_item: MenuItem,
    repeat_off: CheckMenuItem,
    repeat_all: CheckMenuItem,
    repeat_one: CheckMenuItem,
}

impl Tray {
    pub fn new() -> Option<Self> {
        let menu = Menu::new();

        let show_item = MenuItem::new("Показать / скрыть", true, None);
        let play_pause_item = MenuItem::new("Пауза", true, None);
        let next_item = MenuItem::new("Следующий файл", true, None);
        let help_item = MenuItem::new("Справка", true, None);
        let repeat_off = CheckMenuItem::new("Выкл", true, true, None);
        let repeat_all = CheckMenuItem::new("Всё", true, false, None);
        let repeat_one = CheckMenuItem::new("Один файл", true, false, None);
        let quit_item = MenuItem::new("Выход", true, None);

        let repeat_menu = Submenu::new("Повтор", true);
        let _ = repeat_menu.append_items(&[&repeat_off, &repeat_all, &repeat_one]);

        let separator1 = PredefinedMenuItem::separator();
        let separator2 = PredefinedMenuItem::separator();
        let separator3 = PredefinedMenuItem::separator();
        let _ = menu.append_items(&[
            &show_item,
            &separator1,
            &play_pause_item,
            &next_item,
            &separator2,
            &repeat_menu,
            &separator3,
            &help_item,
            &quit_item,
        ]);

        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("fs_play")
            .with_icon(tray_icon(true))
            .build()
            .map_err(|err| log::warn!("tray icon is not available: {err}"))
            .ok()?;

        Some(Self {
            icon,
            show_item,
            play_pause_item,
            next_item,
            help_item,
            quit_item,
            repeat_off,
            repeat_all,
            repeat_one,
        })
    }

    pub fn poll(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();

        while let Ok(event) = MenuEvent::receiver().try_recv() {
            let id = event.id();
            if id == self.show_item.id() {
                actions.push(TrayAction::ToggleWindow);
            } else if id == self.play_pause_item.id() {
                actions.push(TrayAction::TogglePause);
            } else if id == self.next_item.id() {
                actions.push(TrayAction::Next);
            } else if id == self.help_item.id() {
                actions.push(TrayAction::Help);
            } else if id == self.repeat_off.id() {
                actions.push(TrayAction::SetRepeat("off".into()));
            } else if id == self.repeat_all.id() {
                actions.push(TrayAction::SetRepeat("all".into()));
            } else if id == self.repeat_one.id() {
                actions.push(TrayAction::SetRepeat("one".into()));
            } else if id == self.quit_item.id() {
                actions.push(TrayAction::Quit);
            }
        }

        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                actions.push(TrayAction::ToggleWindow);
            }
        }

        actions
    }

    pub fn set_playing(&self, playing: bool) {
        self.play_pause_item.set_text(if playing {
            "Пауза"
        } else {
            "Продолжить"
        });
        if let Err(err) = self.icon.set_icon(Some(tray_icon(!playing))) {
            log::warn!("cannot update tray icon: {err}");
        }
    }

    pub fn set_repeat(&self, repeat: &str) {
        self.repeat_off.set_checked(repeat == "off");
        self.repeat_all.set_checked(repeat == "all");
        self.repeat_one.set_checked(repeat == "one");
    }

    pub fn set_tooltip(&self, text: &str) {
        let _ = self.icon.set_tooltip(Some(text));
    }

    pub fn set_visible(&self, visible: bool) {
        if let Err(err) = self.icon.set_visible(visible) {
            log::warn!("cannot change tray visibility: {err}");
        }
    }
}

const TRAY_SIZE: u32 = 32;
const TRAY_PLAYING: &[u8] = include_bytes!("../../assets/icons/tray-playing-32.rgba");
const TRAY_PAUSED: &[u8] = include_bytes!("../../assets/icons/tray-paused-32.rgba");

fn tray_icon(paused: bool) -> Icon {
    let bytes = if paused { TRAY_PAUSED } else { TRAY_PLAYING };
    Icon::from_rgba(bytes.to_vec(), TRAY_SIZE, TRAY_SIZE)
        .unwrap_or_else(|_| Icon::from_rgba(vec![255; 4], 1, 1).expect("1x1 icon"))
}
