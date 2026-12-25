//! Single-instance guard with argument forwarding through a named pipe.
//!
//! A named mutex is the primary lock. If the mutex cannot be created (for
//! example because another copy runs with a different integrity level), the
//! process list is checked as a fallback, so a second player window can never
//! appear. The second launch forwards its file (or a "show" request) to the
//! running instance and exits.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED, GetLastError,
    HANDLE, SetLastError,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_GENERIC_WRITE, FILE_SHARE_READ, OPEN_EXISTING,
    PIPE_ACCESS_INBOUND, ReadFile, WriteFile,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

const MUTEX_NAME: &str = "Local\\fs_play.SingleInstance.2026";
const PIPE_NAME: &str = r"\\.\pipe\fs_play-ipc-2026";
const EXE_NAME: &str = "fs_play.exe";

pub enum Acquire {
    /// We are the first instance; `paths` receives files opened later.
    Primary(InstanceGuard, Receiver<String>),
    /// Another instance is already running and was notified.
    Secondary,
}

pub struct InstanceGuard {
    mutex: Option<HANDLE>,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if let Some(mutex) = self.mutex {
            unsafe {
                // SAFETY: the mutex handle is owned by this guard.
                let _ = CloseHandle(mutex);
            }
        }
    }
}

pub fn acquire() -> Acquire {
    let (tx, rx) = mpsc::channel::<String>();

    // Reset the thread error code so `CreateMutexW`'s ERROR_ALREADY_EXISTS
    // check cannot see a stale value from an earlier Win32 call.
    unsafe {
        // SAFETY: plain thread-local error code reset.
        SetLastError(windows::Win32::Foundation::WIN32_ERROR(0));
    }

    let created = unsafe {
        // SAFETY: standard named mutex creation; the handle is closed in Drop.
        CreateMutexW(None, false, &HSTRING::from(MUTEX_NAME))
    };

    match created {
        Ok(mutex) => {
            let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            if already_exists {
                notify_existing_instance();
                unsafe {
                    // SAFETY: handle from CreateMutexW, closed once.
                    let _ = CloseHandle(mutex);
                }
                return Acquire::Secondary;
            }
            spawn_pipe_server(tx);
            Acquire::Primary(InstanceGuard { mutex: Some(mutex) }, rx)
        }
        Err(err) => {
            let code = unsafe { GetLastError() };
            log::warn!("cannot create instance mutex: {err} (code {})", code.0);
            // A different integrity level (elevated copy) makes the existing
            // mutex inaccessible. Treat that as "already running".
            if code == ERROR_ACCESS_DENIED || another_instance_process_running() {
                notify_existing_instance();
                return Acquire::Secondary;
            }
            // Last resort: run without the mutex instead of refusing to start.
            spawn_pipe_server(tx);
            Acquire::Primary(InstanceGuard { mutex: None }, rx)
        }
    }
}

fn spawn_pipe_server(tx: Sender<String>) {
    thread::Builder::new()
        .name("player-ipc".into())
        .spawn(move || pipe_server(tx))
        .map(|_| ())
        .unwrap_or_else(|err| log::warn!("cannot start IPC thread: {err}"));
}

/// Fallback detection: another process with the same executable name.
fn another_instance_process_running() -> bool {
    let our_pid = std::process::id();
    let snapshot = unsafe {
        // SAFETY: read-only process snapshot.
        CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    };
    let Ok(snapshot) = snapshot else {
        return false;
    };

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = false;
    unsafe {
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                if entry.th32ProcessID != our_pid {
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                    if name.eq_ignore_ascii_case(EXE_NAME) {
                        found = true;
                        break;
                    }
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        // SAFETY: snapshot handle from CreateToolhelp32Snapshot.
        let _ = CloseHandle(snapshot);
    }
    found
}

fn notify_existing_instance() {
    let name = HSTRING::from(PIPE_NAME);
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let kiosk = args.iter().any(|arg| arg == "--kiosk");
    let target = args
        .iter()
        .find(|arg| !arg.starts_with('-'))
        .cloned()
        .unwrap_or_else(|| "show".to_string());
    let payload = if kiosk {
        format!("kiosk\n{target}")
    } else {
        target
    };

    let deadline = std::time::Instant::now() + Duration::from_millis(1500);
    loop {
        let handle = unsafe {
            // SAFETY: opening our own pipe name for writing.
            CreateFileW(
                &name,
                FILE_GENERIC_WRITE.0,
                FILE_SHARE_READ,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        match handle {
            Ok(handle) => {
                let bytes = payload.as_bytes();
                let mut message = Vec::with_capacity(4 + bytes.len());
                message.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                message.extend_from_slice(bytes);
                let mut written = 0u32;
                unsafe {
                    // SAFETY: valid handle, buffer alive during the call.
                    let _ = WriteFile(handle, Some(&message), Some(&mut written), None);
                }
                unsafe {
                    // SAFETY: handle from CreateFileW.
                    let _ = CloseHandle(handle);
                }
                return;
            }
            Err(_) if std::time::Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(err) => {
                log::warn!("cannot notify running instance: {err}");
                return;
            }
        }
    }
}

fn read_pipe_exact(pipe: HANDLE, buffer: &mut [u8]) -> bool {
    let mut offset = 0usize;
    while offset < buffer.len() {
        let mut read = 0u32;
        let ok = unsafe {
            // SAFETY: pipe handle and the remaining buffer slice are valid.
            ReadFile(pipe, Some(&mut buffer[offset..]), Some(&mut read), None).is_ok()
        };
        if !ok || read == 0 {
            return false;
        }
        offset += read as usize;
    }
    true
}

fn pipe_server(tx: mpsc::Sender<String>) {
    let name = HSTRING::from(PIPE_NAME);
    loop {
        let pipe = unsafe {
            // SAFETY: byte-mode inbound pipe with default security.
            CreateNamedPipeW(
                &name,
                PIPE_ACCESS_INBOUND,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                0,
                65536,
                0,
                None,
            )
        };
        if pipe.is_invalid() {
            log::warn!("cannot create IPC pipe");
            return;
        }

        // SAFETY: valid pipe handle; blocks until a client connects.
        let connected = match unsafe { ConnectNamedPipe(pipe, None) } {
            Ok(()) => true,
            Err(_) => {
                // The client may have connected between CreateNamedPipeW and
                // ConnectNamedPipe: ERROR_PIPE_CONNECTED still means "connected".
                let code = unsafe { GetLastError() };
                code == ERROR_PIPE_CONNECTED
            }
        };
        if connected {
            let mut header = [0u8; 4];
            if read_pipe_exact(pipe, &mut header) {
                let len = u32::from_le_bytes(header) as usize;
                if len > 0 && len <= 65536 {
                    let mut buffer = vec![0u8; len];
                    if read_pipe_exact(pipe, &mut buffer) {
                        let text = String::from_utf8_lossy(&buffer)
                            .trim_end_matches('\0')
                            .to_string();
                        if !text.is_empty() {
                            let _ = tx.send(text);
                        }
                    }
                }
            }
        }
        unsafe {
            // SAFETY: pipe handle is valid on this path.
            let _ = DisconnectNamedPipe(pipe);
            let _ = CloseHandle(pipe);
        }
    }
}
