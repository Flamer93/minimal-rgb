use rgb_core::{
    ApplyRequest, Controller, ControllerInfo, DriverError, HardwareMode, HeaderInfo, HeaderKind,
    HidDeviceInfo, HidTransport, Vendor,
};

pub const ASROCK_VID: u16 = 0x26CE;
pub const ASROCK_PID: u16 = 0x01A2;
pub const REPORT_LEN: usize = 65;

pub const CMD_SET_ZONE: u8 = 0x11;
pub const CMD_SAVE: u8 = 0x12;
pub const CMD_SET_LED_COUNT: u8 = 0x15;

pub fn matches_device(dev: &HidDeviceInfo) -> bool {
    dev.vid == ASROCK_VID && dev.pid == ASROCK_PID && dev.usage_page != 0x0059
}

pub fn controller_info_for_device(dev: &HidDeviceInfo) -> ControllerInfo {
    ControllerInfo {
        vendor: Vendor::AsRock,
        name: "ASRock Polychrome USB".into(),
        vid: dev.vid,
        pid: dev.pid,
        device_path: dev.path.clone(),
        headers: vec![
            HeaderInfo {
                id: "rgb_led1".into(),
                name: "12V RGB 1 (RGB_LED1)".into(),
                kind: HeaderKind::Rgb12V,
                default_led_count: 1,
                max_led_count: 1,
            },
            HeaderInfo {
                id: "rgb_led2".into(),
                name: "12V RGB 2 (RGB_LED2)".into(),
                kind: HeaderKind::Rgb12V,
                default_led_count: 1,
                max_led_count: 1,
            },
            HeaderInfo {
                id: "addr_led1".into(),
                name: "5V ARGB 1 (ADDR_LED1)".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 60,
                max_led_count: 100,
            },
            HeaderInfo {
                id: "addr_led2".into(),
                name: "5V ARGB 2 (ADDR_LED2)".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 60,
                max_led_count: 100,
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

fn channel_id_for_header(id: &str) -> Option<u8> {
    match id {
        "rgb_led1" => Some(0x00),
        "rgb_led2" => Some(0x01),
        "addr_led1" => Some(0x05),
        "addr_led2" => Some(0x06),
        _ => None,
    }
}

pub fn encode_zone_packet(
    channel_id: u8,
    mode: HardwareMode,
    enabled: bool,
    r: u8,
    g: u8,
    b: u8,
    save: bool,
) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = 0x00; // Report ID 0
    pkt[1] = CMD_SET_ZONE;
    pkt[2] = channel_id;
    pkt[3] = if !enabled {
        0x00
    } else {
        match mode {
            HardwareMode::Off => 0x00,
            HardwareMode::Static | HardwareMode::MusicSync | HardwareMode::Cycle | HardwareMode::Rainbow | HardwareMode::Comet => 0x01,
            HardwareMode::Breathing => 0x02,
            HardwareMode::Wave | HardwareMode::Sweep => 0x07,
        }
    };
    pkt[4] = if enabled { r } else { 0 };
    pkt[5] = if enabled { g } else { 0 };
    pkt[6] = if enabled { b } else { 0 };
    pkt[7] = 0x80; // medium MCU effect speed
    pkt[8] = 0x00; // per-zone (not all-sync overwrite)
    pkt[9] = if save { 0x01 } else { 0x00 };
    pkt
}

pub fn encode_led_count_packet(channel_id: u8, led_count: u16) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = 0x00;
    pkt[1] = CMD_SET_LED_COUNT;
    pkt[2] = channel_id;
    pkt[3] = led_count.clamp(1, 100) as u8;
    pkt
}

pub fn encode_save_packet() -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = 0x00;
    pkt[1] = CMD_SAVE;
    pkt[2] = 0x01;
    pkt
}

pub struct AsRockPolychromeController<T: HidTransport> {
    info: ControllerInfo,
    transport: T,
}

impl<T: HidTransport> AsRockPolychromeController<T> {
    pub fn new(info: ControllerInfo, transport: T) -> Self {
        Self { info, transport }
    }
}

impl<T: HidTransport> Controller for AsRockPolychromeController<T> {
    fn info(&self) -> &ControllerInfo {
        &self.info
    }

    fn apply(&mut self, request: &ApplyRequest) -> Result<(), DriverError> {
        for h in &self.info.headers {
            let Some(ch) = channel_id_for_header(&h.id) else {
                continue;
            };
            let (enabled, scaled, led_count, order) = request.effective_header_rgb(h);
            if h.kind == HeaderKind::Argb5V {
                let count_pkt = encode_led_count_packet(ch, led_count);
                let _ = self.transport.write_output(&count_pkt);
            }
            let (r, g, b) = if h.kind == HeaderKind::Rgb12V {
                scaled.reorder(order)
            } else {
                (scaled.r, scaled.g, scaled.b)
            };
            let pkt = encode_zone_packet(
                ch,
                request.mode,
                enabled,
                r,
                g,
                b,
                request.save_to_flash,
            );
            self.transport.write_output(&pkt)?;
        }

        if request.save_to_flash {
            let save = encode_save_packet();
            let _ = self.transport.write_output(&save);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgb_core::Rgb;

    struct RecTransport {
        writes: Vec<Vec<u8>>,
    }

    impl HidTransport for RecTransport {
        fn get_feature(&mut self, _buf: &mut [u8]) -> Result<usize, DriverError> {
            Ok(0)
        }
        fn set_feature(&mut self, _data: &[u8]) -> Result<(), DriverError> {
            Ok(())
        }
        fn write_output(&mut self, data: &[u8]) -> Result<usize, DriverError> {
            self.writes.push(data.to_vec());
            Ok(data.len())
        }
        fn read_input(&mut self, _buf: &mut [u8], _timeout_ms: u32) -> Result<usize, DriverError> {
            Ok(0)
        }
    }

    #[test]
    fn asrock_encodes_zones_and_argb_counts() {
        let dev = HidDeviceInfo {
            path: "asrock".into(),
            vid: ASROCK_VID,
            pid: ASROCK_PID,
            version_number: 1,
            usage_page: 0xFF00,
            usage: 0x0001,
            input_report_len: 65,
            output_report_len: 65,
            feature_report_len: 0,
            manufacturer: "ASRock".into(),
            product: "LED Controller".into(),
            can_open_rw: true,
        };
        assert!(matches_device(&dev));
        let info = controller_info_for_device(&dev);
        let mut ctrl = AsRockPolychromeController::new(info, RecTransport { writes: Vec::new() });
        let req = ApplyRequest {
            power_on: true,
            color: Rgb::new(0x00, 0xFF, 0x80),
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
        ctrl.apply(&req).unwrap();
        // 2 RGB zones + 2*(count + zone) + 1 save = 7 packets
        assert_eq!(ctrl.transport.writes.len(), 7);
        assert_eq!(ctrl.transport.writes[0][1], CMD_SET_ZONE);
        assert_eq!(ctrl.transport.writes[0][4..7], [0x00, 0xFF, 0x80]);
        assert_eq!(ctrl.transport.writes.last().unwrap()[1], CMD_SAVE);
    }
}
