//! Embedded 64x64 RGBA icons for the in-app toolbar.

use eframe::egui;

const ICON_SIZE: usize = 64;

pub struct UiIcons {
    pub play: egui::TextureHandle,
    pub pause: egui::TextureHandle,
    pub previous: egui::TextureHandle,
    pub next: egui::TextureHandle,
    pub shuffle: egui::TextureHandle,
    pub music: egui::TextureHandle,
    pub app: egui::TextureHandle,
    pub open_file: egui::TextureHandle,
    pub open_folder: egui::TextureHandle,
    pub repeat_all: egui::TextureHandle,
    pub repeat_one: egui::TextureHandle,
    pub repeat_off: egui::TextureHandle,
    pub playlist: egui::TextureHandle,
    pub settings: egui::TextureHandle,
    pub help: egui::TextureHandle,
    pub volume: egui::TextureHandle,
    pub mute: egui::TextureHandle,
    pub fullscreen: egui::TextureHandle,
    pub exit_fullscreen: egui::TextureHandle,
    pub replay: egui::TextureHandle,
}

impl UiIcons {
    pub fn new(ctx: &egui::Context) -> Self {
        Self {
            play: load(
                ctx,
                "icon-play",
                include_bytes!("../assets/icons/ui/play.rgba"),
            ),
            pause: load(
                ctx,
                "icon-pause",
                include_bytes!("../assets/icons/ui/pause.rgba"),
            ),
            previous: load(
                ctx,
                "icon-previous",
                include_bytes!("../assets/icons/ui/previous.rgba"),
            ),
            next: load(
                ctx,
                "icon-next",
                include_bytes!("../assets/icons/ui/next.rgba"),
            ),
            shuffle: load(
                ctx,
                "icon-shuffle",
                include_bytes!("../assets/icons/ui/shuffle.rgba"),
            ),
            music: load(
                ctx,
                "icon-music",
                include_bytes!("../assets/icons/ui/music.rgba"),
            ),
            app: load(
                ctx,
                "icon-app",
                include_bytes!("../assets/icons/app-64.rgba"),
            ),
            open_file: load(
                ctx,
                "icon-open-file",
                include_bytes!("../assets/icons/ui/open_file.rgba"),
            ),
            open_folder: load(
                ctx,
                "icon-open-folder",
                include_bytes!("../assets/icons/ui/open_folder.rgba"),
            ),
            repeat_all: load(
                ctx,
                "icon-repeat-all",
                include_bytes!("../assets/icons/ui/repeat_all.rgba"),
            ),
            repeat_one: load(
                ctx,
                "icon-repeat-one",
                include_bytes!("../assets/icons/ui/repeat_one.rgba"),
            ),
            repeat_off: load(
                ctx,
                "icon-repeat-off",
                include_bytes!("../assets/icons/ui/repeat_off.rgba"),
            ),
            playlist: load(
                ctx,
                "icon-playlist",
                include_bytes!("../assets/icons/ui/playlist.rgba"),
            ),
            settings: load(
                ctx,
                "icon-settings",
                include_bytes!("../assets/icons/ui/settings.rgba"),
            ),
            help: load(
                ctx,
                "icon-help",
                include_bytes!("../assets/icons/ui/help.rgba"),
            ),
            volume: load(
                ctx,
                "icon-volume",
                include_bytes!("../assets/icons/ui/volume.rgba"),
            ),
            mute: load(
                ctx,
                "icon-mute",
                include_bytes!("../assets/icons/ui/mute.rgba"),
            ),
            fullscreen: load(
                ctx,
                "icon-fullscreen",
                include_bytes!("../assets/icons/ui/fullscreen.rgba"),
            ),
            exit_fullscreen: load(
                ctx,
                "icon-exit-fullscreen",
                include_bytes!("../assets/icons/ui/exit_fullscreen.rgba"),
            ),
            replay: load(
                ctx,
                "icon-replay",
                include_bytes!("../assets/icons/ui/replay.rgba"),
            ),
        }
    }
}

fn load(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    debug_assert_eq!(
        bytes.len(),
        ICON_SIZE * ICON_SIZE * 4,
        "{name}: bad RGBA size"
    );
    let image = egui::ColorImage::from_rgba_unmultiplied([ICON_SIZE, ICON_SIZE], bytes);
    ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
}
