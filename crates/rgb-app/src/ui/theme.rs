use core::ffi::c_void;
use core::mem::{size_of, zeroed};
use core::ptr::{null, null_mut};
use rgb_core::{Rgb, ThemePreference, DEFAULT_ACCENT_COLOR};
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND, RECT};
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

/// Compact cover-cropped rainbow wave background asset (~37 KB JPEG), embedded into the binary.
static BG_WAVE_JPEG: &[u8] = include_bytes!("../../assets/bg-wave.jpg");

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
        // Slightly richer Sky Blue in Light Mode for crisp contrast on frosted white cards.
        rgb(37, 130, 235)
    }
}

impl Theme {
    pub fn dark() -> Self {
        let surface = rgb(24, 25, 33);
        let surface_alt = rgb(36, 38, 49);
        let acc = sky_blue_for_theme(true);
        Self {
            dark: true,
            bg: rgb(16, 17, 22),
            surface,
            surface_alt,
            input_bg: rgb(32, 34, 44),
            border: rgb(64, 67, 82),
            text: rgb(244, 246, 251),
            muted: rgb(166, 170, 186),
            accent: acc,
            accent_soft: blend_colorref(surface, acc, 0.22),
            accent_hover: rgb(118, 180, 252),
            accent_pressed: rgb(72, 142, 230),
            btn_fill: rgb(40, 42, 54),
            btn_hover: blend_colorref(rgb(44, 47, 60), acc, 0.24),
            btn_pressed: blend_colorref(rgb(36, 39, 50), acc, 0.36),
            card_alpha: 214,
            success_text: rgb(74, 222, 128),
            warning_bg: rgb(58, 42, 16),
            warning_text: rgb(253, 214, 112),
        }
    }

    pub fn light() -> Self {
        let surface = rgb(255, 255, 255);
        let surface_alt = rgb(238, 242, 249);
        let acc = sky_blue_for_theme(false);
        Self {
            dark: false,
            bg: rgb(244, 246, 251),
            surface,
            surface_alt,
            input_bg: rgb(255, 255, 255),
            border: rgb(198, 206, 220),
            text: rgb(20, 23, 31),
            muted: rgb(92, 100, 118),
            accent: acc,
            accent_soft: blend_colorref(surface, acc, 0.14),
            accent_hover: rgb(56, 146, 245),
            accent_pressed: rgb(26, 108, 208),
            btn_fill: rgb(244, 247, 252),
            btn_hover: blend_colorref(surface, acc, 0.14),
            btn_pressed: blend_colorref(surface, acc, 0.24),
            card_alpha: 222,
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
        // Subtle Windows 11 Sky Blue outer frame border (ignored gracefully on Win10).
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &accent as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        );
    }
}

// ============================================================================
// Compact Zero-Dependency Wave Background Decoder (inbox Windows GDI+)
// ============================================================================

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: *const c_void,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[repr(C)]
struct GpRect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[repr(C)]
struct BitmapData {
    width: u32,
    height: u32,
    stride: i32,
    pixel_format: i32,
    scan0: *mut u8,
    reserved: usize,
}

const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;
const IMAGE_LOCK_MODE_READ: u32 = 1;
const INTERPOLATION_HIGH_QUALITY_BICUBIC: i32 = 7;

/// Decode the embedded rainbow wave JPEG once via inbox `gdiplus.dll` + `shlwapi.dll` and render
/// a single cached 32-bit BGRA DIB scaled to `(width, height)` for the active Dark or Light theme.
pub fn create_wave_background_dib(width: i32, height: i32, dark: bool) -> HBITMAP {
    let w = width.max(1);
    let h = height.max(1);
    let Some(mut pixels) = decode_embedded_wave_bgra(w, h) else {
        return null_mut();
    };
    transform_wave_pixels(&mut pixels, dark);

    unsafe {
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h; // top-down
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

fn decode_embedded_wave_bgra(target_w: i32, target_h: i32) -> Option<Vec<u8>> {
    unsafe {
        let gdiplus_dll = to_wide_local("gdiplus.dll");
        let shlwapi_dll = to_wide_local("shlwapi.dll");
        let h_gdip = LoadLibraryW(gdiplus_dll.as_ptr());
        let h_shlw = LoadLibraryW(shlwapi_dll.as_ptr());
        if h_gdip.is_null() || h_shlw.is_null() {
            return None;
        }

        type SHCreateMemStreamFn = unsafe extern "system" fn(*const u8, u32) -> *mut c_void;
        type GdiplusStartupFn =
            unsafe extern "system" fn(*mut usize, *const GdiplusStartupInput, *mut c_void) -> i32;
        type GdiplusShutdownFn = unsafe extern "system" fn(usize);
        type GdipCreateBitmapFromStreamFn =
            unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
        type GdipCreateBitmapFromScan0Fn =
            unsafe extern "system" fn(i32, i32, i32, i32, *mut u8, *mut *mut c_void) -> i32;
        type GdipGetImageGraphicsContextFn =
            unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
        type GdipSetInterpolationModeFn = unsafe extern "system" fn(*mut c_void, i32) -> i32;
        type GdipDrawImageRectIFn =
            unsafe extern "system" fn(*mut c_void, *mut c_void, i32, i32, i32, i32) -> i32;
        type GdipDeleteGraphicsFn = unsafe extern "system" fn(*mut c_void) -> i32;
        type GdipBitmapLockBitsFn = unsafe extern "system" fn(
            *mut c_void,
            *const GpRect,
            u32,
            i32,
            *mut BitmapData,
        ) -> i32;
        type GdipBitmapUnlockBitsFn =
            unsafe extern "system" fn(*mut c_void, *mut BitmapData) -> i32;
        type GdipDisposeImageFn = unsafe extern "system" fn(*mut c_void) -> i32;
        type IUnknownReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;

        let sh_create_mem_stream: SHCreateMemStreamFn =
            core::mem::transmute(GetProcAddress(h_shlw, b"SHCreateMemStream\0".as_ptr())?);
        let gdip_startup: GdiplusStartupFn =
            core::mem::transmute(GetProcAddress(h_gdip, b"GdiplusStartup\0".as_ptr())?);
        let gdip_shutdown: GdiplusShutdownFn =
            core::mem::transmute(GetProcAddress(h_gdip, b"GdiplusShutdown\0".as_ptr())?);
        let gdip_from_stream: GdipCreateBitmapFromStreamFn = core::mem::transmute(
            GetProcAddress(h_gdip, b"GdipCreateBitmapFromStream\0".as_ptr())?,
        );
        let gdip_from_scan0: GdipCreateBitmapFromScan0Fn = core::mem::transmute(
            GetProcAddress(h_gdip, b"GdipCreateBitmapFromScan0\0".as_ptr())?,
        );
        let gdip_get_gfx: GdipGetImageGraphicsContextFn = core::mem::transmute(
            GetProcAddress(h_gdip, b"GdipGetImageGraphicsContext\0".as_ptr())?,
        );
        let gdip_set_interp: GdipSetInterpolationModeFn = core::mem::transmute(
            GetProcAddress(h_gdip, b"GdipSetInterpolationMode\0".as_ptr())?,
        );
        let gdip_draw_rect: GdipDrawImageRectIFn =
            core::mem::transmute(GetProcAddress(h_gdip, b"GdipDrawImageRectI\0".as_ptr())?);
        let gdip_del_gfx: GdipDeleteGraphicsFn =
            core::mem::transmute(GetProcAddress(h_gdip, b"GdipDeleteGraphics\0".as_ptr())?);
        let gdip_lock: GdipBitmapLockBitsFn =
            core::mem::transmute(GetProcAddress(h_gdip, b"GdipBitmapLockBits\0".as_ptr())?);
        let gdip_unlock: GdipBitmapUnlockBitsFn =
            core::mem::transmute(GetProcAddress(h_gdip, b"GdipBitmapUnlockBits\0".as_ptr())?);
        let gdip_dispose: GdipDisposeImageFn =
            core::mem::transmute(GetProcAddress(h_gdip, b"GdipDisposeImage\0".as_ptr())?);

        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: null(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        if gdip_startup(&mut token, &input, null_mut()) != 0 {
            return None;
        }

        let stream = sh_create_mem_stream(BG_WAVE_JPEG.as_ptr(), BG_WAVE_JPEG.len() as u32);
        if stream.is_null() {
            gdip_shutdown(token);
            return None;
        }

        let mut src_bmp: *mut c_void = null_mut();
        let st_load = gdip_from_stream(stream, &mut src_bmp);
        // Release IStream COM pointer (vtable slot 2: IUnknown::Release)
        let vtbl = *(stream as *const *const *const c_void);
        let release: IUnknownReleaseFn = core::mem::transmute(*vtbl.add(2));
        release(stream);

        if st_load != 0 || src_bmp.is_null() {
            gdip_shutdown(token);
            return None;
        }

        let mut dst_bmp: *mut c_void = null_mut();
        let st_dst = gdip_from_scan0(
            target_w,
            target_h,
            0,
            PIXEL_FORMAT_32BPP_ARGB,
            null_mut(),
            &mut dst_bmp,
        );
        if st_dst != 0 || dst_bmp.is_null() {
            gdip_dispose(src_bmp);
            gdip_shutdown(token);
            return None;
        }

        let mut gfx: *mut c_void = null_mut();
        if gdip_get_gfx(dst_bmp, &mut gfx) == 0 && !gfx.is_null() {
            gdip_set_interp(gfx, INTERPOLATION_HIGH_QUALITY_BICUBIC);
            gdip_draw_rect(gfx, src_bmp, 0, 0, target_w, target_h);
            gdip_del_gfx(gfx);
        }

        let lock_rc = GpRect {
            x: 0,
            y: 0,
            width: target_w,
            height: target_h,
        };
        let mut bd: BitmapData = zeroed();
        let mut out = vec![0u8; (target_w as usize) * (target_h as usize) * 4];
        let locked = gdip_lock(
            dst_bmp,
            &lock_rc,
            IMAGE_LOCK_MODE_READ,
            PIXEL_FORMAT_32BPP_ARGB,
            &mut bd,
        ) == 0;
        if locked && !bd.scan0.is_null() {
            let row_bytes = (target_w as usize) * 4;
            for y in 0..(target_h as usize) {
                let src_row = bd.scan0.offset((y as isize) * (bd.stride as isize));
                let dst_row = out.as_mut_ptr().add(y * row_bytes);
                core::ptr::copy_nonoverlapping(src_row, dst_row, row_bytes);
            }
            gdip_unlock(dst_bmp, &mut bd);
        }

        gdip_dispose(dst_bmp);
        gdip_dispose(src_bmp);
        gdip_shutdown(token);

        if locked {
            Some(out)
        } else {
            None
        }
    }
}

/// Transform decoded 32-bit BGRA wave pixels for Dark Mode or Light Mode.
pub fn transform_wave_pixels(bgra: &mut [u8], dark: bool) {
    if dark {
        // Rich dark obsidian tint so the luminous rainbow wave glows cleanly without washing out text.
        const BG_B: f32 = 22.0;
        const BG_G: f32 = 17.0;
        const BG_R: f32 = 16.0;
        for px in bgra.chunks_exact_mut(4) {
            let b = px[0] as f32;
            let g = px[1] as f32;
            let r = px[2] as f32;
            px[0] = (b * 0.84 + BG_B * 0.16).round().clamp(0.0, 255.0) as u8;
            px[1] = (g * 0.84 + BG_G * 0.16).round().clamp(0.0, 255.0) as u8;
            px[2] = (r * 0.84 + BG_R * 0.16).round().clamp(0.0, 255.0) as u8;
            px[3] = 255;
        }
    } else {
        // Light Mode: crisp airy #F4F6FB canvas with soft luminous pastel rainbow ribbons derived
        // directly from the wave photo's bright colored filaments (no dark charcoal patches).
        const BASE_R: f32 = 244.0;
        const BASE_G: f32 = 246.0;
        const BASE_B: f32 = 251.0;
        for px in bgra.chunks_exact_mut(4) {
            let b = px[0] as f32 / 255.0;
            let g = px[1] as f32 / 255.0;
            let r = px[2] as f32 / 255.0;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let chroma = max_c - min_c;
            let energy = ((max_c - 0.14) / 0.78).clamp(0.0, 1.0);
            if energy <= 0.001 {
                px[0] = BASE_B as u8;
                px[1] = BASE_G as u8;
                px[2] = BASE_R as u8;
                px[3] = 255;
                continue;
            }
            // Normalize ribbon hue to clean vivid pastel pigment
            let inv = 1.0 / max_c.max(0.001);
            let nr = (r * inv * 0.78 + 0.22) * 255.0;
            let ng = (g * inv * 0.78 + 0.22) * 255.0;
            let nb = (b * inv * 0.78 + 0.22) * 255.0;
            let alpha = (energy.powf(0.90) * (0.24 + 0.34 * chroma)).clamp(0.0, 0.56);
            px[0] = (BASE_B + (nb - BASE_B) * alpha).round().clamp(0.0, 255.0) as u8;
            px[1] = (BASE_G + (ng - BASE_G) * alpha).round().clamp(0.0, 255.0) as u8;
            px[2] = (BASE_R + (nr - BASE_R) * alpha).round().clamp(0.0, 255.0) as u8;
            px[3] = 255;
        }
    }
}

/// Helper to check whether `rect` intersects another rect (for wave backdrop sub-blitting).
#[allow(dead_code)]
pub fn rect_size(r: &RECT) -> (i32, i32) {
    ((r.right - r.left).max(1), (r.bottom - r.top).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_mode_wave_transform_turns_dark_backdrop_to_clean_light_canvas() {
        // Dark charcoal pixel (bg of wave photo) -> clean light #F4F6FB
        let mut px = [20u8, 18, 18, 255, 240, 220, 40, 255];
        transform_wave_pixels(&mut px, false);
        assert_eq!((px[2], px[1], px[0]), (244, 246, 251));
        // Vibrant cyan/gold ribbon pixel stays bright & colorful (never dark!)
        assert!(px[4] > 180 && px[5] > 180);
    }

    #[test]
    fn dark_mode_wave_transform_preserves_rich_dark_wave() {
        let mut px = [200u8, 120, 40, 255];
        transform_wave_pixels(&mut px, true);
        assert!(px[0] > 160);
        assert!(px[2] < 60);
    }
}
