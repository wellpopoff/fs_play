use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu;

use crate::config::Settings;
use crate::platform::tray::{Tray, TrayAction};
use crate::platform::window::{self, MonitorInfo};
use crate::playback::{FrameData, Player, Snapshot};
use crate::video_renderer::YuvRenderer;

pub const APP_NAME: &str = "fs_play";

const BG: egui::Color32 = egui::Color32::from_rgb(10, 11, 14);
const TEXT_DIM: egui::Color32 = egui::Color32::from_rgb(140, 146, 160);
const CONTROLS_IDLE: Duration = Duration::from_millis(2500);

const MEDIA_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "webm", "wmv", "flv", "ts", "m4v", "mpg", "mpeg", "m2ts", "3gp",
    "ogv", "mp3", "flac", "aac", "wav", "m4a", "ogg", "opus",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum RepeatMode {
    Off,
    One,
    All,
}

impl RepeatMode {
    fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Off => "Повтор: выкл",
            Self::All => "Повтор: всё",
            Self::One => "Повтор: один",
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "all",
            Self::One => "one",
        }
    }

    fn from_str(value: &str) -> Self {
        match value {
            "all" => Self::All,
            "one" => Self::One,
            _ => Self::Off,
        }
    }
}

/// Entry point for the GUI part of the application.
pub fn run(
    ffmpeg_info: String,
    open_path: Option<PathBuf>,
    settings: Settings,
    incoming: Receiver<String>,
) -> anyhow::Result<()> {
    let viewport = {
        let mut builder = egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_inner_size(settings.window_size.unwrap_or([1280.0, 720.0]))
            .with_min_inner_size([720.0, 420.0]);
        if let Some(position) = settings.window_pos {
            builder = builder.with_position(egui::pos2(position[0], position[1]));
        }
        builder
    };

    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            let state = cc.wgpu_render_state.clone();
            Ok(Box::new(
                PlayerApp::new(&cc.egui_ctx, ffmpeg_info, open_path, settings, incoming)
                    .with_render_state(state),
            ))
        }),
    )
    .map_err(|err| anyhow::anyhow!("cannot start GUI: {err}"))
}

pub struct PlayerApp {
    player: Player,
    ffmpeg_info: String,
    render_state: Option<egui_wgpu::RenderState>,
    yuv: Option<YuvRenderer>,
    texture: Option<egui::TextureHandle>,
    texture_size: [usize; 2],

    playlist: Vec<PathBuf>,
    current: usize,
    repeat: RepeatMode,
    shuffle: bool,
    show_playlist: bool,
    end_handled: bool,

    volume: f32,
    muted: bool,
    seek_drag: Option<f64>,

    fullscreen: bool,
    controls_visible: bool,
    cursor_hidden: bool,
    last_activity: Instant,
    window_title: String,

    tray: Option<Tray>,
    ipc: Receiver<String>,
    settings: Settings,
    window_visible: bool,
    allow_exit: bool,
    dirty: bool,
    last_save: Instant,
    show_settings: bool,
    dark_title_done: bool,
    awake: bool,
    tray_playing: Option<bool>,
    tray_tooltip: String,
    pending_fullscreen: bool,
    reenter_fullscreen: bool,
    monitors: Vec<MonitorInfo>,
    hwnd: Option<isize>,
    show_help: bool,
    restore_rect: Option<(i32, i32, i32, i32)>,
    restore_at: Option<Instant>,
    pending_pause_click: Option<Instant>,
}

#[derive(Default)]
struct Actions {
    toggle_play: bool,
    seek_delta: f64,
    volume_delta: f32,
    toggle_fullscreen: bool,
    exit_fullscreen: bool,
    open_dialog: bool,
    open_folder: bool,
    toggle_playlist: bool,
    next: bool,
    previous: bool,
    toggle_mute: bool,
    cycle_repeat: bool,
    open_path: Option<PathBuf>,
    open_settings: bool,
    open_help: bool,
    close_help: bool,
}

impl PlayerApp {
    fn new(
        ctx: &egui::Context,
        ffmpeg_info: String,
        open_path: Option<PathBuf>,
        settings: Settings,
        incoming: Receiver<String>,
    ) -> Self {
        configure_style(ctx);
        let player = Player::new();
        let repeat = RepeatMode::from_str(&settings.repeat);
        let start_fullscreen = settings.start_fullscreen;
        let tray = Tray::new();
        let mut app = Self {
            player,
            ffmpeg_info,
            render_state: None,
            yuv: None,
            texture: None,
            texture_size: [0, 0],
            playlist: Vec::new(),
            current: 0,
            repeat,
            shuffle: settings.shuffle,
            show_playlist: settings.show_playlist,
            end_handled: false,
            volume: settings.volume,
            muted: settings.muted,
            seek_drag: None,
            fullscreen: false,
            controls_visible: true,
            cursor_hidden: false,
            last_activity: Instant::now(),
            window_title: APP_NAME.to_string(),
            tray,
            ipc: incoming,
            settings,
            window_visible: true,
            allow_exit: false,
            dirty: false,
            last_save: Instant::now(),
            show_settings: false,
            dark_title_done: false,
            awake: false,
            tray_playing: None,
            tray_tooltip: String::new(),
            pending_fullscreen: start_fullscreen,
            reenter_fullscreen: false,
            monitors: window::list_monitors(),
            hwnd: None,
            show_help: false,
            restore_rect: None,
            restore_at: None,
            pending_pause_click: None,
        };
        app.apply_volume();
        app.player
            .set_hardware_decoding(app.settings.hardware_decoding);
        app.settings.autostart = crate::config::is_autostart_enabled();
        if let Some(tray) = &app.tray {
            tray.set_repeat(repeat.as_str());
        }
        if let Some(path) = open_path {
            app.open_paths(vec![path]);
        }
        app
    }

    fn with_render_state(mut self, render_state: Option<egui_wgpu::RenderState>) -> Self {
        if let Some(state) = &render_state {
            self.yuv = Some(YuvRenderer::new(state));
        }
        self.render_state = render_state;
        self
    }

    fn open_file_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Видео и аудио", MEDIA_EXTENSIONS)
            .add_filter("Все файлы", &["*"]);
        if let Some(folder) = self.last_folder_path() {
            dialog = dialog.set_directory(folder);
        }
        if let Some(path) = dialog.pick_file() {
            self.remember_parent_folder(&path);
            self.open_paths(vec![path]);
        }
    }

    fn open_folder_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        if let Some(folder) = self.last_folder_path() {
            dialog = dialog.set_directory(folder);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.open_folder(&folder);
        }
    }

    fn last_folder_path(&self) -> Option<PathBuf> {
        let folder = PathBuf::from(self.settings.last_folder.as_ref()?);
        folder.is_dir().then_some(folder)
    }

    fn remember_folder(&mut self, folder: &Path) {
        self.settings.last_folder = Some(folder.display().to_string());
        self.dirty = true;
    }

    fn remember_parent_folder(&mut self, path: &Path) {
        if let Some(parent) = path.parent() {
            self.remember_folder(parent);
        }
    }

    fn open_folder(&mut self, folder: &Path) {
        self.remember_folder(folder);
        let mut files: Vec<PathBuf> = match std::fs::read_dir(folder) {
            Ok(entries) => entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_file() && is_media(path))
                .collect(),
            Err(err) => {
                log::warn!("cannot read folder {}: {err}", folder.display());
                return;
            }
        };
        files.sort_by_key(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        });
        if !files.is_empty() {
            self.open_paths(files);
        }
    }

    fn reset_visuals(&mut self) {
        self.texture_size = [0, 0];
        self.texture = None;
        self.pending_pause_click = None;
        if let Some(yuv) = &mut self.yuv {
            yuv.reset();
        }
    }

    fn open_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        if let Some(first) = paths.first() {
            self.remember_parent_folder(first);
        }
        self.playlist = paths;
        self.current = 0;
        self.end_handled = false;
        self.reset_visuals();
        self.player.open(self.playlist[0].clone());
    }

    fn play_index(&mut self, index: usize) {
        if self.playlist.is_empty() {
            return;
        }
        self.current = index % self.playlist.len();
        self.end_handled = false;
        self.reset_visuals();
        self.player.open(self.playlist[self.current].clone());
    }

    fn advance_playlist(&mut self, step: isize, wrap: bool) {
        if self.playlist.is_empty() {
            return;
        }
        let len = self.playlist.len() as isize;
        let mut next = self.current as isize + step;
        if wrap {
            next = next.rem_euclid(len);
        } else if next < 0 || next >= len {
            return;
        }
        self.play_index(next as usize);
    }

    fn next_track(&mut self, wrap: bool) {
        if self.shuffle && self.playlist.len() > 1 {
            let mut next = self.current;
            while next == self.current {
                next = random_index(self.playlist.len());
            }
            self.play_index(next);
        } else {
            self.advance_playlist(1, wrap);
        }
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        if self.fullscreen {
            self.exit_fullscreen(ctx);
        } else {
            self.enter_fullscreen(ctx);
        }
    }

    fn target_monitor(&self) -> Option<&MonitorInfo> {
        // Only an explicitly selected monitor moves the window. With the
        // "system/default" choice winit keeps the current monitor.
        let device = self.settings.fullscreen_monitor.as_ref()?;
        self.monitors
            .iter()
            .find(|monitor| &monitor.device == device)
    }

    fn enter_fullscreen(&mut self, ctx: &egui::Context) {
        let hwnd = self.hwnd;
        if !self.fullscreen
            && let Some(hwnd) = hwnd
        {
            self.restore_rect = window::window_rect(hwnd);
            self.restore_at = None;
        }
        let target = self.target_monitor().map(|monitor| (monitor.x, monitor.y));
        if let (Some(hwnd), Some((x, y))) = (hwnd, target) {
            // Move the window onto the chosen monitor; winit then makes it
            // fullscreen on the monitor that contains the window.
            window::move_window(hwnd, x, y);
        }
        self.fullscreen = true;
        self.controls_visible = false;
        self.cursor_hidden = true;
        self.last_activity = Instant::now();
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
    }

    fn exit_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = false;
        self.controls_visible = true;
        self.cursor_hidden = false;
        self.last_activity = Instant::now();
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
        if self.restore_rect.is_some() {
            // winit restores the geometry it saw before fullscreen, which is
            // the monitor origin; put the window back after a short delay.
            self.restore_at = Some(Instant::now() + Duration::from_millis(150));
        }
    }

    fn hide_window(&mut self, ctx: &egui::Context) {
        if self.window_visible {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.window_visible = false;
            self.player.set_ui_active(false);
        }
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.window_visible = true;
        self.controls_visible = true;
        self.last_activity = Instant::now();
        self.player.set_ui_active(true);
        // Video was not decoded while hidden: jump to the audio position.
        if let Some(position) = self.player.master_position_ms() {
            self.player.seek(position as f64 / 1000.0);
        }
    }

    fn toggle_window(&mut self, ctx: &egui::Context) {
        if self.window_visible {
            self.hide_window(ctx);
        } else {
            self.show_window(ctx);
        }
    }

    fn poll_ipc(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.ipc.try_recv() {
            if message == "show" {
                self.show_window(ctx);
                continue;
            }
            let path = PathBuf::from(message);
            if path.is_dir() {
                self.open_folder(&path);
                self.show_window(ctx);
            } else if path.is_file() {
                self.open_paths(vec![path]);
                self.show_window(ctx);
            }
        }
    }

    fn poll_tray(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        let Some(tray) = &self.tray else {
            return;
        };
        let actions = tray.poll();
        for action in actions {
            match action {
                TrayAction::ToggleWindow => self.toggle_window(ctx),
                TrayAction::TogglePause => self.player.toggle_pause(),
                TrayAction::Next => self.next_track(true),
                TrayAction::Help => {
                    self.show_window(ctx);
                    self.show_help = true;
                }
                TrayAction::SetRepeat(mode) => {
                    self.repeat = RepeatMode::from_str(&mode);
                    self.dirty = true;
                    if let Some(tray) = &self.tray {
                        tray.set_repeat(self.repeat.as_str());
                    }
                }
                TrayAction::Quit => self.quit(ctx),
            }
        }
        let _ = snap;
    }

    fn sync_tray(&mut self, snap: &Snapshot) {
        let playing = !snap.paused;
        if self.tray_playing != Some(playing) {
            if let Some(tray) = &self.tray {
                tray.set_playing(playing);
            }
            self.tray_playing = Some(playing);
        }
        let tooltip = match &snap.info {
            Some(info) => format!("fs_play — {}", info.title),
            None => "fs_play".to_string(),
        };
        if tooltip != self.tray_tooltip {
            if let Some(tray) = &self.tray {
                tray.set_tooltip(&tooltip);
            }
            self.tray_tooltip = tooltip;
        }
    }

    fn capture_window_geometry(&mut self, ctx: &egui::Context) {
        if self.fullscreen {
            return;
        }
        let (Some(outer), Some(inner)) =
            ctx.input(|input| (input.viewport().outer_rect, input.viewport().inner_rect))
        else {
            return;
        };
        // Position is the outer rectangle; size must be the *inner* size
        // because it is restored with `with_inner_size`.
        let position = [outer.min.x, outer.min.y];
        let size = [inner.width(), inner.height()];
        let position_changed = self.settings.window_pos.is_none_or(|saved| {
            (saved[0] - position[0]).abs() > 0.5 || (saved[1] - position[1]).abs() > 0.5
        });
        let size_changed = self.settings.window_size.is_none_or(|saved| {
            (saved[0] - size[0]).abs() > 0.5 || (saved[1] - size[1]).abs() > 0.5
        });
        if position_changed || size_changed {
            self.settings.window_pos = Some(position);
            self.settings.window_size = Some(size);
            self.dirty = true;
        }
    }

    fn save_settings(&mut self, ctx: &egui::Context) {
        if !self.fullscreen
            && let (Some(outer), Some(inner)) =
                ctx.input(|input| (input.viewport().outer_rect, input.viewport().inner_rect))
        {
            self.settings.window_pos = Some([outer.min.x, outer.min.y]);
            self.settings.window_size = Some([inner.width(), inner.height()]);
        }
        self.settings.volume = self.volume;
        self.settings.muted = self.muted;
        self.settings.repeat = self.repeat.as_str().to_string();
        self.settings.shuffle = self.shuffle;
        self.settings.show_playlist = self.show_playlist;
        self.settings.save();
        self.dirty = false;
        self.last_save = Instant::now();
    }

    fn maybe_autosave(&mut self, ctx: &egui::Context) {
        if self.dirty && self.last_save.elapsed() > Duration::from_secs(3) {
            self.save_settings(ctx);
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|input| input.viewport().close_requested());
        if !requested {
            return;
        }
        if self.allow_exit {
            self.save_settings(ctx);
            return;
        }
        if self.settings.close_to_tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_window(ctx);
        } else {
            self.save_settings(ctx);
            self.allow_exit = true;
        }
    }

    fn quit(&mut self, ctx: &egui::Context) {
        self.save_settings(ctx);
        self.allow_exit = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn apply_window_style(&mut self, frame: &mut eframe::Frame) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return;
        };
        self.hwnd = Some(win32.hwnd.get());
        if self.dark_title_done {
            return;
        }
        crate::platform::window::apply_dark_title_bar(win32.hwnd.get());
        self.dark_title_done = true;
    }

    fn sync_power(&mut self, snap: &Snapshot) {
        let awake = snap.info.is_some() && !snap.paused && !snap.ended;
        if awake != self.awake {
            self.awake = awake;
            crate::platform::power::set_awake(awake);
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        egui::Window::new("Настройки")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(420.0)
            .show(ctx, |ui| {
                let mut close_to_tray = self.settings.close_to_tray;
                if ui
                    .checkbox(&mut close_to_tray, "Закрывать окно в трей")
                    .changed()
                {
                    self.settings.close_to_tray = close_to_tray;
                    self.dirty = true;
                }

                let mut autostart = self.settings.autostart;
                if ui
                    .checkbox(&mut autostart, "Запускать вместе с Windows")
                    .changed()
                {
                    if crate::config::set_autostart(autostart) {
                        self.settings.autostart = autostart;
                        self.dirty = true;
                    } else {
                        ui.label(
                            egui::RichText::new("Не удалось изменить автозапуск")
                                .color(egui::Color32::from_rgb(235, 110, 110)),
                        );
                    }
                }

                let mut hardware = self.settings.hardware_decoding;
                if ui
                    .checkbox(&mut hardware, "Аппаратное декодирование (D3D11VA)")
                    .changed()
                {
                    self.settings.hardware_decoding = hardware;
                    self.player.set_hardware_decoding(hardware);
                    self.dirty = true;
                }

                let mut start_fullscreen = self.settings.start_fullscreen;
                if ui
                    .checkbox(
                        &mut start_fullscreen,
                        "Запускать сразу в полноэкранном режиме",
                    )
                    .changed()
                {
                    self.settings.start_fullscreen = start_fullscreen;
                    self.dirty = true;
                }

                let mut selected_monitor = self.settings.fullscreen_monitor.clone();
                let mut monitor_changed = false;
                let monitors = self.monitors.clone();
                let current_label = selected_monitor
                    .as_ref()
                    .and_then(|device| monitors.iter().find(|monitor| &monitor.device == device))
                    .map(|monitor| monitor.label())
                    .unwrap_or_else(|| "Системный (по умолчанию)".to_string());
                egui::ComboBox::from_label("Монитор для полного экрана")
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                selected_monitor.is_none(),
                                "Системный (по умолчанию)",
                            )
                            .clicked()
                        {
                            selected_monitor = None;
                            monitor_changed = true;
                        }
                        for monitor in &monitors {
                            let is_selected =
                                selected_monitor.as_deref() == Some(monitor.device.as_str());
                            if ui.selectable_label(is_selected, monitor.label()).clicked() {
                                selected_monitor = Some(monitor.device.clone());
                                monitor_changed = true;
                            }
                        }
                    });
                if monitor_changed {
                    self.settings.fullscreen_monitor = selected_monitor;
                    self.dirty = true;
                    if self.fullscreen {
                        self.exit_fullscreen(ctx);
                        self.reenter_fullscreen = true;
                    }
                }

                ui.add_space(6.0);
                ui.separator();
                ui.label("Связать видеофайлы с плеером (пункт «Открыть с помощью»):");
                ui.horizontal(|ui| {
                    if ui.button("Зарегистрировать").clicked() {
                        match crate::platform::associations::register() {
                            Ok(()) => log::info!("file associations registered"),
                            Err(err) => log::error!("file associations: {err}"),
                        }
                    }
                    if ui.button("Удалить связи").clicked() {
                        match crate::platform::associations::unregister() {
                            Ok(()) => log::info!("file associations removed"),
                            Err(err) => log::error!("file associations: {err}"),
                        }
                    }
                });

                ui.add_space(6.0);
                ui.separator();
                ui.label(
                    egui::RichText::new(&self.ffmpeg_info)
                        .monospace()
                        .size(11.0)
                        .color(TEXT_DIM),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "Настройки: {}",
                        crate::config::config_path().display()
                    ))
                    .size(10.0)
                    .color(TEXT_DIM),
                );
                if ui.button("Закрыть").clicked() {
                    self.show_settings = false;
                }
                if ui.button("Справка").clicked() {
                    self.show_settings = false;
                    self.show_help = true;
                }
            });
        if !open {
            self.show_settings = false;
        }
    }

    fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.dirty = true;
        self.apply_volume();
    }

    fn apply_volume(&mut self) {
        let volume = if self.muted { 0.0 } else { self.volume };
        self.player.set_volume(volume);
    }

    fn update_texture(&mut self, ctx: &egui::Context) {
        let Some(frame) = self.player.take_frame() else {
            return;
        };
        match frame.data {
            FrameData::Nv12 {
                y,
                uv,
                width,
                height,
                bt709,
                full_range,
            } => {
                self.texture_size = [width, height];
                if let (Some(yuv), Some(state)) = (&mut self.yuv, &self.render_state) {
                    yuv.upload(
                        &state.device,
                        &state.queue,
                        &y,
                        &uv,
                        width,
                        height,
                        bt709,
                        full_range,
                    );
                }
            }
            FrameData::Rgba {
                data,
                width,
                height,
            } => {
                self.texture_size = [width, height];
                if let Some(yuv) = &mut self.yuv {
                    yuv.reset();
                }
                let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &data);
                match &mut self.texture {
                    Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                    None => {
                        self.texture = Some(ctx.load_texture(
                            "video-frame",
                            image,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
            }
        }
    }

    fn process_input(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        let mut actions = Actions::default();
        let mut activity = false;

        ctx.input(|input| {
            activity = !input.events.is_empty() || input.pointer.delta() != egui::Vec2::ZERO;

            if input.key_pressed(egui::Key::Space) {
                actions.toggle_play = true;
            }
            let step = if input.modifiers.shift { 30.0 } else { 5.0 };
            if input.key_pressed(egui::Key::ArrowRight) {
                actions.seek_delta += step;
            }
            if input.key_pressed(egui::Key::ArrowLeft) {
                actions.seek_delta -= step;
            }
            if input.key_pressed(egui::Key::ArrowUp) {
                actions.volume_delta += 0.05;
            }
            if input.key_pressed(egui::Key::ArrowDown) {
                actions.volume_delta -= 0.05;
            }
            if input.key_pressed(egui::Key::F) || input.key_pressed(egui::Key::F11) {
                actions.toggle_fullscreen = true;
            }
            if input.modifiers.alt && input.key_pressed(egui::Key::Enter) {
                actions.toggle_fullscreen = true;
            }
            if input.key_pressed(egui::Key::Escape) {
                if self.show_help {
                    actions.close_help = true;
                } else if self.fullscreen {
                    actions.exit_fullscreen = true;
                }
            }
            if input.modifiers.command && input.key_pressed(egui::Key::O) {
                actions.open_dialog = true;
            }
            if input.key_pressed(egui::Key::N) || input.key_pressed(egui::Key::PageDown) {
                actions.next = true;
            }
            if input.key_pressed(egui::Key::P) || input.key_pressed(egui::Key::PageUp) {
                actions.previous = true;
            }
            if input.key_pressed(egui::Key::M) {
                actions.toggle_mute = true;
            }
            if input.key_pressed(egui::Key::R) {
                actions.cycle_repeat = true;
            }
            if input.key_pressed(egui::Key::L) {
                actions.toggle_playlist = true;
            }
            if input.key_pressed(egui::Key::F2) {
                actions.open_settings = true;
            }
            if input.key_pressed(egui::Key::F1) {
                actions.open_help = true;
            }
            if input.modifiers.command && input.key_pressed(egui::Key::Comma) {
                actions.open_settings = true;
            }
        });

        for dropped in ctx.input(|input| input.raw.dropped_files.clone()) {
            let path = dropped.path().to_path_buf();
            if path.is_dir() {
                self.open_folder(&path);
            } else {
                actions.open_path = Some(path);
            }
        }

        if activity {
            self.last_activity = Instant::now();
            self.controls_visible = true;
        }

        if let Some(path) = actions.open_path.take() {
            self.open_paths(vec![path]);
        }
        if actions.open_dialog {
            self.open_file_dialog();
        }
        if actions.open_folder {
            self.open_folder_dialog();
        }
        if actions.toggle_play {
            self.pending_pause_click = None;
            self.player.toggle_pause();
        }
        if actions.seek_delta != 0.0 {
            let target = (snap.position_ms as f64 / 1000.0 + actions.seek_delta).max(0.0);
            self.player.seek(target);
        }
        if actions.volume_delta != 0.0 {
            self.volume = (self.volume + actions.volume_delta).clamp(0.0, 1.0);
            if self.muted && actions.volume_delta > 0.0 {
                self.muted = false;
            }
            self.dirty = true;
            self.apply_volume();
        }
        if actions.toggle_mute {
            self.toggle_mute();
        }
        if actions.cycle_repeat {
            self.repeat = self.repeat.next();
        }
        if actions.toggle_playlist {
            self.show_playlist = !self.show_playlist;
            self.settings.show_playlist = self.show_playlist;
            self.dirty = true;
        }
        if actions.open_settings {
            self.monitors = window::list_monitors();
            self.show_settings = true;
        }
        if actions.open_help {
            self.show_help = !self.show_help;
        }
        if actions.close_help {
            self.show_help = false;
        }
        if actions.toggle_fullscreen {
            self.toggle_fullscreen(ctx);
        }
        if actions.exit_fullscreen {
            self.toggle_fullscreen(ctx);
        }
        if actions.next {
            self.next_track(true);
        }
        if actions.previous {
            if snap.position_ms > 3000 {
                self.player.seek(0.0);
            } else {
                self.advance_playlist(-1, true);
            }
        }

        self.update_auto_hide(ctx, snap);
    }

    fn update_auto_hide(&mut self, ctx: &egui::Context, _snap: &Snapshot) {
        let idle = self.last_activity.elapsed() > CONTROLS_IDLE;
        // Fullscreen is video-only: the transport bar and cursor show up only
        // while the user is moving the mouse or pressing keys.
        let want_controls = !self.fullscreen || !idle;
        self.controls_visible = want_controls;
        let want_cursor_hidden = self.fullscreen && !want_controls;
        if want_cursor_hidden != self.cursor_hidden {
            self.cursor_hidden = want_cursor_hidden;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!want_cursor_hidden));
        }
    }

    fn handle_end(&mut self, snap: &Snapshot) {
        if !snap.ended {
            self.end_handled = false;
            return;
        }
        if self.end_handled {
            return;
        }
        self.end_handled = true;
        match self.repeat {
            RepeatMode::Off => {}
            RepeatMode::One => {
                self.player.seek(0.0);
                self.player.play();
            }
            RepeatMode::All => {
                if self.playlist.len() <= 1 {
                    self.player.seek(0.0);
                    self.player.play();
                } else {
                    self.next_track(true);
                }
            }
        }
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        let mut open = true;
        egui::Window::new("Справка — fs_play")
            .open(&mut open)
            .resizable(true)
            .default_width(720.0)
            .default_height(640.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(690.0);
                        ui.heading(
                            egui::RichText::new("fs_play")
                                .size(24.0)
                                .strong(),
                        );
                        ui.label(format!(
                            "Версия {} · {}",
                            env!("CARGO_PKG_VERSION"),
                            self.ffmpeg_info
                        ));
                        ui.label(
                            "Видеоплеер для Windows 10/11 на Rust с полной поддержкой FFmpeg: \
                             видео и звук, аппаратное декодирование, плейлист, повтор, трей.",
                        );

                        help_section(ui, "Воспроизведение");
                        help_line(
                            ui,
                            "Контейнеры: MP4, MKV, AVI, MOV, WebM, WMV, FLV, TS/M2TS, OGV и всё, что открывает FFmpeg 9.1.",
                        );
                        help_line(
                            ui,
                            "Видео: H.264, HEVC (включая 10-бит), VP9, AV1, MPEG-2, VP8 и другие кодеки FFmpeg.",
                        );
                        help_line(
                            ui,
                            "Звук: AAC, MP3, AC3, FLAC, Opus, Vorbis, WAV. Аудиофайлы играются без видео (экран «АУДИО»).",
                        );
                        help_line(
                            ui,
                            "Аппаратное декодирование D3D11VA включается автоматически. Если драйвер не поддерживает профиль, плеер переходит на декодирование средствами CPU (видно в строке состояния).",
                        );
                        help_line(
                            ui,
                            "Видео синхронизируется по звуку; при отсутствии звуковой дорожки используются монотонные часы.",
                        );

                        help_section(ui, "Горячие клавиши");
                        help_key(ui, "Пробел / щелчок по видео", "пуск / пауза");
                        help_key(ui, "← / →", "перемотка −5 / +5 секунд");
                        help_key(ui, "Shift + ← / →", "перемотка −30 / +30 секунд");
                        help_key(ui, "↑ / ↓", "громкость");
                        help_key(ui, "M", "выключить / включить звук");
                        help_key(ui, "N или PageDown", "следующий файл");
                        help_key(ui, "P или PageUp", "предыдущий файл / в начало");
                        help_key(ui, "R", "режим повтора");
                        help_key(ui, "L", "плейлист");
                        help_key(ui, "F, F11, Alt+Enter", "полноэкранный режим");
                        help_key(ui, "Esc", "выйти из полноэкранного режима / закрыть справку");
                        help_key(ui, "Ctrl+O", "открыть файл");
                        help_key(ui, "F2 или Ctrl+,", "настройки");
                        help_key(ui, "F1", "эта справка");

                        help_section(ui, "Полный экран и монитор");
                        help_line(
                            ui,
                            "По умолчанию плеер запускается сразу в полноэкранном режиме — это можно отключить в настройках.",
                        );
                        help_line(
                            ui,
                            "В полноэкранном режиме отображается только видео: панель, плейлист и курсор скрыты. Они появляются при движении мыши или нажатии клавиш и снова исчезают.",
                        );
                        help_line(
                            ui,
                            "В настройках можно выбрать монитор для полноэкранного режима. Значение «Системный (по умолчанию)» использует монитор, на котором находится окно; новый монитор применяется сразу, даже в полноэкранном режиме.",
                        );

                        help_section(ui, "Плейлист и повтор");
                        help_line(
                            ui,
                            "Открыть файл — Ctrl+O или кнопка «Файл…»; открыть папку — «Папка…». Файлы и папки можно перетащить в окно.",
                        );
                        help_line(
                            ui,
                            "Повтор: выкл / всё / один. По умолчанию включён повтор одного файла.",
                        );
                        help_line(
                            ui,
                            "Кнопка «Плейлист» (L) показывает очередь; в ней же включается перемешивание.",
                        );
                        help_line(
                            ui,
                            "При повторе «всё» по окончании файла открывается следующий; «один» — файл начинается заново.",
                        );

                        help_section(ui, "Трей и закрытие");
                        help_line(
                            ui,
                            "Закрытие окна сворачивает плеер в трей. Щелчок по значку показывает или скрывает окно.",
                        );
                        help_line(
                            ui,
                            "Меню в трее: показать/скрыть, пауза, следующий файл, повтор, справка, выход.",
                        );
                        help_line(
                            ui,
                            "Работает только одна копия плеера. Повторный запуск передаёт файл уже открытому плееру или показывает его окно и завершается.",
                        );

                        help_section(ui, "Настройки (F2)");
                        help_line(ui, "Закрывать окно в трей — сворачивание вместо выхода.");
                        help_line(ui, "Запускать вместе с Windows — автозапуск для текущего пользователя.");
                        help_line(ui, "Аппаратное декодирование (D3D11VA) — можно отключить при проблемах с драйвером.");
                        help_line(ui, "Запускать сразу в полноэкранном режиме — включено по умолчанию.");
                        help_line(ui, "Монитор для полного экрана — выбор конкретного монитора.");
                        help_line(ui, "Ассоциации видеофайлов — добавляет плеер в «Открыть с помощью».");

                        help_section(ui, "Командная строка");
                        help_line(ui, "fs_play.exe \"D:\\video.mkv\" — открыть файл.");
                        help_line(ui, "--register / --unregister — добавить или удалить ассоциации.");
                        help_line(ui, "--autostart / --no-autostart — включить или выключить автозапуск.");

                        help_section(ui, "Где лежат настройки");
                        ui.label(
                            egui::RichText::new(crate::config::config_path().display().to_string())
                                .monospace()
                                .size(12.5),
                        );
                        help_line(
                            ui,
                            "Настройки сохраняются автоматически; размер окна запоминается в оконном режиме.",
                        );

                        help_section(ui, "Лицензии");
                        help_line(
                            ui,
                            "Код плеера распространяется по лицензии MIT.",
                        );
                        help_line(
                            ui,
                            "FFmpeg подключается динамически как внешние библиотеки под лицензией LGPL 2.1+; текст лицензии — LICENSE-FFmpeg.txt рядом с исполняемым файлом fs_play.exe.",
                        );

                        help_section(ui, "Если что-то не работает");
                        help_line(
                            ui,
                            "SmartScreen: исполняемый файл не подписан — «Подробнее» → «Выполнить в любом случае».",
                        );
                        help_line(
                            ui,
                            "Windows 11 не позволяет автоматически назначить приложение по умолчанию — используйте пункт «Открыть с помощью».",
                        );
                        help_line(
                            ui,
                            "Видео 4K воспроизводится с рывками: проверьте, что в строке состояния указан D3D11VA, и обновите драйвер видеокарты.",
                        );
                        help_line(
                            ui,
                            "Нет звука: проверьте громкость системы и устройства вывода; в строке состояния отображается аудиокодек.",
                        );

                        ui.add_space(10.0);
                        if ui.button("Закрыть").clicked() {
                            self.show_help = false;
                        }
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "Полная справка также устанавливается вместе с плеером (HELP.html).",
                            )
                            .size(11.0)
                            .color(TEXT_DIM),
                        );
                    });
            });
        if !open {
            self.show_help = false;
        }
    }

    fn video_area(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        let (response, painter) =
            ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        let rect = response.rect;
        painter.rect_filled(rect, 0.0, egui::Color32::BLACK);

        let painted = if self.texture_size[0] > 0 && self.texture_size[1] > 0 {
            let video_rect = fit_video_rect(rect, self.texture_size);
            if let Some(yuv) = &self.yuv
                && yuv.is_ready()
                && let Some(callback) = yuv.callback()
            {
                ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                    video_rect, callback,
                ));
                true
            } else if let Some(texture) = &self.texture {
                painter.image(
                    texture.id(),
                    video_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                true
            } else {
                false
            }
        } else {
            false
        };
        if !painted {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                match &snap.info {
                    Some(info) if info.width == 0 => audio_screen(ui, info, snap),
                    _ => welcome_screen(ui, &self.ffmpeg_info, snap),
                }
            });
        }

        if response.double_clicked() {
            self.pending_pause_click = None;
            self.toggle_fullscreen(ui.ctx());
        } else if response.clicked() && snap.info.is_some() {
            // Delay the pause so the first click of a double click does not
            // toggle playback before entering fullscreen.
            self.pending_pause_click = Some(Instant::now());
        }

        if snap.ended && snap.info.is_some() && self.repeat == RepeatMode::Off {
            let center = rect.center();
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                "Конец",
                egui::FontId::proportional(42.0),
                egui::Color32::from_rgb(230, 233, 240),
            );
            let button_rect = egui::Rect::from_center_size(
                center + egui::vec2(0.0, 52.0),
                egui::vec2(220.0, 40.0),
            );
            if ui
                .put(button_rect, egui::Button::new("Смотреть снова"))
                .clicked()
            {
                self.player.seek(0.0);
                self.player.play();
            }
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        ui.horizontal(|ui| {
            let play_label = if snap.paused {
                "Пуск"
            } else {
                "Пауза"
            };
            if ui.button(play_label).clicked() {
                self.player.toggle_pause();
            }
            if ui.button("Файл…").clicked() {
                self.open_file_dialog();
            }
            if ui.button("Папка…").clicked() {
                self.open_folder_dialog();
            }

            let duration = snap.duration_ms as f64 / 1000.0;
            let position = self.seek_drag.unwrap_or(snap.position_ms as f64 / 1000.0);
            ui.label(
                egui::RichText::new(format!(
                    "{} / {}",
                    format_time(position),
                    format_time(duration)
                ))
                .monospace()
                .size(13.0),
            );

            let repeat = self.repeat;
            if ui.button(repeat.label()).clicked() {
                self.repeat = repeat.next();
                self.dirty = true;
                if let Some(tray) = &self.tray {
                    tray.set_repeat(self.repeat.as_str());
                }
            }

            if ui
                .selectable_label(self.show_playlist, "Плейлист")
                .clicked()
            {
                self.show_playlist = !self.show_playlist;
                self.settings.show_playlist = self.show_playlist;
                self.dirty = true;
            }

            if ui.button("Настройки").clicked() {
                self.show_settings = true;
            }
            if ui.button("?").on_hover_text("Справка (F1)").clicked() {
                self.show_help = true;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let fs_label = if self.fullscreen {
                    "Свернуть"
                } else {
                    "Полный экран"
                };
                if ui.button(fs_label).clicked() {
                    self.toggle_fullscreen(ui.ctx());
                }

                let mute_label = if self.muted { "🔇" } else { "🔊" };
                if ui.button(mute_label).clicked() {
                    self.toggle_mute();
                }
                let mut volume = self.volume;
                ui.spacing_mut().slider_width = 110.0;
                if ui
                    .add(
                        egui::Slider::new(&mut volume, 0.0..=1.0)
                            .show_value(false)
                            .step_by(0.01),
                    )
                    .changed()
                {
                    self.volume = volume;
                    if self.volume > 0.0 {
                        self.muted = false;
                    }
                    self.apply_volume();
                }

                if let Some(info) = &snap.info {
                    let details = if info.width == 0 {
                        format!("аудио · {}", info.codec)
                    } else {
                        let decoder = if snap.hardware { "D3D11VA" } else { "CPU" };
                        format!(
                            "{}×{} · {} · {:.0} fps · {decoder}",
                            info.width, info.height, info.codec, info.fps
                        )
                    };
                    ui.label(egui::RichText::new(details).size(12.0).color(TEXT_DIM));
                }
            });
        });

        ui.horizontal(|ui| {
            let duration = (snap.duration_ms as f64 / 1000.0).max(0.0);
            let mut value = self.seek_drag.unwrap_or(snap.position_ms as f64 / 1000.0);
            ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(120.0);
            let response = ui.add_enabled(
                duration > 0.0,
                egui::Slider::new(&mut value, 0.0..=duration).show_value(false),
            );
            if response.drag_started() || response.dragged() {
                self.seek_drag = Some(value);
            }
            if response.drag_stopped() || response.clicked() {
                self.player.seek(value);
                self.seek_drag = None;
            }
        });

        if let Some(error) = &snap.error {
            ui.label(
                egui::RichText::new(error)
                    .size(13.0)
                    .color(egui::Color32::from_rgb(235, 110, 110)),
            );
        }
    }

    fn playlist_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong("Плейлист");
            if self.shuffle {
                if ui.button("Перемешать: вкл").clicked() {
                    self.shuffle = false;
                    self.dirty = true;
                }
            } else if ui.button("Перемешать: выкл").clicked() {
                self.shuffle = true;
                self.dirty = true;
            }
        });
        ui.separator();
        let mut play: Option<usize> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, path) in self.playlist.iter().enumerate() {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    let is_current = index == self.current;
                    let label = egui::RichText::new(format!("{}. {}", index + 1, name))
                        .size(13.0)
                        .color(if is_current {
                            egui::Color32::from_rgb(120, 190, 255)
                        } else {
                            TEXT_DIM
                        });
                    let response = ui.selectable_label(is_current, label);
                    if response.clicked() {
                        play = Some(index);
                    }
                    response.on_hover_text(path.display().to_string());
                }
                if self.playlist.is_empty() {
                    ui.label(
                        egui::RichText::new("Список пуст. Откройте файл или папку.")
                            .size(12.0)
                            .color(TEXT_DIM),
                    );
                }
            });
        if let Some(index) = play {
            self.play_index(index);
        }
    }
}

impl eframe::App for PlayerApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_window_style(frame);
        if self.pending_fullscreen {
            self.pending_fullscreen = false;
            self.enter_fullscreen(&ctx);
        }
        if self.reenter_fullscreen {
            self.reenter_fullscreen = false;
            self.enter_fullscreen(&ctx);
        }
        self.update_texture(&ctx);
        let snap = self.player.snapshot();
        self.process_input(&ctx, &snap);
        self.poll_ipc(&ctx);
        self.poll_tray(&ctx, &snap);
        self.handle_end(&snap);
        self.sync_power(&snap);

        if let Some(info) = &snap.info {
            let index = if self.playlist.len() > 1 {
                format!(" [{}/{}]", self.current + 1, self.playlist.len())
            } else {
                String::new()
            };
            let title = format!("{}{index} — {APP_NAME}", info.title);
            if title != self.window_title {
                self.window_title = title.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
            }
        }

        if self.show_playlist && !self.fullscreen {
            egui::Panel::right("playlist")
                .resizable(true)
                .default_size(260.0)
                .frame(
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(16, 17, 21))
                        .inner_margin(egui::Margin::symmetric(10, 8)),
                )
                .show(ui, |ui| self.playlist_panel(ui));
        }

        if self.controls_visible {
            egui::Panel::bottom("controls")
                .frame(
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(17, 18, 23))
                        .inner_margin(egui::Margin::symmetric(10, 8)),
                )
                .show(ui, |ui| self.controls(ui, &snap));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG))
            .show(ui, |ui| self.video_area(ui, &snap));

        self.settings_window(&ctx);
        self.help_window(&ctx);

        self.capture_window_geometry(&ctx);
        self.handle_close_request(&ctx);
        self.sync_tray(&snap);
        self.maybe_autosave(&ctx);

        if let Some(at) = self.pending_pause_click
            && at.elapsed() >= Duration::from_millis(300)
        {
            self.pending_pause_click = None;
            self.player.toggle_pause();
        }

        if let Some(at) = self.restore_at
            && Instant::now() >= at
            && !self.fullscreen
        {
            self.restore_at = None;
            if let (Some(hwnd), Some(rect)) = (self.hwnd, self.restore_rect.take()) {
                window::set_window_rect(hwnd, rect);
            }
        }

        let repaint = if !self.window_visible {
            Duration::from_millis(250)
        } else if snap.info.is_some() && !snap.paused && !snap.ended {
            Duration::from_millis(4)
        } else {
            Duration::from_millis(100)
        };
        ctx.request_repaint_after(repaint);
    }
}

fn is_media(path: &Path) -> bool {
    path.extension()
        .map(|ext| {
            let ext = ext.to_string_lossy().to_lowercase();
            MEDIA_EXTENSIONS.contains(&ext.as_str())
        })
        .unwrap_or(false)
}

fn random_index(len: usize) -> usize {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0);
    nanos % len.max(1)
}

fn fit_video_rect(area: egui::Rect, size: [usize; 2]) -> egui::Rect {
    let video_aspect = size[0] as f32 / size[1].max(1) as f32;
    let area_aspect = area.width() / area.height().max(1.0);
    let dims = if area_aspect > video_aspect {
        egui::vec2(area.height() * video_aspect, area.height())
    } else {
        egui::vec2(area.width(), area.width() / video_aspect)
    };
    egui::Rect::from_center_size(area.center(), dims)
}

fn audio_screen(ui: &mut egui::Ui, info: &crate::playback::MediaInfo, snap: &Snapshot) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.26);
        ui.label(
            egui::RichText::new("АУДИО")
                .size(18.0)
                .color(TEXT_DIM)
                .strong(),
        );
        ui.add_space(8.0);
        ui.heading(
            egui::RichText::new(&info.title)
                .size(34.0)
                .strong()
                .color(egui::Color32::from_rgb(235, 238, 245)),
        );
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(format!(
                "{} · {} / {}",
                info.codec,
                format_time(snap.position_ms as f64 / 1000.0),
                format_time(snap.duration_ms as f64 / 1000.0)
            ))
            .monospace()
            .size(13.0)
            .color(TEXT_DIM),
        );
        ui.add_space(22.0);
        ui.label(
            egui::RichText::new("Пробел — пуск/пауза · ←/→ — ±5 с · F — полноэкранный режим")
                .size(12.0)
                .color(TEXT_DIM),
        );
    });
}

fn welcome_screen(ui: &mut egui::Ui, ffmpeg_info: &str, snap: &Snapshot) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.28);
        ui.heading(
            egui::RichText::new(APP_NAME)
                .size(40.0)
                .strong()
                .color(egui::Color32::from_rgb(235, 238, 245)),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Перетащите видео или папку в окно либо нажмите Ctrl+O")
                .size(15.0)
                .color(TEXT_DIM),
        );
        ui.add_space(22.0);
        ui.label(
            egui::RichText::new(ffmpeg_info)
                .monospace()
                .size(12.0)
                .color(egui::Color32::from_rgb(110, 190, 130)),
        );

        if snap.info.is_none() && snap.error.is_none() {
            ui.add_space(18.0);
            ui.label(
                egui::RichText::new(
                    "Пробел — пуск/пауза · ←/→ — ±5 с · N/P — файлы · R — повтор · L — плейлист · F — полноэкранный режим",
                )
                .size(12.0)
                .color(TEXT_DIM),
            );
        }
    });
}

fn help_section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.heading(egui::RichText::new(title).size(17.0));
    ui.add_space(2.0);
}

fn help_line(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(format!("• {text}")).size(13.0));
}

fn help_key(ui: &mut egui::Ui, key: &str, description: &str) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [235.0, 18.0],
            egui::Label::new(egui::RichText::new(key).monospace().size(12.5)),
        );
        ui.label(egui::RichText::new(description).size(13.0));
    });
}

fn format_time(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn configure_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = egui::Color32::from_rgb(11, 12, 15);
    visuals.window_fill = egui::Color32::from_rgb(20, 21, 26);
    visuals.override_text_color = Some(egui::Color32::from_rgb(226, 230, 238));
    visuals.selection.bg_fill = egui::Color32::from_rgb(43, 116, 214);
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.interact_size.y = 26.0;
    });
}
