pub mod asrock_polychrome_usb;
pub mod asus_aura_usb;
pub mod gigabyte_ite_usb;
pub mod gpu_sync;
pub mod hid_lamparray;
pub mod mock;
pub mod msi_mystic_usb;
pub mod registry;

pub use gpu_sync::{
    apply_to_gpu, detect_gpu_rgb, GpuDeviceInfo, GpuI2cSession, GpuRgbProtocol, GpuZoneWriteMode,
};
pub use mock::MockController;
pub use registry::{
    apply_to_detected, detect_controllers, detect_controllers_from_devices, open_controller,
};
