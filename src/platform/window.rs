//! Window-level helpers: dark title bar and monitor selection.

use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MONITORINFOEXW, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, ClipCursor, GetCursorInfo, GetWindowRect, MONITORINFOF_PRIMARY,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowCursor,
};
use windows::core::BOOL;

#[derive(Clone, Debug)]
pub struct MonitorInfo {
    pub device: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

impl MonitorInfo {
    pub fn label(&self) -> String {
        let primary = if self.primary {
            " (основной)"
        } else {
            ""
        };
        format!(
            "{}{} — {}×{}",
            self.device.trim_start_matches(r"\\.\"),
            primary,
            self.width,
            self.height
        )
    }
}

pub fn list_monitors() -> Vec<MonitorInfo> {
    let mut monitors: Vec<MonitorInfo> = Vec::new();
    unsafe {
        // SAFETY: the callback only appends to the vector passed via LPARAM.
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(monitor_callback),
            LPARAM(&mut monitors as *mut _ as isize),
        );
    }
    monitors.sort_by_key(|monitor| (monitor.x, monitor.y));
    monitors
}

unsafe extern "system" fn monitor_callback(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    // SAFETY: `data` points to the vector owned by `list_monitors`.
    let monitors = unsafe { &mut *(data.0 as *mut Vec<MonitorInfo>) };

    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let ok = unsafe {
        // SAFETY: MONITORINFOEXW starts with MONITORINFO and is correctly sized.
        GetMonitorInfoW(monitor, &mut info.monitorInfo as *mut MONITORINFO)
    };
    if ok.as_bool() {
        let end = info
            .szDevice
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(info.szDevice.len());
        let device = String::from_utf16_lossy(&info.szDevice[..end]);
        let rect = info.monitorInfo.rcMonitor;
        monitors.push(MonitorInfo {
            device,
            x: rect.left,
            y: rect.top,
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }

    BOOL(1)
}

pub fn move_window(hwnd: isize, x: i32, y: i32) {
    let hwnd = HWND(hwnd as *mut c_void);
    unsafe {
        // SAFETY: caller passes a valid top-level window handle.
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Outer window rectangle: (x, y, width, height).
pub fn window_rect(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    let mut rect = RECT::default();
    let ok = unsafe {
        // SAFETY: valid window handle and local RECT.
        GetWindowRect(HWND(hwnd as *mut c_void), &mut rect)
    };
    if ok.is_err() {
        return None;
    }
    Some((
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    ))
}

pub fn set_window_rect(hwnd: isize, rect: (i32, i32, i32, i32)) {
    let (x, y, width, height) = rect;
    unsafe {
        // SAFETY: caller passes a valid top-level window handle.
        let _ = SetWindowPos(
            HWND(hwnd as *mut c_void),
            None,
            x,
            y,
            width.max(1),
            height.max(1),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Keeps the cursor inside the monitor with an inset from all edges, which
/// prevents Windows hot corners and edge-triggered shell panels.
pub fn clip_cursor_to_window_monitor(hwnd: isize, inset: i32) {
    let hwnd = HWND(hwnd as *mut c_void);
    unsafe {
        // SAFETY: caller passes a valid top-level window handle; the monitor
        // info structure is initialized with its size.
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info as *mut MONITORINFO).as_bool() {
            let area = info.rcMonitor;
            let rect = RECT {
                left: area.left + inset,
                top: area.top + inset,
                right: area.right - inset,
                bottom: area.bottom - inset,
            };
            if rect.right > rect.left && rect.bottom > rect.top {
                let _ = ClipCursor(Some(&rect as *const RECT));
            }
        }
    }
}

pub fn release_cursor_clip() {
    unsafe {
        // SAFETY: releasing a cursor clip does not require any window state.
        let _ = ClipCursor(None);
    }
}

/// Number of extra `ShowCursor(FALSE)` calls made by the kiosk cursor guard.
/// They must be balanced with `ShowCursor(TRUE)` when kiosk mode ends.
static EXTRA_CURSOR_HIDES: AtomicI32 = AtomicI32::new(0);

fn cursor_showing() -> bool {
    let mut info = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        // SAFETY: local CURSORINFO with a valid size.
        if GetCursorInfo(&mut info).is_ok() {
            (info.flags.0 & CURSOR_SHOWING.0) != 0
        } else {
            false
        }
    }
}

/// Keep the system cursor hidden in kiosk mode. Winit's cursor flag alone is
/// not reliable: it re-shows the cursor when the pointer leaves the client
/// area, so this adjusts the Win32 display counter until the cursor is hidden.
pub fn ensure_cursor_hidden() {
    if !cursor_showing() {
        return;
    }
    let mut extra = 0;
    for _ in 0..32 {
        if !cursor_showing() {
            break;
        }
        unsafe {
            // SAFETY: changes only the calling thread's cursor display counter.
            ShowCursor(false);
        }
        extra += 1;
    }
    if extra > 0 {
        EXTRA_CURSOR_HIDES.fetch_add(extra, Ordering::Relaxed);
    }
}

pub fn release_cursor_hide() {
    let count = EXTRA_CURSOR_HIDES.swap(0, Ordering::Relaxed);
    for _ in 0..count {
        unsafe {
            // SAFETY: balances our own ShowCursor(FALSE) calls.
            ShowCursor(true);
        }
    }
}

pub fn apply_dark_title_bar(hwnd: isize) {
    let enabled: i32 = 1;
    let hwnd = HWND(hwnd as *mut c_void);
    unsafe {
        // SAFETY: caller passes a valid top-level window handle.
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &enabled as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
    }
}
