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
            .with_icon(build_icon())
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
    }

    pub fn set_repeat(&self, repeat: &str) {
        self.repeat_off.set_checked(repeat == "off");
        self.repeat_all.set_checked(repeat == "all");
        self.repeat_one.set_checked(repeat == "one");
    }

    pub fn set_tooltip(&self, text: &str) {
        let _ = self.icon.set_tooltip(Some(text));
    }
}

fn build_icon() -> Icon {
    const SIZE: u32 = 32;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let center = 16.0f32;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let index = ((y * SIZE + x) * 4) as usize;
            let dx = x as f32 + 0.5 - center;
            let dy = y as f32 + 0.5 - center;
            let distance = (dx * dx + dy * dy).sqrt();
            let (r, g, b, a) = if distance <= 14.0 {
                let tx = x as f32 - 10.0;
                let half_height = 8.0 - tx * 0.28;
                if (0.0..=13.0).contains(&tx) && dy.abs() <= half_height {
                    (245, 248, 255, 255)
                } else {
                    (43, 116, 214, 255)
                }
            } else if distance <= 15.0 {
                (43, 116, 214, 150)
            } else {
                (0, 0, 0, 0)
            };
            rgba[index] = r;
            rgba[index + 1] = g;
            rgba[index + 2] = b;
            rgba[index + 3] = a;
        }
    }
    Icon::from_rgba(rgba, SIZE, SIZE)
        .unwrap_or_else(|_| Icon::from_rgba(vec![255, 255, 255, 255], 1, 1).expect("1x1 icon"))
}
