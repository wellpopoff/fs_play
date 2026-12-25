use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui::Color32;
use eframe::egui_wgpu;

use crate::config::Settings;
use crate::platform::tray::{Tray, TrayAction};
use crate::platform::window::{self, MonitorInfo};
use crate::playback::{FrameData, Player, Snapshot};
use crate::ui::theme::{
    self, ACCENT, ACCENT_LIGHT, ACCENT_STRONG, ACCENT_TINT, BG, BG_DEEP, BORDER, DANGER, ON_ACCENT,
    SUCCESS, SURFACE, SURFACE_2, TEXT, TEXT_DIM, TEXT_FAINT, body_font, heading_font, mono_font,
};
use crate::ui::widgets::{
    badge, card_frame, chip_button, glass_frame, icon_button, key_cap, modal_frame, primary_button,
    primary_icon_button, secondary_button, seek_bar, toggle_row, volume_slider,
};
use crate::ui_icons::UiIcons;
use crate::video_renderer::YuvRenderer;

pub const APP_NAME: &str = "fs_play";

const CONTROLS_IDLE: Duration = Duration::from_millis(2500);
const APP_ICON: &[u8] = include_bytes!("../assets/icons/app-64.rgba");
const KIOSK_CLIP_INSET: i32 = 3;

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
            .with_min_inner_size([720.0, 420.0])
            .with_icon(egui::IconData {
                rgba: APP_ICON.to_vec(),
                width: 64,
                height: 64,
            });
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
    icons: UiIcons,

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
    kiosk: bool,
    last_kiosk_clip: Instant,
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
    open_settings: bool,
    open_help: bool,
    close_help: bool,
    close_settings: bool,
    exit_kiosk: bool,
}

impl PlayerApp {
    fn new(
        ctx: &egui::Context,
        ffmpeg_info: String,
        open_path: Option<PathBuf>,
        settings: Settings,
        incoming: Receiver<String>,
    ) -> Self {
        theme::configure(ctx);
        let player = Player::new();
        let repeat = RepeatMode::from_str(&settings.repeat);
        let kiosk = settings.kiosk_mode;
        let start_fullscreen = settings.start_fullscreen || kiosk;
        let tray = Tray::new();
        let icons = UiIcons::new(ctx);
        let mut app = Self {
            player,
            ffmpeg_info,
            render_state: None,
            yuv: None,
            texture: None,
            texture_size: [0, 0],
            icons,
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
            kiosk,
            last_kiosk_clip: Instant::now(),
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
        if app.kiosk
            && let Some(tray) = &app.tray
        {
            tray.set_visible(false);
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
        self.seek_drag = None;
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
        if self.kiosk {
            return;
        }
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
            // Keep the original windowed rectangle when re-entering fullscreen
            // (for example after switching the fullscreen monitor).
            if self.restore_rect.is_none() {
                self.restore_rect = window::window_rect(hwnd);
            }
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

    fn enter_kiosk(&mut self, ctx: &egui::Context) {
        self.kiosk = true;
        self.settings.kiosk_mode = true;
        self.dirty = true;
        self.show_settings = false;
        self.show_help = false;
        self.pending_pause_click = None;
        self.seek_drag = None;
        if let Some(tray) = &self.tray {
            tray.set_visible(false);
        }
        if !self.fullscreen {
            self.enter_fullscreen(ctx);
        }
        self.controls_visible = false;
        self.cursor_hidden = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
        if let Some(hwnd) = self.hwnd {
            window::clip_cursor_to_window_monitor(hwnd, KIOSK_CLIP_INSET);
            self.last_kiosk_clip = Instant::now();
        }
        window::ensure_cursor_hidden();
    }

    fn exit_kiosk(&mut self, ctx: &egui::Context) {
        if !self.kiosk {
            return;
        }
        self.kiosk = false;
        self.settings.kiosk_mode = false;
        self.dirty = true;
        self.pending_pause_click = None;
        self.seek_drag = None;
        window::release_cursor_clip();
        window::release_cursor_hide();
        if let Some(tray) = &self.tray {
            tray.set_visible(true);
        }
        if self.fullscreen {
            self.exit_fullscreen(ctx);
        } else {
            self.controls_visible = true;
            self.cursor_hidden = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(true));
        }
        self.last_activity = Instant::now();
        // Persist the disabled kiosk flag and playback options immediately, but
        // let the regular autosave capture the restored window geometry after
        // winit reports it.
        self.settings.volume = self.volume;
        self.settings.muted = self.muted;
        self.settings.repeat = self.repeat.as_str().to_string();
        self.settings.shuffle = self.shuffle;
        self.settings.show_playlist = self.show_playlist;
        self.settings.save();
    }

    fn enforce_kiosk(&mut self, ctx: &egui::Context) {
        if !self.kiosk {
            return;
        }
        if !self.fullscreen {
            self.enter_fullscreen(ctx);
        }
        self.controls_visible = false;
        if !self.cursor_hidden {
            self.cursor_hidden = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
        }
        window::ensure_cursor_hidden();
        if let Some(hwnd) = self.hwnd
            && self.last_kiosk_clip.elapsed() > Duration::from_millis(400)
        {
            window::clip_cursor_to_window_monitor(hwnd, KIOSK_CLIP_INSET);
            self.last_kiosk_clip = Instant::now();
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
        if self.kiosk {
            while self.ipc.try_recv().is_ok() {}
            return;
        }
        while let Ok(message) = self.ipc.try_recv() {
            let (request_kiosk, message) = match message.strip_prefix("kiosk\n") {
                Some(rest) => (true, rest.to_string()),
                None => (false, message),
            };
            if message == "show" {
                self.show_window(ctx);
            } else {
                let path = PathBuf::from(&message);
                if path.is_dir() {
                    self.open_folder(&path);
                    self.show_window(ctx);
                } else if path.is_file() {
                    self.open_paths(vec![path]);
                    self.show_window(ctx);
                }
            }
            if request_kiosk && !self.kiosk {
                self.enter_kiosk(ctx);
            }
        }
    }

    fn poll_tray(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        let Some(tray) = &self.tray else {
            return;
        };
        let actions = tray.poll();
        if self.kiosk {
            return;
        }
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
        if self.fullscreen || self.restore_at.is_some() {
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
            && self.restore_at.is_none()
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
        if self.kiosk && !self.allow_exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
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
        if self.kiosk {
            return;
        }
        window::release_cursor_clip();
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
        let mut close = false;
        let mut enter_kiosk_now = false;
        let modal = egui::Modal::new(egui::Id::unique("settings_modal"))
            .backdrop_color(egui::Color32::from_black_alpha(150))
            .frame(modal_frame())
            .show(ctx, |ui| {
                ui.set_width(470.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new((
                        self.icons.settings.id(),
                        egui::vec2(22.0, 22.0),
                    )));
                    ui.label(
                        egui::RichText::new("Настройки")
                            .font(heading_font(22.0))
                            .color(TEXT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_button(ui, "Закрыть", None).clicked() {
                            close = true;
                        }
                    });
                });
                ui.label(
                    egui::RichText::new("Поведение, воспроизведение и интеграция с Windows")
                        .font(body_font(12.5))
                        .color(TEXT_DIM),
                );
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height(580.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        card_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("ПОВЕДЕНИЕ")
                                    .font(body_font(10.5))
                                    .color(ACCENT_LIGHT),
                            );
                            ui.add_space(2.0);
                            let mut close_to_tray = self.settings.close_to_tray;
                            if toggle_row(
                                ui,
                                "Закрывать окно в трей",
                                "Сворачивать окно вместо выхода из программы",
                                &mut close_to_tray,
                            ) {
                                self.settings.close_to_tray = close_to_tray;
                                self.dirty = true;
                            }
                            let mut autostart = self.settings.autostart;
                            if toggle_row(
                                ui,
                                "Запускать вместе с Windows",
                                "Автозапуск для текущего пользователя",
                                &mut autostart,
                            ) {
                                if crate::config::set_autostart(autostart) {
                                    self.settings.autostart = autostart;
                                    self.dirty = true;
                                } else {
                                    ui.label(
                                        egui::RichText::new("Не удалось изменить автозапуск")
                                            .font(body_font(12.0))
                                            .color(DANGER),
                                    );
                                }
                            }
                        });
                        ui.add_space(10.0);

                        card_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("КИОСК-РЕЖИМ")
                                    .font(body_font(10.5))
                                    .color(ACCENT_LIGHT),
                            );
                            ui.add_space(2.0);
                            let mut kiosk_mode = self.settings.kiosk_mode;
                            if toggle_row(
                                ui,
                                "Режим киоска",
                                "Полный экран без управления; выход — Esc",
                                &mut kiosk_mode,
                            ) {
                                self.settings.kiosk_mode = kiosk_mode;
                                self.dirty = true;
                                if kiosk_mode {
                                    enter_kiosk_now = true;
                                    close = true;
                                }
                            }
                        });
                        ui.add_space(10.0);

                        card_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("ВОСПРОИЗВЕДЕНИЕ")
                                    .font(body_font(10.5))
                                    .color(ACCENT_LIGHT),
                            );
                            ui.add_space(2.0);
                            let mut hardware = self.settings.hardware_decoding;
                            if toggle_row(
                                ui,
                                "Аппаратное декодирование (D3D11VA)",
                                "Если кодек недоступен, используется CPU",
                                &mut hardware,
                            ) {
                                self.settings.hardware_decoding = hardware;
                                self.player.set_hardware_decoding(hardware);
                                self.dirty = true;
                            }
                            let mut start_fullscreen = self.settings.start_fullscreen;
                            if toggle_row(
                                ui,
                                "Запускать сразу в полноэкранном режиме",
                                "Только видео; панель появляется при движении мыши",
                                &mut start_fullscreen,
                            ) {
                                self.settings.start_fullscreen = start_fullscreen;
                                self.dirty = true;
                            }
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new("Монитор для полноэкранного режима")
                                    .font(body_font(12.5))
                                    .color(TEXT_DIM),
                            );
                            let mut selected_monitor = self.settings.fullscreen_monitor.clone();
                            let monitors = self.monitors.clone();
                            let current_label = selected_monitor
                                .as_ref()
                                .and_then(|device| {
                                    monitors.iter().find(|monitor| &monitor.device == device)
                                })
                                .map(|monitor| monitor.label())
                                .unwrap_or_else(|| "Системный (по умолчанию)".to_string());
                            egui::ComboBox::from_id_salt("fullscreen_monitor")
                                .width(ui.available_width())
                                .selected_text(current_label)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut selected_monitor,
                                        None,
                                        "Системный (по умолчанию)",
                                    );
                                    for monitor in &monitors {
                                        ui.selectable_value(
                                            &mut selected_monitor,
                                            Some(monitor.device.clone()),
                                            monitor.label(),
                                        );
                                    }
                                });
                            if selected_monitor != self.settings.fullscreen_monitor {
                                self.settings.fullscreen_monitor = selected_monitor;
                                self.dirty = true;
                                if self.fullscreen {
                                    self.exit_fullscreen(ctx);
                                    self.reenter_fullscreen = true;
                                }
                            }
                        });
                        ui.add_space(10.0);

                        card_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("ИНТЕГРАЦИЯ С WINDOWS")
                                    .font(body_font(10.5))
                                    .color(ACCENT_LIGHT),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "Связать видеофайлы с плеером (пункт «Открыть с помощью»)",
                                )
                                .font(body_font(12.5))
                                .color(TEXT_DIM),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if primary_button(ui, "Зарегистрировать", None).clicked()
                                {
                                    match crate::platform::associations::register() {
                                        Ok(()) => log::info!("file associations registered"),
                                        Err(err) => log::error!("file associations: {err}"),
                                    }
                                }
                                if secondary_button(ui, "Удалить связи", None).clicked()
                                {
                                    match crate::platform::associations::unregister() {
                                        Ok(()) => log::info!("file associations removed"),
                                        Err(err) => log::error!("file associations: {err}"),
                                    }
                                }
                            });
                        });
                        ui.add_space(10.0);

                        card_frame().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new("О ПРОГРАММЕ")
                                    .font(body_font(10.5))
                                    .color(ACCENT_LIGHT),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(&self.ffmpeg_info)
                                    .font(mono_font(11.0))
                                    .color(TEXT_DIM),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "Настройки: {}",
                                    crate::config::config_path().display()
                                ))
                                .font(body_font(10.5))
                                .color(TEXT_FAINT),
                            );
                        });
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if secondary_button(ui, "Справка", None).clicked() {
                        self.show_settings = false;
                        self.show_help = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, "Готово", None).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if modal.backdrop_response.clicked() {
            close = true;
        }
        if enter_kiosk_now {
            self.show_settings = false;
            self.enter_kiosk(ctx);
        } else if close {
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
            let kiosk = self.kiosk;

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
            if input.key_pressed(egui::Key::Escape) {
                if kiosk {
                    actions.exit_kiosk = true;
                } else if self.show_settings {
                    actions.close_settings = true;
                } else if self.show_help {
                    actions.close_help = true;
                } else if self.fullscreen {
                    actions.exit_fullscreen = true;
                }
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
            if !kiosk {
                if input.key_pressed(egui::Key::F) || input.key_pressed(egui::Key::F11) {
                    actions.toggle_fullscreen = true;
                }
                if input.modifiers.alt && input.key_pressed(egui::Key::Enter) {
                    actions.toggle_fullscreen = true;
                }
                if input.modifiers.command && input.key_pressed(egui::Key::O) {
                    actions.open_dialog = true;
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
            }
        });

        if !self.kiosk && !ctx.input(|input| input.raw.dropped_files.is_empty()) {
            let dropped: Vec<PathBuf> = ctx.input(|input| {
                input
                    .raw
                    .dropped_files
                    .iter()
                    .map(|file| file.path().to_path_buf())
                    .collect()
            });
            if let Some(folder) = dropped.iter().find(|path| path.is_dir()) {
                self.open_folder(folder);
            }
            let files: Vec<PathBuf> = dropped.into_iter().filter(|path| !path.is_dir()).collect();
            if !files.is_empty() {
                self.open_paths(files);
            }
        }

        if activity {
            self.last_activity = Instant::now();
            if !self.kiosk {
                self.controls_visible = true;
            }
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
            self.dirty = true;
            if let Some(tray) = &self.tray {
                tray.set_repeat(self.repeat.as_str());
            }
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
        if actions.close_settings {
            self.show_settings = false;
        }
        if actions.exit_kiosk {
            self.exit_kiosk(ctx);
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
        if self.kiosk {
            self.controls_visible = false;
            if !self.cursor_hidden {
                self.cursor_hidden = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(false));
            }
            return;
        }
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
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("help_modal"))
            .backdrop_color(egui::Color32::from_black_alpha(150))
            .frame(modal_frame())
            .show(ctx, |ui| {
                ui.set_width(700.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new((
                        self.icons.help.id(),
                        egui::vec2(22.0, 22.0),
                    )));
                    ui.label(
                        egui::RichText::new("Справка — fs_play")
                            .font(heading_font(22.0))
                            .color(TEXT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_button(ui, "Закрыть", None).clicked() {
                            close = true;
                        }
                    });
                });
                ui.label(
                    egui::RichText::new(format!(
                        "Версия {} · {}",
                        env!("CARGO_PKG_VERSION"),
                        self.ffmpeg_info
                    ))
                    .font(body_font(11.5))
                    .color(TEXT_FAINT),
                );
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height(560.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(680.0);
                        help_card(ui, "О плеере", |ui| {
                            help_line(
                                ui,
                                "fs_play — видеоплеер для Windows 10/11 на Rust с полной поддержкой FFmpeg: видео и звук, аппаратное декодирование, плейлист, повтор, трей.",
                            );
                        });

                        help_card(ui, "Воспроизведение", |ui| {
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
                                "Звук: AAC, MP3, AC3, FLAC, Opus, Vorbis, WAV. Аудиофайлы воспроизводятся без видео (экран «АУДИО»).",
                            );
                            help_line(
                                ui,
                                "Аппаратное декодирование D3D11VA включается автоматически. Если драйвер не поддерживает профиль, плеер переходит на декодирование средствами CPU (видно в строке состояния).",
                            );
                            help_line(
                                ui,
                                "Видео синхронизируется по звуку; при отсутствии звуковой дорожки используются монотонные часы.",
                            );
                        });

                        help_card(ui, "Горячие клавиши", |ui| {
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
                            help_key(ui, "Esc", "выйти из полноэкранного режима / закрыть окно");
                            help_key(ui, "Ctrl+O", "открыть файл");
                            help_key(ui, "F2 или Ctrl+,", "настройки");
                            help_key(ui, "F1", "эта справка");
                        });

                        help_card(ui, "Полный экран и монитор", |ui| {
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
                        });

                        help_card(ui, "Режим киоска", |ui| {
                            help_line(
                                ui,
                                "Включается переключателем «Режим киоска» в настройках или параметром --kiosk.",
                            );
                            help_line(
                                ui,
                                "Плеер работает в полноэкранном режиме: панель управления, плейлист, курсор и значок в трее скрыты.",
                            );
                            help_line(
                                ui,
                                "Мышь, касания и перетаскивание файлов не управляют плеером; клавиши воспроизведения работают, Esc — выход из режима.",
                            );
                            help_line(
                                ui,
                                "Закрытие окна и Alt+F4 игнорируются; курсор ограничен экраном с отступом от краёв, поэтому горячие углы Windows не срабатывают.",
                            );
                        });

                        help_card(ui, "Плейлист и повтор", |ui| {
                            help_line(
                                ui,
                                "Открыть файл — Ctrl+O или кнопка с иконкой файла; открыть папку — кнопка с иконкой папки. Файлы и папки можно перетащить в окно.",
                            );
                            help_line(
                                ui,
                                "Повтор: выкл / всё / один. По умолчанию включён повтор одного файла.",
                            );
                            help_line(
                                ui,
                                "Кнопка с иконкой списка (L) показывает очередь; рядом включается перемешивание.",
                            );
                            help_line(
                                ui,
                                "При повторе «всё» по окончании файла открывается следующий; «один» — файл начинается заново.",
                            );
                        });

                        help_card(ui, "Трей и закрытие", |ui| {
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
                        });

                        help_card(ui, "Настройки (F2)", |ui| {
                            help_line(ui, "Закрывать окно в трей — сворачивание вместо выхода.");
                            help_line(
                                ui,
                                "Запускать вместе с Windows — автозапуск для текущего пользователя.",
                            );
                            help_line(
                                ui,
                                "Аппаратное декодирование (D3D11VA) — можно отключить при проблемах с драйвером.",
                            );
                            help_line(
                                ui,
                                "Запускать сразу в полноэкранном режиме — включено по умолчанию.",
                            );
                            help_line(
                                ui,
                                "Монитор для полноэкранного режима — выбор конкретного монитора.",
                            );
                            help_line(
                                ui,
                                "Режим киоска — полноэкранное видео без управления; выход — Esc.",
                            );
                            help_line(
                                ui,
                                "Ассоциации видеофайлов — добавляет плеер в «Открыть с помощью».",
                            );
                        });

                        help_card(ui, "Командная строка", |ui| {
                            help_line(ui, "fs_play.exe \"D:\\video.mkv\" — открыть файл.");
                            help_line(
                                ui,
                                "--register / --unregister — добавить или удалить ассоциации.",
                            );
                            help_line(
                                ui,
                                "--autostart / --no-autostart — включить или выключить автозапуск.",
                            );
                            help_line(ui, "--kiosk — запустить сразу в режиме киоска.");
                        });

                        help_card(ui, "Где лежат настройки", |ui| {
                            ui.label(
                                egui::RichText::new(crate::config::config_path().display().to_string())
                                    .font(mono_font(12.0))
                                    .color(ACCENT_LIGHT),
                            );
                            help_line(
                                ui,
                                "Настройки сохраняются автоматически; размер окна запоминается в оконном режиме.",
                            );
                        });

                        help_card(ui, "Лицензии", |ui| {
                            help_line(ui, "Код плеера распространяется по лицензии MIT.");
                            help_line(
                                ui,
                                "FFmpeg подключается динамически как внешние библиотеки под лицензией LGPL 2.1+; текст лицензии — LICENSE-FFmpeg.txt рядом с исполняемым файлом fs_play.exe.",
                            );
                        });

                        help_card(ui, "Если что-то не работает", |ui| {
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
                        });
                    });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(
                            "Полная справка также устанавливается вместе с плеером (HELP.html).",
                        )
                        .font(body_font(11.0))
                        .color(TEXT_FAINT),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, "Понятно", None).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if modal.backdrop_response.clicked() {
            close = true;
        }
        if close {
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
            let mut action = WelcomeAction::None;
            let icons = &self.icons;
            let show_audio = matches!(&snap.info, Some(info) if info.width == 0);
            if !self.kiosk || show_audio {
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    match &snap.info {
                        Some(info) if info.width == 0 => {
                            audio_screen(ui, info, snap, icons, self.kiosk)
                        }
                        _ => {
                            action = welcome_screen(ui, &self.ffmpeg_info, snap, icons);
                        }
                    }
                });
            }
            match action {
                WelcomeAction::OpenFile => self.open_file_dialog(),
                WelcomeAction::OpenFolder => self.open_folder_dialog(),
                WelcomeAction::None => {}
            }
        }

        if !self.kiosk {
            if response.double_clicked() {
                self.pending_pause_click = None;
                self.toggle_fullscreen(ui.ctx());
            } else if response.clicked() && snap.info.is_some() {
                // Delay the pause so the first click of a double click does not
                // toggle playback before entering fullscreen.
                self.pending_pause_click = Some(Instant::now());
            }
        }

        if !self.kiosk && snap.ended && snap.info.is_some() && self.repeat == RepeatMode::Off {
            let center = rect.center();
            painter.rect_filled(rect, 0.0, Color32::from_black_alpha(155));
            let card = egui::Rect::from_center_size(center, egui::vec2(390.0, 200.0));
            painter.rect_filled(card, egui::CornerRadius::same(18), SURFACE);
            painter.rect_stroke(
                card,
                egui::CornerRadius::same(18),
                egui::Stroke::new(1.0, BORDER),
                egui::StrokeKind::Inside,
            );
            painter.text(
                center + egui::vec2(0.0, -40.0),
                egui::Align2::CENTER_CENTER,
                "Конец",
                heading_font(28.0),
                TEXT,
            );
            if let Some(info) = &snap.info {
                let shown = ellipsize(ui, &info.title, body_font(12.5), 310.0);
                painter.text(
                    center + egui::vec2(0.0, -4.0),
                    egui::Align2::CENTER_CENTER,
                    shown,
                    body_font(12.5),
                    TEXT_DIM,
                );
            }
            let button_rect = egui::Rect::from_center_size(
                center + egui::vec2(0.0, 48.0),
                egui::vec2(210.0, 40.0),
            );
            if ui
                .put(
                    button_rect,
                    egui::Button::image_and_text(
                        egui::Image::new((self.icons.replay.id(), egui::vec2(16.0, 16.0))),
                        "Смотреть снова",
                    )
                    .fill(ACCENT_STRONG)
                    .stroke(egui::Stroke::new(1.0, ACCENT)),
                )
                .clicked()
            {
                self.player.seek(0.0);
                self.player.play();
            }
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui, snap: &Snapshot) {
        glass_frame().show(ui, |ui| {
            let duration = (snap.duration_ms as f64 / 1000.0).max(0.0);
            let position = self.seek_drag.unwrap_or(snap.position_ms as f64 / 1000.0);
            let (response, new_value) = seek_bar(ui, position, duration);
            if let Some(value) = new_value {
                if response.dragged() || response.drag_started() {
                    self.seek_drag = Some(value);
                } else if response.clicked() {
                    self.player.seek(value);
                    self.seek_drag = None;
                }
            }
            if response.drag_stopped()
                && let Some(value) = self.seek_drag.take()
            {
                self.player.seek(value);
            }

            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let (play_icon, play_tip) = if snap.paused {
                    (&self.icons.play, "Пуск (Пробел)")
                } else {
                    (&self.icons.pause, "Пауза (Пробел)")
                };
                if primary_icon_button(ui, play_icon, play_tip).clicked() {
                    self.player.toggle_pause();
                }
                if icon_button(
                    ui,
                    &self.icons.previous,
                    "Предыдущий файл / в начало (P)",
                    false,
                )
                .clicked()
                {
                    if snap.position_ms > 3000 {
                        self.player.seek(0.0);
                    } else {
                        self.advance_playlist(-1, true);
                    }
                }
                if icon_button(ui, &self.icons.next, "Следующий файл (N)", false).clicked()
                {
                    self.next_track(true);
                }

                ui.add_space(2.0);
                ui.separator();
                ui.add_space(2.0);
                if icon_button(ui, &self.icons.open_file, "Открыть файл (Ctrl+O)", false).clicked()
                {
                    self.open_file_dialog();
                }
                if icon_button(ui, &self.icons.open_folder, "Открыть папку", false).clicked()
                {
                    self.open_folder_dialog();
                }

                ui.add_space(2.0);
                ui.separator();
                ui.add_space(2.0);
                let repeat = self.repeat;
                let repeat_icon = match repeat {
                    RepeatMode::Off => &self.icons.repeat_off,
                    RepeatMode::All => &self.icons.repeat_all,
                    RepeatMode::One => &self.icons.repeat_one,
                };
                if icon_button(
                    ui,
                    repeat_icon,
                    &format!("{} (R)", repeat.label()),
                    repeat != RepeatMode::Off,
                )
                .clicked()
                {
                    self.repeat = repeat.next();
                    self.dirty = true;
                    if let Some(tray) = &self.tray {
                        tray.set_repeat(self.repeat.as_str());
                    }
                }
                let shuffle_tip = if self.shuffle {
                    "Перемешивание: включено"
                } else {
                    "Перемешивание: выключено"
                };
                if icon_button(ui, &self.icons.shuffle, shuffle_tip, self.shuffle).clicked() {
                    self.shuffle = !self.shuffle;
                    self.dirty = true;
                }
                if icon_button(ui, &self.icons.playlist, "Плейлист (L)", self.show_playlist)
                    .clicked()
                {
                    self.show_playlist = !self.show_playlist;
                    self.settings.show_playlist = self.show_playlist;
                    self.dirty = true;
                }
                if icon_button(
                    ui,
                    &self.icons.settings,
                    "Настройки (F2)",
                    self.show_settings,
                )
                .clicked()
                {
                    self.monitors = window::list_monitors();
                    self.show_settings = true;
                }
                if icon_button(ui, &self.icons.help, "Справка (F1)", self.show_help).clicked()
                {
                    self.show_help = true;
                }

                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} / {}",
                        format_time(position),
                        format_time(duration)
                    ))
                    .font(mono_font(12.0))
                    .color(TEXT_DIM),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (fs_icon, fs_tip) = if self.fullscreen {
                        (
                            &self.icons.exit_fullscreen,
                            "Выйти из полноэкранного режима (Esc)",
                        )
                    } else {
                        (&self.icons.fullscreen, "Полноэкранный режим (F11)")
                    };
                    if icon_button(ui, fs_icon, fs_tip, self.fullscreen).clicked() {
                        self.toggle_fullscreen(ui.ctx());
                    }

                    let mut volume = self.volume;
                    if volume_slider(ui, &mut volume, 92.0) {
                        self.volume = volume;
                        if self.volume > 0.0 {
                            self.muted = false;
                        }
                        self.apply_volume();
                        self.dirty = true;
                    }

                    let (mute_icon, mute_tip) = if self.muted {
                        (&self.icons.mute, "Включить звук (M)")
                    } else {
                        (&self.icons.volume, "Выключить звук (M)")
                    };
                    if icon_button(ui, mute_icon, mute_tip, self.muted).clicked() {
                        self.toggle_mute();
                    }

                    if let Some(info) = &snap.info {
                        if info.width > 0 {
                            let decoder = if snap.hardware { "D3D11VA" } else { "CPU" };
                            let color = if snap.hardware {
                                SUCCESS
                            } else {
                                Color32::from_rgb(240, 180, 90)
                            };
                            let _ = badge(ui, decoder, color);
                            let details = format!(
                                "{}×{} · {} · {:.0} fps",
                                info.width, info.height, info.codec, info.fps
                            );
                            ui.label(
                                egui::RichText::new(details)
                                    .font(body_font(11.5))
                                    .color(TEXT_FAINT),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new(format!("аудио · {}", info.codec))
                                    .font(body_font(11.5))
                                    .color(TEXT_FAINT),
                            );
                        }
                    }
                });
            });

            if let Some(error) = &snap.error {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(error)
                        .font(body_font(12.5))
                        .color(DANGER),
                );
            }
        });
    }

    fn playlist_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Плейлист")
                    .font(heading_font(17.0))
                    .color(TEXT),
            );
            let count = self.playlist.len().to_string();
            let _ = badge(ui, &count, ACCENT_LIGHT);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if chip_button(ui, "Перемешать", Some(&self.icons.shuffle), self.shuffle).clicked()
                {
                    self.shuffle = !self.shuffle;
                    self.dirty = true;
                }
            });
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
        let mut play: Option<usize> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.playlist.is_empty() {
                    ui.add_space(26.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Список пуст")
                                .font(heading_font(15.0))
                                .color(TEXT_DIM),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(
                                "Откройте файл или папку либо перетащите их в окно.",
                            )
                            .font(body_font(12.0))
                            .color(TEXT_FAINT),
                        );
                    });
                }
                for (index, path) in self.playlist.iter().enumerate() {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    let is_current = index == self.current;
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 38.0),
                        egui::Sense::click(),
                    );
                    let response = response.on_hover_text(path.display().to_string());
                    if ui.is_rect_visible(rect) {
                        if is_current {
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(9),
                                ACCENT_TINT,
                            );
                            ui.painter().rect_stroke(
                                rect,
                                egui::CornerRadius::same(9),
                                egui::Stroke::new(1.0, ACCENT),
                                egui::StrokeKind::Inside,
                            );
                        } else if response.hovered() {
                            ui.painter()
                                .rect_filled(rect, egui::CornerRadius::same(9), SURFACE_2);
                        }
                        let index_text = format!("{:02}", index + 1);
                        ui.painter().text(
                            egui::pos2(rect.left() + 11.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            index_text,
                            mono_font(10.5),
                            if is_current { ACCENT_LIGHT } else { TEXT_FAINT },
                        );
                        let name_x = rect.left() + 36.0;
                        let max_w = (rect.right() - name_x - 18.0).max(24.0);
                        let text_color = if is_current { ON_ACCENT } else { TEXT_DIM };
                        let shown = ellipsize(ui, &name, body_font(13.0), max_w);
                        ui.painter().text(
                            egui::pos2(name_x, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            shown,
                            body_font(13.0),
                            text_color,
                        );
                        if is_current {
                            ui.painter().circle_filled(
                                egui::pos2(rect.right() - 14.0, rect.center().y),
                                3.0,
                                ACCENT_LIGHT,
                            );
                        }
                    }
                    if response.clicked() {
                        play = Some(index);
                    }
                    ui.add_space(2.0);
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
        if self.kiosk {
            filter_kiosk_input(&ctx);
        }
        if self.pending_fullscreen {
            self.pending_fullscreen = false;
            if self.kiosk {
                self.enter_kiosk(&ctx);
            } else {
                self.enter_fullscreen(&ctx);
            }
        }
        if self.reenter_fullscreen {
            self.reenter_fullscreen = false;
            if self.kiosk {
                self.enforce_kiosk(&ctx);
            } else {
                self.enter_fullscreen(&ctx);
            }
        }
        self.update_texture(&ctx);
        let snap = self.player.snapshot();
        self.process_input(&ctx, &snap);
        if self.kiosk {
            self.enforce_kiosk(&ctx);
        }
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

        if self.show_playlist && !self.fullscreen && !self.kiosk {
            egui::Panel::right("playlist")
                .resizable(true)
                .default_size(280.0)
                .frame(egui::Frame::NONE.fill(BG).inner_margin(egui::Margin {
                    left: 8,
                    right: 10,
                    top: 10,
                    bottom: 8,
                }))
                .show(ui, |ui| {
                    egui::Frame::NONE
                        .fill(SURFACE)
                        .stroke(egui::Stroke::new(1.0, BORDER))
                        .corner_radius(egui::CornerRadius::same(16))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_min_height(ui.available_height());
                            self.playlist_panel(ui);
                        });
                });
        }

        if self.controls_visible && !self.kiosk {
            egui::Panel::bottom("controls")
                .frame(egui::Frame::NONE.fill(BG).inner_margin(egui::Margin {
                    left: 12,
                    right: 12,
                    top: 4,
                    bottom: 10,
                }))
                .show(ui, |ui| self.controls(ui, &snap));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG_DEEP))
            .show(ui, |ui| self.video_area(ui, &snap));

        if !self.kiosk {
            self.settings_window(&ctx);
            self.help_window(&ctx);
        }

        self.capture_window_geometry(&ctx);
        self.handle_close_request(&ctx);
        self.sync_tray(&snap);
        self.maybe_autosave(&ctx);

        if !self.kiosk
            && let Some(at) = self.pending_pause_click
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

fn filter_kiosk_input(ctx: &egui::Context) {
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::PointerMoved(_)
                    | egui::Event::PointerButton { .. }
                    | egui::Event::PointerGone
                    | egui::Event::MouseWheel { .. }
                    | egui::Event::Zoom(_)
                    | egui::Event::Touch { .. }
                    | egui::Event::Rotate(_)
            )
        });
    });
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum WelcomeAction {
    None,
    OpenFile,
    OpenFolder,
}

fn audio_screen(
    ui: &mut egui::Ui,
    info: &crate::playback::MediaInfo,
    snap: &Snapshot,
    icons: &UiIcons,
    kiosk: bool,
) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() - 360.0).max(16.0) * 0.42);
        let card_width = 520.0f32.min(ui.available_width() - 32.0);
        ui.allocate_ui_with_layout(
            egui::vec2(card_width, 0.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                card_frame()
                    .inner_margin(egui::Margin::symmetric(30, 28))
                    .show(ui, |ui| {
                        ui.set_width(card_width - 60.0);
                        ui.vertical_centered(|ui| {
                            let (art_rect, _) = ui
                                .allocate_exact_size(egui::vec2(92.0, 92.0), egui::Sense::hover());
                            let center = art_rect.center();
                            ui.painter().circle_filled(
                                center,
                                46.0,
                                Color32::from_rgba_unmultiplied(74, 222, 128, 24),
                            );
                            ui.painter()
                                .circle_filled(center, 38.0, Color32::from_rgb(18, 62, 45));
                            ui.painter().circle_stroke(
                                center,
                                38.0,
                                egui::Stroke::new(1.0, ACCENT),
                            );
                            ui.painter().image(
                                icons.music.id(),
                                egui::Rect::from_center_size(center, egui::vec2(34.0, 34.0)),
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                ACCENT_LIGHT,
                            );
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new("АУДИО")
                                    .font(body_font(10.5))
                                    .color(ACCENT_LIGHT),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                egui::RichText::new(&info.title)
                                    .font(heading_font(24.0))
                                    .color(TEXT),
                            );
                            ui.add_space(5.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} · {} / {}",
                                    info.codec,
                                    format_time(snap.position_ms as f64 / 1000.0),
                                    format_time(snap.duration_ms as f64 / 1000.0)
                                ))
                                .font(mono_font(12.0))
                                .color(TEXT_DIM),
                            );
                            ui.add_space(16.0);
                            ui.separator();
                            ui.add_space(10.0);
                            let hint = if kiosk {
                                "Пробел — пуск/пауза · ←/→ — ±5 с · Esc — выход из киоска"
                            } else {
                                "Пробел — пуск/пауза · ←/→ — ±5 с · F — полноэкранный режим"
                            };
                            ui.label(
                                egui::RichText::new(hint)
                                    .font(body_font(11.5))
                                    .color(TEXT_FAINT),
                            );
                        });
                    });
            },
        );
    });
}

fn welcome_screen(
    ui: &mut egui::Ui,
    ffmpeg_info: &str,
    _snap: &Snapshot,
    icons: &UiIcons,
) -> WelcomeAction {
    let mut action = WelcomeAction::None;
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() - 430.0).max(16.0) * 0.42);
        let card_width = 540.0f32.min(ui.available_width() - 32.0);
        ui.allocate_ui_with_layout(
            egui::vec2(card_width, 0.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(12, 20, 17))
                    .stroke(egui::Stroke::new(1.0, BORDER))
                    .corner_radius(egui::CornerRadius::same(22))
                    .inner_margin(egui::Margin::symmetric(32, 30))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 18],
                        blur: 44,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    })
                    .show(ui, |ui| {
                        ui.set_width(card_width - 64.0);
                        ui.vertical_centered(|ui| {
                            ui.add(egui::Image::new((
                                icons.app.id(),
                                egui::vec2(76.0, 76.0),
                            )));
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(APP_NAME)
                                    .font(heading_font(32.0))
                                    .color(TEXT),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                egui::RichText::new("Видеоплеер для Windows 10 и 11")
                                    .font(body_font(14.0))
                                    .color(ACCENT_LIGHT),
                            );
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new(
                                    "Перетащите видео или папку в окно — или откройте файл кнопкой ниже.",
                                )
                                .font(body_font(13.5))
                                .color(TEXT_DIM),
                            );
                            ui.add_space(18.0);
                            ui.horizontal(|ui| {
                                let row_width = 310.0;
                                ui.add_space(((ui.available_width() - row_width) / 2.0).max(0.0));
                                if primary_button(ui, "Открыть файл", Some(&icons.open_file))
                                    .clicked()
                                {
                                    action = WelcomeAction::OpenFile;
                                }
                                if secondary_button(ui, "Открыть папку", Some(&icons.open_folder))
                                    .clicked()
                                {
                                    action = WelcomeAction::OpenFolder;
                                }
                            });
                            ui.add_space(18.0);
                            ui.label(
                                egui::RichText::new(
                                    "MP4 · MKV · AVI · MOV · WebM · HEVC 10-бит · AV1 · FLAC · MP3",
                                )
                                .font(body_font(11.0))
                                .color(TEXT_FAINT),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(ffmpeg_info)
                                    .font(mono_font(10.0))
                                    .color(TEXT_FAINT),
                            );
                        });
                    });
            },
        );
    });
    action
}

fn help_card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            egui::RichText::new(title)
                .font(heading_font(15.0))
                .color(TEXT),
        );
        ui.add_space(2.0);
        add_contents(ui);
    });
}

fn help_line(ui: &mut egui::Ui, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("•").font(body_font(12.5)).color(ACCENT));
        ui.label(
            egui::RichText::new(text)
                .font(body_font(12.8))
                .color(TEXT_DIM),
        );
    });
}

fn help_key(ui: &mut egui::Ui, key: &str, description: &str) {
    ui.horizontal(|ui| {
        key_cap(ui, key, 215.0);
        ui.label(
            egui::RichText::new(description)
                .font(body_font(12.8))
                .color(TEXT_DIM),
        );
    });
}

fn ellipsize(ui: &egui::Ui, text: &str, font: egui::FontId, max_width: f32) -> String {
    let width = |s: &str| {
        ui.painter()
            .layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width(text) <= max_width {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if width(&candidate) <= max_width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut result: String = chars[..low].iter().collect();
    result.push('…');
    result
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
