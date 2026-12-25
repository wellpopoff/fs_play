//! Small helpers around the Windows registry (HKCU only).

use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_ALL_ACCESS, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteKeyW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};
use windows::core::{HSTRING, PCWSTR};

pub fn open_key(path: &str) -> Option<HKEY> {
    let mut key = HKEY::default();
    let status = unsafe {
        // SAFETY: local HKEY out-pointer and a valid path string.
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            Some(0),
            KEY_ALL_ACCESS,
            &mut key,
        )
    };
    status.is_ok().then_some(key)
}

pub fn create_key(path: &str) -> Option<HKEY> {
    log::debug!("registry: create_key {path}");
    let mut key = HKEY::default();
    let status = unsafe {
        // SAFETY: local HKEY out-pointer and a valid path string.
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_ALL_ACCESS,
            None,
            &mut key,
            None,
        )
    };
    status.is_ok().then_some(key)
}

pub fn close(key: HKEY) {
    unsafe {
        // SAFETY: the caller owns this key.
        let _ = RegCloseKey(key);
    }
}

pub fn set_string(key: HKEY, name: Option<&str>, value: &str) -> bool {
    let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
    let name_wide = name.map(HSTRING::from);
    let name_ptr = name_wide
        .as_ref()
        .map(|value| PCWSTR(value.as_ptr()))
        .unwrap_or(PCWSTR::null());
    unsafe {
        // SAFETY: valid key, name and byte slice.
        RegSetValueExW(key, name_ptr, Some(0), REG_SZ, Some(bytes)).is_ok()
    }
}

pub fn set_path_string(path: &str, name: Option<&str>, value: &str) -> bool {
    match create_key(path) {
        Some(key) => {
            let ok = set_string(key, name, value);
            close(key);
            ok
        }
        None => false,
    }
}

pub fn get_string(path: &str, name: &str) -> Option<String> {
    let key = open_key(path)?;
    let mut size = 0u32;
    let name_wide = HSTRING::from(name);
    let exists = unsafe {
        // SAFETY: size query only.
        RegQueryValueExW(key, &name_wide, None, None, None, Some(&mut size)).is_ok()
    };
    if !exists || size == 0 {
        close(key);
        return None;
    }
    let mut buffer = vec![0u8; size as usize];
    let mut kind = REG_SZ;
    let ok = unsafe {
        // SAFETY: buffer is large enough, out-pointers valid.
        RegQueryValueExW(
            key,
            &name_wide,
            None,
            Some(&mut kind),
            Some(buffer.as_mut_ptr()),
            Some(&mut size),
        )
        .is_ok()
    };
    close(key);
    if !ok {
        return None;
    }
    let utf16: Vec<u16> = buffer
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    Some(
        String::from_utf16_lossy(&utf16)
            .trim_end_matches('\0')
            .to_string(),
    )
}

pub fn delete_value(path: &str, name: &str) -> bool {
    let Some(key) = open_key(path) else {
        return false;
    };
    let name_wide = HSTRING::from(name);
    let ok = unsafe {
        // SAFETY: valid key and value name.
        RegDeleteValueW(key, &name_wide).is_ok()
    };
    close(key);
    ok
}

pub fn delete_tree(path: &str) -> bool {
    let Some(key) = open_key(path) else {
        return true;
    };
    let ok = unsafe {
        // SAFETY: deleting a subkey tree we own.
        RegDeleteTreeW(key, PCWSTR::null()).is_ok()
    };
    close(key);
    ok
}

/// Delete the key itself (after its subkeys/values), e.g. a ProgID or an
/// `Applications\<exe>` entry created by the installer.
pub fn delete_key(path: &str) -> bool {
    log::debug!("registry: delete_key {path}");
    match open_key(path) {
        Some(key) => close(key),
        None => {
            log::debug!("registry: delete_key {path} not found");
            return true;
        }
    }
    delete_tree(path);
    unsafe {
        // SAFETY: HKCU-relative path we opened above.
        RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(path)).is_ok()
    }
}
