#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod platform;
mod playback;
mod ui;
mod ui_icons;
mod video_renderer;

use std::ffi::CStr;
use std::path::PathBuf;

use anyhow::Context;

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    log::info!("fs_play {}", env!("CARGO_PKG_VERSION"));

    ffmpeg_next::init().context("cannot initialize FFmpeg")?;
    let ffmpeg_info = ffmpeg_info();
    log::info!("{ffmpeg_info}");

    let open_path = first_path_arg();
    if let Some(path) = &open_path {
        log::info!("requested file: {}", path.display());
    }

    let mut settings = config::Settings::load();
    platform::associations::cleanup_legacy();
    config::cleanup_legacy_autostart();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--kiosk") {
        settings.kiosk_mode = true;
    }
    if args.iter().any(|arg| arg == "--register") {
        match platform::associations::register() {
            Ok(()) => log::info!("file associations registered"),
            Err(err) => log::error!("file associations: {err}"),
        }
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--unregister") {
        match platform::associations::unregister() {
            Ok(()) => log::info!("file associations removed"),
            Err(err) => log::error!("file associations: {err}"),
        }
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--autostart") {
        let ok = config::set_autostart(true);
        log::info!("autostart enabled: {ok}");
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--no-autostart") {
        let ok = config::set_autostart(false);
        log::info!("autostart disabled: {ok}");
        return Ok(());
    }

    let (guard, incoming) = match platform::single_instance::acquire() {
        platform::single_instance::Acquire::Primary(guard, incoming) => (Some(guard), incoming),
        platform::single_instance::Acquire::Secondary => {
            log::info!("another instance is running; forwarded the request");
            return Ok(());
        }
    };

    let result = app::run(ffmpeg_info, open_path, settings, incoming);
    drop(guard);
    result
}

/// First command line argument that looks like a media file path.
fn first_path_arg() -> Option<PathBuf> {
    std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .find(|arg| !arg.to_string_lossy().starts_with('-'))
}

fn version_tuple(packed: u32) -> (u32, u32, u32) {
    ((packed >> 16) & 0xFF, (packed >> 8) & 0xFF, packed & 0xFF)
}

fn ffmpeg_info() -> String {
    // SAFETY: the version functions are pure and always safe to call after
    // ffmpeg_next::init().
    unsafe {
        let version = CStr::from_ptr(ffmpeg_next::sys::av_version_info())
            .to_string_lossy()
            .into_owned();
        let (codec_major, codec_minor, _) = version_tuple(ffmpeg_next::sys::avcodec_version());
        let (format_major, format_minor, _) = version_tuple(ffmpeg_next::sys::avformat_version());
        let (util_major, util_minor, _) = version_tuple(ffmpeg_next::sys::avutil_version());
        format!(
            "FFmpeg {version} (avcodec {codec_major}.{codec_minor}, avformat {format_major}.{format_minor}, avutil {util_major}.{util_minor})"
        )
    }
}
