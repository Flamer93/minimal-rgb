use core::ffi::c_void;
use core::ptr::{null, null_mut};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{S_FALSE, S_OK};
use windows_sys::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};

const CLSID_MM_DEVICE_ENUMERATOR: GUID = GUID {
    data1: 0xBCDE0395,
    data2: 0xE52F,
    data3: 0x467C,
    data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
};

const IID_IMM_DEVICE_ENUMERATOR: GUID = GUID {
    data1: 0xA95664D2,
    data2: 0x9614,
    data3: 0x4F35,
    data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
};

const IID_IAUDIO_CLIENT: GUID = GUID {
    data1: 0x1CB9AD4C,
    data2: 0xDBFA,
    data3: 0x4C32,
    data4: [0xB1, 0x78, 0xC2, 0xF5, 0x68, 0xA7, 0x03, 0xB2],
};

const IID_IAUDIO_CAPTURE_CLIENT: GUID = GUID {
    data1: 0xC8ADBD64,
    data2: 0xE71E,
    data3: 0x48A0,
    data4: [0xA4, 0xDE, 0x18, 0x5C, 0x39, 0x5C, 0xD3, 0x17],
};

const E_RENDER: u32 = 0;
const E_MULTIMEDIA: u32 = 1;
const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 0x0002_0000;
const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 0x0000_0002;

const WAVE_FORMAT_PCM: u16 = 0x0001;
const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct WaveFormatEx {
    format_tag: u16,
    channels: u16,
    samples_per_sec: u32,
    avg_bytes_per_sec: u32,
    block_align: u16,
    bits_per_sample: u16,
    cb_size: u16,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct WaveFormatExtensible {
    format: WaveFormatEx,
    valid_bits_per_sample: u16,
    channel_mask: u32,
    sub_format: GUID,
}

#[repr(C)]
struct IUnknownVtbl {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct IMMDeviceEnumeratorVtbl {
    base: IUnknownVtbl,
    enum_audio_endpoints: *const c_void,
    get_default_audio_endpoint:
        unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32,
}

#[repr(C)]
struct IMMDeviceVtbl {
    base: IUnknownVtbl,
    activate: unsafe extern "system" fn(
        *mut c_void,
        *const GUID,
        u32,
        *mut c_void,
        *mut *mut c_void,
    ) -> i32,
}

#[repr(C)]
struct IAudioClientVtbl {
    base: IUnknownVtbl,
    initialize: unsafe extern "system" fn(
        *mut c_void,
        u32,
        u32,
        i64,
        i64,
        *const WaveFormatEx,
        *const GUID,
    ) -> i32,
    get_buffer_size: *const c_void,
    get_stream_latency: *const c_void,
    get_current_padding: *const c_void,
    is_format_supported: *const c_void,
    get_mix_format: unsafe extern "system" fn(*mut c_void, *mut *mut WaveFormatEx) -> i32,
    get_device_period: *const c_void,
    start: unsafe extern "system" fn(*mut c_void) -> i32,
    stop: unsafe extern "system" fn(*mut c_void) -> i32,
    reset: unsafe extern "system" fn(*mut c_void) -> i32,
    set_event_handle: *const c_void,
    get_service: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
}

#[repr(C)]
struct IAudioCaptureClientVtbl {
    base: IUnknownVtbl,
    get_buffer: unsafe extern "system" fn(
        *mut c_void,
        *mut *mut u8,
        *mut u32,
        *mut u32,
        *mut u64,
        *mut u64,
    ) -> i32,
    release_buffer: unsafe extern "system" fn(*mut c_void, u32) -> i32,
    get_next_packet_size: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SampleKind {
    Float32,
    Int16,
    Int32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AudioEnergy {
    /// Smoothed overall loudness in `0.0..=1.0`.
    pub level: f32,
    /// Smoothed low-frequency / bass energy in `0.0..=1.0`.
    pub bass: f32,
    /// Instantaneous transient punch (`0.0..=1.0`) for beat accents.
    pub beat: f32,
}

/// Zero-dependency Windows WASAPI loopback reader attached to the default system output device.
pub struct WasapiLoopback {
    com_owned: bool,
    audio_client: *mut c_void,
    capture_client: *mut c_void,
    channels: usize,
    sample_rate: f32,
    sample_kind: SampleKind,
    lp_state: f32,
    env_level: f32,
    env_bass: f32,
    auto_gain_peak: f32,
}

impl WasapiLoopback {
    /// Open loopback capture on the current default Windows multimedia playback endpoint.
    pub fn open_default() -> Result<Self, String> {
        unsafe {
            let hr_com = CoInitializeEx(null(), COINIT_MULTITHREADED as u32);
            let com_owned = hr_com == S_OK || hr_com == S_FALSE;

            let mut enumerator: *mut c_void = null_mut();
            let hr = CoCreateInstance(
                &CLSID_MM_DEVICE_ENUMERATOR,
                null_mut(),
                CLSCTX_ALL,
                &IID_IMM_DEVICE_ENUMERATOR,
                &mut enumerator,
            );
            if hr < 0 || enumerator.is_null() {
                if com_owned {
                    CoUninitialize();
                }
                return Err(format!("MMDeviceEnumerator failed (0x{hr:08X})"));
            }

            let mut device: *mut c_void = null_mut();
            let enum_vtbl = *(enumerator as *const *const IMMDeviceEnumeratorVtbl);
            let hr = ((*enum_vtbl).get_default_audio_endpoint)(
                enumerator,
                E_RENDER,
                E_MULTIMEDIA,
                &mut device,
            );
            ((*enum_vtbl).base.release)(enumerator);
            if hr < 0 || device.is_null() {
                if com_owned {
                    CoUninitialize();
                }
                return Err("No active Windows audio output device".into());
            }

            let mut audio_client: *mut c_void = null_mut();
            let dev_vtbl = *(device as *const *const IMMDeviceVtbl);
            let hr = ((*dev_vtbl).activate)(
                device,
                &IID_IAUDIO_CLIENT,
                CLSCTX_ALL,
                null_mut(),
                &mut audio_client,
            );
            ((*dev_vtbl).base.release)(device);
            if hr < 0 || audio_client.is_null() {
                if com_owned {
                    CoUninitialize();
                }
                return Err(format!("IAudioClient activate failed (0x{hr:08X})"));
            }

            let ac_vtbl = *(audio_client as *const *const IAudioClientVtbl);
            let mut fmt_ptr: *mut WaveFormatEx = null_mut();
            let hr = ((*ac_vtbl).get_mix_format)(audio_client, &mut fmt_ptr);
            if hr < 0 || fmt_ptr.is_null() {
                ((*ac_vtbl).base.release)(audio_client);
                if com_owned {
                    CoUninitialize();
                }
                return Err(format!("GetMixFormat failed (0x{hr:08X})"));
            }

            let fmt = *fmt_ptr;
            let channels = (fmt.channels as usize).max(1);
            let sample_rate = (fmt.samples_per_sec as f32).max(8000.0);
            let sample_kind = detect_sample_kind(fmt_ptr);

            // 100ms shared-mode loopback ring buffer (10_000 units = 1ms).
            let hr_init = ((*ac_vtbl).initialize)(
                audio_client,
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                1_000_000,
                0,
                fmt_ptr,
                null(),
            );
            CoTaskMemFree(fmt_ptr as *const c_void);

            if hr_init < 0 {
                ((*ac_vtbl).base.release)(audio_client);
                if com_owned {
                    CoUninitialize();
                }
                return Err(format!("WASAPI loopback init failed (0x{hr_init:08X})"));
            }

            let mut capture_client: *mut c_void = null_mut();
            let hr_svc = ((*ac_vtbl).get_service)(
                audio_client,
                &IID_IAUDIO_CAPTURE_CLIENT,
                &mut capture_client,
            );
            if hr_svc < 0 || capture_client.is_null() {
                ((*ac_vtbl).base.release)(audio_client);
                if com_owned {
                    CoUninitialize();
                }
                return Err(format!("IAudioCaptureClient failed (0x{hr_svc:08X})"));
            }

            let hr_start = ((*ac_vtbl).start)(audio_client);
            if hr_start < 0 {
                let cap_vtbl = *(capture_client as *const *const IAudioCaptureClientVtbl);
                ((*cap_vtbl).base.release)(capture_client);
                ((*ac_vtbl).base.release)(audio_client);
                if com_owned {
                    CoUninitialize();
                }
                return Err(format!("WASAPI Start failed (0x{hr_start:08X})"));
            }

            Ok(Self {
                com_owned,
                audio_client,
                capture_client,
                channels,
                sample_rate,
                sample_kind,
                lp_state: 0.0,
                env_level: 0.0,
                env_bass: 0.0,
                auto_gain_peak: 0.18,
            })
        }
    }

    /// Drain all pending loopback packets and update the smoothed energy envelope at 1.0x gain.
    /// Returns `Err` if the audio device was invalidated (e.g. default device changed).
    pub fn poll_energy(&mut self) -> Result<AudioEnergy, i32> {
        self.poll_energy_with_gain(1.0)
    }

    /// Drain all pending loopback packets and update the smoothed energy envelope with an explicit
    /// amplifier gain multiplier (`0.25..=5.0`, where `1.0` is unity gain).
    pub fn poll_energy_with_gain(&mut self, gain: f32) -> Result<AudioEnergy, i32> {
        let mut sum_sq = 0.0f64;
        let mut bass_sq = 0.0f64;
        let mut total_frames = 0usize;

        // 1-pole low-pass coefficient around ~160 Hz for bass/kick extraction.
        let rc = 1.0 / (2.0 * core::f32::consts::PI * 160.0);
        let dt = 1.0 / self.sample_rate;
        let lp_alpha = (dt / (rc + dt)).clamp(0.001, 0.5);

        unsafe {
            let cap_vtbl = *(self.capture_client as *const *const IAudioCaptureClientVtbl);
            loop {
                let mut pkt_frames: u32 = 0;
                let hr = ((*cap_vtbl).get_next_packet_size)(self.capture_client, &mut pkt_frames);
                if hr < 0 {
                    return Err(hr);
                }
                if pkt_frames == 0 {
                    break;
                }

                let mut data_ptr: *mut u8 = null_mut();
                let mut num_frames: u32 = 0;
                let mut flags: u32 = 0;
                let hr = ((*cap_vtbl).get_buffer)(
                    self.capture_client,
                    &mut data_ptr,
                    &mut num_frames,
                    &mut flags,
                    null_mut(),
                    null_mut(),
                );
                if hr < 0 {
                    return Err(hr);
                }

                let silent = (flags & AUDCLNT_BUFFERFLAGS_SILENT) != 0 || data_ptr.is_null();
                let frames = num_frames as usize;

                if !silent && frames > 0 {
                    for f in 0..frames {
                        let mono = read_mono_sample(
                            data_ptr,
                            f,
                            self.channels,
                            self.sample_kind,
                        );
                        self.lp_state += lp_alpha * (mono - self.lp_state);
                        sum_sq += (mono as f64) * (mono as f64);
                        bass_sq += (self.lp_state as f64) * (self.lp_state as f64);
                    }
                    total_frames += frames;
                }

                let _ = ((*cap_vtbl).release_buffer)(self.capture_client, num_frames);
            }
        }

        let (raw_rms, raw_bass) = if total_frames > 0 {
            let inv = 1.0 / total_frames as f64;
            ((sum_sq * inv).sqrt() as f32, (bass_sq * inv).sqrt() as f32)
        } else {
            (0.0, 0.0)
        };

        Ok(self.step_envelope(raw_rms, raw_bass, gain))
    }

    fn step_envelope(&mut self, raw_rms: f32, raw_bass: f32, gain: f32) -> AudioEnergy {
        let g = gain.clamp(0.25, 5.0);

        // Auto-gain peak tracker tracks the un-amplified raw audio so the Music Sync Amplifier
        // genuinely boosts quiet tracks or tames loud tracks without auto-gain fighting it.
        if raw_rms > self.auto_gain_peak {
            self.auto_gain_peak = self.auto_gain_peak * 0.75 + raw_rms * 0.25;
        } else {
            self.auto_gain_peak = (self.auto_gain_peak * 0.992).max(0.14);
        }

        // Scale the noise floor inversely with gain while still rejecting true digital silence.
        let noise_floor = (0.0025 / g).clamp(0.0004, 0.003);

        let norm_level = if raw_rms < noise_floor {
            0.0
        } else {
            ((raw_rms / self.auto_gain_peak) * g)
                .clamp(0.0, 1.0)
                .powf(0.75)
        };
        let norm_bass = if raw_bass < noise_floor {
            0.0
        } else {
            ((raw_bass / (self.auto_gain_peak * 0.85)) * g)
                .clamp(0.0, 1.0)
                .powf(0.8)
        };

        let prev_bass = self.env_bass;

        // Fast attack for crisp beats, smooth release for pleasant lighting decay.
        let level_alpha = if norm_level > self.env_level { 0.65 } else { 0.22 };
        let bass_alpha = if norm_bass > self.env_bass { 0.72 } else { 0.25 };

        self.env_level += level_alpha * (norm_level - self.env_level);
        self.env_bass += bass_alpha * (norm_bass - self.env_bass);

        let beat = ((self.env_bass - prev_bass) * 3.0 * g.sqrt()).clamp(0.0, 1.0);

        AudioEnergy {
            level: self.env_level.clamp(0.0, 1.0),
            bass: self.env_bass.clamp(0.0, 1.0),
            beat,
        }
    }
}

impl Drop for WasapiLoopback {
    fn drop(&mut self) {
        unsafe {
            if !self.audio_client.is_null() {
                let ac_vtbl = *(self.audio_client as *const *const IAudioClientVtbl);
                let _ = ((*ac_vtbl).stop)(self.audio_client);
            }
            if !self.capture_client.is_null() {
                let cap_vtbl = *(self.capture_client as *const *const IAudioCaptureClientVtbl);
                ((*cap_vtbl).base.release)(self.capture_client);
                self.capture_client = null_mut();
            }
            if !self.audio_client.is_null() {
                let ac_vtbl = *(self.audio_client as *const *const IAudioClientVtbl);
                ((*ac_vtbl).base.release)(self.audio_client);
                self.audio_client = null_mut();
            }
            if self.com_owned {
                CoUninitialize();
            }
        }
    }
}

unsafe fn detect_sample_kind(fmt_ptr: *const WaveFormatEx) -> SampleKind {
    let fmt = *fmt_ptr;
    let tag = fmt.format_tag;
    let bits = fmt.bits_per_sample;
    if tag == WAVE_FORMAT_IEEE_FLOAT {
        return SampleKind::Float32;
    }
    if tag == WAVE_FORMAT_PCM {
        return if bits >= 32 {
            SampleKind::Int32
        } else {
            SampleKind::Int16
        };
    }
    if tag == WAVE_FORMAT_EXTENSIBLE && fmt.cb_size >= 22 {
        let ext = *(fmt_ptr as *const WaveFormatExtensible);
        let sub_data1 = ext.sub_format.data1;
        if sub_data1 == 3 {
            return SampleKind::Float32;
        }
        if sub_data1 == 1 {
            return if bits >= 32 {
                SampleKind::Int32
            } else {
                SampleKind::Int16
            };
        }
    }
    SampleKind::Float32
}

unsafe fn read_mono_sample(
    data: *const u8,
    frame_idx: usize,
    channels: usize,
    kind: SampleKind,
) -> f32 {
    let mut sum = 0.0f32;
    match kind {
        SampleKind::Float32 => {
            let base = (frame_idx * channels) * 4;
            for ch in 0..channels {
                let ptr = data.add(base + ch * 4) as *const f32;
                let s = ptr.read_unaligned();
                if s.is_finite() {
                    sum += s;
                }
            }
        }
        SampleKind::Int16 => {
            let base = (frame_idx * channels) * 2;
            for ch in 0..channels {
                let ptr = data.add(base + ch * 2) as *const i16;
                sum += ptr.read_unaligned() as f32 / 32768.0;
            }
        }
        SampleKind::Int32 => {
            let base = (frame_idx * channels) * 4;
            for ch in 0..channels {
                let ptr = data.add(base + ch * 4) as *const i32;
                sum += ptr.read_unaligned() as f32 / 2147483648.0;
            }
        }
    }
    (sum / channels as f32).clamp(-1.0, 1.0)
}

/// Map real-time audio energy onto the user's selected color & brightness cap.
/// Keeps a subtle ambient glow during silence and pulses vibrantly with volume & bass beats.
pub fn compute_music_sync_frame(
    base_h: f32,
    base_s: f32,
    base_v: f32,
    max_brightness: u8,
    energy: AudioEnergy,
) -> (f32, f32, f32, u8) {
    let intensity = (energy.level * 0.65 + energy.bass * 0.35).clamp(0.0, 1.0);
    // Keep a gentle 10% ambient floor so lights don't look broken during quiet song pauses,
    // pulsing smoothly up to 100% of the user's chosen brightness slider on peaks.
    let dynamic_pct = 0.10 + 0.90 * intensity;
    let out_brightness = ((max_brightness as f32 * dynamic_pct).round() as i32).clamp(0, 100) as u8;

    // Gentle lively hue accent on bass kicks (+0..+32 degrees) while anchored to the user's color.
    let hue_shift = energy.bass * 24.0 + energy.beat * 14.0;
    let out_h = (base_h + hue_shift).rem_euclid(360.0);
    let out_s = if base_s > 0.05 {
        (base_s + energy.beat * 0.12).clamp(0.0, 1.0)
    } else {
        base_s
    };
    let out_v = base_v.clamp(0.15, 1.0);
    (out_h, out_s, out_v, out_brightness)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_sync_frame_scales_between_ambient_floor_and_user_max() {
        let silent = compute_music_sync_frame(200.0, 1.0, 1.0, 80, AudioEnergy::default());
        assert_eq!(silent.3, 8); // 10% of 80%
        assert!((silent.0 - 200.0).abs() < 0.01);

        let loud = compute_music_sync_frame(
            200.0,
            0.8,
            1.0,
            80,
            AudioEnergy {
                level: 1.0,
                bass: 1.0,
                beat: 0.5,
            },
        );
        assert_eq!(loud.3, 80); // capped at user's brightness
        assert!(loud.0 > 220.0); // subtle hue accent on bass beat
    }

    #[test]
    fn music_gain_amplifies_quiet_signal_and_keeps_silence_gated() {
        let mut a = WasapiLoopback {
            com_owned: false,
            audio_client: null_mut(),
            capture_client: null_mut(),
            channels: 2,
            sample_rate: 48_000.0,
            sample_kind: SampleKind::Float32,
            lp_state: 0.0,
            env_level: 0.0,
            env_bass: 0.0,
            auto_gain_peak: 0.18,
        };
        let mut b = WasapiLoopback {
            com_owned: false,
            audio_client: null_mut(),
            capture_client: null_mut(),
            channels: 2,
            sample_rate: 48_000.0,
            sample_kind: SampleKind::Float32,
            lp_state: 0.0,
            env_level: 0.0,
            env_bass: 0.0,
            auto_gain_peak: 0.18,
        };

        // True silence stays 0.0 even at maximum 5.0x gain.
        let silent = b.step_envelope(0.0, 0.0, 5.0);
        assert_eq!(silent.level, 0.0);
        assert_eq!(silent.bass, 0.0);
        assert_eq!(silent.beat, 0.0);

        // Quiet audio responds dramatically stronger at 3.5x gain than 1.0x gain.
        let e1 = a.step_envelope(0.02, 0.015, 1.0);
        let e3 = b.step_envelope(0.02, 0.015, 3.5);
        assert!(e3.level > e1.level * 1.8);
        assert!(e3.bass > e1.bass * 1.8);
        assert!(e3.beat > e1.beat);
    }

    #[test]
    fn wasapi_loopback_opens_and_polls_cleanly() {
        match WasapiLoopback::open_default() {
            Ok(mut dev) => {
                std::thread::sleep(std::time::Duration::from_millis(50));
                let energy = dev.poll_energy().expect("poll_energy should succeed");
                assert!((0.0..=1.0).contains(&energy.level));
                assert!((0.0..=1.0).contains(&energy.bass));
                assert!((0.0..=1.0).contains(&energy.beat));
                println!(
                    "WASAPI loopback verified: channels={} rate={}Hz level={:.4} bass={:.4}",
                    dev.channels, dev.sample_rate, energy.level, energy.bass
                );
            }
            Err(e) => {
                // On headless CI machines with no audio device, graceful Err is acceptable.
                assert!(
                    e.contains("No active Windows audio output device"),
                    "unexpected WASAPI error: {e}"
                );
            }
        }
    }
}
