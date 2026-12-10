use crate::color::{ChannelOrder, Rgb, PRESET_SWATCH_COUNT};
use crate::effects::build_rotating_fan_ring;
use crate::layout::{LayoutConfig, LayoutItem, LayoutItemKind, SweepDirection};
use crate::model::{ApplyRequest, HardwareMode, HeaderConfig};
use std::fs;
use std::path::{Path, PathBuf};

pub const CUSTOM_COLOR_SLOTS: usize = 8;
/// Maximum active colors per lighting-mode palette (hard limit, enforced in logic).
pub const MAX_MODE_COLORS: usize = 5;
pub const DEFAULT_LEDS_PER_FAN: u16 = 12;
pub const MIN_LEDS_PER_FAN: u16 = 2;
pub const MAX_LEDS_PER_FAN: u16 = 64;
pub const DEFAULT_MUSIC_GAIN: u16 = 100;
pub const MIN_MUSIC_GAIN: u16 = 25;
pub const MAX_MUSIC_GAIN: u16 = 500;
/// Per-mode animation speed percentage. `100` matches the v0.9.39 periods.
pub const DEFAULT_MODE_SPEED: u16 = 100;
pub const MIN_MODE_SPEED: u16 = 25;
pub const MAX_MODE_SPEED: u16 = 250;
/// Fixed Sky Blue UI accent color.
pub const DEFAULT_ACCENT_COLOR: Rgb = Rgb::new(96, 165, 250);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModePalette {
    pub mode: HardwareMode,
    pub colors: Vec<Rgb>,
    /// Per-colour contrast punch (`0..=100`), parallel to `colors`.
    pub contrasts: Vec<u8>,
    /// Per-colour brightness (`0..=100`), parallel to `colors`.
    /// Empty in older configs means "fill from root `brightness`".
    pub brightnesses: Vec<u8>,
    /// Per-colour animation rate (`25..=250`), parallel to `colors`.
    /// Empty in older configs means "fill from `speed`".
    pub speeds: Vec<u16>,
    /// Live / legacy animation rate percentage (`25..=250`). `100` is the original speed.
    /// Kept in sync with the active colour slot's entry in `speeds`.
    pub speed: u16,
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
#[derive(Debug, Clone, PartialEq)]
pub struct AppConfig {
    pub power_on: bool,
    pub color: Rgb,
    pub two_color_mode: bool,
    pub secondary_color: Rgb,
    pub brightness: u8,
    /// Number of addressable LEDs per individual fan ring (used to combine & rotate multi-color palettes on each fan).
    pub leds_per_fan: u16,
    /// Music Sync amplifier gain as a percentage (`25..=500`, where `100` = 1.0x).
    pub music_gain: u16,
    pub mode: HardwareMode,
    pub theme: ThemePreference,
    pub apply_at_startup: bool,
    pub run_in_background: bool,
    pub sync_gpu: bool,
    pub custom_colors: [Option<Rgb>; CUSTOM_COLOR_SLOTS],
    /// Per custom-slot brightness (`0..=100`), parallel to `custom_colors`.
    pub custom_brightnesses: [u8; CUSTOM_COLOR_SLOTS],
    /// Per custom-slot contrast (`0..=100`), parallel to `custom_colors`.
    pub custom_contrasts: [u8; CUSTOM_COLOR_SLOTS],
    /// Per preset-swatch brightness (`0..=100`).
    pub preset_brightnesses: [u8; PRESET_SWATCH_COUNT],
    /// Per preset-swatch contrast (`0..=100`).
    pub preset_contrasts: [u8; PRESET_SWATCH_COUNT],
    pub mode_palettes: Vec<ModePalette>,
    pub headers: Vec<HeaderConfig>,
    pub layout: LayoutConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        let brightness = 75;
        Self {
            power_on: true,
            color: Rgb::new(255, 107, 0),
            two_color_mode: false,
            secondary_color: Rgb::new(0, 212, 255),
            brightness,
            leds_per_fan: DEFAULT_LEDS_PER_FAN,
            music_gain: DEFAULT_MUSIC_GAIN,
            mode: HardwareMode::Static,
            theme: ThemePreference::System,
            apply_at_startup: false,
            run_in_background: true,
            sync_gpu: true,
            custom_colors: [None; CUSTOM_COLOR_SLOTS],
            custom_brightnesses: [brightness; CUSTOM_COLOR_SLOTS],
            custom_contrasts: [0; CUSTOM_COLOR_SLOTS],
            preset_brightnesses: [brightness; PRESET_SWATCH_COUNT],
            preset_contrasts: [0; PRESET_SWATCH_COUNT],
            mode_palettes: Vec::new(),
            headers: Vec::new(),
            layout: LayoutConfig::default(),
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
        if mode == HardwareMode::Off {
            return vec![Rgb::BLACK];
        }
        if let Some(p) = self.mode_palettes.iter().find(|p| p.mode == mode) {
            if !p.colors.is_empty() {
                if self.two_color_mode && p.colors.len() == 1 {
                    return vec![p.colors[0], self.secondary_color];
                }
                return p.colors.clone();
            }
        }
        match mode {
            HardwareMode::Wave | HardwareMode::Sweep => {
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

    /// Return the displayed & effective color for `Color 1` (`slot == 0`) or `Color 2` (`slot == 1`)
    /// in the currently active mode, always matching `active_mode_colors()` and hardware output.
    pub fn active_slot_color(&self, slot: usize) -> Rgb {
        let pal = self.active_mode_colors();
        match slot {
            0 => pal.first().copied().unwrap_or(self.color),
            1 => pal.get(1).copied().unwrap_or(self.secondary_color),
            _ => pal.get(slot).copied().unwrap_or(self.color),
        }
    }

    /// Update the colour at `slot` in the active mode's palette (0-based, up to
    /// `MAX_MODE_COLORS - 1`). Slots 0 and 1 also mirror onto `color` / `secondary_color`.
    /// Per-colour contrasts for `mode`, padded to match `colors_for_mode(mode)`.
    pub fn contrasts_for_mode(&self, mode: HardwareMode) -> Vec<u8> {
        let n = self.colors_for_mode(mode).len();
        let mut out = self
            .mode_palettes
            .iter()
            .find(|p| p.mode == mode)
            .map(|p| p.contrasts.clone())
            .unwrap_or_default();
        sync_contrast_len(&mut out, n);
        out
    }

    pub fn active_slot_contrast(&self, slot: usize) -> u8 {
        self.contrasts_for_mode(self.mode)
            .get(slot)
            .copied()
            .unwrap_or(0)
    }

    /// Set contrast for one swatch in the active mode (creates a mode palette if needed).
    pub fn set_active_slot_contrast(&mut self, slot: usize, value: u8) {
        let value = value.min(100);
        let mut colors = self.colors_for_mode(self.mode);
        if colors.is_empty() {
            colors.push(self.color);
        }
        if slot >= colors.len() || slot >= MAX_MODE_COLORS {
            return;
        }
        let mut contrasts = self.contrasts_for_mode(self.mode);
        sync_contrast_len(&mut contrasts, colors.len());
        contrasts[slot] = value;
        let mut brightnesses = self.brightnesses_for_mode(self.mode);
        sync_brightness_len(&mut brightnesses, colors.len(), self.brightness.min(100));
        if let Some(existing) = self.mode_palettes.iter_mut().find(|p| p.mode == self.mode) {
            existing.colors = colors;
            existing.contrasts = contrasts;
            existing.brightnesses = brightnesses;
        } else {
            let n = colors.len();
            self.mode_palettes.push(ModePalette {
                mode: self.mode,
                colors,
                contrasts,
                brightnesses,
                speeds: vec![DEFAULT_MODE_SPEED; n],
                speed: DEFAULT_MODE_SPEED,
            });
        }
    }

    /// Per-colour brightnesses for `mode`, padded to match `colors_for_mode(mode)`.
    /// Missing slots inherit the live root `brightness`.
    pub fn brightnesses_for_mode(&self, mode: HardwareMode) -> Vec<u8> {
        let n = self.colors_for_mode(mode).len();
        let fill = self.brightness.min(100);
        let mut out = self
            .mode_palettes
            .iter()
            .find(|p| p.mode == mode)
            .map(|p| p.brightnesses.clone())
            .unwrap_or_default();
        sync_brightness_len(&mut out, n, fill);
        out
    }

    pub fn active_slot_brightness(&self, slot: usize) -> u8 {
        self.brightnesses_for_mode(self.mode)
            .get(slot)
            .copied()
            .unwrap_or_else(|| self.brightness.min(100))
    }

    /// Set brightness for one swatch in the active mode and mirror onto live `brightness`.
    pub fn set_active_slot_brightness(&mut self, slot: usize, value: u8) {
        let value = value.min(100);
        let mut colors = self.colors_for_mode(self.mode);
        if colors.is_empty() {
            colors.push(self.color);
        }
        if slot >= colors.len() || slot >= MAX_MODE_COLORS {
            return;
        }
        let mut contrasts = self.contrasts_for_mode(self.mode);
        sync_contrast_len(&mut contrasts, colors.len());
        let mut brightnesses = self.brightnesses_for_mode(self.mode);
        sync_brightness_len(&mut brightnesses, colors.len(), self.brightness.min(100));
        brightnesses[slot] = value;
        self.brightness = value;
        if let Some(existing) = self.mode_palettes.iter_mut().find(|p| p.mode == self.mode) {
            existing.colors = colors;
            existing.contrasts = contrasts;
            existing.brightnesses = brightnesses;
        } else {
            let n = colors.len();
            self.mode_palettes.push(ModePalette {
                mode: self.mode,
                colors,
                contrasts,
                brightnesses,
                speeds: vec![DEFAULT_MODE_SPEED; n],
                speed: DEFAULT_MODE_SPEED,
            });
        }
    }

    /// Point live `brightness` at the remembered value for `slot` (no palette rewrite).
    pub fn adopt_slot_brightness(&mut self, slot: usize) {
        self.brightness = self.active_slot_brightness(slot);
    }

    pub fn custom_slot_brightness(&self, slot: usize) -> u8 {
        self.custom_brightnesses
            .get(slot)
            .copied()
            .unwrap_or_else(|| self.brightness.min(100))
            .min(100)
    }

    pub fn custom_slot_contrast(&self, slot: usize) -> u8 {
        self.custom_contrasts.get(slot).copied().unwrap_or(0).min(100)
    }

    pub fn set_custom_slot_brightness(&mut self, slot: usize, value: u8) {
        if slot < CUSTOM_COLOR_SLOTS {
            self.custom_brightnesses[slot] = value.min(100);
        }
    }

    pub fn set_custom_slot_contrast(&mut self, slot: usize, value: u8) {
        if slot < CUSTOM_COLOR_SLOTS {
            self.custom_contrasts[slot] = value.min(100);
        }
    }

    pub fn preset_slot_brightness(&self, slot: usize) -> u8 {
        self.preset_brightnesses
            .get(slot)
            .copied()
            .unwrap_or_else(|| self.brightness.min(100))
            .min(100)
    }

    pub fn preset_slot_contrast(&self, slot: usize) -> u8 {
        self.preset_contrasts.get(slot).copied().unwrap_or(0).min(100)
    }

    pub fn set_preset_slot_brightness(&mut self, slot: usize, value: u8) {
        if slot < PRESET_SWATCH_COUNT {
            self.preset_brightnesses[slot] = value.min(100);
        }
    }

    pub fn set_preset_slot_contrast(&mut self, slot: usize, value: u8) {
        if slot < PRESET_SWATCH_COUNT {
            self.preset_contrasts[slot] = value.min(100);
        }
    }
    pub fn set_active_slot_color(&mut self, slot: usize, color: Rgb) {
        if slot == 0 {
            self.color = color;
        } else if slot == 1 {
            self.secondary_color = color;
        }

        let mut pal = self.colors_for_mode(self.mode);
        if slot >= pal.len() || slot >= MAX_MODE_COLORS {
            return;
        }
        pal[slot] = color;

        // Keep an explicit palette whenever one already exists, or when more than the simple
        // primary/secondary pair is in play (slot 2+ or a 3+ colour list).
        if self.has_custom_mode_colors(self.mode) || pal.len() > 2 || slot > 1 {
            self.set_mode_colors(self.mode, pal);
        }
    }

    /// Toggle 2-color mode while keeping any custom palette on the active mode consistent.
    pub fn set_two_color_mode(&mut self, enabled: bool) {
        self.two_color_mode = enabled;
        if let Some(existing) = self.mode_palettes.iter().find(|p| p.mode == self.mode) {
            let mut pal = existing.colors.clone();
            if enabled {
                if pal.len() == 1 {
                    pal.push(self.secondary_color);
                    self.set_mode_colors(self.mode, pal);
                }
            } else if pal.len() == 2
                && !matches!(self.mode, HardwareMode::Wave | HardwareMode::Sweep)
            {
                pal.truncate(1);
                self.set_mode_colors(self.mode, pal);
            }
        }
    }

    /// Update or append a swatch inside `mode`'s palette and mirror slots 0/1 back onto
    /// `color` / `secondary_color` when editing the active mode.
    pub fn set_mode_color_at(&mut self, mode: HardwareMode, index: usize, color: Rgb) {
        let mut pal = self.colors_for_mode(mode);
        if index < pal.len() {
            pal[index] = color;
        } else if pal.len() < MAX_MODE_COLORS {
            pal.push(color);
        } else {
            return;
        }
        self.set_mode_colors(mode, pal.clone());
        if mode == self.mode {
            if let Some(&c0) = pal.first() {
                self.color = c0;
            }
            if let Some(&c1) = pal.get(1) {
                self.secondary_color = c1;
            }
        }
    }

    /// Append a color to `mode`'s palette (up to `MAX_MODE_COLORS`) and mirror slots 0/1 when active.
    pub fn add_mode_color(&mut self, mode: HardwareMode, color: Rgb) -> bool {
        let mut pal = self.colors_for_mode(mode);
        if pal.len() >= MAX_MODE_COLORS {
            return false;
        }
        pal.push(color);
        self.set_mode_colors(mode, pal.clone());
        if mode == self.mode {
            if let Some(&c0) = pal.first() {
                self.color = c0;
            }
            if let Some(&c1) = pal.get(1) {
                self.secondary_color = c1;
            }
        }
        true
    }

    /// Remove a swatch from `mode`'s palette (keeping at least 1 color) and keep `color`,
    /// `secondary_color`, and `two_color_mode` in sync when editing the active mode.
    pub fn remove_mode_color_at(&mut self, mode: HardwareMode, index: usize) -> bool {
        let mut pal = self.colors_for_mode(mode);
        if index >= pal.len() || pal.len() <= 1 {
            return false;
        }
        if let Some(existing) = self.mode_palettes.iter_mut().find(|p| p.mode == mode) {
            if index < existing.contrasts.len() {
                existing.contrasts.remove(index);
            }
            if index < existing.brightnesses.len() {
                existing.brightnesses.remove(index);
            }
            if index < existing.speeds.len() {
                existing.speeds.remove(index);
            }
        }
        pal.remove(index);
        self.set_mode_colors(mode, pal.clone());
        if mode == self.mode {
            if let Some(&c0) = pal.first() {
                self.color = c0;
            }
            if let Some(&c1) = pal.get(1) {
                self.secondary_color = c1;
            } else {
                self.two_color_mode = false;
            }
        }
        true
    }

    pub fn has_custom_mode_colors(&self, mode: HardwareMode) -> bool {
        self.mode_palettes
            .iter()
            .any(|p| p.mode == mode && !p.colors.is_empty())
    }

    pub fn speed_for_mode(&self, mode: HardwareMode) -> u16 {
        self.mode_palettes
            .iter()
            .find(|p| p.mode == mode)
            .map(|p| p.speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED))
            .unwrap_or(DEFAULT_MODE_SPEED)
    }

    pub fn set_mode_speed(&mut self, mode: HardwareMode, speed: u16) {
        let speed = speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
        if let Some(existing) = self.mode_palettes.iter_mut().find(|p| p.mode == mode) {
            existing.speed = speed;
            // Live rate only — per-colour memory uses `set_active_slot_speed`.
            return;
        }
        let colors = self.colors_for_mode(mode);
        let n = colors.len();
        let fill = self.brightness.min(100);
        self.mode_palettes.push(ModePalette {
            mode,
            colors,
            contrasts: vec![0; n],
            brightnesses: vec![fill; n],
            speeds: vec![speed; n],
            speed,
        });
    }

    /// Per-colour speeds for `mode`, padded to match `colors_for_mode(mode)`.
    pub fn speeds_for_mode(&self, mode: HardwareMode) -> Vec<u16> {
        let n = self.colors_for_mode(mode).len();
        let fill = self.speed_for_mode(mode);
        let mut out = self
            .mode_palettes
            .iter()
            .find(|p| p.mode == mode)
            .map(|p| p.speeds.clone())
            .unwrap_or_default();
        sync_speed_len(&mut out, n, fill);
        out
    }

    pub fn active_slot_speed(&self, slot: usize) -> u16 {
        self.speeds_for_mode(self.mode)
            .get(slot)
            .copied()
            .unwrap_or_else(|| self.speed_for_mode(self.mode))
            .clamp(MIN_MODE_SPEED, MAX_MODE_SPEED)
    }

    /// Set speed for one swatch in the active mode and mirror onto live mode `speed`.
    pub fn set_active_slot_speed(&mut self, slot: usize, value: u16) {
        let value = value.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
        let mut colors = self.colors_for_mode(self.mode);
        if colors.is_empty() {
            colors.push(self.color);
        }
        if slot >= colors.len() || slot >= MAX_MODE_COLORS {
            return;
        }
        let mut contrasts = self.contrasts_for_mode(self.mode);
        sync_contrast_len(&mut contrasts, colors.len());
        let fill_b = self.brightness.min(100);
        let mut brightnesses = self.brightnesses_for_mode(self.mode);
        sync_brightness_len(&mut brightnesses, colors.len(), fill_b);
        let mut speeds = self.speeds_for_mode(self.mode);
        sync_speed_len(&mut speeds, colors.len(), value);
        speeds[slot] = value;
        if let Some(existing) = self.mode_palettes.iter_mut().find(|p| p.mode == self.mode) {
            existing.colors = colors;
            existing.contrasts = contrasts;
            existing.brightnesses = brightnesses;
            existing.speeds = speeds;
            existing.speed = value;
        } else {
            self.mode_palettes.push(ModePalette {
                mode: self.mode,
                colors,
                contrasts,
                brightnesses,
                speeds,
                speed: value,
            });
        }
    }

    /// Map stored speed (`25..=250`, `100` = original rate) onto a 0–100 slider
    /// whose midpoint is the default. Slow 0.25× sits at 0, 1.0× at 50, 2.5× at 100.
    pub fn speed_to_slider(speed: u16) -> i32 {
        let s = speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
        if s <= DEFAULT_MODE_SPEED {
            let span = (DEFAULT_MODE_SPEED - MIN_MODE_SPEED).max(1);
            ((s - MIN_MODE_SPEED) as i32 * 50) / span as i32
        } else {
            let span = (MAX_MODE_SPEED - DEFAULT_MODE_SPEED).max(1);
            50 + ((s - DEFAULT_MODE_SPEED) as i32 * 50) / span as i32
        }
    }

    pub fn slider_to_speed(pos: i32) -> u16 {
        let p = pos.clamp(0, 100);
        if p <= 50 {
            let span = (DEFAULT_MODE_SPEED - MIN_MODE_SPEED) as i32;
            (MIN_MODE_SPEED as i32 + span * p / 50) as u16
        } else {
            let span = (MAX_MODE_SPEED - DEFAULT_MODE_SPEED) as i32;
            (DEFAULT_MODE_SPEED as i32 + span * (p - 50) / 50) as u16
        }
    }

    /// Speed slider is live for every mode except Music Sync / Off. Static with one
    /// colour has nothing to animate, so the control is shown disabled.
    pub fn speed_control_enabled(&self) -> bool {
        match self.mode {
            HardwareMode::MusicSync | HardwareMode::Off => false,
            HardwareMode::Static => self.active_mode_colors().len() >= 2,
            _ => true,
        }
    }

    pub fn set_mode_colors(&mut self, mode: HardwareMode, mut colors: Vec<Rgb>) {
        colors.truncate(MAX_MODE_COLORS);
        if colors.is_empty() {
            self.clear_mode_colors(mode);
            return;
        }
        let fill = self.brightness.min(100);
        let speed_fill = self
            .mode_palettes
            .iter()
            .find(|p| p.mode == mode)
            .map(|p| p.speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED))
            .unwrap_or(DEFAULT_MODE_SPEED);
        if let Some(existing) = self.mode_palettes.iter_mut().find(|p| p.mode == mode) {
            existing.colors = colors;
            sync_contrast_len(&mut existing.contrasts, existing.colors.len());
            sync_brightness_len(&mut existing.brightnesses, existing.colors.len(), fill);
            let sf = existing.speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
            sync_speed_len(&mut existing.speeds, existing.colors.len(), sf);
        } else {
            let n = colors.len();
            self.mode_palettes.push(ModePalette {
                mode,
                colors,
                contrasts: vec![0; n],
                brightnesses: vec![fill; n],
                speeds: vec![speed_fill; n],
                speed: speed_fill,
            });
        }
    }

    pub fn clear_mode_colors(&mut self, mode: HardwareMode) {
        self.mode_palettes.retain(|p| p.mode != mode);
    }

    pub fn to_apply_request(&self, save_to_flash: bool) -> ApplyRequest {
        let contrasts = self.contrasts_for_mode(self.mode);
        let mode_colors: Vec<Rgb> = self
            .colors_for_mode(self.mode)
            .into_iter()
            .enumerate()
            .map(|(i, c)| c.apply_contrast(contrasts.get(i).copied().unwrap_or(0)))
            .collect();
        let primary = mode_colors
            .first()
            .copied()
            .unwrap_or_else(|| self.color.apply_contrast(contrasts.first().copied().unwrap_or(0)));
        let fan_led_colors = if self.mode == HardwareMode::Static && mode_colors.len() > 1 {
            build_rotating_fan_ring(
                &mode_colors,
                self.leds_per_fan.clamp(MIN_LEDS_PER_FAN, MAX_LEDS_PER_FAN) as usize,
                0.0,
            )
        } else {
            Vec::new()
        };
        let mut req = ApplyRequest {
            power_on: self.power_on,
            color: primary,
            brightness: self.brightness.min(100),
            mode: self.mode,
            save_to_flash,
            headers: self.headers.clone(),
            zone_colors: Vec::new(),
            fan_led_colors,
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            smooth_rgb_scaling: false,
            gpu_steady_brightness: None,
        };
        // 2+ mode colours: GPU holds steady colour 1 (contrast already in `primary`).
        // Fill several zone slots so every GPU zone resolves to colour 1, not colour 2/3.
        if mode_colors.len() >= 2 {
            req.lock_gpu_to_steady_color(primary, 8, self.brightness.min(100));
        }
        req
    }

    pub fn to_toml(&self) -> String {
        let mut out = String::with_capacity(1280);
        out.push_str("# Minimal RGB configuration\n");
        out.push_str(&format!("power_on = {}\n", self.power_on));
        out.push_str(&format!("color = \"{}\"\n", self.color.to_hex()));
        out.push_str(&format!("two_color_mode = {}\n", self.two_color_mode));
        out.push_str(&format!(
            "secondary_color = \"{}\"\n",
            self.secondary_color.to_hex()
        ));
        out.push_str(&format!("brightness = {}\n", self.brightness.min(100)));
        out.push_str(&format!(
            "leds_per_fan = {}\n",
            self.leds_per_fan.clamp(MIN_LEDS_PER_FAN, MAX_LEDS_PER_FAN)
        ));
        out.push_str(&format!(
            "music_gain = {}\n",
            self.music_gain.clamp(MIN_MUSIC_GAIN, MAX_MUSIC_GAIN)
        ));
        out.push_str(&format!("mode = \"{}\"\n", self.mode.as_str()));
        out.push_str(&format!(
            "sweep_direction = \"{}\"\n",
            self.layout.sweep_direction.as_str()
        ));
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
        let fill = self.brightness.min(100);
        if self
            .custom_brightnesses
            .iter()
            .any(|&b| b != fill)
            || self.custom_contrasts.iter().any(|&c| c > 0)
        {
            let bitems: Vec<String> = self
                .custom_brightnesses
                .iter()
                .map(|b| (*b).min(100).to_string())
                .collect();
            out.push_str(&format!("custom_brightnesses = [{}]\n", bitems.join(", ")));
            let citems: Vec<String> = self
                .custom_contrasts
                .iter()
                .map(|c| (*c).min(100).to_string())
                .collect();
            out.push_str(&format!("custom_contrasts = [{}]\n", citems.join(", ")));
        }
        if self
            .preset_brightnesses
            .iter()
            .any(|&b| b != fill)
            || self.preset_contrasts.iter().any(|&c| c > 0)
        {
            let bitems: Vec<String> = self
                .preset_brightnesses
                .iter()
                .map(|b| (*b).min(100).to_string())
                .collect();
            out.push_str(&format!("preset_brightnesses = [{}]\n", bitems.join(", ")));
            let citems: Vec<String> = self
                .preset_contrasts
                .iter()
                .map(|c| (*c).min(100).to_string())
                .collect();
            out.push_str(&format!("preset_contrasts = [{}]\n", citems.join(", ")));
        }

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
            let mut contrasts = p.contrasts.clone();
            sync_contrast_len(&mut contrasts, items.len());
            if contrasts.iter().any(|&c| c > 0) {
                let citems: Vec<String> = contrasts.iter().map(|c| c.to_string()).collect();
                out.push_str(&format!("contrasts = [{}]\n", citems.join(", ")));
            }
            let fill = self.brightness.min(100);
            let mut brightnesses = p.brightnesses.clone();
            sync_brightness_len(&mut brightnesses, items.len(), fill);
            if brightnesses.iter().any(|&b| b != fill) {
                let bitems: Vec<String> = brightnesses.iter().map(|b| b.to_string()).collect();
                out.push_str(&format!("brightnesses = [{}]\n", bitems.join(", ")));
            }
            let speed = p.speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
            let mut speeds = p.speeds.clone();
            sync_speed_len(&mut speeds, items.len(), speed);
            if speeds.iter().any(|&s| s != speed) {
                let sitems: Vec<String> = speeds.iter().map(|s| s.to_string()).collect();
                out.push_str(&format!("speeds = [{}]\n", sitems.join(", ")));
            }
            if speed != DEFAULT_MODE_SPEED {
                out.push_str(&format!("speed = {speed}\n"));
            }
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

        for item in &self.layout.items {
            out.push_str("\n[[layout]]\n");
            out.push_str(&format!("id = \"{}\"\n", escape_str(&item.id)));
            out.push_str(&format!("x = {:.3}\n", item.x.clamp(0.0, 1.0)));
            out.push_str(&format!("y = {:.3}\n", item.y.clamp(0.0, 1.0)));
            out.push_str(&format!("kind = \"{}\"\n", item.kind.as_str()));
            out.push_str(&format!(
                "rotation = {}\n",
                crate::layout::normalize_rotation(item.rotation_deg)
            ));
            out.push_str(&format!("reversed = {}\n", item.reversed));
            out.push_str(&format!(
                "scale_x = {:.2}\n",
                crate::layout::quantize_scale(item.scale_x)
            ));
            out.push_str(&format!(
                "scale_y = {:.2}\n",
                crate::layout::quantize_scale(item.scale_y)
            ));
            out.push_str(&format!(
                "fan_count = {}\n",
                crate::layout::clamp_fan_count(item.fan_count)
            ));
            if let Some(ref hdr) = item.header_id {
                if !hdr.is_empty() {
                    out.push_str(&format!("header = \"{}\"\n", escape_str(hdr)));
                }
            }
        }

        out
    }

    pub fn parse_toml(input: &str) -> Self {
        enum Section {
            Root,
            Header(HeaderConfig),
            ModePalette(Option<HardwareMode>, Vec<Rgb>, Vec<u8>, Vec<u8>, Vec<u16>, u16),
            Layout(LayoutItem),
            Unknown,
        }

        let flush_section = |sec: Section, cfg: &mut AppConfig| match sec {
            Section::Header(h) => {
                if !h.id.is_empty() {
                    cfg.headers.push(h);
                }
            }
            Section::ModePalette(Some(mode), colors, contrasts, brightnesses, speeds, speed) => {
                if !colors.is_empty() {
                    cfg.set_mode_colors(mode, colors.clone());
                    if let Some(existing) = cfg.mode_palettes.iter_mut().find(|p| p.mode == mode) {
                        existing.contrasts = contrasts;
                        sync_contrast_len(&mut existing.contrasts, existing.colors.len());
                        let fill = cfg.brightness.min(100);
                        existing.brightnesses = brightnesses;
                        sync_brightness_len(
                            &mut existing.brightnesses,
                            existing.colors.len(),
                            fill,
                        );
                        existing.speed = speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
                        existing.speeds = speeds;
                        sync_speed_len(
                            &mut existing.speeds,
                            existing.colors.len(),
                            existing.speed,
                        );
                    }
                } else if speed != DEFAULT_MODE_SPEED {
                    cfg.set_mode_speed(mode, speed);
                }
            }
            Section::Layout(item) => {
                if !item.id.is_empty() {
                    cfg.layout.upsert_item(item);
                }
            }
            _ => {}
        };

        let mut cfg = Self::default();
        let mut section = Section::Root;
        let mut legacy_contrast: Option<u8> = None;
        let mut saw_custom_brightnesses = false;
        let mut saw_custom_contrasts = false;
        let mut saw_preset_brightnesses = false;
        let mut saw_preset_contrasts = false;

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
                    Section::ModePalette(
                        None,
                        Vec::new(),
                        Vec::new(),
                        Vec::new(),
                        Vec::new(),
                        DEFAULT_MODE_SPEED,
                    ),
                );
                flush_section(prev, &mut cfg);
                continue;
            }
            if line == "[[layout]]" {
                let prev = core::mem::replace(
                    &mut section,
                    Section::Layout(LayoutItem::new("", 0.5, 0.5, LayoutItemKind::Fan, 0, false)),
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
                Section::ModePalette(mode_opt, colors, contrasts, brightnesses, speeds, speed) => {
                    match key {
                        "mode" => {
                            *mode_opt = HardwareMode::parse(&unquote(val));
                        }
                        "colors" => {
                            *colors = parse_rgb_vec(val, MAX_MODE_COLORS);
                        }
                        "contrasts" => {
                            *contrasts = parse_u8_vec(val, MAX_MODE_COLORS);
                        }
                        "brightnesses" => {
                            *brightnesses = parse_u8_vec(val, MAX_MODE_COLORS);
                        }
                        "speeds" => {
                            *speeds = parse_u16_vec(val, MAX_MODE_COLORS);
                        }
                        "speed" => {
                            if let Ok(n) = val.parse::<u16>() {
                                *speed = n.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
                            }
                        }
                        _ => {}
                    }
                }
                Section::Layout(item) => match key {
                    "id" => item.id = unquote(val),
                    "x" => {
                        if let Ok(f) = val.parse::<f32>() {
                            if f.is_finite() {
                                item.x = crate::layout::quantize_coord(f);
                            }
                        }
                    }
                    "y" => {
                        if let Ok(f) = val.parse::<f32>() {
                            if f.is_finite() {
                                item.y = crate::layout::quantize_coord(f);
                            }
                        }
                    }
                    "kind" => {
                        if let Some(k) = LayoutItemKind::parse(&unquote(val)) {
                            item.kind = k;
                        }
                    }
                    "rotation" | "rotation_deg" => {
                        if let Ok(deg) = val.parse::<i32>() {
                            let norm = deg.rem_euclid(360) as u16;
                            item.rotation_deg = crate::layout::normalize_rotation(norm);
                        }
                    }
                    "reversed" => {
                        if let Some(b) = parse_bool(val) {
                            item.reversed = b;
                        }
                    }
                    "scale" | "size" => {
                        if let Ok(f) = val.parse::<f32>() {
                            if f.is_finite() {
                                let q = crate::layout::quantize_scale(f);
                                item.scale_x = q;
                                item.scale_y = q;
                            }
                        }
                    }
                    "scale_x" | "width" => {
                        if let Ok(f) = val.parse::<f32>() {
                            if f.is_finite() {
                                item.scale_x = crate::layout::quantize_scale(f);
                            }
                        }
                    }
                    "scale_y" | "height" => {
                        if let Ok(f) = val.parse::<f32>() {
                            if f.is_finite() {
                                item.scale_y = crate::layout::quantize_scale(f);
                            }
                        }
                    }
                    "fan_count" | "fans" => {
                        if let Ok(n) = val.parse::<u8>() {
                            item.fan_count = crate::layout::clamp_fan_count(n);
                        }
                    }
                    "header" | "header_id" => {
                        let s = unquote(val);
                        item.header_id = if s.is_empty() { None } else { Some(s) };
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
                    "contrast" => {
                        if let Ok(n) = val.parse::<u8>() {
                            legacy_contrast = Some(n.min(100));
                        }
                    }
                    "leds_per_fan" => {
                        if let Ok(n) = val.parse::<u16>() {
                            cfg.leds_per_fan = n.clamp(MIN_LEDS_PER_FAN, MAX_LEDS_PER_FAN);
                        }
                    }
                    "music_gain" => {
                        if let Ok(n) = val.parse::<u16>() {
                            cfg.music_gain = n.clamp(MIN_MUSIC_GAIN, MAX_MUSIC_GAIN);
                        }
                    }
                    "mode" => {
                        cfg.mode = HardwareMode::parse(&unquote(val))
                            .unwrap_or(HardwareMode::Static);
                    }
                    "sweep_direction" => {
                        if let Some(d) = SweepDirection::parse(&unquote(val)) {
                            cfg.layout.sweep_direction = d;
                        }
                    }
                    "theme" => {
                        if let Some(t) = ThemePreference::parse(&unquote(val)) {
                            cfg.theme = t;
                        }
                    }
                    "accent_color" | "accent" => {
                        // Legacy accent preference ignored; UI uses default Sky Blue.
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
                    "custom_brightnesses" => {
                        saw_custom_brightnesses = true;
                        let v = parse_u8_vec(val, CUSTOM_COLOR_SLOTS);
                        for (i, b) in v.into_iter().enumerate() {
                            cfg.custom_brightnesses[i] = b.min(100);
                        }
                    }
                    "custom_contrasts" => {
                        saw_custom_contrasts = true;
                        let v = parse_u8_vec(val, CUSTOM_COLOR_SLOTS);
                        for (i, c) in v.into_iter().enumerate() {
                            cfg.custom_contrasts[i] = c.min(100);
                        }
                    }
                    "preset_brightnesses" => {
                        saw_preset_brightnesses = true;
                        let v = parse_u8_vec(val, PRESET_SWATCH_COUNT);
                        for (i, b) in v.into_iter().enumerate() {
                            cfg.preset_brightnesses[i] = b.min(100);
                        }
                    }
                    "preset_contrasts" => {
                        saw_preset_contrasts = true;
                        let v = parse_u8_vec(val, PRESET_SWATCH_COUNT);
                        for (i, c) in v.into_iter().enumerate() {
                            cfg.preset_contrasts[i] = c.min(100);
                        }
                    }
                    _ => {}
                },
                Section::Unknown => {}
            }
        }

        flush_section(section, &mut cfg);
        apply_legacy_global_contrast(&mut cfg, legacy_contrast);
        normalize_palette_brightnesses(&mut cfg);
        let fill = cfg.brightness.min(100);
        if !saw_custom_brightnesses {
            cfg.custom_brightnesses = [fill; CUSTOM_COLOR_SLOTS];
        }
        if !saw_custom_contrasts {
            cfg.custom_contrasts = [0; CUSTOM_COLOR_SLOTS];
        }
        if !saw_preset_brightnesses {
            cfg.preset_brightnesses = [fill; PRESET_SWATCH_COUNT];
        }
        if !saw_preset_contrasts {
            cfg.preset_contrasts = [0; PRESET_SWATCH_COUNT];
        }
        for b in &mut cfg.custom_brightnesses {
            *b = (*b).min(100);
        }
        for c in &mut cfg.custom_contrasts {
            *c = (*c).min(100);
        }
        for b in &mut cfg.preset_brightnesses {
            *b = (*b).min(100);
        }
        for c in &mut cfg.preset_contrasts {
            *c = (*c).min(100);
        }
        cfg
    }
}

fn sync_contrast_len(contrasts: &mut Vec<u8>, colors_len: usize) {
    if contrasts.len() < colors_len {
        contrasts.resize(colors_len, 0);
    } else {
        contrasts.truncate(colors_len);
    }
    for c in contrasts.iter_mut() {
        *c = (*c).min(100);
    }
}

fn sync_brightness_len(brightnesses: &mut Vec<u8>, colors_len: usize, fill: u8) {
    let fill = fill.min(100);
    if brightnesses.len() < colors_len {
        brightnesses.resize(colors_len, fill);
    } else {
        brightnesses.truncate(colors_len);
    }
    for b in brightnesses.iter_mut() {
        *b = (*b).min(100);
    }
}

fn sync_speed_len(speeds: &mut Vec<u16>, colors_len: usize, fill: u16) {
    let fill = fill.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
    if speeds.len() < colors_len {
        speeds.resize(colors_len, fill);
    } else {
        speeds.truncate(colors_len);
    }
    for s in speeds.iter_mut() {
        *s = (*s).clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
    }
}

/// Older configs omit `brightnesses`; fill every slot from root `brightness`.
fn normalize_palette_brightnesses(cfg: &mut AppConfig) {
    let fill = cfg.brightness.min(100);
    for p in &mut cfg.mode_palettes {
        if p.brightnesses.is_empty() {
            p.brightnesses = vec![fill; p.colors.len()];
        } else {
            sync_brightness_len(&mut p.brightnesses, p.colors.len(), fill);
        }
        let speed_fill = p.speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
        if p.speeds.is_empty() {
            p.speeds = vec![speed_fill; p.colors.len()];
        } else {
            sync_speed_len(&mut p.speeds, p.colors.len(), speed_fill);
        }
    }
}

/// v0.9.17 stored a single root `contrast` that punched every colour. Map it onto slot 0 only.
fn apply_legacy_global_contrast(cfg: &mut AppConfig, legacy: Option<u8>) {
    let Some(n) = legacy.filter(|&v| v > 0) else {
        return;
    };
    if cfg.mode_palettes.is_empty() {
        let colors = cfg.colors_for_mode(cfg.mode);
        if colors.is_empty() {
            return;
        }
        let n_colors = colors.len();
        let mut contrasts = vec![0; n_colors];
        contrasts[0] = n;
        let fill = cfg.brightness.min(100);
        cfg.mode_palettes.push(ModePalette {
            mode: cfg.mode,
            colors,
            contrasts,
            brightnesses: vec![fill; n_colors], speeds: Vec::new(),
            speed: DEFAULT_MODE_SPEED,
        });
        return;
    }
    for p in &mut cfg.mode_palettes {
        sync_contrast_len(&mut p.contrasts, p.colors.len());
        if p.contrasts.iter().all(|&c| c == 0) && !p.contrasts.is_empty() {
            p.contrasts[0] = n;
        }
    }
}

fn parse_u8_vec(val: &str, max_len: usize) -> Vec<u8> {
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
        let s = part.trim();
        if s.is_empty() {
            continue;
        }
        if let Ok(n) = s.parse::<u8>() {
            out.push(n.min(100));
        }
    }
    out
}

fn parse_u16_vec(val: &str, max_len: usize) -> Vec<u16> {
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
        let s = part.trim();
        if s.is_empty() {
            continue;
        }
        if let Ok(n) = s.parse::<u16>() {
            out.push(n.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED));
        }
    }
    out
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
    fn set_active_slot_color_updates_any_index_in_a_multi_colour_palette() {
        let mut cfg = AppConfig::default();
        cfg.mode = HardwareMode::Sweep;
        cfg.set_mode_colors(
            HardwareMode::Sweep,
            vec![
                Rgb::new(1, 0, 0),
                Rgb::new(0, 1, 0),
                Rgb::new(0, 0, 1),
            ],
        );
        cfg.set_active_slot_color(2, Rgb::new(9, 8, 7));
        assert_eq!(cfg.active_mode_colors()[2], Rgb::new(9, 8, 7));
        assert_eq!(cfg.active_mode_colors()[0], Rgb::new(1, 0, 0));
        cfg.set_active_slot_color(0, Rgb::new(3, 3, 3));
        assert_eq!(cfg.color, Rgb::new(3, 3, 3));
        assert_eq!(cfg.active_mode_colors()[0], Rgb::new(3, 3, 3));
    }

    #[test]
    fn mode_palette_hard_caps_at_five_colors() {
        let mut cfg = AppConfig::default();
        cfg.mode = HardwareMode::Static;
        // Seed exactly one swatch, then fill up to the hard cap.
        cfg.set_mode_colors(HardwareMode::Static, vec![Rgb::new(10, 10, 10)]);
        while cfg.active_mode_colors().len() < MAX_MODE_COLORS {
            let n = cfg.active_mode_colors().len() as u8;
            assert!(
                cfg.add_mode_color(HardwareMode::Static, Rgb::new(n * 40, 10, 20)),
                "should accept color {}",
                n + 1
            );
        }
        assert_eq!(cfg.active_mode_colors().len(), MAX_MODE_COLORS);
        assert!(
            !cfg.add_mode_color(HardwareMode::Static, Rgb::new(1, 2, 3)),
            "color beyond max must be rejected"
        );
        assert_eq!(cfg.active_mode_colors().len(), MAX_MODE_COLORS);
        // Truncate oversized persisted palettes
        cfg.set_mode_colors(
            HardwareMode::Wave,
            vec![
                Rgb::new(1, 0, 0),
                Rgb::new(2, 0, 0),
                Rgb::new(3, 0, 0),
                Rgb::new(4, 0, 0),
                Rgb::new(5, 0, 0),
                Rgb::new(6, 0, 0),
            ],
        );
        assert_eq!(cfg.colors_for_mode(HardwareMode::Wave).len(), MAX_MODE_COLORS);
        assert!(cfg.remove_mode_color_at(HardwareMode::Static, 0));
        assert_eq!(cfg.active_mode_colors().len(), MAX_MODE_COLORS - 1);
        assert!(cfg.add_mode_color(HardwareMode::Static, Rgb::new(9, 9, 9)));
    }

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
            
            leds_per_fan: 16,
            music_gain: 240,
            mode: HardwareMode::MusicSync,
            theme: ThemePreference::Light,
            apply_at_startup: true,
            run_in_background: false,
            sync_gpu: true,
            custom_colors: custom,
            custom_brightnesses: [64; CUSTOM_COLOR_SLOTS],
            custom_contrasts: [0; CUSTOM_COLOR_SLOTS],
            preset_brightnesses: [64; PRESET_SWATCH_COUNT],
            preset_contrasts: [0; PRESET_SWATCH_COUNT],
            mode_palettes: vec![
                ModePalette { mode: HardwareMode::Wave, colors: vec![Rgb::new(255, 0, 80), Rgb::new(0, 212, 255), Rgb::new(160, 48, 255)], contrasts: vec![0; 3], brightnesses: vec![64; 3], speeds: vec![DEFAULT_MODE_SPEED; 3], speed: DEFAULT_MODE_SPEED },
                ModePalette { mode: HardwareMode::Sweep, colors: vec![Rgb::new(255, 107, 0), Rgb::new(24, 216, 88)], contrasts: vec![0; 2], brightnesses: vec![64; 2], speeds: vec![DEFAULT_MODE_SPEED; 2], speed: DEFAULT_MODE_SPEED },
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
            layout: LayoutConfig {
                sweep_direction: SweepDirection::TopToBottom,
                items: vec![
                    LayoutItem {
                        id: "d_led1".into(),
                        header_id: None,
                        x: 0.25,
                        y: 0.85,
                        kind: LayoutItemKind::Aio,
                        rotation_deg: 90,
                        reversed: true,
                        scale_x: 1.45,
                        scale_y: 0.80,
                        fan_count: 3,
                    },
                    LayoutItem {
                        id: "gpu".into(),
                        header_id: None,
                        x: 0.5,
                        y: 0.625,
                        kind: LayoutItemKind::Gpu,
                        rotation_deg: 0,
                        reversed: false,
                        scale_x: 1.20,
                        scale_y: 0.90,
                        fan_count: 1,
                    },
                ],
            },
        };

        let serialized = cfg.to_toml();
        let parsed = AppConfig::parse_toml(&serialized);
        let mut expected = cfg.clone();
        for p in &mut expected.mode_palettes {
            sync_contrast_len(&mut p.contrasts, p.colors.len());
        }
        assert_eq!(parsed, expected);
    }

    #[test]
    fn legacy_config_without_layout_parses_cleanly_with_defaults() {
        let legacy = r##"
            power_on = true
            color = "#F9C77D"
            mode = "static"
            [[headers]]
            id = "d_led1"
            name = "Bottom"
            led_count = 100
        "##;
        let parsed = AppConfig::parse_toml(legacy);
        assert_eq!(parsed.layout.sweep_direction, SweepDirection::LeftToRight);
        assert!(parsed.layout.items.is_empty());
        assert_eq!(parsed.headers.len(), 1);
        assert_eq!(parsed.headers[0].custom_name.as_deref(), Some("Bottom"));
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

    #[test]
    fn color_slots_stay_in_sync_with_mode_palettes_and_hardware_output() {
        let green = Rgb::new(0x00, 0xFF, 0x00);
        let red = Rgb::new(0xFF, 0x20, 0x20);
        let peach = Rgb::new(0xFF, 0xD6, 0x99);
        let cyan = Rgb::new(0x00, 0xD4, 0xFF);
        let purple = Rgb::new(0xA0, 0x30, 0xFF);

        // Reproduce the exact stale config state: music_sync has custom colors while
        // config.color/secondary_color hold older peach/tan values.
        let mut cfg = AppConfig {
            color: peach,
            secondary_color: Rgb::new(0xD4, 0xB5, 0x86),
            two_color_mode: true,
            mode: HardwareMode::MusicSync,
            mode_palettes: vec![
                ModePalette { mode: HardwareMode::Static, colors: vec![peach], contrasts: Vec::new(), brightnesses: Vec::new(), speeds: Vec::new(), speed: DEFAULT_MODE_SPEED },
                ModePalette { mode: HardwareMode::MusicSync, colors: vec![green, red], contrasts: Vec::new(), brightnesses: Vec::new(), speeds: Vec::new(), speed: DEFAULT_MODE_SPEED },
            ],
            ..AppConfig::default()
        };

        // Color 1 & Color 2 pills MUST reflect active_mode_colors(), never stale config.color.
        assert_eq!(cfg.active_slot_color(0), green);
        assert_eq!(cfg.active_slot_color(1), red);
        assert_eq!(cfg.active_mode_colors(), vec![green, red]);
        assert_eq!(cfg.to_apply_request(false).color, green);

        // Editing Color 1 from Lighting or Settings must update both config.color and mode_palettes[MusicSync].
        cfg.set_active_slot_color(0, cyan);
        assert_eq!(cfg.color, cyan);
        assert_eq!(cfg.active_slot_color(0), cyan);
        assert_eq!(cfg.active_mode_colors(), vec![cyan, red]);

        // Editing Mode Colors swatch 1 in MusicSync must mirror back to secondary_color and Color 2 pill.
        cfg.set_mode_color_at(HardwareMode::MusicSync, 1, purple);
        assert_eq!(cfg.secondary_color, purple);
        assert_eq!(cfg.active_slot_color(1), purple);
        assert_eq!(cfg.active_mode_colors(), vec![cyan, purple]);

        // Switching to Static (which had a 1-color legacy palette) while two_color_mode=true
        // must honor Color 2 in both active_mode_colors() and Static fan ring output.
        cfg.mode = HardwareMode::Static;
        assert_eq!(cfg.active_slot_color(0), peach);
        assert_eq!(cfg.active_slot_color(1), purple);
        assert_eq!(cfg.active_mode_colors(), vec![peach, purple]);
        assert!(!cfg.to_apply_request(false).fan_led_colors.is_empty());

        // Editing Color 2 in Static expands the 1-color custom palette to 2 colors.
        cfg.set_active_slot_color(1, red);
        assert_eq!(cfg.active_slot_color(1), red);
        assert_eq!(cfg.active_mode_colors(), vec![peach, red]);

        // Removing swatch 1 drops back to 1 color and turns off two_color_mode cleanly.
        assert!(cfg.remove_mode_color_at(HardwareMode::Static, 1));
        assert!(!cfg.two_color_mode);
        assert_eq!(cfg.active_mode_colors(), vec![peach]);
        assert_eq!(cfg.active_slot_color(0), peach);
    }

    #[test]
    fn removed_modes_and_legacy_accent_color_fallback_cleanly_to_static() {
        // Truly removed modes still fall back to Static. (color_cycle / spectrum now map to Cycle.)
        for legacy_mode in ["flash", "double_flash", "strobe"] {
            let toml = format!(
                r##"
                power_on = true
                color = "#00D4FF"
                brightness = 70
                mode = "{legacy_mode}"
                theme = "dark"
                accent_color = "#34D399"

                [[mode_colors]]
                mode = "flash"
                colors = ["#FF0000", "#00FF00"]

                [[mode_colors]]
                mode = "double_flash"
                colors = ["#FF8800"]

                [[mode_colors]]
                mode = "wave"
                colors = ["#112233", "#445566"]
            "##
            );
            let parsed = AppConfig::parse_toml(&toml);
            assert_eq!(parsed.mode, HardwareMode::Static);
            assert_eq!(parsed.color, Rgb::new(0x00, 0xD4, 0xFF));
            assert_eq!(parsed.brightness, 70);
            assert_eq!(parsed.theme, ThemePreference::Dark);
            assert_eq!(parsed.mode_palettes.len(), 1);
            assert_eq!(parsed.mode_palettes[0].mode, HardwareMode::Wave);
            assert_eq!(
                parsed.mode_palettes[0].colors,
                vec![Rgb::new(0x11, 0x22, 0x33), Rgb::new(0x44, 0x55, 0x66)]
            );
        }

        let cycle = AppConfig::parse_toml("mode = \"color_cycle\"\n");
        assert_eq!(cycle.mode, HardwareMode::Cycle);
        // Removed Rainbow: saved `spectrum` falls back to Cycle. Legacy `rainbow` still means Wave.
        let spectrum = AppConfig::parse_toml("mode = \"spectrum\"\n");
        assert_eq!(spectrum.mode, HardwareMode::Cycle);
        let rainbow = AppConfig::parse_toml("mode = \"rainbow\"\n");
        assert_eq!(rainbow.mode, HardwareMode::Wave);

        let sped = AppConfig::parse_toml(
            "mode = \"breathing\"\n\n[[mode_colors]]\nmode = \"breathing\"\ncolors = [\"#FF0000\"]\nspeed = 200\n",
        );
        assert_eq!(sped.speed_for_mode(HardwareMode::Breathing), 200);
        assert_eq!(sped.speed_for_mode(HardwareMode::Cycle), DEFAULT_MODE_SPEED);
        assert!(sped.speed_control_enabled());
        let mut one_static = AppConfig::default();
        one_static.mode = HardwareMode::Static;
        one_static.two_color_mode = false;
        assert!(!one_static.speed_control_enabled());
        assert_eq!(AppConfig::speed_to_slider(DEFAULT_MODE_SPEED), 50);
        assert_eq!(AppConfig::slider_to_speed(50), DEFAULT_MODE_SPEED);
        assert_eq!(AppConfig::slider_to_speed(0), MIN_MODE_SPEED);
        assert_eq!(AppConfig::slider_to_speed(100), MAX_MODE_SPEED);
    }

    #[test]
    fn hub_fan_layout_item_roundtrips_through_toml() {
        let mut cfg = AppConfig::default();
        let hub_id = cfg.layout.add_hub_fan("d_led1");
        let toml = cfg.to_toml();
        assert!(toml.contains("header = \"d_led1\""));
        let parsed = AppConfig::parse_toml(&toml);
        let item = parsed.layout.item(&hub_id).expect("hub item parsed back");
        assert!(item.is_hub_fan());
        assert_eq!(item.source_header_id(), "d_led1");
        assert_eq!(item.kind, LayoutItemKind::Fan);
    }

    #[test]
    fn contrast_applies_per_slot_only() {
        let peach = Rgb::new(0xFF, 0xD1, 0x8D);
        let cyan = Rgb::new(0x00, 0xD4, 0xFF);
        let mut cfg = AppConfig::default();
        cfg.set_mode_colors(HardwareMode::Static, vec![peach, cyan]);
        cfg.set_active_slot_contrast(0, 80);
        assert_eq!(cfg.active_slot_contrast(0), 80);
        assert_eq!(cfg.active_slot_contrast(1), 0);
        let req = cfg.to_apply_request(false);
        assert_eq!(req.color, peach.apply_contrast(80));
        assert!(req.fan_led_colors.iter().any(|c| *c == peach.apply_contrast(80)));
        assert!(req.fan_led_colors.iter().any(|c| *c == cyan));
        assert!(!req.fan_led_colors.iter().any(|c| *c == cyan.apply_contrast(80)));
        // 2+ colours: GPU locks to contrast-applied colour 1 at steady config brightness.
        assert!(req.gpu_holds_steady_first_color());
        assert_eq!(req.gpu_steady_brightness, Some(cfg.brightness.min(100)));
        assert_eq!(req.effective_gpu_zone_rgb(0), peach.apply_contrast(80));
        assert_eq!(req.effective_gpu_zone_rgb(5), peach.apply_contrast(80));
        let toml = cfg.to_toml();
        assert!(toml.contains("contrasts = [80, 0]"));
        let parsed = AppConfig::parse_toml(&toml);
        assert_eq!(parsed.active_slot_contrast(0), 80);
        assert_eq!(parsed.active_slot_contrast(1), 0);
        let legacy = AppConfig::parse_toml("contrast = 55\nmode = \"static\"\n");
        assert_eq!(legacy.active_slot_contrast(0), 55);
    }

    #[test]
    fn preset_and_custom_swatches_remember_bri_contrast() {
        let mut cfg = AppConfig::default();
        cfg.set_custom_slot_brightness(1, 40);
        cfg.set_custom_slot_contrast(1, 70);
        cfg.set_preset_slot_brightness(3, 55);
        cfg.set_preset_slot_contrast(3, 20);
        assert_eq!(cfg.custom_slot_brightness(1), 40);
        assert_eq!(cfg.custom_slot_contrast(1), 70);
        assert_eq!(cfg.preset_slot_brightness(3), 55);
        assert_eq!(cfg.preset_slot_contrast(3), 20);
        let toml = cfg.to_toml();
        assert!(toml.contains("custom_brightnesses"));
        assert!(toml.contains("preset_brightnesses"));
        let parsed = AppConfig::parse_toml(&toml);
        assert_eq!(parsed.custom_slot_brightness(1), 40);
        assert_eq!(parsed.custom_slot_contrast(1), 70);
        assert_eq!(parsed.preset_slot_brightness(3), 55);
        assert_eq!(parsed.preset_slot_contrast(3), 20);
        // Legacy file without arrays inherits root brightness / zero contrast.
        let legacy = AppConfig::parse_toml("brightness = 88\n");
        assert_eq!(legacy.custom_slot_brightness(0), 88);
        assert_eq!(legacy.preset_slot_contrast(0), 0);
    }

    #[test]
    fn brightness_is_remembered_per_colour_slot() {
        let peach = Rgb::new(0xFF, 0xD1, 0x8D);
        let cyan = Rgb::new(0x00, 0xD4, 0xFF);
        let mut cfg = AppConfig::default();
        cfg.brightness = 70;
        cfg.set_mode_colors(HardwareMode::Static, vec![peach, cyan]);
        assert_eq!(cfg.active_slot_brightness(0), 70);
        assert_eq!(cfg.active_slot_brightness(1), 70);
        cfg.set_active_slot_brightness(0, 100);
        cfg.set_active_slot_brightness(1, 40);
        assert_eq!(cfg.active_slot_brightness(0), 100);
        assert_eq!(cfg.active_slot_brightness(1), 40);
        assert_eq!(cfg.brightness, 40);
        cfg.adopt_slot_brightness(0);
        assert_eq!(cfg.brightness, 100);
        let toml = cfg.to_toml();
        assert!(toml.contains("brightnesses = [100, 40]"));
        let parsed = AppConfig::parse_toml(&toml);
        assert_eq!(parsed.active_slot_brightness(0), 100);
        assert_eq!(parsed.active_slot_brightness(1), 40);
        // Legacy configs without brightnesses inherit root brightness for every slot.
        let legacy = AppConfig::parse_toml(
            "brightness = 55\nmode = \"static\"\n\n[[mode_colors]]\nmode = \"static\"\ncolors = [\"#FF0000\", \"#00FF00\"]\n",
        );
        assert_eq!(legacy.active_slot_brightness(0), 55);
        assert_eq!(legacy.active_slot_brightness(1), 55);
    }

    #[test]
    fn speed_is_remembered_per_colour_slot() {
        let peach = Rgb::new(0xFF, 0xD1, 0x8D);
        let cyan = Rgb::new(0x00, 0xD4, 0xFF);
        let mut cfg = AppConfig::default();
        cfg.mode = HardwareMode::Breathing;
        cfg.set_mode_colors(HardwareMode::Breathing, vec![peach, cyan]);
        assert_eq!(cfg.active_slot_speed(0), DEFAULT_MODE_SPEED);
        assert_eq!(cfg.active_slot_speed(1), DEFAULT_MODE_SPEED);
        cfg.set_active_slot_speed(0, 50);
        cfg.set_active_slot_speed(1, 200);
        assert_eq!(cfg.active_slot_speed(0), 50);
        assert_eq!(cfg.active_slot_speed(1), 200);
        assert_eq!(cfg.speed_for_mode(HardwareMode::Breathing), 200);
        // Live-only mode write must not clobber every slot's memory.
        cfg.set_mode_speed(HardwareMode::Breathing, 125);
        assert_eq!(cfg.speed_for_mode(HardwareMode::Breathing), 125);
        assert_eq!(cfg.active_slot_speed(0), 50);
        assert_eq!(cfg.active_slot_speed(1), 200);
        let toml = cfg.to_toml();
        assert!(toml.contains("speeds = [50, 200]"));
        let parsed = AppConfig::parse_toml(&toml);
        assert_eq!(parsed.active_slot_speed(0), 50);
        assert_eq!(parsed.active_slot_speed(1), 200);
        let legacy = AppConfig::parse_toml(
            "mode = \"breathing\"\n\n[[mode_colors]]\nmode = \"breathing\"\ncolors = [\"#FF0000\", \"#00FF00\"]\nspeed = 180\n",
        );
        assert_eq!(legacy.active_slot_speed(0), 180);
        assert_eq!(legacy.active_slot_speed(1), 180);
    }

    #[test]
    fn three_colour_apply_locks_gpu_to_colour_one() {
        let c1 = Rgb::new(0xE3, 0xBA, 0x7D);
        let c2 = Rgb::new(255, 0, 0);
        let c3 = Rgb::new(0, 80, 255);
        let mut cfg = AppConfig::default();
        cfg.mode = HardwareMode::Cycle;
        cfg.set_mode_colors(HardwareMode::Cycle, vec![c1, c2, c3]);
        cfg.brightness = 80;
        let req = cfg.to_apply_request(false);
        assert!(req.gpu_holds_steady_first_color());
        assert_eq!(req.gpu_steady_brightness, Some(80));
        for zone in 0..8 {
            assert_eq!(req.effective_gpu_zone_rgb(zone), c1);
        }
        assert_ne!(req.effective_gpu_zone_rgb(0), c2);
        assert_ne!(req.effective_gpu_zone_rgb(0), c3);
    }

    #[test]
    fn single_colour_apply_does_not_lock_gpu_steady() {
        let mut cfg = AppConfig::default();
        cfg.set_mode_colors(HardwareMode::Breathing, vec![Rgb::new(10, 20, 30)]);
        cfg.mode = HardwareMode::Breathing;
        let req = cfg.to_apply_request(false);
        assert!(!req.gpu_holds_steady_first_color());
        assert!(req.gpu_zone_colors.is_empty());
        assert_eq!(req.effective_gpu_brightness(), req.brightness);
    }
}
