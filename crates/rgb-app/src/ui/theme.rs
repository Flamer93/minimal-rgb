use core::mem::size_of;
use core::ptr::{null, null_mut};
use rgb_core::ThemePreference;
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
};

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: u32,
    pub surface: u32,
    pub surface_alt: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub success_text: u32,
    pub warning_bg: u32,
    pub warning_text: u32,
}

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: rgb(18, 18, 22),
            surface: rgb(28, 28, 34),
            surface_alt: rgb(38, 38, 46),
            border: rgb(56, 56, 66),
            text: rgb(245, 245, 248),
            muted: rgb(156, 158, 170),
            accent: rgb(96, 165, 250),
            success_text: rgb(74, 222, 128),
            warning_bg: rgb(58, 42, 16),
            warning_text: rgb(253, 214, 112),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: rgb(243, 245, 249),
            surface: rgb(255, 255, 255),
            surface_alt: rgb(232, 236, 244),
            border: rgb(206, 212, 224),
            text: rgb(20, 22, 28),
            muted: rgb(96, 104, 120),
            accent: rgb(37, 99, 235),
            success_text: rgb(21, 128, 61),
            warning_bg: rgb(254, 243, 199),
            warning_text: rgb(146, 64, 14),
        }
    }

    pub fn for_preference(pref: ThemePreference) -> Self {
        match pref {
            ThemePreference::Dark => Self::dark(),
            ThemePreference::Light => Self::light(),
            ThemePreference::System => {
                if is_dark_mode() {
                    Self::dark()
                } else {
                    Self::light()
                }
            }
        }
    }
}

pub fn is_dark_mode() -> bool {
    let key_w: Vec<u16> =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
            .encode_utf16()
            .chain(core::iter::once(0))
            .collect();
    let val_w: Vec<u16> = "AppsUseLightTheme"
        .encode_utf16()
        .chain(core::iter::once(0))
        .collect();
    let mut hkey: HKEY = null_mut();
    let st = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if st != ERROR_SUCCESS {
        return true;
    }
    let mut ty: u32 = 0;
    let mut val: u32 = 1;
    let mut len: u32 = size_of::<u32>() as u32;
    let ok = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            null(),
            &mut ty,
            &mut val as *mut u32 as *mut u8,
            &mut len,
        ) == ERROR_SUCCESS
            && ty == REG_DWORD
    };
    unsafe {
        RegCloseKey(hkey);
    }
    if ok {
        val == 0
    } else {
        true
    }
}

pub fn apply_titlebar_theme(hwnd: HWND, dark: bool) {
    let flag: i32 = if dark { 1 } else { 0 };
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &flag as *const i32 as *const core::ffi::c_void,
            size_of::<i32>() as u32,
        );
    }
}
