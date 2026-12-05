//! Anti-aliased drawing on plain GDI.
//!
//! GDI's own shapes (`RoundRect`, `Ellipse`, `LineTo`) switch whole pixels on or off, which shows
//! as stepped corners and jagged diagonals. Its text is smoothed only side to side, so the curves
//! of a display face come out blocky, and `DrawIconEx` shrinks an icon by dropping pixels.
//!
//! Everything here works out how much of each pixel a shape covers and blends that share of the
//! colour over what the device context already holds, in a small 32-bit DIB that is copied back
//! when the shape is done. It is still GDI only: no Direct2D, no GDI+, nothing extra to load.

use core::cell::RefCell;
use core::mem::{size_of, zeroed};
use core::ptr::null_mut;
use std::collections::HashMap;
use windows_sys::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontIndirectW, CreateSolidBrush,
    DeleteDC, DeleteObject, FillRect, GdiAlphaBlend, GetDIBits, GetObjectW, GetTextExtentExPointW,
    GetTextExtentPoint32W, GetTextMetricsW, SelectObject, SetBkMode, SetTextColor, TextOutW,
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    BLENDFUNCTION, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_RIGHT, DT_VCENTER, HBITMAP, HDC,
    HFONT, HGDIOBJ, LOGFONTW, SRCCOPY, TEXTMETRICW, TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, GetIconInfo, HICON, ICONINFO,
};

/// The scratch bitmap is kept between shapes up to this many pixels (256 KB); a larger one is
/// freed as soon as its shape is done.
const SCRATCH_KEEP_PIXELS: i32 = 65_536;
/// Rendered text is kept up to this many bytes, then the whole cache is dropped and refilled.
/// Every string of all three tabs takes about 180 KB at 125% scaling and grows with the square
/// of the scale, so the limit has to leave room for 250% without refilling on every repaint.
const TEXT_CACHE_BYTES: usize = 1024 * 1024;
/// Text is drawn this many times larger and averaged down.
const TEXT_SCALE: i32 = 4;
/// Spare output pixels around a line of text, so ink that leans past its cell is not cut off.
const TEXT_PAD: i32 = 2;

struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl Dib {
    /// A top-down 32-bit bitmap selected into its own memory DC, cleared to zero.
    unsafe fn new(w: i32, h: i32) -> Option<Dib> {
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let mut bits: *mut core::ffi::c_void = null_mut();
        let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp as _);
            }
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bmp as _);
        Some(Dib {
            dc,
            bmp,
            old,
            bits: bits as *mut u32,
            w,
            h,
        })
    }

    unsafe fn free(self) {
        SelectObject(self.dc, self.old);
        DeleteObject(self.bmp as _);
        DeleteDC(self.dc);
    }

    unsafe fn pixels(&mut self) -> &mut [u32] {
        core::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
    }
}

struct Mask {
    /// Advance width and line height GDI reports for the text at its real size; layout uses
    /// these, so the smoothed text occupies exactly the box the old text did.
    advance: i32,
    cell_h: i32,
    /// Offset of the stored coverage from the cell's top-left corner.
    ox: i32,
    oy: i32,
    w: i32,
    h: i32,
    data: Box<[u8]>,
}

/// Heights of a font's lowercase and capital letters above the baseline, in enlarged pixels.
///
/// Averaging an enlarged line straight down puts the tops of the letters wherever they fall,
/// usually part way through a pixel row, and a flat top then smears over two rows. Each band of
/// the line (baseline to lowercase height, lowercase to capital height) is instead stretched or
/// squeezed by a fraction of a pixel so both heights land on whole rows. This is what a font's
/// own hinting does up and down, without the side-to-side snapping that makes curves blocky.
#[derive(Clone, Copy, Default)]
struct Zones {
    x_height: f32,
    cap_height: f32,
}

impl Zones {
    /// The height in enlarged pixels that `u` output pixels above the baseline stands for.
    fn source_height(&self, u: f32) -> f32 {
        let scale = TEXT_SCALE as f32;
        let x_out = (self.x_height / scale).round();
        let cap_out = (self.cap_height / scale).round();
        if u <= 0.0 || self.x_height <= 0.0 || x_out < 1.0 || cap_out <= x_out || self.cap_height <= self.x_height {
            return u * scale;
        }
        if u <= x_out {
            u * self.x_height / x_out
        } else if u <= cap_out {
            self.x_height + (u - x_out) * (self.cap_height - self.x_height) / (cap_out - x_out)
        } else {
            self.cap_height + (u - cap_out) * scale
        }
    }
}

#[derive(Clone, Copy)]
struct BigFont {
    font: HFONT,
    zones: Zones,
}

#[derive(Default)]
struct TextCache {
    masks: HashMap<u64, Mask>,
    bytes: usize,
    /// One enlarged font per size in use, keyed by the real font's height and weight.
    big_fonts: HashMap<(i32, i32), BigFont>,
}

struct IconCache {
    master: HICON,
    size: i32,
    ink: COLORREF,
    dib: Dib,
    /// The master's brightness, held only while the size keeps changing (the splash animation)
    /// so each step does not read the icon back again. Dropped once a size is drawn twice running.
    source: Option<(Vec<u32>, i32, i32)>,
}

/// The logo is a photo of a light metal fan with swooshes orbiting it, stored once as the
/// largest frame of the app icon with its black background made transparent. These radii mark
/// the fan alone, as shares of the picture's side measured from its centre (the hub): all of it
/// is kept inside the first and nothing beyond the second, which sits in the gap between the
/// blade tips and the nearest swoosh. The third is how far the cut-out frame reaches.
/// `scripts/gen_logo_icon.ps1` cuts the small frames of the icon file with the same figures.
const FAN_INNER: f32 = 66.0 / 256.0;
const FAN_OUTER: f32 = 69.5 / 256.0;
const FAN_CROP: f32 = 70.0 / 256.0;
/// Icons up to this many pixels show the fan alone: the swooshes are a pixel wide or less in
/// the 256 px picture and average away to a haze below this.
const FAN_ONLY_UP_TO: i32 = 64;

thread_local! {
    static SCRATCH: RefCell<Option<Dib>> = const { RefCell::new(None) };
    static TEXT: RefCell<TextCache> = RefCell::new(TextCache::default());
    static ICON: RefCell<Option<IconCache>> = const { RefCell::new(None) };
    static PIXEL: RefCell<Option<Dib>> = const { RefCell::new(None) };
}

/// Free every cached bitmap, font and rendered string. Called when the window is hidden to the
/// tray and when fonts change, so nothing built for painting is held while nothing is painted.
pub fn release_caches() {
    unsafe {
        if let Some(dib) = SCRATCH.with(|s| s.borrow_mut().take()) {
            dib.free();
        }
        TEXT.with(|t| {
            let mut t = t.borrow_mut();
            for (_, big) in t.big_fonts.drain() {
                DeleteObject(big.font as _);
            }
            t.masks = HashMap::new();
            t.bytes = 0;
        });
        if let Some(icon) = ICON.with(|i| i.borrow_mut().take()) {
            icon.dib.free();
        }
        if let Some(pixel) = PIXEL.with(|p| p.borrow_mut().take()) {
            pixel.free();
        }
    }
}

#[inline]
fn rgb_of(c: COLORREF) -> [u32; 3] {
    [c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF]
}

/// Blend `rgb` over one `0x00RRGGBB` pixel with `a` in 0..=255.
#[inline]
fn blend(px: &mut u32, rgb: [u32; 3], a: u32) {
    if a == 0 {
        return;
    }
    let inv = 255 - a;
    let r = (((*px >> 16) & 0xFF) * inv + rgb[0] * a + 127) / 255;
    let g = (((*px >> 8) & 0xFF) * inv + rgb[1] * a + 127) / 255;
    let b = ((*px & 0xFF) * inv + rgb[2] * a + 127) / 255;
    *px = 0xFF00_0000 | (r << 16) | (g << 8) | b;
}

/// Share of a pixel inside a shape whose edge is `d` pixels away from the pixel's centre
/// (negative inside).
#[inline]
fn coverage(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Signed distance from a point to the edge of a rounded rectangle centred on the origin
/// (negative inside). `hw`/`hh` are the half extents and `r` the corner radius.
pub fn rounded_rect_distance(px: f32, py: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = px.abs() - hw + r;
    let qy = py.abs() - hh + r;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// Coverage of one pixel by each layer of an outlined shape: `(ring, fill)`, each 0..=1 and
/// summing to at most 1. The ring is the outermost `ring_px` of the shape, the fill starts
/// `gap_px` inside it, and every inner edge is the outer edge offset inwards, so the corner
/// radii stay concentric.
pub fn swatch_coverage(d: f32, ring_px: f32, gap_px: f32) -> (f32, f32) {
    let shape = coverage(d);
    let within_ring = coverage(d + ring_px);
    (shape - within_ring, coverage(d + ring_px + gap_px))
}

/// Distance from a point to a line segment.
fn segment_distance(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let (wx, wy) = (px - a.0, py - a.1);
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 0.0 {
        ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (dx, dy) = (wx - vx * t, wy - vy * t);
    (dx * dx + dy * dy).sqrt()
}

/// A window onto the pixels already in a device context: read on `open`, drawn into with
/// per-pixel coverage, written back on `close`. Coordinates are those of the device context.
pub struct Surface {
    hdc: HDC,
    dib: Dib,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Surface {
    pub unsafe fn open(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> Option<Surface> {
        let (w, h) = (right - left, bottom - top);
        if w <= 0 || h <= 0 || w > 16_384 || h > 16_384 {
            return None;
        }
        let kept = SCRATCH.with(|s| s.borrow_mut().take());
        let dib = match kept {
            Some(d) if d.w >= w && d.h >= h => d,
            other => {
                // Grow to cover both the old and the new shape, so a run of alternating sizes
                // settles on one bitmap, unless that would be too large to keep around.
                let (mut nw, mut nh) = (w, h);
                if let Some(d) = other {
                    if w.max(d.w) * h.max(d.h) <= SCRATCH_KEEP_PIXELS {
                        nw = w.max(d.w);
                        nh = h.max(d.h);
                    }
                    d.free();
                }
                Dib::new(nw, nh)?
            }
        };
        BitBlt(dib.dc, 0, 0, w, h, hdc, left, top, SRCCOPY);
        Some(Surface {
            hdc,
            dib,
            x: left,
            y: top,
            w,
            h,
        })
    }

    pub unsafe fn close(self) {
        BitBlt(self.hdc, self.x, self.y, self.w, self.h, self.dib.dc, 0, 0, SRCCOPY);
        if self.dib.w * self.dib.h <= SCRATCH_KEEP_PIXELS {
            if let Some(previous) = SCRATCH.with(|s| s.borrow_mut().replace(self.dib)) {
                previous.free();
            }
        } else {
            self.dib.free();
        }
    }

    /// Paint `color` wherever `dist` (signed distance to the shape's edge, in pixels, at a
    /// pixel centre) says the shape is, inside the given bounds.
    pub unsafe fn cover(
        &mut self,
        bounds: (f32, f32, f32, f32),
        color: COLORREF,
        opacity: f32,
        dist: impl Fn(f32, f32) -> f32,
    ) {
        let x0 = (bounds.0.floor() as i32).max(self.x);
        let y0 = (bounds.1.floor() as i32).max(self.y);
        let x1 = (bounds.2.ceil() as i32).min(self.x + self.w);
        let y1 = (bounds.3.ceil() as i32).min(self.y + self.h);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let rgb = rgb_of(color);
        let (sx, sy, stride) = (self.x, self.y, self.dib.w);
        let pixels = self.dib.pixels();
        for y in y0..y1 {
            let row = ((y - sy) * stride) as usize;
            for x in x0..x1 {
                let a = coverage(dist(x as f32 + 0.5, y as f32 + 0.5)) * opacity;
                if a > 0.0 {
                    blend(&mut pixels[row + (x - sx) as usize], rgb, (a * 255.0 + 0.5) as u32);
                }
            }
        }
    }

    /// A filled circle.
    pub unsafe fn disc(&mut self, cx: f32, cy: f32, r: f32, color: COLORREF) {
        self.cover((cx - r - 1.0, cy - r - 1.0, cx + r + 1.0, cy + r + 1.0), color, 1.0, |px, py| {
            ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r
        });
    }

    /// A filled ellipse at the given opacity. Only the pixels along the edge are measured; each
    /// row's interior is a plain run, so a large soft glow stays cheap.
    pub unsafe fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: COLORREF, opacity: f32) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let rgb = rgb_of(color);
        let full = (opacity * 255.0 + 0.5) as u32;
        let scale = rx.min(ry);
        let y0 = ((cy - ry).floor() as i32 - 1).max(self.y);
        let y1 = ((cy + ry).ceil() as i32 + 1).min(self.y + self.h);
        let (sx, sy, sw, stride) = (self.x, self.y, self.w, self.dib.w);
        let pixels = self.dib.pixels();
        for y in y0..y1 {
            let py = y as f32 + 0.5;
            let row = ((y - sy) * stride) as usize;
            // Pixels inside the ellipse drawn two pixels smaller are certainly fully covered.
            let (irx, iry) = (rx - 2.0, ry - 2.0);
            let ny = if iry > 0.0 { (py - cy) / iry } else { 2.0 };
            let (in_l, in_r) = if irx > 0.0 && ny.abs() < 1.0 {
                let half = irx * (1.0 - ny * ny).sqrt();
                ((cx - half).ceil() as i32, (cx + half).floor() as i32)
            } else {
                (i32::MAX, i32::MIN)
            };
            let oy = (py - cy) / ry;
            let reach = if oy.abs() < 1.0 { rx * (1.0 - oy * oy).sqrt() } else { 0.0 } + 2.0;
            let x0 = ((cx - reach).floor() as i32).max(sx);
            let x1 = ((cx + reach).ceil() as i32).min(sx + sw);
            let mut x = x0;
            while x < x1 {
                let px = &mut pixels[row + (x - sx) as usize];
                if x >= in_l && x < in_r {
                    blend(px, rgb, full);
                } else {
                    let fx = x as f32 + 0.5;
                    let d = (((fx - cx) / rx).powi(2) + ((py - cy) / ry).powi(2)).sqrt() * scale - scale;
                    let a = coverage(d) * opacity;
                    if a > 0.0 {
                        blend(px, rgb, (a * 255.0 + 0.5) as u32);
                    }
                }
                x += 1;
            }
        }
    }

    /// A circular line of the given width, centred on radius `r`. Only the band of pixels the
    /// line can touch is visited, so a large hairline circle costs its outline, not its area.
    pub unsafe fn ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, color: COLORREF) {
        let rgb = rgb_of(color);
        let outer = r + width / 2.0 + 1.0;
        let inner = (r - width / 2.0 - 1.0).max(0.0);
        let y0 = ((cy - outer).floor() as i32).max(self.y);
        let y1 = ((cy + outer).ceil() as i32).min(self.y + self.h);
        let (sx, sy, sw, stride) = (self.x, self.y, self.w, self.dib.w);
        let pixels = self.dib.pixels();
        for y in y0..y1 {
            let py = y as f32 + 0.5;
            let dy = (py - cy).abs();
            if dy >= outer {
                continue;
            }
            let far = (outer * outer - dy * dy).sqrt();
            let near = if dy < inner { (inner * inner - dy * dy).sqrt() - 1.0 } else { 0.0 };
            let row = ((y - sy) * stride) as usize;
            // Left and right arcs of the band; they merge into one run near the top and bottom.
            let spans = if near > 0.0 {
                [(cx - far, cx - near), (cx + near, cx + far)]
            } else {
                [(cx - far, cx + far), (0.0, 0.0)]
            };
            for (from, to) in spans {
                let x0 = (from.floor() as i32).max(sx);
                let x1 = (to.ceil() as i32).min(sx + sw);
                for x in x0..x1 {
                    let dx = x as f32 + 0.5 - cx;
                    let d = ((dx * dx + dy * dy).sqrt() - r).abs() - width / 2.0;
                    let a = coverage(d);
                    if a > 0.0 {
                        blend(&mut pixels[row + (x - sx) as usize], rgb, (a * 255.0 + 0.5) as u32);
                    }
                }
            }
        }
    }

    /// A line through the given points with round ends and joins. Points are in pixel-edge
    /// coordinates: the centre of pixel (3, 5) is (3.5, 5.5).
    pub unsafe fn stroke(&mut self, points: &[(f32, f32)], width: f32, color: COLORREF) {
        if points.len() < 2 {
            return;
        }
        let reach = width / 2.0 + 1.0;
        let mut bounds = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in points {
            bounds = (bounds.0.min(x - reach), bounds.1.min(y - reach), bounds.2.max(x + reach), bounds.3.max(y + reach));
        }
        self.cover(bounds, color, 1.0, |px, py| {
            let mut d = f32::MAX;
            for pair in points.windows(2) {
                d = d.min(segment_distance(px, py, pair[0], pair[1]));
            }
            d - width / 2.0
        });
    }

    /// The layers of an outlined rounded rectangle, limited to `clip`.
    #[allow(clippy::too_many_arguments)]
    unsafe fn round_layers(
        &mut self,
        rect: &RECT,
        radius: f32,
        ring: Option<(COLORREF, f32)>,
        gap_px: f32,
        fill: Option<(&dyn Fn(i32) -> COLORREF, f32)>,
        clip: (i32, i32, i32, i32),
    ) {
        let x0 = clip.0.max(self.x).max(rect.left);
        let y0 = clip.1.max(self.y).max(rect.top);
        let x1 = clip.2.min(self.x + self.w).min(rect.right);
        let y1 = clip.3.min(self.y + self.h).min(rect.bottom);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let hw = (rect.right - rect.left) as f32 / 2.0;
        let hh = (rect.bottom - rect.top) as f32 / 2.0;
        let (cx, cy) = (rect.left as f32 + hw, rect.top as f32 + hh);
        let ring_px = ring.map(|r| r.1).unwrap_or(0.0);
        let ring_rgb = ring.map(|r| rgb_of(r.0)).unwrap_or([0; 3]);
        let (sx, sy, stride) = (self.x, self.y, self.dib.w);
        let pixels = self.dib.pixels();
        for y in y0..y1 {
            let row = ((y - sy) * stride) as usize;
            for x in x0..x1 {
                let d = rounded_rect_distance(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy, hw, hh, radius);
                let (mut ring_a, mut fill_a) = swatch_coverage(d, ring_px, gap_px);
                if ring.is_none() {
                    ring_a = 0.0;
                }
                let fill_rgb = match fill {
                    Some((fill_at, opacity)) if fill_a > 0.0 => {
                        fill_a *= opacity;
                        rgb_of(fill_at(x))
                    }
                    _ => {
                        fill_a = 0.0;
                        [0; 3]
                    }
                };
                if ring_a <= 0.0 && fill_a <= 0.0 {
                    continue;
                }
                // Both layers are weighed against the background in one step, so where the
                // ring's inner edge and the fill share a pixel no seam of background shows.
                let px = &mut pixels[row + (x - sx) as usize];
                let under = [(*px >> 16) & 0xFF, (*px >> 8) & 0xFF, *px & 0xFF];
                let keep = 1.0 - ring_a - fill_a;
                let mut out = [0u32; 3];
                for i in 0..3 {
                    let v = under[i] as f32 * keep + ring_rgb[i] as f32 * ring_a + fill_rgb[i] as f32 * fill_a;
                    out[i] = v.round().clamp(0.0, 255.0) as u32;
                }
                *px = 0xFF00_0000 | (out[0] << 16) | (out[1] << 8) | out[2];
            }
        }
    }
}

unsafe fn solid_rect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, color: COLORREF) {
    if r <= l || b <= t {
        return;
    }
    let rc = RECT {
        left: l,
        top: t,
        right: r,
        bottom: b,
    };
    let br = CreateSolidBrush(color);
    FillRect(hdc, &rc, br);
    DeleteObject(br as _);
}

/// Blend a solid colour over a rectangle at the given opacity.
pub unsafe fn alpha_rect(hdc: HDC, l: i32, t: i32, r: i32, b: i32, color: COLORREF, alpha: u8) {
    if r <= l || b <= t || alpha == 0 {
        return;
    }
    if alpha == 255 {
        solid_rect(hdc, l, t, r, b, color);
        return;
    }
    // One reusable source pixel, stretched over the rectangle by the blend.
    let src = match PIXEL.with(|p| p.borrow_mut().take()) {
        Some(d) => Some(d),
        None => Dib::new(1, 1),
    };
    let Some(mut src) = src else {
        return;
    };
    let rgb = rgb_of(color);
    src.pixels()[0] = 0xFF00_0000 | (rgb[0] << 16) | (rgb[1] << 8) | rgb[2];
    let bf = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: alpha,
        AlphaFormat: 0,
    };
    GdiAlphaBlend(hdc, l, t, r - l, b - t, src.dc, 0, 0, 1, 1, bf);
    PIXEL.with(|p| *p.borrow_mut() = Some(src));
}

/// What fills a rounded rectangle.
pub enum Fill<'a> {
    None,
    /// One colour at the given opacity.
    Solid(COLORREF, u8),
    /// Equal vertical bands, left to right.
    Bands(&'a [COLORREF]),
}

/// A rounded rectangle with smooth corners: an optional fill and an optional outline ring
/// `ring_px` thick just inside the edge, with `gap_px` of the background left between the two.
///
/// `corner` is a `theme::radii` token in pixels, used the way `RoundRect` uses it (the corner's
/// diameter), and the rectangle covers the same pixels `RoundRect` would. Only the corners are
/// composited per pixel; the straight runs are plain rectangle fills, so a full-height card
/// costs no more than a button.
pub unsafe fn round_rect(
    hdc: HDC,
    rect: &RECT,
    corner: i32,
    fill: Fill,
    ring: Option<(COLORREF, i32)>,
    gap_px: i32,
) {
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    if w <= 0 || h <= 0 {
        return;
    }
    let radius = (corner as f32 / 2.0).min(w as f32 / 2.0).min(h as f32 / 2.0).max(0.0);
    let ring_px = ring.map(|r| r.1.max(0)).unwrap_or(0);
    let inset = ring_px + gap_px.max(0);
    let ring_f = ring.map(|r| (r.0, ring_px as f32));
    let band_w = (rect.right - rect.left).max(1);
    let bands = |colors: &[COLORREF], x: i32| -> COLORREF {
        let n = colors.len() as i32;
        colors[(((x - rect.left) * n) / band_w).clamp(0, n - 1) as usize]
    };

    // The corner squares must hold everything that curves: the outer arc and both inner ones.
    let tile = (radius.ceil() as i32).max(inset) + 1;
    let banded = matches!(fill, Fill::Bands(_));
    if banded || tile * 2 >= w.min(h) || w * h <= 4096 {
        let Some(mut s) = Surface::open(hdc, rect.left, rect.top, rect.right, rect.bottom) else {
            return;
        };
        let all = (rect.left, rect.top, rect.right, rect.bottom);
        match fill {
            Fill::None => s.round_layers(rect, radius, ring_f, gap_px as f32, None, all),
            Fill::Solid(c, a) => {
                s.round_layers(rect, radius, ring_f, gap_px as f32, Some((&|_| c, a as f32 / 255.0)), all)
            }
            Fill::Bands(colors) if !colors.is_empty() => {
                s.round_layers(rect, radius, ring_f, gap_px as f32, Some((&|x| bands(colors, x), 1.0)), all)
            }
            Fill::Bands(_) => s.round_layers(rect, radius, ring_f, gap_px as f32, None, all),
        }
        s.close();
        return;
    }

    let (l, t, r, b) = (rect.left, rect.top, rect.right, rect.bottom);
    if let Fill::Solid(c, a) = fill {
        alpha_rect(hdc, l + tile, t + inset, r - tile, t + tile, c, a);
        alpha_rect(hdc, l + inset, t + tile, r - inset, b - tile, c, a);
        alpha_rect(hdc, l + tile, b - tile, r - tile, b - inset, c, a);
    }
    if let Some((c, _)) = ring {
        solid_rect(hdc, l + tile, t, r - tile, t + ring_px, c);
        solid_rect(hdc, l + tile, b - ring_px, r - tile, b, c);
        solid_rect(hdc, l, t + tile, l + ring_px, b - tile, c);
        solid_rect(hdc, r - ring_px, t + tile, r, b - tile, c);
    }
    for (cl, ct) in [(l, t), (r - tile, t), (l, b - tile), (r - tile, b - tile)] {
        let Some(mut s) = Surface::open(hdc, cl, ct, cl + tile, ct + tile) else {
            continue;
        };
        let clip = (cl, ct, cl + tile, ct + tile);
        match fill {
            Fill::Solid(c, a) => {
                s.round_layers(rect, radius, ring_f, gap_px as f32, Some((&|_| c, a as f32 / 255.0)), clip)
            }
            _ => s.round_layers(rect, radius, ring_f, gap_px as f32, None, clip),
        }
        s.close();
    }
}

/// A circle or ellipse in the box GDI's `Ellipse` would be given, drawn the way `Ellipse` draws
/// it (a filled interior with a pen of `pen_px` centred on the edge) but with smooth edges.
pub unsafe fn ellipse(
    hdc: HDC,
    l: i32,
    t: i32,
    r: i32,
    b: i32,
    fill: Option<COLORREF>,
    pen: Option<(COLORREF, i32)>,
) {
    let pen_px = pen.map(|p| p.1.max(1) as f32).unwrap_or(0.0);
    let (rx, ry) = ((r - l) as f32 / 2.0, (b - t) as f32 / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let (cx, cy) = (l as f32 + rx, t as f32 + ry);
    let grow = (pen_px / 2.0).ceil() as i32 + 1;
    let Some(mut s) = Surface::open(hdc, l - grow, t - grow, r + grow, b + grow) else {
        return;
    };
    let bounds = ((l - grow) as f32, (t - grow) as f32, (r + grow) as f32, (b + grow) as f32);
    // GDI runs the pen through the centres of the outermost pixels, half a pixel inside the box.
    let scale = rx.min(ry);
    let edge = |px: f32, py: f32| (((px - cx) / rx).powi(2) + ((py - cy) / ry).powi(2)).sqrt() * scale - scale;
    let outer = pen_px / 2.0 - 0.5;
    if let Some(c) = fill {
        let reach = if pen.is_some() { outer - pen_px / 2.0 } else { 0.0 };
        s.cover(bounds, c, 1.0, |px, py| edge(px, py) - reach);
    }
    if let Some((c, _)) = pen {
        s.cover(bounds, c, 1.0, |px, py| (edge(px, py) - (outer - pen_px / 2.0)).abs() - pen_px / 2.0);
    }
    s.close();
}

/// A line through pixel coordinates as `MoveToEx`/`LineTo` take them, with smooth edges and
/// round ends. Unlike `LineTo`, the last point is drawn.
pub unsafe fn polyline(hdc: HDC, points: &[(i32, i32)], width: i32, color: COLORREF) {
    if points.len() < 2 {
        return;
    }
    let width = width.max(1) as f32;
    let reach = (width / 2.0).ceil() as i32 + 1;
    let (mut l, mut t, mut r, mut b) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(x, y) in points {
        l = l.min(x - reach);
        t = t.min(y - reach);
        r = r.max(x + reach + 1);
        b = b.max(y + reach + 1);
    }
    let Some(mut s) = Surface::open(hdc, l, t, r, b) else {
        return;
    };
    let pts: Vec<(f32, f32)> = points.iter().map(|&(x, y)| (x as f32 + 0.5, y as f32 + 0.5)).collect();
    s.stroke(&pts, width, color);
    s.close();
}

fn text_key(height: i32, weight: i32, text: &[u16]) -> u64 {
    // FNV-1a: small, and no worse than a string key for a few hundred short labels.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: u32| {
        for b in v.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    eat(height as u32);
    eat(weight as u32);
    for &c in text {
        eat(c as u32);
    }
    h
}

/// How tall the enlarged font's flat-topped lowercase and capital letters stand.
unsafe fn measure_zones(big: HFONT) -> Zones {
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return Zones::default();
    }
    let old = SelectObject(dc, big as _);
    let mut tm: TEXTMETRICW = zeroed();
    GetTextMetricsW(dc, &mut tm);
    SelectObject(dc, old);
    DeleteDC(dc);
    let mut heights = [0.0f32; 2];
    for (slot, letter) in heights.iter_mut().zip(['x', 'H']) {
        let wide = [letter as u16];
        let Some(mut dib) = Dib::new(tm.tmMaxCharWidth.clamp(8, 2048), tm.tmHeight.clamp(8, 2048)) else {
            return Zones::default();
        };
        SelectObject(dib.dc, big as _);
        SetBkMode(dib.dc, TRANSPARENT as i32);
        SetTextColor(dib.dc, 0x00FF_FFFF);
        TextOutW(dib.dc, 0, 0, wide.as_ptr(), 1);
        let (w, h) = (dib.w as usize, dib.h as usize);
        let px = dib.pixels();
        // The first row from the top that is solidly inked marks the letter's height.
        let top = (0..h).find(|&y| px[y * w..][..w].iter().any(|&p| (p >> 8) & 0xFF >= 128));
        dib.free();
        match top {
            Some(y) if (y as i32) < tm.tmAscent => *slot = (tm.tmAscent - y as i32) as f32,
            _ => return Zones::default(),
        }
    }
    Zones {
        x_height: heights[0],
        cap_height: heights[1],
    }
}

/// Render one line of text at `TEXT_SCALE` times its size and average it down to a coverage
/// mask the size GDI lays the text out at.
unsafe fn render_mask(cache: &mut TextCache, font: HFONT, lf: &LOGFONTW, text: &[u16]) -> Mask {
    let empty = |advance: i32, cell_h: i32| Mask {
        advance,
        cell_h,
        ox: 0,
        oy: 0,
        w: 0,
        h: 0,
        data: Box::new([]),
    };
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return empty(0, 0);
    }
    let old_font = SelectObject(dc, font as _);
    let mut size1 = SIZE { cx: 0, cy: 0 };
    let mut tm1: TEXTMETRICW = zeroed();
    GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size1);
    GetTextMetricsW(dc, &mut tm1);

    let key = (lf.lfHeight, lf.lfWeight);
    if !cache.big_fonts.contains_key(&key) {
        let mut big_lf = *lf;
        big_lf.lfHeight = lf.lfHeight * TEXT_SCALE;
        big_lf.lfWidth = 0;
        big_lf.lfQuality = ANTIALIASED_QUALITY as u8;
        let font = CreateFontIndirectW(&big_lf);
        let zones = if font.is_null() { Zones::default() } else { measure_zones(font) };
        cache.big_fonts.insert(key, BigFont { font, zones });
    }
    let BigFont { font: big, zones } = cache.big_fonts[&key];
    let mut size_n = SIZE { cx: 0, cy: 0 };
    let mut tm_n: TEXTMETRICW = zeroed();
    if !big.is_null() {
        SelectObject(dc, big as _);
        GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size_n);
        GetTextMetricsW(dc, &mut tm_n);
    }
    if big.is_null() || size1.cx <= 0 || size_n.cx <= 0 || tm1.tmHeight <= 0 {
        SelectObject(dc, old_font);
        DeleteDC(dc);
        return empty(size1.cx.max(0), tm1.tmHeight.max(0));
    }

    // Across, the enlarged line is fitted to the width GDI gives the real one, so centred and
    // right-aligned text lands where layout expects. Down, the two baselines are lined up and
    // the letter heights are fitted to whole pixels (see `Zones`), which keeps the feet and the
    // flat tops of the letters on pixel boundaries instead of smeared across two rows.
    let sx = size_n.cx as f32 / size1.cx as f32;
    let out_w = size1.cx + 2 * TEXT_PAD;
    let out_h = tm1.tmHeight + 2 * TEXT_PAD;
    let big_w = (out_w as f32 * sx).ceil() as i32 + 1;
    let big_h = out_h * TEXT_SCALE;
    let Some(mut dib) = Dib::new(big_w, big_h) else {
        SelectObject(dc, old_font);
        DeleteDC(dc);
        return empty(size1.cx, tm1.tmHeight);
    };
    SelectObject(dib.dc, big as _);
    SetBkMode(dib.dc, TRANSPARENT as i32);
    SetTextColor(dib.dc, 0x00FF_FFFF);
    let origin_x = (TEXT_PAD as f32 * sx).round() as i32;
    let origin_y = (TEXT_PAD + tm1.tmAscent) * TEXT_SCALE - tm_n.tmAscent;
    TextOutW(dib.dc, origin_x, origin_y, text.as_ptr(), text.len() as i32);
    SelectObject(dc, old_font);
    DeleteDC(dc);

    let src = dib.pixels();
    let (bw, ow, oh) = (big_w as usize, out_w as usize, out_h as usize);
    let mut data = vec![0u8; ow * oh];
    let mut column = vec![0.0f32; bw];
    let offset = origin_x as f32 - TEXT_PAD as f32 * sx;
    let baseline_out = (TEXT_PAD + tm1.tmAscent) as f32;
    let baseline_big = baseline_out * TEXT_SCALE as f32;
    let (mut x_min, mut x_max, mut y_min, mut y_max) = (ow, 0usize, oh, 0usize);
    for oy in 0..oh {
        // The band of enlarged rows this output row stands for.
        let v0 = (baseline_big - zones.source_height(baseline_out - oy as f32)).clamp(0.0, big_h as f32);
        let v1 = (baseline_big - zones.source_height(baseline_out - oy as f32 - 1.0)).clamp(0.0, big_h as f32);
        if v1 <= v0 {
            continue;
        }
        column.fill(0.0);
        let mut any = false;
        let mut r = v0.floor() as usize;
        while (r as f32) < v1 && r < big_h as usize {
            let share = v1.min(r as f32 + 1.0) - v0.max(r as f32);
            let row = &src[r * bw..][..bw];
            for (sum, &px) in column.iter_mut().zip(row) {
                let v = (px >> 8) & 0xFF;
                if v != 0 {
                    *sum += v as f32 * share;
                    any = true;
                }
            }
            r += 1;
        }
        if !any {
            continue;
        }
        let norm = sx * (v1 - v0) * 255.0;
        for ox in 0..ow {
            let x0 = ox as f32 * sx + offset;
            let x1 = x0 + sx;
            let mut acc = 0.0f32;
            let mut bx = x0.floor().max(0.0) as usize;
            while (bx as f32) < x1 && bx < bw {
                let share = (x1.min(bx as f32 + 1.0) - x0.max(bx as f32)).max(0.0);
                acc += column[bx] * share;
                bx += 1;
            }
            let v = ((acc / norm) * 255.0 + 0.5).min(255.0) as u8;
            if v != 0 {
                data[oy * ow + ox] = v;
                x_min = x_min.min(ox);
                x_max = x_max.max(ox);
                y_min = y_min.min(oy);
                y_max = y_max.max(oy);
            }
        }
    }
    dib.free();

    if x_max < x_min || y_max < y_min {
        return empty(size1.cx, tm1.tmHeight);
    }
    let (w, h) = (x_max - x_min + 1, y_max - y_min + 1);
    let mut tight = Vec::with_capacity(w * h);
    for y in y_min..=y_max {
        tight.extend_from_slice(&data[y * ow + x_min..][..w]);
    }
    Mask {
        advance: size1.cx,
        cell_h: tm1.tmHeight,
        ox: x_min as i32 - TEXT_PAD,
        oy: y_min as i32 - TEXT_PAD,
        w: w as i32,
        h: h as i32,
        data: tight.into_boxed_slice(),
    }
}

/// The text GDI would show for `DT_END_ELLIPSIS` in a box `avail` pixels wide.
unsafe fn ellipsize(font: HFONT, text: &[u16], avail: i32) -> Vec<u16> {
    let dots = [b'.' as u16; 3];
    let dc = CreateCompatibleDC(null_mut());
    let old = SelectObject(dc, font as _);
    let mut dots_size = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(dc, dots.as_ptr(), 3, &mut dots_size);
    let mut fit: i32 = 0;
    let mut size = SIZE { cx: 0, cy: 0 };
    GetTextExtentExPointW(
        dc,
        text.as_ptr(),
        text.len() as i32,
        (avail - dots_size.cx).max(0),
        &mut fit,
        null_mut(),
        &mut size,
    );
    SelectObject(dc, old);
    DeleteDC(dc);
    let keep = (fit.max(1) as usize).min(text.len());
    let mut out = text[..keep].to_vec();
    out.extend_from_slice(&dots);
    out
}

fn text_alpha_table(light_on_dark: bool) -> &'static [u8; 256] {
    use std::sync::OnceLock;
    static LIGHT: OnceLock<[u8; 256]> = OnceLock::new();
    static DARK: OnceLock<[u8; 256]> = OnceLock::new();
    // Blending in display space thins light text on a dark ground and fattens dark text on a
    // light one. A gentle curve each way gives both the weight the outlines were drawn with.
    let build = |gamma: f32| {
        let mut t = [0u8; 256];
        for (i, v) in t.iter_mut().enumerate() {
            *v = ((i as f32 / 255.0).powf(gamma) * 255.0 + 0.5) as u8;
        }
        t
    };
    if light_on_dark {
        LIGHT.get_or_init(|| build(0.80))
    } else {
        DARK.get_or_init(|| build(1.10))
    }
}

/// One line of text, smoothed in both directions.
///
/// Takes the same font, box and `DT_*` alignment flags as `DrawTextW` (single line; left, centre
/// or right; optional vertical centring and end ellipsis) and places the text exactly where
/// `DrawTextW` would, at the width GDI measures, so nothing in the layout moves.
pub unsafe fn text(hdc: HDC, font: HFONT, color: COLORREF, text: &str, rect: &RECT, flags: u32) {
    if text.is_empty() || font.is_null() || rect.right <= rect.left {
        return;
    }
    let mut lf: LOGFONTW = zeroed();
    if GetObjectW(font as _, size_of::<LOGFONTW>() as i32, &mut lf as *mut _ as *mut _) == 0 {
        return;
    }
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let avail = rect.right - rect.left;

    TEXT.with(|cell| {
        let mut cache = cell.borrow_mut();
        let mut key = text_key(lf.lfHeight, lf.lfWeight, &wide);
        if !cache.masks.contains_key(&key) {
            let mask = render_mask(&mut cache, font, &lf, &wide);
            store_mask(&mut cache, key, mask);
        }
        if (flags & DT_END_ELLIPSIS) != 0 && cache.masks[&key].advance > avail {
            wide = ellipsize(font, &wide, avail);
            key = text_key(lf.lfHeight, lf.lfWeight, &wide);
            if !cache.masks.contains_key(&key) {
                let mask = render_mask(&mut cache, font, &lf, &wide);
                store_mask(&mut cache, key, mask);
            }
        }
        let mask = &cache.masks[&key];
        if mask.w == 0 || mask.h == 0 {
            return;
        }

        let x = if (flags & DT_CENTER) != 0 {
            rect.left + (avail - mask.advance) / 2
        } else if (flags & DT_RIGHT) != 0 {
            rect.right - mask.advance
        } else {
            rect.left
        };
        let y = if (flags & DT_VCENTER) != 0 {
            rect.top + (rect.bottom - rect.top - mask.cell_h) / 2
        } else {
            rect.top
        };
        // Clipped to the box side to side, as DrawTextW does. Top and bottom are left open: a
        // box a pixel shorter than the line must not shave the letters.
        let (ml, mt) = (x + mask.ox, y + mask.oy);
        let l = ml.max(rect.left);
        let r = (ml + mask.w).min(rect.right);
        if r <= l {
            return;
        }
        let Some(mut s) = Surface::open(hdc, l, mt, r, mt + mask.h) else {
            return;
        };
        let rgb = rgb_of(color);
        let luma = (rgb[0] * 54 + rgb[1] * 183 + rgb[2] * 19) >> 8;
        let table = text_alpha_table(luma >= 128);
        let stride = s.dib.w as usize;
        let pixels = s.dib.pixels();
        for row in 0..mask.h as usize {
            let src = &mask.data[row * mask.w as usize + (l - ml) as usize..][..(r - l) as usize];
            let dst = &mut pixels[row * stride..][..(r - l) as usize];
            for (px, &a) in dst.iter_mut().zip(src) {
                if a != 0 {
                    blend(px, rgb, table[a as usize] as u32);
                }
            }
        }
        s.close();
    });
}

fn store_mask(cache: &mut TextCache, key: u64, mask: Mask) {
    let cost = mask.data.len() + size_of::<Mask>() + 16;
    if cache.bytes + cost > TEXT_CACHE_BYTES {
        cache.masks = HashMap::new();
        cache.bytes = 0;
    }
    cache.bytes += cost;
    cache.masks.insert(key, mask);
}

/// An icon's pixels as premultiplied `0xAARRGGBB`, top row first.
unsafe fn icon_pixels(icon: HICON) -> Option<(Vec<u32>, i32, i32)> {
    let mut info: ICONINFO = zeroed();
    if icon.is_null() || GetIconInfo(icon, &mut info) == 0 {
        return None;
    }
    let mut out = None;
    if !info.hbmColor.is_null() {
        let mut bm: windows_sys::Win32::Graphics::Gdi::BITMAP = zeroed();
        let got = GetObjectW(
            info.hbmColor as _,
            size_of::<windows_sys::Win32::Graphics::Gdi::BITMAP>() as i32,
            &mut bm as *mut _ as *mut _,
        );
        if got != 0 && bm.bmWidth > 0 && bm.bmHeight > 0 {
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut px = vec![0u32; (w * h) as usize];
            let dc = CreateCompatibleDC(null_mut());
            let rows = GetDIBits(dc, info.hbmColor, 0, h as u32, px.as_mut_ptr() as *mut _, &mut bmi, DIB_RGB_COLORS);
            DeleteDC(dc);
            if rows == h {
                // Icons store straight alpha; averaging needs it multiplied through.
                for p in px.iter_mut() {
                    let a = *p >> 24;
                    let m = |c: u32| (c * a + 127) / 255;
                    *p = (a << 24) | (m((*p >> 16) & 0xFF) << 16) | (m((*p >> 8) & 0xFF) << 8) | m(*p & 0xFF);
                }
                out = Some((px, w, h));
            }
        }
    }
    if !info.hbmColor.is_null() {
        DeleteObject(info.hbmColor as _);
    }
    if !info.hbmMask.is_null() {
        DeleteObject(info.hbmMask as _);
    }
    out
}

/// Shrink (or stretch) a premultiplied image by averaging every source pixel that falls under
/// each destination pixel, weighted by how much of it does.
pub fn resample(src: &[u32], sw: i32, sh: i32, dw: i32, dh: i32) -> Vec<u32> {
    let mut out = vec![0u32; (dw.max(0) * dh.max(0)) as usize];
    if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 {
        return out;
    }
    let (fx, fy) = (sw as f32 / dw as f32, sh as f32 / dh as f32);
    // Horizontal spans are the same for every row, so work them out once.
    let spans: Vec<(usize, usize, f32, f32)> = (0..dw)
        .map(|x| {
            let (x0, x1) = (x as f32 * fx, (x + 1) as f32 * fx);
            let first = x0.floor() as usize;
            let last = ((x1.ceil() as usize).max(first + 1)).min(sw as usize);
            (first, last, x0, x1)
        })
        .collect();
    for y in 0..dh {
        let (y0, y1) = (y as f32 * fy, (y + 1) as f32 * fy);
        let last_row = ((y1.ceil() as usize).max(y0.floor() as usize + 1)).min(sh as usize);
        for (x, &(first, last, x0, x1)) in spans.iter().enumerate() {
            let mut acc = [0.0f32; 4];
            let mut area = 0.0f32;
            for sy in y0.floor() as usize..last_row {
                let wy = (y1.min(sy as f32 + 1.0) - y0.max(sy as f32)).max(0.0);
                for sx in first..last {
                    let wx = (x1.min(sx as f32 + 1.0) - x0.max(sx as f32)).max(0.0);
                    let wgt = wx * wy;
                    let p = src[sy * sw as usize + sx];
                    acc[0] += (p >> 24) as f32 * wgt;
                    acc[1] += ((p >> 16) & 0xFF) as f32 * wgt;
                    acc[2] += ((p >> 8) & 0xFF) as f32 * wgt;
                    acc[3] += (p & 0xFF) as f32 * wgt;
                    area += wgt;
                }
            }
            if area > 0.0 {
                let c = |v: f32| ((v / area) + 0.5).min(255.0) as u32;
                out[(y * dw) as usize + x] = (c(acc[0]) << 24) | (c(acc[1]) << 16) | (c(acc[2]) << 8) | c(acc[3]);
            }
        }
    }
    out
}

/// How bright the logo is at each pixel, from the premultiplied pixels of its icon frame. The
/// frame is the photo with black made transparent, so a pixel's premultiplied grey is what the
/// photo showed there. The value fills all four channels, which lets `resample` average it.
fn logo_brightness(px: &[u32]) -> Vec<u32> {
    px.iter().map(|&p| ((p >> 8) & 0xFF) * 0x0101_0101).collect()
}

/// The fan in the middle of the logo on its own, with the swooshes around it faded out. Takes
/// and returns premultiplied pixels; the result is a smaller square of the side returned.
fn fan_only(src: &[u32], sw: i32, sh: i32) -> (Vec<u32>, i32) {
    let full = sw.min(sh);
    let (inner, outer) = (FAN_INNER * full as f32, FAN_OUTER * full as f32);
    let side = (((FAN_CROP * full as f32).ceil() as i32) * 2).clamp(1, full);
    let (x0, y0) = ((sw - side) / 2, (sh - side) / 2);
    let (cx, cy) = (sw as f32 / 2.0, sh as f32 / 2.0);
    let mut out = Vec::with_capacity((side * side) as usize);
    for y in y0..y0 + side {
        for x in x0..x0 + side {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let t = (((dx * dx + dy * dy).sqrt() - inner) / (outer - inner)).clamp(0.0, 1.0);
            let keep = 1.0 - t * t * (3.0 - 2.0 * t);
            let p = src[(y * sw + x) as usize];
            let ch = |shift: u32| (((p >> shift) & 0xFF) as f32 * keep + 0.5) as u32;
            out.push((ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0));
        }
    }
    (out, side)
}

/// How much to strengthen the logo at `size` pixels. Its thin strokes lose weight as they are
/// averaged down, so the header size is lifted to keep them visible and the large splash size
/// is left exactly as the photo is.
fn small_size_lift(size: i32) -> f32 {
    1.0 + 0.4 * ((112 - size) as f32 / 64.0).clamp(0.0, 1.0)
}

/// Premultiplied pixels of the logo in one colour: `brightness` says how much of `ink` each
/// pixel gets, times `lift`.
fn inked(brightness: &[u32], ink: COLORREF, lift: f32) -> Vec<u32> {
    let [r, g, b] = rgb_of(ink);
    brightness
        .iter()
        .map(|&p| {
            let a = (((p >> 24) as f32 * lift + 0.5) as u32).min(255);
            let m = |c: u32| (c * a + 127) / 255;
            (a << 24) | (m(r) << 16) | (m(g) << 8) | m(b)
        })
        .collect()
}

/// Draw the logo at `size` pixels in one colour. `master` is the largest frame of the app icon;
/// its brightness decides how much of `ink` each pixel gets, so the mark has no background of
/// its own and reads on any surface: light ink on the dark theme reproduces the photo, dark ink
/// on the light theme gives the same mark in the colour of the text. It is averaged down rather
/// than decimated, and the scaled bitmap is kept until a different size or colour is asked for.
pub unsafe fn draw_logo(hdc: HDC, master: HICON, x: i32, y: i32, size: i32, ink: COLORREF) {
    if master.is_null() || size <= 0 {
        return;
    }
    let previous = ICON.with(|c| c.borrow_mut().take());
    let reuse = previous
        .as_ref()
        .map(|i| i.master == master && i.size == size && i.ink == ink)
        .unwrap_or(false);
    let current = if reuse {
        previous.map(|mut icon| {
            icon.source = None;
            icon
        })
    } else {
        let (old_dib, kept) = match previous {
            Some(i) if i.master == master => (Some(i.dib), i.source),
            Some(i) => (Some(i.dib), None),
            None => (None, None),
        };
        if let Some(d) = old_dib {
            d.free();
        }
        let source = kept.or_else(|| icon_pixels(master).map(|(px, w, h)| (logo_brightness(&px), w, h)));
        match source {
            Some((src, sw, sh)) => Dib::new(size, size).map(|mut dib| {
                let scaled = resample(&src, sw, sh, size, size);
                dib.pixels().copy_from_slice(&inked(&scaled, ink, small_size_lift(size)));
                IconCache {
                    master,
                    size,
                    ink,
                    dib,
                    source: Some((src, sw, sh)),
                }
            }),
            None => None,
        }
    };
    ICON.with(|c| *c.borrow_mut() = current);
    ICON.with(|c| {
        if let Some(icon) = c.borrow().as_ref() {
            let bf = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            GdiAlphaBlend(hdc, x, y, size, size, icon.dib.dc, 0, 0, size, size, bf);
        }
    });
}

/// A new icon of exactly `size` pixels, averaged down from `master`. Windows otherwise picks the
/// nearest frame in the file and stretches it, which is what blurs a 20 or 40 pixel icon on a
/// 125% display. Small icons hold the fan alone, as the small frames of the icon file do. The
/// caller owns the result and frees it with `DestroyIcon`.
pub unsafe fn make_icon(master: HICON, size: i32) -> HICON {
    if size <= 0 {
        return null_mut();
    }
    let Some((src, sw, sh)) = icon_pixels(master) else {
        return null_mut();
    };
    let (src, sw, sh) = if size <= FAN_ONLY_UP_TO && sw.min(sh) > FAN_ONLY_UP_TO {
        let (fan, side) = fan_only(&src, sw, sh);
        (fan, side, side)
    } else {
        (src, sw, sh)
    };
    let Some(mut dib) = Dib::new(size, size) else {
        return null_mut();
    };
    for (dst, p) in dib.pixels().iter_mut().zip(resample(&src, sw, sh, size, size)) {
        // Back to straight alpha, which is what an icon's colour bitmap holds.
        let a = p >> 24;
        let u = |c: u32| if a == 0 { 0 } else { ((c * 255 + a / 2) / a).min(255) };
        *dst = (a << 24) | (u((p >> 16) & 0xFF) << 16) | (u((p >> 8) & 0xFF) << 8) | u(p & 0xFF);
    }
    // With an alpha channel present the mask is ignored, but one must still be supplied.
    let mask_bits = vec![0u8; (((size + 15) / 16) * 2 * size) as usize];
    let mask = CreateBitmap(size, size, 1, 1, mask_bits.as_ptr() as *const _);
    SelectObject(dib.dc, dib.old);
    let info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: dib.bmp,
    };
    let icon = CreateIconIndirect(&info);
    DeleteObject(mask as _);
    DeleteObject(dib.bmp as _);
    DeleteDC(dib.dc);
    icon
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_is_half_on_the_edge_and_full_or_empty_a_pixel_away() {
        assert_eq!(coverage(0.0), 0.5);
        assert_eq!(coverage(-0.5), 1.0);
        assert_eq!(coverage(0.5), 0.0);
        assert_eq!(coverage(-4.0), 1.0);
        assert_eq!(coverage(4.0), 0.0);
    }

    #[test]
    fn blend_reaches_both_ends_and_rounds_in_between() {
        let mut px = 0x0010_2030;
        blend(&mut px, [200, 100, 50], 0);
        assert_eq!(px, 0x0010_2030);
        blend(&mut px, [200, 100, 50], 255);
        assert_eq!(px & 0x00FF_FFFF, (200 << 16) | (100 << 8) | 50);
        let mut grey = 0x0000_0000;
        blend(&mut grey, [255, 255, 255], 128);
        assert_eq!(grey & 0xFF, 128);
    }

    #[test]
    fn segment_distance_measures_to_the_nearest_point_of_the_segment() {
        let (a, b) = ((0.0, 0.0), (10.0, 0.0));
        assert_eq!(segment_distance(5.0, 3.0, a, b), 3.0);
        assert_eq!(segment_distance(-4.0, 0.0, a, b), 4.0);
        assert_eq!(segment_distance(13.0, 4.0, a, b), 5.0);
        assert_eq!(segment_distance(2.0, 2.0, a, a), 8.0f32.sqrt());
    }

    #[test]
    fn resample_keeps_a_flat_image_flat_and_averages_a_checkerboard() {
        let flat = vec![0xFF40_8020u32; 8 * 8];
        assert!(resample(&flat, 8, 8, 3, 3).iter().all(|&p| p == 0xFF40_8020));

        let checker: Vec<u32> = (0..16).map(|i| if (i % 4 + i / 4) % 2 == 0 { 0xFFFF_FFFF } else { 0 }).collect();
        let half = resample(&checker, 4, 4, 2, 2);
        for p in half {
            assert!((p >> 24).abs_diff(128) <= 1 && (p & 0xFF).abs_diff(128) <= 1, "{p:08X}");
        }
    }

    #[test]
    fn resample_handles_sizes_that_do_not_divide_evenly() {
        // 256 -> 50 is the header logo at 125%: every destination pixel must get a full share.
        let src = vec![0xFFFF_FFFFu32; 256 * 256];
        let out = resample(&src, 256, 256, 50, 50);
        assert_eq!(out.len(), 2500);
        assert!(out.iter().all(|&p| p == 0xFFFF_FFFF));
    }

    #[test]
    fn fan_only_keeps_the_middle_and_fades_out_everything_past_the_blades() {
        let src = vec![0xFFFF_FFFFu32; 256 * 256];
        let (fan, side) = fan_only(&src, 256, 256);
        assert_eq!(side, 140);
        assert_eq!(fan.len(), 140 * 140);
        let at = |x: i32, y: i32| fan[(y * side + x) as usize];
        // The hub and a point 64 px out are untouched.
        assert_eq!(at(70, 70), 0xFFFF_FFFF);
        assert_eq!(at(70, 5), 0xFFFF_FFFF);
        // 67.5 px out is part way through the fade, with all four channels scaled alike.
        let mid = at(2, 70);
        assert!((100..200).contains(&(mid >> 24)), "{mid:08X}");
        assert_eq!(mid, (mid >> 24) * 0x0101_0101);
        // The edge of the frame and its corners are clear.
        for (x, y) in [(0, 70), (139, 70), (70, 0), (70, 139), (0, 0), (139, 0), (0, 139), (139, 139)] {
            assert_eq!(at(x, y), 0, "({x},{y})");
        }
    }

    #[test]
    fn logo_is_strengthened_at_header_size_and_left_alone_when_large() {
        assert_eq!(small_size_lift(40), 1.4);
        assert_eq!(small_size_lift(48), 1.4);
        assert_eq!(small_size_lift(80), 1.2);
        assert_eq!(small_size_lift(112), 1.0);
        assert_eq!(small_size_lift(256), 1.0);
        // Never a jump from one size to the next, so the splash shrinks smoothly.
        for size in 16..300 {
            let step = small_size_lift(size) - small_size_lift(size + 1);
            assert!((0.0..0.007).contains(&step), "{size}: {step}");
        }
    }

    #[test]
    fn logo_pixels_take_the_ink_colour_in_proportion_to_brightness() {
        assert_eq!(logo_brightness(&[0xFF80_8080, 0x4010_1010, 0]), [0x8080_8080, 0x1010_1010, 0]);

        let brightness = [0, 0x8080_8080, 0xFFFF_FFFF];
        // White ink gives the photo back.
        assert_eq!(inked(&brightness, 0x00FF_FFFF, 1.0), brightness);
        // Ink 18, 18, 20: nothing where the photo is black, solid ink where it is white.
        let ink = inked(&brightness, 0x0014_1212, 1.0);
        assert_eq!(ink, [0, 0x8009_090A, 0xFF12_1214]);
        // A lift strengthens the middle and cannot go past solid.
        let lifted = inked(&brightness, 0x00FF_FFFF, 1.4);
        assert_eq!(lifted, [0, 0xB3B3_B3B3, 0xFFFF_FFFF]);
    }

    /// The 256 px frame of the icon built into this executable.
    unsafe fn embedded_master() -> HICON {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{LoadImageW, IMAGE_ICON, LR_DEFAULTCOLOR};
        let icon = LoadImageW(GetModuleHandleW(core::ptr::null()), 1 as *const u16, IMAGE_ICON, 256, 256, LR_DEFAULTCOLOR)
            as HICON;
        assert!(!icon.is_null(), "the executable has no icon resource");
        icon
    }

    /// Strongest opacity along the outermost ring of pixels.
    fn edge_alpha(px: &[u32], size: usize) -> u32 {
        (0..size)
            .flat_map(|i| [i, (size - 1) * size + i, i * size, i * size + size - 1])
            .map(|i| px[i] >> 24)
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn embedded_logo_is_the_generated_picture_with_nothing_behind_it() {
        use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;
        unsafe {
            let master = embedded_master();
            let (px, w, h) = icon_pixels(master).expect("icon pixels");
            DestroyIcon(master);
            assert_eq!((w, h), (256, 256));
            // No square, tile or border: the rim of the frame is empty and most of it is clear.
            assert_eq!(edge_alpha(&px, 256), 0);
            let clear = px.iter().filter(|&&p| p >> 24 == 0).count();
            assert!(clear > 256 * 256 / 2, "only {clear} clear pixels");
            // The hub in the middle is solid metal.
            let hub = px[128 * 256 + 128];
            assert_eq!(hub >> 24, 255);
            assert!(hub & 0xFF > 60, "{hub:08X}");

            // The brightness the app draws from must be what `scripts/gen_logo_icon.ps1` wrote;
            // it prints these three figures. The soft-edge total would roughly halve if Windows
            // handed the frame back with its alpha already multiplied in.
            let brightness = logo_brightness(&px);
            let total: u64 = brightness.iter().map(|&v| (v & 0xFF) as u64).sum();
            let lit = brightness.iter().filter(|&&v| v != 0).count() as u64;
            let soft: u64 = px
                .iter()
                .zip(&brightness)
                .filter(|(&p, _)| p >> 24 > 0 && p >> 24 < 255)
                .map(|(_, &v)| (v & 0xFF) as u64)
                .sum();
            for (name, got, want) in [("total", total, 1_920_262u64), ("lit", lit, 19_967), ("soft", soft, 377_087)] {
                assert!(got.abs_diff(want) * 100 <= want, "{name}: {got}, generator wrote {want}");
            }
        }
    }

    #[test]
    fn small_icons_hold_the_fan_alone_and_large_ones_the_whole_picture() {
        use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;
        unsafe {
            let master = embedded_master();
            for size in [16, 20, 24, 30, 32, 40, 48, 64, 96, 128] {
                let icon = make_icon(master, size);
                assert!(!icon.is_null(), "no {size} px icon");
                let (px, w, h) = icon_pixels(icon).expect("icon pixels");
                DestroyIcon(icon);
                assert_eq!((w, h), (size, size));
                let n = size as usize;
                // Never a tile: the corners are clear and the hub is solid at every size.
                for corner in [0, n - 1, (n - 1) * n, n * n - 1] {
                    assert_eq!(px[corner] >> 24, 0, "{size} px corner");
                }
                assert_eq!(px[n / 2 * n + n / 2] >> 24, 255, "{size} px hub");
                if size <= FAN_ONLY_UP_TO {
                    // The fan fills the frame: its solid part spans nearly the full width.
                    let solid = (0..n).filter(|&x| (0..n).any(|y| px[y * n + x] >> 24 >= 128)).count();
                    assert!(solid * 10 >= n * 8, "{size} px fan is only {solid} px wide");
                } else {
                    // The whole picture keeps its clear rim.
                    assert!(edge_alpha(&px, n) < 16, "{size} px picture touches the frame");
                }
            }
            DestroyIcon(master);
        }
    }

    #[test]
    fn text_key_tells_size_weight_and_wording_apart() {
        let a: Vec<u16> = "Lighting".encode_utf16().collect();
        let b: Vec<u16> = "Lightinh".encode_utf16().collect();
        assert_ne!(text_key(-18, 400, &a), text_key(-18, 400, &b));
        assert_ne!(text_key(-18, 400, &a), text_key(-19, 400, &a));
        assert_ne!(text_key(-18, 400, &a), text_key(-18, 700, &a));
        assert_eq!(text_key(-18, 400, &a), text_key(-18, 400, &a));
    }

    #[test]
    fn smoothed_text_fills_the_box_gdi_measures_and_has_soft_edges() {
        unsafe {
            let font = crate::ui::window::make_font(18);
            let mut lf: LOGFONTW = zeroed();
            GetObjectW(font as _, size_of::<LOGFONTW>() as i32, &mut lf as *mut _ as *mut _);
            let wide: Vec<u16> = "Lighting Mode".encode_utf16().collect();
            let mut cache = TextCache::default();
            let mask = render_mask(&mut cache, font, &lf, &wide);

            let dc = CreateCompatibleDC(null_mut());
            let old = SelectObject(dc, font as _);
            let mut size = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(dc, wide.as_ptr(), wide.len() as i32, &mut size);
            SelectObject(dc, old);
            DeleteDC(dc);

            assert_eq!(mask.advance, size.cx);
            assert_eq!(mask.cell_h, size.cy);
            // Ink stays within the measured box, give or take the padding.
            assert!(mask.ox >= -TEXT_PAD && mask.ox + mask.w <= size.cx + TEXT_PAD);
            assert!(mask.oy >= -TEXT_PAD && mask.oy + mask.h <= size.cy + TEXT_PAD);
            // Solid strokes and partly covered edge pixels are both present.
            assert!(mask.data.iter().any(|&v| v == 255));
            let soft = mask.data.iter().filter(|&&v| v > 0 && v < 255).count();
            assert!(soft > mask.data.len() / 20, "only {soft} soft pixels of {}", mask.data.len());

            for (_, big) in cache.big_fonts.drain() {
                DeleteObject(big.font as _);
            }
            DeleteObject(font as _);
        }
    }

    #[test]
    fn zones_put_letter_heights_on_whole_pixel_rows() {
        // Lowercase 9.25 px and capitals 12.75 px tall at real size.
        let zones = Zones {
            x_height: 37.0,
            cap_height: 51.0,
        };
        assert_eq!(zones.source_height(0.0), 0.0);
        assert_eq!(zones.source_height(9.0), 37.0);
        assert_eq!(zones.source_height(13.0), 51.0);
        // Below the baseline and above the capitals nothing is stretched.
        assert_eq!(zones.source_height(-3.0), -12.0);
        assert_eq!(zones.source_height(15.0), 51.0 + 8.0);
        // Rising all the way, so no row of the enlarged text is skipped or used twice.
        let mut last = f32::MIN;
        for i in -20..80 {
            let v = zones.source_height(i as f32 * 0.25);
            assert!(v > last, "not rising at {i}");
            last = v;
        }
        // A font that could not be measured is averaged straight down.
        assert_eq!(Zones::default().source_height(7.0), 28.0);
    }

    /// Leftmost and rightmost inked column of a canvas, if any.
    fn ink_span(px: &[u32], w: usize) -> Option<(usize, usize)> {
        let cols: Vec<usize> = px.iter().enumerate().filter(|(_, &p)| p & 0x00FF_FFFF != 0).map(|(i, _)| i % w).collect();
        Some((*cols.iter().min()?, *cols.iter().max()?))
    }

    #[test]
    fn text_is_placed_by_its_alignment_and_never_leaves_its_box() {
        unsafe {
            let font = crate::ui::window::make_font(18);
            let rect = RECT {
                left: 20,
                top: 4,
                right: 220,
                bottom: 36,
            };
            let single = DT_VCENTER | 0x20; // DT_SINGLELINE
            let draw = |words: &str, flags: u32| {
                let mut canvas = Dib::new(240, 40).expect("bitmap");
                text(canvas.dc, font, 0x00FF_FFFF, words, &rect, flags);
                let span = ink_span(canvas.pixels(), 240);
                canvas.free();
                span.expect("text drew nothing")
            };

            let (l, r) = draw("100%", single);
            assert!((20..=23).contains(&l), "left-aligned text starts at {l}");
            let width = r - l;
            let (l, r) = draw("100%", single | DT_RIGHT);
            assert!((216..=219).contains(&r), "right-aligned text ends at {r}");
            assert!((r - l).abs_diff(width) <= 1);
            let (l, r) = draw("100%", single | DT_CENTER);
            assert!(((l + r) / 2).abs_diff(120) <= 2, "centred text sits around {}", (l + r) / 2);

            // Too long for the box: cut off at the edge, or ended with dots when asked to.
            let long = "A header name that is far too long for the field it is shown in";
            let (l, r) = draw(long, single);
            assert!(l >= 20 && (212..=219).contains(&r), "clipped text spans {l}..{r}");
            let (l, r) = draw(long, single | DT_END_ELLIPSIS);
            assert!(l >= 20 && r <= 219 && r >= 190, "ellipsized text spans {l}..{r}");

            release_caches();
            DeleteObject(font as _);
        }
    }

    #[test]
    fn round_rect_draws_soft_corners_and_stays_inside_its_box() {
        unsafe {
            let Some(mut canvas) = Dib::new(120, 90) else {
                panic!("no bitmap");
            };
            let rect = RECT {
                left: 10,
                top: 10,
                right: 110,
                bottom: 80,
            };
            round_rect(canvas.dc, &rect, 20, Fill::Solid(0x00FF_FFFF, 255), Some((0x0000_00FF, 1)), 0);
            let px = canvas.pixels().to_vec();
            let at = |x: i32, y: i32| px[(y * 120 + x) as usize] & 0x00FF_FFFF;
            // Nothing outside the box, including the pixel just past each edge.
            for (x, y) in [(9, 40), (110, 40), (60, 9), (60, 80), (0, 0), (119, 89)] {
                assert_eq!(at(x, y), 0, "outside pixel ({x},{y}) was touched");
            }
            // The very corner pixel is outside the arc; the middle is filled; the edge is the ring.
            assert_eq!(at(10, 10), 0);
            assert_eq!(at(60, 45), 0x00FF_FFFF);
            assert_eq!(at(60, 10), 0x00FF_0000);
            assert_eq!(at(10, 45), 0x00FF_0000);
            assert_eq!(at(109, 45), 0x00FF_0000);
            assert_eq!(at(60, 79), 0x00FF_0000);
            // Along the arc there are pixels that are neither background, ring nor fill.
            let mut soft = 0;
            for y in 10..20 {
                for x in 10..20 {
                    let p = at(x, y);
                    if p != 0 && p != 0x00FF_FFFF && p != 0x00FF_0000 {
                        soft += 1;
                    }
                }
            }
            assert!(soft >= 6, "corner has only {soft} blended pixels");
            canvas.free();
        }
    }
}
