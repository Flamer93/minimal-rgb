use core::f32::consts::PI;
use core::mem::{size_of, zeroed};
use core::ptr::null_mut;
use rgb_core::Hsv;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiAlphaBlend,
    SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HDC, SRCCOPY,
};

/// Software 32-bit BGRA DIBs for the circular hue/saturation wheel and the value strip under it.
/// Pure GDI (`CreateDIBSection` + `BitBlt` / `GdiAlphaBlend`); no Direct2D/Direct3D/DXGI.
pub struct PickerBitmaps {
    wheel_bmp: HBITMAP,
    wheel_bits: *mut u32,
    wheel_side: i32,
    wheel_last_v: f32,

    value_bmp: HBITMAP,
    value_bits: *mut u32,
    value_w: i32,
    value_h: i32,
    value_last_h: f32,
    value_last_s: f32,
}

impl PickerBitmaps {
    pub fn new() -> Self {
        Self {
            wheel_bmp: null_mut(),
            wheel_bits: null_mut(),
            wheel_side: 0,
            wheel_last_v: -1.0,
            value_bmp: null_mut(),
            value_bits: null_mut(),
            value_w: 0,
            value_h: 0,
            value_last_h: -1.0,
            value_last_s: -1.0,
        }
    }

    pub fn ensure_size(&mut self, hdc: HDC, wheel_side: i32, value_w: i32, value_h: i32) {
        if wheel_side > 0
            && (wheel_side != self.wheel_side || self.wheel_bmp.is_null())
        {
            self.free_wheel();
            let (bmp, bits) = create_topdown_dib(hdc, wheel_side, wheel_side);
            self.wheel_bmp = bmp;
            self.wheel_bits = bits;
            self.wheel_side = wheel_side;
            self.wheel_last_v = -1.0;
        }
        if value_w > 0
            && value_h > 0
            && (value_w != self.value_w || value_h != self.value_h || self.value_bmp.is_null())
        {
            self.free_value();
            let (bmp, bits) = create_topdown_dib(hdc, value_w, value_h);
            self.value_bmp = bmp;
            self.value_bits = bits;
            self.value_w = value_w;
            self.value_h = value_h;
            self.value_last_h = -1.0;
            self.value_last_s = -1.0;
        }
    }

    /// Rebuild the wheel when its brightness (HSV value) changes. Hue and saturation are the
    /// angle and radius of every pixel, so they do not need a rebuild.
    pub fn render_wheel_if_needed(&mut self, value: f32) {
        if self.wheel_bits.is_null() || self.wheel_side <= 0 {
            return;
        }
        let v = value.clamp(0.0, 1.0);
        if (self.wheel_last_v - v).abs() < 0.004 {
            return;
        }
        self.wheel_last_v = v;

        let side = self.wheel_side as usize;
        let cx = self.wheel_side as f32 * 0.5;
        let cy = cx;
        // Leave half a pixel of soft edge inside the bitmap so the rim is not clipped.
        let radius = cx - 0.5;

        unsafe {
            let pixels = core::slice::from_raw_parts_mut(self.wheel_bits, side * side);
            for y in 0..side {
                let py = y as f32 + 0.5;
                let dy = py - cy;
                let row = y * side;
                for x in 0..side {
                    let px = x as f32 + 0.5;
                    let dx = px - cx;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let edge = (0.5 - (dist - radius)).clamp(0.0, 1.0);
                    if edge <= 0.0 {
                        pixels[row + x] = 0;
                        continue;
                    }
                    let sat = (dist / radius).clamp(0.0, 1.0);
                    let hue = hue_from_offset(dx, dy);
                    let c = Hsv::new(hue, sat, v).to_rgb();
                    let a = (edge * 255.0 + 0.5) as u32;
                    // Premultiplied BGRA for GdiAlphaBlend.
                    let r = (u32::from(c.r) * a + 127) / 255;
                    let g = (u32::from(c.g) * a + 127) / 255;
                    let b = (u32::from(c.b) * a + 127) / 255;
                    pixels[row + x] = (a << 24) | (r << 16) | (g << 8) | b;
                }
            }
        }
    }

    /// Rebuild the strip when the wheel's hue or saturation changes.
    pub fn render_value_if_needed(&mut self, hue: f32, sat: f32) {
        if self.value_bits.is_null() || self.value_w <= 0 || self.value_h <= 0 {
            return;
        }
        if (self.value_last_h - hue).abs() < 0.05 && (self.value_last_s - sat).abs() < 0.004 {
            return;
        }
        self.value_last_h = hue;
        self.value_last_s = sat;

        let w = self.value_w as usize;
        let h = self.value_h as usize;
        let w_denom = (w.saturating_sub(1)).max(1) as f32;

        unsafe {
            let pixels = core::slice::from_raw_parts_mut(self.value_bits, w * h);
            for x in 0..w {
                let value = x as f32 / w_denom;
                let c = Hsv::new(hue, sat, value).to_rgb();
                let bgra = (u32::from(c.r) << 16) | (u32::from(c.g) << 8) | u32::from(c.b);
                for y in 0..h {
                    pixels[y * w + x] = bgra;
                }
            }
        }
    }

    pub fn blit_wheel(&self, dst_hdc: HDC, x: i32, y: i32) {
        if self.wheel_bmp.is_null() {
            return;
        }
        unsafe {
            let mem = CreateCompatibleDC(dst_hdc);
            let old = SelectObject(mem, self.wheel_bmp as _);
            let bf = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            GdiAlphaBlend(
                dst_hdc,
                x,
                y,
                self.wheel_side,
                self.wheel_side,
                mem,
                0,
                0,
                self.wheel_side,
                self.wheel_side,
                bf,
            );
            SelectObject(mem, old);
            DeleteDC(mem);
        }
    }

    pub fn blit_value(&self, dst_hdc: HDC, x: i32, y: i32) {
        if self.value_bmp.is_null() {
            return;
        }
        unsafe {
            let mem = CreateCompatibleDC(dst_hdc);
            let old = SelectObject(mem, self.value_bmp as _);
            BitBlt(dst_hdc, x, y, self.value_w, self.value_h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteDC(mem);
        }
    }

    /// Drop wheel/value DIBs so tray-idle holds no picker pixels. Rebuilt on next paint.
    pub fn release(&mut self) {
        self.free_wheel();
        self.free_value();
        self.wheel_side = 0;
        self.wheel_last_v = -1.0;
        self.value_w = 0;
        self.value_h = 0;
        self.value_last_h = -1.0;
        self.value_last_s = -1.0;
    }

    fn free_wheel(&mut self) {
        if !self.wheel_bmp.is_null() {
            unsafe {
                DeleteObject(self.wheel_bmp as _);
            }
            self.wheel_bmp = null_mut();
            self.wheel_bits = null_mut();
        }
    }

    fn free_value(&mut self) {
        if !self.value_bmp.is_null() {
            unsafe {
                DeleteObject(self.value_bmp as _);
            }
            self.value_bmp = null_mut();
            self.value_bits = null_mut();
        }
    }
}

impl Drop for PickerBitmaps {
    fn drop(&mut self) {
        self.free_wheel();
        self.free_value();
    }
}

/// Hue in degrees for a point relative to the wheel centre. Red sits at the top and the spectrum
/// runs clockwise, matching a common colour-wheel reading.
fn hue_from_offset(dx: f32, dy: f32) -> f32 {
    // atan2(x, -y): 0 at top, increasing clockwise.
    (dx.atan2(-dy).to_degrees()).rem_euclid(360.0)
}

fn wheel_geometry(rect: &RECT) -> (f32, f32, f32) {
    let side = (rect.right - rect.left).min(rect.bottom - rect.top).max(1) as f32;
    let cx = rect.left as f32 + side * 0.5;
    let cy = rect.top as f32 + side * 0.5;
    (cx, cy, side * 0.5 - 0.5)
}

/// Hue and saturation under a pointer on the wheel. Points outside the circle are clamped to the
/// rim so a drag that leaves the disc still tracks the angle.
pub fn hsv_from_wheel_point(rect: &RECT, x: i32, y: i32) -> (f32, f32) {
    let (cx, cy, radius) = wheel_geometry(rect);
    let dx = x as f32 + 0.5 - cx;
    let dy = y as f32 + 0.5 - cy;
    let dist = (dx * dx + dy * dy).sqrt();
    let sat = if radius > 0.0 {
        (dist / radius).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (hue_from_offset(dx, dy), sat)
}

/// Pixel centre of the picker dot for a given hue and saturation.
pub fn wheel_point_from_hsv(rect: &RECT, hue: f32, sat: f32) -> (i32, i32) {
    let (cx, cy, radius) = wheel_geometry(rect);
    let rad = hue.rem_euclid(360.0) * PI / 180.0;
    let r = radius * sat.clamp(0.0, 1.0);
    // Clockwise from top: x = sin, y = -cos.
    let px = cx + rad.sin() * r;
    let py = cy - rad.cos() * r;
    (px.floor() as i32, py.floor() as i32)
}

/// Value (brightness of the colour) under a pointer on the strip.
pub fn value_from_strip_point(rect: &RECT, x: i32) -> f32 {
    let w = (rect.right - rect.left - 1).max(1);
    let cx = (x - rect.left).clamp(0, w);
    cx as f32 / w as f32
}

/// Horizontal centre of the value thumb.
pub fn strip_x_from_value(rect: &RECT, value: f32) -> i32 {
    let w = (rect.right - rect.left).max(1);
    rect.left + (value.clamp(0.0, 1.0) * (w - 1) as f32).round() as i32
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

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(side: i32) -> RECT {
        RECT {
            left: 10,
            top: 20,
            right: 10 + side,
            bottom: 20 + side,
        }
    }

    #[test]
    fn wheel_puts_red_at_the_top_and_runs_clockwise() {
        let r = rect(200);
        let (cx, cy, radius) = wheel_geometry(&r);
        let top = hsv_from_wheel_point(&r, cx as i32, (cy - radius * 0.8) as i32);
        assert!(top.0 < 8.0 || top.0 > 352.0, "top hue {}", top.0);
        assert!((top.1 - 0.8).abs() < 0.05, "top sat {}", top.1);

        let right = hsv_from_wheel_point(&r, (cx + radius * 0.8) as i32, cy as i32);
        assert!((right.0 - 90.0).abs() < 8.0, "right hue {}", right.0);

        let bottom = hsv_from_wheel_point(&r, cx as i32, (cy + radius * 0.8) as i32);
        assert!((bottom.0 - 180.0).abs() < 8.0, "bottom hue {}", bottom.0);

        let left = hsv_from_wheel_point(&r, (cx - radius * 0.8) as i32, cy as i32);
        assert!((left.0 - 270.0).abs() < 8.0, "left hue {}", left.0);
    }

    #[test]
    fn wheel_centre_is_white_and_the_rim_is_full_saturation() {
        let r = rect(200);
        let (cx, cy, radius) = wheel_geometry(&r);
        let centre = hsv_from_wheel_point(&r, cx as i32, cy as i32);
        assert!(centre.1 < 0.05, "centre sat {}", centre.1);

        let rim = hsv_from_wheel_point(&r, cx as i32, (cy - radius - 4.0) as i32);
        assert!((rim.1 - 1.0).abs() < 0.01, "rim sat {}", rim.1);
    }

    #[test]
    fn wheel_point_round_trips_through_hsv() {
        let r = rect(256);
        for (h, s) in [(0.0, 1.0), (90.0, 0.5), (180.0, 0.75), (270.0, 0.25), (45.0, 0.0)] {
            let (x, y) = wheel_point_from_hsv(&r, h, s);
            let (h2, s2) = hsv_from_wheel_point(&r, x, y);
            if s < 0.05 {
                assert!(s2 < 0.08, "near-centre sat {s2}");
            } else {
                let dh = (h2 - h).abs().min(360.0 - (h2 - h).abs());
                assert!(dh < 3.0, "hue {h} -> {h2}");
                assert!((s2 - s).abs() < 0.04, "sat {s} -> {s2}");
            }
        }
    }

    #[test]
    fn value_strip_reads_black_on_the_left_and_full_on_the_right() {
        let r = RECT {
            left: 0,
            top: 0,
            right: 101,
            bottom: 24,
        };
        assert!((value_from_strip_point(&r, 0) - 0.0).abs() < 0.001);
        assert!((value_from_strip_point(&r, 50) - 0.5).abs() < 0.001);
        assert!((value_from_strip_point(&r, 100) - 1.0).abs() < 0.001);
        assert_eq!(strip_x_from_value(&r, 0.0), 0);
        assert_eq!(strip_x_from_value(&r, 0.5), 50);
        assert_eq!(strip_x_from_value(&r, 1.0), 100);
    }
}
