use crate::color::Rgb;
use crate::model::HardwareMode;
use core::f32::consts::TAU;

/// A single evaluated frame produced by the custom-color software effect engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectFrame {
    pub primary_color: Rgb,
    pub zone_colors: Vec<Rgb>,
    /// Repeating per-LED colors for each individual fan ring (`len == leds_per_fan` when active).
    /// Drivers repeat this pattern across every fan on every 5V ARGB header so multi-color palettes
    /// combine and rotate on each fan instead of splitting colors across different headers.
    pub fan_led_colors: Vec<Rgb>,
    pub brightness: u8,
}

/// Returns `true` when `mode` with `palette_len` chosen colors should run through the
/// lightweight software effect engine instead of single-color MCU offload.
///
/// Any mode with 2+ colors (including `Static` in 2-color mode) uses the software engine so the
/// colors combine and smoothly rotate around each individual fan's LED ring.
pub const fn mode_uses_software_engine(mode: HardwareMode, palette_len: usize) -> bool {
    match mode {
        HardwareMode::Off => false,
        HardwareMode::Static => palette_len > 1,
        HardwareMode::ColorCycle | HardwareMode::Wave | HardwareMode::MusicSync => true,
        HardwareMode::Breathing | HardwareMode::Flash | HardwareMode::DoubleFlash => {
            palette_len > 1
        }
    }
}

/// Build one fan's repeating per-LED color ring (`len == leds_per_fan`) for a 2+ color palette
/// rotated by `rot_phase` in `[0.0, 1.0)`.
pub fn build_rotating_fan_ring(
    palette: &[Rgb],
    leds_per_fan: usize,
    rot_phase: f32,
) -> Vec<Rgb> {
    if palette.len() <= 1 {
        return Vec::new();
    }
    let n = leds_per_fan.clamp(2, 128);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let led_angle = i as f32 / n as f32;
        let phase = (led_angle - rot_phase).rem_euclid(1.0);
        out.push(Rgb::sample_palette_fan(palette, phase));
    }
    out
}

/// Evaluate one animation frame for non-audio lighting modes using strictly `colors`.
/// Multi-color modes combine and smoothly rotate the chosen colors on every individual fan
/// (using `leds_per_fan` LEDs per fan ring) rather than splitting colors across headers.
pub fn evaluate_effect_frame(
    mode: HardwareMode,
    colors: &[Rgb],
    elapsed_secs: f32,
    max_brightness: u8,
    leds_per_fan: usize,
) -> EffectFrame {
    let max_bri = max_brightness.min(100);
    let fallback = [Rgb::WHITE];
    let palette = if colors.is_empty() { &fallback[..] } else { colors };
    let t = elapsed_secs.max(0.0);

    match mode {
        HardwareMode::Off => EffectFrame {
            primary_color: Rgb::BLACK,
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            brightness: 0,
        },
        HardwareMode::Static => {
            if palette.len() > 1 {
                let rot_phase = (t / 3.2).rem_euclid(1.0);
                let fan_led_colors = build_rotating_fan_ring(palette, leds_per_fan, rot_phase);
                let primary = fan_led_colors.first().copied().unwrap_or(palette[0]);
                EffectFrame {
                    primary_color: primary,
                    zone_colors: Vec::new(),
                    fan_led_colors,
                    brightness: max_bri,
                }
            } else {
                EffectFrame {
                    primary_color: palette[0],
                    zone_colors: Vec::new(),
                    fan_led_colors: Vec::new(),
                    brightness: max_bri,
                }
            }
        }
        HardwareMode::ColorCycle => {
            let cycle_period = (palette.len().max(2) as f32) * 3.0;
            let phase = (t / cycle_period).rem_euclid(1.0);
            let c = Rgb::sample_palette(palette, phase);
            EffectFrame {
                primary_color: c,
                zone_colors: Vec::new(),
                fan_led_colors: Vec::new(),
                brightness: max_bri,
            }
        }
        HardwareMode::Wave => {
            let wave_period = (palette.len().max(2) as f32) * 1.1;
            let rot_phase = (t / wave_period).rem_euclid(1.0);
            let fan_led_colors = build_rotating_fan_ring(palette, leds_per_fan, rot_phase);
            let primary = fan_led_colors
                .first()
                .copied()
                .unwrap_or_else(|| Rgb::sample_palette(palette, rot_phase));
            EffectFrame {
                primary_color: primary,
                zone_colors: Vec::new(),
                fan_led_colors,
                brightness: max_bri,
            }
        }
        HardwareMode::Breathing => {
            // Smooth 3.0s cosine breath; with 2+ colors, smoothly rotates around every fan ring.
            let breath_period = 3.0f32;
            let u = (t / breath_period).fract();
            let intensity = 0.5 * (1.0 - (u * TAU).cos());
            let factor = 0.04 + 0.96 * intensity;
            let bri = ((max_bri as f32) * factor).round().clamp(0.0, 100.0) as u8;
            if palette.len() > 1 {
                let rot_phase = (t / 4.2).rem_euclid(1.0);
                let fan_led_colors = build_rotating_fan_ring(palette, leds_per_fan, rot_phase);
                let primary = fan_led_colors.first().copied().unwrap_or(palette[0]);
                EffectFrame {
                    primary_color: primary,
                    zone_colors: Vec::new(),
                    fan_led_colors,
                    brightness: bri,
                }
            } else {
                EffectFrame {
                    primary_color: palette[0],
                    zone_colors: Vec::new(),
                    fan_led_colors: Vec::new(),
                    brightness: bri,
                }
            }
        }
        HardwareMode::Flash => {
            // 1.15s period: bright crisp flash then dark rest; with 2+ colors, rotates on each fan.
            let period = 1.15f32;
            let u = (t / period).fract();
            let factor = if u < 0.22 {
                1.0
            } else if u < 0.34 {
                1.0 - (u - 0.22) / 0.12
            } else {
                0.0
            };
            let bri = ((max_bri as f32) * factor).round().clamp(0.0, 100.0) as u8;
            if palette.len() > 1 {
                let rot_phase = (t / 3.4).rem_euclid(1.0);
                let fan_led_colors = build_rotating_fan_ring(palette, leds_per_fan, rot_phase);
                let primary = fan_led_colors.first().copied().unwrap_or(palette[0]);
                EffectFrame {
                    primary_color: primary,
                    zone_colors: Vec::new(),
                    fan_led_colors,
                    brightness: bri,
                }
            } else {
                EffectFrame {
                    primary_color: palette[0],
                    zone_colors: Vec::new(),
                    fan_led_colors: Vec::new(),
                    brightness: bri,
                }
            }
        }
        HardwareMode::DoubleFlash => {
            // 1.30s period: double pulse then pause; with 2+ colors, rotates on each fan.
            let period = 1.30f32;
            let u = (t / period).fract();
            let factor = if u < 0.11 {
                1.0
            } else if u < 0.20 {
                0.0
            } else if u < 0.31 {
                1.0
            } else if u < 0.39 {
                1.0 - (u - 0.31) / 0.08
            } else {
                0.0
            };
            let bri = ((max_bri as f32) * factor).round().clamp(0.0, 100.0) as u8;
            if palette.len() > 1 {
                let rot_phase = (t / 3.4).rem_euclid(1.0);
                let fan_led_colors = build_rotating_fan_ring(palette, leds_per_fan, rot_phase);
                let primary = fan_led_colors.first().copied().unwrap_or(palette[0]);
                EffectFrame {
                    primary_color: primary,
                    zone_colors: Vec::new(),
                    fan_led_colors,
                    brightness: bri,
                }
            } else {
                EffectFrame {
                    primary_color: palette[0],
                    zone_colors: Vec::new(),
                    fan_led_colors: Vec::new(),
                    brightness: bri,
                }
            }
        }
        HardwareMode::MusicSync => EffectFrame {
            primary_color: palette[0],
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            brightness: max_bri,
        },
    }
}

/// Evaluate one Music Sync frame strictly within the user's chosen `colors` palette.
/// - With 1 color: pulses brightness cleanly from an 8% ambient floor up to `max_brightness`.
/// - With 2+ colors: combines all chosen colors on EVERY individual fan ring (`leds_per_fan`)
///   and rotates them smoothly (accelerating with bass/beats via `rot_phase`) while pulsing
///   brightness to the amplified audio envelope.
pub fn evaluate_music_palette_frame(
    colors: &[Rgb],
    max_brightness: u8,
    level: f32,
    bass: f32,
    beat: f32,
    rot_phase: f32,
    leds_per_fan: usize,
) -> EffectFrame {
    let max_bri = max_brightness.min(100);
    let fallback = [Rgb::WHITE];
    let palette = if colors.is_empty() { &fallback[..] } else { colors };

    let intensity = (level * 0.65 + bass * 0.35 + beat * 0.15).clamp(0.0, 1.0);
    let dynamic_pct = 0.08 + 0.92 * intensity;
    let out_bri = ((max_bri as f32 * dynamic_pct).round() as i32).clamp(0, 100) as u8;

    if palette.len() == 1 {
        return EffectFrame {
            primary_color: palette[0],
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            brightness: out_bri,
        };
    }

    let fan_led_colors = build_rotating_fan_ring(palette, leds_per_fan, rot_phase);
    let primary = fan_led_colors.first().copied().unwrap_or(palette[0]);

    EffectFrame {
        primary_color: primary,
        zone_colors: Vec::new(),
        fan_led_colors,
        brightness: out_bri,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_engine_predicate_offloads_single_color_and_rotates_multi_color() {
        assert!(!mode_uses_software_engine(HardwareMode::Static, 1));
        assert!(mode_uses_software_engine(HardwareMode::Static, 2));
        assert!(!mode_uses_software_engine(HardwareMode::Breathing, 1));
        assert!(mode_uses_software_engine(HardwareMode::Breathing, 2));
        assert!(!mode_uses_software_engine(HardwareMode::Flash, 1));
        assert!(mode_uses_software_engine(HardwareMode::Flash, 2));
        assert!(!mode_uses_software_engine(HardwareMode::DoubleFlash, 1));
        assert!(mode_uses_software_engine(HardwareMode::DoubleFlash, 3));
        assert!(mode_uses_software_engine(HardwareMode::ColorCycle, 1));
        assert!(mode_uses_software_engine(HardwareMode::Wave, 2));
        assert!(mode_uses_software_engine(HardwareMode::MusicSync, 1));
    }

    #[test]
    fn static_two_color_combines_and_rotates_on_each_fan_without_splitting_headers() {
        let red = Rgb::new(255, 0, 0);
        let blue = Rgb::new(0, 0, 255);
        let pal = [red, blue];

        let f0 = evaluate_effect_frame(HardwareMode::Static, &pal, 0.0, 90, 12);
        let f1 = evaluate_effect_frame(HardwareMode::Static, &pal, 0.8, 90, 12);

        assert!(f0.zone_colors.is_empty());
        assert_eq!(f0.fan_led_colors.len(), 12);
        assert_eq!(f0.fan_led_colors[0], red);
        assert_eq!(f0.fan_led_colors[6], blue);
        assert!(f0.fan_led_colors.iter().all(|c| c.g == 0));
        // Ring rotates over time
        assert_ne!(f0.fan_led_colors, f1.fan_led_colors);
    }

    #[test]
    fn color_cycle_and_wave_stay_strictly_within_user_palette() {
        let red = Rgb::new(255, 0, 0);
        let blue = Rgb::new(0, 0, 255);
        let pal = [red, blue];

        for step in 0..24 {
            let f = evaluate_effect_frame(
                HardwareMode::ColorCycle,
                &pal,
                step as f32 * 0.25,
                80,
                12,
            );
            assert_eq!(f.primary_color.g, 0);
            assert_eq!(f.brightness, 80);
            assert!(f.fan_led_colors.is_empty());
        }

        let w = evaluate_effect_frame(HardwareMode::Wave, &pal, 0.5, 90, 8);
        assert!(w.zone_colors.is_empty());
        assert_eq!(w.fan_led_colors.len(), 8);
        assert!(w.fan_led_colors.iter().all(|c| c.g == 0));
        assert_ne!(w.fan_led_colors[0], w.fan_led_colors[4]);
    }

    #[test]
    fn breathing_two_color_combines_on_fan_and_breathes_brightness() {
        let pal = [Rgb::new(255, 0, 0), Rgb::new(0, 255, 0)];
        let peak = evaluate_effect_frame(HardwareMode::Breathing, &pal, 1.5, 100, 12);
        let trough = evaluate_effect_frame(HardwareMode::Breathing, &pal, 0.0, 100, 12);
        assert_eq!(peak.brightness, 100);
        assert_eq!(trough.brightness, 4);
        assert_eq!(peak.fan_led_colors.len(), 12);
        assert!(peak.zone_colors.is_empty());
        assert!(peak.fan_led_colors.iter().all(|c| c.b == 0));
    }

    #[test]
    fn music_palette_combines_on_each_fan_and_never_leaves_chosen_colors() {
        let pal = [Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)];
        let quiet = evaluate_music_palette_frame(&pal, 80, 0.0, 0.0, 0.0, 0.0, 12);
        assert_eq!(quiet.brightness, 6);
        assert_eq!(quiet.fan_led_colors.len(), 12);
        assert!(quiet.zone_colors.is_empty());

        let loud = evaluate_music_palette_frame(&pal, 80, 1.0, 1.0, 1.0, 0.25, 12);
        assert_eq!(loud.brightness, 80);
        assert_eq!(loud.fan_led_colors.len(), 12);
        assert!(loud.fan_led_colors.iter().all(|c| c.g == 0));
        assert_ne!(quiet.fan_led_colors, loud.fan_led_colors);
    }
}
