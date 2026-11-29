pub mod audio;
pub mod conflicts;
pub mod install;
pub mod single_instance;
pub mod smbios;
pub mod startup;

pub use audio::{compute_music_sync_frame, AudioEnergy, WasapiLoopback};
pub use conflicts::{detect_conflicts, ConflictReport};
pub use install::{
    install_windows_app, installed_exe_path, place_tray_icon_in_overflow, start_menu_shortcut_path,
    uninstall_windows_app, InstallResult, APP_DISPLAY_NAME, APP_USER_MODEL_ID,
};
pub use single_instance::InstanceGuard;
pub use smbios::{read_motherboard_info, MotherboardInfo};
pub use startup::{is_startup_enabled, set_startup_enabled};
