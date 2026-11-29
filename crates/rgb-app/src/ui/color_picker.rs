use core::mem::{size_of, zeroed};
use core::ptr::null_mut;
use rgb_core::Hsv;
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, SRCCOPY,
};

/// Software 32-bit BGRA DIB renderer for the 2D Saturation/Value box and Hue bar.
/// Uses pure GDI (`CreateDIBSection` + `BitBlt`) so Direct2D/Direct3D/DXGI GPU DLLs
/// are never loaded into the process.
pub struct PickerBitmaps {
    sv_bmp: HBITMAP,
    sv_bits: *mut u32,
    sv_w: i32,
    sv_h: i32,
    sv_last_hue: f32,

    hue_bmp: HBITMAP,
    hue_bits: *mut u32,
    hue_w: i32,
    hue_h: i32,
}

impl PickerBitmaps {
    pub fn new() -> Self {
        Self {
            sv_bmp: null_mut(),
            sv_bits: null_mut(),
            sv_w: 0,
            sv_h: 0,
            sv_last_hue: -1.0,
            hue_bmp: null_mut(),
            hue_bits: null_mut(),
            hue_w: 0,
            hue_h: 0,
        }
    }

    pub fn ensure_size(&mut self, hdc: HDC, sv_w: i32, sv_h: i32, hue_w: i32, hue_h: i32) {
        if sv_w > 0 && sv_h > 0 && (sv_w != self.sv_w || sv_h != self.sv_h || self.sv_bmp.is_null())
        {
            self.free_sv();
            let (bmp, bits) = create_topdown_dib(hdc, sv_w, sv_h);
            self.sv_bmp = bmp;
            self.sv_bits = bits;
            self.sv_w = sv_w;
            self.sv_h = sv_h;
            self.sv_last_hue = -1.0;
        }
        if hue_w > 0
            && hue_h > 0
            && (hue_w != self.hue_w || hue_h != self.hue_h || self.hue_bmp.is_null())
        {
            self.free_hue();
            let (bmp, bits) = create_topdown_dib(hdc, hue_w, hue_h);
            self.hue_bmp = bmp;
            self.hue_bits = bits;
            self.hue_w = hue_w;
            self.hue_h = hue_h;
            self.render_hue();
        }
    }

    pub fn render_sv_if_needed(&mut self, hue: f32) {
        if self.sv_bits.is_null() || self.sv_w <= 0 || self.sv_h <= 0 {
            return;
        }
        if (self.sv_last_hue - hue).abs() < 0.05 {
            return;
        }
        self.sv_last_hue = hue;

        let pure = Hsv::new(hue, 1.0, 1.0).to_rgb();
        let pr = f32::from(pure.r);
        let pg = f32::from(pure.g);
        let pb = f32::from(pure.b);

        let w = self.sv_w as usize;
        let h = self.sv_h as usize;
        let w_denom = (w.saturating_sub(1)).max(1) as f32;
        let h_denom = (h.saturating_sub(1)).max(1) as f32;

        unsafe {
            let pixels = core::slice::from_raw_parts_mut(self.sv_bits, w * h);
            for y in 0..h {
                let v = 1.0 - (y as f32 / h_denom);
                let row = y * w;
                for x in 0..w {
                    let s = x as f32 / w_denom;
                    // Lerp from white (255) to pure hue by saturation, then scale by value.
                    let r = ((255.0 + (pr - 255.0) * s) * v) as u32;
                    let g = ((255.0 + (pg - 255.0) * s) * v) as u32;
                    let b = ((255.0 + (pb - 255.0) * s) * v) as u32;
                    pixels[row + x] = (r << 16) | (g << 8) | b;
                }
            }
        }
    }

    fn render_hue(&mut self) {
        if self.hue_bits.is_null() || self.hue_w <= 0 || self.hue_h <= 0 {
            return;
        }
        let w = self.hue_w as usize;
        let h = self.hue_h as usize;
        let w_denom = (w.saturating_sub(1)).max(1) as f32;

        unsafe {
            let pixels = core::slice::from_raw_parts_mut(self.hue_bits, w * h);
            for x in 0..w {
                let hue = (x as f32 / w_denom) * 359.9;
                let c = Hsv::new(hue, 1.0, 1.0).to_rgb();
                let bgra = ((c.r as u32) << 16) | ((c.g as u32) << 8) | (c.b as u32);
                for y in 0..h {
                    pixels[y * w + x] = bgra;
                }
            }
        }
    }

    pub fn blit_sv(&self, dst_hdc: HDC, x: i32, y: i32) {
        if self.sv_bmp.is_null() {
            return;
        }
        unsafe {
            let mem = CreateCompatibleDC(dst_hdc);
            let old = SelectObject(mem, self.sv_bmp as _);
            BitBlt(dst_hdc, x, y, self.sv_w, self.sv_h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteDC(mem);
        }
    }

    pub fn blit_hue(&self, dst_hdc: HDC, x: i32, y: i32) {
        if self.hue_bmp.is_null() {
            return;
        }
        unsafe {
            let mem = CreateCompatibleDC(dst_hdc);
            let old = SelectObject(mem, self.hue_bmp as _);
            BitBlt(dst_hdc, x, y, self.hue_w, self.hue_h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteDC(mem);
        }
    }

    fn free_sv(&mut self) {
        if !self.sv_bmp.is_null() {
            unsafe {
                DeleteObject(self.sv_bmp as _);
            }
            self.sv_bmp = null_mut();
            self.sv_bits = null_mut();
        }
    }

    fn free_hue(&mut self) {
        if !self.hue_bmp.is_null() {
            unsafe {
                DeleteObject(self.hue_bmp as _);
            }
            self.hue_bmp = null_mut();
            self.hue_bits = null_mut();
        }
    }
}

impl Drop for PickerBitmaps {
    fn drop(&mut self) {
        self.free_sv();
        self.free_hue();
    }
}

fn create_topdown_dib(hdc: HDC, width: i32, height: i32) -> (HBITMAP, *mut u32) {
    unsafe {
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width;
        bmi.bmiHeader.biHeight = -height; // top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits: *mut core::ffi::c_void = null_mut();
        let bmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        (bmp, bits as *mut u32)
    }
}
