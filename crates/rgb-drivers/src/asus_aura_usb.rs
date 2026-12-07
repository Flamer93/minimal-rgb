use rgb_core::{
    ApplyRequest, Controller, ControllerInfo, DriverError, HardwareMode, HeaderInfo, HeaderKind,
    HidDeviceInfo, HidTransport, Vendor,
};

pub const ASUS_VID: u16 = 0x0B05;
pub const REPORT_ID: u8 = 0xEC;
pub const REPORT_LEN: usize = 65;

pub const CMD_EFFECT_MODE: u8 = 0x35;
pub const CMD_COLOR_SET: u8 = 0x36;
pub const CMD_COMMIT_FLASH: u8 = 0x3F;
pub const CMD_DIRECT_ARGB: u8 = 0x40;
pub const CMD_FIRMWARE_QUERY: u8 = 0x82;
pub const CMD_CONFIG_TABLE: u8 = 0xB0;

pub const KNOWN_ASUS_PIDS: &[u16] = &[
    0x18F3, 0x1939, 0x1996, 0x1999, 0x19AF, 0x1A52, 0x1B11, 0x1B8C, 0x1B93,
];

pub fn matches_device(dev: &HidDeviceInfo) -> bool {
    if dev.vid != ASUS_VID {
        return false;
    }
    let known_pid = KNOWN_ASUS_PIDS.contains(&dev.pid);
    let product_match = dev.product.to_ascii_uppercase().contains("AURA LED");
    (known_pid || product_match)
        && (dev.output_report_len == REPORT_LEN as u16 || dev.output_report_len == 0)
        && dev.usage_page != 0x0059
}

pub fn controller_info_for_device(dev: &HidDeviceInfo) -> ControllerInfo {
    ControllerInfo {
        vendor: Vendor::Asus,
        name: format!("ASUS Aura USB (0x{:04X})", dev.pid),
        vid: dev.vid,
        pid: dev.pid,
        device_path: dev.path.clone(),
        headers: vec![
            HeaderInfo {
                id: "rgb1".into(),
                name: "12V RGB / Onboard".into(),
                kind: HeaderKind::Rgb12V,
                default_led_count: 1,
                max_led_count: 1,
            },
            HeaderInfo {
                id: "argb1".into(),
                name: "5V ARGB 1".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 60,
                max_led_count: 120,
            },
            HeaderInfo {
                id: "argb2".into(),
                name: "5V ARGB 2".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 60,
                max_led_count: 120,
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

pub fn encode_effect_mode_packet(channel: u8, mode: HardwareMode, enabled: bool) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_EFFECT_MODE;
    pkt[2] = channel;
    pkt[5] = if !enabled {
        0x00
    } else {
        match mode {
            HardwareMode::Off => 0x00,
            HardwareMode::Static | HardwareMode::MusicSync | HardwareMode::Cycle | HardwareMode::Rainbow | HardwareMode::Comet => 0x01,
            HardwareMode::Breathing => 0x02,
            HardwareMode::Wave | HardwareMode::Sweep => 0x05,
        }
    };
    pkt
}

pub fn encode_color_packet(channel: u8, led_mask: u16, r: u8, g: u8, b: u8) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_COLOR_SET;
    pkt[2] = channel;
    let mask = led_mask.to_le_bytes();
    pkt[3] = mask[0];
    pkt[4] = mask[1];
    // Fill up to 20 LED slots (60 bytes from offset 5..65) with uniform RGB tuple.
    for slot in 0..20 {
        let base = 5 + slot * 3;
        pkt[base] = r;
        pkt[base + 1] = g;
        pkt[base + 2] = b;
    }
    pkt
}

/// Encode direct addressable packets (`0xEC 0x40`) for a per-LED RGB strip (clamped to 120 LEDs).
pub fn encode_direct_argb_strip_packets(
    header_idx: u8,
    leds: &[rgb_core::Rgb],
    order: rgb_core::ChannelOrder,
) -> Vec<[u8; REPORT_LEN]> {
    let total = leds.len().clamp(1, 120);
    let mut packets = Vec::new();
    let mut offset = 0usize;
    while offset < total {
        let chunk = (total - offset).min(20);
        let is_last = offset + chunk >= total;
        let mut pkt = [0u8; REPORT_LEN];
        pkt[0] = REPORT_ID;
        pkt[1] = CMD_DIRECT_ARGB;
        pkt[2] = header_idx | if is_last { 0x80 } else { 0x00 };
        pkt[3] = offset as u8;
        pkt[4] = chunk as u8;
        for i in 0..chunk {
            let (r, g, b) = leds[offset + i].reorder(order);
            let base = 5 + i * 3;
            pkt[base] = r;
            pkt[base + 1] = g;
            pkt[base + 2] = b;
        }
        packets.push(pkt);
        offset += chunk;
    }
    packets
}

/// Encode direct addressable packets (`0xEC 0x40`) for a uniform ARGB header of `led_count` LEDs.
pub fn encode_direct_argb_packets(
    header_idx: u8,
    led_count: u16,
    r: u8,
    g: u8,
    b: u8,
) -> Vec<[u8; REPORT_LEN]> {
    let total = led_count.clamp(1, 120) as usize;
    let leds = vec![rgb_core::Rgb::new(r, g, b); total];
    encode_direct_argb_strip_packets(header_idx, &leds, rgb_core::ChannelOrder::Rgb)
}

pub fn encode_flash_commit_packet() -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_COMMIT_FLASH;
    pkt[2] = 0x55;
    pkt
}

pub struct AsusAuraController<T: HidTransport> {
    info: ControllerInfo,
    transport: T,
}

impl<T: HidTransport> AsusAuraController<T> {
    pub fn new(info: ControllerInfo, transport: T) -> Self {
        Self { info, transport }
    }
}

impl<T: HidTransport> Controller for AsusAuraController<T> {
    fn info(&self) -> &ControllerInfo {
        &self.info
    }

    fn apply(&mut self, request: &ApplyRequest) -> Result<(), DriverError> {
        // Channel 0x00 = fixed 12V RGB / onboard zone
        if let Some(rgb_hdr) = self.info.headers.iter().find(|h| h.id == "rgb1") {
            let (enabled, scaled, _, order) = request.effective_header_rgb(rgb_hdr);
            let (r, g, b) = scaled.reorder(order);
            let mode_pkt = encode_effect_mode_packet(0x00, request.mode, enabled);
            self.transport.write_output(&mode_pkt)?;
            let color_pkt = encode_color_packet(0x00, 0xFFFF, r, g, b);
            self.transport.write_output(&color_pkt)?;
        }

        // Addressable 5V ARGB headers
        for (idx, hdr) in self
            .info
            .headers
            .iter()
            .filter(|h| h.kind == HeaderKind::Argb5V)
            .enumerate()
        {
            let channel_id = (idx + 1) as u8;
            let (enabled, scaled, led_count, order) = request.effective_header_rgb(hdr);
            let mode_pkt = encode_effect_mode_packet(channel_id, request.mode, enabled);
            self.transport.write_output(&mode_pkt)?;

            if request.has_fan_led_pattern() {
                let (_en, strip) = request.effective_argb_strip(hdr);
                for pkt in encode_direct_argb_strip_packets(idx as u8, &strip, order) {
                    self.transport.write_output(&pkt)?;
                }
            } else if matches!(request.mode, HardwareMode::Static | HardwareMode::MusicSync | HardwareMode::Cycle | HardwareMode::Rainbow | HardwareMode::Comet) || !enabled {
                let (r, g, b) = scaled.reorder(order);
                for pkt in encode_direct_argb_packets(idx as u8, led_count, r, g, b) {
                    self.transport.write_output(&pkt)?;
                }
            } else {
                let (r, g, b) = scaled.reorder(order);
                let color_pkt = encode_color_packet(channel_id, 0xFFFF, r, g, b);
                self.transport.write_output(&color_pkt)?;
            }
        }

        if request.save_to_flash {
            let commit = encode_flash_commit_packet();
            self.transport.write_output(&commit)?;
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
    fn asus_direct_argb_chunking_and_apply_bit() {
        let pkts = encode_direct_argb_packets(0, 45, 0x10, 0x20, 0x30);
        assert_eq!(pkts.len(), 3);
        assert_eq!(pkts[0][2], 0x00);
        assert_eq!(pkts[0][3], 0);
        assert_eq!(pkts[0][4], 20);
        assert_eq!(pkts[1][2], 0x00);
        assert_eq!(pkts[1][3], 20);
        assert_eq!(pkts[1][4], 20);
        assert_eq!(pkts[2][2], 0x80); // apply bit on last chunk
        assert_eq!(pkts[2][3], 40);
        assert_eq!(pkts[2][4], 5);
    }

    #[test]
    fn asus_apply_emits_flash_commit() {
        let dev = HidDeviceInfo {
            path: "asus".into(),
            vid: ASUS_VID,
            pid: 0x19AF,
            version_number: 1,
            usage_page: 0xFF72,
            usage: 0x00A1,
            input_report_len: 65,
            output_report_len: 65,
            feature_report_len: 0,
            manufacturer: "ASUSTeK".into(),
            product: "AURA LED Controller".into(),
            can_open_rw: true,
        };
        assert!(matches_device(&dev));
        let info = controller_info_for_device(&dev);
        let mut ctrl = AsusAuraController::new(info, RecTransport { writes: Vec::new() });
        let req = ApplyRequest {
            power_on: true,
            color: Rgb::new(255, 0, 128),
            brightness: 100,
            mode: HardwareMode::Breathing,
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
        let last = ctrl.transport.writes.last().unwrap();
        assert_eq!(last.len(), 65);
        assert_eq!(&last[0..3], &[0xEC, 0x3F, 0x55]);
    }
}
