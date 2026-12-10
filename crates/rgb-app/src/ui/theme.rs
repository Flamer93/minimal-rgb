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
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;

/// Concentric border-radius tokens (logical px before DPI scale).
/// Rule: outer_radius = inner_radius + gap/padding between the nested edges.
pub mod radii {
    /// Micro marks: picker dots, thumbs, tiny chips.
    pub const XS: i32 = 5;
    /// Compact controls: checkbox box, small indicators.
    pub const SM: i32 = 7;
    /// Standard controls: buttons, inputs, tab cells, swatches, pills, dropdown edit.
    pub const MD: i32 = 10;
    /// Cards / frosted panels that nest MD controls with ~8px inset.
    pub const LG: i32 = MD + 8;
    /// Outer shells / tab track / light panel wrapping LG content with ~6px inset.
    pub const XL: i32 = LG + 6;

    /// Concentric outer radius for a nested chrome pair.
    #[inline]
    pub const fn concentric(inner: i32, gap: i32) -> i32 {
        inner + gap
    }
}

/// Quiet spacing rhythm used across chrome (logical px). Larger scale for premium breathing room.
pub mod space {
    pub const XS: i32 = 6;
    pub const SM: i32 = 10;
    pub const MD: i32 = 14;
    pub const LG: i32 = 20;
    /// Outer window content padding.
    pub const XL: i32 = 28;
}

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: u32,
    pub surface: u32,
    pub surface_alt: u32,
    pub input_bg: u32,
    pub border: u32,
    pub border_strong: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_pressed: u32,
    pub btn_fill: u32,
    pub btn_hover: u32,
    pub btn_pressed: u32,
    pub card_alpha: u8,
    pub success_text: u32,
    pub warning_bg: u32,
    pub warning_text: u32,
    /// Hairline separator / divider tone (quieter than border).
    pub hairline: u32,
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

/// Restrained interactive accent — cool neutral with a faint blue cast for focus/active only.
fn accent_for_theme(dark: bool) -> u32 {
    let base: Rgb = DEFAULT_ACCENT_COLOR;
    if dark {
        // Soften the stock sky accent into a quieter steel highlight.
        blend_colorref(rgb(210, 214, 220), rgb(base.r, base.g, base.b), 0.42)
    } else {
        // Charcoal-steel for light chrome — premium, not loud blue.
        rgb(36, 40, 48)
    }
}

impl Theme {
    pub fn dark() -> Self {
        let bg = rgb(8, 8, 10);
        let surface = rgb(20, 20, 23);
        let surface_alt = rgb(30, 30, 34);
        let border = rgb(48, 48, 54);
        let acc = accent_for_theme(true);
        Self {
            dark: true,
            bg,
            surface,
            surface_alt,
            input_bg: rgb(24, 24, 27),
            border,
            border_strong: rgb(72, 72, 80),
            text: rgb(248, 248, 250),
            muted: rgb(148, 148, 156),
            accent: acc,
            accent_hover: blend_colorref(acc, rgb(255, 255, 255), 0.20),
            accent_pressed: blend_colorref(acc, rgb(0, 0, 0), 0.24),
            btn_fill: rgb(30, 30, 34),
            btn_hover: blend_colorref(rgb(38, 38, 44), acc, 0.12),
            btn_pressed: blend_colorref(rgb(26, 26, 30), acc, 0.18),
            // Slightly more glass so the richer backdrop reads through cards.
            card_alpha: 220,
            success_text: rgb(110, 198, 140),
            warning_bg: rgb(42, 34, 20),
            warning_text: rgb(230, 198, 120),
            hairline: rgb(38, 38, 44),
        }
    }

    pub fn light() -> Self {
        // Porcelain studio — soft glass cards over a warm-cool wash
        let bg = rgb(240, 239, 242);
        let surface = rgb(250, 249, 252);
        let surface_alt = rgb(236, 235, 240);
        let border = rgb(206, 205, 212);
        let acc = accent_for_theme(false);
        Self {
            dark: false,
            bg,
            surface,
            surface_alt,
            input_bg: rgb(253, 252, 254),
            border,
            border_strong: rgb(160, 158, 168),
            text: rgb(16, 16, 20),
            muted: rgb(104, 104, 114),
            accent: acc,
            accent_hover: blend_colorref(acc, rgb(255, 255, 255), 0.12),
            accent_pressed: blend_colorref(acc, rgb(0, 0, 0), 0.18),
            btn_fill: rgb(246, 245, 248),
            btn_hover: blend_colorref(surface, acc, 0.07),
            btn_pressed: blend_colorref(surface, acc, 0.14),
            card_alpha: 186,
            success_text: rgb(22, 120, 64),
            warning_bg: rgb(252, 246, 230),
            warning_text: rgb(120, 72, 20),
            hairline: rgb(216, 214, 222),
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
///
/// The combo *shell* is intentionally unthemed (`SetWindowTheme("", "")`) so CFD does not
/// paint a light rectangular frame around our owner-draw / subclassed rounded chrome.
/// The dropdown listbox still gets DarkMode_Explorer in dark mode.
pub fn apply_combobox_theme(combo: HWND, dark: bool) {
    if combo.is_null() {
        return;
    }
    unsafe {
        let dll = to_wide_local("uxtheme.dll");
        let hmod = LoadLibraryW(dll.as_ptr());
        if !hmod.is_null() {
            type AllowDarkModeForWindowFn = unsafe extern "system" fn(HWND, i32) -> i32;
            if let Some(f) = GetProcAddress(hmod, 133usize as *const u8) {
                let func: AllowDarkModeForWindowFn = core::mem::transmute(f);
                func(combo, if dark { 1 } else { 0 });
            }
            type SetWindowThemeFn = unsafe extern "system" fn(HWND, *const u16, *const u16) -> i32;
            if let Some(f) = GetProcAddress(hmod, b"SetWindowTheme\0".as_ptr()) {
                let func: SetWindowThemeFn = core::mem::transmute(f);
                let empty = to_wide_local("");
                // Empty theme on the shell — kills the white/system CFD outer box.
                func(combo, empty.as_ptr(), empty.as_ptr());
            }
        }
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
    // Quiet window border: use hairline charcoal/silver instead of loud accent chrome.
    let border = if dark {
        rgb(42, 42, 46)
    } else {
        rgb(214, 214, 218)
    };
    let _ = accent; // retained in signature for call-site compatibility
    // Without these the title bar takes the Windows accent colour (when "Show accent colour on
    // title bars" is on) or the stock dark/light caption, and reads as a band across the top.
    let caption = backdrop_top_edge_color(dark);
    let caption_text = if dark {
        Theme::dark().muted
    } else {
        Theme::light().muted
    };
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
            &border as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        );
        // Windows 11 only; older builds reject the attributes and keep the stock caption.
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR,
            &caption as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR,
            &caption_text as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        );
    }
}

/// Flat colour that continues the backdrop's top row, so the system title bar sits on the same
/// surface as the window instead of forming its own band. The backdrop shades left to right, so
/// this is the middle of that row's range, which keeps the step at either end as small as a
/// single colour allows. The outer tenths are skipped so contour lines and grid dots don't pull it.
pub fn backdrop_top_edge_color(dark: bool) -> u32 {
    const SAMPLES: usize = 512;
    let mut px = vec![0u8; SAMPLES * 2 * 4];
    render_minimal_backdrop_bgra(&mut px, SAMPLES as i32, 2, dark);
    let mid = |channel: usize| {
        let mut row: Vec<u8> = px[..SAMPLES * 4]
            .chunks_exact(4)
            .map(|c| c[channel])
            .collect();
        row.sort_unstable();
        let lo = row[SAMPLES / 10] as u16;
        let hi = row[SAMPLES - 1 - SAMPLES / 10] as u16;
        ((lo + hi + 1) / 2) as u8
    };
    rgb(mid(2), mid(1), mid(0))
}

// ============================================================================
// Pure-Rust Minimal Architectural Topographic Backdrop (Zero DLLs, Zero Assets)
// Quiet charcoal/alabaster depth — no loud color blooms or decorative glow.
// ============================================================================

/// Fill a 32-bit BGRA buffer with a cinematic studio backdrop (still near-neutral).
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

            // Twin soft key lights — upper-left graphite lift, lower-right warm sink.
            let d1x = nx - 0.14;
            let d1y = ny - 0.08;
            let shade_tl = (1.0 - (d1x * d1x * 1.35 + d1y * d1y * 1.85)).clamp(0.0, 1.0);
            let shade_tl = shade_tl * shade_tl;

            let d2x = nx - 0.88;
            let d2y = ny - 0.90;
            let shade_br = (1.0 - (d2x * d2x * 1.45 + d2y * d2y * 1.65)).clamp(0.0, 1.0);
            let shade_br = shade_br * shade_br;

            // Broader topographic hairlines — more presence, still quiet.
            let field = (nx * 1.95 + ny * 1.25)
                + 0.34 * (nx * 3.6 - ny * 2.15 + 0.4).sin()
                + 0.20 * (ny * 4.9 + nx * 1.35 - 0.25).cos()
                + 0.10 * (nx * 7.2 + ny * 5.1).sin();
            let phase = (field * 2.55).rem_euclid(1.0);
            let dist_line = phase.min(1.0 - phase);
            let contour = (1.0 - dist_line / 0.046).clamp(0.0, 1.0);
            let contour = contour * contour * 0.72;

            // Micro grid — sparse hardware-plot feel
            let gx = (x % 36) as f32;
            let gy = (y % 36) as f32;
            let dot = if gx <= 1.0 && gy <= 1.0 {
                0.70_f32
            } else {
                0.0_f32
            };

            // Stronger vignette for depth around the chrome.
            let vx = (nx - 0.5) * 2.0;
            let vy = (ny - 0.48) * 2.0;
            let vig = (1.0 - 0.28 * (vx * vx * 0.85 + vy * vy)).clamp(0.72, 1.0);

            // Soft centre bloom so the colour wheel area sits in a quiet pool of light.
            let cx = nx - 0.32;
            let cy = ny - 0.42;
            let bloom = (1.0 - (cx * cx * 3.2 + cy * cy * 2.6).sqrt()).clamp(0.0, 1.0);
            let bloom = bloom * bloom * 0.55;

            let (r, g, b) = if dark {
                // Obsidian studio: cool lift TL, faint warm ember BR — never purple.
                let base = (7.0 + 7.0 * (1.0 - ny)) * vig;
                let lift = 11.0 * shade_tl + 7.0 * shade_br + 14.0 * contour + 6.0 * dot + 9.0 * bloom;
                let v = base + lift;
                let warm = 1.6 * shade_br + 0.8 * bloom;
                let cool = 1.4 * shade_tl;
                (v + warm * 0.35, v + 0.2 + cool * 0.15, v + 0.9 + cool * 0.55)
            } else {
                // Porcelain studio: soft warm key, cool shade sinks.
                let base_r = 248.0 - 10.0 * ny;
                let base_g = 247.0 - 9.0 * ny;
                let base_b = 246.0 - 7.0 * ny;
                let sink = 14.0 * shade_tl + 10.0 * shade_br + 18.0 * contour + 7.0 * dot;
                let lift = 8.0 * bloom;
                (
                    base_r - sink * 0.92 + lift,
                    base_g - sink * 0.96 + lift * 0.92,
                    base_b - sink * 1.05 + lift * 0.78,
                )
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
    fn radii_are_concentric() {
        assert_eq!(radii::LG, radii::concentric(radii::MD, 8));
        assert_eq!(radii::XL, radii::concentric(radii::LG, 6));
        assert!(radii::XS < radii::SM);
        assert!(radii::SM < radii::MD);
        assert!(radii::MD < radii::LG);
        assert!(radii::LG < radii::XL);
    }

    #[test]
    fn spacing_scale_is_monotonic() {
        assert!(space::XS < space::SM);
        assert!(space::SM < space::MD);
        assert!(space::MD < space::LG);
        assert!(space::LG < space::XL);
        assert_eq!(space::XL, 28);
    }

    #[test]
    fn minimal_backdrop_dark_stays_neutral_matte_obsidian() {
        let mut px = vec![0u8; 64 * 64 * 4];
        render_minimal_backdrop_bgra(&mut px, 64, 64, true);
        for c in px.chunks_exact(4) {
            // Quiet charcoal — channels stay close and dark (tiny warm/cool cast OK)
            assert!(c[2] <= 62 && c[1] <= 62 && c[0] <= 64);
            let max = c[0].max(c[1]).max(c[2]);
            let min = c[0].min(c[1]).min(c[2]);
            assert!(max - min <= 14, "dark backdrop must stay near-neutral");
            assert_eq!(c[3], 255);
        }
    }

    #[test]
    fn minimal_backdrop_light_stays_clean_neutral_alabaster() {
        let mut px = vec![0u8; 64 * 64 * 4];
        render_minimal_backdrop_bgra(&mut px, 64, 64, false);
        for c in px.chunks_exact(4) {
            assert!(c[0] >= 190 && c[1] >= 190 && c[2] >= 190);
            let max = c[0].max(c[1]).max(c[2]);
            let min = c[0].min(c[1]).min(c[2]);
            assert!(max - min <= 18, "light backdrop must stay near-neutral");
            assert_eq!(c[3], 255);
        }
    }

    #[test]
    fn title_bar_colour_stays_within_the_backdrop_top_row() {
        for dark in [true, false] {
            const W: usize = 1450;
            let mut px = vec![0u8; W * 2 * 4];
            render_minimal_backdrop_bgra(&mut px, W as i32, 2, dark);
            let edge = backdrop_top_edge_color(dark);
            let channels = [edge & 0xFF, (edge >> 8) & 0xFF, (edge >> 16) & 0xFF];
            // BGRA buffer against an RGB colour: channel 0 of the colour is byte 2 of the pixel.
            for (i, value) in channels.iter().enumerate() {
                let row = px[..W * 4].chunks_exact(4).map(|c| c[2 - i] as u32);
                let (min, max) = row.fold((255, 0), |(lo, hi), v| (lo.min(v), hi.max(v)));
                assert!(*value >= min && *value <= max);
            }
        }
    }

    #[test]
    fn dark_and_light_themes_use_restrained_neutrals() {
        let d = Theme::dark();
        let l = Theme::light();
        assert!(d.dark && !l.dark);
        // Dark surfaces should be near-black charcoal family
        assert!((d.bg & 0xFF) < 20);
        assert!((d.surface & 0xFF) < 30);
        // Light surfaces stay high-key neutrals without opaque pure-white cards
        assert!((l.bg & 0xFF) > 230);
        assert!((l.surface & 0xFF) > 240);
        assert!((l.surface & 0xFF) < 255);
    }
}
