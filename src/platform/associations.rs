//! File associations for the current user (HKCU).

use std::path::Path;

use super::registry;

pub const PROG_ID: &str = "fs_play.Video";
const LEGACY_PROG_ID: &str = "RustPlayer.Video";
const LEGACY_EXE_NAME: &str = "rustplayer.exe";

pub const EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "webm", "wmv", "flv", "ts", "m4v", "mpg", "mpeg", "m2ts", "3gp",
    "ogv",
];

#[allow(dead_code)]
pub fn is_registered() -> bool {
    let key = format!(r"Software\Classes\{PROG_ID}\shell\open\command");
    registry::get_string(&key, "").is_some_and(|value| !value.is_empty())
}

/// Removes entries left by the previous product name ("RustPlayer").
pub fn cleanup_legacy() {
    registry::delete_key(&format!(r"Software\Classes\{LEGACY_PROG_ID}"));
    registry::delete_key(&format!(r"Software\Classes\Applications\{LEGACY_EXE_NAME}"));
    // Older builds mistakenly created an `...exe.exe` key.
    registry::delete_key(&format!(
        r"Software\Classes\Applications\{LEGACY_EXE_NAME}.exe"
    ));
    for ext in EXTENSIONS {
        registry::delete_value(
            &format!(r"Software\Classes\.{ext}\OpenWithProgids"),
            LEGACY_PROG_ID,
        );
    }
}

pub fn register() -> Result<(), String> {
    cleanup_legacy();
    let exe_path = std::env::current_exe().map_err(|err| format!("current exe: {err}"))?;
    let exe = exe_path.to_string_lossy();
    let command = format!("\"{exe}\" \"%1\"");

    let prog = format!(r"Software\Classes\{PROG_ID}");
    if !registry::set_path_string(&prog, None, "Видео (fs_play)") {
        return Err("cannot create ProgID".into());
    }
    registry::set_path_string(
        &format!(r"{prog}\DefaultIcon"),
        None,
        &format!("\"{exe}\",0"),
    );
    registry::set_path_string(&format!(r"{prog}\shell\open\command"), None, &command);

    register_open_with(&exe_path);
    Ok(())
}

/// Adds the player to the "Open with" list without stealing the default.
fn register_open_with(exe: &Path) {
    let exe = exe.to_string_lossy();
    let exe_name = exe
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("fs_play.exe")
        .to_string();
    for ext in EXTENSIONS {
        let ext_key = format!(r"Software\Classes\.{ext}\OpenWithProgids");
        registry::set_path_string(&ext_key, Some(PROG_ID), "");
        // Application registration for the "Open with" dialog.
        let app_key = format!(r"Software\Classes\Applications\{exe_name}\shell\open\command");
        registry::set_path_string(&app_key, None, &format!("\"{exe}\" \"%1\""));
    }
}

pub fn unregister() -> Result<(), String> {
    let prog = format!(r"Software\Classes\{PROG_ID}");
    registry::delete_key(&prog);
    for ext in EXTENSIONS {
        let ext_key = format!(r"Software\Classes\.{ext}\OpenWithProgids");
        registry::delete_value(&ext_key, PROG_ID);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(name) = exe.file_name()
    {
        registry::delete_key(&format!(
            r"Software\Classes\Applications\{}",
            name.to_string_lossy()
        ));
    }
    cleanup_legacy();
    Ok(())
}
