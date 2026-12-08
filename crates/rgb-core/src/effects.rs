use crate::color::Rgb;
use crate::layout::{
    default_gpu_item, default_item_for_header, sample_item_center_t, sample_item_led_t,
    sample_spatial_sweep_color, sample_spatial_wave_color, spatial_coordinate, LayoutConfig,
    GPU_LAYOUT_ID,
};
use crate::model::{HardwareMode, HeaderConfig, HeaderInfo, HeaderKind};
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
    /// Optional spatially mapped per-header LED strips (keyed by `HeaderInfo::id`).
    /// When populated, drivers render each header's physical position/orientation on the 2D canvas.
    pub header_led_colors: Vec<(String, Vec<Rgb>)>,
    /// Optional spatially mapped GPU zone colors (`len == gpu_zone_count` when active).
    pub gpu_zone_colors: Vec<Rgb>,
    pub brightness: u8,
}

/// Scale wall-clock elapsed time by a per-mode speed percentage (`25..=250`, `100` = unchanged).
pub fn scale_effect_elapsed(elapsed_secs: f32, speed_pct: u16) -> f32 {
    let speed = (speed_pct.clamp(crate::config::MIN_MODE_SPEED, crate::config::MAX_MODE_SPEED)
        as f32)
        / (crate::config::DEFAULT_MODE_SPEED as f32);
    elapsed_secs.max(0.0) * speed
}

/// Round a continuous level to `u8` with temporal dither so slow fades do not sit on one
/// integer for hundreds of milliseconds then jump. `phase` should advance with the engine tick
/// (e.g. milliseconds of effect time). Does not invent colours — only picks floor vs ceil.
pub fn dither_u8(value: f32, phase: u32) -> u8 {
    let v = value.clamp(0.0, 255.0);
    let lo = v.floor();
    let frac = v - lo;
    if frac <= 1e-6 {
        return lo as u8;
    }
    if frac >= 1.0 - 1e-6 {
        return lo.ceil().min(255.0) as u8;
    }
    // Ordered dither from a cheap hash of the phase — stable within a tick, mixes across ticks.
    let hash = phase.wrapping_mul(2654435761) ^ (phase >> 16);
    let threshold = (hash & 0xFF) as f32 / 255.0;
    if frac > threshold {
        ((lo as u8).saturating_add(1)).min(255)
    } else {
        lo as u8
    }
}

/// Returns `true` when `mode` with `palette_len` chosen colors should run through the
/// lightweight software effect engine instead of single-color MCU offload.
///
/// Animated modes and multi-color `Static` use the software engine so colors render identically
/// across motherboard headers and GPU on one synchronized clock without controller-specific quirks.
pub const fn mode_uses_software_engine(mode: HardwareMode, palette_len: usize) -> bool {
    match mode {
        HardwareMode::Off => false,
        HardwareMode::Static => palette_len > 1,
        HardwareMode::Breathing
        | HardwareMode::Wave
        | HardwareMode::Sweep
        | HardwareMode::MusicSync
        | HardwareMode::Cycle
        | HardwareMode::Comet => true,
    }
}

/// Returns `true` when `mode` evaluates per-device/per-LED positions using the 2D spatial layout.
pub const fn mode_uses_spatial_layout(mode: HardwareMode) -> bool {
    matches!(mode, HardwareMode::Wave | HardwareMode::Sweep)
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

    let mut frame = match mode {
        HardwareMode::Off => EffectFrame {
            primary_color: Rgb::BLACK,
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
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
                    header_led_colors: Vec::new(),
                    gpu_zone_colors: Vec::new(),
                    brightness: max_bri,
                }
            } else {
                EffectFrame {
                    primary_color: palette[0],
                    zone_colors: Vec::new(),
                    fan_led_colors: Vec::new(),
                    header_led_colors: Vec::new(),
                    gpu_zone_colors: Vec::new(),
                    brightness: max_bri,
                }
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
                header_led_colors: Vec::new(),
                gpu_zone_colors: Vec::new(),
                brightness: max_bri,
            }
        }
        HardwareMode::Sweep => {
            let cycles = t / 2.0;
            let n = leds_per_fan.clamp(2, 128);
            let mut fan_led_colors = Vec::with_capacity(n);
            for i in 0..n {
                let spatial_t = if n <= 1 {
                    0.5
                } else {
                    i as f32 / (n - 1) as f32
                };
                fan_led_colors.push(sample_spatial_sweep_color(palette, spatial_t, cycles));
            }
            let primary = sample_spatial_sweep_color(palette, 0.5, cycles);
            EffectFrame {
                primary_color: primary,
                zone_colors: Vec::new(),
                fan_led_colors,
                header_led_colors: Vec::new(),
                gpu_zone_colors: Vec::new(),
                brightness: max_bri,
            }
        }
        HardwareMode::Breathing => {
            // Smooth 3.0s cosine breath; with 2+ colors, smoothly rotates around every fan ring.
            // Floor 8% matches Music Sync ambient so gamma+remnant guard does not hold black for
            // a long stretch then jump to the first visible multi-channel level.
            let breath_period = 3.0f32;
            let u = (t / breath_period).fract();
            let intensity = 0.5 * (1.0 - (u * TAU).cos());
            let factor = 0.08 + 0.92 * intensity;
            let bri_f = (max_bri as f32) * factor;
            let phase = (t * 1000.0).floor() as u32;
            let bri = dither_u8(bri_f, phase).min(100);
            if palette.len() > 1 {
                let rot_phase = (t / 4.2).rem_euclid(1.0);
                let fan_led_colors = build_rotating_fan_ring(palette, leds_per_fan, rot_phase);
                let primary = fan_led_colors.first().copied().unwrap_or(palette[0]);
                EffectFrame {
                    primary_color: primary,
                    zone_colors: Vec::new(),
                    fan_led_colors,
                    header_led_colors: Vec::new(),
                    gpu_zone_colors: Vec::new(),
                    brightness: bri,
                }
            } else {
                EffectFrame {
                    primary_color: palette[0],
                    zone_colors: Vec::new(),
                    fan_led_colors: Vec::new(),
                    header_led_colors: Vec::new(),
                    gpu_zone_colors: Vec::new(),
                    brightness: bri,
                }
            }
        }
        HardwareMode::MusicSync => EffectFrame {
            primary_color: palette[0],
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            brightness: max_bri,
        },
        HardwareMode::Cycle => {
            // Whole strip one colour, smoothly cross-fading through the mode palette.
            let period = (palette.len().max(1) as f32) * 2.4;
            let phase = (t / period).rem_euclid(1.0);
            let primary = Rgb::sample_palette(palette, phase);
            EffectFrame {
                primary_color: primary,
                zone_colors: Vec::new(),
                fan_led_colors: Vec::new(),
                header_led_colors: Vec::new(),
                gpu_zone_colors: Vec::new(),
                brightness: max_bri,
            }
        }
        HardwareMode::Comet => {
            // Bright head + fading trail chasing around each fan ring.
            let n = leds_per_fan.clamp(2, 128);
            let head = (t / 1.8).rem_euclid(1.0);
            let head_color = palette[0];
            let trail_color = if palette.len() > 1 {
                palette[1]
            } else {
                head_color
            };
            let trail_len = 0.38f32;
            let mut fan_led_colors = Vec::with_capacity(n);
            for i in 0..n {
                let led_t = i as f32 / n as f32;
                let dist = (head - led_t).rem_euclid(1.0);
                let led = if dist < trail_len {
                    let u = 1.0 - dist / trail_len;
                    let intensity = (u * u).clamp(0.0, 1.0);
                    let mixed = head_color.lerp(trail_color, 1.0 - intensity);
                    // Trail floor stays high enough that scale_gamma keeps proportion;
                    // remnant guard still blacks any single-channel collapse.
                    mixed.scale_gamma((8.0 + 92.0 * intensity).round() as u8)
                } else {
                    // Background between head/trail is truly off — never a dim floor
                    // that gamma-rounds warm colours to a red (1,0,0) remnant.
                    Rgb::BLACK
                };
                fan_led_colors.push(led);
            }
            // 12V / primary follows LED 0 — pulses as the head sweeps past.
            let primary = fan_led_colors.first().copied().unwrap_or(head_color);
            EffectFrame {
                primary_color: primary,
                zone_colors: Vec::new(),
                fan_led_colors,
                header_led_colors: Vec::new(),
                gpu_zone_colors: Vec::new(),
                brightness: max_bri,
            }
        }
    };
    hold_gpu_on_first_swatch(&mut frame, palette);
    frame
}

/// With 2+ swatches the GPU stays on colour 1 (steady). Motherboard headers keep the
/// full animated palette. Empty `gpu_zone_colors` still resolves to colour 1 via modulo
/// once a single slot is filled.
fn hold_gpu_on_first_swatch(frame: &mut EffectFrame, palette: &[Rgb]) {
    if palette.len() < 2 {
        return;
    }
    let c = palette[0];
    if frame.gpu_zone_colors.is_empty() {
        frame.gpu_zone_colors.push(c);
    } else {
        for z in &mut frame.gpu_zone_colors {
            *z = c;
        }
    }
}

/// Evaluate one animation frame using the 2D custom layout canvas for spatial modes
/// (`Wave` and `Sweep`) so sweeps and waves travel across every header and synced
/// GPU in the physical direction configured on the Position tab.
///
/// Non-spatial modes delegate directly to [`evaluate_effect_frame`] with zero overhead.
pub fn evaluate_spatial_effect_frame(
    mode: HardwareMode,
    colors: &[Rgb],
    elapsed_secs: f32,
    max_brightness: u8,
    leds_per_fan: usize,
    layout: &LayoutConfig,
    headers: &[HeaderInfo],
    header_configs: &[HeaderConfig],
    gpu_zone_count: usize,
) -> EffectFrame {
    if !mode_uses_spatial_layout(mode) || (headers.is_empty() && gpu_zone_count == 0) {
        return evaluate_effect_frame(mode, colors, elapsed_secs, max_brightness, leds_per_fan);
    }

    let max_bri = max_brightness.min(100);
    let fallback = [Rgb::WHITE];
    let palette = if colors.is_empty() { &fallback[..] } else { colors };
    let t = elapsed_secs.max(0.0);
    let dir = layout.sweep_direction;

    let sample_at = |spatial_t: f32| -> Rgb {
        match mode {
            HardwareMode::Wave => {
                let wave_period = (palette.len().max(2) as f32) * 1.4;
                let time_phase = (t / wave_period).rem_euclid(1.0);
                sample_spatial_wave_color(palette, spatial_t, time_phase)
            }
            HardwareMode::Sweep => {
                let cycles = t / 2.0;
                sample_spatial_sweep_color(palette, spatial_t, cycles)
            }
            _ => palette[0],
        }
    };

    let mut header_led_colors = Vec::with_capacity(headers.len());
    for (idx, h) in headers.iter().enumerate() {
        let cfg = header_configs.iter().find(|c| c.id == h.id);
        let group: Vec<crate::layout::LayoutItem> = {
            let items = layout.items_for_header(&h.id);
            if items.is_empty() {
                vec![default_item_for_header(
                    h,
                    cfg.and_then(|c| c.custom_name.as_deref()),
                    idx,
                )]
            } else {
                items.into_iter().cloned().collect()
            }
        };

        if h.kind == HeaderKind::Argb5V {
            let led_count = cfg
                .map(|c| c.led_count.clamp(1, h.max_led_count.max(1)))
                .unwrap_or(h.default_led_count.max(1)) as usize;
            let mut strip = Vec::with_capacity(led_count);
            if group.len() == 1 {
                let item = &group[0];
                for led_idx in 0..led_count {
                    let spatial_t = sample_item_led_t(item, led_idx, led_count, dir);
                    strip.push(sample_at(spatial_t));
                }
            } else {
                // Distribute the header's LEDs proportionally across all fan-hub groups linked
                // to this physical header (weighted by each placed group's fan count).
                let total_weight: usize = group
                    .iter()
                    .map(|it| it.effective_fan_count() as usize)
                    .sum::<usize>()
                    .max(1);
                let mut assigned = 0usize;
                for (gi, item) in group.iter().enumerate() {
                    let share = if gi + 1 == group.len() {
                        led_count.saturating_sub(assigned)
                    } else {
                        let w = item.effective_fan_count() as usize;
                        ((led_count * w) / total_weight).max(1).min(led_count.saturating_sub(assigned))
                    };
                    for local_idx in 0..share {
                        let spatial_t = sample_item_led_t(item, local_idx, share.max(1), dir);
                        strip.push(sample_at(spatial_t));
                    }
                    assigned += share;
                }
                while strip.len() < led_count {
                    let spatial_t = sample_item_center_t(&group[0], dir);
                    strip.push(sample_at(spatial_t));
                }
            }
            header_led_colors.push((h.id.clone(), strip));
        } else {
            let spatial_t = sample_item_center_t(&group[0], dir);
            header_led_colors.push((h.id.clone(), vec![sample_at(spatial_t)]));
        }
    }

    let mut gpu_zone_colors = Vec::new();
    if gpu_zone_count > 0 {
        if palette.len() >= 2 {
            // Multi-colour: GPU holds the first swatch only (steady). Motherboard headers
            // keep the full spatial palette/animation below.
            gpu_zone_colors.resize(gpu_zone_count, palette[0]);
        } else {
            let gpu_item = layout
                .item(GPU_LAYOUT_ID)
                .cloned()
                .unwrap_or_else(default_gpu_item);
            gpu_zone_colors.reserve(gpu_zone_count);
            for z in 0..gpu_zone_count {
                let spatial_t = sample_item_led_t(&gpu_item, z, gpu_zone_count, dir);
                gpu_zone_colors.push(sample_at(spatial_t));
            }
        }
    }

    let center_t = spatial_coordinate(0.5, 0.5, dir);
    let primary_color = sample_at(center_t);

    let mut frame = EffectFrame {
        primary_color,
        zone_colors: Vec::new(),
        fan_led_colors: Vec::new(),
        header_led_colors,
        gpu_zone_colors,
        brightness: max_bri,
    };
    hold_gpu_on_first_swatch(&mut frame, palette);
    frame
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
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            brightness: out_bri,
        };
    }

    let fan_led_colors = build_rotating_fan_ring(palette, leds_per_fan, rot_phase);
    let primary = fan_led_colors.first().copied().unwrap_or(palette[0]);

    let mut frame = EffectFrame {
        primary_color: primary,
        zone_colors: Vec::new(),
        fan_led_colors,
        header_led_colors: Vec::new(),
        gpu_zone_colors: Vec::new(),
        brightness: out_bri,
    };
    hold_gpu_on_first_swatch(&mut frame, palette);
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_engine_predicate_offloads_single_color_and_rotates_multi_color() {
        assert!(!mode_uses_software_engine(HardwareMode::Static, 1));
        assert!(mode_uses_software_engine(HardwareMode::Static, 2));
        assert!(mode_uses_software_engine(HardwareMode::Breathing, 1));
        assert!(mode_uses_software_engine(HardwareMode::Breathing, 2));
        assert!(mode_uses_software_engine(HardwareMode::Wave, 2));
        assert!(mode_uses_software_engine(HardwareMode::Sweep, 1));
        assert!(mode_uses_software_engine(HardwareMode::MusicSync, 1));
        assert!(mode_uses_software_engine(HardwareMode::Cycle, 1));
        assert!(mode_uses_software_engine(HardwareMode::Comet, 2));
        assert!(mode_uses_spatial_layout(HardwareMode::Wave));
        assert!(mode_uses_spatial_layout(HardwareMode::Sweep));
        assert!(!mode_uses_spatial_layout(HardwareMode::Static));
        assert!(!mode_uses_spatial_layout(HardwareMode::Breathing));
        assert!(!mode_uses_spatial_layout(HardwareMode::Cycle));
        assert!(!mode_uses_spatial_layout(HardwareMode::Comet));
    }

    #[test]
    fn three_colour_cycle_and_music_hold_gpu_on_colour_one() {
        let c1 = Rgb::new(0xE3, 0xBA, 0x7D);
        let c2 = Rgb::new(255, 0, 0);
        let c3 = Rgb::new(0, 80, 255);
        let pal = [c1, c2, c3];
        for t in [0.0, 1.2, 2.4, 4.8] {
            let f = evaluate_effect_frame(HardwareMode::Cycle, &pal, t, 100, 12);
            assert_eq!(f.gpu_zone_colors.first().copied(), Some(c1));
            assert!(f.gpu_zone_colors.iter().all(|c| *c == c1));
        }
        let comet = evaluate_effect_frame(HardwareMode::Comet, &pal, 0.9, 100, 16);
        assert!(comet.gpu_zone_colors.iter().all(|c| *c == c1));
        let music = evaluate_music_palette_frame(&pal, 100, 0.8, 0.4, 0.2, 0.3, 12);
        assert!(!music.gpu_zone_colors.is_empty());
        assert!(music.gpu_zone_colors.iter().all(|c| *c == c1));
        assert!(
            music.fan_led_colors.iter().any(|c| *c != c1),
            "fans still use the full palette"
        );
    }

    #[test]
    fn cycle_crossfades_through_palette_as_a_solid_colour() {
        let pal = [Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)];
        let a = evaluate_effect_frame(HardwareMode::Cycle, &pal, 0.0, 100, 12);
        let b = evaluate_effect_frame(HardwareMode::Cycle, &pal, 2.4, 100, 12);
        assert!(a.fan_led_colors.is_empty());
        assert_eq!(a.primary_color, pal[0]);
        assert_eq!(b.primary_color, pal[1]);
        let doubled = evaluate_effect_frame(
            HardwareMode::Cycle,
            &pal,
            scale_effect_elapsed(1.2, 200),
            100,
            12,
        );
        assert_eq!(doubled.primary_color, pal[1]);
    }

    #[test]
    fn comet_has_a_bright_head_and_dim_trail() {
        let pal = [Rgb::new(255, 128, 0)];
        let f = evaluate_effect_frame(HardwareMode::Comet, &pal, 0.0, 100, 16);
        assert_eq!(f.fan_led_colors.len(), 16);
        let lum = |c: Rgb| u16::from(c.r) + u16::from(c.g) + u16::from(c.b);
        let max_l = f.fan_led_colors.iter().copied().map(lum).max().unwrap();
        let min_l = f.fan_led_colors.iter().copied().map(lum).min().unwrap();
        assert!(max_l > min_l * 3, "head should outshine the trail ({max_l} vs {min_l})");
        assert_eq!(min_l, 0, "background LEDs between the trail must be truly off");
    }

    #[test]
    fn comet_background_is_black_not_a_red_remnant() {
        let peach = Rgb::new(0xFF, 0xD1, 0x8D);
        let orange = Rgb::new(0xFF, 0x6B, 0x00);
        let pals: [&[Rgb]; 3] = [
            &[peach],
            &[orange],
            &[peach, Rgb::new(0, 80, 255)],
        ];
        for pal in pals {
            for step in 0..12 {
                let f = evaluate_effect_frame(
                    HardwareMode::Comet,
                    pal,
                    step as f32 * 0.15,
                    100,
                    16,
                );
                assert!(
                    f.fan_led_colors.iter().any(|c| *c == Rgb::BLACK),
                    "comet must keep true-off background LEDs"
                );
                for c in &f.fan_led_colors {
                    let n = u8::from(c.r > 0) + u8::from(c.g > 0) + u8::from(c.b > 0);
                    assert!(
                        !(n == 1 && c.r > 0 && c.g == 0 && c.b == 0),
                        "comet must not emit red remnant {c}"
                    );
                }
            }
        }
    }

    #[test]
    fn spatial_wave_and_sweep_follow_physical_canvas_positions() {
        use crate::layout::{LayoutConfig, LayoutItem, LayoutItemKind, SweepDirection};

        let headers = vec![
            HeaderInfo {
                id: "left".into(),
                name: "Left".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 8,
                max_led_count: 64,
            },
            HeaderInfo {
                id: "right".into(),
                name: "Right".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 8,
                max_led_count: 64,
            },
            HeaderInfo {
                id: "led_c1".into(),
                name: "12V".into(),
                kind: HeaderKind::Rgb12V,
                default_led_count: 1,
                max_led_count: 1,
            },
        ];
        let header_cfgs = vec![
            HeaderConfig {
                id: "left".into(),
                custom_name: None,
                enabled: true,
                color_override: None,
                led_count: 8,
                channel_order: crate::color::ChannelOrder::Rgb,
            },
            HeaderConfig {
                id: "right".into(),
                custom_name: None,
                enabled: true,
                color_override: None,
                led_count: 8,
                channel_order: crate::color::ChannelOrder::Rgb,
            },
            HeaderConfig {
                id: "led_c1".into(),
                custom_name: None,
                enabled: true,
                color_override: None,
                led_count: 1,
                channel_order: crate::color::ChannelOrder::Rgb,
            },
        ];
        let layout = LayoutConfig {
            sweep_direction: SweepDirection::LeftToRight,
            items: vec![
                LayoutItem::new("left", 0.15, 0.5, LayoutItemKind::Strip, 0, false),
                LayoutItem::new("right", 0.85, 0.5, LayoutItemKind::Strip, 0, false),
                LayoutItem::new("led_c1", 0.5, 0.5, LayoutItemKind::Fan, 0, false),
                LayoutItem::new(GPU_LAYOUT_ID, 0.5, 0.7, LayoutItemKind::Gpu, 0, false),
            ],
        };
        let pal = [Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)];

        // In Sweep mode at t = 0.4s (cycles = 0.2 -> front at x = 0.2), left is already swept
        // to the incoming color while right is still on the previous color.
        let sweep = evaluate_spatial_effect_frame(
            HardwareMode::Sweep,
            &pal,
            0.4,
            100,
            8,
            &layout,
            &headers,
            &header_cfgs,
            6,
        );
        assert_eq!(sweep.header_led_colors.len(), 3);
        assert_eq!(sweep.header_led_colors[0].1.len(), 8);
        assert_eq!(sweep.header_led_colors[1].1.len(), 8);
        assert_eq!(sweep.header_led_colors[2].1.len(), 1);
        assert_eq!(sweep.gpu_zone_colors.len(), 6);
        // 2+ colours: GPU stays on first swatch only; headers still sweep the full palette.
        assert!(sweep.gpu_zone_colors.iter().all(|c| *c == pal[0]));
        assert_ne!(sweep.header_led_colors[0].1[0], sweep.header_led_colors[1].1[7]);
        assert!(sweep.header_led_colors[0].1[0].b > sweep.header_led_colors[1].1[7].b);

        // Moving left and right vertically and switching to TopToBottom changes the ordering.
        let vertical_layout = LayoutConfig {
            sweep_direction: SweepDirection::TopToBottom,
            items: vec![
                LayoutItem::new("left", 0.5, 0.85, LayoutItemKind::Strip, 0, false),
                LayoutItem::new("right", 0.5, 0.15, LayoutItemKind::Strip, 0, false),
                LayoutItem::new("led_c1", 0.5, 0.5, LayoutItemKind::Fan, 0, false),
                LayoutItem::new(GPU_LAYOUT_ID, 0.5, 0.65, LayoutItemKind::Gpu, 0, false),
            ],
        };
        let sweep_tb = evaluate_spatial_effect_frame(
            HardwareMode::Sweep,
            &pal,
            0.4,
            100,
            8,
            &vertical_layout,
            &headers,
            &header_cfgs,
            6,
        );
        // Now "right" is at y=0.15 (top) so it receives the incoming blue first!
        assert!(sweep_tb.header_led_colors[1].1[0].b > sweep_tb.header_led_colors[0].1[0].b);
    }

    #[test]
    fn multi_colour_spatial_modes_hold_gpu_on_first_swatch_only() {
        use crate::layout::{LayoutConfig, LayoutItem, LayoutItemKind, SweepDirection};

        let red = Rgb::new(255, 0, 0);
        let blue = Rgb::new(0, 0, 255);
        let pal = [red, blue];
        let headers = vec![HeaderInfo {
            id: "d_led1".into(),
            name: "ARGB".into(),
            kind: HeaderKind::Argb5V,
            default_led_count: 8,
            max_led_count: 256,
        }];
        let header_cfgs = vec![HeaderConfig {
            id: "d_led1".into(),
            custom_name: None,
            enabled: true,
            color_override: None,
            led_count: 8,
            channel_order: crate::color::ChannelOrder::Rgb,
        }];
        let layout = LayoutConfig {
            sweep_direction: SweepDirection::LeftToRight,
            items: vec![
                LayoutItem::new("d_led1", 0.2, 0.5, LayoutItemKind::Strip, 0, false),
                LayoutItem::new(GPU_LAYOUT_ID, 0.8, 0.5, LayoutItemKind::Gpu, 0, false),
            ],
        };
        for mode in [HardwareMode::Wave, HardwareMode::Sweep] {
            let a = evaluate_spatial_effect_frame(
                mode, &pal, 0.2, 100, 8, &layout, &headers, &header_cfgs, 4,
            );
            let b = evaluate_spatial_effect_frame(
                mode, &pal, 1.6, 100, 8, &layout, &headers, &header_cfgs, 4,
            );
            assert!(a.gpu_zone_colors.iter().all(|c| *c == red));
            assert!(b.gpu_zone_colors.iter().all(|c| *c == red));
            // Headers still animate / differ across time.
            assert_ne!(a.header_led_colors, b.header_led_colors);
        }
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
    fn sweep_and_wave_stay_strictly_within_user_palette() {
        let red = Rgb::new(255, 0, 0);
        let blue = Rgb::new(0, 0, 255);
        let pal = [red, blue];

        for step in 0..24 {
            let f = evaluate_effect_frame(
                HardwareMode::Sweep,
                &pal,
                step as f32 * 0.25,
                80,
                12,
            );
            assert_eq!(f.primary_color.g, 0);
            assert_eq!(f.brightness, 80);
            assert_eq!(f.fan_led_colors.len(), 12);
            assert!(f.fan_led_colors.iter().all(|c| c.g == 0));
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
        assert_eq!(trough.brightness, 8);
        assert_eq!(peak.fan_led_colors.len(), 12);
        assert!(peak.zone_colors.is_empty());
        assert!(peak.fan_led_colors.iter().all(|c| c.b == 0));
    }

    #[test]
    fn dither_u8_picks_floor_or_ceil_only() {
        for phase in 0..64u32 {
            let d = dither_u8(10.35, phase);
            assert!(d == 10 || d == 11, "phase {phase} -> {d}");
        }
        assert_eq!(dither_u8(10.0, 0), 10);
        assert_eq!(dither_u8(0.0, 99), 0);
    }

    #[test]
    fn breathing_slow_fade_visits_many_brightness_steps() {
        // One breath at 0.25× is 12 s of wall time; sample like the engine (45 ms ticks).
        let pal = [Rgb::new(0xFF, 0xD1, 0x8D)];
        let mut bri_levels = std::collections::BTreeSet::new();
        let mut max_step = 0u8;
        let mut prev: Option<u8> = None;
        let mut wall = 0.0_f32;
        while wall < 12.0 {
            let f = evaluate_effect_frame(
                HardwareMode::Breathing,
                &pal,
                scale_effect_elapsed(wall, 25),
                100,
                12,
            );
            bri_levels.insert(f.brightness);
            if let Some(p) = prev {
                max_step = max_step.max(p.abs_diff(f.brightness));
            }
            prev = Some(f.brightness);
            wall += 0.045;
        }
        assert!(
            bri_levels.len() >= 40,
            "expected a dense brightness ramp, got {}",
            bri_levels.len()
        );
        assert!(
            max_step <= 3,
            "adjacent 45 ms samples should not jump more than a few brightness steps (got {max_step})"
        );
        assert!(bri_levels.contains(&8) || bri_levels.iter().any(|&b| b <= 10));
        assert!(bri_levels.contains(&100) || bri_levels.iter().any(|&b| b >= 95));
    }

    #[test]
    fn breathing_single_color_preserves_white_and_primaries_across_cycle() {
        for color in [
            Rgb::WHITE,
            Rgb::new(255, 0, 0),
            Rgb::new(0, 255, 0),
            Rgb::new(0, 0, 255),
            Rgb::new(0xCE, 0xA9, 0x72),
        ] {
            let pal = [color];
            let peak = evaluate_effect_frame(HardwareMode::Breathing, &pal, 1.5, 100, 8);
            assert_eq!(peak.primary_color, color);
            assert_eq!(peak.brightness, 100);
            assert!(peak.fan_led_colors.is_empty());

            // Verify gamma-scaled output stays neutral for White (R == G == B) throughout the cycle.
            for step in 0..12 {
                let t = step as f32 * 0.25;
                let frame = evaluate_effect_frame(HardwareMode::Breathing, &pal, t, 100, 8);
                assert_eq!(frame.primary_color, color);
                let scaled = frame.primary_color.scale_gamma(frame.brightness);
                if color == Rgb::WHITE {
                    assert_eq!(scaled.r, scaled.g);
                    assert_eq!(scaled.g, scaled.b);
                } else if color == Rgb::new(255, 0, 0) {
                    assert_eq!(scaled.g, 0);
                    assert_eq!(scaled.b, 0);
                } else if color == Rgb::new(0, 255, 0) {
                    assert_eq!(scaled.r, 0);
                    assert_eq!(scaled.b, 0);
                } else if color == Rgb::new(0, 0, 255) {
                    assert_eq!(scaled.r, 0);
                    assert_eq!(scaled.g, 0);
                }
            }
        }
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
