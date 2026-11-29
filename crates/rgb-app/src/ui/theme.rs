use core::ffi::c_void;
use core::mem::{size_of, zeroed};
use core::ptr::{null, null_mut};
use rgb_core::{Rgb, ThemePreference, DEFAULT_ACCENT_COLOR};
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
};
use windows_sys::Win32::UI::Controls::{GetComboBoxInfo, COMBOBOXINFO};

const DWMWA_BORDER_COLOR: u32 = 34;

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: u32,
    pub surface: u32,
    pub surface_alt: u32,
    pub input_bg: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_soft: u32,
    pub accent_hover: u32,
    pub accent_pressed: u32,
    pub btn_fill: u32,
    pub btn_hover: u32,
    pub btn_pressed: u32,
    pub card_alpha: u8,
    pub success_text: u32,
    pub warning_bg: u32,
    pub warning_text: u32,
}

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn blend_colorref(a: u32, b: u32, t: f32) -> u32 {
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

fn sky_blue_for_theme(dark: bool) -> u32 {
    let base: Rgb = DEFAULT_ACCENT_COLOR;
    if dark {
        rgb(base.r, base.g, base.b)
    } else {
        rgb(37, 130, 235)
    }
}

impl Theme {
    pub fn dark() -> Self {
        let surface = rgb(21, 24, 31);
        let surface_alt = rgb(30, 34, 44);
        let acc = sky_blue_for_theme(true);
        Self {
            dark: true,
            bg: rgb(13, 15, 20),
            surface,
            surface_alt,
            input_bg: rgb(28, 32, 41),
            border: rgb(46, 52, 66),
            text: rgb(241, 244, 249),
            muted: rgb(148, 156, 173),
            accent: acc,
            accent_soft: blend_colorref(surface, acc, 0.20),
            accent_hover: rgb(118, 180, 252),
            accent_pressed: rgb(72, 142, 230),
            btn_fill: rgb(32, 36, 46),
            btn_hover: blend_colorref(rgb(38, 43, 55), acc, 0.22),
            btn_pressed: blend_colorref(rgb(30, 34, 44), acc, 0.34),
            card_alpha: 204,
            success_text: rgb(74, 222, 128),
            warning_bg: rgb(56, 40, 16),
            warning_text: rgb(253, 214, 112),
        }
    }

    pub fn light() -> Self {
        let surface = rgb(255, 255, 255);
        let surface_alt = rgb(241, 244, 249);
        let acc = sky_blue_for_theme(false);
        Self {
            dark: false,
            bg: rgb(243, 245, 248),
            surface,
            surface_alt,
            input_bg: rgb(255, 255, 255),
            border: rgb(208, 215, 226),
            text: rgb(20, 24, 33),
            muted: rgb(96, 106, 124),
            accent: acc,
            accent_soft: blend_colorref(surface, acc, 0.13),
            accent_hover: rgb(56, 146, 245),
            accent_pressed: rgb(26, 108, 208),
            btn_fill: rgb(246, 248, 251),
            btn_hover: blend_colorref(surface, acc, 0.14),
            btn_pressed: blend_colorref(surface, acc, 0.24),
            card_alpha: 214,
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

fn to_wide_local(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}

/// Enable Windows 10/11 dark-mode menus, scrollbars, and native theme support process-wide.
pub fn apply_app_dark_mode(dark: bool) {
    unsafe {
        let dll = to_wide_local("uxtheme.dll");
        let hmod = LoadLibraryW(dll.as_ptr());
        if hmod.is_null() {
            return;
        }
        // Ordinal 135: SetPreferredAppMode(AllowDark=1, ForceDark=2, ForceLight=3)
        type SetPreferredAppModeFn = unsafe extern "system" fn(i32) -> i32;
        if let Some(f) = GetProcAddress(hmod, 135usize as *const u8) {
            let func: SetPreferredAppModeFn = core::mem::transmute(f);
            func(if dark { 2 } else { 3 });
        }
        // Ordinal 104: FlushMenuThemes()
        type FlushMenuThemesFn = unsafe extern "system" fn();
        if let Some(f) = GetProcAddress(hmod, 104usize as *const u8) {
            let func: FlushMenuThemesFn = core::mem::transmute(f);
            func();
        }
    }
}

/// Apply Win32 UxTheme dark/light styling to a child control (ComboBox, Edit, etc.).
pub fn apply_control_theme(hwnd: HWND, dark: bool, dark_subapp: &str) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let dll = to_wide_local("uxtheme.dll");
        let hmod = LoadLibraryW(dll.as_ptr());
        if hmod.is_null() {
            return;
        }
        // Ordinal 133: AllowDarkModeForWindow(HWND, BOOL) -> BOOL
        type AllowDarkModeForWindowFn = unsafe extern "system" fn(HWND, i32) -> i32;
        if let Some(f) = GetProcAddress(hmod, 133usize as *const u8) {
            let func: AllowDarkModeForWindowFn = core::mem::transmute(f);
            func(hwnd, if dark { 1 } else { 0 });
        }
        type SetWindowThemeFn = unsafe extern "system" fn(HWND, *const u16, *const u16) -> i32;
        if let Some(f) = GetProcAddress(hmod, b"SetWindowTheme\0".as_ptr()) {
            let func: SetWindowThemeFn = core::mem::transmute(f);
            let sub = to_wide_local(if dark { dark_subapp } else { "" });
            func(hwnd, sub.as_ptr(), null());
        }
    }
}

/// Theme a Win32 ComboBox AND its internal dropdown listbox cleanly for Dark or Light mode.
pub fn apply_combobox_theme(combo: HWND, dark: bool) {
    if combo.is_null() {
        return;
    }
    apply_control_theme(combo, dark, "DarkMode_CFD");
    unsafe {
        let mut cbi: COMBOBOXINFO = zeroed();
        cbi.cbSize = size_of::<COMBOBOXINFO>() as u32;
        if GetComboBoxInfo(combo, &mut cbi) != 0 && !cbi.hwndList.is_null() {
            apply_control_theme(cbi.hwndList, dark, "DarkMode_Explorer");
        }
    }
}

pub fn apply_titlebar_theme(hwnd: HWND, dark: bool, accent: u32) {
    apply_app_dark_mode(dark);
    let flag: i32 = if dark { 1 } else { 0 };
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &flag as *const i32 as *const c_void,
            size_of::<i32>() as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &accent as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        );
    }
}

// ============================================================================
// Pure-Rust Minimal Architectural Topographic Backdrop (Zero DLLs, Zero Assets)
// ============================================================================

/// Fill a 32-bit BGRA buffer with a sleek minimalist monochrome slate + cool steel-blue
/// architectural contour backdrop (visible through frosted cards in both Dark & Light modes).
pub fn render_minimal_backdrop_bgra(bgra: &mut [u8], width: i32, height: i32, dark: bool) {
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    let w_usize = width.max(1) as usize;
    let h_usize = height.max(1) as usize;

    for y in 0..h_usize {
        let ny = y as f32 / (h - 1.0).max(1.0);
        let row_off = y * w_usize * 4;
        for x in 0..w_usize {
            let nx = x as f32 / (w - 1.0).max(1.0);

            // Smooth diagonal atmospheric studio sheen (cool slate-blue focal depth, zero rainbow)
            let d1x = nx - 0.16;
            let d1y = ny - 0.14;
            let bloom_tl = (1.0 - (d1x * d1x * 1.45 + d1y * d1y * 1.95)).clamp(0.0, 1.0);
            let bloom_tl = bloom_tl * bloom_tl;

            let d2x = nx - 0.86;
            let d2y = ny - 0.84;
            let bloom_br = (1.0 - (d2x * d2x * 1.55 + d2y * d2y * 1.75)).clamp(0.0, 1.0);
            let bloom_br = bloom_br * bloom_br;

            // Smooth architectural topographic elevation field -> crisp anti-aliased contour lines
            let field = (nx * 2.15 + ny * 1.35)
                + 0.34 * (nx * 4.4 - ny * 2.3 + 0.6).sin()
                + 0.22 * (ny * 5.2 + nx * 1.8 - 0.4).cos()
                + 0.11 * ((nx - ny) * 7.0).sin();

            // Repeating thin anti-aliased contour ridges (every 0.30 elevation step)
            let phase = (field * 3.35).rem_euclid(1.0);
            let dist_line = phase.min(1.0 - phase);
            let contour = (1.0 - dist_line / 0.042).clamp(0.0, 1.0);
            let contour = contour * contour;

            // Subtle crisp micro-dot architectural grid (every 28px)
            let gx = (x % 28) as f32;
            let gy = (y % 28) as f32;
            let dot = if gx <= 1.0 && gy <= 1.0 { 1.0_f32 } else { 0.0_f32 };

            // Edge vignette so center feels spacious and edges feel grounded
            let vx = (nx - 0.5) * 2.0;
            let vy = (ny - 0.5) * 2.0;
            let vig = (1.0 - 0.22 * (vx * vx + vy * vy)).clamp(0.76, 1.0);

            let (r, g, b) = if dark {
                // Deep obsidian-graphite base + cool steel-blue studio depth + crisp slate contour lines
                let base_r = (11.0 + 7.0 * (1.0 - ny)) * vig;
                let base_g = (14.0 + 9.0 * (1.0 - ny)) * vig;
                let base_b = (21.0 + 14.0 * (1.0 - ny)) * vig;

                let r = base_r
                    + 18.0 * bloom_tl
                    + 12.0 * bloom_br
                    + 26.0 * contour
                    + 12.0 * dot;
                let g = base_g
                    + 36.0 * bloom_tl
                    + 26.0 * bloom_br
                    + 42.0 * contour
                    + 16.0 * dot;
                let b = base_b
                    + 64.0 * bloom_tl
                    + 48.0 * bloom_br
                    + 68.0 * contour
                    + 24.0 * dot;
                (r, g, b)
            } else {
                // Crisp minimal silver-alabaster base + soft cool sky-steel mist + fine slate contours
                let base_r = 242.0 - 11.0 * ny;
                let base_g = 245.0 - 9.0 * ny;
                let base_b = 250.0 - 6.0 * ny;

                let r = base_r - 20.0 * bloom_tl - 14.0 * bloom_br - 30.0 * contour - 12.0 * dot;
                let g = base_g - 11.0 * bloom_tl - 8.0 * bloom_br - 22.0 * contour - 10.0 * dot;
                let b = base_b + 4.0 * bloom_tl + 2.0 * bloom_br - 10.0 * contour - 6.0 * dot;
                (r, g, b)
            };

            let i = row_off + x * 4;
            bgra[i] = b.round().clamp(0.0, 255.0) as u8;
            bgra[i + 1] = g.round().clamp(0.0, 255.0) as u8;
            bgra[i + 2] = r.round().clamp(0.0, 255.0) as u8;
            bgra[i + 3] = 255;
        }
    }
}

/// Create a cached 32-bit BGRA DIB with the minimal matte backdrop for the active theme.
pub fn create_minimal_backdrop_dib(width: i32, height: i32, dark: bool) -> HBITMAP {
    let w = width.max(1);
    let h = height.max(1);
    let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
    render_minimal_backdrop_bgra(&mut pixels, w, h, dark);

    unsafe {
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let hdc = CreateCompatibleDC(null_mut());
        let mut bits: *mut c_void = null_mut();
        let hbmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        DeleteDC(hdc);
        if hbmp.is_null() || bits.is_null() {
            if !hbmp.is_null() {
                DeleteObject(hbmp as _);
            }
            return null_mut();
        }
        core::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
        hbmp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_backdrop_dark_stays_neutral_matte_obsidian() {
        let mut px = vec![0u8; 64 * 64 * 4];
        render_minimal_backdrop_bgra(&mut px, 64, 64, true);
        for c in px.chunks_exact(4) {
            assert!(c[2] <= 75 && c[1] <= 115 && c[0] <= 165);
            assert!(c[0] >= c[2]); // cool slate/steel-blue harmony, never warm/pink
            assert_eq!(c[3], 255);
        }
    }

    #[test]
    fn minimal_backdrop_light_stays_clean_neutral_alabaster() {
        let mut px = vec![0u8; 64 * 64 * 4];
        render_minimal_backdrop_bgra(&mut px, 64, 64, false);
        for c in px.chunks_exact(4) {
            assert!(c[0] >= 210 && c[1] >= 195 && c[2] >= 175);
            assert!(c[0] >= c[2]); // cool minimal silver-blue harmony
            assert_eq!(c[3], 255);
        }
    }
}
