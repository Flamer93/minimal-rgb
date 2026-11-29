use core::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ,
};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MotherboardInfo {
    pub manufacturer: String,
    pub product: String,
    pub bios_version: String,
}

impl MotherboardInfo {
    pub fn display_label(&self) -> String {
        match (self.manufacturer.is_empty(), self.product.is_empty()) {
            (false, false) => format!("{} {}", self.manufacturer, self.product),
            (true, false) => self.product.clone(),
            (false, true) => self.manufacturer.clone(),
            (true, true) => "Unknown Motherboard".to_string(),
        }
    }
}

/// Fast (< 1 ms), zero-WMI motherboard identification using Windows' SMBIOS-populated
/// BIOS registry key (`HKLM\HARDWARE\DESCRIPTION\System\BIOS`).
pub fn read_motherboard_info() -> MotherboardInfo {
    let key_path = to_wide("HARDWARE\\DESCRIPTION\\System\\BIOS");
    let mut hkey: HKEY = null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            key_path.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if status != ERROR_SUCCESS {
        return MotherboardInfo::default();
    }

    let manufacturer = query_reg_sz(hkey, "BaseBoardManufacturer");
    let product = query_reg_sz(hkey, "BaseBoardProduct");
    let bios_version = query_reg_sz(hkey, "BIOSVersion");

    unsafe {
        RegCloseKey(hkey);
    }

    MotherboardInfo {
        manufacturer,
        product,
        bios_version,
    }
}

fn query_reg_sz(hkey: HKEY, name: &str) -> String {
    let wname = to_wide(name);
    let mut value_type: u32 = 0;
    let mut byte_len: u32 = 0;
    let st = unsafe {
        RegQueryValueExW(
            hkey,
            wname.as_ptr(),
            null(),
            &mut value_type,
            null_mut(),
            &mut byte_len,
        )
    };
    if st != ERROR_SUCCESS || value_type != REG_SZ || byte_len < 2 {
        return String::new();
    }
    let mut buf = vec![0u16; (byte_len as usize).div_ceil(2)];
    let st2 = unsafe {
        RegQueryValueExW(
            hkey,
            wname.as_ptr(),
            null(),
            &mut value_type,
            buf.as_mut_ptr() as *mut u8,
            &mut byte_len,
        )
    };
    if st2 != ERROR_SUCCESS {
        return String::new();
    }
    let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..nul]).trim().to_string()
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}
