use core::mem::size_of;
use core::ptr::{null, null_mut};
use rgb_core::{Rgb, ThemePreference};
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
};

const DWMWA_BORDER_COLOR: u32 = 34;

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
    pub accent_soft: u32,
    pub success_text: u32,
    pub warning_bg: u32,
    pub warning_text: u32,
}

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn blend_colorref(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ar = (a & 0xFF) as f32;
    let ag = ((a >> 8) & 0xFF) as f32;
    let ab = ((a >> 16) & 0xFF) as f32;
    let br = (b & 0xFF) as f32;
    let bg = ((b >> 8) & 0xFF) as f32;
    let bb = ((b >> 16) & 0xFF) as f32;
    let r = (ar + (br - ar) * t).round().clamp(0.0, 255.0) as u8;
    let g = (ag + (bg - ag) * t).round().clamp(0.0, 255.0) as u8;
    let bl = (ab + (bb - ab) * t).round().clamp(0.0, 255.0) as u8;
    rgb(r, g, bl)
}

fn tune_accent_for_theme(accent: Rgb, dark: bool) -> u32 {
    if dark {
        return rgb(accent.r, accent.g, accent.b);
    }
    // In light mode, gently deepen bright pastel accents so borders & highlights stay crisp on white cards.
    let luma = (0.299 * accent.r as f32 + 0.587 * accent.g as f32 + 0.114 * accent.b as f32) / 255.0;
    if luma > 0.62 {
        let mut hsv = accent.to_hsv();
        hsv.s = (hsv.s * 1.15).clamp(0.0, 1.0);
        hsv.v = (hsv.v * 0.78).clamp(0.0, 1.0);
        let c = hsv.to_rgb();
        rgb(c.r, c.g, c.b)
    } else {
        rgb(accent.r, accent.g, accent.b)
    }
}

impl Theme {
    pub fn dark_with_accent(accent: Rgb) -> Self {
        let surface = rgb(28, 28, 34);
        let acc = tune_accent_for_theme(accent, true);
        Self {
            dark: true,
            bg: rgb(18, 18, 22),
            surface,
            surface_alt: rgb(38, 38, 46),
            border: rgb(56, 56, 66),
            text: rgb(245, 245, 248),
            muted: rgb(156, 158, 170),
            accent: acc,
            accent_soft: blend_colorref(surface, acc, 0.18),
            success_text: rgb(74, 222, 128),
            warning_bg: rgb(58, 42, 16),
            warning_text: rgb(253, 214, 112),
        }
    }

    pub fn light_with_accent(accent: Rgb) -> Self {
        let surface = rgb(255, 255, 255);
        let acc = tune_accent_for_theme(accent, false);
        Self {
            dark: false,
            bg: rgb(243, 245, 249),
            surface,
            surface_alt: rgb(232, 236, 244),
            border: rgb(206, 212, 224),
            text: rgb(20, 22, 28),
            muted: rgb(96, 104, 120),
            accent: acc,
            accent_soft: blend_colorref(surface, acc, 0.14),
            success_text: rgb(21, 128, 61),
            warning_bg: rgb(254, 243, 199),
            warning_text: rgb(146, 64, 14),
        }
    }

    pub fn for_preference(pref: ThemePreference, accent: Rgb) -> Self {
        match pref {
            ThemePreference::Dark => Self::dark_with_accent(accent),
            ThemePreference::Light => Self::light_with_accent(accent),
            ThemePreference::System => {
                if is_dark_mode() {
                    Self::dark_with_accent(accent)
                } else {
                    Self::light_with_accent(accent)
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

pub fn apply_titlebar_theme(hwnd: HWND, dark: bool, accent: u32) {
    let flag: i32 = if dark { 1 } else { 0 };
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &flag as *const i32 as *const core::ffi::c_void,
            size_of::<i32>() as u32,
        );
        // Subtle Windows 11 accent-tinted outer frame border (ignored gracefully on Win10).
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &accent as *const u32 as *const core::ffi::c_void,
            size_of::<u32>() as u32,
        );
    }
}
