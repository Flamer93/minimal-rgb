use rgb_core::{
    ApplyRequest, Controller, ControllerInfo, DriverError, HardwareMode, HeaderInfo, HeaderKind,
    HidDeviceInfo, HidTransport, Vendor,
};

/// Standard USB HID Lighting and Illumination (LampArray) Usage Page & Usage.
pub const USAGE_PAGE_LAMPARRAY: u16 = 0x0059;
pub const USAGE_LAMPARRAY: u16 = 0x0001;

pub const REPORT_ID_ATTRIBUTES: u8 = 0x01;
pub const REPORT_ID_RANGE_UPDATE: u8 = 0x05;
pub const REPORT_ID_CONTROL: u8 = 0x06;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LampArrayAttributes {
    pub lamp_count: u16,
    pub width_um: u32,
    pub height_um: u32,
    pub depth_um: u32,
    pub kind: u32,
    pub min_update_interval_us: u32,
}

impl LampArrayAttributes {
    pub fn parse(buf: &[u8]) -> Option<Self> {
        if buf.len() < 23 || buf[0] != REPORT_ID_ATTRIBUTES {
            return None;
        }
        Some(Self {
            lamp_count: u16::from_le_bytes([buf[1], buf[2]]),
            width_um: u32::from_le_bytes([buf[3], buf[4], buf[5], buf[6]]),
            height_um: u32::from_le_bytes([buf[7], buf[8], buf[9], buf[10]]),
            depth_um: u32::from_le_bytes([buf[11], buf[12], buf[13], buf[14]]),
            kind: u32::from_le_bytes([buf[15], buf[16], buf[17], buf[18]]),
            min_update_interval_us: u32::from_le_bytes([buf[19], buf[20], buf[21], buf[22]]),
        })
    }

    pub const fn kind_name(self) -> &'static str {
        match self.kind {
            1 => "Keyboard",
            2 => "Mouse",
            3 => "GameController",
            4 => "Peripheral",
            5 => "Scene",
            6 => "Notification",
            7 => "Chassis",
            8 => "Wearable",
            9 => "Furniture",
            10 => "Art",
            _ => "Unknown",
        }
    }
}

pub fn matches_device(dev: &HidDeviceInfo) -> bool {
    dev.usage_page == USAGE_PAGE_LAMPARRAY
        && dev.usage == USAGE_LAMPARRAY
        && dev.feature_report_len >= 23
}

pub fn controller_info_for_device(
    dev: &HidDeviceInfo,
    attrs: Option<LampArrayAttributes>,
) -> ControllerInfo {
    let lamp_count = attrs.map(|a| a.lamp_count.max(1)).unwrap_or(1);
    let suffix = match attrs {
        Some(a) => format!(" ({}, {} lamps)", a.kind_name(), a.lamp_count),
        None => String::new(),
    };
    let prod = if dev.product.is_empty() {
        format!("HID LampArray {:04X}:{:04X}", dev.vid, dev.pid)
    } else {
        format!("{} LampArray", dev.product)
    };
    ControllerInfo {
        vendor: Vendor::LampArray,
        name: format!("{prod}{suffix}"),
        vid: dev.vid,
        pid: dev.pid,
        device_path: dev.path.clone(),
        headers: vec![HeaderInfo {
            id: "lamparray_all".into(),
            name: format!("LampArray ({lamp_count} lamp(s))"),
            kind: HeaderKind::Onboard,
            default_led_count: lamp_count,
            max_led_count: lamp_count,
        }],
        supported_modes: vec![HardwareMode::Static],
        supports_flash_save: false,
    }
}

/// Pure read-only query of `LampArrayAttributesReport` (Report ID `0x01`).
pub fn read_attributes<T: HidTransport>(
    transport: &mut T,
    feature_report_len: usize,
) -> Option<LampArrayAttributes> {
    let len = feature_report_len.max(23);
    let mut buf = vec![0u8; len];
    buf[0] = REPORT_ID_ATTRIBUTES;
    transport.get_feature(&mut buf).ok()?;
    LampArrayAttributes::parse(&buf)
}

/// Encode `LampArrayControlReport` (Report ID `0x06`, autonomous mode = 0 for host control).
pub fn encode_control_report(feature_report_len: usize, autonomous: bool) -> Vec<u8> {
    let mut buf = vec![0u8; feature_report_len.max(2)];
    buf[0] = REPORT_ID_CONTROL;
    buf[1] = if autonomous { 0x01 } else { 0x00 };
    buf
}

/// Encode `LampRangeUpdateReport` (Report ID `0x05`) setting lamps `0..=last_id` to `(r, g, b, intensity)`.
pub fn encode_range_update_report(
    feature_report_len: usize,
    lamp_count: u16,
    r: u8,
    g: u8,
    b: u8,
    intensity: u8,
) -> Vec<u8> {
    let mut buf = vec![0u8; feature_report_len.max(10)];
    let end_id = lamp_count.saturating_sub(1);
    buf[0] = REPORT_ID_RANGE_UPDATE;
    buf[1] = 0x01; // LampUpdateFlags::UpdateComplete
    buf[2..4].copy_from_slice(&0u16.to_le_bytes());
    buf[4..6].copy_from_slice(&end_id.to_le_bytes());
    buf[6] = r;
    buf[7] = g;
    buf[8] = b;
    buf[9] = intensity;
    buf
}

pub struct HidLampArrayController<T: HidTransport> {
    info: ControllerInfo,
    feature_report_len: usize,
    lamp_count: u16,
    transport: T,
}

impl<T: HidTransport> HidLampArrayController<T> {
    pub fn new(info: ControllerInfo, feature_report_len: usize, lamp_count: u16, transport: T) -> Self {
        Self {
            info,
            feature_report_len: feature_report_len.max(23),
            lamp_count: lamp_count.max(1),
            transport,
        }
    }
}

impl<T: HidTransport> Controller for HidLampArrayController<T> {
    fn info(&self) -> &ControllerInfo {
        &self.info
    }

    fn apply(&mut self, request: &ApplyRequest) -> Result<(), DriverError> {
        let Some(hdr) = self.info.headers.first() else {
            return Ok(());
        };
        let (enabled, scaled, _, _) = request.effective_header_rgb(hdr);
        let ctrl_pkt = encode_control_report(self.feature_report_len, false);
        self.transport.set_feature(&ctrl_pkt)?;

        let intensity = if enabled { 255 } else { 0 };
        let update_pkt = encode_range_update_report(
            self.feature_report_len,
            self.lamp_count,
            scaled.r,
            scaled.g,
            scaled.b,
            intensity,
        );
        self.transport.set_feature(&update_pkt)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_it5711_lamparray_attributes_fixture() {
        // Real captured read-only Report ID 0x01 from Gigabyte B850 EAGLE WIFI7 ICE (ITE IT5711 MI_00)
        let raw: [u8; 23] = [
            0x01, 0x01, 0x00, 0x10, 0x27, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x07, 0x00, 0x00, 0x00, 0x2C, 0x01, 0x00, 0x00,
        ];
        let attrs = LampArrayAttributes::parse(&raw).unwrap();
        assert_eq!(attrs.lamp_count, 1);
        assert_eq!(attrs.width_um, 10000);
        assert_eq!(attrs.kind, 7);
        assert_eq!(attrs.kind_name(), "Chassis");
        assert_eq!(attrs.min_update_interval_us, 300);
    }

    #[test]
    fn encodes_lamparray_range_update() {
        let pkt = encode_range_update_report(51, 8, 255, 107, 0, 255);
        assert_eq!(pkt.len(), 51);
        assert_eq!(pkt[0], 0x05);
        assert_eq!(pkt[1], 0x01);
        assert_eq!(u16::from_le_bytes([pkt[2], pkt[3]]), 0);
        assert_eq!(u16::from_le_bytes([pkt[4], pkt[5]]), 7);
        assert_eq!(&pkt[6..10], &[255, 107, 0, 255]);
    }
}
