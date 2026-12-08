use core::ffi::{c_char, c_int, c_void};
use core::mem::{size_of, transmute, zeroed};
use core::ptr::null_mut;
use rgb_core::{ApplyRequest, HardwareMode};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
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
        HardwareMode::Static | HardwareMode::MusicSync | HardwareMode::Cycle | HardwareMode::Comet => 0x01,
        HardwareMode::Breathing => 0x02,
        HardwareMode::Wave | HardwareMode::Sweep => 0x06,
        HardwareMode::Off => 0x00,
    };

    // Scale 1..=100% into Gigabyte's 0x01..=0x0A hardware brightness range.
    // Breathing requires hardware brightness 0x0A per firmware quirk, so we gamma-scale RGB in
    // software (matching MusicSync) so GPU Breathing obeys the Brightness slider accurately.
    let (hw_bri, out_r, out_g, out_b) =
        if mode == HardwareMode::Breathing || mode == HardwareMode::MusicSync {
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
        HardwareMode::Static | HardwareMode::MusicSync | HardwareMode::Cycle | HardwareMode::Comet => 0x01,
        HardwareMode::Breathing => 0x02,
        HardwareMode::Wave | HardwareMode::Sweep => 0x06,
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

        let candidates: Vec<(i32, i32, bool, bool, String, String)> = infos
            .iter()
            .map(|info| {
                (
                    info.adapter_index,
                    info.bus_number,
                    info.present != 0,
                    info.exist != 0,
                    cstr_to_string(&info.adapter_name),
                    cstr_to_string(&info.pnp_string).to_ascii_uppercase(),
                )
            })
            .collect();
        select_unique_adapters(&candidates)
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

/// Deduplicate ADL adapter entries by PCI bus, preferring active (`present`) outputs over
/// disconnected (`exist`-only) display entries on the same GPU.
fn select_unique_adapters(
    candidates: &[(i32, i32, bool, bool, String, String)],
) -> Vec<(i32, String, String)> {
    let mut buses: Vec<i32> = Vec::new();
    for &(_, bus, present, exist, _, _) in candidates {
        if (present || exist) && !buses.contains(&bus) {
            buses.push(bus);
        }
    }

    let mut out = Vec::new();
    for bus in buses {
        let picked = candidates
            .iter()
            .find(|&&(_, b, present, _, _, _)| b == bus && present)
            .or_else(|| {
                candidates
                    .iter()
                    .find(|&&(_, b, _, exist, _, _)| b == bus && exist)
            });
        if let Some((adapter_idx, _, _, _, name, pnp)) = picked {
            out.push((*adapter_idx, name.clone(), pnp.clone()));
        }
    }
    out
}

trait GpuI2cTransport {
    fn i2c_write(&mut self, adapter_idx: i32, line: i32, addr_7bit: u8, data: &mut [u8]) -> bool;
    fn i2c_read(&mut self, adapter_idx: i32, line: i32, addr_7bit: u8, buf: &mut [u8]) -> bool;
    fn sleep(&mut self, dur: Duration);
}

impl GpuI2cTransport for AdlSession {
    fn i2c_write(&mut self, adapter_idx: i32, line: i32, addr_7bit: u8, data: &mut [u8]) -> bool {
        AdlSession::i2c_write(self, adapter_idx, line, addr_7bit, data)
    }

    fn i2c_read(&mut self, adapter_idx: i32, line: i32, addr_7bit: u8, buf: &mut [u8]) -> bool {
        AdlSession::i2c_read(self, adapter_idx, line, addr_7bit, buf)
    }

    fn sleep(&mut self, dur: Duration) {
        if !dur.is_zero() {
            thread::sleep(dur);
        }
    }
}

/// Gigabyte Blackwell / RDNA 4 (`0x75`) enforces a ~600ms cooldown after a `0x10 0x01` probe
/// read; retrying before that window expires returns `ADL_ERR` and extends the lockout.
const BLACKWELL_PROBE_COOLDOWN: Duration = Duration::from_millis(750);
const BLACKWELL_OFF_CONFIRM_DELAY: Duration = Duration::from_millis(25);
const LIVE_WRITE_RETRY_MS: &[u64] = &[20, 80, 300];
const OFF_WRITE_RETRY_MS: &[u64] = &[25, 100, 350, 650];

static GPU_I2C_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static LAST_BLACKWELL_PROBE: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();

fn gpu_i2c_lock() -> &'static Mutex<()> {
    GPU_I2C_LOCK.get_or_init(|| Mutex::new(()))
}

fn last_blackwell_probe() -> &'static Mutex<Option<Instant>> {
    LAST_BLACKWELL_PROBE.get_or_init(|| Mutex::new(None))
}

pub fn is_power_off_request(req: &ApplyRequest) -> bool {
    !req.power_on || req.mode == HardwareMode::Off || req.brightness == 0
}

fn is_gigabyte_igpu_pnp(pnp: &str) -> bool {
    pnp.contains("SUBSYS_D0001458")
}

fn probe_blackwell_line<T: GpuI2cTransport>(
    transport: &mut T,
    adapter_idx: i32,
    line: i32,
) -> (bool, bool) {
    let mut probe = encode_blackwell_probe_packet();
    let write_ok = transport.i2c_write(adapter_idx, line, BLACKWELL_I2C_ADDR, &mut probe);
    if !write_ok {
        return (false, false);
    }
    let mut resp = [0u8; 4];
    let valid = transport.i2c_read(adapter_idx, line, BLACKWELL_I2C_ADDR, &mut resp)
        && is_valid_blackwell_probe_response(&resp);
    (true, valid)
}

fn detect_gpu_rgb_with_transport<T: GpuI2cTransport>(
    transport: &mut T,
    adapters: &[(i32, String, String)],
    last_probe_elapsed: Option<Duration>,
) -> Vec<GpuDeviceInfo> {
    let mut found = Vec::new();
    let mut waited_in_process_cooldown = false;

    for (adapter_idx, raw_name, pnp) in adapters {
        let adapter_idx = *adapter_idx;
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

        if !waited_in_process_cooldown {
            if let Some(elapsed) = last_probe_elapsed {
                if elapsed < BLACKWELL_PROBE_COOLDOWN {
                    transport.sleep(BLACKWELL_PROBE_COOLDOWN - elapsed);
                }
            }
            waited_in_process_cooldown = true;
        }

        // 1) Probe Gigabyte RGB Fusion 2.0 Blackwell / RDNA 4 controller at I2C 0x75.
        // Try line 1 first (standard Gigabyte RDNA 4 / Blackwell bus); if the MCU ACK'd 0x75 on
        // write but NACK'd the read due to its ~600ms probe cooldown, wait quietly before retrying
        // rather than hammering other lines/addresses (which resets the MCU lockout timer).
        let mut matched = false;
        let mut acked_lines: Vec<i32> = Vec::new();
        for line in 1..=6 {
            let (write_ok, valid) = probe_blackwell_line(transport, adapter_idx, line);
            if valid {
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
            if write_ok {
                acked_lines.push(line);
                if line == 1 {
                    // Line 1 ACK'd 0x75 on write — do not disturb the bus with lines 2..=6 before
                    // letting the MCU's probe cooldown expire.
                    break;
                }
            }
        }
        if matched {
            continue;
        }

        if !acked_lines.is_empty() {
            transport.sleep(BLACKWELL_PROBE_COOLDOWN);
            for &line in &acked_lines {
                let (_, valid) = probe_blackwell_line(transport, adapter_idx, line);
                if valid {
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
            if matched {
                continue;
            }
        }

        // 2) Probe legacy Gigabyte RGB Fusion 2.0 GPU controller (0x73, 0x71, 0x70, 0x62)
        for &addr in &[0x73u8, 0x71, 0x70, 0x62] {
            let mut hit = false;
            for line in 1..=6 {
                let mut probe = [0xABu8, 0, 0, 0, 0, 0, 0, 0];
                if transport.i2c_write(adapter_idx, line, addr, &mut probe) {
                    let mut resp = [0u8; 4];
                    if transport.i2c_read(adapter_idx, line, addr, &mut resp) && resp[0] == 0xAB {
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
                matched = true;
                break;
            }
        }
        if matched {
            continue;
        }

        // 3) If a discrete Gigabyte GPU was in the middle of an MCU I2C lockout (even the initial
        // 0x75 write returned NACK), give it one quiet cooldown window and retry line 1 once.
        if acked_lines.is_empty() && !is_gigabyte_igpu_pnp(pnp) {
            transport.sleep(BLACKWELL_PROBE_COOLDOWN);
            let (_, valid) = probe_blackwell_line(transport, adapter_idx, 1);
            if valid {
                found.push(GpuDeviceInfo {
                    name: display_name,
                    backend: "AMD ADL I2C".into(),
                    adapter_idx,
                    i2c_line: 1,
                    i2c_addr: BLACKWELL_I2C_ADDR,
                    protocol: GpuRgbProtocol::GigabyteBlackwellRdna4,
                    zone_count: 6,
                });
            }
        }
    }

    found
}

fn write_with_retry<T: GpuI2cTransport>(
    transport: &mut T,
    adapter_idx: i32,
    line: i32,
    addr: u8,
    pkt: &[u8],
    retry_delays_ms: &[u64],
) -> bool {
    let mut buf = pkt.to_vec();
    if transport.i2c_write(adapter_idx, line, addr, &mut buf) {
        return true;
    }
    for &delay_ms in retry_delays_ms {
        transport.sleep(Duration::from_millis(delay_ms));
        buf.copy_from_slice(pkt);
        if transport.i2c_write(adapter_idx, line, addr, &mut buf) {
            return true;
        }
    }
    false
}

fn effective_gpu_mode(req: &ApplyRequest) -> HardwareMode {
    if !req.power_on || req.mode == HardwareMode::Off {
        return req.mode;
    }
    // Multi-colour lock: steady Static first swatch — never breathe/cycle/MusicSync on GPU.
    if req.gpu_holds_steady_first_color() {
        return HardwareMode::Static;
    }
    if req.smooth_rgb_scaling {
        HardwareMode::MusicSync
    } else {
        req.mode
    }
}

/// How many Blackwell zones to touch for one apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuZoneWriteMode {
    /// Every zone (default; required for off, distinct zone colours, and periodic latch).
    AllZones,
    /// When all zones share one RGB, refresh only zone 0 (animation hot path).
    /// Callers must still issue [`GpuZoneWriteMode::AllZones`] periodically and on colour changes.
    SolidLeadZone,
}

fn apply_blackwell_pass<T: GpuI2cTransport>(
    transport: &mut T,
    gpu: &GpuDeviceInfo,
    req: &ApplyRequest,
    retry_delays_ms: &[u64],
    zones: &[u8],
) -> Vec<u8> {
    let mut failed_zones = Vec::new();
    let brightness = req.effective_gpu_brightness();
    let effective_mode = effective_gpu_mode(req);
    for &zone in zones {
        let zc = req.effective_gpu_zone_rgb(zone as usize);
        let pkt = encode_blackwell_zone_packet(
            zone,
            effective_mode,
            req.power_on,
            zc.r,
            zc.g,
            zc.b,
            brightness,
        );
        if !write_with_retry(
            transport,
            gpu.adapter_idx,
            gpu.i2c_line,
            gpu.i2c_addr,
            &pkt,
            retry_delays_ms,
        ) {
            failed_zones.push(zone);
        }
    }
    failed_zones
}

fn apply_to_gpu_with_transport<T: GpuI2cTransport>(
    transport: &mut T,
    gpu: &GpuDeviceInfo,
    req: &ApplyRequest,
) -> Result<(), String> {
    apply_to_gpu_with_transport_mode(transport, gpu, req, GpuZoneWriteMode::AllZones)
}

fn apply_to_gpu_with_transport_mode<T: GpuI2cTransport>(
    transport: &mut T,
    gpu: &GpuDeviceInfo,
    req: &ApplyRequest,
    zone_mode: GpuZoneWriteMode,
) -> Result<(), String> {
    let is_off = is_power_off_request(req);
    let retry_delays = if is_off {
        OFF_WRITE_RETRY_MS
    } else {
        LIVE_WRITE_RETRY_MS
    };
    let solid_lead = matches!(zone_mode, GpuZoneWriteMode::SolidLeadZone);
    let zones = blackwell_zones_to_write(gpu, req, solid_lead);

    match gpu.protocol {
        GpuRgbProtocol::GigabyteBlackwellRdna4 => {
            let first_failed = apply_blackwell_pass(transport, gpu, req, retry_delays, &zones);

            // When turning lights off, send a second confirmation pass after a short settle delay
            // so zones exiting an active hardware effect or rapid Music Sync stream reliably latch
            // Static (0, 0, 0).
            let final_failed = if is_off {
                transport.sleep(BLACKWELL_OFF_CONFIRM_DELAY);
                let all = blackwell_zones_to_write(gpu, req, false);
                apply_blackwell_pass(transport, gpu, req, retry_delays, &all)
            } else {
                first_failed
            };

            if !final_failed.is_empty() {
                let zones: Vec<String> = final_failed.iter().map(|z| z.to_string()).collect();
                return Err(format!(
                    "AMD ADL I2C write failed on {} zone(s) {}",
                    gpu.name,
                    zones.join(", ")
                ));
            }

            if req.save_to_flash {
                transport.sleep(Duration::from_millis(10));
                let save = encode_blackwell_save_packet();
                let _ = write_with_retry(
                    transport,
                    gpu.adapter_idx,
                    gpu.i2c_line,
                    gpu.i2c_addr,
                    &save,
                    retry_delays,
                );
            }
            Ok(())
        }
        GpuRgbProtocol::GigabyteFusion2Legacy => {
            let zc = req.effective_gpu_zone_rgb(0);
            let (color_pkt, mode_pkt) = encode_legacy_gpu_mode_packet(
                effective_gpu_mode(req),
                req.power_on,
                zc.r,
                zc.g,
                zc.b,
                req.effective_gpu_brightness(),
            );
            let first_ok = write_with_retry(
                transport,
                gpu.adapter_idx,
                gpu.i2c_line,
                gpu.i2c_addr,
                &color_pkt,
                retry_delays,
            ) && write_with_retry(
                transport,
                gpu.adapter_idx,
                gpu.i2c_line,
                gpu.i2c_addr,
                &mode_pkt,
                retry_delays,
            );

            let final_ok = if is_off {
                transport.sleep(BLACKWELL_OFF_CONFIRM_DELAY);
                write_with_retry(
                    transport,
                    gpu.adapter_idx,
                    gpu.i2c_line,
                    gpu.i2c_addr,
                    &color_pkt,
                    retry_delays,
                ) && write_with_retry(
                    transport,
                    gpu.adapter_idx,
                    gpu.i2c_line,
                    gpu.i2c_addr,
                    &mode_pkt,
                    retry_delays,
                )
            } else {
                first_ok
            };

            if !final_ok {
                return Err(format!("AMD ADL I2C write failed on {}", gpu.name));
            }
            Ok(())
        }
    }
}

/// Detect any supported user-mode GPU RGB controller (currently Gigabyte AMD Radeon RX 6000/7000/9000
/// via inbox `atiadlxx.dll`). Never installs or requires a kernel driver.
pub fn detect_gpu_rgb() -> Vec<GpuDeviceInfo> {
    let _guard = gpu_i2c_lock().lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut adl) = AdlSession::open() else {
        return Vec::new();
    };
    let adapters = adl.unique_adapters();
    let last_elapsed = last_blackwell_probe()
        .lock()
        .ok()
        .and_then(|g| g.map(|t| t.elapsed()));
    let found = detect_gpu_rgb_with_transport(&mut adl, &adapters, last_elapsed);
    if let Ok(mut guard) = last_blackwell_probe().lock() {
        *guard = Some(Instant::now());
    }
    found
}

/// Apply the current lighting state to a detected GPU RGB controller.
pub fn apply_to_gpu(gpu: &GpuDeviceInfo, req: &ApplyRequest) -> Result<(), String> {
    let _guard = gpu_i2c_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut adl = AdlSession::open().ok_or_else(|| "atiadlxx.dll unavailable".to_string())?;
    apply_to_gpu_with_transport(&mut adl, gpu, req)
}

/// Long-lived ADL I2C session for animation ticks. Opening `atiadlxx` every frame was a large
/// fixed cost on top of per-zone bus time; keep one handle in the apply worker instead.
pub struct GpuI2cSession {
    adl: AdlSession,
}

impl GpuI2cSession {
    pub fn open() -> Option<Self> {
        AdlSession::open().map(|adl| Self { adl })
    }

    pub fn apply(&mut self, gpu: &GpuDeviceInfo, req: &ApplyRequest) -> Result<(), String> {
        self.apply_mode(gpu, req, GpuZoneWriteMode::AllZones)
    }

    pub fn apply_mode(
        &mut self,
        gpu: &GpuDeviceInfo,
        req: &ApplyRequest,
        zone_mode: GpuZoneWriteMode,
    ) -> Result<(), String> {
        let _guard = gpu_i2c_lock().lock().unwrap_or_else(|e| e.into_inner());
        apply_to_gpu_with_transport_mode(&mut self.adl, gpu, req, zone_mode)
    }

    /// Timing helper: one I2C write of a prebuilt Blackwell zone packet (no retries).
    pub fn write_raw_blackwell_zone(
        &mut self,
        gpu: &GpuDeviceInfo,
        zone: u8,
        req: &ApplyRequest,
    ) -> bool {
        let _guard = gpu_i2c_lock().lock().unwrap_or_else(|e| e.into_inner());
        let zc = req.effective_gpu_zone_rgb(zone as usize);
        let pkt = encode_blackwell_zone_packet(
            zone,
            effective_gpu_mode(req),
            req.power_on,
            zc.r,
            zc.g,
            zc.b,
            req.effective_gpu_brightness(),
        );
        let mut buf = pkt;
        self.adl
            .i2c_write(gpu.adapter_idx, gpu.i2c_line, gpu.i2c_addr, &mut buf)
    }
}

/// When every GPU zone resolves to the same RGB, Blackwell still needs each zone written once
/// to latch — but animation ticks can refresh a single "lead" zone after an initial full pass
/// if `solid_lead_only` is set. Default apply always writes all zones.
fn blackwell_zones_to_write(gpu: &GpuDeviceInfo, req: &ApplyRequest, solid_lead_only: bool) -> Vec<u8> {
    let n = gpu.zone_count.max(1);
    let first = req.effective_gpu_zone_rgb(0);
    let all_same = (1..n as usize).all(|z| req.effective_gpu_zone_rgb(z) == first);
    if solid_lead_only && all_same && !is_power_off_request(req) {
        vec![0]
    } else {
        (0..n).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgb_core::Rgb;
    use std::collections::VecDeque;

    struct MockI2c {
        write_results: VecDeque<bool>,
        read_results: VecDeque<(bool, [u8; 4])>,
        writes: Vec<(i32, i32, u8, Vec<u8>)>,
        sleeps: Vec<Duration>,
    }

    impl MockI2c {
        fn new() -> Self {
            Self {
                write_results: VecDeque::new(),
                read_results: VecDeque::new(),
                writes: Vec::new(),
                sleeps: Vec::new(),
            }
        }
    }

    impl GpuI2cTransport for MockI2c {
        fn i2c_write(
            &mut self,
            adapter_idx: i32,
            line: i32,
            addr_7bit: u8,
            data: &mut [u8],
        ) -> bool {
            self.writes.push((adapter_idx, line, addr_7bit, data.to_vec()));
            self.write_results.pop_front().unwrap_or(true)
        }

        fn i2c_read(
            &mut self,
            _adapter_idx: i32,
            _line: i32,
            _addr_7bit: u8,
            buf: &mut [u8],
        ) -> bool {
            let (ok, bytes) = self
                .read_results
                .pop_front()
                .unwrap_or((false, [0u8; 4]));
            for (dst, src) in buf.iter_mut().zip(bytes.iter()) {
                *dst = *src;
            }
            ok
        }

        fn sleep(&mut self, dur: Duration) {
            self.sleeps.push(dur);
        }
    }

    fn test_gpu() -> GpuDeviceInfo {
        GpuDeviceInfo {
            name: "Gigabyte AMD Radeon RX 9060 XT".into(),
            backend: "AMD ADL I2C".into(),
            adapter_idx: 5,
            i2c_line: 1,
            i2c_addr: BLACKWELL_I2C_ADDR,
            protocol: GpuRgbProtocol::GigabyteBlackwellRdna4,
            zone_count: 6,
        }
    }

    fn test_req(power_on: bool, mode: HardwareMode, brightness: u8) -> ApplyRequest {
        ApplyRequest {
            power_on,
            color: Rgb::new(0xFF, 0xD6, 0x99),
            brightness,
            mode,
            save_to_flash: false,
            headers: Vec::new(),
            zone_colors: Vec::new(),
            fan_led_colors: Vec::new(),
            header_led_colors: Vec::new(),
            gpu_zone_colors: Vec::new(),
            smooth_rgb_scaling: false,
            gpu_steady_brightness: None,
        }
    }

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

        let breath_full =
            encode_blackwell_zone_packet(0, HardwareMode::Breathing, true, 255, 255, 255, 100);
        assert_eq!(breath_full[2], 0x02);
        assert_eq!(breath_full[4], 0x0A); // breathing quirk forces max hw brightness
        assert_eq!(&breath_full[5..8], &[255, 255, 255]);

        let breath_dim =
            encode_blackwell_zone_packet(0, HardwareMode::Breathing, true, 255, 0, 0, 30);
        assert_eq!(breath_dim[2], 0x02);
        assert_eq!(breath_dim[4], 0x0A);
        let expected_dim = rgb_core::Rgb::new(255, 0, 0).scale_gamma(30);
        assert_eq!(&breath_dim[5..8], &[expected_dim.r, expected_dim.g, expected_dim.b]);

        let sweep = encode_blackwell_zone_packet(1, HardwareMode::Sweep, true, 0, 255, 0, 100);
        assert_eq!(sweep[2], 0x06);

        let wave = encode_blackwell_zone_packet(2, HardwareMode::Wave, true, 0, 0, 255, 100);
        assert_eq!(wave[2], 0x06);

        let off = encode_blackwell_zone_packet(0, HardwareMode::Static, false, 255, 255, 255, 100);
        assert_eq!(off[2], 0x01);
        assert_eq!(&off[5..8], &[0, 0, 0]);
    }

    #[test]
    fn select_unique_adapters_prefers_present_output_per_bus() {
        let candidates = vec![
            (
                4,
                3,
                false,
                true,
                "AMD Radeon RX 9060 XT".into(),
                "PCI\\VEN_1002&DEV_7590&SUBSYS_24381458".into(),
            ),
            (
                5,
                3,
                true,
                true,
                "AMD Radeon RX 9060 XT".into(),
                "PCI\\VEN_1002&DEV_7590&SUBSYS_24381458".into(),
            ),
        ];
        let picked = select_unique_adapters(&candidates);
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].0, 5);
    }

    #[test]
    fn detect_blackwell_recovers_after_probe_cooldown_nack_without_spamming_other_lines() {
        let mut mock = MockI2c::new();
        // Attempt 1 on line 1: write ACKs 0x75, read NACKs (MCU cooldown)
        mock.write_results.push_back(true);
        mock.read_results.push_back((false, [0; 4]));
        // Attempt 2 on line 1 after cooldown sleep: write ACKs, read returns valid signature
        mock.write_results.push_back(true);
        mock.read_results.push_back((true, [0x01, 0x01, 0x01, 0x00]));

        let adapters = vec![(
            5,
            "AMD Radeon RX 9060 XT".into(),
            "PCI\\VEN_1002&DEV_7590&SUBSYS_24381458".into(),
        )];
        let found = detect_gpu_rgb_with_transport(&mut mock, &adapters, None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].adapter_idx, 5);
        assert_eq!(found[0].i2c_line, 1);
        assert_eq!(found[0].protocol, GpuRgbProtocol::GigabyteBlackwellRdna4);
        // Should only have touched line 1 twice (no bus spam on lines 2..=6 or legacy addrs)
        assert_eq!(mock.writes.len(), 2);
        assert!(mock.writes.iter().all(|w| w.1 == 1 && w.2 == BLACKWELL_I2C_ADDR));
        assert_eq!(mock.sleeps, vec![BLACKWELL_PROBE_COOLDOWN]);
    }

    #[test]
    fn detect_blackwell_waits_remaining_in_process_cooldown_and_skips_igpu_blind_retry() {
        let mut mock = MockI2c::new();
        // iGPU: all 6 Blackwell lines + 24 legacy probes fail write
        for _ in 0..30 {
            mock.write_results.push_back(false);
        }
        // dGPU: line 1 succeeds on first attempt
        mock.write_results.push_back(true);
        mock.read_results.push_back((true, [0x01, 0x01, 0x01, 0x00]));

        let adapters = vec![
            (
                0,
                "AMD Radeon(TM) Graphics".into(),
                "PCI\\VEN_1002&DEV_164E&SUBSYS_D0001458".into(),
            ),
            (
                5,
                "AMD Radeon RX 9060 XT".into(),
                "PCI\\VEN_1002&DEV_7590&SUBSYS_24381458".into(),
            ),
        ];
        let found = detect_gpu_rgb_with_transport(
            &mut mock,
            &adapters,
            Some(Duration::from_millis(200)),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].adapter_idx, 5);
        // Only waited the remaining 550ms once; did NOT stall 750ms on the iGPU
        assert_eq!(mock.sleeps, vec![Duration::from_millis(550)]);
    }

    #[test]
    fn apply_off_retries_transient_nacks_and_sends_confirmation_pass_for_all_zones() {
        let mut mock = MockI2c::new();
        // Pass 1: zone 0 fails once then succeeds; zones 1..5 succeed immediately
        mock.write_results.push_back(false);
        mock.write_results.push_back(true);
        for _ in 1..6 {
            mock.write_results.push_back(true);
        }
        // Pass 2 (confirmation): zone 3 fails twice then succeeds; rest succeed
        for z in 0..6 {
            if z == 3 {
                mock.write_results.push_back(false);
                mock.write_results.push_back(false);
                mock.write_results.push_back(true);
            } else {
                mock.write_results.push_back(true);
            }
        }

        let gpu = test_gpu();
        let req = test_req(false, HardwareMode::MusicSync, 100);
        let res = apply_to_gpu_with_transport(&mut mock, &gpu, &req);
        assert!(res.is_ok(), "expected off apply to recover, got {res:?}");

        // 6 zones pass 1 (+1 retry) + 6 zones pass 2 (+2 retries) = 15 writes
        assert_eq!(mock.writes.len(), 15);
        // Every single write must encode Static (0x01) + RGB(0, 0, 0)
        for (_, _, _, pkt) in &mock.writes {
            assert_eq!(pkt[0], BLACKWELL_REG_MODE);
            assert_eq!(pkt[2], 0x01);
            assert_eq!(&pkt[5..8], &[0, 0, 0]);
        }
        assert!(mock.sleeps.contains(&BLACKWELL_OFF_CONFIRM_DELAY));
    }

    #[test]
    fn apply_off_does_not_abort_remaining_zones_when_zone_0_fails_permanently() {
        let mut mock = MockI2c::new();
        // Pass 1: zone 0 fails all 5 attempts (1 initial + 4 retries), zones 1..5 succeed
        for _ in 0..5 {
            mock.write_results.push_back(false);
        }
        for _ in 1..6 {
            mock.write_results.push_back(true);
        }
        // Pass 2: zone 0 fails all 5 attempts, zones 1..5 succeed
        for _ in 0..5 {
            mock.write_results.push_back(false);
        }
        for _ in 1..6 {
            mock.write_results.push_back(true);
        }

        let gpu = test_gpu();
        let req = test_req(false, HardwareMode::Static, 100);
        let err = apply_to_gpu_with_transport(&mut mock, &gpu, &req).unwrap_err();
        assert!(err.contains("zone(s) 0"), "unexpected error: {err}");
        // Zones 1..5 must STILL have been written on both passes
        for zone in 1u8..6 {
            let count = mock.writes.iter().filter(|w| w.3[9] == zone).count();
            assert_eq!(count, 2, "zone {zone} should have been written twice");
        }
    }

    #[test]
    fn apply_on_live_update_is_single_pass_for_low_latency() {
        let mut mock = MockI2c::new();
        let gpu = test_gpu();
        let req = test_req(true, HardwareMode::Static, 80);
        apply_to_gpu_with_transport(&mut mock, &gpu, &req).unwrap();
        assert_eq!(mock.writes.len(), 6);
        assert!(mock.sleeps.is_empty());
    }

    #[test]
    fn solid_lead_zone_mode_writes_only_zone_zero_when_colours_match() {
        let mut mock = MockI2c::new();
        let gpu = test_gpu();
        let req = test_req(true, HardwareMode::Static, 80);
        apply_to_gpu_with_transport_mode(&mut mock, &gpu, &req, GpuZoneWriteMode::SolidLeadZone)
            .unwrap();
        assert_eq!(mock.writes.len(), 1);
        assert_eq!(mock.writes[0].3[9], 0);
    }

    #[test]
    fn gpu_zone_colors_drive_spatially_distinct_zones_on_blackwell() {
        let mut mock = MockI2c::new();
        let gpu = test_gpu();
        let mut req = test_req(true, HardwareMode::Static, 100);
        req.smooth_rgb_scaling = true;
        req.gpu_zone_colors = vec![
            Rgb::new(255, 0, 0),
            Rgb::new(200, 50, 0),
            Rgb::new(150, 100, 0),
            Rgb::new(100, 150, 0),
            Rgb::new(50, 200, 0),
            Rgb::new(0, 255, 0),
        ];
        apply_to_gpu_with_transport(&mut mock, &gpu, &req).unwrap();
        assert_eq!(mock.writes.len(), 6);
        assert_eq!(&mock.writes[0].3[5..8], &[255, 0, 0]);
        assert_eq!(&mock.writes[5].3[5..8], &[0, 255, 0]);
    }

    #[test]
    fn multi_colour_steady_lock_forces_static_first_swatch_and_brightness() {
        let mut mock = MockI2c::new();
        let gpu = test_gpu();
        // Animated board frame: breathing-like brightness + smooth scaling would otherwise
        // push MusicSync mode. The steady lock must win.
        let mut req = test_req(true, HardwareMode::Breathing, 12);
        req.smooth_rgb_scaling = true;
        req.color = Rgb::new(0, 0, 255); // cycling primary on the board
        req.lock_gpu_to_steady_color(Rgb::new(255, 0, 0), 6, 80);
        apply_to_gpu_with_transport(&mut mock, &gpu, &req).unwrap();
        assert_eq!(mock.writes.len(), 6);
        for w in &mock.writes {
            let pkt = &w.3;
            assert_eq!(pkt[2], 0x01, "mode must be Static (0x01)");
            assert_eq!(&pkt[5..8], &[255, 0, 0], "every zone uses first swatch");
            // brightness 80% -> hw step 8
            assert_eq!(pkt[4], 8);
        }
    }
}
