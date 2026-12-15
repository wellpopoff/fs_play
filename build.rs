// Copy FFmpeg runtime DLLs next to the built executable so that `cargo run`
// and `cargo build` produce a runnable binary without touching PATH.
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/fs_play.ico");
    println!("cargo:rerun-if-env-changed=FFMPEG_DIR");

    compile_resources();

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ffmpeg_dir = env::var_os("FFMPEG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("tools/ffmpeg"));
    let bin_dir = ffmpeg_dir.join("bin");
    if !bin_dir.is_dir() {
        println!(
            "cargo:warning=FFmpeg bin directory not found at {} (skipping DLL copy)",
            bin_dir.display()
        );
        return;
    }

    // OUT_DIR = <target>/<profile>/build/<pkg>-<hash>/out
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let Some(profile_dir) = out_dir.ancestors().nth(3) else {
        return;
    };
    copy_dlls(&bin_dir, profile_dir);
}

fn copy_dlls(bin_dir: &Path, dest_dir: &Path) {
    let Ok(entries) = fs::read_dir(bin_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_dll = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"));
        if !is_dll {
            continue;
        }
        let Ok(src_meta) = entry.metadata() else {
            continue;
        };
        let dest = dest_dir.join(entry.file_name());
        let up_to_date = fs::metadata(&dest)
            .map(|m| {
                m.len() == src_meta.len()
                    && match (m.modified(), src_meta.modified()) {
                        (Ok(dst_time), Ok(src_time)) => dst_time >= src_time,
                        _ => false,
                    }
            })
            .unwrap_or(false);
        if !up_to_date && let Err(err) = fs::copy(&path, &dest) {
            println!("cargo:warning=cannot copy {}: {err}", path.display());
        }
    }
}

fn compile_resources() {
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/fs_play.ico");
        resource.set("ProductName", "fs_play");
        resource.set("FileDescription", "fs_play — видеоплеер");
        resource.set("OriginalFilename", "fs_play.exe");
        resource.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        resource.set("FileVersion", env!("CARGO_PKG_VERSION"));
        if let Err(err) = resource.compile() {
            println!("cargo:warning=cannot compile Windows resources: {err}");
        }
    }
}
