pub mod color;
pub mod config;
pub mod effects;
pub mod layout;
pub mod model;
pub mod traits;

pub use color::{ChannelOrder, Hsv, Rgb, PRESET_SWATCHES};
pub use config::{
    AppConfig, ModePalette, ThemePreference, CUSTOM_COLOR_SLOTS, DEFAULT_LEDS_PER_FAN,
    DEFAULT_MUSIC_GAIN, MAX_LEDS_PER_FAN, MAX_MODE_COLORS, MAX_MUSIC_GAIN, MIN_LEDS_PER_FAN,
    MIN_MUSIC_GAIN,
};
pub use effects::{
    build_rotating_fan_ring, evaluate_effect_frame, evaluate_music_palette_frame,
    evaluate_spatial_effect_frame, mode_uses_software_engine, mode_uses_spatial_layout,
    EffectFrame,
};
pub use layout::{
    default_gpu_item, default_item_for_header, item_axis_vector, normalize_rotation,
    quantize_coord, sample_item_center_t, sample_item_led_t, sample_led_position,
    sample_spatial_sweep_color, sample_spatial_wave_color, spatial_coordinate, LayoutConfig,
    LayoutItem, LayoutItemKind, SweepDirection, GPU_LAYOUT_ID,
};
pub use model::{
    ApplyRequest, ControllerInfo, DetectedController, HardwareMode, HeaderConfig, HeaderInfo,
    HeaderKind, Vendor,
};
pub use traits::{Controller, DriverError, HidDeviceInfo, HidTransport};
