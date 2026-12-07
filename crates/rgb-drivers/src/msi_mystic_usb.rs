use rgb_core::{
    ApplyRequest, Controller, ControllerInfo, DriverError, HardwareMode, HeaderInfo, HeaderKind,
    HidDeviceInfo, HidTransport, Vendor,
};

pub const MSI_VID: u16 = 0x1462;
pub const MSI_LEGACY_VID: u16 = 0x0DB0;
pub const REPORT_ID: u8 = 0x52;
pub const REPORT_LEN_185: usize = 185;

/// Zone byte offsets within the 185-byte MSI Mystic Light `0x52` feature report.
/// Each ZoneData block is 10 bytes: `[effect, r, g, b, speed_bright, r2, g2, b2, color_flags, padding]`.
pub const ZONE_OFF_JRGB1: usize = 1;
pub const ZONE_OFF_JRAINBOW1: usize = 11;
pub const ZONE_OFF_JRAINBOW2: usize = 21;
pub const ZONE_OFF_JRGB2: usize = 154;
pub const ZONE_OFF_SYNC: usize = 164;
pub const SAVE_DATA_OFFSET: usize = 184;

/// Allowlisted 185-byte MSI Mystic Light board PIDs.
/// Unknown PIDs are intentionally NOT written to avoid MCU firmware lockups.
pub const ALLOWLISTED_185_PIDS: &[u16] = &[
    0x7C34, 0x7C35, 0x7C37, 0x7C56, 0x7C75, 0x7C84, 0x7C91, 0x7D09, 0x7D15, 0x7D25, 0x7D30,
    0x7D32, 0x7D42, 0x7D52, 0x7D67, 0x7D70, 0x7D75, 0x7D78, 0x7D86, 0x7D88, 0x7D89, 0x7D91,
    0x7E06, 0x7E07, 0x7E12, 0x7E16, 0x7E26, 0x7E49, 0x7E51,
];

pub fn matches_device(dev: &HidDeviceInfo) -> bool {
    if dev.vid != MSI_VID && dev.vid != MSI_LEGACY_VID {
        return false;
    }
    ALLOWLISTED_185_PIDS.contains(&dev.pid)
        && dev.feature_report_len == REPORT_LEN_185 as u16
        && dev.usage_page != 0x0059
}

pub fn controller_info_for_device(dev: &HidDeviceInfo) -> ControllerInfo {
    ControllerInfo {
        vendor: Vendor::Msi,
        name: format!("MSI Mystic Light USB (MS-{:04X})", dev.pid),
        vid: dev.vid,
        pid: dev.pid,
        device_path: dev.path.clone(),
        headers: vec![
            HeaderInfo {
                id: "jrgb1".into(),
                name: "12V RGB 1 (JRGB1)".into(),
                kind: HeaderKind::Rgb12V,
                default_led_count: 1,
                max_led_count: 1,
            },
            HeaderInfo {
                id: "jrgb2".into(),
                name: "12V RGB 2 (JRGB2)".into(),
                kind: HeaderKind::Rgb12V,
                default_led_count: 1,
                max_led_count: 1,
            },
            HeaderInfo {
                id: "jrainbow1".into(),
                name: "5V ARGB 1 (JRAINBOW1)".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 60,
                max_led_count: 240,
            },
            HeaderInfo {
                id: "jrainbow2".into(),
                name: "5V ARGB 2 (JRAINBOW2)".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 60,
                max_led_count: 240,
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
    }
}

fn zone_offset_for_header(id: &str) -> Option<usize> {
    match id {
        "jrgb1" => Some(ZONE_OFF_JRGB1),
        "jrainbow1" => Some(ZONE_OFF_JRAINBOW1),
        "jrainbow2" => Some(ZONE_OFF_JRAINBOW2),
        "jrgb2" => Some(ZONE_OFF_JRGB2),
        _ => None,
    }
}

fn mode_to_msi_byte(mode: HardwareMode, enabled: bool) -> u8 {
    if !enabled {
        return 0x00;
    }
    match mode {
        HardwareMode::Off => 0x00,
        HardwareMode::Static | HardwareMode::MusicSync | HardwareMode::Cycle | HardwareMode::Rainbow | HardwareMode::Comet => 0x01,
        HardwareMode::Breathing => 0x02,
        HardwareMode::Wave | HardwareMode::Sweep => 0x1B,
    }
}

/// Patch a single 10-byte ZoneData slot in-place inside a 185-byte `0x52` feature report,
/// preserving all unrelated bytes in the report.
pub fn patch_zone_in_report(
    report: &mut [u8],
    zone_offset: usize,
    mode: HardwareMode,
    enabled: bool,
    r: u8,
    g: u8,
    b: u8,
    brightness_pct: u8,
) -> Result<(), DriverError> {
    if report.len() != REPORT_LEN_185 {
        return Err(DriverError::InvalidReportLength {
            expected: REPORT_LEN_185,
            actual: report.len(),
        });
    }
    if zone_offset + 10 > SAVE_DATA_OFFSET {
        return Err(DriverError::Protocol("zone offset out of bounds".into()));
    }
    report[zone_offset] = mode_to_msi_byte(mode, enabled);
    report[zone_offset + 1] = if enabled { r } else { 0 };
    report[zone_offset + 2] = if enabled { g } else { 0 };
    report[zone_offset + 3] = if enabled { b } else { 0 };
    // Lower 2 bits = speed (0x01 medium), bits 2..6 = brightness level (0..=10)
    let bright_step = ((u16::from(brightness_pct.min(100)) * 10) / 100) as u8;
    report[zone_offset + 4] = (bright_step << 2) | 0x01;
    // Secondary color kept at 0x00; byte 8 color_flags = 0x80 (manual color)
    report[zone_offset + 8] = 0x80;
    Ok(())
}

pub struct MsiMysticController<T: HidTransport> {
    info: ControllerInfo,
    transport: T,
}

impl<T: HidTransport> MsiMysticController<T> {
    pub fn new(info: ControllerInfo, transport: T) -> Self {
        Self { info, transport }
    }
}

impl<T: HidTransport> Controller for MsiMysticController<T> {
    fn info(&self) -> &ControllerInfo {
        &self.info
    }

    fn apply(&mut self, request: &ApplyRequest) -> Result<(), DriverError> {
        // Strict Read-Modify-Write: read the existing 185-byte feature report first so
        // untouched zones, reserved firmware flags, and unknown offsets are preserved verbatim.
        let mut report = [0u8; REPORT_LEN_185];
        report[0] = REPORT_ID;
        let read_len = self.transport.get_feature(&mut report)?;
        if read_len != REPORT_LEN_185 {
            return Err(DriverError::InvalidReportLength {
                expected: REPORT_LEN_185,
                actual: read_len,
            });
        }
        if report[0] != REPORT_ID {
            return Err(DriverError::Protocol(format!(
                "unexpected MSI report ID 0x{:02X} (expected 0x52)",
                report[0]
            )));
        }

        for h in &self.info.headers {
            let Some(offset) = zone_offset_for_header(&h.id) else {
                continue;
            };
            let (enabled, scaled, _, order) = request.effective_header_rgb(h);
            let (r, g, b) = if h.kind == HeaderKind::Rgb12V {
                scaled.reorder(order)
            } else {
                (scaled.r, scaled.g, scaled.b)
            };
            patch_zone_in_report(
                &mut report,
                offset,
                request.mode,
                enabled,
                r,
                g,
                b,
                request.brightness,
            )?;
        }

        // Disable hardware sync override byte so per-header zone values take effect cleanly.
        report[ZONE_OFF_SYNC] = 0x00;
        report[SAVE_DATA_OFFSET] = if request.save_to_flash { 0x01 } else { 0x00 };

        self.transport.set_feature(&report)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgb_core::{ChannelOrder, HeaderConfig, Rgb};

    struct MockMsiTransport {
        initial: Vec<u8>,
        written: Option<Vec<u8>>,
    }

    impl HidTransport for MockMsiTransport {
        fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, DriverError> {
            let n = buf.len().min(self.initial.len());
            buf[..n].copy_from_slice(&self.initial[..n]);
            Ok(n)
        }
        fn set_feature(&mut self, data: &[u8]) -> Result<(), DriverError> {
            self.written = Some(data.to_vec());
            Ok(())
        }
        fn write_output(&mut self, _data: &[u8]) -> Result<usize, DriverError> {
            Ok(0)
        }
        fn read_input(&mut self, _buf: &mut [u8], _timeout_ms: u32) -> Result<usize, DriverError> {
            Ok(0)
        }
    }

    #[test]
    fn msi_read_modify_write_preserves_untouched_bytes() {
        let mut initial = vec![0xA5u8; REPORT_LEN_185];
        initial[0] = REPORT_ID;
        // Put sentinel bytes in untouched JCORSAIR/onboard regions (offsets 31..154)
        for b in &mut initial[40..150] {
            *b = 0x5C;
        }

        let dev = HidDeviceInfo {
            path: "msi".into(),
            vid: MSI_VID,
            pid: 0x7D75,
            version_number: 1,
            usage_page: 0x0001,
            usage: 0x0000,
            input_report_len: 0,
            output_report_len: 0,
            feature_report_len: 185,
            manufacturer: "MSI".into(),
            product: "MYSTIC LIGHT".into(),
            can_open_rw: true,
        };
        assert!(matches_device(&dev));

        let info = controller_info_for_device(&dev);
        let mut ctrl = MsiMysticController::new(
            info,
            MockMsiTransport {
                initial: initial.clone(),
                written: None,
            },
        );

        let req = ApplyRequest {
            power_on: true,
            color: Rgb::new(0x12, 0x34, 0x56),
            brightness: 100,
            mode: HardwareMode::Static,
            save_to_flash: true,
            headers: vec![HeaderConfig {
                id: "jrgb1".into(),
                custom_name: None,
                enabled: true,
                color_override: None,
                led_count: 1,
                channel_order: ChannelOrder::Grb,
            }],
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            smooth_rgb_scaling: false,
            gpu_steady_brightness: None,
        };

        ctrl.apply(&req).unwrap();
        let written = ctrl.transport.written.as_ref().unwrap();
        assert_eq!(written.len(), REPORT_LEN_185);
        // Untouched region preserved bit-for-bit
        assert_eq!(&written[40..150], &initial[40..150]);
        // JRGB1 remapped to GRB: (0x34, 0x12, 0x56)
        assert_eq!(written[ZONE_OFF_JRGB1], 0x01);
        assert_eq!(written[ZONE_OFF_JRGB1 + 1], 0x34);
        assert_eq!(written[ZONE_OFF_JRGB1 + 2], 0x12);
        assert_eq!(written[ZONE_OFF_JRGB1 + 3], 0x56);
        // Save flag set at offset 184
        assert_eq!(written[SAVE_DATA_OFFSET], 0x01);
    }

    #[test]
    fn msi_rejects_unknown_pid_and_wrong_report_len() {
        let bad_pid = HidDeviceInfo {
            path: "msi".into(),
            vid: MSI_VID,
            pid: 0x9999,
            version_number: 1,
            usage_page: 0xFF00,
            usage: 0x0001,
            input_report_len: 0,
            output_report_len: 0,
            feature_report_len: 185,
            manufacturer: String::new(),
            product: String::new(),
            can_open_rw: true,
        };
        assert!(!matches_device(&bad_pid));

        let bad_len = HidDeviceInfo {
            pid: 0x7D75,
            feature_report_len: 162,
            ..bad_pid
        };
        assert!(!matches_device(&bad_len));
    }

    #[test]
    fn msi_aborts_before_write_on_bad_report_id_or_short_read() {
        let dev = HidDeviceInfo {
            path: "msi".into(),
            vid: MSI_VID,
            pid: 0x7D75,
            version_number: 1,
            usage_page: 0x0001,
            usage: 0x0000,
            input_report_len: 0,
            output_report_len: 0,
            feature_report_len: 185,
            manufacturer: String::new(),
            product: String::new(),
            can_open_rw: true,
        };
        let info = controller_info_for_device(&dev);
        // Short read (100 bytes instead of 185) must abort without writing
        let mut short_ctrl = MsiMysticController::new(
            info.clone(),
            MockMsiTransport {
                initial: vec![REPORT_ID; 100],
                written: None,
            },
        );
        let req = ApplyRequest {
            power_on: true,
            color: Rgb::WHITE,
            brightness: 100,
            mode: HardwareMode::Static,
            save_to_flash: true,
            headers: Vec::new(),
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            smooth_rgb_scaling: false,
            gpu_steady_brightness: None,
        };
        assert!(matches!(
            short_ctrl.apply(&req),
            Err(DriverError::InvalidReportLength {
                expected: 185,
                actual: 100
            })
        ));
        assert!(short_ctrl.transport.written.is_none());

        // Wrong report ID (0x99 instead of 0x52) must abort without writing
        let mut wrong_id_ctrl = MsiMysticController::new(
            info,
            MockMsiTransport {
                initial: vec![0x99; REPORT_LEN_185],
                written: None,
            },
        );
        assert!(matches!(
            wrong_id_ctrl.apply(&req),
            Err(DriverError::Protocol(_))
        ));
        assert!(wrong_id_ctrl.transport.written.is_none());
    }
}
