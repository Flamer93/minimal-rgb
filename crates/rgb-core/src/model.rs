use crate::color::{ChannelOrder, Rgb};
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Vendor {
    Asus,
    Msi,
    Gigabyte,
    AsRock,
    LampArray,
    Mock,
}

impl Vendor {
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Asus => "ASUS Aura USB",
            Self::Msi => "MSI Mystic Light USB",
            Self::Gigabyte => "Gigabyte RGB Fusion 2.0 USB",
            Self::AsRock => "ASRock Polychrome USB",
            Self::LampArray => "HID LampArray (Dynamic Lighting)",
            Self::Mock => "Mock Motherboard RGB",
        }
    }
}

impl fmt::Display for Vendor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderKind {
    Rgb12V,
    Argb5V,
    Onboard,
}

impl HeaderKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Rgb12V => "12V RGB",
            Self::Argb5V => "5V ARGB",
            Self::Onboard => "Onboard",
        }
    }
}

/// Lighting modes (hardware-offloaded MCU modes plus software-engine effects & WASAPI Music Sync).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HardwareMode {
    #[default]
    Static,
    Breathing,
    Wave,
    Sweep,
    MusicSync,
    /// Cross-fade through the mode's palette colours (whole strip one colour at a time).
    Cycle,
    /// Full-spectrum hue chase on ARGB rings (palette optional; spectrum is the point).
    Rainbow,
    /// Bright head with fading trail chasing around each fan / strip.
    Comet,
    Off,
}

impl HardwareMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Static => "static",
            Self::Breathing => "breathing",
            Self::Wave => "wave",
            Self::Sweep => "sweep",
            Self::MusicSync => "music_sync",
            Self::Cycle => "cycle",
            // Not "rainbow" — legacy configs used that alias for Wave.
            Self::Rainbow => "spectrum",
            Self::Comet => "comet",
            Self::Off => "off",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Static => "Static",
            Self::Breathing => "Breathing",
            Self::Wave => "Wave",
            Self::Sweep => "Sweep",
            Self::MusicSync => "Music Sync",
            Self::Cycle => "Cycle",
            Self::Rainbow => "Rainbow",
            Self::Comet => "Comet",
            Self::Off => "Off",
        }
    }

    /// Compact label for the Lighting mode-pill row under the colour wheel.
    pub const fn pill_label(self) -> &'static str {
        match self {
            Self::MusicSync => "Music",
            other => other.display_name(),
        }
    }

    /// Software-only effects with no dedicated MCU opcode — drivers treat them as Static colour.
    pub const fn is_software_defined(self) -> bool {
        matches!(self, Self::Cycle | Self::Rainbow | Self::Comet)
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "static" => Some(Self::Static),
            "breathing" | "pulse" => Some(Self::Breathing),
            // Keep legacy "rainbow" → Wave so old configs still load as Wave.
            "wave" | "rainbow" | "rainbow_wave" => Some(Self::Wave),
            "sweep" | "wipe" | "scan" => Some(Self::Sweep),
            "music_sync" | "musicsync" | "music" | "audio" => Some(Self::MusicSync),
            "cycle" | "color_cycle" | "colour_cycle" => Some(Self::Cycle),
            "spectrum" | "rainbow_spectrum" | "rainbow_cycle" => Some(Self::Rainbow),
            "comet" | "chase" | "meteor" => Some(Self::Comet),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderInfo {
    /// Stable driver-local header identifier (e.g. `d_led1`, `led_c1`, `argb1`).
    pub id: String,
    /// Human-readable label shown in the collapsible Headers drawer.
    pub name: String,
    pub kind: HeaderKind,
    /// Default LED count for 5V ARGB headers (`1` for 12V RGB / onboard).
    pub default_led_count: u16,
    /// Maximum LED count supported by this header.
    pub max_led_count: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderConfig {
    pub id: String,
    /// Optional user-defined display label for this header in the Headers tab.
    pub custom_name: Option<String>,
    pub enabled: bool,
    /// When `None`, header follows the unified global color.
    pub color_override: Option<Rgb>,
    /// Configured LED count for 5V ARGB headers.
    pub led_count: u16,
    /// Wire channel order for 12V RGB headers.
    pub channel_order: ChannelOrder,
}

impl HeaderConfig {
    pub fn for_header(info: &HeaderInfo) -> Self {
        Self {
            id: info.id.clone(),
            custom_name: None,
            enabled: true,
            color_override: None,
            led_count: info.default_led_count,
            channel_order: ChannelOrder::Rgb,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerInfo {
    pub vendor: Vendor,
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub device_path: String,
    pub headers: Vec<HeaderInfo>,
    pub supported_modes: Vec<HardwareMode>,
    pub supports_flash_save: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedController {
    pub info: ControllerInfo,
    pub usage_page: u16,
    pub usage: u16,
    pub feature_report_len: u16,
    pub output_report_len: u16,
    pub input_report_len: u16,
    pub product_string: String,
    pub manufacturer_string: String,
}

/// Complete lighting state sent to a controller in a single batched commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyRequest {
    pub power_on: bool,
    pub color: Rgb,
    /// `0..=100`
    pub brightness: u8,
    pub mode: HardwareMode,
    /// Whether to write to MCU non-volatile flash/EEPROM when supported.
    pub save_to_flash: bool,
    /// Optional per-header overrides keyed by `HeaderInfo::id`.
    pub headers: Vec<HeaderConfig>,
    /// Optional per-zone colors when explicitly splitting hardware zones.
    /// When empty, every zone uses `self.color`.
    pub zone_colors: Vec<Rgb>,
    /// Optional repeating per-LED ring pattern for each fan on 5V ARGB headers (`len == leds_per_fan`).
    /// When non-empty, every 5V ARGB header repeats this pattern across its configured `led_count`
    /// so multi-color effects combine and rotate on each individual fan instead of splitting headers.
    pub fan_led_colors: Vec<Rgb>,
    /// Optional spatially sampled per-header LED colors keyed by `HeaderInfo::id`.
    /// Takes precedence over `fan_led_colors` / `zone_colors` when present for a header.
    pub header_led_colors: Vec<(String, Vec<Rgb>)>,
    /// Optional spatially sampled GPU zone colors (overrides `zone_colors` on synced GPUs).
    pub gpu_zone_colors: Vec<Rgb>,
    /// When true, GPU drivers pre-scale RGB smoothly in software at full hardware headroom
    /// (used for custom-colored software animations and Music Sync).
    pub smooth_rgb_scaling: bool,
    /// When `Some`, GPU sync holds a steady first palette swatch: use this brightness and
    /// Static mode on the GPU while motherboard headers keep the animated/multi palette.
    /// Set whenever the active mode has 2+ colours.
    pub gpu_steady_brightness: Option<u8>,
}

impl ApplyRequest {
    /// Resolve the base unscaled color for a given hardware zone index.
    pub fn effective_zone_rgb(&self, zone_index: usize) -> Rgb {
        if self.zone_colors.is_empty() {
            self.color
        } else {
            self.zone_colors[zone_index % self.zone_colors.len()]
        }
    }

    /// Resolve the base unscaled color for a synced GPU zone index.
    pub fn effective_gpu_zone_rgb(&self, zone_index: usize) -> Rgb {
        if !self.gpu_zone_colors.is_empty() {
            self.gpu_zone_colors[zone_index % self.gpu_zone_colors.len()]
        } else {
            self.effective_zone_rgb(zone_index)
        }
    }

    /// Brightness (`0..=100`) used for GPU I2C writes.
    pub fn effective_gpu_brightness(&self) -> u8 {
        self.gpu_steady_brightness
            .unwrap_or(self.brightness)
            .min(100)
    }

    /// Multi-colour palettes lock the GPU to a steady first swatch (no cycle/breath/blend).
    pub fn gpu_holds_steady_first_color(&self) -> bool {
        self.gpu_steady_brightness.is_some()
    }

    /// Fill `gpu_zone_colors` with `color` and arm the steady-brightness lock.
    pub fn lock_gpu_to_steady_color(&mut self, color: Rgb, zone_count: usize, brightness: u8) {
        let n = zone_count.max(1);
        self.gpu_zone_colors = vec![color; n];
        self.gpu_steady_brightness = Some(brightness.min(100));
    }

    /// Returns `true` when 5V ARGB headers should be driven in per-LED direct mode
    /// (either via per-fan ring patterns or spatially mapped per-header strips).
    pub fn has_fan_led_pattern(&self) -> bool {
        self.power_on
            && self.mode != HardwareMode::Off
            && (self.fan_led_colors.len() > 1
                || self
                    .header_led_colors
                    .iter()
                    .any(|(_, leds)| leds.len() > 1))
    }

    /// Build the gamma-scaled per-LED color buffer for a 5V ARGB header using either its
    /// spatially sampled per-header strip or the repeating `fan_led_colors` ring pattern.
    /// Respects per-header enable and manual color overrides.
    pub fn effective_argb_strip(&self, header: &HeaderInfo) -> (bool, Vec<Rgb>) {
        let cfg = self.headers.iter().find(|h| h.id == header.id);
        let header_enabled = self.power_on && cfg.map(|c| c.enabled).unwrap_or(true);
        let led_count = cfg
            .map(|c| c.led_count.clamp(1, header.max_led_count.max(1)))
            .unwrap_or(header.default_led_count.max(1)) as usize;

        if !header_enabled || self.mode == HardwareMode::Off {
            return (false, vec![Rgb::BLACK; led_count]);
        }

        if let Some(override_col) = cfg.and_then(|c| c.color_override) {
            let scaled = override_col.scale_gamma(self.brightness);
            return (true, vec![scaled; led_count]);
        }

        if let Some((_, spatial_leds)) = self.header_led_colors.iter().find(|(id, _)| id == &header.id)
        {
            if !spatial_leds.is_empty() {
                let mut strip = Vec::with_capacity(led_count);
                if spatial_leds.len() == led_count {
                    for &c in spatial_leds {
                        strip.push(c.scale_gamma(self.brightness));
                    }
                } else if spatial_leds.len() == 1 {
                    let scaled = spatial_leds[0].scale_gamma(self.brightness);
                    strip.resize(led_count, scaled);
                } else {
                    let src_max = (spatial_leds.len() - 1) as f32;
                    let dst_max = (led_count.saturating_sub(1)).max(1) as f32;
                    for i in 0..led_count {
                        let idx = ((i as f32 / dst_max) * src_max).round() as usize;
                        strip.push(
                            spatial_leds[idx.min(spatial_leds.len() - 1)]
                                .scale_gamma(self.brightness),
                        );
                    }
                }
                return (true, strip);
            }
        }

        if self.fan_led_colors.is_empty() {
            let scaled = self.color.scale_gamma(self.brightness);
            return (true, vec![scaled; led_count]);
        }

        let pat_len = self.fan_led_colors.len();
        let mut strip = Vec::with_capacity(led_count);
        for i in 0..led_count {
            strip.push(self.fan_led_colors[i % pat_len].scale_gamma(self.brightness));
        }
        (true, strip)
    }

    /// Resolve the effective output RGB for a given header at `zone_index` after power,
    /// override, spatial mapping, gamma-2.2 brightness scaling, and 12V channel order remapping.
    pub fn effective_header_rgb_at(
        &self,
        header: &HeaderInfo,
        zone_index: usize,
    ) -> (bool, Rgb, u16, ChannelOrder) {
        let cfg = self.headers.iter().find(|h| h.id == header.id);
        let header_enabled = self.power_on && cfg.map(|c| c.enabled).unwrap_or(true);
        let spatial_color = self
            .header_led_colors
            .iter()
            .find(|(id, _)| id == &header.id)
            .and_then(|(_, leds)| leds.get(leds.len() / 2).copied());
        let base_color = cfg
            .and_then(|c| c.color_override)
            .or(spatial_color)
            .unwrap_or_else(|| self.effective_zone_rgb(zone_index));
        let led_count = cfg
            .map(|c| c.led_count.clamp(1, header.max_led_count.max(1)))
            .unwrap_or(header.default_led_count.max(1));
        let order = cfg.map(|c| c.channel_order).unwrap_or(ChannelOrder::Rgb);

        if !header_enabled || self.mode == HardwareMode::Off {
            (false, Rgb::BLACK, led_count, order)
        } else {
            let scaled = base_color.scale_gamma(self.brightness);
            (true, scaled, led_count, order)
        }
    }

    /// Resolve the effective output RGB for a given header using zone index 0.
    pub fn effective_header_rgb(&self, header: &HeaderInfo) -> (bool, Rgb, u16, ChannelOrder) {
        self.effective_header_rgb_at(header, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_header_rgb_applies_override_gamma_and_channel_order() {
        let argb = HeaderInfo {
            id: "d_led1".into(),
            name: "5V ARGB 1".into(),
            kind: HeaderKind::Argb5V,
            default_led_count: 60,
            max_led_count: 256,
        };
        let rgb12 = HeaderInfo {
            id: "led_c1".into(),
            name: "12V RGB 1".into(),
            kind: HeaderKind::Rgb12V,
            default_led_count: 1,
            max_led_count: 1,
        };
        let req = ApplyRequest {
            power_on: true,
            color: Rgb::WHITE,
            brightness: 50,
            mode: HardwareMode::Static,
            save_to_flash: true,
            headers: vec![
                HeaderConfig {
                    id: "d_led1".into(),
                    custom_name: None,
                    enabled: true,
                    color_override: Some(Rgb::new(255, 0, 0)),
                    led_count: 300, // clamped to 256
                    channel_order: ChannelOrder::Grb,
                },
                HeaderConfig {
                    id: "led_c1".into(),
                    custom_name: None,
                    enabled: false,
                    color_override: None,
                    led_count: 1,
                    channel_order: ChannelOrder::Brg,
                },
            ],
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            smooth_rgb_scaling: false,
            gpu_steady_brightness: None,
        };

        let (en1, col1, cnt1, ord1) = req.effective_header_rgb(&argb);
        assert!(en1);
        assert_eq!(col1, Rgb::new(55, 0, 0));
        assert_eq!(cnt1, 256);
        assert_eq!(ord1, ChannelOrder::Grb);

        let (en2, col2, cnt2, ord2) = req.effective_header_rgb(&rgb12);
        assert!(!en2);
        assert_eq!(col2, Rgb::BLACK);
        assert_eq!(cnt2, 1);
        assert_eq!(ord2, ChannelOrder::Brg);
    }
}
