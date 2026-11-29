use core::ffi::{c_char, c_int, c_void};
use core::mem::{size_of, transmute, zeroed};
use core::ptr::null_mut;
use rgb_core::{ApplyRequest, HardwareMode};
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

/// Gigabyte GPU RGB wire protocol variant detected over GPU I2C.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuRgbProtocol {
    /// Gigabyte RGB Fusion 2.0 Blackwell / RDNA 4 (RX 9060 XT, RX 9070, RTX 50-series) at I2C 0x75.
    GigabyteBlackwellRdna4,
    /// Legacy Gigabyte RGB Fusion 2.0 GPU (RX 6000/7000, RTX 30/40) at I2C 0x73/0x71/0x70/0x62.
    GigabyteFusion2Legacy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuDeviceInfo {
    pub name: String,
    pub backend: String,
    pub adapter_idx: i32,
    pub i2c_line: i32,
    pub i2c_addr: u8,
    pub protocol: GpuRgbProtocol,
    pub zone_count: u8,
}

impl GpuDeviceInfo {
    pub fn short_label(&self) -> String {
        format!("{} (I2C 0x{:02X})", self.name, self.i2c_addr)
    }
}

// ============================================================================
// Pure packet encoders (unit-tested without touching GPU hardware)
// ============================================================================

pub const BLACKWELL_I2C_ADDR: u8 = 0x75;
pub const BLACKWELL_REG_MODE: u8 = 0x12;
pub const BLACKWELL_REG_SAVE: u8 = 0x13;
pub const BLACKWELL_PROBE_CMD: u8 = 0x10;

pub fn encode_blackwell_probe_packet() -> [u8; 64] {
    let mut pkt = [0u8; 64];
    pkt[0] = BLACKWELL_PROBE_CMD;
    pkt[1] = 0x01;
    pkt
}

pub fn is_valid_blackwell_probe_response(resp: &[u8; 4]) -> bool {
    resp[0] == 0x01 && (resp[1] == 0x01 || resp[1] == 0x02) && resp[2] == 0x01
}

/// Encode a 64-byte Gigabyte RGB Fusion 2 Blackwell / RDNA 4 zone packet.
/// Layout: [0x12, 0x01, mode, speed, brightness(1..=10), R, G, B, 0x00, zone, 0x00, ...]
pub fn encode_blackwell_zone_packet(
    zone: u8,
    mode: HardwareMode,
    power_on: bool,
    r: u8,
    g: u8,
    b: u8,
    brightness_pct: u8,
) -> [u8; 64] {
    let mut pkt = [0u8; 64];
    pkt[0] = BLACKWELL_REG_MODE;
    pkt[1] = 0x01;
    pkt[9] = zone;

    if !power_on || mode == HardwareMode::Off || brightness_pct == 0 {
        // Static (0x01) with RGB (0, 0, 0) turns off every Gigabyte Blackwell / RDNA 4 zone reliably
        // (mode 0x00 is Direct on RX 9000 / RTX 5000 firmware and does not turn LEDs off on reg 0x12).
        pkt[2] = 0x01;
        pkt[3] = 0x03;
        pkt[4] = 0x01;
        pkt[5] = 0x00;
        pkt[6] = 0x00;
        pkt[7] = 0x00;
        return pkt;
    }

    let hw_mode = match mode {
        HardwareMode::Static | HardwareMode::MusicSync => 0x01,
        HardwareMode::Breathing => 0x02,
        HardwareMode::Flash => 0x03,
        HardwareMode::DoubleFlash => 0x04,
        HardwareMode::ColorCycle => 0x05,
        HardwareMode::Wave => 0x06,
        HardwareMode::Off => 0x00,
    };

    // Scale 1..=100% into Gigabyte's 0x01..=0x0A hardware brightness range.
    // Breathing requires brightness 0x0A per firmware quirk.
    // MusicSync pre-scales RGB smoothly in software so we keep full 0x0A headroom for smooth fades.
    let (hw_bri, out_r, out_g, out_b) = if mode == HardwareMode::Breathing {
        (0x0A, r, g, b)
    } else if mode == HardwareMode::MusicSync {
        let scaled = rgb_core::Rgb::new(r, g, b).scale_gamma(brightness_pct);
        (0x0A, scaled.r, scaled.g, scaled.b)
    } else {
        let b_step = (((brightness_pct.min(100) as u16 * 10) + 50) / 100).clamp(1, 10) as u8;
        (b_step, r, g, b)
    };

    pkt[2] = hw_mode;
    pkt[3] = 0x03; // normal speed (0x01..=0x06)
    pkt[4] = hw_bri;
    pkt[5] = out_r;
    pkt[6] = out_g;
    pkt[7] = out_b;
    pkt
}

pub fn encode_blackwell_save_packet() -> [u8; 64] {
    let mut pkt = [0u8; 64];
    pkt[0] = BLACKWELL_REG_SAVE;
    pkt[1] = 0x01;
    pkt
}

/// Encode an 8-byte legacy Gigabyte RGB Fusion 2 GPU packet (RX 6000/7000, RTX 30/40).
pub fn encode_legacy_gpu_mode_packet(
    mode: HardwareMode,
    power_on: bool,
    r: u8,
    g: u8,
    b: u8,
    brightness_pct: u8,
) -> ([u8; 8], [u8; 8]) {
    let mut color_pkt = [0x40, 0, 0, 0, 0, 0, 0, 0];
    let mut mode_pkt = [0x88, 0, 0, 0, 0, 0, 0, 0];

    if !power_on || mode == HardwareMode::Off || brightness_pct == 0 {
        mode_pkt[1] = 0x00;
        mode_pkt[2] = 0x00;
        return (color_pkt, mode_pkt);
    }

    color_pkt[1] = r;
    color_pkt[2] = g;
    color_pkt[3] = b;

    let hw_mode = match mode {
        HardwareMode::Static | HardwareMode::MusicSync => 0x01,
        HardwareMode::Breathing => 0x02,
        HardwareMode::Flash => 0x03,
        HardwareMode::DoubleFlash => 0x04,
        HardwareMode::ColorCycle => 0x05,
        HardwareMode::Wave => 0x06,
        HardwareMode::Off => 0x00,
    };
    let hw_bri = ((brightness_pct.min(100) as u16 * 100) / 100).clamp(1, 100) as u8;
    mode_pkt[1] = hw_mode;
    mode_pkt[2] = 0x03; // speed
    mode_pkt[3] = hw_bri;
    (color_pkt, mode_pkt)
}

// ============================================================================
// Runtime dynamic AMD ADL (`atiadlxx.dll`) FFI — zero hard dependency
// ============================================================================

const ADL_OK: c_int = 0;
const ADL_MAX_PATH: usize = 256;
const ADL_DL_I2C_ACTIONREAD: c_int = 1;
const ADL_DL_I2C_ACTIONWRITE: c_int = 2;

#[repr(C)]
struct AdlAdapterInfo {
    size: c_int,
    adapter_index: c_int,
    udid: [c_char; ADL_MAX_PATH],
    bus_number: c_int,
    device_number: c_int,
    function_number: c_int,
    vendor_id: c_int,
    adapter_name: [c_char; ADL_MAX_PATH],
    display_name: [c_char; ADL_MAX_PATH],
    present: c_int,
    exist: c_int,
    driver_path: [c_char; ADL_MAX_PATH],
    driver_path_ext: [c_char; ADL_MAX_PATH],
    pnp_string: [c_char; ADL_MAX_PATH],
    os_display_index: c_int,
}

#[repr(C)]
struct AdlI2c {
    size: c_int,
    line: c_int,
    address: c_int,
    offset: c_int,
    action: c_int,
    speed: c_int,
    data_size: c_int,
    data: *mut u8,
}

type AdlMallocCb = extern "C" fn(c_int) -> *mut c_void;
type FnAdl2Create = unsafe extern "C" fn(AdlMallocCb, c_int, *mut *mut c_void) -> c_int;
type FnAdl2Destroy = unsafe extern "C" fn(*mut c_void) -> c_int;
type FnAdl2NumAdapters = unsafe extern "C" fn(*mut c_void, *mut c_int) -> c_int;
type FnAdl2AdapterInfo = unsafe extern "C" fn(*mut c_void, *mut AdlAdapterInfo, c_int) -> c_int;
type FnAdl2I2c = unsafe extern "C" fn(*mut c_void, c_int, *mut AdlI2c) -> c_int;

extern "C" fn adl_malloc(size: c_int) -> *mut c_void {
    if size <= 0 {
        return null_mut();
    }
    let layout = core::alloc::Layout::from_size_align(size as usize, 8).unwrap();
    unsafe { std::alloc::alloc_zeroed(layout) as *mut c_void }
}

struct AdlSession {
    module: HMODULE,
    ctx: *mut c_void,
    destroy: FnAdl2Destroy,
    num_adapters: FnAdl2NumAdapters,
    adapter_info: FnAdl2AdapterInfo,
    i2c: FnAdl2I2c,
}

impl AdlSession {
    fn open() -> Option<Self> {
        let dll_w: Vec<u16> = "atiadlxx.dll\0".encode_utf16().collect();
        let module = unsafe { LoadLibraryW(dll_w.as_ptr()) };
        if module.is_null() {
            return None;
        }

        unsafe {
            let p_create = GetProcAddress(module, b"ADL2_Main_Control_Create\0".as_ptr());
            let p_destroy = GetProcAddress(module, b"ADL2_Main_Control_Destroy\0".as_ptr());
            let p_num = GetProcAddress(module, b"ADL2_Adapter_NumberOfAdapters_Get\0".as_ptr());
            let p_info = GetProcAddress(module, b"ADL2_Adapter_AdapterInfo_Get\0".as_ptr());
            let p_i2c = GetProcAddress(module, b"ADL2_Display_WriteAndReadI2C\0".as_ptr());

            let (Some(p_create), Some(p_destroy), Some(p_num), Some(p_info), Some(p_i2c)) =
                (p_create, p_destroy, p_num, p_info, p_i2c)
            else {
                FreeLibrary(module);
                return None;
            };

            let create: FnAdl2Create = transmute(p_create);
            let destroy: FnAdl2Destroy = transmute(p_destroy);
            let num_adapters: FnAdl2NumAdapters = transmute(p_num);
            let adapter_info: FnAdl2AdapterInfo = transmute(p_info);
            let i2c: FnAdl2I2c = transmute(p_i2c);

            let mut ctx: *mut c_void = null_mut();
            if create(adl_malloc, 1, &mut ctx) != ADL_OK || ctx.is_null() {
                FreeLibrary(module);
                return None;
            }

            Some(Self {
                module,
                ctx,
                destroy,
                num_adapters,
                adapter_info,
                i2c,
            })
        }
    }

    fn i2c_write(&self, adapter_idx: i32, line: i32, addr_7bit: u8, data: &mut [u8]) -> bool {
        let mut req = AdlI2c {
            size: size_of::<AdlI2c>() as c_int,
            line,
            address: (addr_7bit as c_int) << 1,
            offset: 0,
            action: ADL_DL_I2C_ACTIONWRITE,
            speed: 100,
            data_size: data.len() as c_int,
            data: data.as_mut_ptr(),
        };
        unsafe { (self.i2c)(self.ctx, adapter_idx, &mut req) == ADL_OK }
    }

    fn i2c_read(&self, adapter_idx: i32, line: i32, addr_7bit: u8, buf: &mut [u8]) -> bool {
        let mut req = AdlI2c {
            size: size_of::<AdlI2c>() as c_int,
            line,
            address: (addr_7bit as c_int) << 1,
            offset: 0,
            action: ADL_DL_I2C_ACTIONREAD,
            speed: 100,
            data_size: buf.len() as c_int,
            data: buf.as_mut_ptr(),
        };
        unsafe { (self.i2c)(self.ctx, adapter_idx, &mut req) == ADL_OK }
    }

    fn unique_adapters(&self) -> Vec<(i32, String, String)> {
        let mut count: c_int = 0;
        if unsafe { (self.num_adapters)(self.ctx, &mut count) } != ADL_OK || count <= 0 {
            return Vec::new();
        }
        let n = (count as usize).min(64);
        let mut infos: Vec<AdlAdapterInfo> = (0..n).map(|_| unsafe { zeroed() }).collect();
        let bytes = (n * size_of::<AdlAdapterInfo>()) as c_int;
        if unsafe { (self.adapter_info)(self.ctx, infos.as_mut_ptr(), bytes) } != ADL_OK {
            return Vec::new();
        }

        let mut seen_buses = Vec::new();
        let mut out = Vec::new();
        for info in &infos {
            if info.present == 0 && info.exist == 0 {
                continue;
            }
            if seen_buses.contains(&info.bus_number) {
                continue;
            }
            seen_buses.push(info.bus_number);
            let name = cstr_to_string(&info.adapter_name);
            let pnp = cstr_to_string(&info.pnp_string).to_ascii_uppercase();
            out.push((info.adapter_index, name, pnp));
        }
        out
    }
}

impl Drop for AdlSession {
    fn drop(&mut self) {
        unsafe {
            (self.destroy)(self.ctx);
            FreeLibrary(self.module);
        }
    }
}

fn cstr_to_string(buf: &[c_char]) -> String {
    let bytes: Vec<u8> = buf
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).trim().to_string()
}

/// Detect any supported user-mode GPU RGB controller (currently Gigabyte AMD Radeon RX 6000/7000/9000
/// via inbox `atiadlxx.dll`). Never installs or requires a kernel driver.
pub fn detect_gpu_rgb() -> Vec<GpuDeviceInfo> {
    let mut found = Vec::new();
    let Some(adl) = AdlSession::open() else {
        return found;
    };

    for (adapter_idx, raw_name, pnp) in adl.unique_adapters() {
        // Only probe Gigabyte subsystem cards (PCI subsystem vendor 1458) to avoid touching unrelated GPUs.
        let is_gigabyte = pnp.contains("SUBSYS_") && pnp.contains("1458");
        if !is_gigabyte {
            continue;
        }

        let display_name = if raw_name.to_ascii_lowercase().contains("gigabyte") {
            raw_name.clone()
        } else {
            format!("Gigabyte {raw_name}")
        };

        // 1) Probe Gigabyte RGB Fusion 2.0 Blackwell / RDNA 4 controller at I2C 0x75
        let mut matched = false;
        for line in 1..=6 {
            let mut probe = encode_blackwell_probe_packet();
            if adl.i2c_write(adapter_idx, line, BLACKWELL_I2C_ADDR, &mut probe) {
                let mut resp = [0u8; 4];
                if adl.i2c_read(adapter_idx, line, BLACKWELL_I2C_ADDR, &mut resp)
                    && is_valid_blackwell_probe_response(&resp)
                {
                    found.push(GpuDeviceInfo {
                        name: display_name.clone(),
                        backend: "AMD ADL I2C".into(),
                        adapter_idx,
                        i2c_line: line,
                        i2c_addr: BLACKWELL_I2C_ADDR,
                        protocol: GpuRgbProtocol::GigabyteBlackwellRdna4,
                        zone_count: 6,
                    });
                    matched = true;
                    break;
                }
            }
        }
        if matched {
            continue;
        }

        // 2) Probe legacy Gigabyte RGB Fusion 2.0 GPU controller (0x73, 0x71, 0x70, 0x62)
        for &addr in &[0x73u8, 0x71, 0x70, 0x62] {
            let mut hit = false;
            for line in 1..=6 {
                let mut probe = [0xABu8, 0, 0, 0, 0, 0, 0, 0];
                if adl.i2c_write(adapter_idx, line, addr, &mut probe) {
                    let mut resp = [0u8; 4];
                    if adl.i2c_read(adapter_idx, line, addr, &mut resp) && resp[0] == 0xAB {
                        found.push(GpuDeviceInfo {
                            name: display_name.clone(),
                            backend: "AMD ADL I2C".into(),
                            adapter_idx,
                            i2c_line: line,
                            i2c_addr: addr,
                            protocol: GpuRgbProtocol::GigabyteFusion2Legacy,
                            zone_count: 1,
                        });
                        hit = true;
                        break;
                    }
                }
            }
            if hit {
                break;
            }
        }
    }

    found
}

/// Apply the current lighting state to a detected GPU RGB controller.
pub fn apply_to_gpu(gpu: &GpuDeviceInfo, req: &ApplyRequest) -> Result<(), String> {
    let adl = AdlSession::open().ok_or_else(|| "atiadlxx.dll unavailable".to_string())?;

    match gpu.protocol {
        GpuRgbProtocol::GigabyteBlackwellRdna4 => {
            for zone in 0..gpu.zone_count {
                let zc = req.effective_zone_rgb(zone as usize);
                let effective_mode = if req.smooth_rgb_scaling && req.power_on && req.mode != HardwareMode::Off {
                    HardwareMode::MusicSync
                } else {
                    req.mode
                };
                let mut pkt = encode_blackwell_zone_packet(
                    zone,
                    effective_mode,
                    req.power_on,
                    zc.r,
                    zc.g,
                    zc.b,
                    req.brightness,
                );
                if !adl.i2c_write(gpu.adapter_idx, gpu.i2c_line, gpu.i2c_addr, &mut pkt) {
                    return Err(format!(
                        "AMD ADL I2C write failed on {} zone {}",
                        gpu.name, zone
                    ));
                }
            }
            if req.save_to_flash {
                let mut save = encode_blackwell_save_packet();
                let _ = adl.i2c_write(gpu.adapter_idx, gpu.i2c_line, gpu.i2c_addr, &mut save);
            }
            Ok(())
        }
        GpuRgbProtocol::GigabyteFusion2Legacy => {
            let zc = req.effective_zone_rgb(0);
            let (mut color_pkt, mut mode_pkt) = encode_legacy_gpu_mode_packet(
                req.mode,
                req.power_on,
                zc.r,
                zc.g,
                zc.b,
                req.brightness,
            );
            if !adl.i2c_write(gpu.adapter_idx, gpu.i2c_line, gpu.i2c_addr, &mut color_pkt)
                || !adl.i2c_write(gpu.adapter_idx, gpu.i2c_line, gpu.i2c_addr, &mut mode_pkt)
            {
                return Err(format!("AMD ADL I2C write failed on {}", gpu.name));
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blackwell_probe_packet_and_response_validation() {
        let probe = encode_blackwell_probe_packet();
        assert_eq!(probe[0], 0x10);
        assert_eq!(probe[1], 0x01);
        assert!(probe[2..].iter().all(|&b| b == 0));

        assert!(is_valid_blackwell_probe_response(&[0x01, 0x01, 0x01, 0x00]));
        assert!(is_valid_blackwell_probe_response(&[0x01, 0x02, 0x01, 0x10]));
        assert!(!is_valid_blackwell_probe_response(&[0x00, 0x00, 0x00, 0x00]));
        assert!(!is_valid_blackwell_probe_response(&[0xAB, 0x01, 0x01, 0x00]));
    }

    #[test]
    fn blackwell_zone_packets_encode_modes_and_off() {
        let pkt = encode_blackwell_zone_packet(3, HardwareMode::Static, true, 0x11, 0x22, 0x33, 80);
        assert_eq!(pkt[0], 0x12);
        assert_eq!(pkt[1], 0x01);
        assert_eq!(pkt[2], 0x01); // Static
        assert_eq!(pkt[4], 8); // 80% -> 8/10
        assert_eq!(&pkt[5..8], &[0x11, 0x22, 0x33]);
        assert_eq!(pkt[9], 3);

        let breath = encode_blackwell_zone_packet(0, HardwareMode::Breathing, true, 255, 0, 0, 30);
        assert_eq!(breath[2], 0x02);
        assert_eq!(breath[4], 0x0A); // breathing quirk forces max brightness

        let dbl = encode_blackwell_zone_packet(1, HardwareMode::DoubleFlash, true, 0, 255, 0, 100);
        assert_eq!(dbl[2], 0x04);

        let wave = encode_blackwell_zone_packet(2, HardwareMode::Wave, true, 0, 0, 255, 100);
        assert_eq!(wave[2], 0x06);

        let off = encode_blackwell_zone_packet(0, HardwareMode::Static, false, 255, 255, 255, 100);
        assert_eq!(off[2], 0x01);
        assert_eq!(&off[5..8], &[0, 0, 0]);
    }
}
