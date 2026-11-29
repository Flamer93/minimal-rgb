use crate::color::{ChannelOrder, Rgb};
use crate::model::{ApplyRequest, HardwareMode, HeaderConfig};
use std::fs;
use std::path::{Path, PathBuf};

pub const CUSTOM_COLOR_SLOTS: usize = 8;

/// Persistent configuration stored at `%APPDATA%\MinimalRGB\config.toml`.
/// Hand-rolled lightweight TOML parser/serializer to avoid heavy dependency bloat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub power_on: bool,
    pub color: Rgb,
    pub brightness: u8,
    pub mode: HardwareMode,
    pub apply_at_startup: bool,
    pub run_in_background: bool,
    pub sync_gpu: bool,
    pub custom_colors: [Option<Rgb>; CUSTOM_COLOR_SLOTS],
    pub headers: Vec<HeaderConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            power_on: true,
            color: Rgb::new(255, 107, 0),
            brightness: 75,
            mode: HardwareMode::Static,
            apply_at_startup: false,
            run_in_background: true,
            sync_gpu: true,
            custom_colors: [None; CUSTOM_COLOR_SLOTS],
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

    pub fn to_apply_request(&self, save_to_flash: bool) -> ApplyRequest {
        ApplyRequest {
            power_on: self.power_on,
            color: self.color,
            brightness: self.brightness.min(100),
            mode: self.mode,
            save_to_flash,
            headers: self.headers.clone(),
        }
    }

    pub fn to_toml(&self) -> String {
        let mut out = String::with_capacity(640);
        out.push_str("# Minimal RGB configuration\n");
        out.push_str(&format!("power_on = {}\n", self.power_on));
        out.push_str(&format!("color = \"{}\"\n", self.color.to_hex()));
        out.push_str(&format!("brightness = {}\n", self.brightness.min(100)));
        out.push_str(&format!("mode = \"{}\"\n", self.mode.as_str()));
        out.push_str(&format!("apply_at_startup = {}\n", self.apply_at_startup));
        out.push_str(&format!("run_in_background = {}\n", self.run_in_background));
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

        for h in &self.headers {
            out.push_str("\n[[headers]]\n");
            out.push_str(&format!("id = \"{}\"\n", escape_str(&h.id)));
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
        let mut cfg = Self::default();
        let mut current_header: Option<HeaderConfig> = None;

        for raw_line in input.lines() {
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line == "[[headers]]" {
                if let Some(h) = current_header.take() {
                    if !h.id.is_empty() {
                        cfg.headers.push(h);
                    }
                }
                current_header = Some(HeaderConfig {
                    id: String::new(),
                    enabled: true,
                    color_override: None,
                    led_count: 60,
                    channel_order: ChannelOrder::Rgb,
                });
                continue;
            }
            if line.starts_with('[') {
                if let Some(h) = current_header.take() {
                    if !h.id.is_empty() {
                        cfg.headers.push(h);
                    }
                }
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = v.trim();

            if let Some(ref mut h) = current_header {
                match key {
                    "id" => h.id = unquote(val),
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
                }
            } else {
                match key {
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
                    "apply_at_startup" => {
                        if let Some(b) = parse_bool(val) {
                            cfg.apply_at_startup = b;
                        }
                    }
                    "run_in_background" => {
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
                }
            }
        }

        if let Some(h) = current_header {
            if !h.id.is_empty() {
                cfg.headers.push(h);
            }
        }

        cfg
    }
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
    fn toml_roundtrip_with_headers_and_custom_colors() {
        let mut custom = [None; CUSTOM_COLOR_SLOTS];
        custom[0] = Some(Rgb::new(0xFF, 0x00, 0x80));
        custom[3] = Some(Rgb::new(0x12, 0x34, 0x56));

        let cfg = AppConfig {
            power_on: true,
            color: Rgb::new(0x11, 0x22, 0x33),
            brightness: 64,
            mode: HardwareMode::DoubleFlash,
            apply_at_startup: true,
            run_in_background: false,
            sync_gpu: true,
            custom_colors: custom,
            headers: vec![
                HeaderConfig {
                    id: "d_led1".into(),
                    enabled: true,
                    color_override: Some(Rgb::new(255, 0, 128)),
                    led_count: 42,
                    channel_order: ChannelOrder::Rgb,
                },
                HeaderConfig {
                    id: "led_c1".into(),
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
            run_in_background = true
            sync_gpu = false
            [unknown_section]
            ignored = 123
            [[headers]]
            id = "argb1"
            led_count = 999
            channel_order = "brg"
        "#;
        let parsed = AppConfig::parse_toml(weird);
        assert!(!parsed.power_on);
        assert_eq!(parsed.brightness, 100);
        assert_eq!(parsed.mode, HardwareMode::Wave);
        assert!(parsed.run_in_background);
        assert!(!parsed.sync_gpu);
        assert_eq!(parsed.headers.len(), 1);
        assert_eq!(parsed.headers[0].led_count, 512);
        assert_eq!(parsed.headers[0].channel_order, ChannelOrder::Brg);
    }
}
