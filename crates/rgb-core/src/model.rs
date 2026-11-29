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

/// Lighting modes (hardware-offloaded MCU modes plus optional WASAPI Music Sync).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HardwareMode {
    #[default]
    Static,
    Breathing,
    Flash,
    DoubleFlash,
    ColorCycle,
    Wave,
    MusicSync,
    Off,
}

impl HardwareMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Static => "static",
            Self::Breathing => "breathing",
            Self::Flash => "flash",
            Self::DoubleFlash => "double_flash",
            Self::ColorCycle => "color_cycle",
            Self::Wave => "wave",
            Self::MusicSync => "music_sync",
            Self::Off => "off",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Static => "Static",
            Self::Breathing => "Breathing",
            Self::Flash => "Flash",
            Self::DoubleFlash => "Double Flash",
            Self::ColorCycle => "Color Cycle",
            Self::Wave => "Wave",
            Self::MusicSync => "Music Sync",
            Self::Off => "Off",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "static" => Some(Self::Static),
            "breathing" | "pulse" => Some(Self::Breathing),
            "flash" | "flashing" | "strobe" => Some(Self::Flash),
            "double_flash" | "doubleflash" | "dual_flash" | "dualflash" => Some(Self::DoubleFlash),
            "color_cycle" | "colorcycle" | "cycle" | "spectrum" => Some(Self::ColorCycle),
            "wave" | "rainbow" | "rainbow_wave" => Some(Self::Wave),
            "music_sync" | "musicsync" | "music" | "audio" => Some(Self::MusicSync),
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
    /// Optional per-zone colors for 2-color static splits and custom-colored waves.
    /// When empty, every zone uses `self.color`.
    pub zone_colors: Vec<Rgb>,
    /// When true, GPU drivers pre-scale RGB smoothly in software at full hardware headroom
    /// (used for custom-colored software animations and Music Sync).
    pub smooth_rgb_scaling: bool,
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

    /// Resolve the effective output RGB for a given header at `zone_index` after power,
    /// override, gamma-2.2 brightness scaling, and 12V channel order remapping.
    pub fn effective_header_rgb_at(
        &self,
        header: &HeaderInfo,
        zone_index: usize,
    ) -> (bool, Rgb, u16, ChannelOrder) {
        let cfg = self.headers.iter().find(|h| h.id == header.id);
        let header_enabled = self.power_on && cfg.map(|c| c.enabled).unwrap_or(true);
        let base_color = cfg
            .and_then(|c| c.color_override)
            .unwrap_or_else(|| self.effective_zone_rgb(zone_index));
        let led_count = cfg
            .map(|c| c.led_count.clamp(1, header.max_led_count.max(1)))
            .unwrap_or(header.default_led_count.max(1));
        let order = if header.kind == HeaderKind::Rgb12V {
            cfg.map(|c| c.channel_order).unwrap_or(ChannelOrder::Rgb)
        } else {
            ChannelOrder::Rgb
        };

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
    fn effective_header_rgb_applies_override_gamma_and_12v_order_only() {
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
                    channel_order: ChannelOrder::Grb, // ignored for 5V ARGB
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
            smooth_rgb_scaling: false,
        };

        let (en1, col1, cnt1, ord1) = req.effective_header_rgb(&argb);
        assert!(en1);
        assert_eq!(col1, Rgb::new(55, 0, 0));
        assert_eq!(cnt1, 256);
        assert_eq!(ord1, ChannelOrder::Rgb);

        let (en2, col2, cnt2, ord2) = req.effective_header_rgb(&rgb12);
        assert!(!en2);
        assert_eq!(col2, Rgb::BLACK);
        assert_eq!(cnt2, 1);
        assert_eq!(ord2, ChannelOrder::Brg);
    }
}
