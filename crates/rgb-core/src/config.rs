use crate::color::{ChannelOrder, Rgb};
use crate::model::{ApplyRequest, HardwareMode, HeaderConfig};
use std::fs;
use std::path::{Path, PathBuf};

pub const CUSTOM_COLOR_SLOTS: usize = 8;
pub const MAX_MODE_COLORS: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModePalette {
    pub mode: HardwareMode,
    pub colors: Vec<Rgb>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemePreference {
    pub const ALL: [Self; 3] = [Self::System, Self::Dark, Self::Light];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "system" | "auto" => Some(Self::System),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

/// Persistent configuration stored at `%APPDATA%\MinimalRGB\config.toml`.
/// Hand-rolled lightweight TOML parser/serializer to avoid heavy dependency bloat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub power_on: bool,
    pub color: Rgb,
    pub two_color_mode: bool,
    pub secondary_color: Rgb,
    pub brightness: u8,
    pub mode: HardwareMode,
    pub theme: ThemePreference,
    pub apply_at_startup: bool,
    pub run_in_background: bool,
    pub sync_gpu: bool,
    pub custom_colors: [Option<Rgb>; CUSTOM_COLOR_SLOTS],
    pub mode_palettes: Vec<ModePalette>,
    pub headers: Vec<HeaderConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            power_on: true,
            color: Rgb::new(255, 107, 0),
            two_color_mode: false,
            secondary_color: Rgb::new(0, 212, 255),
            brightness: 75,
            mode: HardwareMode::Static,
            theme: ThemePreference::System,
            apply_at_startup: false,
            run_in_background: true,
            sync_gpu: true,
            custom_colors: [None; CUSTOM_COLOR_SLOTS],
            mode_palettes: Vec::new(),
            headers: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn default_path() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            PathBuf::from(appdata).join("MinimalRGB").join("config.toml")
        } else {
            PathBuf::from("MinimalRGB.toml")
        }
    }

    pub fn load_or_default(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(content) => Self::parse_toml(&content),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(path, self.to_toml())
    }

    /// Return the exact list of colors used by `mode`.
    /// Uses the user's per-mode custom palette when configured, otherwise falls back cleanly
    /// to `[color, secondary_color]` (when 2-color mode is enabled or for multi-color animated modes)
    /// or `[color]`.
    pub fn colors_for_mode(&self, mode: HardwareMode) -> Vec<Rgb> {
        if let Some(p) = self.mode_palettes.iter().find(|p| p.mode == mode) {
            if !p.colors.is_empty() {
                return p.colors.clone();
            }
        }
        match mode {
            HardwareMode::ColorCycle | HardwareMode::Wave => {
                vec![self.color, self.secondary_color]
            }
            HardwareMode::Off => vec![Rgb::BLACK],
            _ => {
                if self.two_color_mode {
                    vec![self.color, self.secondary_color]
                } else {
                    vec![self.color]
                }
            }
        }
    }

    pub fn active_mode_colors(&self) -> Vec<Rgb> {
        self.colors_for_mode(self.mode)
    }

    pub fn has_custom_mode_colors(&self, mode: HardwareMode) -> bool {
        self.mode_palettes
            .iter()
            .any(|p| p.mode == mode && !p.colors.is_empty())
    }

    pub fn set_mode_colors(&mut self, mode: HardwareMode, mut colors: Vec<Rgb>) {
        colors.truncate(MAX_MODE_COLORS);
        if colors.is_empty() {
            self.clear_mode_colors(mode);
            return;
        }
        if let Some(existing) = self.mode_palettes.iter_mut().find(|p| p.mode == mode) {
            existing.colors = colors;
        } else {
            self.mode_palettes.push(ModePalette { mode, colors });
        }
    }

    pub fn clear_mode_colors(&mut self, mode: HardwareMode) {
        self.mode_palettes.retain(|p| p.mode != mode);
    }

    pub fn to_apply_request(&self, save_to_flash: bool) -> ApplyRequest {
        let mode_colors = self.colors_for_mode(self.mode);
        let primary = mode_colors.first().copied().unwrap_or(self.color);
        let zone_colors = if self.mode == HardwareMode::Static && mode_colors.len() > 1 {
            mode_colors
        } else {
            Vec::new()
        };
        ApplyRequest {
            power_on: self.power_on,
            color: primary,
            brightness: self.brightness.min(100),
            mode: self.mode,
            save_to_flash,
            headers: self.headers.clone(),
            zone_colors,
            smooth_rgb_scaling: false,
        }
    }

    pub fn to_toml(&self) -> String {
        let mut out = String::with_capacity(1024);
        out.push_str("# Minimal RGB configuration\n");
        out.push_str(&format!("power_on = {}\n", self.power_on));
        out.push_str(&format!("color = \"{}\"\n", self.color.to_hex()));
        out.push_str(&format!("two_color_mode = {}\n", self.two_color_mode));
        out.push_str(&format!(
            "secondary_color = \"{}\"\n",
            self.secondary_color.to_hex()
        ));
        out.push_str(&format!("brightness = {}\n", self.brightness.min(100)));
        out.push_str(&format!("mode = \"{}\"\n", self.mode.as_str()));
        out.push_str(&format!("theme = \"{}\"\n", self.theme.as_str()));
        out.push_str(&format!("apply_at_startup = {}\n", self.apply_at_startup));
        out.push_str(&format!("close_to_tray = {}\n", self.run_in_background));
        out.push_str(&format!("sync_gpu = {}\n", self.sync_gpu));

        let custom_items: Vec<String> = self
            .custom_colors
            .iter()
            .map(|slot| match slot {
                Some(c) => format!("\"{}\"", c.to_hex()),
                None => "\"\"".to_string(),
            })
            .collect();
        out.push_str(&format!("custom_colors = [{}]\n", custom_items.join(", ")));

        for p in &self.mode_palettes {
            if p.colors.is_empty() {
                continue;
            }
            let items: Vec<String> = p
                .colors
                .iter()
                .take(MAX_MODE_COLORS)
                .map(|c| format!("\"{}\"", c.to_hex()))
                .collect();
            out.push_str("\n[[mode_colors]]\n");
            out.push_str(&format!("mode = \"{}\"\n", p.mode.as_str()));
            out.push_str(&format!("colors = [{}]\n", items.join(", ")));
        }

        for h in &self.headers {
            out.push_str("\n[[headers]]\n");
            out.push_str(&format!("id = \"{}\"\n", escape_str(&h.id)));
            if let Some(ref name) = h.custom_name {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    out.push_str(&format!("name = \"{}\"\n", escape_str(trimmed)));
                }
            }
            out.push_str(&format!("enabled = {}\n", h.enabled));
            if let Some(c) = h.color_override {
                out.push_str(&format!("color = \"{}\"\n", c.to_hex()));
            }
            out.push_str(&format!("led_count = {}\n", h.led_count));
            out.push_str(&format!("channel_order = \"{}\"\n", h.channel_order.as_str()));
        }

        out
    }

    pub fn parse_toml(input: &str) -> Self {
        enum Section {
            Root,
            Header(HeaderConfig),
            ModePalette(Option<HardwareMode>, Vec<Rgb>),
            Unknown,
        }

        let flush_section = |sec: Section, cfg: &mut AppConfig| match sec {
            Section::Header(h) => {
                if !h.id.is_empty() {
                    cfg.headers.push(h);
                }
            }
            Section::ModePalette(Some(mode), colors) => {
                if !colors.is_empty() {
                    cfg.set_mode_colors(mode, colors);
                }
            }
            _ => {}
        };

        let mut cfg = Self::default();
        let mut section = Section::Root;

        for raw_line in input.lines() {
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line == "[[headers]]" {
                let prev = core::mem::replace(
                    &mut section,
                    Section::Header(HeaderConfig {
                        id: String::new(),
                        custom_name: None,
                        enabled: true,
                        color_override: None,
                        led_count: 60,
                        channel_order: ChannelOrder::Rgb,
                    }),
                );
                flush_section(prev, &mut cfg);
                continue;
            }
            if line == "[[mode_colors]]" {
                let prev = core::mem::replace(
                    &mut section,
                    Section::ModePalette(None, Vec::new()),
                );
                flush_section(prev, &mut cfg);
                continue;
            }
            if line.starts_with('[') {
                let prev = core::mem::replace(&mut section, Section::Unknown);
                flush_section(prev, &mut cfg);
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();

            match &mut section {
                Section::Header(h) => match key {
                    "id" => h.id = unquote(val),
                    "name" => {
                        let s = unquote(val);
                        let trimmed = s.trim();
                        h.custom_name = if trimmed.is_empty() {
                            None
                        } else {
                            Some(trimmed.to_string())
                        };
                    }
                    "enabled" => {
                        if let Some(b) = parse_bool(val) {
                            h.enabled = b;
                        }
                    }
                    "color" => {
                        let s = unquote(val);
                        h.color_override = Rgb::from_hex(&s);
                    }
                    "led_count" => {
                        if let Ok(n) = val.parse::<u16>() {
                            h.led_count = n.clamp(1, 512);
                        }
                    }
                    "channel_order" => {
                        if let Some(o) = ChannelOrder::parse(&unquote(val)) {
                            h.channel_order = o;
                        }
                    }
                    _ => {}
                },
                Section::ModePalette(mode_opt, colors) => match key {
                    "mode" => {
                        *mode_opt = HardwareMode::parse(&unquote(val));
                    }
                    "colors" => {
                        *colors = parse_rgb_vec(val, MAX_MODE_COLORS);
                    }
                    _ => {}
                },
                Section::Root => match key {
                    "power_on" => {
                        if let Some(b) = parse_bool(val) {
                            cfg.power_on = b;
                        }
                    }
                    "color" => {
                        if let Some(c) = Rgb::from_hex(&unquote(val)) {
                            cfg.color = c;
                        }
                    }
                    "two_color_mode" => {
                        if let Some(b) = parse_bool(val) {
                            cfg.two_color_mode = b;
                        }
                    }
                    "secondary_color" => {
                        if let Some(c) = Rgb::from_hex(&unquote(val)) {
                            cfg.secondary_color = c;
                        }
                    }
                    "brightness" => {
                        if let Ok(n) = val.parse::<u8>() {
                            cfg.brightness = n.min(100);
                        }
                    }
                    "mode" => {
                        if let Some(m) = HardwareMode::parse(&unquote(val)) {
                            cfg.mode = m;
                        }
                    }
                    "theme" => {
                        if let Some(t) = ThemePreference::parse(&unquote(val)) {
                            cfg.theme = t;
                        }
                    }
                    "apply_at_startup" => {
                        if let Some(b) = parse_bool(val) {
                            cfg.apply_at_startup = b;
                        }
                    }
                    "close_to_tray" | "run_in_background" => {
                        if let Some(b) = parse_bool(val) {
                            cfg.run_in_background = b;
                        }
                    }
                    "sync_gpu" => {
                        if let Some(b) = parse_bool(val) {
                            cfg.sync_gpu = b;
                        }
                    }
                    "custom_colors" => {
                        cfg.custom_colors = parse_custom_colors_array(val);
                    }
                    _ => {}
                },
                Section::Unknown => {}
            }
        }

        flush_section(section, &mut cfg);
        cfg
    }
}

fn parse_rgb_vec(val: &str, max_len: usize) -> Vec<Rgb> {
    let mut out = Vec::new();
    let trimmed = val.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return out;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    for part in inner.split(',') {
        if out.len() >= max_len {
            break;
        }
        let s = unquote(part);
        if let Some(c) = Rgb::from_hex(&s) {
            out.push(c);
        }
    }
    out
}

fn parse_custom_colors_array(val: &str) -> [Option<Rgb>; CUSTOM_COLOR_SLOTS] {
    let mut slots = [None; CUSTOM_COLOR_SLOTS];
    let trimmed = val.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return slots;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    for (idx, part) in inner.split(',').enumerate() {
        if idx >= CUSTOM_COLOR_SLOTS {
            break;
        }
        let s = unquote(part);
        if !s.is_empty() {
            slots[idx] = Rgb::from_hex(&s);
        }
    }
    slots
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn parse_bool(val: &str) -> Option<bool> {
    match val {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn unquote(val: &str) -> String {
    let trimmed = val.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        let inner = &trimmed[1..trimmed.len() - 1];
        inner.replace("\\\"", "\"").replace("\\\\", "\\")
    } else {
        trimmed.to_string()
    }
}

fn escape_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_roundtrip_with_headers_theme_and_custom_colors() {
        let mut custom = [None; CUSTOM_COLOR_SLOTS];
        custom[0] = Some(Rgb::new(0xFF, 0x00, 0x80));
        custom[3] = Some(Rgb::new(0x12, 0x34, 0x56));

        let cfg = AppConfig {
            power_on: true,
            color: Rgb::new(0x11, 0x22, 0x33),
            two_color_mode: true,
            secondary_color: Rgb::new(0x44, 0x55, 0x66),
            brightness: 64,
            mode: HardwareMode::MusicSync,
            theme: ThemePreference::Light,
            apply_at_startup: true,
            run_in_background: false,
            sync_gpu: true,
            custom_colors: custom,
            mode_palettes: vec![
                ModePalette {
                    mode: HardwareMode::Wave,
                    colors: vec![Rgb::new(255, 0, 80), Rgb::new(0, 212, 255), Rgb::new(160, 48, 255)],
                },
                ModePalette {
                    mode: HardwareMode::ColorCycle,
                    colors: vec![Rgb::new(255, 107, 0), Rgb::new(24, 216, 88)],
                },
            ],
            headers: vec![
                HeaderConfig {
                    id: "d_led1".into(),
                    custom_name: Some("Top Fans".into()),
                    enabled: true,
                    color_override: Some(Rgb::new(255, 0, 128)),
                    led_count: 42,
                    channel_order: ChannelOrder::Rgb,
                },
                HeaderConfig {
                    id: "led_c1".into(),
                    custom_name: None,
                    enabled: false,
                    color_override: None,
                    led_count: 1,
                    channel_order: ChannelOrder::Grb,
                },
            ],
        };

        let serialized = cfg.to_toml();
        let parsed = AppConfig::parse_toml(&serialized);
        assert_eq!(parsed, cfg);
    }

    #[test]
    fn hash_inside_quoted_hex_is_not_stripped_as_comment() {
        let toml = r##"
            color = "#00FFAA" # inline comment
            brightness = 80 # trailing comment
            custom_colors = ["#AA00FF", "", "#00CCFF"] # custom slots
        "##;
        let parsed = AppConfig::parse_toml(toml);
        assert_eq!(parsed.color, Rgb::new(0x00, 0xFF, 0xAA));
        assert_eq!(parsed.brightness, 80);
        assert_eq!(parsed.custom_colors[0], Some(Rgb::new(0xAA, 0x00, 0xFF)));
        assert_eq!(parsed.custom_colors[1], None);
        assert_eq!(parsed.custom_colors[2], Some(Rgb::new(0x00, 0xCC, 0xFF)));
    }

    #[test]
    fn config_clamps_out_of_range_and_handles_empty_input() {
        let empty = AppConfig::parse_toml("");
        assert_eq!(empty, AppConfig::default());

        let weird = r#"
            power_on = false
            brightness = 250
            mode = "wave"
            theme = "dark"
            run_in_background = true
            sync_gpu = false
            [unknown_section]
            ignored = 123
            [[headers]]
            id = "argb1"
            name = "AIO Pump"
            led_count = 999
            channel_order = "brg"
        "#;
        let parsed = AppConfig::parse_toml(weird);
        assert!(!parsed.power_on);
        assert_eq!(parsed.brightness, 100);
        assert_eq!(parsed.mode, HardwareMode::Wave);
        assert_eq!(parsed.theme, ThemePreference::Dark);
        assert!(parsed.run_in_background);
        assert!(!parsed.sync_gpu);
        assert_eq!(parsed.headers.len(), 1);
        assert_eq!(parsed.headers[0].custom_name.as_deref(), Some("AIO Pump"));
        assert_eq!(parsed.headers[0].led_count, 512);
        assert_eq!(parsed.headers[0].channel_order, ChannelOrder::Brg);
    }
}
