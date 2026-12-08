use core::fmt;

/// 24-bit RGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
    };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parse `#RRGGBB` or `RRGGBB` (case-insensitive, optional leading/trailing whitespace).
    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.trim();
        let hex = s.strip_prefix('#').unwrap_or(s);
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    /// Format as uppercase `#RRGGBB`.
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Push the colour away from mid-grey and mildly boost saturation (`0..=100`).
    /// `0` is a no-op (identity); `100` is maximum punch. Does not change overall
    /// brightness — pair with [`Self::scale_gamma`] for that.
    pub fn apply_contrast(self, contrast_pct: u8) -> Self {
        let pct = contrast_pct.min(100);
        if pct == 0 {
            return self;
        }
        // Mid-grey expansion: 0% → 1.0×, 100% → 2.0× around 128.
        let expand = 1.0 + f32::from(pct) / 100.0;
        let channel = |c: u8| -> u8 {
            ((128.0 + (f32::from(c) - 128.0) * expand).round()).clamp(0.0, 255.0) as u8
        };
        let punched = Self {
            r: channel(self.r),
            g: channel(self.g),
            b: channel(self.b),
        };
        // Saturation punch on top (up to +50% at full contrast).
        let mut hsv = punched.to_hsv();
        let sat_boost = 1.0 + f32::from(pct) / 200.0;
        hsv.s = (hsv.s * sat_boost).clamp(0.0, 1.0);
        hsv.to_rgb()
    }

    /// Apply perceptual brightness scaling (`0..=100`) using gamma 2.2 so low
    /// brightness levels look visually smooth on LEDs instead of washed out.
    ///
    /// When rounding would collapse a multi-channel colour to a single-channel
    /// remnant (e.g. warm peach at 6% → `(1,0,0)` red), returns black instead —
    /// never a false tint on dim floors / troughs / comet background.
    pub fn scale_gamma(self, brightness_pct: u8) -> Self {
        let pct = brightness_pct.min(100);
        if pct == 0 {
            return Self::BLACK;
        }
        if pct == 100 {
            return self;
        }
        let factor = (f64::from(pct) / 100.0).powf(2.2);
        self.scale_channels(factor)
    }

    /// Linear `0.0..=1.0` channel scale with the same single-channel-remnant guard
    /// as [`Self::scale_gamma`] (used by Wave/Sweep spatial troughs).
    pub fn scale_linear(self, factor: f32) -> Self {
        let f = f64::from(factor.clamp(0.0, 1.0));
        if f <= 0.0 {
            return Self::BLACK;
        }
        if f >= 1.0 {
            return self;
        }
        self.scale_channels(f)
    }

    fn scale_channels(self, factor: f64) -> Self {
        let out = Self {
            r: scale_channel(self.r, factor),
            g: scale_channel(self.g, factor),
            b: scale_channel(self.b, factor),
        };
        let src_n = u8::from(self.r > 0) + u8::from(self.g > 0) + u8::from(self.b > 0);
        let out_n = u8::from(out.r > 0) + u8::from(out.g > 0) + u8::from(out.b > 0);
        if src_n >= 2 && out_n == 1 {
            Self::BLACK
        } else {
            out
        }
    }

    /// Reorder channels for 12V analog RGB headers with swapped wire pinouts.
    pub const fn reorder(self, order: ChannelOrder) -> (u8, u8, u8) {
        match order {
            ChannelOrder::Rgb => (self.r, self.g, self.b),
            ChannelOrder::Grb => (self.g, self.r, self.b),
            ChannelOrder::Brg => (self.b, self.r, self.g),
            ChannelOrder::Bgr => (self.b, self.g, self.r),
            ChannelOrder::Rbg => (self.r, self.b, self.g),
            ChannelOrder::Gbr => (self.g, self.b, self.r),
        }
    }

    /// Convert to HSV (hue `0.0..360.0`, sat `0.0..=1.0`, val `0.0..=1.0`).
    pub fn to_hsv(self) -> Hsv {
        let r = f32::from(self.r) / 255.0;
        let g = f32::from(self.g) / 255.0;
        let b = f32::from(self.b) / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let h = if delta <= 1e-6 {
            0.0
        } else if (max - r).abs() <= 1e-6 {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if (max - g).abs() <= 1e-6 {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };

        let s = if max <= 1e-6 { 0.0 } else { delta / max };
        Hsv { h, s, v: max }
    }

    /// Pack into Win32 `COLORREF` (`0x00BBGGRR`).
    pub const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    /// Unpack a Win32 `COLORREF` (`0x00BBGGRR`) into `Rgb`.
    pub const fn from_colorref(cr: u32) -> Self {
        Self {
            r: (cr & 0xFF) as u8,
            g: ((cr >> 8) & 0xFF) as u8,
            b: ((cr >> 16) & 0xFF) as u8,
        }
    }

    /// Linearly interpolate between `self` (`t = 0.0`) and `other` (`t = 1.0`).
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| -> u8 {
            (f32::from(a) + (f32::from(b) - f32::from(a)) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
        }
    }

    /// Smoothly sample a cyclic palette of user-chosen colors at normalized `phase` in `[0.0, 1.0)`.
    /// Always stays strictly within the provided palette (never introduces random colors).
    pub fn sample_palette(colors: &[Self], phase: f32) -> Self {
        match colors.len() {
            0 => Self::WHITE,
            1 => colors[0],
            n => {
                let p = phase.rem_euclid(1.0) * n as f32;
                let idx = (p.floor() as usize) % n;
                let next = (idx + 1) % n;
                let frac = p - p.floor();
                colors[idx].lerp(colors[next], frac)
            }
        }
    }

    /// Sample a cyclic palette with smoothstep easing so each chosen color stays rich and distinct
    /// across its arc on a fan ring while still gliding seamlessly during rotation.
    pub fn sample_palette_fan(colors: &[Self], phase: f32) -> Self {
        match colors.len() {
            0 => Self::WHITE,
            1 => colors[0],
            n => {
                let p = phase.rem_euclid(1.0) * n as f32;
                let idx = (p.floor() as usize) % n;
                let next = (idx + 1) % n;
                let frac = (p - p.floor()).clamp(0.0, 1.0);
                let eased = frac * frac * (3.0 - 2.0 * frac);
                colors[idx].lerp(colors[next], eased)
            }
        }
    }
}

fn scale_channel(val: u8, factor: f64) -> u8 {
    if val == 0 {
        return 0;
    }
    let scaled = (f64::from(val) * factor).round();
    scaled.clamp(0.0, 255.0) as u8
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

/// HSV colour representation for the circular hue/saturation wheel and value strip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hsv {
    /// Hue in degrees `[0.0, 360.0)`.
    pub h: f32,
    /// Saturation `[0.0, 1.0]`.
    pub s: f32,
    /// Value `[0.0, 1.0]`.
    pub v: f32,
}

impl Hsv {
    pub fn new(h: f32, s: f32, v: f32) -> Self {
        Self {
            h: h.rem_euclid(360.0),
            s: s.clamp(0.0, 1.0),
            v: v.clamp(0.0, 1.0),
        }
    }

    pub fn to_rgb(self) -> Rgb {
        let h = self.h.rem_euclid(360.0);
        let s = self.s.clamp(0.0, 1.0);
        let v = self.v.clamp(0.0, 1.0);

        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;

        let (r1, g1, b1) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };

        Rgb {
            r: ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            g: ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
            b: ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        }
    }
}

/// Wire channel order for 12V analog RGB headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChannelOrder {
    #[default]
    Rgb,
    Grb,
    Brg,
    Bgr,
    Rbg,
    Gbr,
}

impl ChannelOrder {
    pub const ALL: [Self; 6] = [
        Self::Rgb,
        Self::Grb,
        Self::Brg,
        Self::Bgr,
        Self::Rbg,
        Self::Gbr,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rgb => "RGB",
            Self::Grb => "GRB",
            Self::Brg => "BRG",
            Self::Bgr => "BGR",
            Self::Rbg => "RBG",
            Self::Gbr => "GBR",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "RGB" => Some(Self::Rgb),
            "GRB" => Some(Self::Grb),
            "BRG" => Some(Self::Brg),
            "BGR" => Some(Self::Bgr),
            "RBG" => Some(Self::Rbg),
            "GBR" => Some(Self::Gbr),
            _ => None,
        }
    }
}

/// Quick-access swatches on the Lighting Presets row (Warm / Neutral / Cool whites + accents).
pub const PRESET_SWATCH_COUNT: usize = 9;
pub const PRESET_SWATCHES: [(&str, Rgb); PRESET_SWATCH_COUNT] = [
    ("Warm White", Rgb::new(255, 214, 153)),
    ("Neutral White", Rgb::new(255, 248, 240)),
    ("Cool White", Rgb::new(200, 220, 255)),
    ("Red", Rgb::new(255, 32, 32)),
    ("Amber", Rgb::new(255, 107, 0)),
    ("Cyan", Rgb::new(0, 212, 255)),
    ("Blue", Rgb::new(32, 96, 255)),
    ("Purple", Rgb::new(160, 48, 255)),
    ("Green", Rgb::new(24, 216, 88)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip_and_validation() {
        assert_eq!(Rgb::from_hex("#FF6B00"), Some(Rgb::new(255, 107, 0)));
        assert_eq!(Rgb::from_hex("00d4ff"), Some(Rgb::new(0, 212, 255)));
        assert_eq!(Rgb::from_hex("  #12ab34  "), Some(Rgb::new(0x12, 0xAB, 0x34)));
        assert_eq!(Rgb::new(255, 107, 0).to_hex(), "#FF6B00");

        assert_eq!(Rgb::from_hex(""), None);
        assert_eq!(Rgb::from_hex("#FFF"), None);
        assert_eq!(Rgb::from_hex("#GGGGGG"), None);
        assert_eq!(Rgb::from_hex("#1234567"), None);
    }

    #[test]
    fn contrast_expands_from_mid_grey_and_is_identity_at_zero() {
        let muted = Rgb::new(160, 140, 120);
        assert_eq!(muted.apply_contrast(0), muted);
        let hard = muted.apply_contrast(100);
        // Farther from mid-grey on each channel that wasn't already mid.
        assert!((hard.r as i16 - 128).abs() >= (muted.r as i16 - 128).abs());
        assert!(hard.to_hsv().s + 1e-4 >= muted.to_hsv().s);
        // Pure mid-grey stays mid-grey under expansion (sat punch still no-ops on grey).
        assert_eq!(Rgb::new(128, 128, 128).apply_contrast(100), Rgb::new(128, 128, 128));
    }

    #[test]
    fn gamma_brightness_scaling() {
        let white = Rgb::WHITE;
        assert_eq!(white.scale_gamma(0), Rgb::BLACK);
        assert_eq!(white.scale_gamma(100), Rgb::WHITE);
        // Gamma 2.2 at 50%: 0.5^2.2 ~= 0.2176 -> ~55 (significantly darker than linear 128)
        let half = white.scale_gamma(50);
        assert_eq!(half.r, 55);
        assert_eq!(half.g, 55);
        assert_eq!(half.b, 55);
        // Gamma 2.2 at 20%: 0.2^2.2 ~= 0.029 -> ~7
        let dim = white.scale_gamma(20);
        assert!(dim.r > 0 && dim.r <= 10);
        // Zero channels stay zero
        let pure_red = Rgb::new(255, 0, 0).scale_gamma(50);
        assert_eq!(pure_red, Rgb::new(55, 0, 0));
    }

    #[test]
    fn low_gamma_never_leaves_a_single_channel_remnant() {
        let peach = Rgb::new(0xFF, 0xD1, 0x8D);
        let orange = Rgb::new(0xFF, 0x6B, 0x00);
        let cool = Rgb::new(0xC8, 0xDC, 0xFF);
        let blue = Rgb::new(0, 80, 255);
        for pct in [1u8, 2, 4, 6, 8, 10] {
            for c in [peach, orange, cool, blue] {
                let out = c.scale_gamma(pct);
                let src_n = u8::from(c.r > 0) + u8::from(c.g > 0) + u8::from(c.b > 0);
                let out_n = u8::from(out.r > 0) + u8::from(out.g > 0) + u8::from(out.b > 0);
                assert!(
                    !(src_n >= 2 && out_n == 1),
                    "{c} @{pct}% collapsed to {out}"
                );
            }
        }
        // Pure single-channel colours may still dim to a single channel.
        assert_eq!(Rgb::new(255, 0, 0).scale_gamma(6), Rgb::new(1, 0, 0));
        // Peach / orange at the old Comet / Breathing floor become true off.
        assert_eq!(peach.scale_gamma(6), Rgb::BLACK);
        assert_eq!(orange.scale_gamma(6), Rgb::BLACK);
        assert_eq!(orange.scale_gamma(8), Rgb::BLACK);
    }

    #[test]
    fn channel_reordering() {
        let c = Rgb::new(10, 20, 30);
        assert_eq!(c.reorder(ChannelOrder::Rgb), (10, 20, 30));
        assert_eq!(c.reorder(ChannelOrder::Grb), (20, 10, 30));
        assert_eq!(c.reorder(ChannelOrder::Brg), (30, 10, 20));
        assert_eq!(c.reorder(ChannelOrder::Bgr), (30, 20, 10));
        assert_eq!(c.reorder(ChannelOrder::Rbg), (10, 30, 20));
        assert_eq!(c.reorder(ChannelOrder::Gbr), (20, 30, 10));
    }

    #[test]
    fn hsv_rgb_roundtrip() {
        for &(_, rgb) in &PRESET_SWATCHES {
            let back = rgb.to_hsv().to_rgb();
            assert!((i16::from(rgb.r) - i16::from(back.r)).abs() <= 1);
            assert!((i16::from(rgb.g) - i16::from(back.g)).abs() <= 1);
            assert!((i16::from(rgb.b) - i16::from(back.b)).abs() <= 1);
        }
    }

    #[test]
    fn colorref_uses_win32_bbggrr_order_and_roundtrips() {
        let c = Rgb::new(0x18, 0xD8, 0x58);
        assert_eq!(c.to_colorref(), 0x0058_D818);
        assert_eq!(Rgb::from_colorref(c.to_colorref()), c);

        let peach = Rgb::new(0xFF, 0xD6, 0x99);
        assert_eq!(peach.to_colorref(), 0x0099_D6FF);
        assert_eq!(Rgb::from_colorref(0x0099_D6FF), peach);

        let red = Rgb::new(0xFF, 0x00, 0x00);
        assert_eq!(red.to_colorref(), 0x0000_00FF);
        let blue = Rgb::new(0x00, 0x00, 0xFF);
        assert_eq!(blue.to_colorref(), 0x00FF_0000);
    }
}
