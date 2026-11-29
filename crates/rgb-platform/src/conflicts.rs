use core::mem::{size_of, zeroed};
use core::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    REG_DWORD,
};

const COMPETING_PROCESSES: &[(&str, &str)] = &[
    ("lightingservice.exe", "ASUS LightingService"),
    ("armourycrate.service.exe", "ASUS Armoury Crate"),
    ("ledkeeper2.exe", "MSI Mystic Light (LEDKeeper2)"),
    ("msi.centralserver.exe", "MSI Center"),
    ("gcc.exe", "Gigabyte Control Center"),
    ("gbt_dl_lib.exe", "Gigabyte Dynamic Lighting Bridge"),
    ("gbtcloudmatrix.exe", "Gigabyte Cloud Matrix"),
    ("selled.exe", "Gigabyte RGB Fusion"),
    ("asrpolychromergb.exe", "ASRock Polychrome RGB"),
];

const MOBO_VID_MARKERS: &[&str] = &[
    "VID_048D", "VID_0B05", "VID_1462", "VID_0DB0", "VID_26CE",
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConflictReport {
    pub dynamic_lighting_enabled: bool,
    pub competing_services: Vec<String>,
}

impl ConflictReport {
    pub fn has_any(&self) -> bool {
        self.dynamic_lighting_enabled || !self.competing_services.is_empty()
    }

    pub fn summary_line(&self) -> Option<String> {
        let mut parts = Vec::new();
        if self.dynamic_lighting_enabled {
            parts.push("Windows Dynamic Lighting is ON for motherboard".to_string());
        }
        if !self.competing_services.is_empty() {
            parts.push(format!("Running: {}", self.competing_services.join(", ")));
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }
}

/// One-shot, zero-WMI check for competing vendor RGB services and Windows 11 Dynamic Lighting.
pub fn detect_conflicts() -> ConflictReport {
    ConflictReport {
        dynamic_lighting_enabled: is_windows_dynamic_lighting_conflicting(),
        competing_services: find_competing_processes(),
    }
}

fn read_dword(root: HKEY, subkey: &str, value: &str) -> Option<u32> {
    let key_w = to_wide(subkey);
    let val_w = to_wide(value);
    let mut hkey: HKEY = null_mut();
    let st = unsafe { RegOpenKeyExW(root, key_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if st != ERROR_SUCCESS {
        return None;
    }
    let mut ty: u32 = 0;
    let mut data: u32 = 0;
    let mut len: u32 = size_of::<u32>() as u32;
    let ok = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            null(),
            &mut ty,
            &mut data as *mut u32 as *mut u8,
            &mut len,
        ) == ERROR_SUCCESS
            && ty == REG_DWORD
    };
    unsafe {
        RegCloseKey(hkey);
    }
    if ok {
        Some(data)
    } else {
        None
    }
}

/// Returns true only when Windows Dynamic Lighting is globally ON *and* is actively claiming
/// at least one motherboard LampArray device (or no per-device disable override exists).
fn is_windows_dynamic_lighting_conflicting() -> bool {
    let global_on = read_dword(
        HKEY_CURRENT_USER,
        "Software\\Microsoft\\Lighting",
        "AmbientLightingEnabled",
    )
    .unwrap_or(0)
        != 0;
    if !global_on {
        return false;
    }

    // Inspect per-device settings under Software\Microsoft\Lighting\Devices
    let devices_key = to_wide("Software\\Microsoft\\Lighting\\Devices");
    let mut hkey: HKEY = null_mut();
    let st = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, devices_key.as_ptr(), 0, KEY_READ, &mut hkey) };
    if st != ERROR_SUCCESS {
        return true;
    }

    let mut found_mobo_device = false;
    let mut any_mobo_enabled = false;
    let mut idx: u32 = 0;
    let mut name_buf = [0u16; 260];

    loop {
        let mut name_len: u32 = name_buf.len() as u32;
        let res = unsafe {
            RegEnumKeyExW(
                hkey,
                idx,
                name_buf.as_mut_ptr(),
                &mut name_len,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if res != ERROR_SUCCESS {
            break;
        }
        idx += 1;

        let sub_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let upper = sub_name.to_ascii_uppercase();
        if MOBO_VID_MARKERS.iter().any(|m| upper.contains(m)) {
            found_mobo_device = true;
            let full = format!("Software\\Microsoft\\Lighting\\Devices\\{sub_name}");
            let dev_enabled =
                read_dword(HKEY_CURRENT_USER, &full, "AmbientLightingEnabled").unwrap_or(1) != 0;
            if dev_enabled {
                any_mobo_enabled = true;
            }
        }
    }

    unsafe {
        RegCloseKey(hkey);
    }

    if found_mobo_device {
        any_mobo_enabled
    } else {
        // No motherboard LampArray key found; don't pester the user for mouse/keyboard Dynamic Lighting.
        false
    }
}

fn find_competing_processes() -> Vec<String> {
    let mut found = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return found;
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let nul = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..nul]).to_ascii_lowercase();
                for &(exe, label) in COMPETING_PROCESSES {
                    if name == exe && !found.iter().any(|s| s == label) {
                        found.push(label.to_string());
                    }
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    found
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}
