use crate::startup::{is_startup_enabled, set_startup_enabled};
use core::ffi::c_void;
use core::mem::size_of;
use core::ptr::{null, null_mut};
use std::fs;
use std::path::{Path, PathBuf};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, S_FALSE, S_OK};
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemAlloc, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

pub const APP_DISPLAY_NAME: &str = "Minimal RGB";
pub const APP_USER_MODEL_ID: &str = "MinimalRGB.App";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const UNINSTALL_REG_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\MinimalRGB";
const APP_PATHS_REG_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\minimal-rgb.exe";

#[derive(Debug, Clone)]
pub struct InstallResult {
    pub exe_path: PathBuf,
    pub shortcut_path: PathBuf,
}

/// Standard per-user install directory: `%LOCALAPPDATA%\Programs\MinimalRGB`.
pub fn install_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        PathBuf::from(local).join("Programs").join("MinimalRGB")
    } else {
        PathBuf::from("MinimalRGB")
    }
}

/// Standard per-user installed executable path: `%LOCALAPPDATA%\Programs\MinimalRGB\minimal-rgb.exe`.
pub fn installed_exe_path() -> PathBuf {
    install_dir().join("minimal-rgb.exe")
}

/// Start Menu shortcut path: `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Minimal RGB.lnk`.
pub fn start_menu_shortcut_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Minimal RGB.lnk")
    } else {
        PathBuf::from("Minimal RGB.lnk")
    }
}

/// Install `source_exe` as a recognized per-user Windows application (no Admin required):
/// 1. Copies binary to `%LOCALAPPDATA%\Programs\MinimalRGB\minimal-rgb.exe`
/// 2. Creates Start Menu `.lnk` shortcut with custom icon and `AppUserModelID`
/// 3. Registers in `Settings -> Apps -> Installed apps` (`HKCU\...\Uninstall\MinimalRGB`)
/// 4. Registers in `App Paths` so `Win+R` -> `minimal-rgb` works
/// 5. Updates `HKCU\...\Run\MinimalRGB` if startup was already enabled
pub fn install_windows_app(source_exe: &Path) -> Result<InstallResult, String> {
    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create {}: {e}", dir.display()))?;

    let target_exe = installed_exe_path();
    let same_file = fs::canonicalize(source_exe).ok() == fs::canonicalize(&target_exe).ok();
    if !same_file {
        fs::copy(source_exe, &target_exe).map_err(|e| {
            format!(
                "failed to copy {} to {}: {e}",
                source_exe.display(),
                target_exe.display()
            )
        })?;
    }

    let size_kb = fs::metadata(&target_exe)
        .map(|m| ((m.len() + 1023) / 1024).max(1) as u32)
        .unwrap_or(450);

    let shortcut = start_menu_shortcut_path();
    if let Some(parent) = shortcut.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create Start Menu folder: {e}"))?;
    }
    create_start_menu_shortcut(&shortcut, &target_exe, &dir)?;

    register_uninstall_entry(&target_exe, &dir, size_kb)?;
    register_app_path(&target_exe, &dir)?;

    if is_startup_enabled() {
        let _ = set_startup_enabled(true, &target_exe, true);
    }

    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null());
    }

    Ok(InstallResult {
        exe_path: target_exe,
        shortcut_path: shortcut,
    })
}

/// Cleanly remove Windows Start Menu shortcut, Installed Apps entry, App Paths, Startup Run entry,
/// and installed binary (best-effort if currently running from the installed path).
pub fn uninstall_windows_app() -> Result<(), String> {
    let _ = set_startup_enabled(false, Path::new("minimal-rgb.exe"), true);
    let _ = fs::remove_file(start_menu_shortcut_path());
    delete_reg_tree(UNINSTALL_REG_KEY);
    delete_reg_tree(APP_PATHS_REG_KEY);

    let target_exe = installed_exe_path();
    if target_exe.exists() {
        let _ = fs::remove_file(&target_exe);
    }
    let dir = install_dir();
    if dir.exists() {
        let _ = fs::remove_dir(&dir);
    }

    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null());
    }
    Ok(())
}

fn register_uninstall_entry(exe: &Path, dir: &Path, size_kb: u32) -> Result<(), String> {
    let hkey = create_hkcu_key(UNINSTALL_REG_KEY)?;
    let exe_str = exe.to_string_lossy();
    let dir_str = dir.to_string_lossy();
    let icon_str = format!("{exe_str},0");
    let uninstall_cmd = format!("\"{exe_str}\" --uninstall");

    let res = (|| -> Result<(), String> {
        set_reg_sz(hkey, "DisplayName", APP_DISPLAY_NAME)?;
        set_reg_sz(hkey, "DisplayIcon", &icon_str)?;
        set_reg_sz(hkey, "DisplayVersion", APP_VERSION)?;
        set_reg_sz(hkey, "Publisher", APP_DISPLAY_NAME)?;
        set_reg_sz(hkey, "InstallLocation", &dir_str)?;
        set_reg_sz(hkey, "UninstallString", &uninstall_cmd)?;
        set_reg_sz(hkey, "QuietUninstallString", &uninstall_cmd)?;
        set_reg_dword(hkey, "NoModify", 1)?;
        set_reg_dword(hkey, "NoRepair", 1)?;
        set_reg_dword(hkey, "EstimatedSize", size_kb)?;
        Ok(())
    })();

    unsafe {
        RegCloseKey(hkey);
    }
    res
}

fn register_app_path(exe: &Path, dir: &Path) -> Result<(), String> {
    let hkey = create_hkcu_key(APP_PATHS_REG_KEY)?;
    let exe_str = exe.to_string_lossy();
    let dir_str = dir.to_string_lossy();
    let res = (|| -> Result<(), String> {
        set_reg_sz(hkey, "", &exe_str)?;
        set_reg_sz(hkey, "Path", &dir_str)?;
        Ok(())
    })();
    unsafe {
        RegCloseKey(hkey);
    }
    res
}

fn create_hkcu_key(subkey: &str) -> Result<HKEY, String> {
    let key_w = to_wide(subkey);
    let mut hkey: HKEY = null_mut();
    let st = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_w.as_ptr(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            null(),
            &mut hkey,
            null_mut(),
        )
    };
    if st != ERROR_SUCCESS {
        return Err(format!("RegCreateKeyExW({subkey}) failed: {st}"));
    }
    Ok(hkey)
}

fn set_reg_sz(hkey: HKEY, name: &str, value: &str) -> Result<(), String> {
    let name_w = to_wide(name);
    let val_w = to_wide(value);
    let bytes = (val_w.len() * 2) as u32;
    let st = unsafe {
        RegSetValueExW(
            hkey,
            if name.is_empty() {
                null()
            } else {
                name_w.as_ptr()
            },
            0,
            REG_SZ,
            val_w.as_ptr() as *const u8,
            bytes,
        )
    };
    if st != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW({name}) failed: {st}"));
    }
    Ok(())
}

fn set_reg_dword(hkey: HKEY, name: &str, value: u32) -> Result<(), String> {
    let name_w = to_wide(name);
    let st = unsafe {
        RegSetValueExW(
            hkey,
            name_w.as_ptr(),
            0,
            REG_DWORD,
            &value as *const u32 as *const u8,
            size_of::<u32>() as u32,
        )
    };
    if st != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW({name}) failed: {st}"));
    }
    Ok(())
}

fn delete_reg_tree(subkey: &str) {
    let key_w = to_wide(subkey);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, key_w.as_ptr());
    }
}

/// On Windows 11, newly-created system tray icons default to the hidden `^` overflow menu
/// (`IsPromoted` unset in `HKCU\Control Panel\NotifyIconSettings\<id>`).
/// This helper checks our own per-user HKCU NotifyIconSettings entry and sets `IsPromoted = 1`
/// **only if `IsPromoted` is not yet configured** (respecting if the user explicitly unpins it to 0).
pub fn promote_tray_icon_if_unset() {
    let root_w = to_wide("Control Panel\\NotifyIconSettings");
    let exe_val_w = to_wide("ExecutablePath");
    let promo_val_w = to_wide("IsPromoted");

    unsafe {
        let mut root_key: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            root_w.as_ptr(),
            0,
            KEY_READ,
            &mut root_key,
        ) != ERROR_SUCCESS
        {
            return;
        }

        let mut idx: u32 = 0;
        loop {
            let mut sub_buf = [0u16; 128];
            let mut sub_len = sub_buf.len() as u32;
            let st = RegEnumKeyExW(
                root_key,
                idx,
                sub_buf.as_mut_ptr(),
                &mut sub_len,
                null(),
                null_mut(),
                null_mut(),
                null_mut(),
            );
            if st != ERROR_SUCCESS {
                break;
            }
            idx += 1;

            let mut item_key: HKEY = null_mut();
            if RegOpenKeyExW(
                root_key,
                sub_buf.as_ptr(),
                0,
                KEY_READ | KEY_WRITE,
                &mut item_key,
            ) != ERROR_SUCCESS
            {
                continue;
            }

            let mut path_buf = [0u16; 512];
            let mut path_bytes = (path_buf.len() * 2) as u32;
            let mut ty: u32 = 0;
            let has_path = RegQueryValueExW(
                item_key,
                exe_val_w.as_ptr(),
                null(),
                &mut ty,
                path_buf.as_mut_ptr() as *mut u8,
                &mut path_bytes,
            ) == ERROR_SUCCESS;

            if has_path {
                let chars = (path_bytes as usize / 2).min(path_buf.len());
                let exe_str = String::from_utf16_lossy(&path_buf[..chars])
                    .trim_end_matches('\0')
                    .to_ascii_lowercase();
                if exe_str.ends_with("minimal-rgb.exe") {
                    // Only promote if `IsPromoted` does not exist yet.
                    let mut existing: u32 = 0;
                    let mut ex_len = size_of::<u32>() as u32;
                    let mut ex_ty: u32 = 0;
                    let exists = RegQueryValueExW(
                        item_key,
                        promo_val_w.as_ptr(),
                        null(),
                        &mut ex_ty,
                        &mut existing as *mut u32 as *mut u8,
                        &mut ex_len,
                    ) == ERROR_SUCCESS;
                    if !exists {
                        let one: u32 = 1;
                        let _ = RegSetValueExW(
                            item_key,
                            promo_val_w.as_ptr(),
                            0,
                            REG_DWORD,
                            &one as *const u32 as *const u8,
                            size_of::<u32>() as u32,
                        );
                    }
                }
            }

            RegCloseKey(item_key);
        }

        RegCloseKey(root_key);
    }
}

// --- Minimal zero-dependency COM IShellLinkW + IPersistFile + IPropertyStore ---

const CLSID_SHELL_LINK: GUID = GUID {
    data1: 0x00021401,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_ISHELL_LINK_W: GUID = GUID {
    data1: 0x000214F9,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_IPERSIST_FILE: GUID = GUID {
    data1: 0x0000010B,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_IPROPERTY_STORE: GUID = GUID {
    data1: 0x886D8EEB,
    data2: 0x8CF2,
    data3: 0x4446,
    data4: [0x8D, 0x02, 0xCD, 0xBA, 0x1D, 0xBD, 0xCF, 0x99],
};

// System.AppUserModel.ID = {9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3}, pid 5
#[repr(C)]
struct PropertyKey {
    fmtid: GUID,
    pid: u32,
}

const PKEY_APP_USER_MODEL_ID: PropertyKey = PropertyKey {
    fmtid: GUID {
        data1: 0x9F4C2855,
        data2: 0x9F79,
        data3: 0x4B39,
        data4: [0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3],
    },
    pid: 5,
};

#[repr(C)]
struct PropVariantLpwstr {
    vt: u16,
    reserved1: u16,
    reserved2: u16,
    reserved3: u16,
    pwsz_val: *mut u16,
    _pad: usize,
}

const VT_LPWSTR: u16 = 31;

#[repr(C)]
struct IUnknownVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct IShellLinkWVtbl {
    base: IUnknownVtbl,
    get_path: *const c_void,
    get_id_list: *const c_void,
    set_id_list: *const c_void,
    get_description: *const c_void,
    set_description: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
    get_working_directory: *const c_void,
    set_working_directory: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
    get_arguments: *const c_void,
    set_arguments: *const c_void,
    get_hotkey: *const c_void,
    set_hotkey: *const c_void,
    get_show_cmd: *const c_void,
    set_show_cmd: *const c_void,
    get_icon_location: *const c_void,
    set_icon_location: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
    set_relative_path: *const c_void,
    resolve: *const c_void,
    set_path: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
}

#[repr(C)]
struct IPersistFileVtbl {
    base: IUnknownVtbl,
    get_class_id: *const c_void,
    is_dirty: *const c_void,
    load: *const c_void,
    save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
    save_completed: *const c_void,
    get_cur_file: *const c_void,
}

#[repr(C)]
struct IPropertyStoreVtbl {
    base: IUnknownVtbl,
    get_count: *const c_void,
    get_at: *const c_void,
    get_value: *const c_void,
    set_value: unsafe extern "system" fn(
        *mut c_void,
        *const PropertyKey,
        *const PropVariantLpwstr,
    ) -> i32,
    commit: unsafe extern "system" fn(*mut c_void) -> i32,
}

fn create_start_menu_shortcut(
    shortcut_path: &Path,
    target_exe: &Path,
    work_dir: &Path,
) -> Result<(), String> {
    unsafe {
        let hr_init = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let should_uninit = hr_init == S_OK || hr_init == S_FALSE;

        let res = (|| -> Result<(), String> {
            let mut link_ptr: *mut c_void = null_mut();
            let hr = CoCreateInstance(
                &CLSID_SHELL_LINK,
                null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_ISHELL_LINK_W,
                &mut link_ptr,
            );
            if hr < 0 || link_ptr.is_null() {
                return Err(format!("CoCreateInstance(IShellLinkW) failed: 0x{hr:08X}"));
            }

            let vtbl = *(link_ptr as *const *const IShellLinkWVtbl);

            let exe_w = to_wide(&target_exe.to_string_lossy());
            let dir_w = to_wide(&work_dir.to_string_lossy());
            let desc_w = to_wide("Ultra-lightweight motherboard RGB controller");

            let _ = ((*vtbl).set_path)(link_ptr, exe_w.as_ptr());
            let _ = ((*vtbl).set_working_directory)(link_ptr, dir_w.as_ptr());
            let _ = ((*vtbl).set_description)(link_ptr, desc_w.as_ptr());
            let _ = ((*vtbl).set_icon_location)(link_ptr, exe_w.as_ptr(), 0);

            // Attach System.AppUserModel.ID so Windows Start Menu & Taskbar group cleanly
            let mut prop_ptr: *mut c_void = null_mut();
            let hr_qi_prop =
                ((*vtbl).base.query_interface)(link_ptr, &IID_IPROPERTY_STORE, &mut prop_ptr);
            if hr_qi_prop >= 0 && !prop_ptr.is_null() {
                let pvtbl = *(prop_ptr as *const *const IPropertyStoreVtbl);
                let aumid_w = to_wide(APP_USER_MODEL_ID);
                let byte_len = aumid_w.len() * 2;
                let mem = CoTaskMemAlloc(byte_len) as *mut u16;
                if !mem.is_null() {
                    core::ptr::copy_nonoverlapping(aumid_w.as_ptr(), mem, aumid_w.len());
                    let pv = PropVariantLpwstr {
                        vt: VT_LPWSTR,
                        reserved1: 0,
                        reserved2: 0,
                        reserved3: 0,
                        pwsz_val: mem,
                        _pad: 0,
                    };
                    let _ = ((*pvtbl).set_value)(prop_ptr, &PKEY_APP_USER_MODEL_ID, &pv);
                    let _ = ((*pvtbl).commit)(prop_ptr);
                    // PropVariantClear / CoTaskMemFree is optional here; free our allocated copy safely
                    windows_sys::Win32::System::Com::CoTaskMemFree(mem as *const c_void);
                }
                ((*pvtbl).base.release)(prop_ptr);
            }

            let mut pf_ptr: *mut c_void = null_mut();
            let hr_qi_pf =
                ((*vtbl).base.query_interface)(link_ptr, &IID_IPERSIST_FILE, &mut pf_ptr);
            if hr_qi_pf < 0 || pf_ptr.is_null() {
                ((*vtbl).base.release)(link_ptr);
                return Err(format!("QueryInterface(IPersistFile) failed: 0x{hr_qi_pf:08X}"));
            }

            let pf_vtbl = *(pf_ptr as *const *const IPersistFileVtbl);
            let lnk_w = to_wide(&shortcut_path.to_string_lossy());
            let hr_save = ((*pf_vtbl).save)(pf_ptr, lnk_w.as_ptr(), 1);
            ((*pf_vtbl).base.release)(pf_ptr);
            ((*vtbl).base.release)(link_ptr);

            if hr_save < 0 {
                return Err(format!("IPersistFile::Save failed: 0x{hr_save:08X}"));
            }
            Ok(())
        })();

        if should_uninit {
            CoUninitialize();
        }
        res
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}
