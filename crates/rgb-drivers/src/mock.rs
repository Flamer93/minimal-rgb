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
                // Mirror a common Gigabyte IT5711 set (3× 5V ARGB + 12V) so Position
                // header-list layout is exercised with the same row count as real boards.
                headers: vec![
                    HeaderInfo {
                        id: "d_led1".into(),
                        name: "Bottom".into(),
                        kind: HeaderKind::Argb5V,
                        default_led_count: 100,
                        max_led_count: 256,
                    },
                    HeaderInfo {
                        id: "d_led2".into(),
                        name: "AIO".into(),
                        kind: HeaderKind::Argb5V,
                        default_led_count: 100,
                        max_led_count: 256,
                    },
                    HeaderInfo {
                        id: "d_led3".into(),
                        name: "Top".into(),
                        kind: HeaderKind::Argb5V,
                        default_led_count: 100,
                        max_led_count: 256,
                    },
                    HeaderInfo {
                        id: "led_c1".into(),
                        name: "ALL".into(),
                        kind: HeaderKind::Rgb12V,
                        default_led_count: 1,
                        max_led_count: 1,
                    },
                ],
                supported_modes: vec![
                    HardwareMode::Static,
                    HardwareMode::Breathing,
                    HardwareMode::Wave,
                    HardwareMode::Sweep,
                    HardwareMode::MusicSync,
                    HardwareMode::Cycle,
                    HardwareMode::Rainbow,
                    HardwareMode::Comet,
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
