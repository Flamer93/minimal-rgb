use rgb_core::{
    ApplyRequest, Controller, ControllerInfo, DriverError, HardwareMode, HeaderInfo, HeaderKind,
    Vendor,
};

/// Virtual motherboard RGB controller for deterministic UI/CLI testing (`--mock`).
pub struct MockController {
    info: ControllerInfo,
    pub last_request: Option<ApplyRequest>,
}

impl Default for MockController {
    fn default() -> Self {
        Self::new()
    }
}

impl MockController {
    pub fn new() -> Self {
        Self {
            info: ControllerInfo {
                vendor: Vendor::Mock,
                name: "Mock Motherboard RGB".into(),
                vid: 0x0000,
                pid: 0x0000,
                device_path: "mock://motherboard".into(),
                headers: vec![
                    HeaderInfo {
                        id: "argb1".into(),
                        name: "5V ARGB 1".into(),
                        kind: HeaderKind::Argb5V,
                        default_led_count: 60,
                        max_led_count: 256,
                    },
                    HeaderInfo {
                        id: "argb2".into(),
                        name: "5V ARGB 2".into(),
                        kind: HeaderKind::Argb5V,
                        default_led_count: 60,
                        max_led_count: 256,
                    },
                    HeaderInfo {
                        id: "rgb1".into(),
                        name: "12V RGB 1".into(),
                        kind: HeaderKind::Rgb12V,
                        default_led_count: 1,
                        max_led_count: 1,
                    },
                ],
                supported_modes: vec![
                    HardwareMode::Static,
                    HardwareMode::Breathing,
                    HardwareMode::Flash,
                    HardwareMode::DoubleFlash,
                    HardwareMode::ColorCycle,
                    HardwareMode::Wave,
                    HardwareMode::Sweep,
                    HardwareMode::MusicSync,
                ],
                supports_flash_save: true,
            },
            last_request: None,
        }
    }
}

impl Controller for MockController {
    fn info(&self) -> &ControllerInfo {
        &self.info
    }

    fn apply(&mut self, request: &ApplyRequest) -> Result<(), DriverError> {
        self.last_request = Some(request.clone());
        Ok(())
    }
}
