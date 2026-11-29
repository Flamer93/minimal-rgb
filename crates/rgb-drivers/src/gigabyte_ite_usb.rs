use rgb_core::{
    ApplyRequest, ChannelOrder, Controller, ControllerInfo, DriverError, HardwareMode, HeaderInfo,
    HeaderKind, HidDeviceInfo, HidTransport, Vendor,
};

pub const GIGABYTE_ITE_VID: u16 = 0x048D;
pub const PID_IT8297: u16 = 0x8297;
pub const PID_IT5702: u16 = 0x5702;
pub const PID_IT5711: u16 = 0x5711;

pub const REPORT_ID: u8 = 0xCC;
pub const REPORT_LEN: usize = 64;
pub const USAGE_PAGE_VENDOR: u16 = 0xFF89;
pub const USAGE_RGB_CONTROL: u16 = 0x00CC;

pub const CMD_ZONE_BASE: u8 = 0x20;
pub const CMD_ZONE_EXT_BASE: u8 = 0x90;
pub const CMD_APPLY: u8 = 0x28;
pub const CMD_SYNC_RESET: u8 = 0x31;
pub const CMD_EFFECT_ENGINE_STATE: u8 = 0x32;
pub const CMD_CALIBRATION: u8 = 0x33;
pub const CMD_INFO: u8 = 0x60;

pub const ZONE_MASK_8: u32 = 0x00FF;
pub const ZONE_MASK_IT5711: u32 = 0x07FF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IteChip {
    It8297,
    It5702,
    It5711,
}

impl IteChip {
    pub const fn from_pid(pid: u16) -> Option<Self> {
        match pid {
            PID_IT8297 => Some(Self::It8297),
            PID_IT5702 => Some(Self::It5702),
            PID_IT5711 => Some(Self::It5711),
            _ => None,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::It8297 => "Gigabyte RGB Fusion 2.0 (IT8297)",
            Self::It5702 => "Gigabyte RGB Fusion 2.0 (IT5702)",
            Self::It5711 => "Gigabyte RGB Fusion 2.0 (IT5711)",
        }
    }

    pub fn default_headers(self) -> Vec<HeaderInfo> {
        match self {
            Self::It5711 => vec![
                HeaderInfo {
                    id: "d_led1".into(),
                    name: "5V ARGB 1 (D_LED1)".into(),
                    kind: HeaderKind::Argb5V,
                    default_led_count: 60,
                    max_led_count: 256,
                },
                HeaderInfo {
                    id: "d_led2".into(),
                    name: "5V ARGB 2 (D_LED2)".into(),
                    kind: HeaderKind::Argb5V,
                    default_led_count: 60,
                    max_led_count: 256,
                },
                HeaderInfo {
                    id: "d_led3".into(),
                    name: "5V ARGB 3 (D_LED3)".into(),
                    kind: HeaderKind::Argb5V,
                    default_led_count: 60,
                    max_led_count: 256,
                },
                HeaderInfo {
                    id: "led_c1".into(),
                    name: "12V RGB (LED_C1)".into(),
                    kind: HeaderKind::Rgb12V,
                    default_led_count: 1,
                    max_led_count: 1,
                },
            ],
            Self::It5702 => vec![
                HeaderInfo {
                    id: "d_led1".into(),
                    name: "5V ARGB 1 (D_LED1)".into(),
                    kind: HeaderKind::Argb5V,
                    default_led_count: 60,
                    max_led_count: 256,
                },
                HeaderInfo {
                    id: "d_led2".into(),
                    name: "5V ARGB 2 (D_LED2)".into(),
                    kind: HeaderKind::Argb5V,
                    default_led_count: 60,
                    max_led_count: 256,
                },
                HeaderInfo {
                    id: "led_c1".into(),
                    name: "12V RGB 1 (LED_C1)".into(),
                    kind: HeaderKind::Rgb12V,
                    default_led_count: 1,
                    max_led_count: 1,
                },
                HeaderInfo {
                    id: "led_c2".into(),
                    name: "12V RGB 2 (LED_C2)".into(),
                    kind: HeaderKind::Rgb12V,
                    default_led_count: 1,
                    max_led_count: 1,
                },
            ],
            Self::It8297 => vec![
                HeaderInfo {
                    id: "d_led1".into(),
                    name: "5V ARGB 1 (D_LED1)".into(),
                    kind: HeaderKind::Argb5V,
                    default_led_count: 60,
                    max_led_count: 256,
                },
                HeaderInfo {
                    id: "d_led2".into(),
                    name: "5V ARGB 2 (D_LED2)".into(),
                    kind: HeaderKind::Argb5V,
                    default_led_count: 60,
                    max_led_count: 256,
                },
                HeaderInfo {
                    id: "led_c1".into(),
                    name: "12V RGB 1 (LED_C1)".into(),
                    kind: HeaderKind::Rgb12V,
                    default_led_count: 1,
                    max_led_count: 1,
                },
                HeaderInfo {
                    id: "led_c2".into(),
                    name: "12V RGB 2 (LED_C2)".into(),
                    kind: HeaderKind::Rgb12V,
                    default_led_count: 1,
                    max_led_count: 1,
                },
            ],
        }
    }

    /// Total zone count exposed by the chip's effect register bank (`0..8` for IT8297/IT5702,
    /// `0..11` for IT5711 where zones `8..11` live at registers `0x90..=0x92`).
    pub const fn total_zones(self) -> u8 {
        match self {
            Self::It5711 => 11,
            Self::It5702 | Self::It8297 => 8,
        }
    }

    /// Full apply bitmask for `CMD_APPLY (0x28)`.
    pub const fn full_zone_mask(self) -> u32 {
        match self {
            Self::It5711 => ZONE_MASK_IT5711,
            Self::It5702 | Self::It8297 => ZONE_MASK_8,
        }
    }

    /// Hardware `max_brightness` register ceiling (`0xFF` on IT5711, `0x64` on IT8297/IT5702).
    pub const fn max_brightness_byte(self) -> u8 {
        match self {
            Self::It5711 => 0xFF,
            Self::It5702 | Self::It8297 => 0x64,
        }
    }

    /// Map header id to the ITE `0xCC` zone index (`0..=10`).
    pub fn zone_index_for_header(self, header_id: &str) -> Option<u8> {
        match header_id {
            "led_c1" => Some(0),
            "led_c2" => Some(1),
            "d_led1" => Some(5),
            "d_led2" => Some(6),
            "d_led3" => Some(7),
            _ => None,
        }
    }
}

/// Register command byte for a given zone index (`0..=7` -> `0x20..=0x27`, `8..=10` -> `0x90..=0x92`).
pub const fn zone_command_byte(zone_index: u8) -> u8 {
    if zone_index < 8 {
        CMD_ZONE_BASE + zone_index
    } else {
        CMD_ZONE_EXT_BASE + (zone_index - 8)
    }
}

/// Match Gigabyte ITE RGB Fusion 2.0 USB HID vendor control endpoint (`UP=0xFF89, U=0x00CC, Feat=64`).
/// Explicitly filters out the auxiliary 17-byte collection and the HID LampArray collection (`UP=0x0059`).
pub fn matches_device(dev: &HidDeviceInfo) -> Option<IteChip> {
    if dev.vid != GIGABYTE_ITE_VID {
        return None;
    }
    let chip = IteChip::from_pid(dev.pid)?;
    if dev.usage_page == USAGE_PAGE_VENDOR
        && (dev.usage == USAGE_RGB_CONTROL || dev.feature_report_len == REPORT_LEN as u16)
    {
        Some(chip)
    } else {
        None
    }
}

pub fn controller_info_for_device(dev: &HidDeviceInfo, chip: IteChip) -> ControllerInfo {
    ControllerInfo {
        vendor: Vendor::Gigabyte,
        name: chip.name().to_string(),
        vid: dev.vid,
        pid: dev.pid,
        device_path: dev.path.clone(),
        headers: chip.default_headers(),
        supported_modes: vec![
            HardwareMode::Static,
            HardwareMode::Breathing,
            HardwareMode::Flash,
            HardwareMode::DoubleFlash,
            HardwareMode::ColorCycle,
            HardwareMode::Wave,
            HardwareMode::MusicSync,
        ],
        supports_flash_save: true,
    }
}

/// Encode a 64-byte Gigabyte `0xCC` zone command packet (`0x20..=0x27` and IT5711 `0x90..=0x92`).
pub fn encode_zone_packet(
    chip: IteChip,
    zone_index: u8,
    mode: HardwareMode,
    enabled: bool,
    r: u8,
    g: u8,
    b: u8,
    brightness_pct: u8,
) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = zone_command_byte(zone_index);
    let zone_bit: u32 = if zone_index < 32 { 1u32 << zone_index } else { 0 };
    pkt[2..6].copy_from_slice(&zone_bit.to_le_bytes());

    let max_bri = chip.max_brightness_byte();

    if !enabled || mode == HardwareMode::Off {
        pkt[11] = 0x01; // Static with 0 brightness + 0 RGB turns LEDs off cleanly
        pkt[12] = 0x00;
        return pkt;
    }

    match mode {
        HardwareMode::Static | HardwareMode::MusicSync => {
            pkt[11] = 0x01;
            pkt[12] = max_bri;
            pkt[13] = 0x00;
            // Gigabyte ITE wire order is B, G, R at bytes 14, 15, 16.
            pkt[14] = b;
            pkt[15] = g;
            pkt[16] = r;
        }
        HardwareMode::Breathing => {
            pkt[11] = 0x02;
            pkt[12] = max_bri;
            pkt[13] = 0x00;
            pkt[14] = b;
            pkt[15] = g;
            pkt[16] = r;
            pkt[22..24].copy_from_slice(&1000u16.to_le_bytes()); // fade in
            pkt[24..26].copy_from_slice(&1000u16.to_le_bytes()); // fade out
            pkt[26..28].copy_from_slice(&500u16.to_le_bytes()); // hold
        }
        HardwareMode::Flash => {
            pkt[11] = 0x03;
            pkt[12] = max_bri;
            pkt[13] = 0x00;
            pkt[14] = b;
            pkt[15] = g;
            pkt[16] = r;
            pkt[22..24].copy_from_slice(&120u16.to_le_bytes()); // flash on
            pkt[24..26].copy_from_slice(&120u16.to_le_bytes()); // flash off
            pkt[26..28].copy_from_slice(&900u16.to_le_bytes()); // pause between flashes
            pkt[30] = 0x01; // single flash count
        }
        HardwareMode::DoubleFlash => {
            pkt[11] = 0x03;
            pkt[12] = max_bri;
            pkt[13] = 0x00;
            pkt[14] = b;
            pkt[15] = g;
            pkt[16] = r;
            pkt[22..24].copy_from_slice(&100u16.to_le_bytes()); // flash on
            pkt[24..26].copy_from_slice(&100u16.to_le_bytes()); // flash off
            pkt[26..28].copy_from_slice(&900u16.to_le_bytes()); // pause between double flashes
            pkt[30] = 0x02; // double flash count
        }
        HardwareMode::ColorCycle => {
            pkt[11] = 0x04;
            let scaled_bri = ((brightness_pct.min(100) as u16 * max_bri as u16) / 100) as u8;
            pkt[12] = scaled_bri;
            pkt[13] = 0x00;
            pkt[22..24].copy_from_slice(&1600u16.to_le_bytes());
            pkt[24..26].copy_from_slice(&800u16.to_le_bytes());
            pkt[30] = 0x07; // number of colors in cycle
        }
        HardwareMode::Wave => {
            // Rainbow wave / digital wave effect (0x07 on IT5711/IT5702, 0x04 fallback on IT8297).
            pkt[11] = if chip == IteChip::It8297 { 0x04 } else { 0x07 };
            let scaled_bri = ((brightness_pct.min(100) as u16 * max_bri as u16) / 100) as u8;
            pkt[12] = scaled_bri;
            pkt[13] = 0x00;
            pkt[22..24].copy_from_slice(&1200u16.to_le_bytes());
            pkt[24..26].copy_from_slice(&600u16.to_le_bytes());
            pkt[30] = 0x07;
        }
        HardwareMode::Off => {
            pkt[11] = 0x01;
            pkt[12] = 0x00;
        }
    }

    pkt
}

/// Encode the 64-byte Gigabyte `0xCC 0x31` sync/override reset packet (`0x00` clears software sync).
pub fn encode_sync_reset_packet() -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_SYNC_RESET;
    pkt
}

/// Encode the 64-byte Gigabyte `0xCC 0x32` built-in hardware effect engine state packet.
/// `disable_mask = 0x00` enables the MCU hardware effect engine on all channels (exiting any
/// leftover software/direct `PktRGB` override left behind by vendor suites).
pub fn encode_effect_engine_state_packet(disable_mask: u8) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_EFFECT_ENGINE_STATE;
    pkt[2] = disable_mask;
    pkt
}

/// Encode the 64-byte Gigabyte `0xCC 0x28` apply/commit packet for `zone_mask`
/// (`0x07FF` on IT5711, `0x00FF` on IT8297/IT5702).
pub fn encode_apply_packet(zone_mask: u32) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_APPLY;
    pkt[2..6].copy_from_slice(&zone_mask.to_le_bytes());
    pkt
}

/// Encode the 64-byte Gigabyte `0xCC 0x33` 12V RGB channel-order calibration packet.
pub fn encode_calibration_packet(order: ChannelOrder) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_CALIBRATION;
    // Encodes output wire permutation for analog 12V RGB header (B, G, R nibble positions).
    let (c0, c1, c2) = match order {
        ChannelOrder::Rgb => (0x00, 0x01, 0x02),
        ChannelOrder::Grb => (0x01, 0x00, 0x02),
        ChannelOrder::Brg => (0x02, 0x00, 0x01),
        ChannelOrder::Bgr => (0x02, 0x01, 0x00),
        ChannelOrder::Rbg => (0x00, 0x02, 0x01),
        ChannelOrder::Gbr => (0x01, 0x02, 0x00),
    };
    pkt[2] = c0;
    pkt[3] = c1;
    pkt[4] = c2;
    pkt
}

pub struct GigabyteIteController<T: HidTransport> {
    chip: IteChip,
    info: ControllerInfo,
    transport: T,
}

impl<T: HidTransport> GigabyteIteController<T> {
    pub fn new(chip: IteChip, info: ControllerInfo, transport: T) -> Self {
        Self {
            chip,
            info,
            transport,
        }
    }
}

impl<T: HidTransport> Controller for GigabyteIteController<T> {
    fn info(&self) -> &ControllerInfo {
        &self.info
    }

    fn apply(&mut self, request: &ApplyRequest) -> Result<(), DriverError> {
        let mut rgb12v_order = ChannelOrder::Rgb;

        // On IT5711, clear software sync/direct overrides (0x31=0, 0x32=0) so the MCU
        // hardware effect engine accepts PktEffect writes even after GCC/Dynamic Lighting ran.
        if self.chip == IteChip::It5711 {
            let sync_reset = encode_sync_reset_packet();
            self.transport.set_feature(&sync_reset)?;
            let enable_hw = encode_effect_engine_state_packet(0x00);
            self.transport.set_feature(&enable_hw)?;
        }

        let global_enabled = request.power_on && request.mode != HardwareMode::Off;

        let total = self.chip.total_zones();
        for zone_idx in 0..total {
            let mapped_header = self
                .info
                .headers
                .iter()
                .find(|h| self.chip.zone_index_for_header(&h.id) == Some(zone_idx));

            let (enabled, r, g, b) = if let Some(h) = mapped_header {
                let (en, scaled, _led_count, order) =
                    request.effective_header_rgb_at(h, zone_idx as usize);
                if h.id == "led_c1" {
                    rgb12v_order = order;
                }
                let (r, g, b) = if h.kind == HeaderKind::Rgb12V {
                    scaled.reorder(order)
                } else {
                    (scaled.r, scaled.g, scaled.b)
                };
                (en, r, g, b)
            } else {
                // Keep all unmapped onboard / extended zones synchronized to global or per-zone state
                // so no motherboard zone stays stuck in factory rainbow.
                let zone_scaled = request
                    .effective_zone_rgb(zone_idx as usize)
                    .scale_gamma(request.brightness);
                (
                    global_enabled,
                    zone_scaled.r,
                    zone_scaled.g,
                    zone_scaled.b,
                )
            };

            let pkt = encode_zone_packet(
                self.chip,
                zone_idx,
                request.mode,
                enabled,
                r,
                g,
                b,
                request.brightness,
            );
            self.transport.set_feature(&pkt)?;
        }

        if rgb12v_order != ChannelOrder::Rgb {
            let cal = encode_calibration_packet(rgb12v_order);
            let _ = self.transport.set_feature(&cal);
        }

        let apply_pkt = encode_apply_packet(self.chip.full_zone_mask());
        self.transport.set_feature(&apply_pkt)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgb_core::{HeaderConfig, Rgb};

    struct RecordingTransport {
        features: Vec<Vec<u8>>,
    }

    impl HidTransport for RecordingTransport {
        fn get_feature(&mut self, _buf: &mut [u8]) -> Result<usize, DriverError> {
            Ok(REPORT_LEN)
        }
        fn set_feature(&mut self, data: &[u8]) -> Result<(), DriverError> {
            self.features.push(data.to_vec());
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
    fn matches_it5711_control_endpoint_only() {
        let ctrl = HidDeviceInfo {
            path: "ctrl".into(),
            vid: 0x048D,
            pid: 0x5711,
            version_number: 3,
            usage_page: 0xFF89,
            usage: 0x00CC,
            input_report_len: 0,
            output_report_len: 0,
            feature_report_len: 64,
            manufacturer: "ITE Tech. Inc.".into(),
            product: "GIGABYTE Device".into(),
            can_open_rw: true,
        };
        let aux = HidDeviceInfo {
            usage: 0x0010,
            feature_report_len: 17,
            ..ctrl.clone()
        };
        let lamp = HidDeviceInfo {
            usage_page: 0x0059,
            usage: 0x0001,
            feature_report_len: 51,
            ..ctrl.clone()
        };
        assert_eq!(matches_device(&ctrl), Some(IteChip::It5711));
        assert_eq!(matches_device(&aux), None);
        assert_eq!(matches_device(&lamp), None);
    }

    #[test]
    fn encodes_it5711_hw_enable_all_11_zones_and_07ff_apply() {
        let dev = HidDeviceInfo {
            path: "mock".into(),
            vid: 0x048D,
            pid: 0x5711,
            version_number: 3,
            usage_page: 0xFF89,
            usage: 0x00CC,
            input_report_len: 0,
            output_report_len: 0,
            feature_report_len: 64,
            manufacturer: String::new(),
            product: String::new(),
            can_open_rw: true,
        };
        let info = controller_info_for_device(&dev, IteChip::It5711);
        let transport = RecordingTransport {
            features: Vec::new(),
        };
        let mut ctrl = GigabyteIteController::new(IteChip::It5711, info, transport);

        let req = ApplyRequest {
            power_on: true,
            color: Rgb::new(0x10, 0x20, 0x30),
            brightness: 100,
            mode: HardwareMode::Static,
            save_to_flash: true,
            headers: vec![HeaderConfig {
                id: "d_led1".into(),
                custom_name: None,
                enabled: true,
                color_override: Some(Rgb::new(0xAA, 0xBB, 0xCC)),
                led_count: 90,
                channel_order: ChannelOrder::Rgb,
            }],
            zone_colors: Vec::new(),
            smooth_rgb_scaling: false,
        };

        ctrl.apply(&req).unwrap();
        let sent = &ctrl.transport.features;
        // 1 sync reset (0x31) + 1 effect-engine enable (0x32) + 11 zones (0x20..0x27, 0x90..0x92) + 1 apply (0x28)
        assert_eq!(sent.len(), 14);
        // Packet 0: 0xCC 0x31 0x00 (clear software sync)
        assert_eq!(&sent[0][0..3], &[0xCC, 0x31, 0x00]);
        // Packet 1: 0xCC 0x32 0x00 (re-enable built-in hardware effects)
        assert_eq!(&sent[1][0..3], &[0xCC, 0x32, 0x00]);
        // Zone 5 (d_led1) is at sent[2 + 5] = sent[7]: cmd 0x25, mask 0x20, max_bri 0xFF, BGR (CC,BB,AA)
        assert_eq!(sent[7][0], 0xCC);
        assert_eq!(sent[7][1], 0x25);
        assert_eq!(sent[7][2], 0x20);
        assert_eq!(sent[7][11], 0x01);
        assert_eq!(sent[7][12], 0xFF);
        assert_eq!(sent[7][14], 0xCC);
        assert_eq!(sent[7][15], 0xBB);
        assert_eq!(sent[7][16], 0xAA);
        // Zone 8 (extended) is at sent[2 + 8] = sent[10]: cmd 0x90, mask 0x0100 LE
        assert_eq!(sent[10][1], 0x90);
        assert_eq!(&sent[10][2..4], &[0x00, 0x01]);
        // Final packet is Apply with full 11-bit mask 0x07FF (0xCC 0x28 0xFF 0x07)
        assert_eq!(&sent[13][0..4], &[0xCC, 0x28, 0xFF, 0x07]);
    }

    #[test]
    fn gigabyte_off_mode_and_12v_calibration() {
        let dev = HidDeviceInfo {
            path: "mock".into(),
            vid: 0x048D,
            pid: 0x8297,
            version_number: 1,
            usage_page: 0xFF89,
            usage: 0x00CC,
            input_report_len: 0,
            output_report_len: 0,
            feature_report_len: 64,
            manufacturer: String::new(),
            product: String::new(),
            can_open_rw: true,
        };
        assert_eq!(matches_device(&dev), Some(IteChip::It8297));
        let info = controller_info_for_device(&dev, IteChip::It8297);
        let mut ctrl = GigabyteIteController::new(
            IteChip::It8297,
            info,
            RecordingTransport {
                features: Vec::new(),
            },
        );
        let req = ApplyRequest {
            power_on: false,
            color: Rgb::WHITE,
            brightness: 80,
            mode: HardwareMode::Static,
            save_to_flash: true,
            headers: vec![HeaderConfig {
                id: "led_c1".into(),
                custom_name: None,
                enabled: true,
                color_override: None,
                led_count: 1,
                channel_order: ChannelOrder::Grb,
            }],
            zone_colors: Vec::new(),
            smooth_rgb_scaling: false,
        };
        ctrl.apply(&req).unwrap();
        let sent = &ctrl.transport.features;
        // All 8 zone packets must emit 0 brightness & 0 RGB when power_on = false
        for pkt in &sent[0..8] {
            assert_eq!(pkt[12], 0);
            assert_eq!(&pkt[14..17], &[0, 0, 0]);
        }
        // Calibration packet 0xCC 0x33 emitted for non-RGB channel order
        assert!(sent.iter().any(|p| p[0] == 0xCC && p[1] == CMD_CALIBRATION));
        // Final packet is Apply with 8-bit mask 0x00FF
        let last = sent.last().unwrap();
        assert_eq!(&last[0..4], &[0xCC, 0x28, 0xFF, 0x00]);
    }
}
