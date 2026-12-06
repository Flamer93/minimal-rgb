use core::ptr::{null, null_mut};
use std::path::Path;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "MinimalRGB";

/// Returns whether Minimal RGB is currently registered in `HKCU\Run`.
pub fn is_startup_enabled() -> bool {
    let key_w = to_wide(RUN_KEY);
    let val_w = to_wide(VALUE_NAME);
    let mut hkey: HKEY = null_mut();
    let st = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if st != ERROR_SUCCESS {
        return false;
    }
    let mut ty: u32 = 0;
    let mut len: u32 = 0;
    let exists = unsafe {
        RegQueryValueExW(hkey, val_w.as_ptr(), null(), &mut ty, null_mut(), &mut len)
            == ERROR_SUCCESS
            && ty == REG_SZ
            && len >= 2
    };
    unsafe {
        RegCloseKey(hkey);
    }
    exists
}

/// Enable or disable the logon entry in `HKCU\Run`.
///
/// Always registers a **direct** launch of the EXE with `--minimized` (tray + apply lighting).
/// Never wraps through `cmd.exe` / a `.bat`, and never uses the headless `--apply` CLI path —
/// those can flash a console window at logon and make the app look untrusted.
pub fn set_startup_enabled(enabled: bool, exe_path: &Path) -> Result<(), String> {
    let key_w = to_wide(RUN_KEY);
    let val_w = to_wide(VALUE_NAME);
    let mut hkey: HKEY = null_mut();
    let st = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut hkey,
            null_mut(),
        )
    };
    if st != ERROR_SUCCESS {
        return Err(format!("RegCreateKeyExW failed with error {st}"));
    }

    let result = if enabled {
        let cmd = format!("\"{}\" --minimized", exe_path.display());
        let cmd_w = to_wide(&cmd);
        let byte_len = (cmd_w.len() * 2) as u32;
        let res = unsafe {
            RegSetValueExW(
                hkey,
                val_w.as_ptr(),
                0,
                REG_SZ,
                cmd_w.as_ptr() as *const u8,
                byte_len,
            )
        };
        if res == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("RegSetValueExW failed with error {res}"))
        }
    } else {
        let res = unsafe { RegDeleteValueW(hkey, val_w.as_ptr()) };
        if res == ERROR_SUCCESS || res == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW failed with error {res}"))
        }
    };

    unsafe {
        RegCloseKey(hkey);
    }
    result
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}
