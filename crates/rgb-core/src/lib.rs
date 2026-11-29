pub mod color;
pub mod config;
pub mod effects;
pub mod model;
pub mod traits;

pub use color::{ChannelOrder, Hsv, Rgb, PRESET_SWATCHES};
pub use config::{AppConfig, ModePalette, ThemePreference, CUSTOM_COLOR_SLOTS, MAX_MODE_COLORS};
pub use effects::{
    evaluate_effect_frame, evaluate_music_palette_frame, mode_uses_software_engine, EffectFrame,
};
pub use model::{
    ApplyRequest, ControllerInfo, DetectedController, HardwareMode, HeaderConfig, HeaderInfo,
    HeaderKind, Vendor,
};
pub use traits::{Controller, DriverError, HidDeviceInfo, HidTransport};
