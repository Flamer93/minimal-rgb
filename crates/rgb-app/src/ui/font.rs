//! The app's typeface: Russo One by Jovanny Lemonad, SIL Open Font License 1.1.
//!
//! The unmodified font file is compiled into the executable and registered for this process
//! only. Nothing is installed, no other process can see it, and Windows releases it when the
//! process exits.

use core::ptr::null;
use std::sync::OnceLock;
use windows_sys::Win32::Graphics::Gdi::AddFontMemResourceEx;

/// Family name inside the embedded file, as GDI matches it.
const FACE: &str = "Russo One";
/// Used only if Windows refuses the embedded font, so text still renders in a real face.
const FALLBACK_FACE: &str = "Segoe UI";

static RUSSO_ONE_TTF: &[u8] = include_bytes!("../../assets/fonts/RussoOne-Regular.ttf");

/// Copyright notice and licence the font is distributed under; `--licenses` prints it, so a
/// copy of the executable on its own still carries them.
pub const RUSSO_ONE_LICENSE: &str = include_str!("../../assets/fonts/OFL.txt");

static LOADED: OnceLock<bool> = OnceLock::new();

/// Face name to create fonts with. Registers the embedded font on first use.
pub fn face_name() -> &'static str {
    let loaded = *LOADED.get_or_init(|| unsafe {
        let mut count: u32 = 0;
        let handle = AddFontMemResourceEx(
            RUSSO_ONE_TTF.as_ptr() as *const _,
            RUSSO_ONE_TTF.len() as u32,
            null(),
            &mut count,
        );
        !handle.is_null() && count > 0
    });
    if loaded {
        FACE
    } else {
        FALLBACK_FACE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateFontW, DeleteDC, DeleteObject, GetTextFaceW, SelectObject,
        DEFAULT_CHARSET,
    };

    #[test]
    fn embedded_file_is_the_original_truetype_font() {
        // TrueType outlines start with version 0x00010000.
        assert_eq!(&RUSSO_ONE_TTF[..4], &[0x00, 0x01, 0x00, 0x00]);
        assert_eq!(RUSSO_ONE_TTF.len(), 39_124);
    }

    #[test]
    fn licence_text_names_the_font_and_the_ofl() {
        assert!(RUSSO_ONE_LICENSE.contains("Jovanny Lemonad"));
        assert!(RUSSO_ONE_LICENSE.contains("Reserved Font Name \"Russo\""));
        assert!(RUSSO_ONE_LICENSE.contains("SIL OPEN FONT LICENSE Version 1.1"));
    }

    #[test]
    fn embedded_font_registers_and_gdi_selects_it() {
        assert_eq!(face_name(), FACE);
        unsafe {
            let face: Vec<u16> = FACE.encode_utf16().chain(Some(0)).collect();
            let font = CreateFontW(
                -16,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                0,
                0,
                face.as_ptr(),
            );
            let hdc = CreateCompatibleDC(null_mut());
            let old = SelectObject(hdc, font as _);
            let mut buf = [0u16; 64];
            let len = GetTextFaceW(hdc, buf.len() as i32, buf.as_mut_ptr());
            SelectObject(hdc, old);
            DeleteDC(hdc);
            DeleteObject(font as _);
            // The returned length counts the terminator.
            let name = String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]);
            assert_eq!(name, FACE);
        }
    }
}
