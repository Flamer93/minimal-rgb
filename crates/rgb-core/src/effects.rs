use crate::color::Rgb;
use crate::model::HardwareMode;
use core::f32::consts::TAU;

/// A single evaluated frame produced by the custom-color software effect engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectFrame {
    pub primary_color: Rgb,
    pub zone_colors: Vec<Rgb>,
    pub brightness: u8,
}

/// Returns `true` when `mode` with `palette_len` chosen colors should run through the
/// lightweight software effect engine instead of single-color or factory-rainbow MCU offload.
pub const fn mode_uses_software_engine(mode: HardwareMode, palette_len: usize) -> bool {
    match mode {
        HardwareMode::Off | HardwareMode::Static => false,
        HardwareMode::ColorCycle | HardwareMode::Wave | HardwareMode::MusicSync => true,
        HardwareMode::Breathing | HardwareMode::Flash | HardwareMode::DoubleFlash => {
            palette_len > 1
        }
    }
}

/// Evaluate one animation frame for non-audio lighting modes using strictly `colors`.
pub fn evaluate_effect_frame(
    mode: HardwareMode,
    colors: &[Rgb],
    elapsed_secs: f32,
    max_brightness: u8,
    zone_count: usize,
) -> EffectFrame {
    let max_bri = max_brightness.min(100);
    let zones = zone_count.max(1);
    let fallback = [Rgb::WHITE];
    let palette = if colors.is_empty() { &fallback[..] } else { colors };
    let t = elapsed_secs.max(0.0);

    match mode {
        HardwareMode::Off => EffectFrame {
            primary_color: Rgb::BLACK,
            zone_colors: Vec::new(),
            brightness: 0,
        },
        HardwareMode::Static => {
            let zone_colors = if palette.len() > 1 {
                palette.to_vec()
            } else {
                Vec::new()
            };
            EffectFrame {
                primary_color: palette[0],
                zone_colors,
                brightness: max_bri,
            }
        }
        HardwareMode::ColorCycle => {
            let cycle_period = (palette.len().max(2) as f32) * 3.0;
            let phase = (t / cycle_period).rem_euclid(1.0);
            let c = Rgb::sample_palette(palette, phase);
            EffectFrame {
                primary_color: c,
                zone_colors: Vec::new(),
                brightness: max_bri,
            }
        }
        HardwareMode::Wave => {
            let wave_period = (palette.len().max(2) as f32) * 2.2;
            let base_phase = (t / wave_period).rem_euclid(1.0);
            let mut zone_colors = Vec::with_capacity(zones);
            for z in 0..zones {
                let offset = z as f32 / zones as f32;
                zone_colors.push(Rgb::sample_palette(palette, base_phase + offset));
            }
            let primary = zone_colors[0];
            EffectFrame {
                primary_color: primary,
                zone_colors,
                brightness: max_bri,
            }
        }
        HardwareMode::Breathing => {
            // Smooth 3.0s cosine breath per color, advancing cleanly at the dark trough.
            let breath_period = 3.0f32;
            let cycle_idx = (t / breath_period).floor() as usize;
            let u = (t / breath_period).fract();
            let intensity = 0.5 * (1.0 - (u * TAU).cos());
            // Keep tiny 4% floor at trough so transitions feel silky on LEDs.
            let factor = 0.04 + 0.96 * intensity;
            let bri = ((max_bri as f32) * factor).round().clamp(0.0, 100.0) as u8;
            let c = palette[cycle_idx % palette.len()];
            EffectFrame {
                primary_color: c,
                zone_colors: Vec::new(),
                brightness: bri,
            }
        }
        HardwareMode::Flash => {
            // 1.15s period: bright crisp flash then dark rest, advancing through palette.
            let period = 1.15f32;
            let cycle_idx = (t / period).floor() as usize;
            let u = (t / period).fract();
            let factor = if u < 0.22 {
                1.0
            } else if u < 0.34 {
                1.0 - (u - 0.22) / 0.12
            } else {
                0.0
            };
            let bri = ((max_bri as f32) * factor).round().clamp(0.0, 100.0) as u8;
            let c = palette[cycle_idx % palette.len()];
            EffectFrame {
                primary_color: c,
                zone_colors: Vec::new(),
                brightness: bri,
            }
        }
        HardwareMode::DoubleFlash => {
            // 1.30s period: pulse, brief dark gap, pulse, long pause; cycles through palette.
            let period = 1.30f32;
            let cycle_idx = (t / period).floor() as usize;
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
            let c = palette[cycle_idx % palette.len()];
            EffectFrame {
                primary_color: c,
                zone_colors: Vec::new(),
                brightness: bri,
            }
        }
        HardwareMode::MusicSync => EffectFrame {
            primary_color: palette[0],
            zone_colors: Vec::new(),
            brightness: max_bri,
        },
    }
}

/// Evaluate one Music Sync frame strictly within the user's chosen `colors` palette.
/// - With 1 color: pulses brightness cleanly from a 10% ambient floor up to `max_brightness`.
/// - With 2+ colors: smoothly blends from `colors[beat_step]` at quiet levels toward
///   `colors[beat_step + 1]` on bass/beat peaks, with a subtle spatial accent across zones.
pub fn evaluate_music_palette_frame(
    colors: &[Rgb],
    max_brightness: u8,
    level: f32,
    bass: f32,
    beat: f32,
    beat_step: usize,
    zone_count: usize,
) -> EffectFrame {
    let max_bri = max_brightness.min(100);
    let zones = zone_count.max(1);
    let fallback = [Rgb::WHITE];
    let palette = if colors.is_empty() { &fallback[..] } else { colors };

    let intensity = (level * 0.65 + bass * 0.35).clamp(0.0, 1.0);
    let dynamic_pct = 0.10 + 0.90 * intensity;
    let out_bri = ((max_bri as f32 * dynamic_pct).round() as i32).clamp(0, 100) as u8;

    if palette.len() == 1 {
        return EffectFrame {
            primary_color: palette[0],
            zone_colors: Vec::new(),
            brightness: out_bri,
        };
    }

    let n = palette.len();
    let base_col = palette[beat_step % n];
    let peak_col = palette[(beat_step + 1) % n];
    let blend = (bass * 0.65 + beat * 0.55).clamp(0.0, 1.0);
    let primary = base_col.lerp(peak_col, blend);

    let mut zone_colors = Vec::with_capacity(zones);
    for z in 0..zones {
        // Alternate odd/even zones slightly toward peak/base for a rich dual-color beat reaction.
        let z_blend = if z % 2 == 0 {
            blend
        } else {
            (1.0 - blend * 0.7).clamp(0.0, 1.0)
        };
        zone_colors.push(base_col.lerp(peak_col, z_blend));
    }

    EffectFrame {
        primary_color: primary,
        zone_colors,
        brightness: out_bri,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_engine_predicate_keeps_static_and_single_color_hw_modes_offloaded() {
        assert!(!mode_uses_software_engine(HardwareMode::Static, 1));
        assert!(!mode_uses_software_engine(HardwareMode::Static, 2));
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
    fn color_cycle_and_wave_stay_strictly_within_user_palette() {
        let red = Rgb::new(255, 0, 0);
        let blue = Rgb::new(0, 0, 255);
        let pal = [red, blue];

        // At every point in ColorCycle, green channel must remain 0 (no random rainbow green!).
        for step in 0..24 {
            let f = evaluate_effect_frame(
                HardwareMode::ColorCycle,
                &pal,
                step as f32 * 0.25,
                80,
                11,
            );
            assert_eq!(f.primary_color.g, 0);
            assert_eq!(f.brightness, 80);
        }

        // Wave produces 11 spatially phase-shifted zones, all with g == 0.
        let w = evaluate_effect_frame(HardwareMode::Wave, &pal, 0.5, 90, 11);
        assert_eq!(w.zone_colors.len(), 11);
        assert!(w.zone_colors.iter().all(|c| c.g == 0));
        assert_ne!(w.zone_colors[0], w.zone_colors[5]);
    }

    #[test]
    fn breathing_switches_color_between_cycles() {
        let pal = [Rgb::new(255, 0, 0), Rgb::new(0, 255, 0)];
        let f1 = evaluate_effect_frame(HardwareMode::Breathing, &pal, 1.5, 100, 11);
        let f2 = evaluate_effect_frame(HardwareMode::Breathing, &pal, 4.5, 100, 11);
        assert_eq!(f1.primary_color, pal[0]);
        assert_eq!(f1.brightness, 100);
        assert_eq!(f2.primary_color, pal[1]);
        assert_eq!(f2.brightness, 100);
    }

    #[test]
    fn music_palette_never_leaves_chosen_colors() {
        let pal = [Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)];
        let quiet = evaluate_music_palette_frame(&pal, 80, 0.0, 0.0, 0.0, 0, 6);
        assert_eq!(quiet.primary_color, pal[0]);
        assert_eq!(quiet.brightness, 8);

        let loud = evaluate_music_palette_frame(&pal, 80, 1.0, 1.0, 1.0, 0, 6);
        assert_eq!(loud.primary_color, pal[1]);
        assert_eq!(loud.brightness, 80);
        assert!(loud.zone_colors.iter().all(|c| c.g == 0));
    }
}
