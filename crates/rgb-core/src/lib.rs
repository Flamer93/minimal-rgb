pub mod color;
pub mod config;
pub mod effects;
pub mod layout;
pub mod model;
pub mod traits;

pub use color::{ChannelOrder, Hsv, Rgb, PRESET_SWATCH_COUNT, PRESET_SWATCHES};
pub use config::{
    AppConfig, ModePalette, ThemePreference, CUSTOM_COLOR_SLOTS, DEFAULT_ACCENT_COLOR,
    DEFAULT_LEDS_PER_FAN, DEFAULT_MODE_SPEED, DEFAULT_MUSIC_GAIN, MAX_LEDS_PER_FAN, MAX_MODE_COLORS,
    MAX_MODE_SPEED, MAX_MUSIC_GAIN, MIN_LEDS_PER_FAN, MIN_MODE_SPEED, MIN_MUSIC_GAIN,
};
pub use effects::{
    build_rotating_fan_ring, evaluate_effect_frame, evaluate_music_palette_frame,
    evaluate_spatial_effect_frame, mode_uses_software_engine, mode_uses_spatial_layout,
    scale_effect_elapsed,
    EffectFrame,
};
pub use layout::{
    clamp_fan_count, default_gpu_item, default_item_for_header, item_axis_vector,
    normalize_rotation, quantize_coord, quantize_scale, sample_fan_center_position,
    sample_fan_center_t, sample_item_center_t, sample_item_led_t, sample_led_position,
    sample_spatial_sweep_color, sample_spatial_wave_color, spatial_coordinate, LayoutConfig,
    LayoutItem, LayoutItemKind, RemoveOneFan, SweepDirection, DEFAULT_LAYOUT_SCALE, GPU_LAYOUT_ID,
    MAX_LAYOUT_FAN_COUNT, MAX_LAYOUT_SCALE, MIN_LAYOUT_FAN_COUNT, MIN_LAYOUT_SCALE,
};
pub use model::{
    ApplyRequest, ControllerInfo, DetectedController, HardwareMode, HeaderConfig, HeaderInfo,
    HeaderKind, Vendor,
};
pub use traits::{Controller, DriverError, HidDeviceInfo, HidTransport};
