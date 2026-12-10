use rgb_core::{
    ApplyRequest, ChannelOrder, Controller, ControllerInfo, DriverError, HardwareMode, HeaderInfo,
    HeaderKind, HidDeviceInfo, HidTransport, Rgb, Vendor,
};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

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
pub const CMD_SET_LED_COUNT: u8 = 0x34;
pub const CMD_DIRECT_D_LED1: u8 = 0x58;
pub const CMD_DIRECT_D_LED2: u8 = 0x59;
pub const CMD_SAVE_FLASH: u8 = 0x5E;
pub const CMD_INFO: u8 = 0x60;
pub const CMD_INFO_EXT: u8 = 0x61;
pub const CMD_DIRECT_D_LED3: u8 = 0x62;

pub const ZONE_MASK_8: u32 = 0x00FF;
pub const ZONE_MASK_IT5711: u32 = 0x07FF;

/// Gigabyte ITE `EFFECT_PULSE` (`0x02`) caps `max_brightness` at `100` (`0x64`) on all chips
/// (including IT5711 where Static uses `0xFF`); sending `0xFF` overflows MCU channel scaling
/// and turns high-luminance colors such as white into green.
pub const BREATHING_MAX_BRIGHTNESS: u8 = 0x64;

/// Factory calibration values from Gigabyte's ITE lookup table (LSB..MSB = [bo_b, bo_g, bo_r, 0]).
pub const CAL_GRB: u32 = 0x0001_0002; // Standard WS2812B 5V ARGB (G=0, R=1, B=2)
pub const CAL_RGB: u32 = 0x0000_0102; // Standard 12V RGB / mainboard (R=0, G=1, B=2)

/// Per-LED byte offsets inside a Gigabyte `PktRGB` 3-byte tuple.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectByteOrder {
    pub r: usize,
    pub g: usize,
    pub b: usize,
}

impl DirectByteOrder {
    pub const GRB: Self = Self { r: 1, g: 0, b: 2 };
    pub const RGB: Self = Self { r: 0, g: 1, b: 2 };

    pub fn from_cal_u32(val: u32) -> Option<Self> {
        if val == 0 {
            return None;
        }
        let b = (val & 0xFF) as usize;
        let g = ((val >> 8) & 0xFF) as usize;
        let r = ((val >> 16) & 0xFF) as usize;
        let reserved = (val >> 24) & 0xFF;
        if reserved == 0 && r < 3 && g < 3 && b < 3 && r != g && r != b && g != b {
            Some(Self { r, g, b })
        } else {
            None
        }
    }
}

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

    /// Direct per-LED `PktRGB` header command byte (`0x58`, `0x59`, `0x62`).
    pub fn direct_header_cmd(self, header_id: &str) -> Option<u8> {
        match header_id {
            "d_led1" => Some(CMD_DIRECT_D_LED1),
            "d_led2" => Some(CMD_DIRECT_D_LED2),
            "d_led3" if self == Self::It5711 => Some(CMD_DIRECT_D_LED3),
            _ => None,
        }
    }

    /// Bit inside `0xCC 0x32` disable mask that switches a 5V ARGB header into direct `PktRGB` mode.
    pub fn direct_disable_bit(self, header_id: &str) -> u8 {
        match header_id {
            "d_led1" => 0x01,
            "d_led2" => 0x02,
            "d_led3" if self == Self::It5711 => 0x08,
            _ => 0x00,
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

/// Hardware strip-length division enum for `0xCC 0x34`.
pub const fn led_count_to_enum(count: u16) -> u8 {
    if count <= 32 {
        0
    } else if count <= 64 {
        1
    } else if count <= 256 {
        2
    } else if count <= 512 {
        3
    } else {
        4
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
            HardwareMode::Wave,
            HardwareMode::Sweep,
            HardwareMode::MusicSync,
            HardwareMode::Cycle,
            HardwareMode::Comet,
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
        HardwareMode::Static | HardwareMode::MusicSync | HardwareMode::Cycle | HardwareMode::Comet => {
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
            pkt[12] = BREATHING_MAX_BRIGHTNESS;
            pkt[13] = 0x00;
            pkt[14] = b;
            pkt[15] = g;
            pkt[16] = r;
            pkt[22..24].copy_from_slice(&1000u16.to_le_bytes()); // fade in
            pkt[24..26].copy_from_slice(&1000u16.to_le_bytes()); // fade out
            pkt[26..28].copy_from_slice(&200u16.to_le_bytes()); // hold
        }
        HardwareMode::Wave | HardwareMode::Sweep => {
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

/// Encode the 64-byte Gigabyte `0xCC 0x31` beat/sync reset packet (`0x00` clears software sync).
pub fn encode_sync_reset_packet() -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_SYNC_RESET;
    pkt
}

/// Encode the 64-byte Gigabyte `0xCC 0x32` built-in hardware effect engine state packet.
/// `disable_mask = 0x00` enables the MCU hardware effect engine on all channels;
/// setting bits (`0x01` D_LED1, `0x02` D_LED2, `0x08` D_LED3 on IT5711) enables direct per-LED `PktRGB`.
pub fn encode_effect_engine_state_packet(disable_mask: u8) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_EFFECT_ENGINE_STATE;
    pkt[2] = disable_mask;
    pkt
}

/// Encode the 64-byte Gigabyte `0xCC 0x34` addressable LED count divisions packet.
pub fn encode_led_count_packet(c0: u16, c1: u16, c2: u16) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_SET_LED_COUNT;
    pkt[2] = (led_count_to_enum(c1) << 4) | led_count_to_enum(c0);
    pkt[3] = led_count_to_enum(c2);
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

/// Encode a complete, valid 64-byte Gigabyte `0xCC 0x33` hardware calibration packet matching
/// `CMD_0x33` (used to repair corrupted calibration registers back to clean factory defaults).
pub fn encode_full_calibration_packet(
    d_strip_c0: u32,
    d_strip_c1: u32,
    rgb_cali: u32,
    c_spare0: u32,
    c_spare1: u32,
    d_strip_c2: u32,
) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = CMD_CALIBRATION;
    pkt[2..6].copy_from_slice(&d_strip_c0.to_le_bytes());
    pkt[6..10].copy_from_slice(&d_strip_c1.to_le_bytes());
    pkt[10..14].copy_from_slice(&rgb_cali.to_le_bytes());
    pkt[14..18].copy_from_slice(&c_spare0.to_le_bytes());
    pkt[18..22].copy_from_slice(&c_spare1.to_le_bytes());
    pkt[22..26].copy_from_slice(&d_strip_c2.to_le_bytes());
    pkt
}

/// Encode `0xCC <cmd>` simple command packets (`0x60`, `0x61`, `0x5E`).
pub fn encode_simple_cmd_packet(cmd: u8) -> [u8; REPORT_LEN] {
    let mut pkt = [0u8; REPORT_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = cmd;
    pkt
}

/// Encode a strip of per-LED RGB colors into 64-byte Gigabyte `PktRGB` direct feature reports
/// (up to 19 LEDs / 57 bytes per packet), applying per-header software `channel_order` and
/// hardware calibration `hw_order`.
pub fn encode_direct_rgb_packets(
    header_cmd: u8,
    leds: &[Rgb],
    channel_order: ChannelOrder,
    hw_order: DirectByteOrder,
) -> Vec<[u8; REPORT_LEN]> {
    let mut packets = Vec::with_capacity((leds.len() + 18) / 19);
    let mut led_start = 0usize;
    while led_start < leds.len() {
        let chunk_len = (leds.len() - led_start).min(19);
        let mut pkt = [0u8; REPORT_LEN];
        pkt[0] = REPORT_ID;
        pkt[1] = header_cmd;
        let boffset = (led_start * 3) as u16;
        pkt[2..4].copy_from_slice(&boffset.to_le_bytes());
        pkt[4] = (chunk_len * 3) as u8;
        for i in 0..chunk_len {
            let (r, g, b) = leds[led_start + i].reorder(channel_order);
            let base = 5 + i * 3;
            pkt[base + hw_order.r] = r;
            pkt[base + hw_order.g] = g;
            pkt[base + hw_order.b] = b;
        }
        packets.push(pkt);
        led_start += chunk_len;
    }
    packets
}

/// Cached per-device runtime state so 20 Hz direct animations don't re-query `0x60`/`0x61`
/// or sleep on `0x32` transitions every frame.
#[derive(Debug, Clone)]
pub struct IteSessionState {
    pub cal_checked: bool,
    pub order_d_led1: DirectByteOrder,
    pub order_d_led2: DirectByteOrder,
    pub order_d_led3: DirectByteOrder,
    pub last_disable_mask: Option<u8>,
    pub last_led_enums: Option<[u8; 3]>,
}

impl Default for IteSessionState {
    fn default() -> Self {
        Self {
            cal_checked: false,
            order_d_led1: DirectByteOrder::GRB,
            order_d_led2: DirectByteOrder::GRB,
            order_d_led3: DirectByteOrder::GRB,
            last_disable_mask: None,
            last_led_enums: None,
        }
    }
}

fn shared_session_store() -> &'static Mutex<HashMap<String, IteSessionState>> {
    static STORE: OnceLock<Mutex<HashMap<String, IteSessionState>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub struct GigabyteIteController<T: HidTransport> {
    chip: IteChip,
    info: ControllerInfo,
    transport: T,
    session: IteSessionState,
    use_shared_cache: bool,
}

impl<T: HidTransport> GigabyteIteController<T> {
    /// Create an isolated controller instance (ideal for deterministic unit tests).
    pub fn new(chip: IteChip, info: ControllerInfo, transport: T) -> Self {
        Self {
            chip,
            info,
            transport,
            session: IteSessionState::default(),
            use_shared_cache: false,
        }
    }

    /// Create a controller backed by the process-wide per-device session cache (used in live runs).
    pub fn with_shared_cache(chip: IteChip, info: ControllerInfo, transport: T) -> Self {
        let session = shared_session_store()
            .lock()
            .ok()
            .and_then(|map| map.get(&info.device_path).cloned())
            .unwrap_or_default();
        Self {
            chip,
            info,
            transport,
            session,
            use_shared_cache: true,
        }
    }

    fn persist_session(&self) {
        if self.use_shared_cache {
            if let Ok(mut map) = shared_session_store().lock() {
                map.insert(self.info.device_path.clone(), self.session.clone());
            }
        }
    }

    /// Read hardware calibration from `0x60` (and `0x61` on IT5711). If a previous broken `0x33`
    /// write zeroed out or corrupted the calibration table, automatically repair it to clean
    /// Gigabyte factory defaults (GRB on 5V ARGB strips, RGB on 12V RGB) and save to flash.
    fn ensure_calibration_loaded(&mut self) {
        if self.session.cal_checked || !self.use_shared_cache {
            return;
        }
        self.session.cal_checked = true;

        let mut buf60 = [0u8; REPORT_LEN];
        buf60[0] = REPORT_ID;
        let ok60 = self
            .transport
            .set_feature(&encode_simple_cmd_packet(CMD_INFO))
            .is_ok()
            && self
                .transport
                .get_feature(&mut buf60)
                .map(|n| n >= REPORT_LEN)
                .unwrap_or(false);

        if !ok60 {
            return;
        }

        let cal_spare0 = u32::from_le_bytes([buf60[40], buf60[41], buf60[42], buf60[43]]);
        let cal_strip0 = u32::from_le_bytes([buf60[44], buf60[45], buf60[46], buf60[47]]);
        let cal_strip1 = u32::from_le_bytes([buf60[48], buf60[49], buf60[50], buf60[51]]);
        let rgb_cali = u32::from_le_bytes([buf60[52], buf60[53], buf60[54], buf60[55]]);
        let cal_spare1 = u32::from_le_bytes([buf60[60], buf60[61], buf60[62], buf60[63]]);

        let mut cal_strip2 = CAL_GRB;
        let mut ok61 = false;
        if self.chip == IteChip::It5711 {
            let mut buf61 = [0u8; REPORT_LEN];
            buf61[0] = REPORT_ID;
            ok61 = self
                .transport
                .set_feature(&encode_simple_cmd_packet(CMD_INFO_EXT))
                .is_ok()
                && self
                    .transport
                    .get_feature(&mut buf61)
                    .map(|n| n >= REPORT_LEN)
                    .unwrap_or(false);
            if ok61 {
                cal_strip2 = u32::from_le_bytes([buf61[4], buf61[5], buf61[6], buf61[7]]);
            }
        }

        let o0 = DirectByteOrder::from_cal_u32(cal_strip0);
        let o1 = DirectByteOrder::from_cal_u32(cal_strip1);
        let o_mb = DirectByteOrder::from_cal_u32(rgb_cali);
        let o2 = if self.chip == IteChip::It5711 && ok61 {
            DirectByteOrder::from_cal_u32(cal_strip2)
        } else {
            Some(DirectByteOrder::GRB)
        };

        // Detect corrupted/wiped calibration (e.g. if an earlier short 0x33 packet zeroed d_strip_c1 / rgb_cali / d_strip_c2).
        if o0.is_none() || o1.is_none() || o_mb.is_none() || o2.is_none() {
            let fixed_spare0 = if DirectByteOrder::from_cal_u32(cal_spare0).is_some() {
                cal_spare0
            } else {
                CAL_RGB
            };
            let fixed_spare1 = if DirectByteOrder::from_cal_u32(cal_spare1).is_some() {
                cal_spare1
            } else {
                CAL_RGB
            };
            let repair = encode_full_calibration_packet(
                CAL_GRB,
                CAL_GRB,
                CAL_RGB,
                fixed_spare0,
                fixed_spare1,
                if self.chip == IteChip::It5711 {
                    CAL_GRB
                } else {
                    0
                },
            );
            if self.transport.set_feature(&repair).is_ok() {
                // Reset zone registers and persist repaired calibration to MCU flash.
                for z in 0..self.chip.total_zones() {
                    let _ = self
                        .transport
                        .set_feature(&encode_simple_cmd_packet(zone_command_byte(z)));
                }
                let _ = self
                    .transport
                    .set_feature(&encode_apply_packet(self.chip.full_zone_mask()));
                thread::sleep(Duration::from_millis(20));
                let _ = self
                    .transport
                    .set_feature(&encode_simple_cmd_packet(CMD_SAVE_FLASH));
                thread::sleep(Duration::from_millis(20));
            }
            self.session.order_d_led1 = DirectByteOrder::GRB;
            self.session.order_d_led2 = DirectByteOrder::GRB;
            self.session.order_d_led3 = DirectByteOrder::GRB;
        } else {
            self.session.order_d_led1 = o0.unwrap_or(DirectByteOrder::GRB);
            self.session.order_d_led2 = o1.unwrap_or(DirectByteOrder::GRB);
            self.session.order_d_led3 = o2.unwrap_or(DirectByteOrder::GRB);
        }
    }

    fn hw_order_for_header(&self, header_id: &str) -> DirectByteOrder {
        match header_id {
            "d_led1" => self.session.order_d_led1,
            "d_led2" => self.session.order_d_led2,
            "d_led3" => self.session.order_d_led3,
            _ => DirectByteOrder::GRB,
        }
    }
}

impl<T: HidTransport> Controller for GigabyteIteController<T> {
    fn info(&self) -> &ControllerInfo {
        &self.info
    }

    fn apply(&mut self, request: &ApplyRequest) -> Result<(), DriverError> {
        self.ensure_calibration_loaded();

        let use_direct_argb = request.has_fan_led_pattern();

        if use_direct_argb {
            // Collect configured LED counts for d_led1/d_led2/d_led3 and the direct disable mask.
            let mut counts = [60u16; 3];
            let mut direct_mask: u8 = 0;
            let mut direct_zone_bits: u32 = 0;

            for h in &self.info.headers {
                if h.kind == HeaderKind::Argb5V {
                    let cfg = request.headers.iter().find(|c| c.id == h.id);
                    let cnt = cfg
                        .map(|c| c.led_count.clamp(1, h.max_led_count.max(1)))
                        .unwrap_or(h.default_led_count.max(1));
                    match h.id.as_str() {
                        "d_led1" => counts[0] = cnt,
                        "d_led2" => counts[1] = cnt,
                        "d_led3" => counts[2] = cnt,
                        _ => {}
                    }
                    direct_mask |= self.chip.direct_disable_bit(&h.id);
                    if let Some(z) = self.chip.zone_index_for_header(&h.id) {
                        direct_zone_bits |= 1u32 << z;
                    }
                }
            }

            let count_enums = [
                led_count_to_enum(counts[0]),
                led_count_to_enum(counts[1]),
                led_count_to_enum(counts[2]),
            ];
            if self.session.last_led_enums != Some(count_enums) {
                let pkt = encode_led_count_packet(counts[0], counts[1], counts[2]);
                self.transport.set_feature(&pkt)?;
                self.session.last_led_enums = Some(count_enums);
            }

            if self.session.last_disable_mask != Some(direct_mask) {
                if self.chip == IteChip::It5711 {
                    self.transport.set_feature(&encode_sync_reset_packet())?;
                }
                self.transport
                    .set_feature(&encode_effect_engine_state_packet(direct_mask))?;
                if self.use_shared_cache {
                    thread::sleep(Duration::from_millis(25));
                }
                self.session.last_disable_mask = Some(direct_mask);
            }

            // Stream per-LED PktRGB data to every 5V ARGB header (repeating the rotating fan pattern).
            for h in self.info.headers.clone() {
                if h.kind != HeaderKind::Argb5V {
                    continue;
                }
                let Some(direct_cmd) = self.chip.direct_header_cmd(&h.id) else {
                    continue;
                };
                let (_enabled, strip) = request.effective_argb_strip(&h);
                let user_order = request
                    .headers
                    .iter()
                    .find(|c| c.id == h.id)
                    .map(|c| c.channel_order)
                    .unwrap_or(ChannelOrder::Rgb);
                let hw_order = self.hw_order_for_header(&h.id);
                for pkt in encode_direct_rgb_packets(direct_cmd, &strip, user_order, hw_order) {
                    self.transport.set_feature(&pkt)?;
                }
            }

            // Keep 12V RGB and unmapped motherboard zones smoothly synced with primary color
            // without touching the direct-mode ARGB zones.
            let non_direct_mask = self.chip.full_zone_mask() & !direct_zone_bits;
            let total = self.chip.total_zones();
            for zone_idx in 0..total {
                if (direct_zone_bits & (1u32 << zone_idx)) != 0 {
                    continue;
                }
                let mapped_header = self
                    .info
                    .headers
                    .iter()
                    .find(|h| self.chip.zone_index_for_header(&h.id) == Some(zone_idx));
                let (enabled, r, g, b) = if let Some(h) = mapped_header {
                    let (en, scaled, _, order) =
                        request.effective_header_rgb_at(h, zone_idx as usize);
                    let (r, g, b) = scaled.reorder(order);
                    (en, r, g, b)
                } else {
                    let scaled = request
                        .effective_zone_rgb(zone_idx as usize)
                        .scale_gamma(request.brightness);
                    (true, scaled.r, scaled.g, scaled.b)
                };
                let pkt = encode_zone_packet(
                    self.chip,
                    zone_idx,
                    HardwareMode::Static,
                    enabled,
                    r,
                    g,
                    b,
                    request.brightness,
                );
                self.transport.set_feature(&pkt)?;
            }
            if non_direct_mask != 0 {
                self.transport
                    .set_feature(&encode_apply_packet(non_direct_mask))?;
            }

            if request.save_to_flash {
                thread::sleep(Duration::from_millis(20));
                self.transport
                    .set_feature(&encode_simple_cmd_packet(CMD_SAVE_FLASH))?;
            }

            self.persist_session();
            return Ok(());
        }

        // Standard MCU effect / uniform / off path: ensure built-in hardware effect engine is enabled.
        let need_hw_enable =
            self.chip == IteChip::It5711 || self.session.last_disable_mask.unwrap_or(0) != 0;
        let transitioning_from_direct = self.session.last_disable_mask.unwrap_or(0) != 0;

        if need_hw_enable {
            if self.chip == IteChip::It5711 && (!self.use_shared_cache || self.session.last_disable_mask != Some(0x00)) {
                let sync_reset = encode_sync_reset_packet();
                self.transport.set_feature(&sync_reset)?;
            }
            if !self.use_shared_cache || self.session.last_disable_mask != Some(0x00) {
                let enable_hw = encode_effect_engine_state_packet(0x00);
                self.transport.set_feature(&enable_hw)?;
                if transitioning_from_direct && self.use_shared_cache {
                    thread::sleep(Duration::from_millis(25));
                }
            }
            self.session.last_disable_mask = Some(0x00);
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
                // Apply per-header channel order cleanly in software on ALL headers (both 5V ARGB & 12V RGB)
                // so switching RGB -> GRB -> BRG -> RGB always takes effect immediately and reversibly!
                let (r, g, b) = scaled.reorder(order);
                (en, r, g, b)
            } else {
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

        let apply_pkt = encode_apply_packet(self.chip.full_zone_mask());
        self.transport.set_feature(&apply_pkt)?;
        if request.save_to_flash {
            // Persist the just-applied zone state (including black/off) to MCU flash so soft-off
            // / S5 +5VSB keeps the same pattern after Windows is gone.
            thread::sleep(Duration::from_millis(20));
            self.transport
                .set_feature(&encode_simple_cmd_packet(CMD_SAVE_FLASH))?;
        }
        self.persist_session();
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
            fan_led_colors: Vec::new(),
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            smooth_rgb_scaling: false,
            gpu_steady_brightness: None,
        };

        ctrl.apply(&req).unwrap();
        let sent = &ctrl.transport.features;
        // 1 sync reset (0x31) + 1 effect-engine enable (0x32) + 11 zones (0x20..0x27, 0x90..0x92) + 1 apply (0x28)
        assert_eq!(sent.len(), 14);
        assert_eq!(&sent[0][0..3], &[0xCC, 0x31, 0x00]);
        assert_eq!(&sent[1][0..3], &[0xCC, 0x32, 0x00]);
        // Zone 5 (d_led1) at sent[7]: cmd 0x25, mask 0x20, max_bri 0xFF, BGR (CC,BB,AA)
        assert_eq!(sent[7][0], 0xCC);
        assert_eq!(sent[7][1], 0x25);
        assert_eq!(sent[7][2], 0x20);
        assert_eq!(sent[7][11], 0x01);
        assert_eq!(sent[7][12], 0xFF);
        assert_eq!(sent[7][14], 0xCC);
        assert_eq!(sent[7][15], 0xBB);
        assert_eq!(sent[7][16], 0xAA);
        // Zone 8 (extended) at sent[10]: cmd 0x90, mask 0x0100 LE
        assert_eq!(sent[10][1], 0x90);
        assert_eq!(&sent[10][2..4], &[0x00, 0x01]);
        // Final packet is Apply with full 11-bit mask 0x07FF
        assert_eq!(&sent[13][0..4], &[0xCC, 0x28, 0xFF, 0x07]);
    }

    #[test]
    fn channel_order_switches_reversibly_in_software_without_mutating_mcu_0x33() {
        let dev = HidDeviceInfo {
            path: "mock_order".into(),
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
        let mut ctrl = GigabyteIteController::new(
            IteChip::It5711,
            info,
            RecordingTransport {
                features: Vec::new(),
            },
        );

        let mut req = ApplyRequest {
            power_on: true,
            color: Rgb::new(0xFF, 0x20, 0x10),
            brightness: 100,
            mode: HardwareMode::Static,
            save_to_flash: false,
            headers: vec![HeaderConfig {
                id: "d_led1".into(),
                custom_name: None,
                enabled: true,
                color_override: None,
                led_count: 12,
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
        // Must NEVER send 0x33 during normal channel_order switch
        assert!(!ctrl.transport.features.iter().any(|p| p[1] == CMD_CALIBRATION));
        // Zone 5 (d_led1) has GRB software swap: R=0x20, G=0xFF, B=0x10 -> wire BGR=(0x10, 0xFF, 0x20)
        let z5_grb = ctrl.transport.features.iter().find(|p| p[1] == 0x25).unwrap();
        assert_eq!(&z5_grb[14..17], &[0x10, 0xFF, 0x20]);

        // Switching back to RGB restores exact RGB immediately!
        ctrl.transport.features.clear();
        req.headers[0].channel_order = ChannelOrder::Rgb;
        ctrl.apply(&req).unwrap();
        let z5_rgb = ctrl.transport.features.iter().find(|p| p[1] == 0x25).unwrap();
        assert_eq!(&z5_rgb[14..17], &[0x10, 0x20, 0xFF]);
    }

    #[test]
    fn direct_per_fan_rgb_streams_chunked_packets_on_all_3_it5711_argb_headers() {
        let dev = HidDeviceInfo {
            path: "mock_direct".into(),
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
        let mut ctrl = GigabyteIteController::new(
            IteChip::It5711,
            info,
            RecordingTransport {
                features: Vec::new(),
            },
        );

        let red = Rgb::new(255, 0, 0);
        let blue = Rgb::new(0, 0, 255);
        let req = ApplyRequest {
            power_on: true,
            color: red,
            brightness: 100,
            mode: HardwareMode::Static,
            save_to_flash: false,
            headers: vec![
                HeaderConfig {
                    id: "d_led1".into(),
                    custom_name: None,
                    enabled: true,
                    color_override: None,
                    led_count: 24,
                    channel_order: ChannelOrder::Rgb,
                },
                HeaderConfig {
                    id: "d_led2".into(),
                    custom_name: None,
                    enabled: true,
                    color_override: None,
                    led_count: 12,
                    channel_order: ChannelOrder::Rgb,
                },
                HeaderConfig {
                    id: "d_led3".into(),
                    custom_name: None,
                    enabled: true,
                    color_override: None,
                    led_count: 12,
                    channel_order: ChannelOrder::Rgb,
                },
            ],
            zone_colors: Vec::new(),
            fan_led_colors: vec![red, red, red, red, red, red, blue, blue, blue, blue, blue, blue],
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            smooth_rgb_scaling: true,
            gpu_steady_brightness: None,
        };

        ctrl.apply(&req).unwrap();
        let sent = &ctrl.transport.features;
        // 0x34 LED count packet emitted
        assert!(sent.iter().any(|p| p[1] == CMD_SET_LED_COUNT));
        // 0x32 direct disable mask = 0x01 | 0x02 | 0x08 = 0x0B
        assert!(sent
            .iter()
            .any(|p| p[1] == CMD_EFFECT_ENGINE_STATE && p[2] == 0x0B));
        // Direct packets sent to d_led1 (0x58, 2 chunks for 24 LEDs), d_led2 (0x59), d_led3 (0x62)
        let d1: Vec<_> = sent.iter().filter(|p| p[1] == CMD_DIRECT_D_LED1).collect();
        let d2: Vec<_> = sent.iter().filter(|p| p[1] == CMD_DIRECT_D_LED2).collect();
        let d3: Vec<_> = sent.iter().filter(|p| p[1] == CMD_DIRECT_D_LED3).collect();
        assert_eq!(d1.len(), 2);
        assert_eq!(d1[0][4], 19 * 3);
        assert_eq!(d1[1][4], 5 * 3);
        // LED 0 on d_led1 is Red in GRB wire order: [0, 255, 0]
        assert_eq!(&d1[0][5..8], &[0, 255, 0]);
        // LED 6 on d_led1 is Blue in GRB wire order: [0, 0, 255]
        assert_eq!(&d1[0][5 + 6 * 3..8 + 6 * 3], &[0, 0, 255]);
        assert_eq!(d2.len(), 1);
        assert_eq!(d3.len(), 1);
        // Non-direct Apply mask excludes bits 5,6,7 (0x00E0): 0x07FF & !0x00E0 = 0x071F
        let apply = sent.last().unwrap();
        assert_eq!(&apply[0..4], &[0xCC, CMD_APPLY, 0x1F, 0x07]);
    }

    #[test]
    fn gigabyte_off_mode_clears_all_zones_cleanly() {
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
            fan_led_colors: Vec::new(),
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            smooth_rgb_scaling: false,
            gpu_steady_brightness: None,
        };
        ctrl.apply(&req).unwrap();
        let sent = &ctrl.transport.features;
        for pkt in &sent[0..8] {
            assert_eq!(pkt[12], 0);
            assert_eq!(&pkt[14..17], &[0, 0, 0]);
        }
        // Apply commit then MCU flash-save so soft-off keeps black.
        let apply = sent.iter().rev().nth(1).expect("apply packet");
        assert_eq!(&apply[0..4], &[0xCC, 0x28, 0xFF, 0x00]);
        let save = sent.last().unwrap();
        assert_eq!(save[0], REPORT_ID);
        assert_eq!(save[1], CMD_SAVE_FLASH);
    }

    #[test]
    fn spatial_per_header_strips_drive_distinct_argb_and_12v_colors() {
        let dev = HidDeviceInfo {
            path: "mock_spatial".into(),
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
        let mut ctrl = GigabyteIteController::new(
            IteChip::It5711,
            info,
            RecordingTransport {
                features: Vec::new(),
            },
        );

        let red = Rgb::new(255, 0, 0);
        let green = Rgb::new(0, 255, 0);
        let blue = Rgb::new(0, 0, 255);
        let req = ApplyRequest {
            power_on: true,
            color: Rgb::WHITE,
            brightness: 100,
            mode: HardwareMode::Static,
            save_to_flash: false,
            headers: vec![
                HeaderConfig {
                    id: "d_led1".into(),
                    custom_name: None,
                    enabled: true,
                    color_override: None,
                    led_count: 4,
                    channel_order: ChannelOrder::Rgb,
                },
                HeaderConfig {
                    id: "d_led2".into(),
                    custom_name: None,
                    enabled: true,
                    color_override: None,
                    led_count: 4,
                    channel_order: ChannelOrder::Rgb,
                },
                HeaderConfig {
                    id: "led_c1".into(),
                    custom_name: None,
                    enabled: true,
                    color_override: None,
                    led_count: 1,
                    channel_order: ChannelOrder::Rgb,
                },
            ],
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            header_led_colors: vec![
                ("d_led1".into(), vec![red, red, red, red]),
                ("d_led2".into(), vec![blue, blue, blue, blue]),
                ("led_c1".into(), vec![green]),
            ],
            gpu_zone_colors: Vec::new(),
            smooth_rgb_scaling: true,
            gpu_steady_brightness: None,
        };

        ctrl.apply(&req).unwrap();
        let sent = &ctrl.transport.features;
        let d1 = sent.iter().find(|p| p[1] == CMD_DIRECT_D_LED1).unwrap();
        let d2 = sent.iter().find(|p| p[1] == CMD_DIRECT_D_LED2).unwrap();
        // Direct GRB wire order: Red = [0, 255, 0], Blue = [0, 0, 255]
        assert_eq!(&d1[5..8], &[0, 255, 0]);
        assert_eq!(&d2[5..8], &[0, 0, 255]);
        // 12V led_c1 is zone 0 (cmd 0x20), BGR wire order: Green = [0, 255, 0]
        let z0 = sent.iter().find(|p| p[1] == 0x20).unwrap();
        assert_eq!(&z0[14..17], &[0, 255, 0]);
    }

    #[test]
    fn it5711_breathing_caps_max_brightness_at_100_and_preserves_bgr_white_and_primaries() {
        let samples = [
            (Rgb::WHITE, [255, 255, 255]),
            (Rgb::new(255, 0, 0), [0, 0, 255]),
            (Rgb::new(0, 255, 0), [0, 255, 0]),
            (Rgb::new(0, 0, 255), [255, 0, 0]),
            (Rgb::new(0xCE, 0xA9, 0x72), [0x72, 0xA9, 0xCE]),
        ];

        for chip in [IteChip::It5711, IteChip::It5702, IteChip::It8297] {
            for (rgb, expected_bgr) in samples {
                let pkt = encode_zone_packet(
                    chip,
                    5,
                    HardwareMode::Breathing,
                    true,
                    rgb.r,
                    rgb.g,
                    rgb.b,
                    100,
                );
                assert_eq!(pkt[0], REPORT_ID);
                assert_eq!(pkt[1], 0x25);
                assert_eq!(pkt[11], 0x02);
                assert_eq!(
                    pkt[12], BREATHING_MAX_BRIGHTNESS,
                    "EFFECT_PULSE max_brightness must be capped at 0x64 (100) on {chip:?}"
                );
                assert_eq!(pkt[13], 0x00);
                assert_eq!(&pkt[14..17], &expected_bgr);
                assert_eq!(u16::from_le_bytes([pkt[22], pkt[23]]), 1000);
                assert_eq!(u16::from_le_bytes([pkt[24], pkt[25]]), 1000);
                assert_eq!(u16::from_le_bytes([pkt[26], pkt[27]]), 200);
                assert_eq!(pkt[30], 0x00);
            }
        }
    }
}
