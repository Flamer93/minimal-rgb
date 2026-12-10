use crate::ui::aa;
use crate::ui::color_picker::{self, PickerBitmaps};
use crate::ui::font;
use crate::ui::theme::{
    apply_combobox_theme, apply_control_theme, apply_titlebar_theme, blend_colorref,
    create_minimal_backdrop_dib, radii, space, Theme,
};
use core::mem::{size_of, zeroed};
use core::ptr::{null, null_mut};
use rgb_core::{
    evaluate_music_palette_frame, evaluate_spatial_effect_frame, mode_uses_software_engine,
    scale_effect_elapsed,
    quantize_scale, sample_fan_center_t, sample_item_center_t, sample_item_led_t,
    sample_spatial_wave_color, AppConfig, ChannelOrder, Controller, ControllerInfo,
    DetectedController, HardwareMode, HeaderConfig, HeaderInfo, HeaderKind, Hsv, LayoutConfig,
    LayoutItem, LayoutItemKind, RemoveOneFan, Rgb, SweepDirection, ThemePreference,
    CUSTOM_COLOR_SLOTS, DEFAULT_LAYOUT_SCALE, GPU_LAYOUT_ID, MAX_LAYOUT_FAN_COUNT, MAX_LEDS_PER_FAN,
    MAX_MODE_COLORS, MAX_MODE_SPEED, MAX_MUSIC_GAIN, MIN_LAYOUT_FAN_COUNT, MIN_LEDS_PER_FAN,
    MIN_MODE_SPEED, MIN_MUSIC_GAIN, PRESET_SWATCH_COUNT, PRESET_SWATCHES,
};
use rgb_drivers::{
    apply_to_detected, apply_to_gpu, detect_controllers, detect_gpu_rgb, open_controller,
    GpuDeviceInfo, GpuI2cSession, GpuZoneWriteMode, MockController,
};
use rgb_platform::{
    detect_conflicts, install_windows_app, installed_exe_path, is_startup_enabled,
    place_tray_icon_in_overflow, read_motherboard_info, set_startup_enabled, ConflictReport,
    WasapiLoopback, APP_USER_MODEL_ID,
};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, EndPaint, FillRect, FrameRect,
    GetTextExtentPoint32W, GetTextMetricsW, GetWindowDC, IntersectClipRect, InvalidateRect, LineTo,
    MoveToEx, RedrawWindow, ReleaseDC, RestoreDC, SaveDC, ScreenToClient, SelectObject, SetBkColor,
    SetBkMode, SetTextColor, SetViewportOrgEx, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, FF_SWISS, FW_NORMAL, HBITMAP, HBRUSH, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, PS_SOLID, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, SRCCOPY, TEXTMETRICW,
    TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    GetComboBoxInfo, InitCommonControlsEx, CDDS_PREPAINT, CDIS_DISABLED, CDIS_FOCUS, CDIS_HOT,
    CDIS_SELECTED, COMBOBOXINFO,
    CDRF_SKIPDEFAULT, DRAWITEMSTRUCT, EM_SETMARGINS, ICC_BAR_CLASSES, ICC_STANDARD_CLASSES,
    INITCOMMONCONTROLSEX,
    MEASUREITEMSTRUCT, NMCUSTOMDRAW, NMHDR, NM_CUSTOMDRAW, ODS_COMBOBOXEDIT, ODS_DISABLED,
    ODS_SELECTED, ODT_COMBOBOX, TBM_GETRANGEMAX, TBM_GETRANGEMIN,
    TBM_GETTHUMBRECT, TBM_SETPOS, TBM_SETRANGE, TBS_AUTOTICKS, TBS_HORZ, TRACKBAR_CLASSW,
};
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, GetKeyState, IsWindowEnabled, ReleaseCapture, SetCapture, SetFocus,
    VK_1, VK_2, VK_3, VK_CONTROL, VK_LEFT, VK_RIGHT,
};
use windows_sys::Win32::UI::Shell::{
    SetCurrentProcessExplicitAppUserModelID, Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE,
    NIF_TIP, NIIF_INFO, NIIF_NOSOUND, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallWindowProcW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetClientRect,
    GetCursorPos, GetMessageW, GetParent, GetPropW, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowRect, RemovePropW, SetPropW, WM_NCDESTROY,
    GetWindowTextW, IsIconic, IsWindowVisible, KillTimer, LoadCursorW, LoadImageW, MoveWindow,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SendMessageW,
    SetCursor, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW,
    SetWindowPos, SetWindowTextW, ShowWindow, SystemParametersInfoW, TrackPopupMenu,
    TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    BS_TYPEMASK, CB_ADDSTRING, CB_GETCURSEL, CB_GETLBTEXT, CB_GETLBTEXTLEN, CB_RESETCONTENT,
    CB_SETCURSEL, CB_SETITEMHEIGHT, CBN_SELCHANGE, CBS_DROPDOWNLIST, CBS_HASSTRINGS,
    CBS_OWNERDRAWFIXED, CW_USEDEFAULT, EC_LEFTMARGIN, EC_RIGHTMARGIN, EN_CHANGE,
    EN_KILLFOCUS, EN_SETFOCUS, ES_AUTOHSCROLL,
    ES_NUMBER, GWLP_USERDATA, GWLP_WNDPROC, GWL_EXSTYLE, GWL_STYLE, HICON, HTCLIENT, ICON_BIG,
    ICON_SMALL, IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZEALL, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, IMAGE_ICON,
    LR_DEFAULTCOLOR, LWA_ALPHA, MF_SEPARATOR, MF_STRING, MSG, SM_CXICON, SM_CXSMICON, SM_CYICON,
    SM_CYSMICON,
    SPI_GETWORKAREA, SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOREDRAW,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SW_HIDE, SW_RESTORE, SW_SHOW, WS_EX_CLIENTEDGE, WS_EX_STATICEDGE,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_ENABLE,
    WM_KILLFOCUS, WM_SETFOCUS,
    WM_DPICHANGED, WM_DRAWITEM, WM_ENDSESSION, WM_ERASEBKGND, WM_HSCROLL, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_KEYDOWN, WM_LBUTTONUP, WM_MEASUREITEM, WM_MOUSEMOVE, WM_NCCALCSIZE,
    WM_NCPAINT, WM_NOTIFY, WM_NULL, WM_PAINT, WM_POWERBROADCAST, WM_QUERYENDSESSION,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_SETFONT, WM_SETICON, WM_TIMER, WM_USER,
    WNDCLASSEXW, WNDPROC, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_LAYERED,
    WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, PBT_APMRESUMEAUTOMATIC,
    PBT_APMRESUMECRITICAL, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND,
};

const BST_CHECKED_VAL: usize = 1;

const TBM_GETPOS: u32 = WM_USER;
/// Painted thumb circle is ~14–16 CSS-px across; native hit target is ~2× so near-misses still grab.
const SLIDER_THUMB_HIT_CSS: i32 = 28;
const WM_TRAY_ICON: u32 = WM_APP + 1;
const WM_APPLY_RESULT: u32 = WM_APP + 2;
pub const WM_RELOAD_CONFIG: u32 = WM_APP + 3;

pub const WINDOW_CLASS: &str = "MinimalRgbMainWindow";
const WAKE_MESSAGE_NAME: &str = "MinimalRgbWakeExistingWindow";
const APP_ICON_RES_ID: usize = 1;
const TRAY_ICON_UID: u32 = 1;

const BASE_WIDTH: i32 = 1160;
const BASE_HEIGHT: i32 = 660;
/// Width of the right-hand column every tab shares.
const RIGHT_COL_W: i32 = 480;
/// Brand block and tab words; tab content starts this far down.
const HEADER_H: i32 = 74;
const TAB_LABELS: [&str; 3] = ["Lighting", "Position", "Settings"];
/// Type scale in tenths of a logical px. Russo One is wider and heavier than a text face, so
/// each step is set a little under the size a regular-weight face would need for the same role.
const FONT_REGULAR: i32 = 145;
/// Headings, tab words, values and the primary button. With a single weight the step up in
/// size, together with full-strength ink, is what sets these apart from body text.
const FONT_EMPHASIS: i32 = 155;
const FONT_SMALL: i32 = 120;
const FONT_TITLE: i32 = 236;
const FONT_SPLASH_TITLE: i32 = 340;
/// Case height the device sizes in `layout_item_rect` were drawn for.
const CASE_REFERENCE_H: i32 = 242;
/// Height of a label / value row in the Settings hardware card.
const HARDWARE_ROW_H: i32 = 22;
const RESIZE_HINT: &str = "Click % to reset";
/// Devices card header on the Lighting tab: title, hairline rule, small gap.
const DEVICES_HEAD_H: i32 = 44;
/// Width of the "Width" / "Height" labels in the Position inspector.
const SIZE_LABEL_W: i32 = 44;
const BASE_PAD: i32 = crate::ui::theme::space::XL;
const ROW_HEIGHT_HEADER_MIN: i32 = 36;
const ROW_HEIGHT_HEADER_MAX: i32 = 50;
/// One height per row context, so a row's fields, dropdowns and labels share top and bottom edges.
const FIELD_H: i32 = 28;
const FIELD_H_COMPACT: i32 = 26;
/// Left text inset shared by edit fields, dropdown fields and dropdown list rows.
const FIELD_TEXT_INSET: i32 = space::SM;
/// Gap between an inline label and the control it names.
const LABEL_GAP: i32 = 8;
/// Opacity of a selected header-table row; controls on that row paint the same plate.
/// Settings card header: title, hairline rule, then this far down to the first content row.
const CARD_HEAD_H: i32 = 50;
/// Gap between a slider control's edge and its painted track.
const TRACK_INSET: i32 = 10;
/// Space under the shared footer (Quit / Apply & Save) above the window edge (~12–16px).
const FOOTER_BOTTOM_PAD: i32 = 16;
/// Shared outer gap between peer boxes (Settings cards, Lighting panel→devices, Position stacks).
const BOX_GAP: i32 = 12;

const TIMER_DEBOUNCE_PREVIEW: usize = 1;
const TIMER_AUDIO_METER: usize = 2;
const TIMER_OPEN_ANIM: usize = 3;
const TIMER_PILL_ANIM: usize = 4;
const TIMER_SLOT_PARAM_ANIM: usize = 5;
const TIMER_MODE_SPEED_ANIM: usize = 6;
const DEBOUNCE_MS: u32 = 30;
const AUDIO_METER_MS: u32 = 60;
const OPEN_ANIM_TICK_MS: u32 = 16;
const OPEN_ANIM_FADE_SECS: f32 = 0.18;
const OPEN_ANIM_TOTAL_SECS: f32 = 1.24;
const PILL_ANIM_TICK_MS: u32 = 16;
const PILL_ANIM_SECS: f32 = 0.20;
const SLOT_PARAM_ANIM_TICK_MS: u32 = 16;
const SLOT_PARAM_ANIM_SECS: f32 = 0.22;
const MODE_SPEED_ANIM_TICK_MS: u32 = 16;
const MODE_SPEED_ANIM_SECS: f32 = 0.22;
/// Full 6-zone GPU I2C is ~54 ms CPU on RX 9060 XT. Tray budget ~5% ⇒ ≤0.9 Hz.
const GPU_TRAY_MIN_INTERVAL_MS: u64 = 1100;
/// Window-open target ≥10 GPU updates/sec for 1-colour fades.
const GPU_UI_MIN_INTERVAL_MS: u64 = 100;

// Control IDs — Lighting tab
const ID_HEX_EDIT: i32 = 101;
const ID_R_EDIT: i32 = 102;
const ID_G_EDIT: i32 = 103;
const ID_B_EDIT: i32 = 104;
const ID_SAVE_CUSTOM_BTN: i32 = 105;
const ID_BRIGHT_SLIDER: i32 = 106;
const ID_CONTRAST_SLIDER: i32 = 107;
const ID_POWER_BTN: i32 = 108;
const ID_APPLY_SAVE_BTN: i32 = 109;
const ID_LIGHT_MUSIC_GAIN_SLIDER: i32 = 110;
const ID_LIGHT_SPEED_SLIDER: i32 = 111;

// Control IDs — Position tab (2D layout canvas + header controls)
const ID_HDR_RESET_BTN: i32 = 201;
const ID_HDR_RESET_NAMES_BTN: i32 = 202;
const ID_POS_SWEEP_COMBO: i32 = 203;
const ID_POS_RESET_LAYOUT_BTN: i32 = 204;
const ID_POS_KIND_COMBO: i32 = 205;
const ID_POS_ROTATE_BTN: i32 = 206;
const ID_POS_FLIP_BTN: i32 = 207;
const ID_POS_FANS_COMBO: i32 = 208;
const ID_POS_W_DEC_BTN: i32 = 209;
const ID_POS_W_INC_BTN: i32 = 210;
const ID_POS_H_DEC_BTN: i32 = 211;
const ID_POS_H_INC_BTN: i32 = 212;
const ID_POS_ADD_FAN_BTN: i32 = 213;
const ID_POS_REMOVE_FAN_BTN: i32 = 214;
const ID_POS_HUB_HDR_COMBO: i32 = 215;
const ID_HDR_CHECK_BASE: i32 = 300;
const ID_HDR_NAME_EDIT_BASE: i32 = 350;
const ID_HDR_LED_EDIT_BASE: i32 = 400;
const ID_HDR_ORDER_COMBO_BASE: i32 = 500;

// Control IDs — Settings tab
const ID_MODE_COMBO: i32 = 600;
const ID_SET_BG_CHK: i32 = 601;
const ID_SET_STARTUP_CHK: i32 = 602;
const ID_SET_GPU_CHK: i32 = 603;
const ID_SET_RESCAN_BTN: i32 = 604;
const ID_SET_INSTALL_BTN: i32 = 605;
const ID_SET_QUIT_BTN: i32 = 606;
const ID_THEME_COMBO: i32 = 607;
const ID_SET_TWO_COLOR_CHK: i32 = 608;
const ID_SET_MODE_ADD_BTN: i32 = 609;
const ID_SET_MODE_RESET_BTN: i32 = 610;
const ID_SET_FAN_LEDS_EDIT: i32 = 611;
const ID_SET_MUSIC_GAIN_SLIDER: i32 = 612;
const ID_SET_SPEED_SLIDER: i32 = 613;

// Tray popup menu command IDs
const ID_TRAY_OPEN: usize = 9001;
const ID_TRAY_TOGGLE_POWER: usize = 9002;
const ID_TRAY_SYNC_NOW: usize = 9003;
const ID_TRAY_QUIT: usize = 9004;

static LAST_WORKER_STATUS: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static LAST_DETECTED_GPU: OnceLock<Mutex<Option<GpuDeviceInfo>>> = OnceLock::new();
static WAKE_MSG_ID: OnceLock<u32> = OnceLock::new();
static TASKBAR_CREATED_MSG_ID: OnceLock<u32> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Lighting = 0,
    Position = 1,
    Settings = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragTarget {
    None,
    ColorWheel,
    LayoutItem,
    ResizeLayoutWidth,
    ResizeLayoutHeight,
    ResizeLayoutCorner,
}

struct WorkerJob {
    hwnd_raw: usize,
    controller: Option<DetectedController>,
    gpu: Option<GpuDeviceInfo>,
    sync_gpu: bool,
    request: rgb_core::ApplyRequest,
    use_mock: bool,
    silent_status: bool,
    generation: u64,
    is_animation_frame: bool,
    /// When set, the apply worker signals once after finishing this job (`true` = no hard errors).
    done: Option<mpsc::SyncSender<bool>>,
}

fn is_stale_animation_job(job: &WorkerJob, latest_gen: u64) -> bool {
    job.is_animation_frame && job.generation < latest_gen
}

fn coalesce_worker_job(
    mut current: WorkerJob,
    newer: WorkerJob,
    latest_gen: u64,
) -> Option<WorkerJob> {
    if is_stale_animation_job(&newer, latest_gen) {
        if let Some(d) = newer.done {
            let _ = d.try_send(false);
        }
        return (!is_stale_animation_job(&current, latest_gen)).then_some(current);
    }
    if is_stale_animation_job(&current, latest_gen) {
        if let Some(d) = current.done {
            let _ = d.try_send(false);
        }
        return Some(newer);
    }
    let keep_save = current.request.save_to_flash || newer.request.save_to_flash;
    let keep_gpu = current.sync_gpu || newer.sync_gpu;
    let silent = current.silent_status && newer.silent_status;
    let mut merged = newer;
    // Prefer the newer completion waiter; acknowledge a superseded waiter so blockers unblock.
    merged.done = match (current.done.take(), merged.done.take()) {
        (Some(old), Some(new)) => {
            let _ = old.try_send(false);
            Some(new)
        }
        (old, new) => new.or(old),
    };
    merged.request.save_to_flash = keep_save;
    merged.sync_gpu = keep_gpu;
    merged.silent_status = silent;
    Some(merged)
}

#[derive(Clone)]
struct EffectSnapshot {
    hwnd_raw: usize,
    mode: HardwareMode,
    palette: Vec<Rgb>,
    brightness: u8,
    leds_per_fan: u16,
    music_gain: u16,
    speed: u16,
    headers: Vec<HeaderConfig>,
    controller_headers: Vec<HeaderInfo>,
    layout: LayoutConfig,
    gpu_zone_count: usize,
    controller: Option<DetectedController>,
    gpu: Option<GpuDeviceInfo>,
    sync_gpu: bool,
    use_mock: bool,
    generation: u64,
}

struct EffectEngine {
    running: Arc<AtomicBool>,
    level_pct: Arc<AtomicU8>,
    snapshot: Arc<Mutex<EffectSnapshot>>,
    handle: Option<thread::JoinHandle<()>>,
}

fn rgb_slice_changed(a: &[Rgb], b: &[Rgb]) -> bool {
    // Threshold 1: at slow Speed a 2-step gate held the same frame for hundreds of ms
    // then jumped, which read as chunky brightness / colour fades.
    a.len() != b.len()
        || a.iter().zip(b.iter()).any(|(x, y)| {
            x.r.abs_diff(y.r) >= 1 || x.g.abs_diff(y.g) >= 1 || x.b.abs_diff(y.b) >= 1
        })
}

fn header_strips_changed(a: &[(String, Vec<Rgb>)], b: &[(String, Vec<Rgb>)]) -> bool {
    a.len() != b.len()
        || a.iter()
            .zip(b.iter())
            .any(|((id_a, leds_a), (id_b, leds_b))| id_a != id_b || rgb_slice_changed(leds_a, leds_b))
}

impl EffectEngine {
    fn start(
        initial: EffectSnapshot,
        worker_tx: mpsc::Sender<WorkerJob>,
        level_pct: Arc<AtomicU8>,
        ui_hidden: Arc<AtomicBool>,
    ) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let snapshot = Arc::new(Mutex::new(initial));

        let run_flag = Arc::clone(&running);
        let snap_ref = Arc::clone(&snapshot);
        let lvl_ref = Arc::clone(&level_pct);
        let hidden_ref = Arc::clone(&ui_hidden);

        let handle = thread::spawn(move || {
            let mut loopback: Option<WasapiLoopback> = None;
            let mut last_sent: Option<(Rgb, u8, Vec<Rgb>, Vec<(String, Vec<Rgb>)>, Vec<Rgb>)> =
                None;
            let started = Instant::now();
            let mut last_tick = Instant::now();
            let mut rot_phase: f32 = 0.0;
            let mut last_gpu_steady: Option<(Rgb, u8)> = None;
            let mut last_gpu_send: Option<Instant> = None;
            let mut last_snap_gen: u64 = 0;

            while run_flag.load(Ordering::Relaxed) {
                let snap = match snap_ref.lock() {
                    Ok(g) => g.clone(),
                    Err(_) => break,
                };
                if snap.generation != last_snap_gen {
                    last_gpu_steady = None;
                    last_gpu_send = None;
                    last_snap_gen = snap.generation;
                }
                let ui_hidden = hidden_ref.load(Ordering::Relaxed);
                let now = Instant::now();
                let dt = now.duration_since(last_tick).as_secs_f32().clamp(0.0, 0.25);
                last_tick = now;

                let frame = if snap.mode == HardwareMode::MusicSync {
                    if loopback.is_none() {
                        match WasapiLoopback::open_default() {
                            Ok(dev) => loopback = Some(dev),
                            Err(err) => {
                                lvl_ref.store(0, Ordering::Relaxed);
                                let store = LAST_WORKER_STATUS.get_or_init(|| Mutex::new(None));
                                if let Ok(mut guard) = store.lock() {
                                    *guard = Some(format!("Music Sync waiting: {err}"));
                                }
                                unsafe {
                                    PostMessageW(snap.hwnd_raw as HWND, WM_APPLY_RESULT, 1, 0);
                                }
                                for _ in 0..10 {
                                    if !run_flag.load(Ordering::Relaxed) {
                                        return;
                                    }
                                    thread::sleep(Duration::from_millis(50));
                                }
                                continue;
                            }
                        }
                    }

                    let gain = (snap.music_gain.clamp(MIN_MUSIC_GAIN, MAX_MUSIC_GAIN) as f32) / 100.0;
                    let energy = match loopback.as_mut().unwrap().poll_energy_with_gain(gain) {
                        Ok(e) => e,
                        Err(_) => {
                            loopback = None;
                            thread::sleep(Duration::from_millis(120));
                            continue;
                        }
                    };

                    let meter = ((energy.level * 0.65 + energy.bass * 0.35).clamp(0.0, 1.0)
                        * 100.0)
                        .round() as u8;
                    lvl_ref.store(meter, Ordering::Relaxed);

                    // Rotate dual/multi-color fan ring smoothly and accelerate on bass & beat hits.
                    rot_phase = (rot_phase + dt * (0.20 + energy.bass * 0.45 + energy.beat * 0.90))
                        .rem_euclid(1.0);

                    evaluate_music_palette_frame(
                        &snap.palette,
                        snap.brightness,
                        energy.level,
                        energy.bass,
                        energy.beat,
                        rot_phase,
                        snap.leds_per_fan as usize,
                    )
                } else {
                    if loopback.is_some() {
                        loopback = None;
                        lvl_ref.store(0, Ordering::Relaxed);
                    }
                    evaluate_spatial_effect_frame(
                        snap.mode,
                        &snap.palette,
                        scale_effect_elapsed(started.elapsed().as_secs_f32(), snap.speed),
                        snap.brightness,
                        snap.leds_per_fan as usize,
                        &snap.layout,
                        &snap.controller_headers,
                        &snap.headers,
                        snap.gpu_zone_count,
                    )
                };

                let changed = match last_sent {
                    None => true,
                    Some((pr, pb, ref pf, ref ph, ref pg)) => {
                        // Any 1-level change is a real frame — skipping ±1 at 0.25× made
                        // Breathing / Cycle sit for ~500 ms then jump several steps.
                        pr.r.abs_diff(frame.primary_color.r) >= 1
                            || pr.g.abs_diff(frame.primary_color.g) >= 1
                            || pr.b.abs_diff(frame.primary_color.b) >= 1
                            || pb.abs_diff(frame.brightness) >= 1
                            || rgb_slice_changed(pf, &frame.fan_led_colors)
                            || header_strips_changed(ph, &frame.header_led_colors)
                            || rgb_slice_changed(pg, &frame.gpu_zone_colors)
                    }
                };

                if changed {
                    last_sent = Some((
                        frame.primary_color,
                        frame.brightness,
                        frame.fan_led_colors.clone(),
                        frame.header_led_colors.clone(),
                        frame.gpu_zone_colors.clone(),
                    ));
                    // GPU with 2+ colours is locked to colour 1 — write it once, not every frame.
                    // Single-colour GPU follows the board with a full 6-zone write (~54 ms CPU on
                    // this card; lead-zone-only could not be confirmed). Time-based cadence:
                    // window ≥10 Hz; tray ~0.9 Hz so one-core CPU stays around 5%.
                    let gpu_steady_key = if snap.palette.len() >= 2 {
                        snap.palette.first().copied().map(|c| (c, snap.brightness))
                    } else {
                        None
                    };
                    let send_gpu_this_frame = snap.sync_gpu
                        && match gpu_steady_key {
                            Some(key) => last_gpu_steady != Some(key),
                            None => {
                                let min_ms = if ui_hidden {
                                    GPU_TRAY_MIN_INTERVAL_MS
                                } else {
                                    GPU_UI_MIN_INTERVAL_MS
                                };
                                last_gpu_send
                                    .map(|t| t.elapsed() >= Duration::from_millis(min_ms))
                                    .unwrap_or(true)
                            }
                        };
                    // Only remember a steady key after we actually queue a GPU write.
                    // Recording it while sync is off (or a write was skipped) left the card
                    // stuck on an old colour when the user later turned sync on or added swatches.
                    if send_gpu_this_frame {
                        last_gpu_send = Some(Instant::now());
                        if let Some(key) = gpu_steady_key {
                            last_gpu_steady = Some(key);
                        }
                    } else if gpu_steady_key.is_none() {
                        last_gpu_steady = None;
                    }

                    let mut req = rgb_core::ApplyRequest {
                        power_on: true,
                        color: frame.primary_color,
                        brightness: frame.brightness,
                        mode: HardwareMode::Static,
                        save_to_flash: false,
                        headers: snap.headers,
                        zone_colors: frame.zone_colors,
                        fan_led_colors: frame.fan_led_colors,
                        header_led_colors: frame.header_led_colors,
                        gpu_zone_colors: frame.gpu_zone_colors,
                        smooth_rgb_scaling: true,
                        gpu_steady_brightness: None,
                    };
                    // 2+ colours: GPU holds steady first swatch (contrast already in palette[0]).
                    // Motherboard keeps the full animated/multi palette above.
                    if snap.palette.len() >= 2 {
                        req.lock_gpu_to_steady_color(
                            snap.palette[0],
                            snap.gpu_zone_count.max(1),
                            snap.brightness,
                        );
                    }
                    if !run_flag.load(Ordering::Acquire) {
                        break;
                    }
                    let _ = worker_tx.send(WorkerJob {
                        hwnd_raw: snap.hwnd_raw,
                        controller: snap.controller,
                        gpu: snap.gpu,
                        sync_gpu: send_gpu_this_frame,
                        request: req,
                        use_mock: snap.use_mock,
                        silent_status: true,
                        generation: snap.generation,
                        is_animation_frame: true,
                        done: None,
                    });
                }

                // Keep a steady tick so Speed only stretches the effect phase, never the
                // frame interval. Sleeping 500–2000 ms on "unchanged" made slow fades hold
                // then jump. Writes still only happen when `changed` above.
                let sleep_ms = if snap.mode == HardwareMode::Static {
                    if ui_hidden {
                        150
                    } else {
                        80
                    }
                } else if ui_hidden {
                    90
                } else {
                    45
                };
                thread::sleep(Duration::from_millis(sleep_ms));
            }
            lvl_ref.store(0, Ordering::Relaxed);
        });

        Self {
            running,
            level_pct,
            snapshot,
            handle: Some(handle),
        }
    }

    fn update_snapshot(&self, snap: EffectSnapshot) {
        if let Ok(mut guard) = self.snapshot.lock() {
            *guard = snap;
        }
    }

    fn stop(mut self) {
        self.running.store(false, Ordering::Release);
        self.level_pct.store(0, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

struct HeaderRowControls {
    header_id: String,
    default_name: String,
    check_hwnd: HWND,
    name_edit_hwnd: HWND,
    led_edit_hwnd: HWND,
    order_combo_hwnd: HWND,
    swatch_rect: RECT,
    row_rect: RECT,
    name_field_rect: RECT,
    led_field_rect: RECT,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DeviceState {
    Synced,
    Override,
    Disabled,
    NotSynced,
    LightsOff,
}

impl DeviceState {
    const fn label(self) -> &'static str {
        match self {
            Self::Synced => "Synced",
            Self::Override => "Override",
            Self::Disabled => "Disabled",
            Self::NotSynced => "Not synced",
            Self::LightsOff => "Lights off",
        }
    }
}

/// A row of the Lighting tab's Devices card.
struct DeviceReadout {
    /// Layout item to select when the row is clicked.
    layout_id: String,
    name: String,
    detail: String,
    state: DeviceState,
    /// What the device is showing; empty when it is dark.
    colors: Vec<Rgb>,
}

/// Lerp brightness + contrast when applying Preset/Custom swatches.
#[derive(Clone, Copy)]
struct SlotParamAnim {
    start: Instant,
    from_bri: u8,
    to_bri: u8,
    from_contrast: u8,
    to_contrast: u8,
    /// Mode-palette slot receiving the animated contrast (destination).
    slot: usize,
}

/// Which colour source owns the live Brightness/Contrast sliders.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ColourSource {
    /// Mode colour pill (Color 1 / Color 2 / …).
    ModeSlot,
    Preset(usize),
    Custom(usize),
}

/// Lerp Speed when switching lighting modes (per-mode / active-slot memory).
#[derive(Clone, Copy)]
struct ModeSpeedAnim {
    start: Instant,
    from_speed: u16,
    to_speed: u16,
    mode: HardwareMode,
    /// Destination colour slot receiving the animated rate.
    slot: usize,
}

struct AppState {
    theme: Theme,
    dpi: u32,
    font_title: HFONT,
    font_splash_title: HFONT,
    font_regular: HFONT,
    font_bold: HFONT,
    font_small: HFONT,
    /// Line height of `font_regular` in px; borderless edits are exactly this tall.
    text_cell_h: i32,
    bg_brush: HBRUSH,
    surface_brush: HBRUSH,
    surface_alt_brush: HBRUSH,
    input_brush: HBRUSH,
    bg_wave_bmp: HBITMAP,
    bg_wave_size: (i32, i32),
    bg_wave_dark: bool,
    /// Notification-area icon, sized for the system DPI.
    app_icon_small: HICON,
    /// Title bar icon, sized for the window's DPI.
    app_icon_win_small: HICON,
    /// Taskbar and Alt+Tab icon, sized for the window's DPI.
    app_icon_large: HICON,
    /// The 256 px frame every other size, the header logo and the splash are scaled from.
    app_icon_splash: HICON,

    config: AppConfig,
    hsv: Hsv,
    active_color_slot: u8,
    updating_color_inputs: bool,
    updating_header_names: bool,
    updating_fan_leds: bool,

    use_mock: bool,
    controller: Option<DetectedController>,
    controller_info: ControllerInfo,
    gpu: Option<GpuDeviceInfo>,
    board_label: String,
    bios_version: String,
    conflicts: ConflictReport,
    status_line: String,
    status_is_error: bool,
    install_status_note: String,

    active_tab: ActiveTab,
    drag: DragTarget,
    bitmaps: PickerBitmaps,
    tray_installed: bool,
    tray_notice_shown: bool,
    force_quit: bool,
    /// True after a suspend/shutdown lights-off until resume restores saved lighting.
    lights_held_off_for_suspend: bool,

    audio_level_pct: Arc<AtomicU8>,
    /// Shared with the effect thread: true while the HWND is hidden in the tray.
    ui_hidden: Arc<AtomicBool>,
    effect_engine: Option<EffectEngine>,

    // Layout rects (physical px)
    tab_rects: [RECT; 3],
    /// One pill per active mode colour on the Lighting tab (up to `MAX_MODE_COLORS`).
    mode_slot_rects: [RECT; MAX_MODE_COLORS],
    /// "+" pill after the last colour slot; empty when the 5-colour cap is reached.
    mode_add_rect: RECT,
    /// Per-pill close (×) hit targets; empty when only one colour remains.
    mode_slot_close_rects: [RECT; MAX_MODE_COLORS],
    /// Short fade when a Lighting colour pill (or the +) is added or removed.
    pill_anim_start: Option<Instant>,
    pill_anim_fade_in: Option<usize>,
    pill_anim_fade_out: Option<(RECT, Rgb, String)>,
    pill_anim_add: Option<(RECT, bool)>,
    /// Smooth bri/contrast slide when applying Preset/Custom swatches.
    slot_param_anim: Option<SlotParamAnim>,
    /// Smooth Speed slide when switching lighting modes.
    mode_speed_anim: Option<ModeSpeedAnim>,
    /// Live Contrast slider value (mirrors root `config.brightness` for Brightness).
    /// Mode-palette / Preset / Custom memory stays on the slot arrays; this drives the thumb.
    live_contrast: u8,
    /// Ignore WM_HSCROLL from programmatic TBM_SETPOS during bri/contrast/speed sync.
    slider_scroll_guard: u32,
    /// Preset/Custom swatch that owns the current bri/contrast memory (if any).
    colour_source: ColourSource,
    wheel_rect: RECT,
    /// Lighting mode pills under the colour wheel (same list/order as the Settings dropdown).
    mode_row_rects: [RECT; 12],
    preview_swatch_rect: RECT,
    preset_rects: [RECT; PRESET_SWATCH_COUNT],
    custom_rects: [RECT; CUSTOM_COLOR_SLOTS],
    brightness_row_rect: RECT,
    contrast_row_rect: RECT,
    music_gain_row_rect: RECT,
    mode_pill_rect: RECT,
    status_bar_rect: RECT,
    conflict_rect: RECT,

    // Settings card rects & custom color rects
    set_card_appear_rect: RECT,
    set_card_bg_rect: RECT,
    set_card_gpu_rect: RECT,
    set_card_app_rect: RECT,
    set_card_theme_rect: RECT,
    dev_panel_rect: RECT,
    set_mode_swatch_rects: [RECT; MAX_MODE_COLORS],
    set_music_gain_row_rect: RECT,
    light_panel_rect: RECT,

    // Painted frames that host the borderless edit controls
    hex_field_rect: RECT,
    rgb_field_rects: [RECT; 3],
    set_fan_leds_field_rect: RECT,
    /// Left edges of the header table columns: name, color override, LEDs / order.
    hdr_col_x: [i32; 3],
    pos_insp_rows: [RECT; 3],
    /// Left edge of the Quit button when it has to share the footer row on Settings.
    quit_footer_x: Option<i32>,

    // Open logo splash animation & initial window positioning
    open_anim_start: Option<Instant>,
    open_anim_layered: bool,
    has_positioned_window: bool,

    // Lighting child controls
    hex_edit: HWND,
    r_edit: HWND,
    g_edit: HWND,
    b_edit: HWND,
    save_custom_btn: HWND,
    bright_slider: HWND,
    contrast_slider: HWND,
    light_music_gain_slider: HWND,
    light_speed_slider: HWND,
    power_btn: HWND,
    apply_save_btn: HWND,

    // Position tab canvas & inspector state
    selected_layout_id: String,
    drag_layout_offset: (i32, i32),
    resize_start_dx: f32,
    resize_start_dy: f32,
    resize_start_scale_x: f32,
    resize_start_scale_y: f32,
    pos_canvas_rect: RECT,
    pos_toolbar_rect: RECT,
    /// Useful layout summary / tip / quick-action hints under the header reset row.
    pos_help_rect: RECT,
    pos_w_val_rect: RECT,
    pos_h_val_rect: RECT,
    pos_sweep_combo: HWND,
    pos_add_fan_btn: HWND,
    pos_reset_layout_btn: HWND,
    pos_kind_combo: HWND,
    pos_rotate_btn: HWND,
    pos_flip_btn: HWND,
    pos_fans_combo: HWND,
    pos_hub_hdr_combo: HWND,
    pos_remove_fan_btn: HWND,
    pos_w_dec_btn: HWND,
    pos_w_inc_btn: HWND,
    pos_h_dec_btn: HWND,
    pos_h_inc_btn: HWND,

    // Headers child controls (shown on Position tab below canvas)
    hdr_reset_btn: HWND,
    hdr_reset_names_btn: HWND,
    header_rows: Vec<HeaderRowControls>,

    // Settings child controls
    mode_combo: HWND,
    set_two_color_chk: HWND,
    set_fan_leds_edit: HWND,
    set_mode_add_btn: HWND,
    set_mode_reset_btn: HWND,
    set_music_gain_slider: HWND,
    set_speed_slider: HWND,
    theme_combo: HWND,
    set_bg_chk: HWND,
    set_startup_chk: HWND,
    set_gpu_chk: HWND,
    set_rescan_btn: HWND,
    set_install_btn: HWND,
    set_quit_btn: HWND,

    worker_tx: Option<mpsc::Sender<WorkerJob>>,
    apply_gen: Arc<AtomicU64>,
}

impl AppState {
    fn new(use_mock: bool) -> Self {
        let cfg_path = AppConfig::default_path();
        let mut config = AppConfig::load_or_default(&cfg_path);
        config.apply_at_startup = is_startup_enabled();
        // Colour 1 is selected on open — live brightness/contrast follow that slot.
        config.adopt_slot_brightness(0);
        let live_contrast = config.active_slot_contrast(0);
        let theme = Theme::for_preference(config.theme);

        let board = read_motherboard_info();
        let conflicts = detect_conflicts();

        let (controller, controller_info) = if use_mock {
            let mock = MockController::new();
            (None, mock.info().clone())
        } else {
            let detected = detect_controllers();
            if let Some(first) = detected.into_iter().next() {
                let info = first.info.clone();
                (Some(first), info)
            } else {
                let mock = MockController::new();
                (None, mock.info().clone())
            }
        };

        let gpu = if use_mock {
            None
        } else {
            detect_gpu_rgb().into_iter().next()
        };

        for h in &controller_info.headers {
            if !config.headers.iter().any(|c| c.id == h.id) {
                config.headers.push(HeaderConfig::for_header(h));
            }
        }
        config.layout.ensure_defaults(
            &controller_info.headers,
            gpu.is_some() || use_mock,
            &config.headers,
        );
        let selected_layout_id = controller_info
            .headers
            .first()
            .map(|h| h.id.clone())
            .or_else(|| config.layout.items.first().map(|it| it.id.clone()))
            .unwrap_or_default();

        let hsv = config.active_slot_color(0).to_hsv();

        let (tx, rx) = mpsc::channel::<WorkerJob>();
        let apply_gen = Arc::new(AtomicU64::new(1));
        let worker_gen = Arc::clone(&apply_gen);
        let initial_gpu = gpu.clone();
        thread::spawn(move || {
            let mut cached_gpu = initial_gpu;
            let mut last_gpu_redetect: Option<Instant> = None;
            let mut cached_board: Option<(String, Box<dyn Controller>)> = None;
            let mut gpu_session: Option<GpuI2cSession> = None;

            while let Ok(first) = rx.recv() {
                let latest_gen = worker_gen.load(Ordering::Acquire);
                let mut current: Option<WorkerJob> = if is_stale_animation_job(&first, latest_gen)
                {
                    if let Some(d) = first.done {
                        let _ = d.try_send(false);
                    }
                    None
                } else {
                    Some(first)
                };

                while let Ok(newer) = rx.try_recv() {
                    let cur_gen = worker_gen.load(Ordering::Acquire);
                    current = match current {
                        Some(prev) => coalesce_worker_job(prev, newer, cur_gen),
                        None => {
                            if is_stale_animation_job(&newer, cur_gen) {
                                if let Some(d) = newer.done {
                                    let _ = d.try_send(false);
                                }
                                None
                            } else {
                                Some(newer)
                            }
                        }
                    };
                }

                let Some(job) = current else {
                    continue;
                };
                if is_stale_animation_job(&job, worker_gen.load(Ordering::Acquire)) {
                    continue;
                }

                if job.gpu.is_some() {
                    cached_gpu = job.gpu.clone();
                }

                let mut errors: Vec<String> = Vec::new();
                let mut synced_parts: Vec<&str> = Vec::new();

                if !job.use_mock {
                    if let Some(ref target) = job.controller {
                        let path = target.info.device_path.clone();
                        let reuse = cached_board
                            .as_ref()
                            .is_some_and(|(p, _)| p == &path);
                        if !reuse {
                            cached_board = match open_controller(target) {
                                Ok(ctrl) => Some((path, ctrl)),
                                Err(e) => {
                                    errors.push(format!("Board: {e}"));
                                    None
                                }
                            };
                        }
                        if let Some((_, ctrl)) = cached_board.as_mut() {
                            match ctrl.apply(&job.request) {
                                Ok(()) => synced_parts.push("Motherboard"),
                                Err(e) => {
                                    cached_board = None;
                                    match apply_to_detected(target, &job.request) {
                                        Ok(()) => synced_parts.push("Motherboard"),
                                        Err(_) => errors.push(format!("Board: {e}")),
                                    }
                                }
                            }
                        }
                    }
                    if job.sync_gpu {
                        let should_probe_missing = cached_gpu.is_none()
                            && (!job.is_animation_frame
                                || last_gpu_redetect
                                    .map(|t| t.elapsed() >= Duration::from_secs(5))
                                    .unwrap_or(true));
                        if should_probe_missing {
                            last_gpu_redetect = Some(Instant::now());
                            if let Some(found) = detect_gpu_rgb().into_iter().next() {
                                cached_gpu = Some(found.clone());
                                let gstore = LAST_DETECTED_GPU.get_or_init(|| Mutex::new(None));
                                if let Ok(mut g) = gstore.lock() {
                                    *g = Some(found);
                                }
                            }
                        }

                        if let Some(gpu_dev) = cached_gpu.clone() {
                            if gpu_session.is_none() {
                                gpu_session = GpuI2cSession::open();
                            }
                            // Always write every zone — lead-zone-only could not be confirmed on
                            // this write-only Blackwell protocol (other zones would risk going stale).
                            let apply_result = if let Some(session) = gpu_session.as_mut() {
                                session.apply_mode(
                                    &gpu_dev,
                                    &job.request,
                                    GpuZoneWriteMode::AllZones,
                                )
                            } else {
                                apply_to_gpu(&gpu_dev, &job.request)
                            };
                            match apply_result {
                                Ok(()) => synced_parts.push("GPU"),
                                Err(first_err) => {
                                    gpu_session = None;
                                    // Recover if ADL adapter index shifted (e.g. display wake/topology change)
                                    let mut recovered = false;
                                    if !job.is_animation_frame {
                                        last_gpu_redetect = Some(Instant::now());
                                        if let Some(fresh) = detect_gpu_rgb().into_iter().next() {
                                            cached_gpu = Some(fresh.clone());
                                            let gstore =
                                                LAST_DETECTED_GPU.get_or_init(|| Mutex::new(None));
                                            if let Ok(mut g) = gstore.lock() {
                                                *g = Some(fresh.clone());
                                            }
                                            gpu_session = GpuI2cSession::open();
                                            let ok = if let Some(session) = gpu_session.as_mut() {
                                                session.apply_mode(
                                                    &fresh,
                                                    &job.request,
                                                    GpuZoneWriteMode::AllZones,
                                                )
                                            } else {
                                                apply_to_gpu(&fresh, &job.request)
                                            };
                                            if ok.is_ok() {
                                                synced_parts.push("GPU");
                                                recovered = true;
                                            }
                                        }
                                    }
                                    if !recovered {
                                        errors.push(format!("GPU: {first_err}"));
                                    }
                                }
                            }
                        }
                    }
                } else {
                    synced_parts.push("Mock");
                }

                let is_err = !errors.is_empty() || synced_parts.is_empty();
                if let Some(done) = job.done {
                    let _ = done.try_send(!is_err);
                }

                if job.silent_status && errors.is_empty() {
                    continue;
                }

                let (is_err, msg) = if !errors.is_empty() {
                    (true, errors.join(" | "))
                } else if synced_parts.is_empty() {
                    (true, "No active RGB hardware detected".to_string())
                } else if job.request.mode == HardwareMode::MusicSync && job.request.power_on {
                    (
                        false,
                        format!("Music Sync active · {}", synced_parts.join(" + ")),
                    )
                } else {
                    let suffix = if job.request.save_to_flash {
                        "saved"
                    } else {
                        "live"
                    };
                    (false, format!("Synced {} ({suffix})", synced_parts.join(" + ")))
                };

                let store = LAST_WORKER_STATUS.get_or_init(|| Mutex::new(None));
                if let Ok(mut guard) = store.lock() {
                    *guard = Some(msg);
                }
                unsafe {
                    PostMessageW(
                        job.hwnd_raw as HWND,
                        WM_APPLY_RESULT,
                        if is_err { 1 } else { 0 },
                        0,
                    );
                }
            }
        });

        let status_line = if use_mock {
            "Mock mode active".into()
        } else if controller.is_some() && gpu.is_some() {
            "Ready · Motherboard + GPU RGB synced".into()
        } else if controller.is_some() {
            "Ready · Motherboard RGB connected".into()
        } else if gpu.is_some() {
            "Ready · GPU RGB connected".into()
        } else {
            "No supported USB HID / GPU RGB controller found".into()
        };

        let status_is_error = !use_mock && controller.is_none() && gpu.is_none();

        let install_status_note = if installed_exe_path().exists() {
            "Installed in Start Menu & Windows Apps".into()
        } else {
            "Running portable — click Install to add to Start Menu".into()
        };

        Self {
            theme,
            dpi: 96,
            font_title: null_mut(),
            font_splash_title: null_mut(),
            font_regular: null_mut(),
            font_bold: null_mut(),
            font_small: null_mut(),
            text_cell_h: 0,
            bg_brush: null_mut(),
            surface_brush: null_mut(),
            surface_alt_brush: null_mut(),
            input_brush: null_mut(),
            bg_wave_bmp: null_mut(),
            bg_wave_size: (0, 0),
            bg_wave_dark: theme.dark,
            app_icon_small: null_mut(),
            app_icon_win_small: null_mut(),
            app_icon_large: null_mut(),
            app_icon_splash: null_mut(),
            config,
            hsv,
            active_color_slot: 0,
            updating_color_inputs: false,
            updating_header_names: false,
            updating_fan_leds: false,
            use_mock,
            controller,
            controller_info,
            gpu,
            board_label: board.display_label(),
            bios_version: board.bios_version,
            conflicts,
            status_line,
            status_is_error,
            install_status_note,
            active_tab: ActiveTab::Lighting,
            drag: DragTarget::None,
            bitmaps: PickerBitmaps::new(),
            tray_installed: false,
            tray_notice_shown: false,
            force_quit: false,
            lights_held_off_for_suspend: false,
            audio_level_pct: Arc::new(AtomicU8::new(0)),
            ui_hidden: Arc::new(AtomicBool::new(false)),
            effect_engine: None,
            tab_rects: [zero_rect(); 3],
            mode_slot_rects: [zero_rect(); MAX_MODE_COLORS],
            mode_add_rect: zero_rect(),
            mode_slot_close_rects: [zero_rect(); MAX_MODE_COLORS],
            pill_anim_start: None,
            pill_anim_fade_in: None,
            pill_anim_fade_out: None,
            pill_anim_add: None,
            slot_param_anim: None,
            mode_speed_anim: None,
            live_contrast,
            slider_scroll_guard: 0,
            colour_source: ColourSource::ModeSlot,
            wheel_rect: zero_rect(),
            mode_row_rects: [zero_rect(); 12],
            preview_swatch_rect: zero_rect(),
            preset_rects: [zero_rect(); PRESET_SWATCH_COUNT],
            custom_rects: [zero_rect(); CUSTOM_COLOR_SLOTS],
            brightness_row_rect: zero_rect(),
            contrast_row_rect: zero_rect(),
            music_gain_row_rect: zero_rect(),
            mode_pill_rect: zero_rect(),
            status_bar_rect: zero_rect(),
            conflict_rect: zero_rect(),
            set_card_appear_rect: zero_rect(),
            set_card_bg_rect: zero_rect(),
            set_card_gpu_rect: zero_rect(),
            set_card_app_rect: zero_rect(),
            set_card_theme_rect: zero_rect(),
            dev_panel_rect: zero_rect(),
            set_mode_swatch_rects: [zero_rect(); MAX_MODE_COLORS],
            set_music_gain_row_rect: zero_rect(),
            light_panel_rect: zero_rect(),
            hex_field_rect: zero_rect(),
            rgb_field_rects: [zero_rect(); 3],
            set_fan_leds_field_rect: zero_rect(),
            hdr_col_x: [0; 3],
            pos_insp_rows: [zero_rect(); 3],
            quit_footer_x: None,
            open_anim_start: None,
            open_anim_layered: false,
            has_positioned_window: false,
            hex_edit: null_mut(),
            r_edit: null_mut(),
            g_edit: null_mut(),
            b_edit: null_mut(),
            save_custom_btn: null_mut(),
            bright_slider: null_mut(),
            contrast_slider: null_mut(),
            light_music_gain_slider: null_mut(),
            light_speed_slider: null_mut(),
            power_btn: null_mut(),
            apply_save_btn: null_mut(),
            selected_layout_id,
            drag_layout_offset: (0, 0),
            resize_start_dx: 1.0,
            resize_start_dy: 1.0,
            resize_start_scale_x: DEFAULT_LAYOUT_SCALE,
            resize_start_scale_y: DEFAULT_LAYOUT_SCALE,
            pos_canvas_rect: zero_rect(),
            pos_toolbar_rect: zero_rect(),
            pos_help_rect: zero_rect(),
            pos_w_val_rect: zero_rect(),
            pos_h_val_rect: zero_rect(),
            pos_sweep_combo: null_mut(),
            pos_add_fan_btn: null_mut(),
            pos_reset_layout_btn: null_mut(),
            pos_kind_combo: null_mut(),
            pos_rotate_btn: null_mut(),
            pos_flip_btn: null_mut(),
            pos_fans_combo: null_mut(),
            pos_hub_hdr_combo: null_mut(),
            pos_remove_fan_btn: null_mut(),
            pos_w_dec_btn: null_mut(),
            pos_w_inc_btn: null_mut(),
            pos_h_dec_btn: null_mut(),
            pos_h_inc_btn: null_mut(),
            hdr_reset_btn: null_mut(),
            hdr_reset_names_btn: null_mut(),
            header_rows: Vec::new(),
            mode_combo: null_mut(),
            set_two_color_chk: null_mut(),
            set_fan_leds_edit: null_mut(),
            set_mode_add_btn: null_mut(),
            set_mode_reset_btn: null_mut(),
            set_music_gain_slider: null_mut(),
            set_speed_slider: null_mut(),
            theme_combo: null_mut(),
            set_bg_chk: null_mut(),
            set_startup_chk: null_mut(),
            set_gpu_chk: null_mut(),
            set_rescan_btn: null_mut(),
            set_install_btn: null_mut(),
            set_quit_btn: null_mut(),
            worker_tx: Some(tx),
            apply_gen,
        }
    }

    fn s(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    /// Font height in device px from a size in tenths of a logical px.
    fn font_px(&self, tenths: i32) -> i32 {
        ((tenths * self.dpi as i32 + 480) / 960).max(1)
    }

    fn create_gdi_resources(&mut self) {
        self.free_gdi_resources();
        unsafe {
            self.bg_brush = CreateSolidBrush(self.theme.bg);
            self.surface_brush = CreateSolidBrush(self.theme.surface);
            self.surface_alt_brush = CreateSolidBrush(self.theme.surface_alt);
            self.input_brush = CreateSolidBrush(self.theme.input_bg);
            self.font_title = make_font(self.font_px(FONT_TITLE));
            self.font_splash_title = make_font(self.font_px(FONT_SPLASH_TITLE));
            self.font_regular = make_font(self.font_px(FONT_REGULAR));
            self.font_bold = make_font(self.font_px(FONT_EMPHASIS));
            self.font_small = make_font(self.font_px(FONT_SMALL));
            self.text_cell_h = font_cell_height(self.font_regular);
        }
    }

    /// Every edit control paired with the painted field frame that hosts it.
    fn edit_fields(&self) -> Vec<(HWND, RECT)> {
        let mut fields = vec![
            (self.hex_edit, self.hex_field_rect),
            (self.r_edit, self.rgb_field_rects[0]),
            (self.g_edit, self.rgb_field_rects[1]),
            (self.b_edit, self.rgb_field_rects[2]),
            (self.set_fan_leds_edit, self.set_fan_leds_field_rect),
        ];
        for row in &self.header_rows {
            fields.push((row.name_edit_hwnd, row.name_field_rect));
            if !row.led_edit_hwnd.is_null() {
                fields.push((row.led_edit_hwnd, row.led_field_rect));
            }
        }
        fields
    }

    /// The visible edit whose field frame contains the point, so a click on the frame's
    /// padding focuses the edit just like a click on its text.
    fn edit_field_at(&self, x: i32, y: i32) -> Option<HWND> {
        self.edit_fields().into_iter().find_map(|(edit, rc)| {
            let hit = !edit.is_null()
                && pt_in_rect(x, y, &rc)
                && unsafe { IsWindowVisible(edit) } != 0;
            hit.then_some(edit)
        })
    }

    /// Settings section: a frosted panel in dark, a top rule on the open backdrop in light.
    /// The title and its rule sit on the same left and right edges as the card's content.
    unsafe fn paint_card(&self, hdc: HDC, rect: &RECT, title: &str) {
        let inset_x = self.s(space::LG);
        if self.theme.dark {
            draw_elevated_frosted_box(
                hdc,
                rect,
                self.s(radii::LG),
                self.theme.surface,
                self.theme.card_alpha,
                self.theme.hairline,
                self.theme.dark,
            );
        } else {
            // Light: no stacked white cards, so Settings doesn't read as a Windows form stack.
            let top_rule = RECT {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.top + 1,
            };
            let rule_br = CreateSolidBrush(self.theme.hairline);
            FillRect(hdc, &top_rule, rule_br);
            DeleteObject(rule_br as _);
        }

        let title_rc = RECT {
            left: rect.left + inset_x,
            top: rect.top + self.s(10),
            right: rect.right - inset_x,
            bottom: rect.top + self.s(36),
        };
        draw_text(
            hdc,
            self.font_bold,
            self.theme.text,
            title,
            &title_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let rule_y = rect.top + self.s(CARD_HEAD_H - 10);
        let rule = RECT {
            left: rect.left + inset_x,
            top: rule_y,
            right: rect.right - inset_x,
            bottom: rule_y + 1,
        };
        let under_br = CreateSolidBrush(self.theme.hairline);
        FillRect(hdc, &rule, under_br);
        DeleteObject(under_br as _);
    }

    unsafe fn paint_edit_field(&self, hdc: HDC, edit: HWND, field: &RECT) {
        if edit.is_null() || field.right <= field.left || field.bottom <= field.top {
            return;
        }
        let border = if GetFocus() == edit {
            self.theme.border
        } else {
            self.theme.hairline
        };
        // Header-row fields sit on the row plate — matching fill removes the nested
        // darker "black spot" boxes. Other edits keep the usual input chrome.
        let fill = self
            .header_rows
            .iter()
            .find(|row| row.name_edit_hwnd == edit || row.led_edit_hwnd == edit)
            .map(|row| {
                let selected =
                    row.header_id == self.layout_item_source_header_id(&self.selected_layout_id);
                if selected {
                    self.theme.surface_alt
                } else {
                    self.theme.surface
                }
            })
            .unwrap_or(self.theme.input_bg);
        draw_rounded_box(hdc, field, self.s(radii::MD), fill, border);
    }

    /// Closed-field height for every dropdown, by the row context it sits in.
    fn sync_combo_metrics(&self) {
        let compact = self.s(FIELD_H_COMPACT);
        let standard = self.s(FIELD_H);
        let list_row_h = self.s(30).max(24) as LPARAM;
        let mut combos = vec![
            (self.pos_sweep_combo, compact),
            (self.pos_kind_combo, compact),
            (self.pos_fans_combo, compact),
            (self.pos_hub_hdr_combo, compact),
            (self.mode_combo, standard),
            (self.theme_combo, standard),
        ];
        for row in &self.header_rows {
            combos.push((row.order_combo_hwnd, compact));
        }
        unsafe {
            for (combo, closed_h) in combos {
                if !combo.is_null() {
                    set_combo_closed_height(combo, closed_h);
                    SendMessageW(combo, CB_SETITEMHEIGHT, 0, list_row_h);
                }
            }
        }
    }

    fn ensure_wave_background(&mut self, width: i32, height: i32) {
        let w = width.max(1);
        let h = height.max(1);
        if !self.bg_wave_bmp.is_null()
            && self.bg_wave_size == (w, h)
            && self.bg_wave_dark == self.theme.dark
        {
            return;
        }
        unsafe {
            if !self.bg_wave_bmp.is_null() {
                DeleteObject(self.bg_wave_bmp as _);
                self.bg_wave_bmp = null_mut();
            }
        }
        self.bg_wave_bmp = create_minimal_backdrop_dib(w, h, self.theme.dark);
        self.bg_wave_size = (w, h);
        self.bg_wave_dark = self.theme.dark;
    }

    fn apply_child_themes(&self) {
        let dark = self.theme.dark;
        for combo in [
            self.mode_combo,
            self.theme_combo,
            self.pos_sweep_combo,
            self.pos_kind_combo,
            self.pos_fans_combo,
            self.pos_hub_hdr_combo,
        ] {
            apply_combobox_theme(combo, dark);
            unsafe {
                install_premium_combo_chrome(combo);
            }
        }
        for edit in [
            self.hex_edit,
            self.r_edit,
            self.g_edit,
            self.b_edit,
            self.set_fan_leds_edit,
        ] {
            apply_control_theme(edit, dark, "DarkMode_CFD");
        }
        for row in &self.header_rows {
            apply_control_theme(row.name_edit_hwnd, dark, "DarkMode_CFD");
            if !row.led_edit_hwnd.is_null() {
                apply_control_theme(row.led_edit_hwnd, dark, "DarkMode_CFD");
            }
            if !row.order_combo_hwnd.is_null() {
                apply_combobox_theme(row.order_combo_hwnd, dark);
                unsafe {
                    install_premium_combo_chrome(row.order_combo_hwnd);
                }
            }
        }
    }

    fn apply_theme_live(&mut self, hwnd: HWND) {
        self.theme = Theme::for_preference(self.config.theme);
        self.create_gdi_resources();
        apply_titlebar_theme(hwnd, self.theme.dark, self.theme.accent);
        self.apply_fonts_to_children();
        self.apply_child_themes();
        unsafe {
            RedrawWindow(
                hwnd,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
        }
    }

    fn start_open_animation(&mut self, hwnd: HWND) {
        self.open_anim_start = Some(Instant::now());
        self.sync_tab_visibility();
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            if (ex & WS_EX_LAYERED as isize) == 0 {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize);
            }
            self.open_anim_layered = true;
            SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            InvalidateRect(hwnd, null(), 0);
            SetTimer(hwnd, TIMER_OPEN_ANIM, OPEN_ANIM_TICK_MS, None);
        }
    }

    fn tick_open_animation(&mut self, hwnd: HWND) {
        let Some(start) = self.open_anim_start else {
            unsafe {
                KillTimer(hwnd, TIMER_OPEN_ANIM);
            }
            return;
        };
        let elapsed = start.elapsed().as_secs_f32();
        if elapsed >= OPEN_ANIM_TOTAL_SECS {
            self.finish_open_animation(hwnd);
            return;
        }
        unsafe {
            if self.open_anim_layered {
                let t_fade = (elapsed / OPEN_ANIM_FADE_SECS).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t_fade).powi(2);
                let alpha = (ease * 255.0).round().clamp(0.0, 255.0) as u8;
                SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
                if t_fade >= 1.0 {
                    SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
                    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                    if (ex & WS_EX_LAYERED as isize) != 0 {
                        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize));
                    }
                    self.open_anim_layered = false;
                }
            }
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn finish_open_animation(&mut self, hwnd: HWND) {
        let was_active = self.open_anim_start.take().is_some();
        unsafe {
            KillTimer(hwnd, TIMER_OPEN_ANIM);
            if self.open_anim_layered {
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                if (ex & WS_EX_LAYERED as isize) != 0 {
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex & !(WS_EX_LAYERED as isize));
                }
                self.open_anim_layered = false;
            }
            if was_active {
                self.sync_tab_visibility();
                RedrawWindow(
                    hwnd,
                    null(),
                    null_mut(),
                    RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
                );
            }
        }
    }

    fn free_gdi_resources(&mut self) {
        unsafe {
            for h in [
                self.bg_brush as *mut core::ffi::c_void,
                self.surface_brush as _,
                self.surface_alt_brush as _,
                self.input_brush as _,
                self.bg_wave_bmp as _,
                self.font_title as _,
                self.font_splash_title as _,
                self.font_regular as _,
                self.font_bold as _,
                self.font_small as _,
            ] {
                if !h.is_null() {
                    DeleteObject(h);
                }
            }
            self.bg_brush = null_mut();
            self.surface_brush = null_mut();
            self.surface_alt_brush = null_mut();
            self.input_brush = null_mut();
            self.bg_wave_bmp = null_mut();
            self.bg_wave_size = (0, 0);
            self.font_title = null_mut();
            self.font_splash_title = null_mut();
            self.font_regular = null_mut();
            self.font_bold = null_mut();
            self.font_small = null_mut();
        }
    }

    /// Load the 256 px frame of the app icon and build every size the app shows from it.
    fn load_app_icons(&mut self, hinst: HINSTANCE) {
        unsafe {
            self.app_icon_splash = LoadImageW(
                hinst,
                APP_ICON_RES_ID as *const u16,
                IMAGE_ICON,
                256,
                256,
                LR_DEFAULTCOLOR,
            ) as HICON;
            // The notification area sizes its icons for the system DPI, whichever monitor the
            // window is on, so this one is made once.
            let tray = GetSystemMetrics(SM_CXSMICON).max(16);
            self.app_icon_small = self.sized_app_icon(hinst, tray);
            self.rebuild_window_icons(hinst);
        }
    }

    /// The app icon at exactly `size` px, averaged down from the 256 px frame. Asking Windows
    /// for a size the file does not hold makes it stretch the nearest frame, which is what
    /// blurs the 20 and 40 px icons a 125% display wants.
    unsafe fn sized_app_icon(&self, hinst: HINSTANCE, size: i32) -> HICON {
        let made = aa::make_icon(self.app_icon_splash, size);
        if !made.is_null() {
            return made;
        }
        LoadImageW(
            hinst,
            APP_ICON_RES_ID as *const u16,
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        ) as HICON
    }

    /// (Re)build the title bar and taskbar icons for the window's current DPI.
    unsafe fn rebuild_window_icons(&mut self, hinst: HINSTANCE) {
        let small = GetSystemMetricsForDpi(SM_CXSMICON, self.dpi).max(16);
        let large = GetSystemMetricsForDpi(SM_CXICON, self.dpi).max(32);
        let (old_small, old_large) = (self.app_icon_win_small, self.app_icon_large);
        self.app_icon_win_small = self.sized_app_icon(hinst, small);
        self.app_icon_large = self.sized_app_icon(hinst, large);
        if !old_small.is_null() {
            DestroyIcon(old_small);
        }
        if !old_large.is_null() {
            DestroyIcon(old_large);
        }
    }

    /// Hand the window its icons. Called after creation and whenever the DPI changes.
    unsafe fn apply_window_icons(&self, hwnd: HWND) {
        if !self.app_icon_large.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, self.app_icon_large as LPARAM);
        }
        if !self.app_icon_win_small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, self.app_icon_win_small as LPARAM);
        }
    }

    /// The largest frame of the app icon, which the header logo and splash are scaled from.
    fn app_icon_master(&self) -> HICON {
        if !self.app_icon_splash.is_null() {
            self.app_icon_splash
        } else {
            self.app_icon_large
        }
    }

    fn install_tray_icon(&mut self, hwnd: HWND) {
        if self.tray_installed {
            self.update_tray_tooltip(hwnd);
            return;
        }
        place_tray_icon_in_overflow();
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = TRAY_ICON_UID;
            nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY_ICON;
            nid.hIcon = if !self.app_icon_small.is_null() {
                self.app_icon_small
            } else {
                self.app_icon_large
            };
            write_tray_tip(&mut nid.szTip, &self.tray_tooltip_text());
            if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                self.tray_installed = true;
                place_tray_icon_in_overflow();
            }
        }
    }

    fn show_tray_minimized_notice(&mut self, hwnd: HWND) {
        if !self.tray_installed || self.tray_notice_shown {
            return;
        }
        self.tray_notice_shown = true;
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = TRAY_ICON_UID;
            nid.uFlags = NIF_INFO;
            nid.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
            write_wide_slice(&mut nid.szInfoTitle, "Minimal RGB");
            write_wide_slice(
                &mut nid.szInfo,
                "Running in the system tray. Click the tray icon anytime to reopen.",
            );
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn update_tray_tooltip(&self, hwnd: HWND) {
        if !self.tray_installed {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = TRAY_ICON_UID;
            nid.uFlags = NIF_TIP;
            write_tray_tip(&mut nid.szTip, &self.tray_tooltip_text());
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn remove_tray_icon(&mut self, hwnd: HWND) {
        if !self.tray_installed {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = TRAY_ICON_UID;
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.tray_installed = false;
    }

    /// Index of the mode colour currently driven by the circular picker.
    fn editing_slot(&self) -> usize {
        let n = self.config.active_mode_colors().len().max(1);
        (self.active_color_slot as usize).min(n - 1)
    }

    fn editing_color(&self) -> Rgb {
        self.config.active_slot_color(self.editing_slot())
    }

    fn set_editing_color(&mut self, c: Rgb) {
        self.config.set_active_slot_color(self.editing_slot(), c);
    }

    fn select_color_slot(&mut self, hwnd: HWND, slot: u8) {
        let n = self.config.active_mode_colors().len().max(1);
        let new_slot = (slot as usize).min(n - 1);
        if new_slot == self.active_color_slot as usize
            && self.colour_source == ColourSource::ModeSlot
        {
            return;
        }
        self.colour_source = ColourSource::ModeSlot;
        // Colour pills snap bri/contrast/speed — no lerp (Duane). Mode switches still tween Speed;
        // Preset/Custom swatches still lerp bri/contrast via `apply_swatch_colour`.
        self.finish_mode_speed_anim(hwnd, false);
        self.finish_slot_param_anim(hwnd, false);
        self.active_color_slot = new_slot as u8;
        self.hsv = self.editing_color().to_hsv();
        self.sync_color_inputs(null_mut());
        let to_bri = self.config.active_slot_brightness(new_slot);
        let to_contrast = self.config.active_slot_contrast(new_slot);
        let to_speed = self.config.active_slot_speed(new_slot);
        self.config.set_active_slot_brightness(new_slot, to_bri);
        self.config.set_active_slot_contrast(new_slot, to_contrast);
        self.config.set_active_slot_speed(new_slot, to_speed);
        self.live_contrast = to_contrast;
        self.sync_brightness_slider();
        self.sync_contrast_slider();
        self.sync_speed_sliders();
        if self.needs_effect_engine() {
            let _ = self.sync_effect_engine(hwnd);
        }
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
    }

    /// Apply a Preset/Custom colour into the active mode slot and restore that swatch's bri/contrast.
    fn apply_swatch_colour(
        &mut self,
        hwnd: HWND,
        colour: Rgb,
        to_bri: u8,
        to_contrast: u8,
        source: ColourSource,
    ) {
        self.finish_slot_param_anim(hwnd, false);
        self.colour_source = source;
        self.set_editing_color(colour);
        self.hsv = colour.to_hsv();
        self.config.power_on = true;
        self.sync_color_inputs(null_mut());
        self.sync_power_button();
        self.start_bri_contrast_anim(hwnd, to_bri.min(100), to_contrast.min(100));
        // Live LEDs: colour changes immediately; bri/contrast lerp via the anim timer.
        self.send_apply(hwnd, false);
    }

    fn start_bri_contrast_anim(&mut self, hwnd: HWND, to_bri: u8, to_contrast: u8) {
        let from_bri = self.displayed_brightness();
        let from_contrast = self.displayed_contrast();
        let slot = self.editing_slot();
        let to_bri = to_bri.min(100);
        let to_contrast = to_contrast.min(100);
        if from_bri == to_bri && from_contrast == to_contrast {
            self.config.brightness = to_bri;
            self.config.set_active_slot_contrast(slot, to_contrast);
            self.config.set_active_slot_brightness(slot, to_bri);
            self.live_contrast = to_contrast;
            self.sync_brightness_slider();
            self.sync_contrast_slider();
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
            return;
        }
        self.slot_param_anim = Some(SlotParamAnim {
            start: Instant::now(),
            from_bri,
            to_bri,
            from_contrast,
            to_contrast,
            slot,
        });
        self.apply_slot_param_progress(hwnd, 0.0);
        unsafe {
            SetTimer(
                hwnd,
                TIMER_SLOT_PARAM_ANIM,
                SLOT_PARAM_ANIM_TICK_MS,
                None,
            );
            InvalidateRect(hwnd, null(), 0);
        }
    }

    /// Mirror live bri/contrast onto the focused Preset/Custom swatch (mode slot always updated).
    fn remember_source_bri_contrast(&mut self, bri: u8, contrast: u8) {
        match self.colour_source {
            ColourSource::ModeSlot => {}
            ColourSource::Preset(i) => {
                self.config.set_preset_slot_brightness(i, bri);
                self.config.set_preset_slot_contrast(i, contrast);
            }
            ColourSource::Custom(i) => {
                self.config.set_custom_slot_brightness(i, bri);
                self.config.set_custom_slot_contrast(i, contrast);
            }
        }
    }

    fn displayed_brightness(&self) -> u8 {
        self.config.brightness.min(100)
    }

    fn displayed_contrast(&self) -> u8 {
        self.live_contrast.min(100)
    }

    fn with_slider_scroll_guard<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.slider_scroll_guard = self.slider_scroll_guard.saturating_add(1);
        let out = f(self);
        self.slider_scroll_guard = self.slider_scroll_guard.saturating_sub(1);
        out
    }

    fn sync_brightness_slider(&mut self) {
        if self.bright_slider.is_null() {
            return;
        }
        let pos = self.config.brightness.min(100) as LPARAM;
        let slider = self.bright_slider;
        self.with_slider_scroll_guard(|_| unsafe {
            SendMessageW(slider, TBM_SETPOS, 1, pos);
            InvalidateRect(slider, null(), 1);
        });
    }

    fn slot_param_ease(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        1.0 - (1.0 - t) * (1.0 - t)
    }

    fn apply_slot_param_progress(&mut self, hwnd: HWND, t: f32) {
        let Some(anim) = self.slot_param_anim else {
            return;
        };
        let e = Self::slot_param_ease(t);
        let bri = (anim.from_bri as f32 + (anim.to_bri as f32 - anim.from_bri as f32) * e)
            .round()
            .clamp(0.0, 100.0) as u8;
        let contrast = (anim.from_contrast as f32
            + (anim.to_contrast as f32 - anim.from_contrast as f32) * e)
            .round()
            .clamp(0.0, 100.0) as u8;
        // Live slider values lerp; remembered slot targets stay at `to_*` until finish
        // (same pattern Brightness already used via root `config.brightness`).
        self.config.brightness = bri;
        self.live_contrast = contrast;
        // Mid contrast on the destination slot so LED punch follows the lerp.
        self.config.set_active_slot_contrast(anim.slot, contrast);
        if let Some(p) = self
            .config
            .mode_palettes
            .iter_mut()
            .find(|p| p.mode == self.config.mode)
        {
            let n = p.colors.len();
            if p.brightnesses.len() < n {
                p.brightnesses.resize(n, anim.to_bri);
            }
            if anim.slot < p.brightnesses.len() {
                p.brightnesses[anim.slot] = anim.to_bri;
            }
        }
        self.sync_brightness_slider();
        self.sync_contrast_slider();
        self.schedule_live_preview(hwnd);
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn tick_slot_param_anim(&mut self, hwnd: HWND) {
        let Some(start) = self.slot_param_anim.as_ref().map(|a| a.start) else {
            unsafe {
                KillTimer(hwnd, TIMER_SLOT_PARAM_ANIM);
            }
            return;
        };
        let t = (start.elapsed().as_secs_f32() / SLOT_PARAM_ANIM_SECS).clamp(0.0, 1.0);
        if t >= 1.0 {
            self.finish_slot_param_anim(hwnd, true);
            return;
        }
        self.apply_slot_param_progress(hwnd, t);
    }

    fn finish_slot_param_anim(&mut self, hwnd: HWND, apply_end: bool) {
        let Some(anim) = self.slot_param_anim.take() else {
            return;
        };
        unsafe {
            KillTimer(hwnd, TIMER_SLOT_PARAM_ANIM);
        }
        // Settle live + remembered contrast on the destination target (undo mid-lerp writes).
        self.config
            .set_active_slot_contrast(anim.slot, anim.to_contrast);
        self.live_contrast = anim.to_contrast;
        if let Some(p) = self
            .config
            .mode_palettes
            .iter_mut()
            .find(|p| p.mode == self.config.mode)
        {
            let n = p.colors.len();
            if p.brightnesses.len() < n {
                p.brightnesses.resize(n, anim.to_bri);
            }
            if anim.slot < p.brightnesses.len() {
                p.brightnesses[anim.slot] = anim.to_bri;
            }
        }
        if apply_end {
            self.config
                .set_active_slot_brightness(anim.slot, anim.to_bri);
            self.remember_source_bri_contrast(anim.to_bri, anim.to_contrast);
            self.sync_brightness_slider();
            self.sync_contrast_slider();
            self.schedule_live_preview(hwnd);
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }

    fn cancel_slot_param_anim(&mut self, hwnd: HWND) {
        // Keep currently displayed mid values as the new remembered values for this slot.
        let Some(anim) = self.slot_param_anim.take() else {
            return;
        };
        unsafe {
            KillTimer(hwnd, TIMER_SLOT_PARAM_ANIM);
        }
        let bri = self.config.brightness.min(100);
        let contrast = self.live_contrast.min(100);
        self.config.set_active_slot_contrast(anim.slot, contrast);
        self.config.set_active_slot_brightness(anim.slot, bri);
        self.live_contrast = contrast;
        self.remember_source_bri_contrast(bri, contrast);
    }

    fn displayed_mode_speed(&self) -> u16 {
        // Mid-anim writes the live speed onto the destination mode each tick.
        self.config.speed_for_mode(self.config.mode)
    }

    fn start_mode_speed_anim(
        &mut self,
        hwnd: HWND,
        from_speed: u16,
        to_speed: u16,
        slot: usize,
    ) {
        let from_speed = from_speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
        let to_speed = to_speed.clamp(MIN_MODE_SPEED, MAX_MODE_SPEED);
        let mode = self.config.mode;
        if from_speed == to_speed {
            self.config.set_active_slot_speed(slot, to_speed);
            self.sync_speed_sliders();
            return;
        }
        self.mode_speed_anim = Some(ModeSpeedAnim {
            start: Instant::now(),
            from_speed,
            to_speed,
            mode,
            slot,
        });
        self.apply_mode_speed_progress(hwnd, 0.0);
        unsafe {
            SetTimer(
                hwnd,
                TIMER_MODE_SPEED_ANIM,
                MODE_SPEED_ANIM_TICK_MS,
                None,
            );
        }
    }

    fn apply_mode_speed_progress(&mut self, hwnd: HWND, t: f32) {
        let Some(anim) = self.mode_speed_anim else {
            return;
        };
        let e = Self::slot_param_ease(t);
        let speed = (anim.from_speed as f32
            + (anim.to_speed as f32 - anim.from_speed as f32) * e)
            .round()
            .clamp(MIN_MODE_SPEED as f32, MAX_MODE_SPEED as f32) as u16;
        // Mid-lerp onto the destination slot so effects + pill memory follow the tween.
        if anim.mode == self.config.mode {
            self.config.set_active_slot_speed(anim.slot, speed);
        } else {
            self.config.set_mode_speed(anim.mode, speed);
        }
        self.sync_speed_sliders();
        if self.needs_effect_engine() {
            let _ = self.sync_effect_engine(hwnd);
        }
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn tick_mode_speed_anim(&mut self, hwnd: HWND) {
        let Some(start) = self.mode_speed_anim.as_ref().map(|a| a.start) else {
            unsafe {
                KillTimer(hwnd, TIMER_MODE_SPEED_ANIM);
            }
            return;
        };
        let t = (start.elapsed().as_secs_f32() / MODE_SPEED_ANIM_SECS).clamp(0.0, 1.0);
        if t >= 1.0 {
            self.finish_mode_speed_anim(hwnd, true);
            return;
        }
        self.apply_mode_speed_progress(hwnd, t);
    }

    fn finish_mode_speed_anim(&mut self, hwnd: HWND, apply_end: bool) {
        let Some(anim) = self.mode_speed_anim.take() else {
            return;
        };
        unsafe {
            KillTimer(hwnd, TIMER_MODE_SPEED_ANIM);
        }
        // Restore remembered destination speed (undo mid-lerp writes).
        if anim.mode == self.config.mode {
            self.config.set_active_slot_speed(anim.slot, anim.to_speed);
        } else {
            self.config.set_mode_speed(anim.mode, anim.to_speed);
        }
        if apply_end {
            self.sync_speed_sliders();
            if self.needs_effect_engine() {
                let _ = self.sync_effect_engine(hwnd);
            }
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }

    fn cancel_mode_speed_anim(&mut self, hwnd: HWND) {
        // Keep currently displayed mid speed as the new remembered value for this slot/mode.
        let Some(anim) = self.mode_speed_anim.take() else {
            return;
        };
        unsafe {
            KillTimer(hwnd, TIMER_MODE_SPEED_ANIM);
        }
        let speed = self.config.speed_for_mode(anim.mode);
        if anim.mode == self.config.mode {
            self.config.set_active_slot_speed(anim.slot, speed);
        } else {
            self.config.set_mode_speed(anim.mode, speed);
        }
    }

    fn sync_speed_sliders(&mut self) {
        let pos = AppConfig::speed_to_slider(self.config.speed_for_mode(self.config.mode)) as LPARAM;
        let enabled = if self.config.speed_control_enabled() {
            1
        } else {
            0
        };
        let light = self.light_speed_slider;
        let set = self.set_speed_slider;
        self.with_slider_scroll_guard(|_| unsafe {
            for h in [light, set] {
                if h.is_null() {
                    continue;
                }
                SendMessageW(h, TBM_SETPOS, 1, pos);
                EnableWindow(h, enabled);
                InvalidateRect(h, null(), 0);
            }
        });
    }

    fn sync_contrast_slider(&mut self) {
        if self.contrast_slider.is_null() {
            return;
        }
        let pos = self.live_contrast.min(100) as LPARAM;
        let slider = self.contrast_slider;
        self.with_slider_scroll_guard(|_| unsafe {
            SendMessageW(slider, TBM_SETPOS, 1, pos);
            // Force a full custom-draw so fill tracks GETPOS (SETPOS redraw can lag the thumb rect).
            InvalidateRect(slider, null(), 1);
        });
    }

    /// Jump to the Lighting tab so a mode colour is edited with the circular picker.
    fn edit_mode_colour_on_lighting(&mut self, hwnd: HWND, slot: usize) {
        let n = self.config.active_mode_colors().len().max(1);
        let slot = slot.min(n - 1);
        self.active_tab = ActiveTab::Lighting;
        self.sync_tab_visibility();
        self.layout_controls(hwnd);
        // Colour pills snap; otherwise just sync live bri/contrast to this slot.
        if slot != self.active_color_slot as usize {
            self.select_color_slot(hwnd, slot as u8);
        } else {
            self.config.adopt_slot_brightness(slot);
            self.live_contrast = self.config.active_slot_contrast(slot);
            self.hsv = self.editing_color().to_hsv();
            self.sync_color_inputs(null_mut());
            self.sync_brightness_slider();
            self.sync_contrast_slider();
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }

    /// Append a mode colour (copy of the current one), select it, and edit it on the wheel.
    fn add_mode_colour_on_lighting(&mut self, hwnd: HWND) {
        let pal = self.config.active_mode_colors();
        if pal.len() >= MAX_MODE_COLORS {
            return;
        }
        let seed = self.editing_color();
        if !self.config.add_mode_color(self.config.mode, seed) {
            return;
        }
        if self.config.active_mode_colors().len() >= 2 && !self.config.two_color_mode {
            self.config.set_two_color_mode(true);
            unsafe {
                SendMessageW(self.set_two_color_chk, BM_SETCHECK, 1, 0);
            }
        }
        self.config.power_on = true;
        self.sync_power_button();
        self.sync_speed_sliders();
        self.save_config_silent();
        let add_before = if self.mode_add_rect.right > self.mode_add_rect.left {
            Some(self.mode_add_rect)
        } else {
            None
        };
        let new_slot = self.config.active_mode_colors().len().saturating_sub(1);
        self.edit_mode_colour_on_lighting(hwnd, new_slot);
        let add_after = if self.mode_add_rect.right > self.mode_add_rect.left {
            Some(self.mode_add_rect)
        } else {
            None
        };
        let fade_add = match (add_before, add_after) {
            (Some(old), None) => Some((old, false)),
            (None, Some(new_r)) => Some((new_r, true)),
            _ => None,
        };
        self.start_pill_anim(hwnd, Some(new_slot), None, fade_add);
        self.send_apply(hwnd, false);
    }

    /// Remove one mode colour from the Lighting pills and select a neighbour on the wheel.
    fn remove_mode_colour_on_lighting(&mut self, hwnd: HWND, slot: usize) {
        let before = self.config.active_mode_colors().len();
        if before <= 1 {
            return;
        }
        let fade_out = self
            .mode_slot_rects
            .get(slot)
            .filter(|r| r.right > r.left)
            .and_then(|r| {
                let col = self.config.active_mode_colors().get(slot).copied()?;
                Some((*r, col, format!("Color {}", slot + 1)))
            });
        let add_before = if self.mode_add_rect.right > self.mode_add_rect.left {
            Some(self.mode_add_rect)
        } else {
            None
        };
        if !self.config.remove_mode_color_at(self.config.mode, slot) {
            return;
        }
        unsafe {
            SendMessageW(
                self.set_two_color_chk,
                BM_SETCHECK,
                if self.config.two_color_mode { 1 } else { 0 },
                0,
            );
        }
        let after = self.config.active_mode_colors().len().max(1);
        let next = if slot >= after { after - 1 } else { slot };
        self.cancel_slot_param_anim(hwnd);
        self.active_color_slot = next as u8;
        self.config.adopt_slot_brightness(next);
        self.live_contrast = self.config.active_slot_contrast(next);
        self.hsv = self.editing_color().to_hsv();
        self.sync_color_inputs(null_mut());
        self.sync_brightness_slider();
        self.sync_contrast_slider();
        self.sync_speed_sliders();
        self.layout_controls(hwnd);
        let add_after = if self.mode_add_rect.right > self.mode_add_rect.left {
            Some(self.mode_add_rect)
        } else {
            None
        };
        let fade_add = match (add_before, add_after) {
            (Some(old), None) => Some((old, false)),
            (None, Some(new_r)) => Some((new_r, true)),
            _ => None,
        };
        self.start_pill_anim(hwnd, None, fade_out, fade_add);
        self.save_config_silent();
        self.send_apply(hwnd, false);
    }

    fn start_pill_anim(
        &mut self,
        hwnd: HWND,
        fade_in: Option<usize>,
        fade_out: Option<(RECT, Rgb, String)>,
        fade_add: Option<(RECT, bool)>,
    ) {
        self.pill_anim_start = Some(Instant::now());
        self.pill_anim_fade_in = fade_in;
        self.pill_anim_fade_out = fade_out;
        self.pill_anim_add = fade_add;
        unsafe {
            SetTimer(hwnd, TIMER_PILL_ANIM, PILL_ANIM_TICK_MS, None);
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn tick_pill_anim(&mut self, hwnd: HWND) {
        let Some(start) = self.pill_anim_start else {
            unsafe {
                KillTimer(hwnd, TIMER_PILL_ANIM);
            }
            return;
        };
        if start.elapsed().as_secs_f32() >= PILL_ANIM_SECS {
            self.finish_pill_anim(hwnd);
        } else {
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }

    fn finish_pill_anim(&mut self, hwnd: HWND) {
        self.pill_anim_start = None;
        self.pill_anim_fade_in = None;
        self.pill_anim_fade_out = None;
        self.pill_anim_add = None;
        unsafe {
            KillTimer(hwnd, TIMER_PILL_ANIM);
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn pill_anim_opacity(&self) -> f32 {
        let Some(start) = self.pill_anim_start else {
            return 1.0;
        };
        let t = (start.elapsed().as_secs_f32() / PILL_ANIM_SECS).clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(2)
    }

    fn tray_tooltip_text(&self) -> String {
        if self.config.power_on {
            let c1 = self.config.active_slot_color(0);
            let pal = self.config.active_mode_colors();
            if pal.len() >= 2 {
                let list = pal
                    .iter()
                    .take(MAX_MODE_COLORS)
                    .map(|c| c.to_hex())
                    .collect::<Vec<_>>()
                    .join(" + ");
                format!(
                    "Minimal RGB — {} ({}% · {})",
                    list,
                    self.config.brightness,
                    self.config.mode.display_name()
                )
            } else {
                format!(
                    "Minimal RGB — {} ({}% · {})",
                    c1.to_hex(),
                    self.config.brightness,
                    self.config.mode.display_name()
                )
            }
        } else {
            "Minimal RGB — Off".to_string()
        }
    }

    fn has_layout_gpu(&self) -> bool {
        self.gpu.is_some() || self.use_mock
    }

    fn ensure_layout_defaults(&mut self) {
        self.config.layout.ensure_defaults(
            &self.controller_info.headers,
            self.has_layout_gpu(),
            &self.config.headers,
        );
        let valid_selected = !self.selected_layout_id.is_empty()
            && self
                .visible_layout_items()
                .iter()
                .any(|it| it.id == self.selected_layout_id);
        if !valid_selected {
            self.selected_layout_id = self
                .visible_layout_items()
                .first()
                .map(|it| it.id.clone())
                .unwrap_or_default();
        }
    }

    fn visible_layout_items(&self) -> Vec<&LayoutItem> {
        let include_gpu = self.has_layout_gpu();
        self.config
            .layout
            .items
            .iter()
            .filter(|it| {
                (include_gpu && it.id == GPU_LAYOUT_ID)
                    || self
                        .controller_info
                        .headers
                        .iter()
                        .any(|h| h.id == it.source_header_id())
            })
            .collect()
    }

    fn layout_item_source_header_id<'a>(&'a self, id: &'a str) -> &'a str {
        self.config
            .layout
            .item(id)
            .map(|it| it.source_header_id())
            .unwrap_or(id)
    }

    fn header_display_name(&self, header_id: &str) -> String {
        if let Some(custom) = self
            .config
            .headers
            .iter()
            .find(|c| c.id == header_id)
            .and_then(|c| c.custom_name.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return custom.to_string();
        }
        if let Some(h) = self
            .controller_info
            .headers
            .iter()
            .find(|h| h.id == header_id)
        {
            return h.name.clone();
        }
        header_id.to_string()
    }

    fn layout_item_display_name(&self, id: &str) -> String {
        if id == GPU_LAYOUT_ID {
            return "GPU".to_string();
        }
        if let Some(item) = self.config.layout.item(id) {
            if item.is_hub_fan() {
                let parent_id = item.source_header_id();
                let parent_name = self.header_display_name(parent_id);
                let hub_idx = self
                    .config
                    .layout
                    .items
                    .iter()
                    .filter(|it| it.is_hub_fan() && it.source_header_id() == parent_id)
                    .position(|it| it.id == id)
                    .map(|i| i + 1)
                    .unwrap_or(1);
                return format!("Hub {hub_idx} ({parent_name})");
            }
        }
        self.header_display_name(id)
    }

    fn layout_item_is_active(&self, id: &str) -> bool {
        if !self.config.power_on {
            return false;
        }
        let src = self.layout_item_source_header_id(id);
        if src == GPU_LAYOUT_ID {
            self.config.sync_gpu
        } else {
            self.config
                .headers
                .iter()
                .find(|c| c.id == src)
                .map(|c| c.enabled)
                .unwrap_or(true)
        }
    }

    fn layout_item_override_color(&self, id: &str) -> Option<Rgb> {
        let src = self.layout_item_source_header_id(id);
        if src == GPU_LAYOUT_ID {
            return None;
        }
        self.config
            .headers
            .iter()
            .find(|c| c.id == src)
            .and_then(|c| c.color_override)
    }

    /// How much larger the case is drawn than its reference size. Devices and the margins
    /// they keep from the case walls scale with it, so a layout looks the same at any size.
    fn canvas_scale(&self) -> f32 {
        let case_rc = pc_case_outer_rect(&self.pos_canvas_rect, self.dpi);
        let reference_h = self.s(CASE_REFERENCE_H).max(1) as f32;
        ((case_rc.bottom - case_rc.top) as f32 / reference_h).clamp(1.0, 2.4)
    }

    fn canvas_inner_bounds(&self) -> (i32, i32, i32, i32) {
        let case_rc = pc_case_outer_rect(&self.pos_canvas_rect, self.dpi);
        let k = self.canvas_scale();
        let mx = (self.s(26) as f32 * k).round() as i32;
        let my = (self.s(22) as f32 * k).round() as i32;
        let left = case_rc.left + mx;
        let right = (case_rc.right - mx).max(left + 1);
        let top = case_rc.top + my;
        let bottom = (case_rc.bottom - my).max(top + 1);
        (left, top, right, bottom)
    }

    fn layout_item_center(&self, item: &LayoutItem) -> (i32, i32) {
        let (left, top, right, bottom) = self.canvas_inner_bounds();
        let cx = left + ((right - left) as f32 * item.x.clamp(0.0, 1.0)).round() as i32;
        let cy = top + ((bottom - top) as f32 * item.y.clamp(0.0, 1.0)).round() as i32;
        (cx, cy)
    }

    fn layout_item_rect(&self, item: &LayoutItem) -> RECT {
        let (cx, cy) = self.layout_item_center(item);
        let vertical = item.is_vertical();
        let fans = item.effective_fan_count() as i32;
        let (bw, bh) = match item.kind {
            LayoutItemKind::Fan => {
                if fans <= 1 {
                    (46, 40)
                } else if vertical {
                    (42, (fans * 22 + 16).min(156))
                } else {
                    ((fans * 24 + 12).min(184), 38)
                }
            }
            LayoutItemKind::Aio => {
                if fans <= 1 {
                    (50, 44)
                } else if vertical {
                    (44, (fans * 22 + 18).min(160))
                } else {
                    ((fans * 24 + 14).min(188), 42)
                }
            }
            LayoutItemKind::Strip => {
                if vertical {
                    (30, 68)
                } else {
                    (82, 24)
                }
            }
            LayoutItemKind::Ram => {
                if vertical {
                    (36, 58)
                } else {
                    (66, 26)
                }
            }
            LayoutItemKind::Gpu => {
                if vertical {
                    (38, 76)
                } else {
                    (96, 30)
                }
            }
        };
        let sx = quantize_scale(item.scale_x);
        let sy = quantize_scale(item.scale_y);
        let sw = ((bw as f32) * sx).round().clamp(28.0, 236.0) as i32;
        let sh = ((bh as f32) * sy).round().clamp(22.0, 184.0) as i32;
        let k = self.canvas_scale();
        let hw = (self.s(sw) as f32 * k).round() as i32 / 2;
        let hh = (self.s(sh) as f32 * k).round() as i32 / 2;
        RECT {
            left: cx - hw,
            top: cy - hh,
            right: cx + hw,
            bottom: cy + hh,
        }
    }

    fn layout_resize_corner_handle_rect(&self, rc: &RECT) -> RECT {
        let pad_in = self.s(10);
        let pad_out = self.s(space::XS);
        RECT {
            left: rc.right - pad_in,
            top: rc.bottom - pad_in,
            right: rc.right + pad_out,
            bottom: rc.bottom + pad_out,
        }
    }

    fn layout_resize_width_handle_rect(&self, rc: &RECT) -> RECT {
        let cy = (rc.top + rc.bottom) / 2;
        let half_h = ((rc.bottom - rc.top) / 4).clamp(self.s(5), self.s(14));
        RECT {
            left: rc.right - self.s(7),
            top: cy - half_h,
            right: rc.right + self.s(5),
            bottom: cy + half_h,
        }
    }

    fn layout_resize_height_handle_rect(&self, rc: &RECT) -> RECT {
        let cx = (rc.left + rc.right) / 2;
        let half_w = ((rc.right - rc.left) / 4).clamp(self.s(6), self.s(18));
        RECT {
            left: cx - half_w,
            top: rc.bottom - self.s(7),
            right: cx + half_w,
            bottom: rc.bottom + self.s(5),
        }
    }

    fn canvas_point_to_norm(&self, x: i32, y: i32) -> (f32, f32) {
        let (left, top, right, bottom) = self.canvas_inner_bounds();
        let w = (right - left).max(1) as f32;
        let h = (bottom - top).max(1) as f32;
        let nx = ((x - left) as f32 / w).clamp(0.0, 1.0);
        let ny = ((y - top) as f32 / h).clamp(0.0, 1.0);
        (nx, ny)
    }

    fn sync_position_inspector(&self) {
        unsafe {
            if !self.pos_sweep_combo.is_null() {
                if let Some(idx) = SweepDirection::ALL
                    .iter()
                    .position(|&d| d == self.config.layout.sweep_direction)
                {
                    SendMessageW(self.pos_sweep_combo, CB_SETCURSEL, idx, 0);
                }
            }
            if let Some(item) = self.config.layout.item(&self.selected_layout_id) {
                if !self.pos_kind_combo.is_null() {
                    if let Some(idx) = LayoutItemKind::ALL.iter().position(|&k| k == item.kind) {
                        SendMessageW(self.pos_kind_combo, CB_SETCURSEL, idx, 0);
                    }
                }
                if !self.pos_rotate_btn.is_null() {
                    let lbl = to_wide(&format!("Rot {}°", item.rotation_deg));
                    SetWindowTextW(self.pos_rotate_btn, lbl.as_ptr());
                }
                if !self.pos_flip_btn.is_null() {
                    let lbl = to_wide(if item.reversed { "Flipped" } else { "Flip" });
                    SetWindowTextW(self.pos_flip_btn, lbl.as_ptr());
                }
                if !self.pos_fans_combo.is_null() {
                    let supports_fans = item.kind.supports_fan_count();
                    let fan_idx = item
                        .effective_fan_count()
                        .saturating_sub(MIN_LAYOUT_FAN_COUNT) as usize;
                    SendMessageW(self.pos_fans_combo, CB_SETCURSEL, fan_idx, 0);
                    EnableWindow(self.pos_fans_combo, if supports_fans { 1 } else { 0 });
                    let show = self.open_anim_start.is_none()
                        && self.active_tab == ActiveTab::Position
                        && supports_fans;
                    ShowWindow(self.pos_fans_combo, if show { SW_SHOW } else { SW_HIDE });
                }
                let is_hub = item.is_hub_fan();
                let on_pos = self.open_anim_start.is_none() && self.active_tab == ActiveTab::Position;
                let show_hub = on_pos && is_hub;
                let show_remove =
                    on_pos && self.config.layout.can_remove_one_fan(&self.selected_layout_id);
                if !self.pos_hub_hdr_combo.is_null() {
                    SendMessageW(self.pos_hub_hdr_combo, CB_RESETCONTENT, 0, 0);
                    let mut sel_idx: usize = 0;
                    for (idx, h) in self.controller_info.headers.iter().enumerate() {
                        let lbl = self.header_display_name(&h.id);
                        let w = to_wide(&lbl);
                        SendMessageW(
                            self.pos_hub_hdr_combo,
                            CB_ADDSTRING,
                            0,
                            w.as_ptr() as LPARAM,
                        );
                        if h.id == item.source_header_id() {
                            sel_idx = idx;
                        }
                    }
                    if !self.controller_info.headers.is_empty() {
                        SendMessageW(self.pos_hub_hdr_combo, CB_SETCURSEL, sel_idx, 0);
                    }
                    ShowWindow(
                        self.pos_hub_hdr_combo,
                        if show_hub { SW_SHOW } else { SW_HIDE },
                    );
                }
                if !self.pos_remove_fan_btn.is_null() {
                    ShowWindow(
                        self.pos_remove_fan_btn,
                        if show_remove { SW_SHOW } else { SW_HIDE },
                    );
                }
                // Hub rows: Header on row 3. Non-hub: Width/Height on row 3.
                // Remove Fan lives on row 2 (between Kind and Rot) so it never clips W/H.
                let show_resize = on_pos && !is_hub;
                for h in [
                    self.pos_w_dec_btn,
                    self.pos_w_inc_btn,
                    self.pos_h_dec_btn,
                    self.pos_h_inc_btn,
                ] {
                    if !h.is_null() {
                        ShowWindow(h, if show_resize { SW_SHOW } else { SW_HIDE });
                    }
                }
            }
        }
    }

    fn commit_layout_change(&mut self, hwnd: HWND, save_now: bool) {
        if save_now {
            self.save_config_silent();
        }
        unsafe {
            InvalidateRect(hwnd, &self.pos_canvas_rect, 0);
            InvalidateRect(hwnd, &self.pos_toolbar_rect, 0);
            InvalidateRect(hwnd, &self.pos_help_rect, 0);
        }
        if self.needs_effect_engine() {
            let _ = self.sync_effect_engine(hwnd);
        }
    }

    fn build_effect_snapshot(&self, hwnd: HWND, generation: u64) -> EffectSnapshot {
        let gpu_zone_count = if self.config.sync_gpu {
            self.gpu
                .as_ref()
                .map(|g| g.zone_count.max(1) as usize)
                .unwrap_or(if self.use_mock { 6 } else { 0 })
        } else {
            0
        };
        EffectSnapshot {
            hwnd_raw: hwnd as usize,
            mode: self.config.mode,
            palette: {
                let colors = self.config.active_mode_colors();
                let contrasts = self.config.contrasts_for_mode(self.config.mode);
                colors
                    .into_iter()
                    .enumerate()
                    .map(|(i, c)| c.apply_contrast(contrasts.get(i).copied().unwrap_or(0)))
                    .collect()
            },
            brightness: self.config.brightness,
            leds_per_fan: self.config.leds_per_fan,
            music_gain: self.config.music_gain,
            speed: self.config.speed_for_mode(self.config.mode),
            headers: self.config.headers.clone(),
            controller_headers: self.controller_info.headers.clone(),
            layout: self.config.layout.clone(),
            gpu_zone_count,
            controller: self.controller.clone(),
            gpu: self.gpu.clone(),
            sync_gpu: self.config.sync_gpu,
            use_mock: self.use_mock,
            generation,
        }
    }

    fn needs_effect_engine(&self) -> bool {
        self.config.power_on
            && mode_uses_software_engine(self.config.mode, self.config.active_mode_colors().len())
    }

    fn bump_apply_gen(&self) -> u64 {
        self.apply_gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn sync_effect_engine(&mut self, hwnd: HWND) -> u64 {
        let gen = self.bump_apply_gen();
        let should_run = self.needs_effect_engine();
        if should_run {
            let snap = self.build_effect_snapshot(hwnd, gen);
            let is_music = snap.mode == HardwareMode::MusicSync;
            let mode_name = snap.mode.display_name();
            let color_count = snap.palette.len();
            if let Some(ref engine) = self.effect_engine {
                engine.update_snapshot(snap);
            } else if let Some(ref tx) = self.worker_tx {
                let engine = EffectEngine::start(
                    snap,
                    tx.clone(),
                    Arc::clone(&self.audio_level_pct),
                    Arc::clone(&self.ui_hidden),
                );
                self.effect_engine = Some(engine);
            }
            self.status_is_error = false;
            self.status_line = if is_music {
                format!("Music Sync active · {color_count} custom color(s)")
            } else {
                format!("{mode_name} active · {color_count} custom color(s)")
            };
            unsafe {
                if is_music {
                    SetTimer(hwnd, TIMER_AUDIO_METER, AUDIO_METER_MS, None);
                } else {
                    KillTimer(hwnd, TIMER_AUDIO_METER);
                }
            }
        } else {
            if let Some(engine) = self.effect_engine.take() {
                engine.stop();
            }
            unsafe {
                KillTimer(hwnd, TIMER_AUDIO_METER);
            }
        }
        gen
    }

    fn stop_effect_engine(&mut self, hwnd: HWND) {
        let _ = self.bump_apply_gen();
        if let Some(engine) = self.effect_engine.take() {
            engine.stop();
        }
        unsafe {
            KillTimer(hwnd, TIMER_AUDIO_METER);
        }
    }

    /// Pause UI work while the window sits in the tray: no timers/repaint caches, effect
    /// thread sees `ui_hidden` and ticks slower. Wake/tray open still restores normally.
    fn enter_tray_idle(&mut self, hwnd: HWND) {
        self.ui_hidden.store(true, Ordering::Release);
        self.finish_slot_param_anim(hwnd, true);
        self.finish_mode_speed_anim(hwnd, true);
        unsafe {
            KillTimer(hwnd, TIMER_DEBOUNCE_PREVIEW);
            KillTimer(hwnd, TIMER_AUDIO_METER);
            KillTimer(hwnd, TIMER_OPEN_ANIM);
            KillTimer(hwnd, TIMER_PILL_ANIM);
            KillTimer(hwnd, TIMER_SLOT_PARAM_ANIM);
            KillTimer(hwnd, TIMER_MODE_SPEED_ANIM);
        }
        self.open_anim_start = None;
        self.pill_anim_start = None;
        self.pill_anim_fade_in = None;
        self.pill_anim_fade_out = None;
        self.pill_anim_add = None;
        aa::release_caches();
        self.bitmaps.release();
        unsafe {
            if !self.bg_wave_bmp.is_null() {
                DeleteObject(self.bg_wave_bmp as _);
                self.bg_wave_bmp = null_mut();
            }
        }
        self.bg_wave_size = (0, 0);
    }

    fn leave_tray_idle(&mut self, hwnd: HWND) {
        self.ui_hidden.store(false, Ordering::Release);
        // Music Sync meter only matters while the Lighting UI can show it.
        if self.needs_effect_engine() && self.config.mode == HardwareMode::MusicSync {
            unsafe {
                SetTimer(hwnd, TIMER_AUDIO_METER, AUDIO_METER_MS, None);
            }
        }
    }

    fn schedule_live_preview(&mut self, hwnd: HWND) {
        if self.needs_effect_engine() {
            let _ = self.sync_effect_engine(hwnd);
            return;
        }
        unsafe {
            SetTimer(hwnd, TIMER_DEBOUNCE_PREVIEW, DEBOUNCE_MS, None);
        }
    }

    fn send_apply(&mut self, hwnd: HWND, save_to_flash: bool) {
        unsafe {
            KillTimer(hwnd, TIMER_DEBOUNCE_PREVIEW);
        }
        let gen = self.sync_effect_engine(hwnd);
        if self.needs_effect_engine() && !save_to_flash {
            self.update_tray_tooltip(hwnd);
            return;
        }
        if self.needs_effect_engine() && save_to_flash {
            // Software-driven custom-palette modes persist cleanly to config.toml and continue
            // animating smoothly without overwriting the MCU with a factory rainbow.
            self.save_config_silent();
            self.status_is_error = false;
            self.status_line = format!(
                "{} saved · {} custom color(s)",
                self.config.mode.display_name(),
                self.config.active_mode_colors().len()
            );
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
            self.update_tray_tooltip(hwnd);
            return;
        }
        if let Some(ref tx) = self.worker_tx {
            let req = self.config.to_apply_request(save_to_flash);
            let _ = tx.send(WorkerJob {
                hwnd_raw: hwnd as usize,
                controller: self.controller.clone(),
                gpu: self.gpu.clone(),
                sync_gpu: self.config.sync_gpu,
                request: req,
                use_mock: self.use_mock,
                silent_status: false,
                generation: gen,
                is_animation_frame: false,
                done: None,
            });
        }
        self.update_tray_tooltip(hwnd);
    }

    /// Stop software effects and push a durable lights-off to motherboard + GPU (when synced).
    /// Blocks until the apply worker finishes or times out — used on shutdown/logoff/sleep so the
    /// write lands before the process dies or the USB/I2C bus sleeps.
    /// Does **not** rewrite `config.toml` (power stays as the user left it for resume/startup).
    fn apply_lights_off_for_power_event(&mut self, hwnd: HWND) -> bool {
        self.stop_effect_engine(hwnd);
        let Some(ref tx) = self.worker_tx else {
            return false;
        };
        let gen = self.bump_apply_gen();
        let mut req = self.config.to_apply_request(true);
        req.power_on = false;
        // Keep mode/colour in the request for drivers that ignore power_on; force a clean off.
        if req.mode == HardwareMode::Off {
            req.mode = HardwareMode::Static;
        }
        req.fan_led_colors.clear();
        req.header_led_colors.clear();
        req.zone_colors.clear();
        req.gpu_zone_colors.clear();
        req.smooth_rgb_scaling = false;
        req.gpu_steady_brightness = None;
        req.save_to_flash = true;

        let (done_tx, done_rx) = mpsc::sync_channel(1);
        let _ = tx.send(WorkerJob {
            hwnd_raw: hwnd as usize,
            controller: self.controller.clone(),
            gpu: self.gpu.clone(),
            sync_gpu: self.config.sync_gpu,
            request: req,
            use_mock: self.use_mock,
            silent_status: true,
            generation: gen,
            is_animation_frame: false,
            done: Some(done_tx),
        });
        match done_rx.recv_timeout(Duration::from_secs(4)) {
            Ok(ok) => {
                self.lights_held_off_for_suspend = true;
                ok
            }
            Err(_) => {
                self.lights_held_off_for_suspend = true;
                false
            }
        }
    }

    /// After wake: re-apply saved lighting the same way a `--minimized` cold start does.
    /// Hidden/tray only — never activates or shows the main window over a game.
    fn restore_lights_after_resume(&mut self, hwnd: HWND) {
        if !self.lights_held_off_for_suspend {
            return;
        }
        self.lights_held_off_for_suspend = false;
        // Reload from disk in case CLI/other tools changed config while suspended.
        let mut reloaded = AppConfig::load_or_default(&AppConfig::default_path());
        reloaded.apply_at_startup = self.config.apply_at_startup;
        self.config = reloaded;
        self.send_apply(hwnd, false);
    }

    fn save_config_silent(&self) {
        let _ = self.config.save(&AppConfig::default_path());
    }

    fn sync_color_inputs(&mut self, skip_ctrl: HWND) {
        self.updating_color_inputs = true;
        let col = self.editing_color();
        unsafe {
            if !self.hex_edit.is_null() && self.hex_edit != skip_ctrl {
                let w = to_wide(&col.to_hex());
                SetWindowTextW(self.hex_edit, w.as_ptr());
            }
            if !self.r_edit.is_null() && self.r_edit != skip_ctrl {
                let w = to_wide(&col.r.to_string());
                SetWindowTextW(self.r_edit, w.as_ptr());
            }
            if !self.g_edit.is_null() && self.g_edit != skip_ctrl {
                let w = to_wide(&col.g.to_string());
                SetWindowTextW(self.g_edit, w.as_ptr());
            }
            if !self.b_edit.is_null() && self.b_edit != skip_ctrl {
                let w = to_wide(&col.b.to_string());
                SetWindowTextW(self.b_edit, w.as_ptr());
            }
        }
        self.updating_color_inputs = false;
    }

    fn sync_power_button(&self) {
        if self.power_btn.is_null() {
            return;
        }
        // Action wording matches the tray menu so demos read as a clear verb, not a status.
        let label = if self.config.power_on {
            "Turn Lights Off"
        } else {
            "Turn Lights On"
        };
        let w = to_wide(label);
        unsafe {
            SetWindowTextW(self.power_btn, w.as_ptr());
        }
    }

    fn sync_tab_visibility(&self) {
        let splash = self.open_anim_start.is_some();
        let show_light = if !splash && self.active_tab == ActiveTab::Lighting {
            SW_SHOW
        } else {
            SW_HIDE
        };
        let show_hdr = if !splash && self.active_tab == ActiveTab::Position {
            SW_SHOW
        } else {
            SW_HIDE
        };
        let show_set = if !splash && self.active_tab == ActiveTab::Settings {
            SW_SHOW
        } else {
            SW_HIDE
        };

        unsafe {
            for h in [
                self.hex_edit,
                self.r_edit,
                self.g_edit,
                self.b_edit,
                self.save_custom_btn,
                self.bright_slider,
                self.contrast_slider,
                self.power_btn,
            ] {
                if !h.is_null() {
                    ShowWindow(h, show_light);
                }
            }
            // Apply & Save + Quit share the footer on every tab (Quit stays secondary/dark).
            let show_footer = if splash { SW_HIDE } else { SW_SHOW };
            if !self.apply_save_btn.is_null() {
                ShowWindow(self.apply_save_btn, show_footer);
            }
            if !self.set_quit_btn.is_null() {
                ShowWindow(self.set_quit_btn, show_footer);
            }
            // Amp ↔ Speed swap must never flash the stock trackbar (white channel line).
            let lighting_tab = !splash && self.active_tab == ActiveTab::Lighting;
            let want_amp = lighting_tab && self.config.mode == HardwareMode::MusicSync;
            let want_speed = lighting_tab && self.config.mode != HardwareMode::MusicSync;
            swap_rate_sliders(
                self.light_music_gain_slider,
                self.light_speed_slider,
                want_amp,
                want_speed,
                self.config.speed_control_enabled(),
            );

            for h in [
                self.pos_sweep_combo,
                self.pos_add_fan_btn,
                self.pos_reset_layout_btn,
                self.pos_kind_combo,
                self.pos_rotate_btn,
                self.pos_flip_btn,
                self.hdr_reset_btn,
                self.hdr_reset_names_btn,
            ] {
                if !h.is_null() {
                    ShowWindow(h, show_hdr);
                }
            }
            let sel_item = self.config.layout.item(&self.selected_layout_id);
            let is_hub = sel_item.map(|it| it.is_hub_fan()).unwrap_or(false);
            if !self.pos_fans_combo.is_null() {
                let supports_fans = sel_item
                    .map(|it| it.kind.supports_fan_count())
                    .unwrap_or(false);
                let show_fans = if !splash && self.active_tab == ActiveTab::Position && supports_fans
                {
                    SW_SHOW
                } else {
                    SW_HIDE
                };
                ShowWindow(self.pos_fans_combo, show_fans);
            }
            // Hub fans trade Width/Height for the Header combo; Remove Fan is on row 2.
            let show_resize = if !splash && self.active_tab == ActiveTab::Position && !is_hub {
                SW_SHOW
            } else {
                SW_HIDE
            };
            for h in [
                self.pos_w_dec_btn,
                self.pos_w_inc_btn,
                self.pos_h_dec_btn,
                self.pos_h_inc_btn,
            ] {
                if !h.is_null() {
                    ShowWindow(h, show_resize);
                }
            }
            let show_hub = if !splash && self.active_tab == ActiveTab::Position && is_hub {
                SW_SHOW
            } else {
                SW_HIDE
            };
            if !self.pos_hub_hdr_combo.is_null() {
                ShowWindow(self.pos_hub_hdr_combo, show_hub);
            }
            let show_remove = if !splash
                && self.active_tab == ActiveTab::Position
                && self.config.layout.can_remove_one_fan(&self.selected_layout_id)
            {
                SW_SHOW
            } else {
                SW_HIDE
            };
            if !self.pos_remove_fan_btn.is_null() {
                ShowWindow(self.pos_remove_fan_btn, show_remove);
            }
            for row in &self.header_rows {
                ShowWindow(row.check_hwnd, show_hdr);
                ShowWindow(row.name_edit_hwnd, show_hdr);
                if !row.led_edit_hwnd.is_null() {
                    ShowWindow(row.led_edit_hwnd, show_hdr);
                }
                if !row.order_combo_hwnd.is_null() {
                    ShowWindow(row.order_combo_hwnd, show_hdr);
                }
            }

            for h in [
                self.mode_combo,
                self.set_two_color_chk,
                self.set_fan_leds_edit,
                self.set_mode_add_btn,
                self.set_mode_reset_btn,
                self.theme_combo,
                self.set_bg_chk,
                self.set_startup_chk,
                self.set_gpu_chk,
                self.set_rescan_btn,
                self.set_install_btn,
            ] {
                if !h.is_null() {
                    ShowWindow(h, show_set);
                }
            }
            let settings_tab = !splash && self.active_tab == ActiveTab::Settings;
            let want_amp = settings_tab && self.config.mode == HardwareMode::MusicSync;
            let want_speed = settings_tab && self.config.mode != HardwareMode::MusicSync;
            swap_rate_sliders(
                self.set_music_gain_slider,
                self.set_speed_slider,
                want_amp,
                want_speed,
                self.config.speed_control_enabled(),
            );
        }
    }

    fn layout_controls(&mut self, hwnd: HWND) {
        let page_pad = self.s(BASE_PAD);
        let page_w = self.s(BASE_WIDTH) - page_pad * 2;
        let page_r = page_pad + page_w;

        // Every tab shares one two-column grid: a wide left column and a fixed right column.
        let col_gap = self.s(space::LG);
        let right_w = self.s(RIGHT_COL_W);
        let left_w = page_w - col_gap - right_w;
        let left_x = page_pad;
        let left_r = left_x + left_w;
        let right_x = left_r + col_gap;

        // Tabs are plain words on the header row, right-aligned opposite the brand block.
        let tab_pad_x = self.s(space::SM);
        let tab_gap = self.s(space::XS);
        let tab_top = self.s(16);
        let tab_h = self.s(36);
        let mut tab_right = page_r + tab_pad_x;
        for i in (0..3).rev() {
            let word_w = unsafe { measure_text_width(self.font_bold, TAB_LABELS[i]) };
            let tab_w = word_w + tab_pad_x * 2;
            self.tab_rects[i] = RECT {
                left: tab_right - tab_w,
                top: tab_top,
                right: tab_right,
                bottom: tab_top + tab_h,
            };
            tab_right -= tab_w + tab_gap;
        }

        let mut content_y = self.s(HEADER_H);
        if self.conflicts.has_any() {
            self.conflict_rect = RECT {
                left: page_pad,
                top: content_y,
                right: page_r,
                bottom: content_y + self.s(26),
            };
            content_y += self.s(space::LG + space::LG);
        } else {
            self.conflict_rect = zero_rect();
        }

        // Shared footer row; tab content runs from `content_y` down to `content_bottom`.
        // Footer sits above a modest bottom pad so Quit / Apply aren't flush with the edge.
        let apply_w = self.s(160);
        let apply_h = self.s(40);
        let footer_bottom_pad = self.s(FOOTER_BOTTOM_PAD);
        let bottom_y = self.s(BASE_HEIGHT) - footer_bottom_pad - apply_h;
        // Same 16px band above the footer buttons as below them (FOOTER_BOTTOM_PAD).
        let content_bottom = bottom_y - footer_bottom_pad;

        // ==================== TAB 1: LIGHTING ====================
        // Left column: the picker. Right column: color controls, then the device readout.
        let mut y = content_y;

        // Colour pills for every mode colour, plus a "+" to add another (hidden at the 5-colour
        // cap). Always shown so adding a second colour is available from Lighting itself.
        let mode_pal = self.config.active_mode_colors();
        let slot_count = mode_pal.len().clamp(0, MAX_MODE_COLORS);
        let show_add = slot_count < MAX_MODE_COLORS;
        let pill_h = self.s(30);
        let pill_gap = self.s(10);
        let add_w = self.s(36);
        let colour_budget = if show_add {
            (left_w - add_w - pill_gap).max(self.s(72))
        } else {
            left_w
        };
        let pill_w = if slot_count > 0 {
            ((colour_budget - pill_gap * (slot_count as i32 - 1).max(0)) / slot_count as i32)
                .max(self.s(92))
        } else {
            self.s(92)
        };
        let close_w = self.s(22);
        let show_close = slot_count >= 2;
        for i in 0..MAX_MODE_COLORS {
            if i < slot_count {
                let left = left_x + i as i32 * (pill_w + pill_gap);
                self.mode_slot_rects[i] = RECT {
                    left,
                    top: y,
                    right: left + pill_w,
                    bottom: y + pill_h,
                };
                if show_close {
                    self.mode_slot_close_rects[i] = RECT {
                        left: left + pill_w - close_w,
                        top: y,
                        right: left + pill_w,
                        bottom: y + pill_h,
                    };
                } else {
                    self.mode_slot_close_rects[i] = zero_rect();
                }
            } else {
                self.mode_slot_rects[i] = zero_rect();
                self.mode_slot_close_rects[i] = zero_rect();
            }
        }
        if show_add {
            let left = left_x + slot_count as i32 * (pill_w + pill_gap);
            // When there are no colour pills yet, the add pill still sits at the left edge.
            let left = if slot_count == 0 { left_x } else { left };
            self.mode_add_rect = RECT {
                left,
                top: y,
                right: left + add_w,
                bottom: y + pill_h,
            };
        } else {
            self.mode_add_rect = zero_rect();
        }
        y += pill_h + self.s(10);

        let is_music_mode = self.config.mode == HardwareMode::MusicSync;
        // Circular hue/saturation wheel with Lighting mode pills underneath (same modes as
        // the Settings dropdown). More than five modes → two rows; chip width matches the
        // fuller row so a 4+3 leftover row stays even and centred.
        let mode_n = self
            .controller_info
            .supported_modes
            .len()
            .min(self.mode_row_rects.len())
            .max(1);
        let mode_rows = if mode_n > 5 { 2 } else { 1 };
        let mode_row_h = self.s(28);
        let mode_row_gap = self.s(12);
        let chip_gap = self.s(6);
        let mode_block_h =
            mode_row_h * mode_rows as i32 + chip_gap * (mode_rows as i32 - 1).max(0);
        let avail_h = (content_bottom - mode_block_h - mode_row_gap - y).max(self.s(120));
        let side = avail_h.min(left_w).max(self.s(120));
        let wheel_x = left_x + (left_w - side) / 2;
        self.wheel_rect = RECT {
            left: wheel_x,
            top: y,
            right: wheel_x + side,
            bottom: y + side,
        };
        y += side + mode_row_gap;

        for r in self.mode_row_rects.iter_mut() {
            *r = zero_rect();
        }
        let per_row = (mode_n + mode_rows - 1) / mode_rows;
        let chip_w = ((side - chip_gap * (per_row as i32 - 1).max(0)) / per_row as i32).max(self.s(48));
        for i in 0..mode_n {
            let row = i / per_row;
            let col = i % per_row;
            let cols_this_row = if row + 1 == mode_rows {
                mode_n - row * per_row
            } else {
                per_row
            };
            let row_w = cols_this_row as i32 * chip_w + chip_gap * (cols_this_row as i32 - 1).max(0);
            let row_x = wheel_x + (side - row_w) / 2;
            let left = row_x + col as i32 * (chip_w + chip_gap);
            let top = y + row as i32 * (mode_row_h + chip_gap);
            self.mode_row_rects[i] = RECT {
                left,
                top,
                right: left + chip_w,
                bottom: top + mode_row_h,
            };
        }

        // Controls card. Its content is inset like a Settings card.
        let panel_inset = self.s(space::LG);
        let panel_pad_y = self.s(16);
        let pad = right_x + panel_inset;
        let inner_w = right_w - panel_inset * 2;
        let light_panel_top = content_y;
        let mut y = light_panel_top + panel_pad_y;

        // Color Inspector Row: [Preview Swatch] [#HEX]  R [___] G [___] B [___]
        let row_h = self.s(FIELD_H);
        let field_inset = self.s(FIELD_TEXT_INSET);
        let cell_h = self.text_cell_h;
        let preview_w = self.s(42);
        self.preview_swatch_rect = RECT {
            left: pad,
            top: y,
            right: pad + preview_w,
            bottom: y + row_h,
        };
        let hex_x = pad + preview_w + self.s(12);
        let hex_w = self.s(98);

        let rgb_lbl_w = self.s(18);
        let rgb_box_w = self.s(62);
        let rgb_gap = self.s(12);
        let total_rgb_w = 3 * (rgb_lbl_w + rgb_box_w) + 2 * rgb_gap;
        let rgb_start_x = pad + inner_w - total_rgb_w;

        let r_x = rgb_start_x + rgb_lbl_w;
        let g_x = r_x + rgb_box_w + rgb_gap + rgb_lbl_w;
        let b_x = g_x + rgb_box_w + rgb_gap + rgb_lbl_w;

        let field_at = |x: i32, w: i32| RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + row_h,
        };
        self.hex_field_rect = field_at(hex_x, hex_w);
        self.rgb_field_rects = [
            field_at(r_x, rgb_box_w),
            field_at(g_x, rgb_box_w),
            field_at(b_x, rgb_box_w),
        ];
        unsafe {
            place_field_edit(self.hex_edit, &self.hex_field_rect, field_inset, cell_h);
            place_field_edit(self.r_edit, &self.rgb_field_rects[0], field_inset, cell_h);
            place_field_edit(self.g_edit, &self.rgb_field_rects[1], field_inset, cell_h);
            place_field_edit(self.b_edit, &self.rgb_field_rects[2], field_inset, cell_h);
        }
        y += row_h + self.s(16);

        // Preset & Custom color rows
        let sw_lbl_w = self.s(72);
        let save_btn_w = self.s(68);
        let sw_area_x = pad + sw_lbl_w;
        let sw_area_w = inner_w - sw_lbl_w - save_btn_w - self.s(12);
        let preset_n = PRESET_SWATCH_COUNT as i32;
        let sw_step = sw_area_w / preset_n;
        let sw_size = self.s(28).min(sw_step - self.s(4)).max(self.s(18));

        for i in 0..PRESET_SWATCH_COUNT {
            let left = sw_area_x + i as i32 * sw_step + (sw_step - sw_size) / 2;
            self.preset_rects[i] = RECT {
                left,
                top: y,
                right: left + sw_size,
                bottom: y + sw_size,
            };
        }
        y += sw_size + self.s(12);

        for i in 0..CUSTOM_COLOR_SLOTS {
            let left = sw_area_x + i as i32 * sw_step + (sw_step - sw_size) / 2;
            self.custom_rects[i] = RECT {
                left,
                top: y,
                right: left + sw_size,
                bottom: y + sw_size,
            };
        }
        unsafe {
            MoveWindow(
                self.save_custom_btn,
                pad + inner_w - save_btn_w,
                y,
                save_btn_w,
                sw_size,
                1,
            );
        }
        y += sw_size + self.s(18);

        // Brightness row
        let lbl_w = self.s(92);
        let pct_w = self.s(54);
        self.brightness_row_rect = RECT {
            left: pad,
            top: y,
            right: pad + inner_w,
            bottom: y + self.s(28),
        };
        unsafe {
            MoveWindow(
                self.bright_slider,
                pad + lbl_w,
                y,
                inner_w - lbl_w - pct_w,
                self.s(28),
                1,
            );
        }
        y += self.s(36);

        // Contrast row — punch colours without changing Brightness.
        self.contrast_row_rect = RECT {
            left: pad,
            top: y,
            right: pad + inner_w,
            bottom: y + self.s(28),
        };
        unsafe {
            MoveWindow(
                self.contrast_slider,
                pad + lbl_w,
                y,
                inner_w - lbl_w - pct_w,
                self.s(28),
                1,
            );
        }
        y += self.s(36);

        // Amp (Music Sync) or Speed (every other mode) — same row, same slider geometry.
        self.music_gain_row_rect = RECT {
            left: pad,
            top: y,
            right: pad + inner_w,
            bottom: y + self.s(28),
        };
        unsafe {
            let slider = if is_music_mode {
                self.light_music_gain_slider
            } else {
                self.light_speed_slider
            };
            if !slider.is_null() {
                // bRepaint=0 — a stock paint here is the white flash Duane saw on Amp↔Speed.
                MoveWindow(
                    slider,
                    pad + lbl_w,
                    y,
                    inner_w - lbl_w - pct_w,
                    self.s(28),
                    0,
                );
            }
        }
        y += self.s(36);

        // Active Mode readout pill (click to open Settings) + Lights On/Off button
        let power_w = self.s(136);
        self.mode_pill_rect = RECT {
            left: pad,
            top: y,
            right: pad + inner_w - power_w - self.s(12),
            bottom: y + self.s(32),
        };
        unsafe {
            MoveWindow(
                self.power_btn,
                pad + inner_w - power_w,
                y,
                power_w,
                self.s(32),
                1,
            );
        }
        self.light_panel_rect = RECT {
            left: right_x,
            top: light_panel_top,
            right: right_x + right_w,
            bottom: y + self.s(32) + panel_pad_y,
        };
        // Device readout fills the rest of the right column.
        self.dev_panel_rect = RECT {
            left: right_x,
            top: self.light_panel_rect.bottom + self.s(BOX_GAP),
            right: right_x + right_w,
            bottom: content_bottom,
        };

        // ==================== TAB 2: POSITION (2D PC CASE + HEADERS) ====================
        // Left column: the case canvas. Right column: layout toolbar, inspector, headers.
        self.pos_canvas_rect = RECT {
            left: left_x,
            top: content_y,
            right: left_r,
            bottom: content_bottom.max(content_y + self.s(160)),
        };

        let pad = right_x;
        let inner_w = right_w;
        let pos_top_y = content_y;
        let reset_layout_w = self.s(126);
        let add_fan_w = self.s(92);
        let add_fan_x = pad + inner_w - reset_layout_w - self.s(8) - add_fan_w;
        let sweep_combo_x = pad + self.s(62);
        let sweep_combo_w = self.s(164);
        let pos_ctrl_h = self.s(FIELD_H_COMPACT);
        unsafe {
            MoveWindow(
                self.pos_sweep_combo,
                sweep_combo_x,
                pos_top_y,
                sweep_combo_w,
                self.s(160),
                1,
            );
            MoveWindow(
                self.pos_add_fan_btn,
                add_fan_x,
                pos_top_y,
                add_fan_w,
                pos_ctrl_h,
                1,
            );
            MoveWindow(
                self.pos_reset_layout_btn,
                pad + inner_w - reset_layout_w,
                pos_top_y,
                reset_layout_w,
                pos_ctrl_h,
                1,
            );
        }

        // Inspector: three rows of equal-height controls, inset to line up with the header
        // table below it. Row 1 is the selection, row 2 its type, row 3 its size.
        let insp_top = pos_top_y + pos_ctrl_h + self.s(BOX_GAP);
        let insp_pad_y = self.s(12);
        let insp_row_gap = self.s(8);
        let insp_inset = self.s(space::MD);
        let insp_h = insp_pad_y * 2 + pos_ctrl_h * 3 + insp_row_gap * 2;
        self.pos_toolbar_rect = RECT {
            left: pad,
            top: insp_top,
            right: pad + inner_w,
            bottom: insp_top + insp_h,
        };
        let insp_row1_y = insp_top + insp_pad_y;
        let insp_row2_y = insp_row1_y + pos_ctrl_h + insp_row_gap;
        let insp_row3_y = insp_row2_y + pos_ctrl_h + insp_row_gap;
        let insp_l = pad + insp_inset;
        let insp_r = pad + inner_w - insp_inset;
        self.pos_insp_rows = [insp_row1_y, insp_row2_y, insp_row3_y].map(|top| RECT {
            left: insp_l,
            top,
            right: insp_r,
            bottom: top + pos_ctrl_h,
        });
        let insp_lbl_w = self.s(40);
        let flip_w = self.s(74);
        let rot_w = self.s(86);
        let kind_w = self.s(108);
        let flip_x = insp_r - flip_w;
        let rot_x = flip_x - self.s(8) - rot_w;
        let kind_x = insp_l + insp_lbl_w;

        let fans_combo_x = insp_l + insp_lbl_w;
        let fans_combo_w = self.s(92);
        let btn_w = self.s(24);
        let val_w = self.s(50);
        let size_lbl_w = self.s(SIZE_LABEL_W);
        let lbl_gap = self.s(LABEL_GAP);
        let gap = self.s(8);
        // Fixed slots — selection only toggles visibility (no layout pass on select):
        // Row 2: Type | Kind | Remove Fan | Rot | Flip
        // Row 3: Fans | (Hub header  —or—  Width/Height)
        // Remove Fan sits on row 2 so it never shares a row with Width/Height steppers.
        let rm_btn_w = self.s(100);
        let rm_btn_x = kind_x + kind_w + gap;
        let hub_combo_w = self.s(160);
        let hub_combo_x = insp_r - hub_combo_w;
        let h_inc_x = insp_r - btn_w;
        let h_dec_x = h_inc_x - val_w - btn_w;
        let w_inc_x = h_dec_x - lbl_gap - size_lbl_w - self.s(space::SM) - btn_w;
        let w_dec_x = w_inc_x - val_w - btn_w;
        self.pos_w_val_rect = RECT {
            left: w_dec_x + btn_w,
            top: insp_row3_y,
            right: w_inc_x,
            bottom: insp_row3_y + pos_ctrl_h,
        };
        self.pos_h_val_rect = RECT {
            left: h_dec_x + btn_w,
            top: insp_row3_y,
            right: h_inc_x,
            bottom: insp_row3_y + pos_ctrl_h,
        };
        unsafe {
            MoveWindow(self.pos_kind_combo, kind_x, insp_row2_y, kind_w, self.s(160), 1);
            MoveWindow(
                self.pos_remove_fan_btn,
                rm_btn_x,
                insp_row2_y,
                rm_btn_w,
                pos_ctrl_h,
                1,
            );
            MoveWindow(self.pos_rotate_btn, rot_x, insp_row2_y, rot_w, pos_ctrl_h, 1);
            MoveWindow(self.pos_flip_btn, flip_x, insp_row2_y, flip_w, pos_ctrl_h, 1);
            MoveWindow(
                self.pos_fans_combo,
                fans_combo_x,
                insp_row3_y,
                fans_combo_w,
                self.s(180),
                1,
            );
            MoveWindow(
                self.pos_hub_hdr_combo,
                hub_combo_x,
                insp_row3_y,
                hub_combo_w,
                self.s(180),
                1,
            );
            MoveWindow(self.pos_w_dec_btn, w_dec_x, insp_row3_y, btn_w, pos_ctrl_h, 1);
            MoveWindow(self.pos_w_inc_btn, w_inc_x, insp_row3_y, btn_w, pos_ctrl_h, 1);
            MoveWindow(self.pos_h_dec_btn, h_dec_x, insp_row3_y, btn_w, pos_ctrl_h, 1);
            MoveWindow(self.pos_h_inc_btn, h_inc_x, insp_row3_y, btn_w, pos_ctrl_h, 1);
        }

        // Column labels sit under the inspector. Even gaps: labels→row, between rows,
        // and last row→Reset all share one gap value (BOX_GAP when space allows).
        let label_band = self.s(8) + self.s(18);
        let labels_bottom = self.pos_toolbar_rect.bottom + label_band;
        // Layout help stays above the footer gap. Prefer shrinking the help card (drop
        // lines) before crushing header rows — tight rows caused black AA fringes.
        let hdr_reset_h = self.s(28);
        let target_gap = self.s(BOX_GAP);
        let n_hdr = self.header_rows.len().max(1) as i32;
        let min_box = self.s(ROW_HEIGHT_HEADER_MIN);
        let max_box = self.s(ROW_HEIGHT_HEADER_MAX);
        // Band from labels_bottom to Reset: gap + n*box + (n-1)*gap + gap = n*box + (n+1)*gap
        let gap_slots = n_hdr + 1;
        let min_band = n_hdr * min_box + gap_slots * target_gap;
        let help_full = self.s(152); // title + 4 lines
        let help_mid = self.s(118); // title + tip + quick
        let help_min = self.s(92); // title + tip
        let help_bottom = content_bottom;
        let stack_below_band = hdr_reset_h + target_gap; // Reset + gap above Layout
        let avail = (help_bottom - labels_bottom - stack_below_band).max(min_band);
        let help_h = if avail >= min_band + help_full {
            help_full
        } else if avail >= min_band + help_mid {
            help_mid
        } else if avail >= min_band + help_min {
            help_min
        } else {
            (avail - min_band).max(help_min / 2)
        };
        let help_top = help_bottom - help_h;
        let reset_y = help_top - target_gap - hdr_reset_h;
        let band_h = (reset_y - labels_bottom).max(min_box + 2 * self.s(4));
        let ideal_box = ((band_h - gap_slots * target_gap) / n_hdr).max(self.s(28));
        let (hdr_box_h, row_gap) = if ideal_box <= max_box {
            (ideal_box.max(min_box.min(ideal_box)), target_gap)
        } else {
            // Boxes capped — grow every gap equally so edges stay even with between-row gaps.
            let g = ((band_h - n_hdr * max_box) / gap_slots).max(self.s(4));
            (max_box, g)
        };
        let mut hy = labels_bottom + row_gap;
        let hdr_row_step = hdr_box_h + row_gap;
        let hdr_ctrl_h = pos_ctrl_h.min(hdr_box_h - self.s(4)).max(self.s(18));
        // Every control is centred on the row, on the same axis as the color swatch.
        let hdr_cy_off = (hdr_box_h - hdr_ctrl_h) / 2;
        let hdr_pad_in = self.s(space::MD);
        let hdr_chk_w = self.s(22);
        let hdr_name_gap = self.s(6);
        let hdr_name_w = self.s(200);
        let hdr_sw_gap = self.s(14);
        let hdr_sw_sz = self.s(22);
        let hdr_right_w = self.s(94);
        let hdr_combo_h = self.s(160);
        let hdr_name_x = pad + hdr_pad_in + hdr_chk_w + hdr_name_gap;
        let hdr_sw_x = hdr_name_x + hdr_name_w + hdr_sw_gap;
        let hdr_right_x = pad + inner_w - hdr_right_w - hdr_pad_in;
        self.hdr_col_x = [
            pad + hdr_pad_in + (hdr_chk_w - self.s(16).max(13)) / 2,
            hdr_sw_x,
            hdr_right_x,
        ];

        for row in &mut self.header_rows {
            row.row_rect = RECT {
                left: pad,
                top: hy,
                right: pad + inner_w,
                bottom: hy + hdr_box_h,
            };
            let cy = hy + hdr_cy_off;
            let name_x = hdr_name_x;
            row.name_field_rect = RECT {
                left: name_x,
                top: cy,
                right: name_x + hdr_name_w,
                bottom: cy + hdr_ctrl_h,
            };
            unsafe {
                MoveWindow(row.check_hwnd, pad + hdr_pad_in, cy, hdr_chk_w, hdr_ctrl_h, 1);
                place_field_edit(row.name_edit_hwnd, &row.name_field_rect, field_inset, cell_h);
            }
            let sw_x = hdr_sw_x;
            let sw_y = hy + (hdr_box_h - hdr_sw_sz) / 2;
            row.swatch_rect = RECT {
                left: sw_x,
                top: sw_y,
                right: sw_x + hdr_sw_sz,
                bottom: sw_y + hdr_sw_sz,
            };
            let right_x = hdr_right_x;
            row.led_field_rect = if row.led_edit_hwnd.is_null() {
                zero_rect()
            } else {
                RECT {
                    left: right_x,
                    top: cy,
                    right: right_x + hdr_right_w,
                    bottom: cy + hdr_ctrl_h,
                }
            };
            unsafe {
                if !row.led_edit_hwnd.is_null() {
                    place_field_edit(row.led_edit_hwnd, &row.led_field_rect, field_inset, cell_h);
                }
                if !row.order_combo_hwnd.is_null() {
                    MoveWindow(
                        row.order_combo_hwnd,
                        right_x,
                        cy,
                        hdr_right_w,
                        hdr_combo_h,
                        1,
                    );
                }
            }
            hy += hdr_row_step;
        }
        unsafe {
            MoveWindow(
                self.hdr_reset_btn,
                pad,
                reset_y,
                self.s(170),
                hdr_reset_h,
                1,
            );
            MoveWindow(
                self.hdr_reset_names_btn,
                pad + self.s(182),
                reset_y,
                self.s(146),
                hdr_reset_h,
                1,
            );
        }
        self.pos_help_rect = RECT {
            left: pad,
            top: help_top,
            right: pad + inner_w,
            bottom: help_bottom,
        };

        // ==================== TAB 3: SETTINGS ====================
        let show_settings_amp = self.config.mode == HardwareMode::MusicSync;
        let show_settings_rate = true; // Amp or Speed always occupies this row.

        // Equal-width columns + even gutters. Right column stays three equal cards.
        // Left: Lighting Mode is content-sized (no empty middle hole); leftover height
        // goes to Windows App & Hardware. Ref: settings-hole-ref.png.
        let set_gap = col_gap;
        let set_col_w = (page_w - set_gap) / 2;
        let set_left_x = page_pad;
        let set_right_x = set_left_x + set_col_w + set_gap;
        let card_head = self.s(CARD_HEAD_H);
        let field_h = self.s(FIELD_H);
        let btn_h = self.s(32);
        let btn_dy = (btn_h - field_h) / 2;
        let status_h = self.s(20);
        let bottom_pad = self.s(space::SM);
        let card_gap = self.s(BOX_GAP);
        let stack_top = content_y;
        let stack_h = (content_bottom - stack_top).max(self.s(320));
        let unit_h = (stack_h - card_gap * 2) / 3;
        let appear_h = unit_h;
        let tray_h = unit_h;
        let gpu_h = unit_h;

        // Left column: content-sized Lighting, then Hardware takes the rest of the stack.
        let pad = set_left_x;
        let inner_w = set_col_w;
        let card_l = pad + self.s(space::LG);
        let card_r = pad + inner_w - self.s(space::LG);
        let ctl_x = pad + self.s(140);
        let mut sy = stack_top;

        let combo_x = ctl_x;
        let two_w = self.s(1)
            + self.s(16).max(13)
            + self.s(8)
            + unsafe { measure_text_width(self.font_regular, "Use 2 colors") }
            + self.s(2);
        let two_x = card_r - two_w;
        let mode_combo_w = (two_x - combo_x - self.s(space::MD)).max(self.s(200));
        let row1_y = sy + card_head;
        unsafe {
            MoveWindow(self.mode_combo, combo_x, row1_y, mode_combo_w, self.s(220), 1);
            MoveWindow(self.set_two_color_chk, two_x, row1_y, two_w, field_h, 1);
        }

        let pal_y = row1_y + field_h + self.s(10);
        let pal_sw_sz = btn_h;
        let pal_sw_gap = self.s(space::SM);
        let pal_start_x = ctl_x;
        for i in 0..MAX_MODE_COLORS {
            let left = pal_start_x + i as i32 * (pal_sw_sz + pal_sw_gap);
            self.set_mode_swatch_rects[i] = RECT {
                left,
                top: pal_y,
                right: left + pal_sw_sz,
                bottom: pal_y + pal_sw_sz,
            };
        }
        let reset_w = self.s(72);
        let add_w = self.s(72);
        let reset_x = card_r - reset_w;
        let add_x = reset_x - self.s(space::SM) - add_w;
        let at_color_limit = self.config.active_mode_colors().len() >= MAX_MODE_COLORS;
        unsafe {
            MoveWindow(self.set_mode_add_btn, add_x, pal_y, add_w, pal_sw_sz, 1);
            MoveWindow(self.set_mode_reset_btn, reset_x, pal_y, reset_w, pal_sw_sz, 1);
            ShowWindow(
                self.set_mode_add_btn,
                if at_color_limit { SW_HIDE } else { SW_SHOW },
            );
            EnableWindow(self.set_mode_add_btn, if at_color_limit { 0 } else { 1 });
        }

        let fan_y = pal_y + pal_sw_sz + self.s(26);
        self.set_fan_leds_field_rect = RECT {
            left: ctl_x,
            top: fan_y,
            right: ctl_x + self.s(56),
            bottom: fan_y + field_h,
        };
        unsafe {
            place_field_edit(
                self.set_fan_leds_edit,
                &self.set_fan_leds_field_rect,
                field_inset,
                cell_h,
            );
        }

        let amp_val_w = self.s(50);
        let row_step = field_h + self.s(8);
        let amp_y = fan_y + row_step;
        let lighting_body_bot = if show_settings_rate {
            self.set_music_gain_row_rect = RECT {
                left: card_l,
                top: amp_y,
                right: card_r,
                bottom: amp_y + field_h,
            };
            unsafe {
                let track_inset = self.s(TRACK_INSET);
                let slider = if show_settings_amp {
                    self.set_music_gain_slider
                } else {
                    self.set_speed_slider
                };
                if !slider.is_null() {
                    MoveWindow(
                        slider,
                        ctl_x - track_inset,
                        amp_y,
                        (card_r - ctl_x - amp_val_w + track_inset).max(self.s(180)),
                        field_h,
                        0,
                    );
                }
            }
            amp_y + field_h
        } else {
            self.set_music_gain_row_rect = zero_rect();
            fan_y + field_h
        };
        // Tight to controls + one status line — no empty middle stretch.
        let lighting_h = (lighting_body_bot - sy) + self.s(8) + status_h + bottom_pad;
        let hardware_h = (stack_h - lighting_h - card_gap).max(self.s(160));

        self.set_card_appear_rect = RECT {
            left: pad,
            top: sy,
            right: pad + inner_w,
            bottom: sy + lighting_h,
        };
        sy += lighting_h + card_gap;

        self.set_card_app_rect = RECT {
            left: pad,
            top: sy,
            right: pad + inner_w,
            bottom: sy + hardware_h,
        };
        let inst_w = self.s(188);
        unsafe {
            MoveWindow(
                self.set_install_btn,
                card_r - inst_w,
                sy + card_head - btn_dy,
                inst_w,
                btn_h,
                1,
            );
        }

        // Right column: three equal unit_h cards, same gutters as the left column.
        let pad = set_right_x;
        let inner_w = set_col_w;
        let card_l = pad + self.s(space::LG);
        let card_r = pad + inner_w - self.s(space::LG);
        let ctl_x = pad + self.s(140);
        let mut sy = stack_top;

        self.set_card_theme_rect = RECT {
            left: pad,
            top: sy,
            right: pad + inner_w,
            bottom: sy + appear_h,
        };
        unsafe {
            MoveWindow(
                self.theme_combo,
                ctl_x,
                sy + card_head,
                (card_r - ctl_x).max(self.s(160)),
                self.s(160),
                1,
            );
        }
        sy += appear_h + card_gap;

        self.set_card_bg_rect = RECT {
            left: pad,
            top: sy,
            right: pad + inner_w,
            bottom: sy + tray_h,
        };
        // Spread tray checkboxes under the card head inside the equal-height unit.
        let tray_span = (tray_h - card_head - field_h).max(field_h);
        let tray_chk_gap = ((tray_span - field_h).max(self.s(8))).min(self.s(20));
        unsafe {
            MoveWindow(
                self.set_bg_chk,
                card_l,
                sy + card_head,
                card_r - card_l,
                field_h,
                1,
            );
            MoveWindow(
                self.set_startup_chk,
                card_l,
                sy + card_head + field_h + tray_chk_gap,
                card_r - card_l,
                field_h,
                1,
            );
        }
        sy += tray_h + card_gap;

        self.set_card_gpu_rect = RECT {
            left: pad,
            top: sy,
            right: pad + inner_w,
            bottom: sy + gpu_h,
        };
        let rescan_w = self.s(160);
        unsafe {
            MoveWindow(
                self.set_gpu_chk,
                card_l,
                sy + card_head,
                (card_r - card_l - rescan_w - self.s(space::MD)).max(self.s(120)),
                field_h,
                1,
            );
            MoveWindow(
                self.set_rescan_btn,
                card_r - rescan_w,
                sy + card_head - btn_dy,
                rescan_w,
                btn_h,
                1,
            );
        }
        let _ = sy; // settings stack ends above the shared footer

        // Shared footer: status | Quit (dark secondary) | Apply & Save (primary).
        let apply_x = page_r - apply_w;
        let quit_w = self.s(180);
        let quit_gap = self.s(12);
        let quit_x = apply_x - quit_gap - quit_w;
        self.quit_footer_x = Some(quit_x);
        unsafe {
            MoveWindow(self.set_quit_btn, quit_x, bottom_y, quit_w, apply_h, 1);
            MoveWindow(
                self.apply_save_btn,
                apply_x,
                bottom_y,
                apply_w,
                apply_h,
                1,
            );
        }

        self.status_bar_rect = RECT {
            left: page_pad,
            top: bottom_y,
            right: (quit_x - quit_gap).max(page_pad + self.s(160)),
            bottom: bottom_y + apply_h,
        };

        // Resize outer window frame cleanly for current DPI (centered inside work area on first layout)
        let client_w = self.s(BASE_WIDTH);
        let client_h = self.s(BASE_HEIGHT);
        let mut wr = RECT {
            left: 0,
            top: 0,
            right: client_w,
            bottom: client_h,
        };
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        unsafe {
            AdjustWindowRectExForDpi(&mut wr, style, 0, 0, self.dpi);
            let outer_w = wr.right - wr.left;
            let outer_h = wr.bottom - wr.top;
            if !self.has_positioned_window {
                let mut work: RECT = zeroed();
                let ok = SystemParametersInfoW(
                    SPI_GETWORKAREA,
                    0,
                    &mut work as *mut RECT as *mut _,
                    0,
                ) != 0;
                if ok && work.right > work.left && work.bottom > work.top {
                    let cx = (work.left + (work.right - work.left - outer_w) / 2).max(work.left);
                    let cy = (work.top + (work.bottom - work.top - outer_h) / 2).max(work.top);
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        cx,
                        cy,
                        outer_w,
                        outer_h,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                } else {
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        0,
                        0,
                        outer_w,
                        outer_h,
                        SWP_NOMOVE | SWP_NOZORDER,
                    );
                }
                self.has_positioned_window = true;
            } else {
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    0,
                    0,
                    outer_w,
                    outer_h,
                    SWP_NOMOVE | SWP_NOZORDER,
                );
            }
        }

        self.sync_combo_metrics();
        self.sync_tab_visibility();
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn apply_fonts_to_children(&self) {
        let regular = [
            self.hex_edit,
            self.r_edit,
            self.g_edit,
            self.b_edit,
            self.save_custom_btn,
            self.power_btn,
            self.pos_sweep_combo,
            self.pos_add_fan_btn,
            self.pos_reset_layout_btn,
            self.pos_kind_combo,
            self.pos_rotate_btn,
            self.pos_flip_btn,
            self.pos_fans_combo,
            self.pos_hub_hdr_combo,
            self.pos_remove_fan_btn,
            self.pos_w_dec_btn,
            self.pos_w_inc_btn,
            self.pos_h_dec_btn,
            self.pos_h_inc_btn,
            self.hdr_reset_btn,
            self.hdr_reset_names_btn,
            self.mode_combo,
            self.set_two_color_chk,
            self.set_fan_leds_edit,
            self.set_mode_add_btn,
            self.set_mode_reset_btn,
            self.theme_combo,
            self.set_bg_chk,
            self.set_startup_chk,
            self.set_gpu_chk,
            self.set_rescan_btn,
            self.set_install_btn,
            self.set_quit_btn,
        ];
        unsafe {
            for h in regular {
                if !h.is_null() {
                    SendMessageW(h, WM_SETFONT, self.font_regular as WPARAM, 1);
                }
            }
            if !self.apply_save_btn.is_null() {
                SendMessageW(self.apply_save_btn, WM_SETFONT, self.font_bold as WPARAM, 1);
            }
            for row in &self.header_rows {
                SendMessageW(row.check_hwnd, WM_SETFONT, self.font_regular as WPARAM, 1);
                SendMessageW(
                    row.name_edit_hwnd,
                    WM_SETFONT,
                    self.font_regular as WPARAM,
                    1,
                );
                if !row.led_edit_hwnd.is_null() {
                    SendMessageW(
                        row.led_edit_hwnd,
                        WM_SETFONT,
                        self.font_regular as WPARAM,
                        1,
                    );
                }
                if !row.order_combo_hwnd.is_null() {
                    SendMessageW(
                        row.order_combo_hwnd,
                        WM_SETFONT,
                        self.font_regular as WPARAM,
                        1,
                    );
                }
            }
            // WM_SETFONT restores an edit's default margins; the field frame owns the inset.
            for (edit, _) in self.edit_fields() {
                if !edit.is_null() {
                    SendMessageW(
                        edit,
                        EM_SETMARGINS,
                        (EC_LEFTMARGIN | EC_RIGHTMARGIN) as WPARAM,
                        0,
                    );
                    install_edit_text_smoothing(edit);
                }
            }
        }
        self.sync_combo_metrics();
    }

    fn update_from_wheel_point(&mut self, hwnd: HWND, x: i32, y: i32) {
        let (h, s) = color_picker::hsv_from_wheel_point(&self.wheel_rect, x, y);
        // Wheel is always full-value now that the value strip is gone; dimming is Brightness.
        self.hsv.h = h;
        self.hsv.s = s;
        self.hsv.v = 1.0;
        let rgb = self.hsv.to_rgb();
        self.colour_source = ColourSource::ModeSlot;
        self.set_editing_color(rgb);
        self.config.power_on = true;
        self.sync_color_inputs(null_mut());
        self.sync_power_button();
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
        self.schedule_live_preview(hwnd);
    }

    fn set_color_and_apply_now(&mut self, hwnd: HWND, c: Rgb, skip_ctrl: HWND) {
        self.colour_source = ColourSource::ModeSlot;
        self.set_editing_color(c);
        self.hsv = c.to_hsv();
        self.config.power_on = true;
        self.sync_color_inputs(skip_ctrl);
        self.sync_power_button();
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
        self.send_apply(hwnd, false);
    }

    fn save_current_to_next_custom_slot(&mut self, hwnd: HWND) {
        let c = self.editing_color();
        let bri = self.config.brightness.min(100);
        let contrast = self.config.active_slot_contrast(self.editing_slot());
        let dest = if let Some(empty_idx) = self.config.custom_colors.iter().position(|s| s.is_none())
        {
            self.config.custom_colors[empty_idx] = Some(c);
            self.config.set_custom_slot_brightness(empty_idx, bri);
            self.config.set_custom_slot_contrast(empty_idx, contrast);
            empty_idx
        } else {
            for i in (1..CUSTOM_COLOR_SLOTS).rev() {
                self.config.custom_colors[i] = self.config.custom_colors[i - 1];
                self.config.custom_brightnesses[i] = self.config.custom_brightnesses[i - 1];
                self.config.custom_contrasts[i] = self.config.custom_contrasts[i - 1];
            }
            self.config.custom_colors[0] = Some(c);
            self.config.set_custom_slot_brightness(0, bri);
            self.config.set_custom_slot_contrast(0, contrast);
            0
        };
        self.colour_source = ColourSource::Custom(dest);
        self.save_config_silent();
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn rescan_hardware(&mut self, hwnd: HWND) {
        let board = read_motherboard_info();
        self.board_label = board.display_label();
        self.bios_version = board.bios_version.clone();
        self.conflicts = detect_conflicts();
        if !self.use_mock {
            let detected = detect_controllers();
            if let Some(first) = detected.into_iter().next() {
                self.controller_info = first.info.clone();
                self.controller = Some(first);
            } else {
                self.controller = None;
            }
            self.gpu = detect_gpu_rgb().into_iter().next();
        }
        self.ensure_layout_defaults();
        self.sync_position_inspector();
        self.layout_controls(hwnd);
        self.sync_tab_visibility();
        self.status_is_error = !self.use_mock && self.controller.is_none() && self.gpu.is_none();
        self.status_line = if self.status_is_error {
            "No RGB hardware detected".into()
        } else if self.controller.is_some() && self.gpu.is_some() {
            "Hardware re-scanned · Motherboard + GPU ready".into()
        } else if self.controller.is_some() {
            "Hardware re-scanned · Motherboard ready".into()
        } else {
            "Hardware re-scanned · GPU ready".into()
        };
        if self.effect_engine.is_some() {
            self.sync_effect_engine(hwnd);
        }
        self.update_tray_tooltip(hwnd);
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn paint(&mut self, hwnd: HWND) {
        unsafe {
            let mut ps: PAINTSTRUCT = zeroed();
            let screen_dc = BeginPaint(hwnd, &mut ps);

            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let width = (rc.right - rc.left).max(1);
            let height = (rc.bottom - rc.top).max(1);

            let mem_dc = CreateCompatibleDC(screen_dc);
            let mem_bmp = CreateCompatibleBitmap(screen_dc, width, height);
            let old_bmp = SelectObject(mem_dc, mem_bmp as _);

            self.ensure_wave_background(width, height);
            if !self.bg_wave_bmp.is_null() {
                let wave_dc = CreateCompatibleDC(screen_dc);
                let old_wbmp = SelectObject(wave_dc, self.bg_wave_bmp as _);
                BitBlt(mem_dc, 0, 0, width, height, wave_dc, 0, 0, SRCCOPY);
                SelectObject(wave_dc, old_wbmp);
                DeleteDC(wave_dc);
            } else {
                FillRect(mem_dc, &rc, self.bg_brush);
            }
            SetBkMode(mem_dc, TRANSPARENT as i32);

            if let Some(start) = self.open_anim_start {
                self.paint_splash_intro(mem_dc, width, height, start.elapsed().as_secs_f32());
            } else {
                self.paint_header_and_tabs(mem_dc, width);

                if self.conflicts.has_any() {
                    if let Some(summary) = self.conflicts.summary_line() {
                        draw_rounded_box(
                            mem_dc,
                            &self.conflict_rect,
                            self.s(radii::MD),
                            self.theme.warning_bg,
                            self.theme.border,
                        );
                        let mut text_rc = self.conflict_rect;
                        text_rc.left += self.s(8);
                        text_rc.right -= self.s(8);
                        draw_text(
                            mem_dc,
                            self.font_small,
                            self.theme.warning_text,
                            &format!("! {summary}"),
                            &text_rc,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }
                }

                match self.active_tab {
                    ActiveTab::Lighting => self.paint_lighting_tab(mem_dc),
                    ActiveTab::Position => self.paint_position_tab(mem_dc),
                    ActiveTab::Settings => self.paint_settings_tab(mem_dc),
                }
                self.paint_status_footer(mem_dc);
            }

            BitBlt(screen_dc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
            DeleteObject(mem_bmp as _);
            DeleteDC(mem_dc);

            EndPaint(hwnd, &ps);
        }
    }

    unsafe fn paint_splash_intro(&self, hdc: HDC, width: i32, height: i32, elapsed: f32) {
        let pad = self.s(BASE_PAD);
        let center_x = width as f32 * 0.5;
        let center_y = height as f32 * 0.5 - self.s(42) as f32;

        // Target resting position of the header logo (top-left) so Phase 3 lands seamlessly on it
        let end_sz = self.s(32) as f32;
        let end_cx = pad as f32 + end_sz * 0.5;
        let end_cy = self.s(12) as f32 + end_sz * 0.5;

        // Phase 1: understated spring logo entrance, with nothing drawn around the mark
        // Phase 2: wordmark + thin hairline rule + hardware subtitle
        // Phase 3: chrome dissolves while logo glides into the header slot
        let p1 = (elapsed / 0.44).clamp(0.0, 1.0);
        let u1 = p1 - 1.0;
        let c1 = 1.70158_f32;
        let c3 = c1 + 1.0;
        let spring = (1.0 + c3 * u1 * u1 * u1 + c1 * u1 * u1).clamp(0.0, 1.09);

        let p3 = ((elapsed - 0.88) / (OPEN_ANIM_TOTAL_SECS - 0.88)).clamp(0.0, 1.0);
        let ease3 = if p3 < 0.5 {
            4.0 * p3 * p3 * p3
        } else {
            1.0 - (-2.0 * p3 + 2.0).powi(3) * 0.5
        };

        let base_logo_sz = self.s(128) as f32;
        let start_sz = self.s(34) as f32;
        let hero_sz = start_sz + (base_logo_sz - start_sz) * spring;
        let logo_sz = (hero_sz + (end_sz - hero_sz) * ease3).round().max(16.0) as i32;
        let logo_cx = (center_x + (end_cx - center_x) * ease3).round() as i32;
        let logo_cy = (center_y + (end_cy - center_y) * ease3).round() as i32;

        // The mark is averaged down from the 256 px frame to the exact size of each step, in the
        // theme's ink, on the bare backdrop.
        aa::draw_logo(
            hdc,
            self.app_icon_master(),
            logo_cx - logo_sz / 2,
            logo_cy - logo_sz / 2,
            logo_sz,
            self.theme.text,
        );

        // Wordmark + hairline rule + hardware subtitle, gone before the mark settles in the header
        let chrome_out = (1.0 - p3 * 1.65).clamp(0.0, 1.0);
        let t_txt = ((elapsed - 0.22) / 0.32).clamp(0.0, 1.0);
        let ease_txt = 1.0 - (1.0 - t_txt).powi(3);
        let txt_alpha = ease_txt * chrome_out;
        if txt_alpha > 0.01 {
            let lift = ((1.0 - ease_txt) * self.s(14) as f32).round() as i32;
            let title_top = center_y.round() as i32 + self.s(100) + lift;
            let title_rc = RECT {
                left: pad,
                top: title_top,
                right: width - pad,
                bottom: title_top + self.s(42),
            };
            let title_col = blend_colorref(self.theme.bg, self.theme.text, txt_alpha);
            draw_text(
                hdc,
                self.font_splash_title,
                title_col,
                "Minimal RGB",
                &title_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Thin hairline rule under the wordmark (neutral, not loud accent)
            let bar_half = (self.s(56) as f32 * ease_txt).round() as i32;
            let bar_y = title_rc.bottom + self.s(8);
            let bar_col = blend_colorref(self.theme.bg, self.theme.border_strong, txt_alpha * 0.85);
            let bar_rc = RECT {
                left: width / 2 - bar_half,
                top: bar_y,
                right: width / 2 + bar_half,
                bottom: bar_y + self.s(1).max(1),
            };
            let bar_br = CreateSolidBrush(bar_col);
            FillRect(hdc, &bar_rc, bar_br);
            DeleteObject(bar_br as _);

            let sub_top = bar_rc.bottom + self.s(14);
            let sub_rc = RECT {
                left: pad,
                top: sub_top,
                right: width - pad,
                bottom: sub_top + self.s(22),
            };
            let sub_col = blend_colorref(self.theme.bg, self.theme.muted, txt_alpha * 0.90);
            draw_text(
                hdc,
                self.font_regular,
                sub_col,
                &self.board_label,
                &sub_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );

            let skip_top = sub_top + self.s(34);
            let skip_rc = RECT {
                left: pad,
                top: skip_top,
                right: width - pad,
                bottom: skip_top + self.s(20),
            };
            let skip_col = blend_colorref(self.theme.bg, self.theme.muted, txt_alpha * 0.62);
            draw_text(
                hdc,
                self.font_small,
                skip_col,
                "Click to skip",
                &skip_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }

    unsafe fn paint_header_and_tabs(&self, hdc: HDC, width: i32) {
        let pad = self.s(BASE_PAD);

        let icon_sz = self.s(40);
        aa::draw_logo(hdc, self.app_icon_master(), pad, self.s(14), icon_sz, self.theme.text);
        // The brand block stops short of the tab words on the same row.
        let brand_r = (self.tab_rects[0].left - self.s(space::LG)).min(width - pad);
        let title_rc = RECT {
            left: pad + icon_sz + self.s(space::MD),
            top: self.s(8),
            right: brand_r,
            bottom: self.s(40),
        };
        draw_text(
            hdc,
            self.font_title,
            self.theme.text,
            "Minimal RGB",
            &title_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let subtitle = if let Some(ref gpu) = self.gpu {
            if self.config.sync_gpu {
                format!("{}  +  {}", self.board_label, gpu.name)
            } else {
                self.board_label.clone()
            }
        } else {
            self.board_label.clone()
        };
        let sub_rc = RECT {
            left: pad + icon_sz + self.s(space::MD),
            top: self.s(36),
            right: brand_r,
            bottom: self.s(54),
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            &subtitle,
            &sub_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Tabs are plain words: active is full-strength ink with a soft rounded underline.
        for (i, label) in TAB_LABELS.iter().enumerate() {
            let r = self.tab_rects[i];
            let selected = self.active_tab as usize == i;

            draw_text(
                hdc,
                self.font_bold,
                if selected {
                    self.theme.text
                } else {
                    self.theme.muted
                },
                label,
                &r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            if selected {
                let inset = self.s(space::SM);
                let bar_h = self.s(3).max(2);
                let bar_top = r.bottom - self.s(5);
                let bar = RECT {
                    left: r.left + inset,
                    top: bar_top,
                    right: r.right - inset,
                    bottom: bar_top + bar_h,
                };
                aa::round_rect(
                    hdc,
                    &bar,
                    bar_h,
                    aa::Fill::Solid(self.theme.text, 255),
                    None,
                    0,
                );
            }
        }
    }

    unsafe fn paint_mode_colour_pill(
        &self,
        hdc: HDC,
        rect: &RECT,
        col: Rgb,
        label: &str,
        selected: bool,
        close: RECT,
        opacity: f32,
    ) {
        if opacity <= 0.02 || rect.right <= rect.left {
            return;
        }
        let opacity = opacity.clamp(0.0, 1.0);
        let fill_base = if selected {
            self.theme.surface_alt
        } else {
            self.theme.surface
        };
        // Selected: neutral strong hairline (no glow / colour bloom).
        let border_base = if selected {
            self.theme.border_strong
        } else {
            self.theme.border
        };
        let fill = blend_colorref(self.theme.bg, fill_base, opacity);
        let border = blend_colorref(self.theme.bg, border_base, opacity);
        let text = blend_colorref(
            self.theme.bg,
            if selected {
                self.theme.text
            } else {
                self.theme.muted
            },
            opacity,
        );
        let muted = blend_colorref(self.theme.bg, self.theme.muted, opacity);
        let alpha = (self.theme.card_alpha as f32 * opacity).round() as u8;
        let pill_gap = self.s(8);
        draw_frosted_box(
            hdc,
            rect,
            self.s(radii::concentric(radii::XS, 8)),
            fill,
            alpha,
            border,
        );

        let dot_sz = self.s(14);
        let dot_rc = RECT {
            left: rect.left + pill_gap,
            top: rect.top + (rect.bottom - rect.top - dot_sz) / 2,
            right: rect.left + pill_gap + dot_sz,
            bottom: rect.top + (rect.bottom - rect.top - dot_sz) / 2 + dot_sz,
        };
        let swatch_fill = blend_colorref(self.theme.bg, rgb_to_colorref(col), opacity);
        let swatch_border = blend_colorref(self.theme.bg, self.theme.border_strong, opacity);
        draw_rounded_box(
            hdc,
            &dot_rc,
            self.s(radii::XS),
            swatch_fill,
            swatch_border,
        );

        let label_right = if close.right > close.left {
            close.left
        } else {
            rect.right - self.s(8)
        };
        let txt_rc = RECT {
            left: dot_rc.right + self.s(7),
            top: rect.top,
            right: label_right,
            bottom: rect.bottom,
        };
        draw_text(
            hdc,
            self.font_regular,
            text,
            label,
            &txt_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if close.right > close.left {
            draw_text(
                hdc,
                self.font_regular,
                muted,
                "\u{00D7}",
                &close,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }

    unsafe fn paint_mode_add_pill(&self, hdc: HDC, add: &RECT, opacity: f32) {
        if opacity <= 0.02 || add.right <= add.left {
            return;
        }
        let opacity = opacity.clamp(0.0, 1.0);
        let fill = blend_colorref(self.theme.bg, self.theme.surface, opacity);
        let border = blend_colorref(self.theme.bg, self.theme.border, opacity);
        let text = blend_colorref(self.theme.bg, self.theme.text, opacity);
        let alpha = (self.theme.card_alpha as f32 * opacity).round() as u8;
        draw_frosted_box(
            hdc,
            add,
            self.s(radii::concentric(radii::XS, 8)),
            fill,
            alpha,
            border,
        );
        draw_text(
            hdc,
            self.font_bold,
            text,
            "+",
            add,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    unsafe fn paint_lighting_tab(&mut self, hdc: HDC) {
        let active_col = self.editing_color();

        // Mode colour slots: every colour in the active palette, up to the 5-colour cap.
        {
            let anim_t = self.pill_anim_opacity();
            let mode_pal = self.config.active_mode_colors();
            for (slot_idx, rect) in self.mode_slot_rects.iter().enumerate() {
                if rect.right <= rect.left || slot_idx >= mode_pal.len() {
                    continue;
                }
                let col = mode_pal[slot_idx];
                let label = format!("Color {}", slot_idx + 1);
                let selected = self.editing_slot() == slot_idx;
                let opacity = if self.pill_anim_fade_in == Some(slot_idx) {
                    anim_t
                } else {
                    1.0
                };
                self.paint_mode_colour_pill(
                    hdc,
                    rect,
                    col,
                    &label,
                    selected,
                    self.mode_slot_close_rects[slot_idx],
                    opacity,
                );
            }

            if let Some((ghost_rc, ghost_col, ghost_label)) = self.pill_anim_fade_out.clone() {
                self.paint_mode_colour_pill(
                    hdc,
                    &ghost_rc,
                    ghost_col,
                    &ghost_label,
                    false,
                    zero_rect(),
                    1.0 - anim_t,
                );
            }

            // "+" to append another mode colour, edited on the circular wheel.
            let add = self.mode_add_rect;
            let paint_live_add = add.right > add.left
                && !matches!(self.pill_anim_add, Some((_, false)));
            if paint_live_add {
                let add_opacity = match self.pill_anim_add {
                    Some((_, true)) => anim_t,
                    _ => 1.0,
                };
                self.paint_mode_add_pill(hdc, &add, add_opacity);
            }
            if let Some((add_rc, appearing)) = self.pill_anim_add {
                if !appearing {
                    self.paint_mode_add_pill(hdc, &add_rc, 1.0 - anim_t);
                }
            }
        }

        let wheel_side = (self.wheel_rect.right - self.wheel_rect.left).max(1);

        // Wheel is always drawn at full HSV value; Brightness handles dimming.
        self.bitmaps.ensure_size(hdc, wheel_side);
        self.bitmaps.render_wheel_if_needed(1.0);

        // Circular hue/saturation wheel + picker dot on the selected colour.
        self.bitmaps
            .blit_wheel(hdc, self.wheel_rect.left, self.wheel_rect.top);
        let (dot_x, dot_y) =
            color_picker::wheel_point_from_hsv(&self.wheel_rect, self.hsv.h, self.hsv.s);
        draw_clipped_picker_dot(hdc, dot_x, dot_y, self.s(7), active_col);

        // Lighting mode pills — same list/order as the Settings Lighting Mode dropdown.
        // 7 modes sit in two rows (4+3), same chip width, second row centred.
        for (i, mode) in self.controller_info.supported_modes.iter().enumerate() {
            if i >= self.mode_row_rects.len() {
                break;
            }
            let rect = self.mode_row_rects[i];
            if rect.right <= rect.left {
                continue;
            }
            let selected = self.config.mode == *mode;
            self.paint_mode_row_pill(hdc, &rect, mode.pill_label(), selected);
        }

        // Elevated glass card behind the Lighting controls.
        draw_elevated_frosted_box(
            hdc,
            &self.light_panel_rect,
            self.s(radii::LG),
            self.theme.surface,
            self.theme.card_alpha,
            self.theme.hairline,
            self.theme.dark,
        );

        // Preview swatch
        let preview_col = if self.config.power_on {
            rgb_to_colorref(active_col)
        } else {
            self.theme.surface_alt
        };
        draw_swatch(
            hdc,
            &self.preview_swatch_rect,
            self.s(radii::MD),
            preview_col,
            self.theme.border,
            1,
            0,
        );

        self.paint_edit_field(hdc, self.hex_edit, &self.hex_field_rect);
        for (edit, field) in [self.r_edit, self.g_edit, self.b_edit]
            .into_iter()
            .zip(self.rgb_field_rects)
        {
            self.paint_edit_field(hdc, edit, &field);
        }

        // R / G / B labels
        let rgb_lbl_w = self.s(18);
        let rgb_box_w = self.s(62);
        let rgb_gap = self.s(12);
        // The controls card's content column, as laid out in `layout_controls`.
        let pad = self.brightness_row_rect.left;
        let inner_w = self.brightness_row_rect.right - pad;
        let total_rgb_w = 3 * (rgb_lbl_w + rgb_box_w) + 2 * rgb_gap;
        let rgb_start_x = pad + inner_w - total_rgb_w;
        let row_top = self.preview_swatch_rect.top;
        let row_bot = self.preview_swatch_rect.bottom;

        for (idx, (ch, col_dark, col_light)) in [
            ("R", 0x006666F8u32, 0x002626DCu32),
            ("G", 0x0077DE4Au32, 0x00348016u32),
            ("B", 0x00FA9E60u32, 0x00EB6325u32),
        ]
        .iter()
        .enumerate()
        {
            let lx = rgb_start_x + idx as i32 * (rgb_lbl_w + rgb_box_w + rgb_gap);
            let lrc = RECT {
                left: lx,
                top: row_top,
                right: lx + rgb_lbl_w,
                bottom: row_bot,
            };
            draw_text(
                hdc,
                self.font_bold,
                if self.theme.dark { *col_dark } else { *col_light },
                ch,
                &lrc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Presets row
        let preset_lbl_rc = RECT {
            left: pad,
            top: self.preset_rects[0].top,
            right: pad + self.s(62),
            bottom: self.preset_rects[0].bottom,
        };
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "Presets",
            &preset_lbl_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        for (i, &(_name, c)) in PRESET_SWATCHES.iter().enumerate() {
            let active = match self.colour_source {
                ColourSource::Preset(idx) => idx == i && self.config.power_on,
                _ => false,
            };
            self.paint_color_swatch(hdc, &self.preset_rects[i], c, active);
        }

        // Custom colors row
        let custom_lbl_rc = RECT {
            left: pad,
            top: self.custom_rects[0].top,
            right: pad + self.s(62),
            bottom: self.custom_rects[0].bottom,
        };
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "Custom",
            &custom_lbl_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        for (i, slot) in self.config.custom_colors.iter().enumerate() {
            let r = self.custom_rects[i];
            if let Some(c) = *slot {
                let active = match self.colour_source {
                    ColourSource::Custom(idx) => idx == i && self.config.power_on,
                    // Fallback ring when editing via wheel/pill and colours match.
                    ColourSource::ModeSlot => active_col == c && self.config.power_on,
                    ColourSource::Preset(_) => false,
                };
                self.paint_color_swatch(hdc, &r, c, active);
            } else {
                draw_swatch(hdc, &r, self.s(radii::MD), self.theme.surface, self.theme.border, 1, 0);
                draw_text(
                    hdc,
                    self.font_small,
                    self.theme.muted,
                    "+",
                    &r,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }

        // Brightness label + percentage
        let bri_lbl = RECT {
            left: self.brightness_row_rect.left,
            top: self.brightness_row_rect.top,
            right: self.brightness_row_rect.left + self.s(90),
            bottom: self.brightness_row_rect.bottom,
        };
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "Brightness",
            &bri_lbl,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let pct_rc = RECT {
            left: self.brightness_row_rect.right - self.s(50),
            top: self.brightness_row_rect.top,
            right: self.brightness_row_rect.right,
            bottom: self.brightness_row_rect.bottom,
        };
        draw_text(
            hdc,
            self.font_bold,
            self.theme.text,
            &format!("{}%", self.config.brightness),
            &pct_rc,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        let contrast_lbl = RECT {
            left: self.contrast_row_rect.left,
            top: self.contrast_row_rect.top,
            right: self.contrast_row_rect.left + self.s(90),
            bottom: self.contrast_row_rect.bottom,
        };
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "Contrast",
            &contrast_lbl,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let contrast_pct_rc = RECT {
            left: self.contrast_row_rect.right - self.s(50),
            top: self.contrast_row_rect.top,
            right: self.contrast_row_rect.right,
            bottom: self.contrast_row_rect.bottom,
        };
        draw_text(
            hdc,
            self.font_bold,
            self.theme.text,
            &format!("{}%", self.config.active_slot_contrast(self.editing_slot())),
            &contrast_pct_rc,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        // Live Amp (Music Sync) or Speed (every other mode) in the same row.
        if self.music_gain_row_rect.bottom > self.music_gain_row_rect.top {
            let is_music = self.config.mode == HardwareMode::MusicSync;
            let amp_lbl = RECT {
                left: self.music_gain_row_rect.left,
                top: self.music_gain_row_rect.top,
                right: self.music_gain_row_rect.left + self.s(90),
                bottom: self.music_gain_row_rect.bottom,
            };
            draw_text(
                hdc,
                self.font_regular,
                if is_music || self.config.speed_control_enabled() {
                    self.theme.text
                } else {
                    self.theme.muted
                },
                if is_music { "Music Amp" } else { "Speed" },
                &amp_lbl,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let amp_val_rc = RECT {
                left: self.music_gain_row_rect.right - self.s(50),
                top: self.music_gain_row_rect.top,
                right: self.music_gain_row_rect.right,
                bottom: self.music_gain_row_rect.bottom,
            };
            let val = if is_music {
                format!("{:.1}x", self.config.music_gain as f32 / 100.0)
            } else if self.config.speed_control_enabled() {
                format!(
                    "{:.1}x",
                    self.config.speed_for_mode(self.config.mode) as f32 / 100.0
                )
            } else {
                "—".into()
            };
            draw_text(
                hdc,
                self.font_bold,
                if is_music || self.config.speed_control_enabled() {
                    self.theme.text
                } else {
                    self.theme.muted
                },
                &val,
                &amp_val_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Active Mode readout pill (click to switch to Settings tab!)
        let is_music = self.config.power_on && self.config.mode == HardwareMode::MusicSync;
        draw_rounded_box(
            hdc,
            &self.mode_pill_rect,
            self.s(radii::MD),
            self.theme.surface,
            if is_music {
                self.theme.accent
            } else {
                self.theme.border
            },
        );
        if is_music {
            let lvl = self.audio_level_pct.load(Ordering::Relaxed) as i32;
            let bar_w = self.s(72);
            let bar_h = self.s(8);
            let bar_x = self.mode_pill_rect.right - bar_w - self.s(10);
            let bar_y =
                self.mode_pill_rect.top + (self.mode_pill_rect.bottom - self.mode_pill_rect.top - bar_h) / 2;
            let track = RECT {
                left: bar_x,
                top: bar_y,
                right: bar_x + bar_w,
                bottom: bar_y + bar_h,
            };
            draw_rounded_box(hdc, &track, self.s(radii::XS), self.theme.surface_alt, self.theme.border);
            let fill_w = (bar_w * lvl / 100).clamp(0, bar_w);
            if fill_w > 2 {
                let fill_rc = RECT {
                    left: bar_x,
                    top: bar_y,
                    right: bar_x + fill_w,
                    bottom: bar_y + bar_h,
                };
                draw_rounded_box(
                    hdc,
                    &fill_rc,
                    self.s(radii::XS),
                    rgb_to_colorref(self.config.active_slot_color(0)),
                    self.theme.accent,
                );
            }

            let txt_rc = RECT {
                left: self.mode_pill_rect.left + self.s(10),
                top: self.mode_pill_rect.top,
                right: bar_x - self.s(6),
                bottom: self.mode_pill_rect.bottom,
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.text,
                "Mode: Music Sync · Audio Live",
                &txt_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        } else {
            let mode_cols = self.config.active_mode_colors();
            let dot_sz = self.s(11);
            let dot_gap = self.s(4);
            // Same inset on the right as the text has on the left.
            let pill_inset = self.s(FIELD_TEXT_INSET);
            let dots_w = if mode_cols.is_empty() {
                0
            } else {
                mode_cols.len() as i32 * (dot_sz + dot_gap) - dot_gap
            };
            let dots_start = self.mode_pill_rect.right - pill_inset - dots_w;
            for (idx, &mc) in mode_cols.iter().enumerate() {
                let dx = dots_start + idx as i32 * (dot_sz + dot_gap);
                let dy = self.mode_pill_rect.top
                    + (self.mode_pill_rect.bottom - self.mode_pill_rect.top - dot_sz) / 2;
                let drc = RECT {
                    left: dx,
                    top: dy,
                    right: dx + dot_sz,
                    bottom: dy + dot_sz,
                };
                draw_rounded_box(hdc, &drc, self.s(radii::XS), rgb_to_colorref(mc), self.theme.border);
            }
            let txt_rc = RECT {
                left: self.mode_pill_rect.left + self.s(10),
                top: self.mode_pill_rect.top,
                right: dots_start - self.s(6),
                bottom: self.mode_pill_rect.bottom,
            };
            let n = mode_cols.len();
            let colour_bit = if n == 1 {
                "1 colour".to_string()
            } else {
                format!("{n} colours")
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                &format!("{} · {}", self.config.mode.display_name(), colour_bit),
                &txt_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }

        self.paint_devices_panel(hdc);
    }

    /// A preset or custom colour swatch on the Lighting tab.
    ///
    /// The swatch showing the colour in use carries one ring in the theme's ink (white in Dark,
    /// near-black in Light, where white would vanish into the card); the others keep the quiet
    /// one-pixel border. Where the ring would blend into the colour itself, a band of the card
    /// separates the two so the ring still reads.
    unsafe fn paint_color_swatch(&self, hdc: HDC, rect: &RECT, color: Rgb, selected: bool) {
        let fill = rgb_to_colorref(color);
        let corner = self.s(radii::MD);
        if !selected {
            draw_swatch(hdc, rect, corner, fill, self.theme.border, 1, 0);
            return;
        }
        let ring = if self.theme.dark {
            0x00FFFFFF
        } else {
            self.theme.text
        };
        // Whole pixels, rounded down, so the ring stays crisp and never turns heavy.
        let ring_px = (2 * self.dpi as i32 / 96).max(2);
        let gap_px = if ring_blends_into_fill(ring, fill) {
            ring_px
        } else {
            0
        };
        draw_swatch(hdc, rect, corner, fill, ring, ring_px, gap_px);
    }

    /// Compact Lighting mode pill under the colour wheel (neutral selected chrome, no glow).
    unsafe fn paint_mode_row_pill(&self, hdc: HDC, rect: &RECT, label: &str, selected: bool) {
        let fill = if selected {
            self.theme.surface_alt
        } else {
            self.theme.surface
        };
        let border = if selected {
            self.theme.border_strong
        } else {
            self.theme.border
        };
        let text = if selected {
            self.theme.text
        } else {
            self.theme.muted
        };
        let h = (rect.bottom - rect.top).max(1);
        draw_frosted_box(
            hdc,
            rect,
            h, // full pill
            fill,
            self.theme.card_alpha,
            border,
        );
        draw_text(
            hdc,
            self.font_small,
            text,
            label,
            rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    /// Switch lighting mode from either the under-wheel pills or the Settings dropdown.
    fn apply_lighting_mode(&mut self, hwnd: HWND, mode: HardwareMode) {
        if mode == self.config.mode {
            return;
        }
        // Capture live Speed before the mode (and any in-flight speed anim) changes.
        let from_speed = self.displayed_mode_speed();
        self.finish_mode_speed_anim(hwnd, false);
        self.cancel_slot_param_anim(hwnd);
        self.config.mode = mode;
        self.config.power_on = mode != HardwareMode::Off;
        let n = self.config.active_mode_colors().len().max(1);
        self.active_color_slot = (self.active_color_slot as usize).min(n - 1) as u8;
        let slot = self.editing_slot();
        self.config.adopt_slot_brightness(slot);
        self.live_contrast = self.config.active_slot_contrast(slot);
        self.hsv = self.editing_color().to_hsv();
        if let Some(idx) = self
            .controller_info
            .supported_modes
            .iter()
            .position(|&m| m == mode)
        {
            unsafe {
                if !self.mode_combo.is_null() {
                    SendMessageW(self.mode_combo, CB_SETCURSEL, idx, 0);
                }
            }
        }
        self.sync_color_inputs(null_mut());
        self.sync_brightness_slider();
        self.sync_contrast_slider();
        self.sync_power_button();
        let to_speed = self.config.active_slot_speed(slot);
        self.start_mode_speed_anim(hwnd, from_speed, to_speed, slot);
        self.layout_controls(hwnd);
        self.sync_tab_visibility();
        self.save_config_silent();
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
        self.send_apply(hwnd, false);
    }

    /// One row per lighting target the app drives: each motherboard header, then the GPU.
    /// Built from config and detection results already in memory, so it costs nothing between
    /// paints and never touches hardware.
    fn device_readout(&self) -> Vec<DeviceReadout> {
        let lights_on = self.config.power_on && self.config.mode != HardwareMode::Off;
        let palette = self.config.active_mode_colors();
        let mut out = Vec::new();

        for h in &self.controller_info.headers {
            let cfg = self.config.headers.iter().find(|c| c.id == h.id);
            let enabled = cfg.map(|c| c.enabled).unwrap_or(true);
            let override_color = cfg.and_then(|c| c.color_override);

            let mut detail = h.kind.label().to_string();
            if matches!(h.kind, HeaderKind::Argb5V) {
                let leds = cfg.map(|c| c.led_count).unwrap_or(h.default_led_count);
                detail.push_str(&format!(" · {leds} LEDs"));
            }
            if let Some(item) = self.config.layout.item(&h.id) {
                if item.kind.supports_fan_count() && item.effective_fan_count() > 1 {
                    detail.push_str(&format!(
                        " · {} ×{}",
                        item.kind.display_name(),
                        item.effective_fan_count()
                    ));
                } else {
                    detail.push_str(&format!(" · {}", item.kind.display_name()));
                }
            }

            let (state, colors) = if !lights_on {
                (DeviceState::LightsOff, Vec::new())
            } else if !enabled {
                (DeviceState::Disabled, Vec::new())
            } else if let Some(c) = override_color {
                (DeviceState::Override, vec![c])
            } else {
                (DeviceState::Synced, palette.clone())
            };
            out.push(DeviceReadout {
                layout_id: h.id.clone(),
                name: self.header_display_name(&h.id),
                detail,
                state,
                colors,
            });
        }

        if self.has_layout_gpu() {
            let detail = match &self.gpu {
                Some(g) if g.zone_count > 1 => format!("{} · {} zones", g.name, g.zone_count),
                Some(g) => g.name.clone(),
                None => "Virtual GPU".to_string(),
            };
            let (state, colors) = if !lights_on {
                (DeviceState::LightsOff, Vec::new())
            } else if !self.config.sync_gpu {
                (DeviceState::NotSynced, Vec::new())
            } else {
                (DeviceState::Synced, palette)
            };
            out.push(DeviceReadout {
                layout_id: GPU_LAYOUT_ID.to_string(),
                name: "Graphics card".to_string(),
                detail,
                state,
                colors,
            });
        }
        out
    }

    /// Row rectangles for `count` devices inside the Devices card, and whether a row is tall
    /// enough for a second line. Rows share the card's height; past the minimum row height
    /// the list is cut short and the last row reports how many are hidden.
    fn device_row_rects(&self, count: usize) -> (Vec<RECT>, bool) {
        let panel = self.dev_panel_rect;
        let list_top = panel.top + self.s(DEVICES_HEAD_H);
        let list_bottom = panel.bottom - self.s(space::XS);
        let avail = list_bottom - list_top;
        if count == 0 || avail <= 0 {
            return (Vec::new(), false);
        }
        let min_h = self.s(30);
        let row_h = (avail / count as i32).clamp(min_h, self.s(52));
        let shown = ((avail / row_h).max(1) as usize).min(count);
        let rects = (0..shown)
            .map(|i| {
                let top = list_top + i as i32 * row_h;
                RECT {
                    left: panel.left,
                    top,
                    right: panel.right,
                    bottom: top + row_h,
                }
            })
            .collect();
        (rects, row_h >= self.s(40))
    }

    /// The device whose row is under a point, if any.
    fn device_at(&self, x: i32, y: i32) -> Option<String> {
        if !pt_in_rect(x, y, &self.dev_panel_rect) {
            return None;
        }
        let devices = self.device_readout();
        let (rects, _) = self.device_row_rects(devices.len());
        // A cut-short list uses its last row for the "+N more" note, which is not a device.
        let clickable = if rects.len() < devices.len() {
            rects.len().saturating_sub(1)
        } else {
            rects.len()
        };
        rects
            .iter()
            .take(clickable)
            .position(|r| pt_in_rect(x, y, r))
            .map(|i| devices[i].layout_id.clone())
    }

    unsafe fn paint_devices_panel(&self, hdc: HDC) {
        let panel = self.dev_panel_rect;
        if panel.bottom - panel.top < self.s(DEVICES_HEAD_H) + self.s(30) {
            return;
        }
        draw_elevated_frosted_box(
            hdc,
            &panel,
            self.s(radii::LG),
            self.theme.surface,
            self.theme.card_alpha,
            self.theme.hairline,
            self.theme.dark,
        );

        let inset = self.s(space::LG);
        let devices = self.device_readout();
        let lit = devices.iter().filter(|d| !d.colors.is_empty()).count();

        let title_rc = RECT {
            left: panel.left + inset,
            top: panel.top + self.s(10),
            right: panel.right - inset,
            bottom: panel.top + self.s(36),
        };
        draw_text(
            hdc,
            self.font_bold,
            self.theme.text,
            "Devices",
            &title_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let summary = if devices.is_empty() {
            String::new()
        } else if !self.config.power_on || self.config.mode == HardwareMode::Off {
            "Lights off".to_string()
        } else {
            format!("{lit} of {} lit", devices.len())
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            &summary,
            &title_rc,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );
        let rule_y = panel.top + self.s(DEVICES_HEAD_H - 4);
        let rule = RECT {
            left: panel.left + inset,
            top: rule_y,
            right: panel.right - inset,
            bottom: rule_y + 1,
        };
        let rule_br = CreateSolidBrush(self.theme.hairline);
        FillRect(hdc, &rule, rule_br);

        if devices.is_empty() {
            DeleteObject(rule_br as _);
            let empty_rc = RECT {
                left: panel.left + inset,
                top: rule_y + self.s(space::SM),
                right: panel.right - inset,
                bottom: rule_y + self.s(space::SM) + self.s(22),
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                "No RGB hardware detected · Re-scan in Settings",
                &empty_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            return;
        }

        let (rects, two_line) = self.device_row_rects(devices.len());
        let hidden = devices.len() - rects.len();
        let chip_sz = if two_line { self.s(26) } else { self.s(20) };
        let state_w = self.s(84);
        let text_gap = self.s(12);

        for (i, row) in rects.iter().enumerate() {
            if i > 0 {
                let sep = RECT {
                    left: row.left + inset,
                    top: row.top,
                    right: row.right - inset,
                    bottom: row.top + 1,
                };
                FillRect(hdc, &sep, rule_br);
            }
            if hidden > 0 && i + 1 == rects.len() {
                let more_rc = RECT {
                    left: row.left + inset,
                    top: row.top,
                    right: row.right - inset,
                    bottom: row.bottom,
                };
                draw_text(
                    hdc,
                    self.font_small,
                    self.theme.muted,
                    &format!("+{} more · see Position", hidden + 1),
                    &more_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                break;
            }
            let dev = &devices[i];
            let is_lit = !dev.colors.is_empty();

            // Color chip: what this device is showing, or hollow when it is dark.
            let chip_top = row.top + (row.bottom - row.top - chip_sz) / 2;
            let chip = RECT {
                left: row.left + inset,
                top: chip_top,
                right: row.left + inset + chip_sz,
                bottom: chip_top + chip_sz,
            };
            let chip_radius = self.s(radii::SM);
            if is_lit {
                let bands: Vec<COLORREF> = dev.colors.iter().map(|&c| rgb_to_colorref(c)).collect();
                aa::round_rect(
                    hdc,
                    &chip,
                    chip_radius,
                    aa::Fill::Bands(&bands),
                    Some((self.theme.border, 1)),
                    0,
                );
            } else {
                draw_rounded_outline(hdc, &chip, chip_radius, self.theme.border_strong);
            }

            let state_rc = RECT {
                left: row.right - inset - state_w,
                top: row.top,
                right: row.right - inset,
                bottom: row.bottom,
            };
            draw_text(
                hdc,
                self.font_small,
                if dev.state == DeviceState::Override {
                    self.theme.text
                } else {
                    self.theme.muted
                },
                dev.state.label(),
                &state_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );

            let text_l = chip.right + text_gap;
            let text_r = state_rc.left - self.s(LABEL_GAP);
            let name_col = if is_lit {
                self.theme.text
            } else {
                self.theme.muted
            };
            if two_line {
                let name_h = self.s(20);
                let detail_h = self.s(16);
                let block_top = row.top + (row.bottom - row.top - name_h - detail_h) / 2;
                let name_rc = RECT {
                    left: text_l,
                    top: block_top,
                    right: text_r,
                    bottom: block_top + name_h,
                };
                draw_text(
                    hdc,
                    self.font_regular,
                    name_col,
                    &dev.name,
                    &name_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                let detail_rc = RECT {
                    left: text_l,
                    top: name_rc.bottom,
                    right: text_r,
                    bottom: name_rc.bottom + detail_h,
                };
                draw_text(
                    hdc,
                    self.font_small,
                    self.theme.muted,
                    &dev.detail,
                    &detail_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            } else {
                let name_w = self.s(132).min((text_r - text_l) / 2);
                let name_rc = RECT {
                    left: text_l,
                    top: row.top,
                    right: text_l + name_w,
                    bottom: row.bottom,
                };
                draw_text(
                    hdc,
                    self.font_regular,
                    name_col,
                    &dev.name,
                    &name_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                let detail_rc = RECT {
                    left: name_rc.right + self.s(LABEL_GAP),
                    top: row.top,
                    right: text_r,
                    bottom: row.bottom,
                };
                draw_text(
                    hdc,
                    self.font_small,
                    self.theme.muted,
                    &dev.detail,
                    &detail_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            }
        }
        DeleteObject(rule_br as _);

        // With only a few devices the card has room to say what a row does.
        if hidden == 0 {
            if let Some(last) = rects.last() {
                let hint_top = last.bottom + self.s(space::XS);
                if panel.bottom - self.s(space::SM) - hint_top >= self.s(18) {
                    let sep = RECT {
                        left: panel.left + inset,
                        top: last.bottom,
                        right: panel.right - inset,
                        bottom: last.bottom + 1,
                    };
                    let sep_br = CreateSolidBrush(self.theme.hairline);
                    FillRect(hdc, &sep, sep_br);
                    DeleteObject(sep_br as _);
                    let hint_rc = RECT {
                        left: panel.left + inset,
                        top: hint_top,
                        right: panel.right - inset,
                        bottom: hint_top + self.s(18),
                    };
                    draw_text(
                        hdc,
                        self.font_small,
                        self.theme.muted,
                        "Click a device to place it or change its override",
                        &hint_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }
            }
        }
    }

    unsafe fn paint_status_footer(&self, hdc: HDC) {
        let mut bar = self.status_bar_rect;
        // Quit sits in the footer beside Apply & Save on every tab.
        if let Some(quit_x) = self.quit_footer_x {
            bar.right = bar.right.min(quit_x - self.s(12));
        }
        // Elevated status pill on the shared footer for crisp legibility over the backdrop.
        draw_elevated_frosted_box(
            hdc,
            &bar,
            self.s(radii::MD),
            self.theme.surface,
            self.theme.card_alpha,
            self.theme.hairline,
            self.theme.dark,
        );
        let status_col = if self.status_is_error {
            self.theme.warning_text
        } else {
            self.theme.text
        };
        let status_txt_rc = RECT {
            left: bar.left + self.s(FIELD_TEXT_INSET),
            top: bar.top,
            right: bar.right - self.s(FIELD_TEXT_INSET),
            bottom: bar.bottom,
        };
        draw_text(
            hdc,
            self.font_small,
            status_col,
            &self.status_line,
            &status_txt_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }

    unsafe fn paint_position_tab(&self, hdc: HDC) {

        // Top toolbar label ("Sweep") + concise usage tip aligned with pos_sweep_combo
        let sweep_rc = ctrl_client_rect(self.pos_sweep_combo);
        let dir_lbl = RECT {
            left: self.pos_toolbar_rect.left,
            top: sweep_rc.top,
            right: sweep_rc.left - self.s(LABEL_GAP),
            bottom: sweep_rc.bottom,
        };
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "Sweep",
            &dir_lbl,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // ==================== 2D Side-View PC Tower Case Canvas ====================
        let cr = self.pos_canvas_rect;
        draw_elevated_frosted_box(
            hdc,
            &cr,
            self.s(radii::XL),
            self.theme.surface,
            self.theme.card_alpha.saturating_add(10),
            self.theme.border,
            self.theme.dark,
        );

        let saved = SaveDC(hdc);
        IntersectClipRect(
            hdc,
            cr.left + self.s(2),
            cr.top + self.s(2),
            cr.right - self.s(2),
            cr.bottom - self.s(2),
        );

        // Draw detailed 2D side-view mid-tower PC chassis (outer shell, feet, top vents,
        // front intake mesh, rear I/O + PCIe brackets, PSU shroud, cable grommets, motherboard)
        draw_pc_case_backdrop(hdc, &cr, &self.theme, self.dpi);

        // Subtle snap-assist crosshairs while dragging a component
        if matches!(self.drag, DragTarget::LayoutItem) {
            if let Some(sel) = self.config.layout.item(&self.selected_layout_id) {
                let (scx, scy) = self.layout_item_center(sel);
                let snap_col = blend_colorref(self.theme.surface, self.theme.accent, 0.35);
                let sp = CreatePen(PS_SOLID, 1, snap_col);
                let old_sp = SelectObject(hdc, sp as _);
                MoveToEx(hdc, scx, cr.top + self.s(20), null_mut());
                LineTo(hdc, scx, cr.bottom - self.s(20));
                MoveToEx(hdc, cr.left + self.s(36), scy, null_mut());
                LineTo(hdc, cr.right - self.s(36), scy);
                SelectObject(hdc, old_sp);
                DeleteObject(sp as _);
            }
        }

        // Case wall orientation cues tightly hugging the centered mid-tower chassis
        let case_rc = pc_case_outer_rect(&cr, self.dpi);

        // Usage tip in the canvas's top-left corner, level with the sweep indicator opposite.
        let tip_rc = RECT {
            left: cr.left + self.s(space::MD),
            top: cr.top + self.s(2),
            right: case_rc.left + (case_rc.right - case_rc.left) / 2 - self.s(space::XL),
            bottom: cr.top + self.s(18),
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "Drag to place · Add hub fans",
            &tip_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let top_cue = RECT {
            left: case_rc.left,
            top: cr.top + self.s(2),
            right: case_rc.right,
            bottom: case_rc.top - self.s(1),
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "TOP",
            &top_cue,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        let bot_cue = RECT {
            left: case_rc.left,
            top: case_rc.bottom + self.s(5),
            right: case_rc.right,
            bottom: cr.bottom - self.s(1),
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "BOTTOM",
            &bot_cue,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        let rear_cue = RECT {
            left: (case_rc.left - self.s(46)).max(cr.left + self.s(4)),
            top: case_rc.top,
            right: case_rc.left - self.s(8),
            bottom: case_rc.bottom,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "REAR",
            &rear_cue,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );
        let front_cue = RECT {
            left: case_rc.right + self.s(8),
            top: case_rc.top,
            right: (case_rc.right + self.s(54)).min(cr.right - self.s(4)),
            bottom: case_rc.bottom,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "FRONT",
            &front_cue,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Subtle sweep direction indicator + palette preview strip in top-right of canvas
        let dir = self.config.layout.sweep_direction;
        let preview_pal = self.config.colors_for_mode(if matches!(
            self.config.mode,
            HardwareMode::Wave | HardwareMode::Sweep
        ) {
            self.config.mode
        } else {
            HardwareMode::Wave
        });
        let bar_w = self.s(54);
        let bar_h = self.s(5);
        let bar_x = cr.right - self.s(10) - bar_w;
        let bar_y = cr.top + self.s(7);
        let segs = 12i32;
        for i in 0..segs {
            let t = i as f32 / (segs - 1) as f32;
            let sample_t = match dir {
                SweepDirection::RightToLeft | SweepDirection::BottomToTop => 1.0 - t,
                _ => t,
            };
            let c = sample_spatial_wave_color(&preview_pal, sample_t, 0.25);
            let seg_rc = RECT {
                left: bar_x + (bar_w * i) / segs,
                top: bar_y,
                right: bar_x + (bar_w * (i + 1)) / segs + 1,
                bottom: bar_y + bar_h,
            };
            let br = CreateSolidBrush(rgb_to_colorref(c));
            FillRect(hdc, &seg_rc, br);
            DeleteObject(br as _);
        }
        let glyph = self.s(11);
        let glyph_rc = RECT {
            left: bar_x - self.s(6) - glyph,
            top: bar_y + bar_h / 2 - glyph / 2,
            right: bar_x - self.s(6),
            bottom: bar_y + bar_h / 2 - glyph / 2 + glyph,
        };
        draw_sweep_glyph(hdc, &glyph_rc, dir, self.theme.accent);

        // Draw draggable PC devices on the 2D canvas (selected item last so it renders on top)
        let mut visible = self.visible_layout_items();
        if visible.is_empty() {
            let empty_rc = RECT {
                left: case_rc.left + self.s(16),
                top: case_rc.top + (case_rc.bottom - case_rc.top) / 2 - self.s(28),
                right: case_rc.right - self.s(16),
                bottom: case_rc.top + (case_rc.bottom - case_rc.top) / 2 + self.s(28),
            };
            draw_text(
                hdc,
                self.font_bold,
                self.theme.text,
                "No RGB headers detected",
                &empty_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            let empty_hint = RECT {
                left: empty_rc.left,
                top: empty_rc.bottom - self.s(4),
                right: empty_rc.right,
                bottom: empty_rc.bottom + self.s(22),
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                "Open Settings › Re-scan Hardware",
                &empty_hint,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
        if let Some(pos) = visible.iter().position(|it| it.id == self.selected_layout_id) {
            let sel = visible.remove(pos);
            visible.push(sel);
        }
        for item in visible {
            let rc = self.layout_item_rect(item);
            let selected = item.id == self.selected_layout_id;
            let active = self.layout_item_is_active(&item.id);
            let override_col = self.layout_item_override_color(&item.id);
            let name = self.layout_item_display_name(&item.id);

            // Soft ambient RGB glow halo cast onto the 2D PC case interior behind each active component
            if active && self.config.power_on {
                let glow_col = if let Some(ov) = override_col {
                    rgb_to_colorref(ov)
                } else {
                    let st = sample_item_center_t(item, dir);
                    rgb_to_colorref(sample_spatial_wave_color(&preview_pal, st, 0.25))
                };
                draw_soft_glow_ellipse(hdc, &rc, glow_col, self.theme.dark, selected);
            }

            let node_fill = if selected {
                self.theme.surface_alt
            } else {
                self.theme.bg
            };
            let node_border = if selected {
                self.theme.accent
            } else {
                self.theme.border
            };
            draw_frosted_box(
                hdc,
                &rc,
                self.s(radii::MD),
                node_fill,
                if selected { 236 } else { 214 },
                node_border,
            );
            if selected {
                let gap = 2;
                let inner = RECT {
                    left: rc.left + gap,
                    top: rc.top + gap,
                    right: rc.right - gap,
                    bottom: rc.bottom - gap,
                };
                // Concentric: outer MD, inner = MD - gap
                draw_rounded_outline(
                    hdc,
                    &inner,
                    self.s(radii::concentric(radii::MD, -gap)),
                    self.theme.border_strong,
                );
            }

            let sample_node_color = |led_idx: usize, count: usize| -> COLORREF {
                if !active {
                    return self.theme.border;
                }
                if let Some(ov) = override_col {
                    return rgb_to_colorref(ov);
                }
                let st = if count <= 1 {
                    sample_item_center_t(item, dir)
                } else {
                    sample_item_led_t(item, led_idx, count, dir)
                };
                rgb_to_colorref(sample_spatial_wave_color(&preview_pal, st, 0.25))
            };

            let sample_fan_color = |fan_idx: usize| -> COLORREF {
                if !active {
                    return self.theme.border;
                }
                if let Some(ov) = override_col {
                    return rgb_to_colorref(ov);
                }
                let st = sample_fan_center_t(item, fan_idx, dir);
                rgb_to_colorref(sample_spatial_wave_color(&preview_pal, st, 0.25))
            };

            let cx = (rc.left + rc.right) / 2;
            let vertical = item.is_vertical();
            let lbl_h = self.s(14);
            let lbl_rc = RECT {
                left: rc.left + self.s(3),
                top: (rc.bottom - lbl_h - self.s(1)).max(rc.top + self.s(2)),
                right: rc.right - self.s(3),
                bottom: rc.bottom - self.s(1),
            };
            // A hub fan's full name ("Hub 1 (5V ARGB 1)") is wider than its tile. The inspector
            // shows it in full, so the tile drops the header rather than ending in an ellipsis.
            let name = if item.is_hub_fan()
                && measure_text_width(self.font_small, &name) > lbl_rc.right - lbl_rc.left
            {
                name.split(" (").next().unwrap_or_default().to_string()
            } else {
                name
            };
            let body_l = rc.left + self.s(5);
            let body_r = (rc.right - self.s(5)).max(body_l + self.s(8));
            let body_t = rc.top + self.s(4);
            let body_b = (lbl_rc.top - self.s(1)).max(body_t + self.s(8));
            let body_w = (body_r - body_l).max(6);
            let body_h = (body_b - body_t).max(6);

            match item.kind {
                LayoutItemKind::Fan => {
                    let fans = item.effective_fan_count() as usize;
                    let (ax, ay) = item.effective_axis();
                    if fans <= 1 {
                        let r = ((body_w.min(body_h)) / 2 - self.s(1)).max(self.s(5));
                        let fcy = (body_t + body_b) / 2;
                        let col = sample_fan_color(0);
                        draw_fan_blades_symbol(
                            hdc,
                            cx,
                            fcy,
                            r,
                            col,
                            node_fill,
                            self.theme.muted,
                            self.s(2).max(1),
                        );

                        let dx = cx + (ax * (r as f32)).round() as i32;
                        let dy = fcy + (ay * (r as f32)).round() as i32;
                        let dot_r = self.s(2).max(2);
                        fill_dot(hdc, dx - dot_r, dy - dot_r, dx + dot_r, dy + dot_r, self.theme.accent);
                    } else if !vertical {
                        let slot_w = (body_w as f32) / (fans as f32);
                        let r = ((slot_w.min(body_h as f32) * 0.5) - self.s(2) as f32)
                            .round()
                            .max(self.s(4) as f32) as i32;
                        let fcy = (body_t + body_b) / 2;
                        for i in 0..fans {
                            let draw_i = if ax < 0.0 { fans - 1 - i } else { i };
                            let fx = body_l + ((i as f32 + 0.5) * slot_w).round() as i32;
                            let col = sample_fan_color(draw_i);
                            draw_fan_blades_symbol(
                                hdc,
                                fx,
                                fcy,
                                r,
                                col,
                                node_fill,
                                self.theme.muted,
                                self.s(2).max(1),
                            );
                        }
                        let first_x = if ax < 0.0 {
                            body_r - self.s(3)
                        } else {
                            body_l + self.s(3)
                        };
                        let dot_r = self.s(2).max(2);
                        fill_dot(hdc, first_x - dot_r, body_t + self.s(2) - dot_r, first_x + dot_r, body_t + self.s(2) + dot_r, self.theme.accent);
                    } else {
                        let slot_h = (body_h as f32) / (fans as f32);
                        let r = ((slot_h.min(body_w as f32) * 0.5) - self.s(2) as f32)
                            .round()
                            .max(self.s(4) as f32) as i32;
                        for i in 0..fans {
                            let draw_i = if ay < 0.0 { fans - 1 - i } else { i };
                            let fy = body_t + ((i as f32 + 0.5) * slot_h).round() as i32;
                            let col = sample_fan_color(draw_i);
                            draw_fan_blades_symbol(
                                hdc,
                                cx,
                                fy,
                                r,
                                col,
                                node_fill,
                                self.theme.muted,
                                self.s(2).max(1),
                            );
                        }
                        let first_y = if ay < 0.0 {
                            body_b - self.s(3)
                        } else {
                            body_t + self.s(3)
                        };
                        let dot_r = self.s(2).max(2);
                        fill_dot(hdc, body_l + self.s(2) - dot_r, first_y - dot_r, body_l + self.s(2) + dot_r, first_y + dot_r, self.theme.accent);
                    }

                    let fan_lbl = if fans > 1 {
                        format!("{name} ({fans})")
                    } else {
                        name
                    };
                    draw_text(
                        hdc,
                        self.font_small,
                        if active { self.theme.text } else { self.theme.muted },
                        &fan_lbl,
                        &lbl_rc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }
                LayoutItemKind::Aio => {
                    let fans = item.effective_fan_count() as usize;
                    let (ax, ay) = item.effective_axis();
                    if fans <= 1 {
                        // AIO CPU Waterblock: chamfered pump block + mounting corner screws
                        // + twin braided coolant hoses + glowing water-drop/diamond core
                        let side = (body_w.min(body_h) - self.s(2)).max(self.s(14));
                        let fcy = (body_t + body_b) / 2;
                        let blk = RECT {
                            left: cx - side / 2,
                            top: fcy - side / 2,
                            right: cx + side / 2,
                            bottom: fcy + side / 2,
                        };
                        draw_rounded_box(
                            hdc,
                            &blk,
                            self.s(5),
                            self.theme.surface,
                            self.theme.muted,
                        );

                        // Twin curved/angled coolant hoses exiting top-right of waterblock
                        let hose_w = self.s(2).max(1);
                        let h_off = (side / 5).max(self.s(2));
                        let h_out = self.s(6).min(((body_r - blk.right) + self.s(3)).max(self.s(3)));
                        for (from_y, to_y) in [
                            (fcy - h_off, fcy - h_off - self.s(2)),
                            (fcy + h_off, fcy + h_off - self.s(1)),
                        ] {
                            aa::polyline(
                                hdc,
                                &[(blk.right - 1, from_y), (blk.right + h_out, to_y)],
                                hose_w,
                                self.theme.muted,
                            );
                        }

                        // 4 corner mounting bracket screws
                        let sc_r = self.s(1).max(1);
                        let sc_in = self.s(3).min(side / 5).max(2);
                        let sc_br = CreateSolidBrush(self.theme.muted);
                        for (sx, sy) in [
                            (blk.left + sc_in, blk.top + sc_in),
                            (blk.right - sc_in, blk.top + sc_in),
                            (blk.left + sc_in, blk.bottom - sc_in),
                            (blk.right - sc_in, blk.bottom - sc_in),
                        ] {
                            let srect = RECT {
                                left: sx - sc_r,
                                top: sy - sc_r,
                                right: sx + sc_r,
                                bottom: sy + sc_r,
                            };
                            FillRect(hdc, &srect, sc_br);
                        }
                        DeleteObject(sc_br as _);

                        // Glowing diamond waterblock frame + water droplet core
                        let col = sample_fan_color(0);
                        let dr = (side / 2 - self.s(4)).max(self.s(4));
                        aa::polyline(
                            hdc,
                            &[(cx, fcy - dr), (cx + dr, fcy), (cx, fcy + dr), (cx - dr, fcy), (cx, fcy - dr)],
                            self.s(2).max(1),
                            col,
                        );

                        // Water droplet symbol inside diamond (teardrop apex + lower bowl)
                        let drop_r = (dr / 3).max(self.s(2));
                        fill_dot(hdc, cx - drop_r, fcy - drop_r / 2, cx + drop_r, fcy + drop_r + drop_r / 2, col);
                        aa::polyline(
                            hdc,
                            &[
                                (cx - drop_r, fcy + drop_r / 3),
                                (cx, fcy - drop_r - self.s(1)),
                                (cx + drop_r, fcy + drop_r / 3),
                            ],
                            1,
                            col,
                        );
                    } else {
                        // Multi-fan AIO Radiator: ribbed radiator core with end-tanks,
                        // cooling fin ticks, twin coolant hoses, and mounted bladed fans
                        let rad_rc = RECT {
                            left: body_l,
                            top: body_t,
                            right: body_r,
                            bottom: body_b,
                        };
                        draw_rounded_box(
                            hdc,
                            &rad_rc,
                            self.s(3),
                            self.theme.surface,
                            self.theme.muted,
                        );

                        // Subtle radiator fin lines across background
                        let fin_pen = CreatePen(PS_SOLID, 1, self.theme.border);
                        let old_fp = SelectObject(hdc, fin_pen as _);
                        if !vertical {
                            let step = self.s(4).max(3);
                            let mut fy = rad_rc.top + self.s(3);
                            while fy < rad_rc.bottom - self.s(2) {
                                MoveToEx(hdc, rad_rc.left + self.s(3), fy, null_mut());
                                LineTo(hdc, rad_rc.right - self.s(3), fy);
                                fy += step;
                            }
                            // End-tank caps & dual hose fittings on left end-tank
                            let tank_w = self.s(5).max(3);
                            let tank_br = CreateSolidBrush(self.theme.border);
                            let lt = RECT {
                                left: rad_rc.left + 1,
                                top: rad_rc.top + 1,
                                right: rad_rc.left + tank_w,
                                bottom: rad_rc.bottom - 1,
                            };
                            let rt = RECT {
                                left: rad_rc.right - tank_w,
                                top: rad_rc.top + 1,
                                right: rad_rc.right - 1,
                                bottom: rad_rc.bottom - 1,
                            };
                            FillRect(hdc, &lt, tank_br);
                            FillRect(hdc, &rt, tank_br);
                            DeleteObject(tank_br as _);

                            let in_l = rad_rc.left + tank_w + self.s(2);
                            let in_r = (rad_rc.right - tank_w - self.s(2)).max(in_l + 4);
                            let in_w = (in_r - in_l).max(4);
                            let in_h = (rad_rc.bottom - rad_rc.top - self.s(4)).max(4);
                            let slot_w = (in_w as f32) / (fans as f32);
                            let r = ((slot_w.min(in_h as f32) * 0.5) - self.s(1) as f32)
                                .round()
                                .max(self.s(4) as f32) as i32;
                            let fcy = (rad_rc.top + rad_rc.bottom) / 2;
                            for i in 0..fans {
                                let draw_i = if ax < 0.0 { fans - 1 - i } else { i };
                                let fx = in_l + ((i as f32 + 0.5) * slot_w).round() as i32;
                                let col = sample_fan_color(draw_i);
                                draw_fan_blades_symbol(
                                    hdc,
                                    fx,
                                    fcy,
                                    r,
                                    col,
                                    node_fill,
                                    self.theme.muted,
                                    self.s(2).max(1),
                                );
                            }
                        } else {
                            let step = self.s(4).max(3);
                            let mut fx = rad_rc.left + self.s(3);
                            while fx < rad_rc.right - self.s(2) {
                                MoveToEx(hdc, fx, rad_rc.top + self.s(3), null_mut());
                                LineTo(hdc, fx, rad_rc.bottom - self.s(3));
                                fx += step;
                            }
                            let tank_h = self.s(5).max(3);
                            let tank_br = CreateSolidBrush(self.theme.border);
                            let tt = RECT {
                                left: rad_rc.left + 1,
                                top: rad_rc.top + 1,
                                right: rad_rc.right - 1,
                                bottom: rad_rc.top + tank_h,
                            };
                            let bt = RECT {
                                left: rad_rc.left + 1,
                                top: rad_rc.bottom - tank_h,
                                right: rad_rc.right - 1,
                                bottom: rad_rc.bottom - 1,
                            };
                            FillRect(hdc, &tt, tank_br);
                            FillRect(hdc, &bt, tank_br);
                            DeleteObject(tank_br as _);

                            let in_t = rad_rc.top + tank_h + self.s(2);
                            let in_b = (rad_rc.bottom - tank_h - self.s(2)).max(in_t + 4);
                            let in_h = (in_b - in_t).max(4);
                            let in_w = (rad_rc.right - rad_rc.left - self.s(4)).max(4);
                            let slot_h = (in_h as f32) / (fans as f32);
                            let r = ((slot_h.min(in_w as f32) * 0.5) - self.s(1) as f32)
                                .round()
                                .max(self.s(4) as f32) as i32;
                            for i in 0..fans {
                                let draw_i = if ay < 0.0 { fans - 1 - i } else { i };
                                let fy = in_t + ((i as f32 + 0.5) * slot_h).round() as i32;
                                let col = sample_fan_color(draw_i);
                                draw_fan_blades_symbol(
                                    hdc,
                                    cx,
                                    fy,
                                    r,
                                    col,
                                    node_fill,
                                    self.theme.muted,
                                    self.s(2).max(1),
                                );
                            }
                        }
                        SelectObject(hdc, old_fp);
                        DeleteObject(fin_pen as _);

                        // Accent coolant tube badge on tank corner
                        let tube_pen = CreatePen(PS_SOLID, self.s(2).max(1), self.theme.accent);
                        let old_tp = SelectObject(hdc, tube_pen as _);
                        if !vertical {
                            MoveToEx(hdc, rad_rc.left + self.s(2), rad_rc.bottom, null_mut());
                            LineTo(hdc, rad_rc.left + self.s(2), rad_rc.bottom + self.s(3));
                            MoveToEx(hdc, rad_rc.left + self.s(6), rad_rc.bottom, null_mut());
                            LineTo(hdc, rad_rc.left + self.s(6), rad_rc.bottom + self.s(3));
                        } else {
                            MoveToEx(hdc, rad_rc.right, rad_rc.top + self.s(2), null_mut());
                            LineTo(hdc, rad_rc.right + self.s(3), rad_rc.top + self.s(2));
                            MoveToEx(hdc, rad_rc.right, rad_rc.top + self.s(6), null_mut());
                            LineTo(hdc, rad_rc.right + self.s(3), rad_rc.top + self.s(6));
                        }
                        SelectObject(hdc, old_tp);
                        DeleteObject(tube_pen as _);
                    }

                    let aio_lbl = if fans > 1 {
                        format!("{name} · AIO {fans}x")
                    } else {
                        format!("{name} · AIO")
                    };
                    draw_text(
                        hdc,
                        self.font_small,
                        if active { self.theme.text } else { self.theme.muted },
                        &aio_lbl,
                        &lbl_rc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }
                LayoutItemKind::Strip => {
                    // LED Light Strip: PCB ribbon track + square SMD LED chips + 3-pin plug end
                    if !vertical {
                        let ribbon_h = (body_h * 55 / 100).clamp(self.s(6), self.s(14));
                        let mid_y = (body_t + body_b) / 2;
                        let plug_w = self.s(5).max(3);
                        let flipped = item.effective_axis().0 < 0.0;
                        let track_l = if flipped { body_l + self.s(2) } else { body_l + plug_w + self.s(2) };
                        let track_r = if flipped { (body_r - plug_w - self.s(2)).max(track_l + 6) } else { (body_r - self.s(2)).max(track_l + 6) };
                        let track_rc = RECT {
                            left: track_l,
                            top: mid_y - ribbon_h / 2,
                            right: track_r,
                            bottom: mid_y + ribbon_h / 2,
                        };
                        draw_rounded_box(hdc, &track_rc, self.s(2), self.theme.surface, self.theme.muted);

                        // 3-pin connector plug block at LED-0 start end
                        let plug_rc = RECT {
                            left: if flipped { track_r } else { track_l - plug_w },
                            top: mid_y - ribbon_h / 2 - self.s(1),
                            right: if flipped { track_r + plug_w } else { track_l },
                            bottom: mid_y + ribbon_h / 2 + self.s(1),
                        };
                        let plug_br = CreateSolidBrush(self.theme.accent);
                        FillRect(hdc, &plug_rc, plug_br);
                        DeleteObject(plug_br as _);

                        let track_w = (track_r - track_l).max(6);
                        let chip_count = ((track_w / self.s(12).max(1)) as usize).clamp(4, 16);
                        let chip_sz = (ribbon_h - self.s(3)).clamp(self.s(3), self.s(8));
                        let x0 = track_l + chip_sz / 2 + self.s(3);
                        let x1 = (track_r - chip_sz / 2 - self.s(3)).max(x0 + 1);
                        for i in 0..chip_count {
                            let frac = i as f32 / (chip_count - 1) as f32;
                            let draw_i = if flipped { chip_count - 1 - i } else { i };
                            let px = x0 + ((x1 - x0) as f32 * frac).round() as i32;
                            let chip_rc = RECT {
                                left: px - chip_sz / 2,
                                top: mid_y - chip_sz / 2,
                                right: px + chip_sz / 2 + 1,
                                bottom: mid_y + chip_sz / 2 + 1,
                            };
                            let br = CreateSolidBrush(sample_node_color(draw_i, chip_count));
                            FillRect(hdc, &chip_rc, br);
                            DeleteObject(br as _);
                        }
                    } else {
                        let ribbon_w = (body_w * 45 / 100).clamp(self.s(6), self.s(14));
                        let plug_h = self.s(5).max(3);
                        let flipped = item.effective_axis().1 < 0.0;
                        let track_t = if flipped { body_t + self.s(1) } else { body_t + plug_h + self.s(1) };
                        let track_b = if flipped { (body_b - plug_h - self.s(1)).max(track_t + 6) } else { (body_b - self.s(1)).max(track_t + 6) };
                        let track_rc = RECT {
                            left: cx - ribbon_w / 2,
                            top: track_t,
                            right: cx + ribbon_w / 2,
                            bottom: track_b,
                        };
                        draw_rounded_box(hdc, &track_rc, self.s(2), self.theme.surface, self.theme.muted);

                        let plug_rc = RECT {
                            left: cx - ribbon_w / 2 - self.s(1),
                            top: if flipped { track_b } else { track_t - plug_h },
                            right: cx + ribbon_w / 2 + self.s(1),
                            bottom: if flipped { track_b + plug_h } else { track_t },
                        };
                        let plug_br = CreateSolidBrush(self.theme.accent);
                        FillRect(hdc, &plug_rc, plug_br);
                        DeleteObject(plug_br as _);

                        let track_h = (track_b - track_t).max(6);
                        let chip_count = ((track_h / self.s(11).max(1)) as usize).clamp(4, 16);
                        let chip_sz = (ribbon_w - self.s(3)).clamp(self.s(3), self.s(8));
                        let y0 = track_t + chip_sz / 2 + self.s(3);
                        let y1 = (track_b - chip_sz / 2 - self.s(3)).max(y0 + 1);
                        for i in 0..chip_count {
                            let frac = i as f32 / (chip_count - 1) as f32;
                            let draw_i = if flipped { chip_count - 1 - i } else { i };
                            let py = y0 + ((y1 - y0) as f32 * frac).round() as i32;
                            let chip_rc = RECT {
                                left: cx - chip_sz / 2,
                                top: py - chip_sz / 2,
                                right: cx + chip_sz / 2 + 1,
                                bottom: py + chip_sz / 2 + 1,
                            };
                            let br = CreateSolidBrush(sample_node_color(draw_i, chip_count));
                            FillRect(hdc, &chip_rc, br);
                            DeleteObject(br as _);
                        }
                    }
                    draw_text(
                        hdc,
                        self.font_small,
                        if active { self.theme.text } else { self.theme.muted },
                        &name,
                        &lbl_rc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }
                LayoutItemKind::Ram => {
                    // Memory DIMM sticks: heatspreader body + RGB diffuser spine + PCB notch teeth
                    let pin_col = rgb_to_colorref(Rgb::new(212, 168, 72));
                    let pin_br = CreateSolidBrush(pin_col);
                    let spreader_br = CreateSolidBrush(self.theme.border);
                    if vertical {
                        let sticks = if body_w >= self.s(44) { 4usize } else { 2usize };
                        let slot_w = (body_w as f32) / (sticks as f32);
                        let stick_w = ((slot_w * 0.68).round() as i32).clamp(self.s(5), self.s(12));
                        let diff_w = (stick_w / 2).max(self.s(2));
                        for i in 0..sticks {
                            let sx = body_l + ((i as f32 + 0.5) * slot_w).round() as i32;
                            let stick_rc = RECT {
                                left: sx - stick_w / 2,
                                top: body_t + self.s(1),
                                right: sx + stick_w / 2,
                                bottom: body_b - self.s(1),
                            };
                            FillRect(hdc, &stick_rc, spreader_br);
                            // Glowing RGB diffuser spine along left half of DIMM
                            let diff_rc = RECT {
                                left: stick_rc.left,
                                top: stick_rc.top,
                                right: stick_rc.left + diff_w,
                                bottom: stick_rc.bottom,
                            };
                            let col = sample_node_color(i, sticks);
                            let cbr = CreateSolidBrush(col);
                            FillRect(hdc, &diff_rc, cbr);
                            DeleteObject(cbr as _);
                            // Gold PCB contact edge with center key notch
                            let notch_y = (stick_rc.top + stick_rc.bottom) / 2;
                            let top_pins = RECT {
                                left: stick_rc.right - self.s(2).max(1),
                                top: stick_rc.top + self.s(2),
                                right: stick_rc.right,
                                bottom: (notch_y - self.s(2)).max(stick_rc.top + 3),
                            };
                            let bot_pins = RECT {
                                left: stick_rc.right - self.s(2).max(1),
                                top: (notch_y + self.s(2)).min(stick_rc.bottom - 3),
                                right: stick_rc.right,
                                bottom: stick_rc.bottom - self.s(2),
                            };
                            FillRect(hdc, &top_pins, pin_br);
                            FillRect(hdc, &bot_pins, pin_br);
                        }
                    } else {
                        let sticks = if body_h >= self.s(36) { 4usize } else { 2usize };
                        let slot_h = (body_h as f32) / (sticks as f32);
                        let stick_h = ((slot_h * 0.68).round() as i32).clamp(self.s(4), self.s(10));
                        let diff_h = (stick_h / 2).max(self.s(2));
                        for i in 0..sticks {
                            let sy = body_t + ((i as f32 + 0.5) * slot_h).round() as i32;
                            let stick_rc = RECT {
                                left: body_l + self.s(2),
                                top: sy - stick_h / 2,
                                right: body_r - self.s(2),
                                bottom: sy + stick_h / 2,
                            };
                            FillRect(hdc, &stick_rc, spreader_br);
                            let diff_rc = RECT {
                                left: stick_rc.left,
                                top: stick_rc.top,
                                right: stick_rc.right,
                                bottom: stick_rc.top + diff_h,
                            };
                            let col = sample_node_color(i, sticks);
                            let cbr = CreateSolidBrush(col);
                            FillRect(hdc, &diff_rc, cbr);
                            DeleteObject(cbr as _);
                            let notch_x = (stick_rc.left + stick_rc.right) / 2;
                            let l_pins = RECT {
                                left: stick_rc.left + self.s(2),
                                top: stick_rc.bottom - self.s(2).max(1),
                                right: (notch_x - self.s(2)).max(stick_rc.left + 3),
                                bottom: stick_rc.bottom,
                            };
                            let r_pins = RECT {
                                left: (notch_x + self.s(2)).min(stick_rc.right - 3),
                                top: stick_rc.bottom - self.s(2).max(1),
                                right: stick_rc.right - self.s(2),
                                bottom: stick_rc.bottom,
                            };
                            FillRect(hdc, &l_pins, pin_br);
                            FillRect(hdc, &r_pins, pin_br);
                        }
                    }
                    DeleteObject(pin_br as _);
                    DeleteObject(spreader_br as _);
                    draw_text(
                        hdc,
                        self.font_small,
                        if active { self.theme.text } else { self.theme.muted },
                        &name,
                        &lbl_rc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }
                LayoutItemKind::Gpu => {
                    // Graphics card silhouette: rear I/O bracket + shroud + twin/triple fan rings
                    // + prominent 6-zone RGB edge strip + bottom PCIe finger tab
                    let segs = 6usize;
                    if !vertical {
                        let io_w = self.s(4).max(2);
                        let card_l = body_l + io_w;
                        let card_r = (body_r - self.s(2)).max(card_l + 10);
                        let card_t = body_t + self.s(1);
                        let card_b = (body_b - self.s(3)).max(card_t + 8);
                        let card_rc = RECT {
                            left: card_l,
                            top: card_t,
                            right: card_r,
                            bottom: card_b,
                        };
                        draw_rounded_box(hdc, &card_rc, self.s(3), self.theme.surface, self.theme.muted);

                        // L-shaped rear I/O metal bracket
                        let brk_pen = CreatePen(PS_SOLID, self.s(2).max(1), self.theme.muted);
                        let old_bp = SelectObject(hdc, brk_pen as _);
                        MoveToEx(hdc, body_l, card_t - self.s(1), null_mut());
                        LineTo(hdc, card_l, card_t - self.s(1));
                        LineTo(hdc, card_l, card_b + self.s(2));
                        SelectObject(hdc, old_bp);
                        DeleteObject(brk_pen as _);

                        // Bottom gold PCIe edge tab
                        let pcie_rc = RECT {
                            left: card_l + self.s(8),
                            top: card_b,
                            right: (card_l + (card_r - card_l) * 55 / 100).max(card_l + self.s(16)),
                            bottom: card_b + self.s(3).max(2),
                        };
                        let pcie_br = CreateSolidBrush(rgb_to_colorref(Rgb::new(212, 168, 72)));
                        FillRect(hdc, &pcie_rc, pcie_br);
                        DeleteObject(pcie_br as _);

                        // 6-zone RGB light bar along top edge of card
                        let bar_h = ((card_b - card_t) * 38 / 100).clamp(self.s(4), self.s(10));
                        let bar_l = card_l + self.s(3);
                        let bar_r = (card_r - self.s(3)).max(bar_l + 6);
                        let bar_t = card_t + self.s(2);
                        let bar_b = bar_t + bar_h;
                        let total_w = (bar_r - bar_l).max(6);
                        for i in 0..segs {
                            let draw_i = if item.effective_axis().0 < 0.0 {
                                segs - 1 - i
                            } else {
                                i
                            };
                            let seg_rc = RECT {
                                left: bar_l + (total_w * i as i32) / segs as i32,
                                top: bar_t,
                                right: bar_l + (total_w * (i as i32 + 1)) / segs as i32,
                                bottom: bar_b,
                            };
                            let br = CreateSolidBrush(sample_node_color(draw_i, segs));
                            FillRect(hdc, &seg_rc, br);
                            DeleteObject(br as _);
                        }

                        // Subtle twin/triple shroud fan circles below the RGB bar when tall enough
                        let fan_band_h = card_b - bar_b - self.s(2);
                        if fan_band_h >= self.s(7) {
                            let gpu_fans = if total_w >= self.s(90) { 3 } else { 2 };
                            let fr = (fan_band_h / 2 - 1).min(total_w / (gpu_fans * 2 + 2)).max(self.s(3));
                            let fcy = bar_b + self.s(1) + fan_band_h / 2;
                            for i in 0..gpu_fans {
                                let fx = bar_l + (total_w * (2 * i + 1)) / (2 * gpu_fans);
                                aa::ellipse(
                                    hdc,
                                    fx - fr,
                                    fcy - fr,
                                    fx + fr,
                                    fcy + fr,
                                    Some(self.theme.surface),
                                    Some((self.theme.muted, 1)),
                                );
                            }
                        }

                        let label_txt = if active {
                            name
                        } else {
                            format!("{name} (Off)")
                        };
                        draw_text(
                            hdc,
                            self.font_small,
                            if active { self.theme.text } else { self.theme.muted },
                            &label_txt,
                            &lbl_rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    } else {
                        let io_h = self.s(4).max(2);
                        let card_t = body_t + io_h;
                        let card_b = (body_b - self.s(2)).max(card_t + 10);
                        let card_l = body_l + self.s(2);
                        let card_r = (body_r - self.s(3)).max(card_l + 8);
                        let card_rc = RECT {
                            left: card_l,
                            top: card_t,
                            right: card_r,
                            bottom: card_b,
                        };
                        draw_rounded_box(hdc, &card_rc, self.s(3), self.theme.surface, self.theme.muted);

                        let brk_pen = CreatePen(PS_SOLID, self.s(2).max(1), self.theme.muted);
                        let old_bp = SelectObject(hdc, brk_pen as _);
                        MoveToEx(hdc, card_l - self.s(1), body_t, null_mut());
                        LineTo(hdc, card_l - self.s(1), card_t);
                        LineTo(hdc, card_r + self.s(2), card_t);
                        SelectObject(hdc, old_bp);
                        DeleteObject(brk_pen as _);

                        let bar_w = ((card_r - card_l) * 38 / 100).clamp(self.s(4), self.s(10));
                        let bar_t = card_t + self.s(3);
                        let bar_b = (card_b - self.s(3)).max(bar_t + 6);
                        let bar_l = card_l + self.s(2);
                        let bar_r = bar_l + bar_w;
                        let total_h = (bar_b - bar_t).max(6);
                        for i in 0..segs {
                            let draw_i = if item.effective_axis().1 < 0.0 {
                                segs - 1 - i
                            } else {
                                i
                            };
                            let seg_rc = RECT {
                                left: bar_l,
                                top: bar_t + (total_h * i as i32) / segs as i32,
                                right: bar_r,
                                bottom: bar_t + (total_h * (i as i32 + 1)) / segs as i32,
                            };
                            let br = CreateSolidBrush(sample_node_color(draw_i, segs));
                            FillRect(hdc, &seg_rc, br);
                            DeleteObject(br as _);
                        }
                        draw_text(
                            hdc,
                            self.font_small,
                            if active { self.theme.text } else { self.theme.muted },
                            &name,
                            &lbl_rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }
                }
            }

            // Width (right edge), Height (bottom edge), and Corner resize handles on selected item
            if selected {
                let gbr = CreateSolidBrush(self.theme.accent);
                let cy_mid = (rc.top + rc.bottom) / 2;
                let w_pill_h = ((rc.bottom - rc.top) / 4).clamp(self.s(6), self.s(14));
                let w_pill = RECT {
                    left: rc.right - self.s(4).max(3),
                    top: cy_mid - w_pill_h / 2,
                    right: rc.right,
                    bottom: cy_mid + w_pill_h / 2,
                };
                FillRect(hdc, &w_pill, gbr);

                let cx_mid = (rc.left + rc.right) / 2;
                let h_pill_w = ((rc.right - rc.left) / 4).clamp(self.s(8), self.s(18));
                let h_pill = RECT {
                    left: cx_mid - h_pill_w / 2,
                    top: rc.bottom - self.s(4).max(3),
                    right: cx_mid + h_pill_w / 2,
                    bottom: rc.bottom,
                };
                FillRect(hdc, &h_pill, gbr);

                let gsz = self.s(7).max(5);
                let grip = RECT {
                    left: rc.right - gsz - self.s(1),
                    top: rc.bottom - gsz - self.s(1),
                    right: rc.right - self.s(1),
                    bottom: rc.bottom - self.s(1),
                };
                FillRect(hdc, &grip, gbr);
                DeleteObject(gbr as _);
                aa::polyline(
                    hdc,
                    &[
                        (grip.left + self.s(2), grip.bottom - self.s(2)),
                        (grip.right - self.s(1) - 1, grip.top + self.s(1) + 1),
                    ],
                    1,
                    self.theme.bg,
                );
            }
        }

        RestoreDC(hdc, saved);

        // ==================== Selected Device Inspector Bar (2 contextual rows) ====================
        let tr = self.pos_toolbar_rect;
        draw_frosted_box(
            hdc,
            &tr,
            self.s(radii::LG),
            self.theme.surface,
            self.theme.card_alpha,
            self.theme.border,
        );
        let sel_item = self.config.layout.item(&self.selected_layout_id);
        let sel_name = if self.selected_layout_id.is_empty() {
            if self.visible_layout_items().is_empty() {
                "No devices — Re-scan in Settings".to_string()
            } else {
                "None — click a device".to_string()
            }
        } else {
            self.layout_item_display_name(&self.selected_layout_id)
        };
        let [row1, type_row, row2] = self.pos_insp_rows;
        let (row1_top, row1_bot) = (row1.top, row1.bottom);
        let lbl_gap = self.s(LABEL_GAP);
        let kind_rc = ctrl_client_rect(self.pos_kind_combo);
        // Active Sky Blue indicator dot next to selected device name
        let dot_r = self.s(4).max(3);
        let dot_cx = row1.left + dot_r;
        let dot_cy = (row1_top + row1_bot) / 2;
        fill_dot(hdc, dot_cx - dot_r, dot_cy - dot_r, dot_cx + dot_r, dot_cy + dot_r, self.theme.accent);

        // Only resizable items have the Width/Height readouts the hint refers to.
        let resizable = sel_item.map(|it| !it.is_hub_fan()).unwrap_or(false);
        let hint_w = if resizable {
            measure_text_width(self.font_small, RESIZE_HINT)
        } else {
            0
        };
        let sel_lbl_rc = RECT {
            left: dot_cx + dot_r + lbl_gap,
            top: row1_top,
            right: row1.right - hint_w - if resizable { self.s(space::MD) } else { 0 },
            bottom: row1_bot,
        };
        draw_text(
            hdc,
            self.font_bold,
            self.theme.text,
            &format!("Selected: {sel_name}"),
            &sel_lbl_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        if resizable {
            let resize_hint_rc = RECT {
                left: row1.right - hint_w,
                top: row1_top,
                right: row1.right,
                bottom: row1_bot,
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                RESIZE_HINT,
                &resize_hint_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
        }

        let type_lbl_rc = RECT {
            left: type_row.left,
            top: type_row.top,
            right: kind_rc.left - lbl_gap,
            bottom: type_row.bottom,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "Type",
            &type_lbl_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let (row2_top, row2_bot) = (row2.top, row2.bottom);
        let supports_fans = sel_item
            .map(|it| it.kind.supports_fan_count())
            .unwrap_or(false);
        if supports_fans {
            let fans_rc = ctrl_client_rect(self.pos_fans_combo);
            let fans_lbl_rc = RECT {
                left: row2.left,
                top: row2_top,
                right: fans_rc.left - lbl_gap,
                bottom: row2_bot,
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                "Fans",
                &fans_lbl_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        } else {
            let no_fans_rc = RECT {
                left: row2.left,
                top: row2_top,
                right: row2.left + self.s(132),
                bottom: row2_bot,
            };
            let kind_tag = sel_item
                .map(|it| it.kind.display_name())
                .unwrap_or("Device");
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                &format!("{kind_tag} · Resize W/H"),
                &no_fans_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }

        let is_hub_selected = sel_item.map(|it| it.is_hub_fan()).unwrap_or(false);
        if is_hub_selected {
            let hub_rc = ctrl_client_rect(self.pos_hub_hdr_combo);
            let hub_lbl_rc = RECT {
                left: row2.left + self.s(140),
                top: row2_top,
                right: hub_rc.left - lbl_gap,
                bottom: row2_bot,
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                "Header",
                &hub_lbl_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
        } else {
            let size_lbl_w = self.s(SIZE_LABEL_W);
            let w_dec_rc = ctrl_client_rect(self.pos_w_dec_btn);
            let h_dec_rc = ctrl_client_rect(self.pos_h_dec_btn);
            let w_lbl_rc = RECT {
                left: w_dec_rc.left - lbl_gap - size_lbl_w,
                top: row2_top,
                right: w_dec_rc.left - lbl_gap,
                bottom: row2_bot,
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                "Width",
                &w_lbl_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
            let w_pct = sel_item
                .map(|it| (quantize_scale(it.scale_x) * 100.0).round() as i32)
                .unwrap_or(100);
            draw_text(
                hdc,
                self.font_regular,
                self.theme.accent,
                &format!("{w_pct}%"),
                &self.pos_w_val_rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            let h_lbl_rc = RECT {
                left: h_dec_rc.left - lbl_gap - size_lbl_w,
                top: row2_top,
                right: h_dec_rc.left - lbl_gap,
                bottom: row2_bot,
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                "Height",
                &h_lbl_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
            let h_pct = sel_item
                .map(|it| (quantize_scale(it.scale_y) * 100.0).round() as i32)
                .unwrap_or(100);
            draw_text(
                hdc,
                self.font_regular,
                self.theme.accent,
                &format!("{h_pct}%"),
                &self.pos_h_val_rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // ==================== Linked Header / Device Table ====================
        let col_top = self.pos_toolbar_rect.bottom + self.s(8);
        let col_bot = col_top + self.s(18);
        // Each column label starts on the left edge of the controls beneath it.
        let [col_name_x, col_color_x, col_leds_x] = self.hdr_col_x;
        let col_hdr = RECT {
            left: col_name_x,
            top: col_top,
            right: col_color_x - self.s(LABEL_GAP),
            bottom: col_bot,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "Header / Name · click row to select",
            &col_hdr,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let col_ov = RECT {
            left: col_color_x,
            top: col_top,
            right: col_leds_x - self.s(LABEL_GAP),
            bottom: col_bot,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "Color override",
            &col_ov,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let col_leds = RECT {
            left: col_leds_x,
            top: col_top,
            right: self.pos_toolbar_rect.right,
            bottom: col_bot,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "LEDs / Order",
            &col_leds,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let selected_source_hdr = self.layout_item_source_header_id(&self.selected_layout_id);
        for row in &self.header_rows {
            let is_selected = row.header_id == selected_source_hdr;
            // Opaque row plate — translucent frosted AA left dark fringes ("black spots")
            // where nested field chrome and row edges overlapped.
            draw_rounded_box(
                hdc,
                &row.row_rect,
                self.s(radii::LG),
                if is_selected {
                    self.theme.surface_alt
                } else {
                    self.theme.surface
                },
                if is_selected {
                    self.theme.border_strong
                } else {
                    self.theme.border
                },
            );
            let cfg_opt = self.config.headers.iter().find(|c| c.id == row.header_id);
            let is_custom = cfg_opt.and_then(|c| c.color_override).is_some();
            let c = cfg_opt
                .and_then(|c| c.color_override)
                .unwrap_or_else(|| self.config.active_slot_color(0));
            draw_swatch(
                hdc,
                &row.swatch_rect,
                self.s(radii::SM),
                rgb_to_colorref(c),
                if is_custom {
                    self.theme.border_strong
                } else {
                    self.theme.border
                },
                1,
                0,
            );

            self.paint_edit_field(hdc, row.name_edit_hwnd, &row.name_field_rect);
            self.paint_edit_field(hdc, row.led_edit_hwnd, &row.led_field_rect);

            let badge_rc = RECT {
                left: row.swatch_rect.right + self.s(LABEL_GAP),
                top: row.row_rect.top,
                right: col_leds_x - self.s(LABEL_GAP),
                bottom: row.row_rect.bottom,
            };
            draw_text(
                hdc,
                self.font_small,
                if is_custom {
                    self.theme.accent
                } else {
                    self.theme.muted
                },
                if is_custom { "Override" } else { "Synced" },
                &badge_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // Useful panel under Reset All / Reset Names. When vertical space is tight we
        // drop summary / quick lines (matching the layout help_h tiers) before crushing rows.
        let hr = self.pos_help_rect;
        if hr.bottom > hr.top + self.s(40) {
            self.paint_card(hdc, &hr, "Layout");
            let pad_x = self.s(space::LG);
            let line_h = self.s(20);
            let gap = self.s(4);
            let mut ly = hr.top + self.s(CARD_HEAD_H);
            let text_r = hr.right - pad_x;
            let text_l = hr.left + pad_x;
            let help_h = hr.bottom - hr.top;
            let show_summary = help_h >= self.s(140);
            let show_quick = help_h >= self.s(110);

            if show_summary {
                let devices = self.visible_layout_items().len();
                let enabled = self.config.headers.iter().filter(|h| h.enabled).count();
                let overrides = self
                    .config
                    .headers
                    .iter()
                    .filter(|h| h.color_override.is_some())
                    .count();
                let hubs = self
                    .config
                    .layout
                    .items
                    .iter()
                    .filter(|it| it.is_hub_fan())
                    .count();
                let summary = format!(
                    "{devices} on case · {enabled} header{} on · Sweep {} · {overrides} override{}",
                    if enabled == 1 { "" } else { "s" },
                    self.config.layout.sweep_direction.display_name(),
                    if overrides == 1 { "" } else { "s" },
                );
                let summary2 = if hubs > 0 {
                    format!(
                        "{hubs} hub fan{} · Add Fan stacks · Remove Fan drops one",
                        if hubs == 1 { "" } else { "s" }
                    )
                } else {
                    "Add Fan creates hub fans · drag devices on the case to place them".to_string()
                };
                draw_text(
                    hdc,
                    self.font_small,
                    self.theme.muted,
                    &summary,
                    &RECT {
                        left: text_l,
                        top: ly,
                        right: text_r,
                        bottom: ly + line_h,
                    },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                ly += line_h + gap;
                draw_text(
                    hdc,
                    self.font_small,
                    self.theme.muted,
                    &summary2,
                    &RECT {
                        left: text_l,
                        top: ly,
                        right: text_r,
                        bottom: ly + line_h,
                    },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                ly += line_h + self.s(8);
            }

            let tip = if let Some(item) = self.config.layout.item(&self.selected_layout_id) {
                let name = self.layout_item_display_name(&self.selected_layout_id);
                let active = self.layout_item_is_active(&self.selected_layout_id);
                let on_off = if active { "lit" } else { "off" };
                match item.kind {
                    LayoutItemKind::Fan if item.is_hub_fan() => {
                        format!("Selected {name} · hub {on_off} · follows header color")
                    }
                    LayoutItemKind::Fan => format!(
                        "Selected {name} · {} fan{} · {on_off} · Rotate sets airflow",
                        item.effective_fan_count(),
                        if item.effective_fan_count() == 1 {
                            ""
                        } else {
                            "s"
                        }
                    ),
                    LayoutItemKind::Aio => format!(
                        "Selected {name} · AIO · {} fan{} · match rad fan count",
                        item.effective_fan_count(),
                        if item.effective_fan_count() == 1 {
                            ""
                        } else {
                            "s"
                        }
                    ),
                    LayoutItemKind::Strip => {
                        format!("Selected {name} · LED strip · drag edges to resize")
                    }
                    LayoutItemKind::Ram => {
                        format!("Selected {name} · RAM · place near the DIMM slots")
                    }
                    LayoutItemKind::Gpu => {
                        format!("Selected {name} · GPU · sync lives under Settings")
                    }
                }
            } else if self.visible_layout_items().is_empty() {
                "No devices yet · Re-scan Hardware in Settings, then place them here".to_string()
            } else {
                "Click a device on the case for size, rotate, flip, and fan-count controls"
                    .to_string()
            };
            if ly + line_h <= hr.bottom - self.s(space::SM) {
                draw_text(
                    hdc,
                    self.font_small,
                    self.theme.text,
                    &tip,
                    &RECT {
                        left: text_l,
                        top: ly,
                        right: text_r,
                        bottom: ly + line_h,
                    },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                ly += line_h + self.s(8);
            }

            if show_quick && ly + line_h <= hr.bottom - self.s(space::SM) {
                let actions = "Quick · Reset All · Reset Names · Reset Layout";
                draw_text(
                    hdc,
                    self.font_small,
                    self.theme.muted,
                    actions,
                    &RECT {
                        left: text_l,
                        top: ly,
                        right: text_r,
                        bottom: (ly + line_h).min(hr.bottom - self.s(space::SM)),
                    },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }
    }

    unsafe fn paint_settings_tab(&self, hdc: HDC) {
        // Left card 1: Lighting Mode
        self.paint_card(hdc, &self.set_card_appear_rect, "Lighting Mode");
        let card_l = self.set_card_appear_rect.left + self.s(space::LG);
        let card_r = self.set_card_appear_rect.right - self.s(space::LG);
        let lbl_x = card_l;
        // A row label spans exactly the height of the control it names, so both share a baseline.
        let row_label = |ctrl_rc: &RECT| RECT {
            left: lbl_x,
            top: ctrl_rc.top,
            right: ctrl_rc.left - self.s(LABEL_GAP),
            bottom: ctrl_rc.bottom,
        };
        let mode_rc = ctrl_client_rect(self.mode_combo);
        let mode_lbl = row_label(&mode_rc);
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "Lighting Mode",
            &mode_lbl,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Row 2: Mode Colors palette swatches for the currently selected Lighting Mode
        let active_palette = self.config.active_mode_colors();
        let pal_rc = self.set_mode_swatch_rects[0];
        let pal_lbl = row_label(&pal_rc);
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "Mode Colors",
            &pal_lbl,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let at_limit = active_palette.len() >= MAX_MODE_COLORS;
        for i in 0..MAX_MODE_COLORS {
            let r = self.set_mode_swatch_rects[i];
            if let Some(&c) = active_palette.get(i) {
                draw_swatch(
                    hdc,
                    &r,
                    self.s(radii::MD),
                    rgb_to_colorref(c),
                    self.theme.border,
                    1,
                    0,
                );
            } else if !at_limit && i == active_palette.len() {
                // Only the next empty slot shows "+" — remaining slots stay empty chrome
                draw_swatch(
                    hdc,
                    &r,
                    self.s(radii::MD),
                    self.theme.surface_alt,
                    self.theme.border,
                    1,
                    0,
                );
                draw_text(
                    hdc,
                    self.font_small,
                    self.theme.muted,
                    "+",
                    &r,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            } else {
                draw_swatch(
                    hdc,
                    &r,
                    self.s(radii::MD),
                    self.theme.surface,
                    self.theme.hairline,
                    1,
                    0,
                );
            }
        }

        let pal_hint_rc = RECT {
            left: pal_rc.left,
            top: pal_rc.bottom + self.s(2),
            right: card_r,
            bottom: pal_rc.bottom + self.s(20),
        };
        let hint = if at_limit {
            format!(
                "Max {} colors · Right-click a swatch to remove · then Add a replacement",
                MAX_MODE_COLORS
            )
        } else {
            format!(
                "{}/{} colors · Click a swatch (or Add) to edit on Lighting · Right-click to remove",
                active_palette.len(),
                MAX_MODE_COLORS
            )
        };
        draw_text(
            hdc,
            self.font_small,
            if at_limit {
                self.theme.warning_text
            } else {
                self.theme.muted
            },
            &hint,
            &pal_hint_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Row 3: LEDs per fan + helper
        let fan_rc = self.set_fan_leds_field_rect;
        self.paint_edit_field(hdc, self.set_fan_leds_edit, &fan_rc);
        let fan_lbl = row_label(&fan_rc);
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "LEDs / Fan",
            &fan_lbl,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let fan_hint = RECT {
            left: fan_rc.right + self.s(space::SM),
            top: fan_rc.top,
            right: card_r,
            bottom: fan_rc.bottom,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "Combines & rotates multi-color effects on each fan",
            &fan_hint,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Row 4: Music Amp or Speed in the same slot.
        if self.set_music_gain_row_rect.bottom > self.set_music_gain_row_rect.top {
            let is_music = self.config.mode == HardwareMode::MusicSync;
            let amp_lbl = RECT {
                left: lbl_x,
                top: self.set_music_gain_row_rect.top,
                right: mode_rc.left - self.s(LABEL_GAP),
                bottom: self.set_music_gain_row_rect.bottom,
            };
            draw_text(
                hdc,
                self.font_regular,
                if is_music || self.config.speed_control_enabled() {
                    self.theme.text
                } else {
                    self.theme.muted
                },
                if is_music { "Music Amp" } else { "Speed" },
                &amp_lbl,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let amp_val = RECT {
                left: self.set_music_gain_row_rect.right - self.s(46),
                top: self.set_music_gain_row_rect.top,
                right: self.set_music_gain_row_rect.right,
                bottom: self.set_music_gain_row_rect.bottom,
            };
            let val = if is_music {
                format!("{:.1}x", self.config.music_gain as f32 / 100.0)
            } else if self.config.speed_control_enabled() {
                format!(
                    "{:.1}x",
                    self.config.speed_for_mode(self.config.mode) as f32 / 100.0
                )
            } else {
                "—".into()
            };
            draw_text(
                hdc,
                self.font_bold,
                if is_music || self.config.speed_control_enabled() {
                    self.theme.text
                } else {
                    self.theme.muted
                },
                &val,
                &amp_val,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // One status line under the last control (merged from the former two-row footer).
        let status_h = self.s(20);
        let bottom_pad = self.s(space::SM);
        let power = if self.config.power_on && self.config.mode != HardwareMode::Off {
            "On"
        } else {
            "Off"
        };
        let enabled_headers = self
            .config
            .headers
            .iter()
            .filter(|h| h.enabled)
            .count();
        let gpu_sync_bit = if self.config.sync_gpu { "on" } else { "off" };
        let lighting_status = format!(
            "Live · {} · Brightness {}% · {} · {} color{} · {} header{} · GPU sync {}",
            self.config.mode.display_name(),
            self.config.brightness.min(100),
            power,
            active_palette.len(),
            if active_palette.len() == 1 { "" } else { "s" },
            enabled_headers,
            if enabled_headers == 1 { "" } else { "s" },
            gpu_sync_bit,
        );
        let light_after = if self.set_music_gain_row_rect.bottom > self.set_music_gain_row_rect.top
        {
            self.set_music_gain_row_rect.bottom
        } else {
            fan_rc.bottom
        };
        let light_line_top = light_after + self.s(8);
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            &lighting_status,
            &RECT {
                left: card_l,
                top: light_line_top,
                right: card_r,
                bottom: light_line_top + status_h,
            },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Right card 1: Appearance
        self.paint_card(hdc, &self.set_card_theme_rect, "Appearance");
        let theme_card_l = self.set_card_theme_rect.left + self.s(space::LG);
        let theme_card_r = self.set_card_theme_rect.right - self.s(space::LG);
        let theme_rc = ctrl_client_rect(self.theme_combo);
        let theme_lbl = RECT {
            left: theme_card_l,
            top: theme_rc.top,
            right: theme_rc.left - self.s(LABEL_GAP),
            bottom: theme_rc.bottom,
        };
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "App Theme",
            &theme_lbl,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let theme_hint_rc = RECT {
            left: theme_rc.left,
            top: theme_rc.bottom + self.s(2),
            right: theme_rc.right,
            bottom: theme_rc.bottom + self.s(20),
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "System follows the Windows light or dark setting",
            &theme_hint_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let resolved = if self.theme.dark { "Dark" } else { "Light" };
        let theme_src = match self.config.theme {
            ThemePreference::System => "from Windows",
            ThemePreference::Dark | ThemePreference::Light => "forced",
        };
        let scale_pct = ((self.dpi as f32 / 96.0) * 100.0).round() as i32;
        let theme_status =
            format!("Active: {resolved} ({theme_src}) · {} DPI · UI scale {scale_pct}%", self.dpi);
        let theme_line_top = self.set_card_theme_rect.bottom - bottom_pad - status_h;
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            &theme_status,
            &RECT {
                left: theme_card_l,
                top: theme_line_top,
                right: theme_card_r,
                bottom: theme_line_top + status_h,
            },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Card 2: System Tray & Startup
        self.paint_card(hdc, &self.set_card_bg_rect, "System Tray & Startup");
        let tray_l = self.set_card_bg_rect.left + self.s(space::LG);
        let tray_r = self.set_card_bg_rect.right - self.s(space::LG);
        let close_bit = if self.config.run_in_background {
            "Close → tray"
        } else {
            "Close → quit"
        };
        let startup_bit = if is_startup_enabled() {
            "Startup on in Windows"
        } else {
            "Startup off in Windows"
        };
        let tray_status =
            format!("{close_bit} · {startup_bit} · Runs in tray · Open uses splash");
        let tray_line_top = self.set_card_bg_rect.bottom - bottom_pad - status_h;
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            &tray_status,
            &RECT {
                left: tray_l,
                top: tray_line_top,
                right: tray_r,
                bottom: tray_line_top + status_h,
            },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Card 3: GPU RGB Sync
        self.paint_card(hdc, &self.set_card_gpu_rect, "GPU RGB Sync");
        let gpu_l = self.set_card_gpu_rect.left + self.s(space::LG);
        let gpu_r = self.set_card_gpu_rect.right - self.s(space::LG);
        let gpu_text = match &self.gpu {
            Some(g) => format!("Detected: {}", g.short_label()),
            None => "No supported GPU RGB controller detected via user-mode I2C".into(),
        };
        let gpu_chk_rc = ctrl_client_rect(self.set_gpu_chk);
        let gpu_rc = RECT {
            left: gpu_l,
            top: gpu_chk_rc.bottom + self.s(2),
            right: gpu_r,
            bottom: gpu_chk_rc.bottom + self.s(20),
        };
        draw_text(
            hdc,
            self.font_small,
            if self.gpu.is_some() {
                self.theme.success_text
            } else {
                self.theme.muted
            },
            &gpu_text,
            &gpu_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let sync_bit = if self.config.sync_gpu {
            "Sync on"
        } else {
            "Sync off"
        };
        let gpu_status = match &self.gpu {
            Some(g) if g.zone_count > 0 && self.config.sync_gpu => format!(
                "{sync_bit} · {} zone{} · Colour 1 only when 2+ colours",
                g.zone_count,
                if g.zone_count == 1 { "" } else { "s" }
            ),
            Some(g) if g.zone_count > 0 => format!(
                "{sync_bit} · {} zone{} · Motherboard stays independent",
                g.zone_count,
                if g.zone_count == 1 { "" } else { "s" }
            ),
            Some(_) if self.config.sync_gpu => {
                format!("{sync_bit} · Colour 1 only when 2+ colours")
            }
            Some(_) => format!("{sync_bit} · Motherboard stays independent"),
            None => format!("{sync_bit} · No GPU via I2C · Re-scan after plugging one"),
        };
        let gpu_line_top = self.set_card_gpu_rect.bottom - bottom_pad - status_h;
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            &gpu_status,
            &RECT {
                left: gpu_l,
                top: gpu_line_top,
                right: gpu_r,
                bottom: gpu_line_top + status_h,
            },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Card 4: App & Hardware Info
        self.paint_card(hdc, &self.set_card_app_rect, "Windows App & Hardware");
        let app_l = self.set_card_app_rect.left + self.s(space::LG);
        let app_r = self.set_card_app_rect.right - self.s(space::LG);
        let install_rc = ctrl_client_rect(self.set_install_btn);
        let inst_rc = RECT {
            left: app_l,
            top: install_rc.top,
            right: install_rc.left - self.s(space::MD),
            bottom: install_rc.bottom,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            &self.install_status_note,
            &inst_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let controller = if let Some(ref c) = self.controller {
            format!("{} ({:04X}:{:04X})", c.info.name, c.info.vid, c.info.pid)
        } else if self.use_mock {
            "Virtual Mock Controller".into()
        } else {
            "Not detected".into()
        };
        let bios = if self.bios_version.is_empty() {
            "Unknown".to_string()
        } else {
            self.bios_version.clone()
        };
        let gpu = match &self.gpu {
            Some(g) => g.short_label(),
            None => "Not detected".into(),
        };
        let conflict_summary = self.conflicts.summary_line();
        let has_conflict = conflict_summary.is_some();
        let conflicts = conflict_summary.unwrap_or_else(|| "None detected".into());
        let app_ver = env!("CARGO_PKG_VERSION");
        let cfg_path = {
            let p = AppConfig::default_path();
            let s = p.to_string_lossy();
            if let Ok(ad) = std::env::var("APPDATA") {
                s.replacen(&ad, "%APPDATA%", 1)
            } else {
                s.into_owned()
            }
        };
        let install_path = {
            let p = installed_exe_path();
            if p.exists() {
                let s = p.to_string_lossy();
                if let Ok(la) = std::env::var("LOCALAPPDATA") {
                    s.replacen(&la, "%LOCALAPPDATA%", 1)
                } else {
                    s.into_owned()
                }
            } else {
                "Not installed yet — use Install / Update App".into()
            }
        };

        // One column: label then value across the full card width (spare height absorbs 8 rows).
        let facts: [(&str, &str, bool); 8] = [
            ("Board", self.board_label.as_str(), false),
            ("BIOS", bios.as_str(), false),
            ("Controller", controller.as_str(), false),
            ("Graphics", gpu.as_str(), false),
            ("Conflicts", conflicts.as_str(), has_conflict),
            ("App", app_ver, false),
            ("Config", cfg_path.as_str(), false),
            ("Install", install_path.as_str(), false),
        ];
        let rows_top = install_rc.bottom + self.s(LABEL_GAP);
        let rows_bot = self.set_card_app_rect.bottom - self.s(space::SM);
        let avail = (rows_bot - rows_top).max(self.s(48));
        let n_rows = facts.len() as i32;
        let row_h = (avail / n_rows)
            .min(self.s(HARDWARE_ROW_H + 4))
            .max(self.s(14));
        let label_w = self.s(88);
        for (i, (label, value, warn)) in facts.into_iter().enumerate() {
            let y = rows_top + i as i32 * row_h;
            let label_rc = RECT {
                left: app_l,
                top: y,
                right: app_l + label_w,
                bottom: y + row_h,
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                label,
                &label_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let value_rc = RECT {
                left: app_l + label_w + self.s(6),
                top: y,
                right: app_r,
                bottom: y + row_h,
            };
            draw_text(
                hdc,
                self.font_small,
                if warn {
                    self.theme.warning_text
                } else {
                    self.theme.text
                },
                value,
                &value_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
    }

    fn show_tray_menu(&self, hwnd: HWND) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let open_w = to_wide("Open Minimal RGB");
            let toggle_w = to_wide(if self.config.power_on {
                "Turn Lights Off"
            } else {
                "Turn Lights On"
            });
            let sync_w = to_wide("Apply Saved Lighting");
            let quit_w = to_wide("Quit Minimal RGB");

            AppendMenuW(menu, MF_STRING, ID_TRAY_OPEN, open_w.as_ptr());
            AppendMenuW(menu, MF_STRING, ID_TRAY_TOGGLE_POWER, toggle_w.as_ptr());
            AppendMenuW(menu, MF_STRING, ID_TRAY_SYNC_NOW, sync_w.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, ID_TRAY_QUIT, quit_w.as_ptr());

            let mut pt: POINT = zeroed();
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
        }
    }
}

pub fn run_gui(use_mock: bool, start_minimized: bool) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let aumid = to_wide(APP_USER_MODEL_ID);
        let _ = SetCurrentProcessExplicitAppUserModelID(aumid.as_ptr());

        let wake_msg = RegisterWindowMessageW(to_wide(WAKE_MESSAGE_NAME).as_ptr());
        let _ = WAKE_MSG_ID.set(wake_msg);
        let tb_msg = RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr());
        let _ = TASKBAR_CREATED_MSG_ID.set(tb_msg);

        if !use_mock {
            let class_w = to_wide(WINDOW_CLASS);
            let existing = FindWindowW(class_w.as_ptr(), null());
            if !existing.is_null() {
                if !start_minimized {
                    PostMessageW(existing, wake_msg, 0, 0);
                }
                return Ok(());
            }
        }

        let icc = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES | ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&icc);

        let hinst: HINSTANCE = GetModuleHandleW(null());
        let class_name = to_wide(WINDOW_CLASS);

        // Class defaults only; the window is given exact-size icons once it knows its DPI.
        let icon_big = LoadImageW(
            hinst,
            APP_ICON_RES_ID as *const u16,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXICON).max(32),
            GetSystemMetrics(SM_CYICON).max(32),
            LR_DEFAULTCOLOR,
        ) as HICON;
        let icon_sm = LoadImageW(
            hinst,
            APP_ICON_RES_ID as *const u16,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON).max(16),
            GetSystemMetrics(SM_CYSMICON).max(16),
            LR_DEFAULTCOLOR,
        ) as HICON;

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon_big,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon_sm,
        };

        RegisterClassExW(&wc);

        let state = Box::new(AppState::new(use_mock));
        let state_ptr = Box::into_raw(state);

        let title = to_wide("Minimal RGB");
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            BASE_WIDTH,
            BASE_HEIGHT,
            null_mut(),
            null_mut(),
            hinst,
            state_ptr as *const core::ffi::c_void,
        );

        if hwnd.is_null() {
            let _ = Box::from_raw(state_ptr);
            return Err("CreateWindowExW failed".into());
        }

        (*state_ptr).apply_window_icons(hwnd);

        let st = &mut *state_ptr;
        if start_minimized {
            // Keep the main window invisible for the whole cold start — never let a blank
            // HWND flash (reads as a "terminal") before tray + lighting apply finish.
            ShowWindow(hwnd, SW_HIDE);
            st.install_tray_icon(hwnd);
            st.send_apply(hwnd, false);
            st.enter_tray_idle(hwnd);
        } else {
            st.start_open_animation(hwnd);
            if st.needs_effect_engine() {
                st.sync_effect_engine(hwnd);
            }
        }

        // GetMessage blocks with no CPU until a posted message (tray click, apply result,
        // or a UI timer). While hidden we kill every UI timer so the queue stays quiet.
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            // Intercept Ctrl+1/2/3 and Ctrl+Left/Right before child controls swallow them,
            // so tab switching works during demos even when a combo/edit has focus.
            if msg.message == WM_KEYDOWN
                && !hwnd.is_null()
                && (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0
            {
                let vk = msg.wParam as u16;
                if matches!(vk, VK_1 | VK_2 | VK_3 | VK_LEFT | VK_RIGHT) {
                    msg.hwnd = hwnd;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    Ok(())
}

unsafe fn restore_window(hwnd: HWND) {
    // Same open splash/fade as a Start Menu cold launch, then re-scan hardware that may
    // have woken or replugged while we sat in the tray.
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if state_ptr.is_null() {
        ShowWindow(hwnd, SW_SHOW);
        ShowWindow(hwnd, SW_RESTORE);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 0);
        return;
    }
    let st = &mut *state_ptr;
    st.leave_tray_idle(hwnd);
    if st.open_anim_start.is_some() {
        st.finish_open_animation(hwnd);
    }
    st.rescan_hardware(hwnd);
    st.start_open_animation(hwnd);
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(&wake) = WAKE_MSG_ID.get() {
        if wake != 0 && msg == wake {
            restore_window(hwnd);
            return 0;
        }
    }

    if let Some(&tb_created) = TASKBAR_CREATED_MSG_ID.get() {
        if tb_created != 0 && msg == tb_created {
            let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
            if !state_ptr.is_null() {
                let st = &mut *state_ptr;
                st.tray_installed = false;
                if st.config.run_in_background || IsWindowVisible(hwnd) == 0 {
                    st.install_tray_icon(hwnd);
                }
            }
            return 0;
        }
    }

    if msg == WM_CREATE {
        let cs = lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW;
        let state_ptr = (*cs).lpCreateParams as *mut AppState;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        let st = &mut *state_ptr;
        st.dpi = GetDpiForWindow(hwnd).max(96);

        let hinst = GetModuleHandleW(null());
        st.load_app_icons(hinst);
        st.create_gdi_resources();
        apply_titlebar_theme(hwnd, st.theme.dark, st.theme.accent);
        create_child_controls(hwnd, st);
        st.apply_fonts_to_children();
        st.apply_child_themes();
        st.layout_controls(hwnd);
        // After layout so TBM_SETTHUMBLENGTH / hit prop match the final control size.
        configure_all_slider_thumb_hits(st);
        if st.config.run_in_background {
            st.install_tray_icon(hwnd);
        }
        return 0;
    }

    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let st = &mut *state_ptr;

    match msg {
        // Shutdown / logoff: turn lights off before Windows tears the process down.
        WM_QUERYENDSESSION => {
            let _ = st.apply_lights_off_for_power_event(hwnd);
            // TRUE allows the session to end.
            1
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                let _ = st.apply_lights_off_for_power_event(hwnd);
            }
            0
        }
        // Sleep / hibernate: off on suspend, restore saved lighting on resume (tray stays hidden).
        WM_POWERBROADCAST => {
            match wparam as u32 {
                PBT_APMSUSPEND => {
                    let _ = st.apply_lights_off_for_power_event(hwnd);
                    1
                }
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND | PBT_APMRESUMECRITICAL => {
                    st.restore_lights_after_resume(hwnd);
                    1
                }
                _ => 1,
            }
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            st.paint(hwnd);
            0
        }
        WM_DPICHANGED => {
            st.dpi = ((wparam & 0xFFFF) as u32).max(96);
            st.create_gdi_resources();
            st.rebuild_window_icons(GetModuleHandleW(null()));
            st.apply_window_icons(hwnd);
            st.apply_fonts_to_children();
            st.layout_controls(hwnd);
            configure_all_slider_thumb_hits(st);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            let ctrl = lparam as HWND;
            SetTextColor(hdc, st.theme.text);
            if let Some((fill, _)) = control_plate(st, ctrl) {
                SetBkColor(hdc, fill);
                plate_brush(st, fill) as LRESULT
            } else {
                SetBkColor(hdc, st.theme.bg);
                st.bg_brush as LRESULT
            }
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = wparam as HDC;
            let ctrl = lparam as HWND;
            SetTextColor(hdc, st.theme.text);
            if let Some((fill, _)) = control_plate(st, ctrl) {
                SetBkColor(hdc, fill);
                plate_brush(st, fill) as LRESULT
            } else {
                SetBkColor(hdc, st.theme.input_bg);
                st.input_brush as LRESULT
            }
        }
        WM_MEASUREITEM => {
            let mis = lparam as *mut MEASUREITEMSTRUCT;
            if !mis.is_null() && (*mis).CtlType == ODT_COMBOBOX {
                (*mis).itemHeight = st.s(22).max(18) as u32;
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DRAWITEM => {
            let dis = lparam as *const DRAWITEMSTRUCT;
            if !dis.is_null() && (*dis).CtlType == ODT_COMBOBOX {
                draw_owner_combobox_item(st, &*dis);
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NOTIFY => {
            let hdr = lparam as *const NMHDR;
            if !hdr.is_null() && (*hdr).code == NM_CUSTOMDRAW {
                if let Some(res) = handle_custom_draw(hwnd, st, lparam as *const NMCUSTOMDRAW) {
                    return res;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_APPLY_RESULT => {
            st.status_is_error = wparam != 0;
            if let Some(gstore) = LAST_DETECTED_GPU.get() {
                if let Ok(mut guard) = gstore.lock() {
                    if let Some(found) = guard.take() {
                        st.gpu = Some(found);
                    }
                }
            }
            if let Some(store) = LAST_WORKER_STATUS.get() {
                if let Ok(guard) = store.lock() {
                    if let Some(ref text) = *guard {
                        st.status_line = text.clone();
                    }
                }
            }
            // No paint while hidden in the tray — status text updates on next restore.
            if !st.ui_hidden.load(Ordering::Relaxed) {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_RELOAD_CONFIG => {
            let mut reloaded = AppConfig::load_or_default(&AppConfig::default_path());
            reloaded.apply_at_startup = st.config.apply_at_startup;
            for h in &st.controller_info.headers {
                if !reloaded.headers.iter().any(|c| c.id == h.id) {
                    reloaded.headers.push(HeaderConfig::for_header(h));
                }
            }
            st.cancel_slot_param_anim(hwnd);
            st.config = reloaded;
            st.ensure_layout_defaults();
            st.config.adopt_slot_brightness(st.editing_slot());
            st.live_contrast = st.config.active_slot_contrast(st.editing_slot());
            st.sync_position_inspector();
            st.hsv = st.editing_color().to_hsv();
            st.sync_color_inputs(null_mut());
            st.sync_power_button();
            st.sync_brightness_slider();
            st.sync_contrast_slider();
            if !st.mode_combo.is_null() {
                if let Some(idx) = st
                    .controller_info
                    .supported_modes
                    .iter()
                    .position(|&m| m == st.config.mode)
                {
                    SendMessageW(st.mode_combo, CB_SETCURSEL, idx, 0);
                }
            }
            st.sync_speed_sliders();
            if !st.set_gpu_chk.is_null() {
                SendMessageW(
                    st.set_gpu_chk,
                    BM_SETCHECK,
                    if st.config.sync_gpu { 1 } else { 0 },
                    0,
                );
            }
            st.layout_controls(hwnd);
            st.sync_tab_visibility();
            InvalidateRect(hwnd, null(), 0);
            // If CLI passed wparam == 1, CLI already applied (or is applying) to hardware;
            // still stop/sync the EffectEngine immediately so background frames cannot overwrite it.
            if wparam == 1 {
                let _ = st.sync_effect_engine(hwnd);
                st.update_tray_tooltip(hwnd);
            } else {
                st.send_apply(hwnd, false);
            }
            0
        }
        WM_TRAY_ICON => {
            let evt = (lparam & 0xFFFF) as u32;
            if evt == WM_LBUTTONUP || evt == WM_LBUTTONDBLCLK {
                restore_window(hwnd);
            } else if evt == WM_RBUTTONUP {
                st.show_tray_menu(hwnd);
            }
            0
        }
        WM_CLOSE => {
            st.finish_open_animation(hwnd);
            st.save_config_silent();
            if st.config.run_in_background && !st.force_quit {
                st.install_tray_icon(hwnd);
                ShowWindow(hwnd, SW_HIDE);
                st.enter_tray_idle(hwnd);
                st.show_tray_minimized_notice(hwnd);
                0
            } else {
                DestroyWindow(hwnd);
                0
            }
        }
        WM_LBUTTONDOWN => {
            if st.open_anim_start.is_some() {
                st.finish_open_animation(hwnd);
                return 0;
            }
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

            for (i, r) in st.tab_rects.iter().enumerate() {
                if pt_in_rect(x, y, r) {
                    st.active_tab = match i {
                        0 => ActiveTab::Lighting,
                        1 => ActiveTab::Position,
                        _ => ActiveTab::Settings,
                    };
                    st.sync_tab_visibility();
                    InvalidateRect(hwnd, null(), 0);
                    return 0;
                }
            }

            // A click on a field's padding lands on this window, not on the edit inside it.
            if let Some(edit) = st.edit_field_at(x, y) {
                SetFocus(edit);
                return 0;
            }

            if st.active_tab == ActiveTab::Lighting {
                for (i, close) in st.mode_slot_close_rects.iter().enumerate() {
                    if close.right > close.left && pt_in_rect(x, y, close) {
                        st.remove_mode_colour_on_lighting(hwnd, i);
                        return 0;
                    }
                }
                for (i, rect) in st.mode_slot_rects.iter().enumerate() {
                    if rect.right > rect.left && pt_in_rect(x, y, rect) {
                        st.select_color_slot(hwnd, i as u8);
                        return 0;
                    }
                }
                if st.mode_add_rect.right > st.mode_add_rect.left
                    && pt_in_rect(x, y, &st.mode_add_rect)
                {
                    st.add_mode_colour_on_lighting(hwnd);
                    return 0;
                }
                if pt_in_rect(x, y, &st.wheel_rect) {
                    st.drag = DragTarget::ColorWheel;
                    SetCapture(hwnd);
                    st.update_from_wheel_point(hwnd, x, y);
                    return 0;
                }
                for (i, r) in st.mode_row_rects.iter().enumerate() {
                    if r.right > r.left && pt_in_rect(x, y, r) {
                        if let Some(&mode) = st.controller_info.supported_modes.get(i) {
                            st.apply_lighting_mode(hwnd, mode);
                        }
                        return 0;
                    }
                }
                if pt_in_rect(x, y, &st.mode_pill_rect) {
                    st.active_tab = ActiveTab::Settings;
                    st.sync_tab_visibility();
                    InvalidateRect(hwnd, null(), 0);
                    return 0;
                }
                // A device row opens Position with that device selected.
                if let Some(id) = st.device_at(x, y) {
                    if st.visible_layout_items().iter().any(|it| it.id == id) {
                        st.selected_layout_id = id;
                    }
                    st.active_tab = ActiveTab::Position;
                    st.sync_tab_visibility();
                    st.sync_position_inspector();
                    InvalidateRect(hwnd, null(), 0);
                    return 0;
                }
                for (i, r) in st.preset_rects.iter().enumerate() {
                    if pt_in_rect(x, y, r) {
                        let bri = st.config.preset_slot_brightness(i);
                        let contrast = st.config.preset_slot_contrast(i);
                        st.apply_swatch_colour(
                            hwnd,
                            PRESET_SWATCHES[i].1,
                            bri,
                            contrast,
                            ColourSource::Preset(i),
                        );
                        return 0;
                    }
                }
                for i in 0..CUSTOM_COLOR_SLOTS {
                    if pt_in_rect(x, y, &st.custom_rects[i]) {
                        if let Some(c) = st.config.custom_colors[i] {
                            let bri = st.config.custom_slot_brightness(i);
                            let contrast = st.config.custom_slot_contrast(i);
                            st.apply_swatch_colour(
                                hwnd,
                                c,
                                bri,
                                contrast,
                                ColourSource::Custom(i),
                            );
                        } else {
                            let bri = st.config.brightness.min(100);
                            let contrast = st.config.active_slot_contrast(st.editing_slot());
                            st.config.custom_colors[i] = Some(st.editing_color());
                            st.config.set_custom_slot_brightness(i, bri);
                            st.config.set_custom_slot_contrast(i, contrast);
                            st.colour_source = ColourSource::Custom(i);
                            st.save_config_silent();
                            InvalidateRect(hwnd, null(), 0);
                        }
                        return 0;
                    }
                }
            } else if st.active_tab == ActiveTab::Position {
                if pt_in_rect(x, y, &st.pos_canvas_rect) {
                    // Check the selected item's corner, right-edge (width), and bottom-edge (height) handles
                    if let Some(sel_item) = st.config.layout.item(&st.selected_layout_id).cloned() {
                        let rc = st.layout_item_rect(&sel_item);
                        let corner_rc = st.layout_resize_corner_handle_rect(&rc);
                        let width_rc = st.layout_resize_width_handle_rect(&rc);
                        let height_rc = st.layout_resize_height_handle_rect(&rc);
                        let target = if pt_in_rect(x, y, &corner_rc) {
                            Some(DragTarget::ResizeLayoutCorner)
                        } else if pt_in_rect(x, y, &width_rc) {
                            Some(DragTarget::ResizeLayoutWidth)
                        } else if pt_in_rect(x, y, &height_rc) {
                            Some(DragTarget::ResizeLayoutHeight)
                        } else {
                            None
                        };
                        if let Some(drag_kind) = target {
                            let (cx, cy) = st.layout_item_center(&sel_item);
                            st.resize_start_dx = ((x - cx).abs().max(8)) as f32;
                            st.resize_start_dy = ((y - cy).abs().max(8)) as f32;
                            st.resize_start_scale_x = quantize_scale(sel_item.scale_x);
                            st.resize_start_scale_y = quantize_scale(sel_item.scale_y);
                            st.drag = drag_kind;
                            SetCapture(hwnd);
                            return 0;
                        }
                    }

                    let mut ordered = st.visible_layout_items();
                    if let Some(pos) = ordered
                        .iter()
                        .position(|it| it.id == st.selected_layout_id)
                    {
                        let sel = ordered.remove(pos);
                        ordered.push(sel);
                    }
                    let hit = ordered.into_iter().rev().find_map(|item| {
                        let rc = st.layout_item_rect(item);
                        if pt_in_rect(x, y, &rc) {
                            let (cx, cy) = st.layout_item_center(item);
                            Some((item.id.clone(), x - cx, y - cy))
                        } else {
                            None
                        }
                    });
                    if let Some((hit_id, off_x, off_y)) = hit {
                        st.selected_layout_id = hit_id;
                        st.drag_layout_offset = (off_x, off_y);
                        st.drag = DragTarget::LayoutItem;
                        SetCapture(hwnd);
                        st.sync_position_inspector();
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                }
                // Hub fans show Header/Remove in place of the Width/Height readouts.
                let resizable = st
                    .config
                    .layout
                    .item(&st.selected_layout_id)
                    .map(|it| !it.is_hub_fan())
                    .unwrap_or(false);
                if resizable && pt_in_rect(x, y, &st.pos_w_val_rect) {
                    let sel_id = st.selected_layout_id.clone();
                    if let Some(item) = st.config.layout.item_mut(&sel_id) {
                        item.set_scale_x(DEFAULT_LAYOUT_SCALE);
                    }
                    st.commit_layout_change(hwnd, true);
                    return 0;
                }
                if resizable && pt_in_rect(x, y, &st.pos_h_val_rect) {
                    let sel_id = st.selected_layout_id.clone();
                    if let Some(item) = st.config.layout.item_mut(&sel_id) {
                        item.set_scale_y(DEFAULT_LAYOUT_SCALE);
                    }
                    st.commit_layout_change(hwnd, true);
                    return 0;
                }
                let cur_color = st.editing_color();
                for row in &st.header_rows {
                    if pt_in_rect(x, y, &row.swatch_rect) {
                        if let Some(hcfg) = st
                            .config
                            .headers
                            .iter_mut()
                            .find(|c| c.id == row.header_id)
                        {
                            hcfg.color_override = Some(cur_color);
                        }
                        st.save_config_silent();
                        InvalidateRect(hwnd, null(), 0);
                        st.send_apply(hwnd, false);
                        return 0;
                    }
                    if pt_in_rect(x, y, &row.row_rect) {
                        st.selected_layout_id = row.header_id.clone();
                        st.sync_position_inspector();
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                }
            } else if st.active_tab == ActiveTab::Settings {
                for i in 0..MAX_MODE_COLORS {
                    if pt_in_rect(x, y, &st.set_mode_swatch_rects[i]) {
                        let pal = st.config.active_mode_colors();
                        if i < pal.len() {
                            // Edit this swatch with the same circular picker as Lighting.
                            st.edit_mode_colour_on_lighting(hwnd, i);
                        } else if i == pal.len() && pal.len() < MAX_MODE_COLORS {
                            // The "+" slot: add a colour, then edit it on the wheel.
                            let seed = PRESET_SWATCHES[pal.len() % PRESET_SWATCHES.len()].1;
                            if st.config.add_mode_color(st.config.mode, seed) {
                                if st.config.active_mode_colors().len() >= 2
                                    && !st.config.two_color_mode
                                {
                                    st.config.set_two_color_mode(true);
                                    SendMessageW(st.set_two_color_chk, BM_SETCHECK, 1, 0);
                                }
                                st.config.power_on = true;
                                st.sync_power_button();
                                st.sync_speed_sliders();
                                st.save_config_silent();
                                let new_slot = st.config.active_mode_colors().len().saturating_sub(1);
                                st.edit_mode_colour_on_lighting(hwnd, new_slot);
                                st.send_apply(hwnd, false);
                            }
                        }
                        return 0;
                    }
                }
            }
            0
        }
        WM_RBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

            if st.active_tab == ActiveTab::Lighting {
                for (i, rect) in st.mode_slot_rects.iter().enumerate() {
                    if rect.right > rect.left && pt_in_rect(x, y, rect) {
                        st.remove_mode_colour_on_lighting(hwnd, i);
                        return 0;
                    }
                }
                for i in 0..CUSTOM_COLOR_SLOTS {
                    if pt_in_rect(x, y, &st.custom_rects[i]) {
                        let cur = st.editing_color();
                        if st.config.custom_colors[i] == Some(cur) {
                            st.config.custom_colors[i] = None;
                        } else {
                            st.config.custom_colors[i] = Some(cur);
                        }
                        st.save_config_silent();
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                }
            } else if st.active_tab == ActiveTab::Position {
                for row in &st.header_rows {
                    if pt_in_rect(x, y, &row.swatch_rect) {
                        if let Some(hcfg) = st
                            .config
                            .headers
                            .iter_mut()
                            .find(|c| c.id == row.header_id)
                        {
                            hcfg.color_override = None;
                        }
                        st.save_config_silent();
                        InvalidateRect(hwnd, null(), 0);
                        st.send_apply(hwnd, false);
                        return 0;
                    }
                }
            } else if st.active_tab == ActiveTab::Settings {
                for i in 0..MAX_MODE_COLORS {
                    if pt_in_rect(x, y, &st.set_mode_swatch_rects[i]) {
                        if st.config.remove_mode_color_at(st.config.mode, i) {
                            SendMessageW(
                                st.set_two_color_chk,
                                BM_SETCHECK,
                                if st.config.two_color_mode { 1 } else { 0 },
                                0,
                            );
                            if !st.config.two_color_mode {
                                st.active_color_slot = 0;
                            }
                            st.cancel_slot_param_anim(hwnd);
                            st.config.adopt_slot_brightness(st.editing_slot());
                            st.live_contrast = st.config.active_slot_contrast(st.editing_slot());
                            st.hsv = st.editing_color().to_hsv();
                            st.sync_color_inputs(null_mut());
                            st.sync_brightness_slider();
                            st.sync_contrast_slider();
                            st.sync_speed_sliders();
                            st.layout_controls(hwnd);
                            st.save_config_silent();
                            InvalidateRect(hwnd, null(), 0);
                            st.send_apply(hwnd, false);
                        }
                        return 0;
                    }
                }
            }
            0
        }
        WM_SETCURSOR => {
            // Over a field's padding (this window, not the edit child) keep the text cursor.
            if (lparam & 0xFFFF) as u32 == HTCLIENT && wparam as HWND == hwnd {
                let mut pt: POINT = zeroed();
                if GetCursorPos(&mut pt) != 0 && ScreenToClient(hwnd, &mut pt) != 0 {
                    if st.edit_field_at(pt.x, pt.y).is_some() {
                        SetCursor(LoadCursorW(null_mut(), IDC_IBEAM));
                        return 1;
                    }
                    // Tab words and device rows have no button chrome, so the cursor says
                    // they click.
                    let over_tab = st.tab_rects.iter().any(|r| pt_in_rect(pt.x, pt.y, r));
                    let over_link = st.active_tab == ActiveTab::Lighting
                        && (pt_in_rect(pt.x, pt.y, &st.mode_pill_rect)
                            || st.device_at(pt.x, pt.y).is_some());
                    if st.open_anim_start.is_none() && (over_tab || over_link) {
                        SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                        return 1;
                    }
                }
            }
            if (lparam & 0xFFFF) as u32 == HTCLIENT && st.active_tab == ActiveTab::Position {
                let mut pt: POINT = zeroed();
                if GetCursorPos(&mut pt) != 0 && ScreenToClient(hwnd, &mut pt) != 0 {
                    if pt_in_rect(pt.x, pt.y, &st.pos_canvas_rect) {
                        if let Some(sel_item) = st.config.layout.item(&st.selected_layout_id) {
                            let rc = st.layout_item_rect(sel_item);
                            if pt_in_rect(pt.x, pt.y, &st.layout_resize_corner_handle_rect(&rc)) {
                                SetCursor(LoadCursorW(null_mut(), IDC_SIZENWSE));
                                return 1;
                            }
                            if pt_in_rect(pt.x, pt.y, &st.layout_resize_width_handle_rect(&rc)) {
                                SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE));
                                return 1;
                            }
                            if pt_in_rect(pt.x, pt.y, &st.layout_resize_height_handle_rect(&rc)) {
                                SetCursor(LoadCursorW(null_mut(), IDC_SIZENS));
                                return 1;
                            }
                        }
                        let over_item = st
                            .visible_layout_items()
                            .into_iter()
                            .any(|it| pt_in_rect(pt.x, pt.y, &st.layout_item_rect(it)));
                        if over_item {
                            SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL));
                            return 1;
                        }
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            if st.drag != DragTarget::None {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                match st.drag {
                    DragTarget::ColorWheel => st.update_from_wheel_point(hwnd, x, y),
                    DragTarget::LayoutItem => {
                        let (ox, oy) = st.drag_layout_offset;
                        let (nx, ny) = st.canvas_point_to_norm(x - ox, y - oy);
                        let sel_id = st.selected_layout_id.clone();
                        if let Some(item) = st.config.layout.item_mut(&sel_id) {
                            item.set_position(nx, ny);
                        }
                        st.commit_layout_change(hwnd, false);
                    }
                    DragTarget::ResizeLayoutWidth => {
                        let sel_id = st.selected_layout_id.clone();
                        if let Some(sel_item) = st.config.layout.item(&sel_id).cloned() {
                            let (cx, _) = st.layout_item_center(&sel_item);
                            let dx = (x - cx).max(8) as f32;
                            let ratio = dx / st.resize_start_dx.max(8.0);
                            let new_sx = quantize_scale(st.resize_start_scale_x * ratio);
                            if let Some(item) = st.config.layout.item_mut(&sel_id) {
                                item.set_scale_x(new_sx);
                            }
                            st.commit_layout_change(hwnd, false);
                        }
                    }
                    DragTarget::ResizeLayoutHeight => {
                        let sel_id = st.selected_layout_id.clone();
                        if let Some(sel_item) = st.config.layout.item(&sel_id).cloned() {
                            let (_, cy) = st.layout_item_center(&sel_item);
                            let dy = (y - cy).max(8) as f32;
                            let ratio = dy / st.resize_start_dy.max(8.0);
                            let new_sy = quantize_scale(st.resize_start_scale_y * ratio);
                            if let Some(item) = st.config.layout.item_mut(&sel_id) {
                                item.set_scale_y(new_sy);
                            }
                            st.commit_layout_change(hwnd, false);
                        }
                    }
                    DragTarget::ResizeLayoutCorner => {
                        let sel_id = st.selected_layout_id.clone();
                        if let Some(sel_item) = st.config.layout.item(&sel_id).cloned() {
                            let (cx, cy) = st.layout_item_center(&sel_item);
                            let dx = (x - cx).max(8) as f32;
                            let dy = (y - cy).max(8) as f32;
                            let new_sx =
                                quantize_scale(st.resize_start_scale_x * (dx / st.resize_start_dx.max(8.0)));
                            let new_sy =
                                quantize_scale(st.resize_start_scale_y * (dy / st.resize_start_dy.max(8.0)));
                            if let Some(item) = st.config.layout.item_mut(&sel_id) {
                                item.set_scale_x(new_sx);
                                item.set_scale_y(new_sy);
                            }
                            st.commit_layout_change(hwnd, false);
                        }
                    }
                    DragTarget::None => {}
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if st.drag != DragTarget::None {
                let prev = st.drag;
                st.drag = DragTarget::None;
                ReleaseCapture();
                if matches!(
                    prev,
                    DragTarget::LayoutItem
                        | DragTarget::ResizeLayoutWidth
                        | DragTarget::ResizeLayoutHeight
                        | DragTarget::ResizeLayoutCorner
                ) {
                    st.commit_layout_change(hwnd, true);
                } else {
                    KillTimer(hwnd, TIMER_DEBOUNCE_PREVIEW);
                    st.send_apply(hwnd, false);
                }
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_DEBOUNCE_PREVIEW {
                KillTimer(hwnd, TIMER_DEBOUNCE_PREVIEW);
                st.send_apply(hwnd, false);
            } else if wparam == TIMER_OPEN_ANIM {
                st.tick_open_animation(hwnd);
            } else if wparam == TIMER_PILL_ANIM {
                st.tick_pill_anim(hwnd);
            } else if wparam == TIMER_SLOT_PARAM_ANIM {
                st.tick_slot_param_anim(hwnd);
            } else if wparam == TIMER_MODE_SPEED_ANIM {
                st.tick_mode_speed_anim(hwnd);
            } else if wparam == TIMER_AUDIO_METER
                && st.active_tab == ActiveTab::Lighting
                && IsWindowVisible(hwnd) != 0
            {
                InvalidateRect(hwnd, &st.mode_pill_rect, 0);
            }
            0
        }
        WM_HSCROLL => {
            let src = lparam as HWND;
            if !src.is_null() {
                InvalidateRect(src, null(), 0);
            }
            // Programmatic TBM_SETPOS during lerp sync must not cancel the anim.
            if st.slider_scroll_guard > 0 {
                return 0;
            }
            if src == st.bright_slider {
                let pos = SendMessageW(st.bright_slider, TBM_GETPOS, 0, 0) as i32;
                let clamped = pos.clamp(0, 100) as u8;
                st.cancel_slot_param_anim(hwnd);
                let contrast = st.live_contrast.min(100);
                if clamped != st.config.brightness
                    || clamped != st.config.active_slot_brightness(st.editing_slot())
                {
                    st.config
                        .set_active_slot_brightness(st.editing_slot(), clamped);
                    st.remember_source_bri_contrast(clamped, contrast);
                    st.save_config_silent();
                    InvalidateRect(hwnd, null(), 0);
                    st.schedule_live_preview(hwnd);
                }
            } else if src == st.contrast_slider {
                let pos = SendMessageW(st.contrast_slider, TBM_GETPOS, 0, 0) as i32;
                let clamped = pos.clamp(0, 100) as u8;
                st.cancel_slot_param_anim(hwnd);
                if clamped != st.live_contrast {
                    st.live_contrast = clamped;
                    st.config
                        .set_active_slot_contrast(st.editing_slot(), clamped);
                    st.remember_source_bri_contrast(st.config.brightness.min(100), clamped);
                    st.save_config_silent();
                    InvalidateRect(hwnd, null(), 0);
                    st.schedule_live_preview(hwnd);
                }
            } else if src == st.light_speed_slider || src == st.set_speed_slider {
                if !st.config.speed_control_enabled() {
                    return 0;
                }
                st.cancel_mode_speed_anim(hwnd);
                let pos = SendMessageW(src, TBM_GETPOS, 0, 0) as i32;
                let speed = AppConfig::slider_to_speed(pos);
                let slot = st.editing_slot();
                if speed != st.config.active_slot_speed(slot) {
                    st.config.set_active_slot_speed(slot, speed);
                    let slider_pos = AppConfig::speed_to_slider(speed) as LPARAM;
                    if src != st.light_speed_slider && !st.light_speed_slider.is_null() {
                        SendMessageW(st.light_speed_slider, TBM_SETPOS, 1, slider_pos);
                        InvalidateRect(st.light_speed_slider, null(), 0);
                    }
                    if src != st.set_speed_slider && !st.set_speed_slider.is_null() {
                        SendMessageW(st.set_speed_slider, TBM_SETPOS, 1, slider_pos);
                        InvalidateRect(st.set_speed_slider, null(), 0);
                    }
                    st.save_config_silent();
                    InvalidateRect(hwnd, null(), 0);
                    if st.needs_effect_engine() {
                        st.sync_effect_engine(hwnd);
                    }
                }
            } else if src == st.light_music_gain_slider || src == st.set_music_gain_slider {
                let pos = SendMessageW(src, TBM_GETPOS, 0, 0) as i32;
                let clamped = pos.clamp(MIN_MUSIC_GAIN as i32, MAX_MUSIC_GAIN as i32) as u16;
                if clamped != st.config.music_gain {
                    st.config.music_gain = clamped;
                    if src != st.light_music_gain_slider && !st.light_music_gain_slider.is_null() {
                        SendMessageW(st.light_music_gain_slider, TBM_SETPOS, 1, clamped as LPARAM);
                        InvalidateRect(st.light_music_gain_slider, null(), 0);
                    }
                    if src != st.set_music_gain_slider && !st.set_music_gain_slider.is_null() {
                        SendMessageW(st.set_music_gain_slider, TBM_SETPOS, 1, clamped as LPARAM);
                        InvalidateRect(st.set_music_gain_slider, null(), 0);
                    }
                    st.save_config_silent();
                    InvalidateRect(hwnd, null(), 0);
                    if st.needs_effect_engine() {
                        st.sync_effect_engine(hwnd);
                    }
                }
            }
            0
        }
        WM_KEYDOWN => {
            if st.open_anim_start.is_some() {
                st.finish_open_animation(hwnd);
            }
            let vk = wparam as u16;
            let ctrl_down = (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
            let next_tab = if ctrl_down && (vk == VK_1 || vk == VK_2 || vk == VK_3) {
                Some(match vk {
                    VK_1 => ActiveTab::Lighting,
                    VK_2 => ActiveTab::Position,
                    _ => ActiveTab::Settings,
                })
            } else if ctrl_down && (vk == VK_LEFT || vk == VK_RIGHT) {
                let cur = match st.active_tab {
                    ActiveTab::Lighting => 0,
                    ActiveTab::Position => 1,
                    ActiveTab::Settings => 2,
                };
                let next = if vk == VK_LEFT {
                    (cur + 2) % 3
                } else {
                    (cur + 1) % 3
                };
                Some(match next {
                    0 => ActiveTab::Lighting,
                    1 => ActiveTab::Position,
                    _ => ActiveTab::Settings,
                })
            } else {
                None
            };
            if let Some(tab) = next_tab {
                if tab != st.active_tab {
                    st.active_tab = tab;
                    st.sync_tab_visibility();
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            // An edit's field frame is painted by this window, so repaint it on focus change.
            if code == EN_SETFOCUS || code == EN_KILLFOCUS {
                let source = lparam as HWND;
                if let Some((_, field)) = st
                    .edit_fields()
                    .into_iter()
                    .find(|(edit, _)| !edit.is_null() && *edit == source)
                {
                    InvalidateRect(hwnd, &field, 0);
                }
            }
            handle_command(hwnd, st, id, code);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_DEBOUNCE_PREVIEW);
            KillTimer(hwnd, TIMER_AUDIO_METER);
            KillTimer(hwnd, TIMER_OPEN_ANIM);
            KillTimer(hwnd, TIMER_PILL_ANIM);
            KillTimer(hwnd, TIMER_SLOT_PARAM_ANIM);
            KillTimer(hwnd, TIMER_MODE_SPEED_ANIM);
            st.slot_param_anim = None;
            st.mode_speed_anim = None;
            st.stop_effect_engine(hwnd);
            st.remove_tray_icon(hwnd);
            st.free_gdi_resources();
            for icon in [st.app_icon_small, st.app_icon_win_small] {
                if !icon.is_null() {
                    DestroyIcon(icon);
                }
            }
            aa::release_caches();
            if !st.app_icon_large.is_null() {
                DestroyIcon(st.app_icon_large);
            }
            if !st.app_icon_splash.is_null() {
                DestroyIcon(st.app_icon_splash);
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(state_ptr));
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn create_child_controls(hwnd: HWND, st: &mut AppState) {
    let hinst = GetModuleHandleW(null());

    // ==================== Lighting Tab Controls ====================
    let init_col = st.config.active_slot_color(0);
    st.hex_edit = CreateWindowExW(
        0,
        to_wide("EDIT").as_ptr(),
        to_wide(&init_col.to_hex()).as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
        0,
        0,
        80,
        24,
        hwnd,
        ID_HEX_EDIT as _,
        hinst,
        null(),
    );

    let make_rgb_edit = |val: u8, id: i32| -> HWND {
        CreateWindowExW(
            0,
            to_wide("EDIT").as_ptr(),
            to_wide(&val.to_string()).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_NUMBER as u32,
            0,
            0,
            50,
            24,
            hwnd,
            id as _,
            hinst,
            null(),
        )
    };
    st.r_edit = make_rgb_edit(init_col.r, ID_R_EDIT);
    st.g_edit = make_rgb_edit(init_col.g, ID_G_EDIT);
    st.b_edit = make_rgb_edit(init_col.b, ID_B_EDIT);

    st.save_custom_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("+ Save").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        60,
        24,
        hwnd,
        ID_SAVE_CUSTOM_BTN as _,
        hinst,
        null(),
    );

    st.bright_slider = CreateWindowExW(
        0,
        TRACKBAR_CLASSW,
        null(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | TBS_HORZ | TBS_AUTOTICKS,
        0,
        0,
        200,
        26,
        hwnd,
        ID_BRIGHT_SLIDER as _,
        hinst,
        null(),
    );
    SendMessageW(st.bright_slider, TBM_SETRANGE, 1, (100 << 16) as LPARAM);
    SendMessageW(
        st.bright_slider,
        TBM_SETPOS,
        1,
        st.config.brightness as LPARAM,
    );

    st.contrast_slider = CreateWindowExW(
        0,
        TRACKBAR_CLASSW,
        null(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | TBS_HORZ | TBS_AUTOTICKS,
        0,
        0,
        200,
        26,
        hwnd,
        ID_CONTRAST_SLIDER as _,
        hinst,
        null(),
    );
    SendMessageW(st.contrast_slider, TBM_SETRANGE, 1, (100 << 16) as LPARAM);
    SendMessageW(
        st.contrast_slider,
        TBM_SETPOS,
        1,
        st.config.active_slot_contrast(st.editing_slot()) as LPARAM,
    );

    st.light_music_gain_slider = CreateWindowExW(
        0,
        TRACKBAR_CLASSW,
        null(),
        WS_CHILD | WS_TABSTOP | TBS_HORZ,
        0,
        0,
        200,
        26,
        hwnd,
        ID_LIGHT_MUSIC_GAIN_SLIDER as _,
        hinst,
        null(),
    );
    let gain_range = ((MAX_MUSIC_GAIN as usize) << 16) | (MIN_MUSIC_GAIN as usize);
    SendMessageW(
        st.light_music_gain_slider,
        TBM_SETRANGE,
        1,
        gain_range as LPARAM,
    );
    SendMessageW(
        st.light_music_gain_slider,
        TBM_SETPOS,
        1,
        st.config.music_gain as LPARAM,
    );

    st.light_speed_slider = CreateWindowExW(
        0,
        TRACKBAR_CLASSW,
        null(),
        WS_CHILD | WS_TABSTOP | TBS_HORZ,
        0,
        0,
        200,
        26,
        hwnd,
        ID_LIGHT_SPEED_SLIDER as _,
        hinst,
        null(),
    );
    SendMessageW(st.light_speed_slider, TBM_SETRANGE, 1, (100 << 16) as LPARAM);
    SendMessageW(
        st.light_speed_slider,
        TBM_SETPOS,
        1,
        AppConfig::speed_to_slider(st.config.speed_for_mode(st.config.mode)) as LPARAM,
    );

    st.power_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide(if st.config.power_on {
            "Turn Lights Off"
        } else {
            "Turn Lights On"
        })
        .as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        148,
        28,
        hwnd,
        ID_POWER_BTN as _,
        hinst,
        null(),
    );

    st.apply_save_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Apply & Save").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        0,
        0,
        124,
        32,
        hwnd,
        ID_APPLY_SAVE_BTN as _,
        hinst,
        null(),
    );

    // ==================== Position Tab Controls (2D Layout + Headers) ====================
    st.pos_sweep_combo = CreateWindowExW(
        0,
        to_wide("COMBOBOX").as_ptr(),
        null(),
        WS_CHILD | WS_TABSTOP | (CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32,
        0,
        0,
        160,
        160,
        hwnd,
        ID_POS_SWEEP_COMBO as _,
        hinst,
        null(),
    );
    for dir in SweepDirection::ALL {
        // The core name keeps its ASCII arrow for the CLI; Russo One has no arrow glyphs.
        let w = to_wide(&dir.display_name().replace("->", "to"));
        SendMessageW(st.pos_sweep_combo, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }

    st.pos_add_fan_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("+ Add Fan").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        92,
        26,
        hwnd,
        ID_POS_ADD_FAN_BTN as _,
        hinst,
        null(),
    );

    st.pos_reset_layout_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Reset Layout").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        94,
        24,
        hwnd,
        ID_POS_RESET_LAYOUT_BTN as _,
        hinst,
        null(),
    );

    st.pos_kind_combo = CreateWindowExW(
        0,
        to_wide("COMBOBOX").as_ptr(),
        null(),
        WS_CHILD | WS_TABSTOP | (CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32,
        0,
        0,
        82,
        140,
        hwnd,
        ID_POS_KIND_COMBO as _,
        hinst,
        null(),
    );
    for kind in LayoutItemKind::ALL {
        let w = to_wide(kind.display_name());
        SendMessageW(st.pos_kind_combo, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }

    st.pos_rotate_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Rot 0°").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        76,
        24,
        hwnd,
        ID_POS_ROTATE_BTN as _,
        hinst,
        null(),
    );

    st.pos_flip_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Flip").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        64,
        24,
        hwnd,
        ID_POS_FLIP_BTN as _,
        hinst,
        null(),
    );

    st.pos_fans_combo = CreateWindowExW(
        0,
        to_wide("COMBOBOX").as_ptr(),
        null(),
        WS_CHILD | WS_TABSTOP | (CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32,
        0,
        0,
        86,
        180,
        hwnd,
        ID_POS_FANS_COMBO as _,
        hinst,
        null(),
    );
    for count in MIN_LAYOUT_FAN_COUNT..=MAX_LAYOUT_FAN_COUNT {
        let lbl = if count == 1 {
            "1 fan".to_string()
        } else {
            format!("{count} fans")
        };
        let w = to_wide(&lbl);
        SendMessageW(st.pos_fans_combo, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }

    st.pos_hub_hdr_combo = CreateWindowExW(
        0,
        to_wide("COMBOBOX").as_ptr(),
        null(),
        WS_CHILD | WS_TABSTOP | (CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32,
        0,
        0,
        98,
        180,
        hwnd,
        ID_POS_HUB_HDR_COMBO as _,
        hinst,
        null(),
    );

    st.pos_remove_fan_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Remove Fan").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        100,
        24,
        hwnd,
        ID_POS_REMOVE_FAN_BTN as _,
        hinst,
        null(),
    );

    st.pos_w_dec_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("\u{2013}").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        22,
        24,
        hwnd,
        ID_POS_W_DEC_BTN as _,
        hinst,
        null(),
    );

    st.pos_w_inc_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("+").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        22,
        24,
        hwnd,
        ID_POS_W_INC_BTN as _,
        hinst,
        null(),
    );

    st.pos_h_dec_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("\u{2013}").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        22,
        24,
        hwnd,
        ID_POS_H_DEC_BTN as _,
        hinst,
        null(),
    );

    st.pos_h_inc_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("+").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        22,
        24,
        hwnd,
        ID_POS_H_INC_BTN as _,
        hinst,
        null(),
    );

    st.hdr_reset_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Reset All to Synced").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        154,
        30,
        hwnd,
        ID_HDR_RESET_BTN as _,
        hinst,
        null(),
    );

    st.hdr_reset_names_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Reset Names").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        132,
        30,
        hwnd,
        ID_HDR_RESET_NAMES_BTN as _,
        hinst,
        null(),
    );

    let headers = st.controller_info.headers.clone();
    st.updating_header_names = true;
    for (idx, h) in headers.iter().enumerate() {
        let hcfg = st
            .config
            .headers
            .iter()
            .find(|c| c.id == h.id)
            .cloned()
            .unwrap_or_else(|| HeaderConfig::for_header(h));

        let check = CreateWindowExW(
            0,
            to_wide("BUTTON").as_ptr(),
            to_wide("").as_ptr(),
            WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            0,
            0,
            20,
            24,
            hwnd,
            (ID_HDR_CHECK_BASE + idx as i32) as _,
            hinst,
            null(),
        );
        SendMessageW(check, BM_SETCHECK, if hcfg.enabled { 1 } else { 0 }, 0);

        let initial_name = hcfg
            .custom_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&h.name);
        let name_edit = CreateWindowExW(
            0,
            to_wide("EDIT").as_ptr(),
            to_wide(initial_name).as_ptr(),
            WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            0,
            0,
            182,
            24,
            hwnd,
            (ID_HDR_NAME_EDIT_BASE + idx as i32) as _,
            hinst,
            null(),
        );

        let (led_edit, order_combo) = match h.kind {
            HeaderKind::Argb5V => {
                let edit = CreateWindowExW(
                    0,
                    to_wide("EDIT").as_ptr(),
                    to_wide(&hcfg.led_count.to_string()).as_ptr(),
                    WS_CHILD | WS_TABSTOP | ES_NUMBER as u32,
                    0,
                    0,
                    80,
                    24,
                    hwnd,
                    (ID_HDR_LED_EDIT_BASE + idx as i32) as _,
                    hinst,
                    null(),
                );
                (edit, null_mut())
            }
            HeaderKind::Rgb12V => {
                let combo = CreateWindowExW(
                    0,
                    to_wide("COMBOBOX").as_ptr(),
                    null(),
                    WS_CHILD | WS_TABSTOP | (CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32,
                    0,
                    0,
                    80,
                    160,
                    hwnd,
                    (ID_HDR_ORDER_COMBO_BASE + idx as i32) as _,
                    hinst,
                    null(),
                );
                for (o_idx, order) in ChannelOrder::ALL.iter().enumerate() {
                    let w = to_wide(order.as_str());
                    SendMessageW(combo, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
                    if *order == hcfg.channel_order {
                        SendMessageW(combo, CB_SETCURSEL, o_idx, 0);
                    }
                }
                (null_mut(), combo)
            }
            HeaderKind::Onboard => (null_mut(), null_mut()),
        };

        st.header_rows.push(HeaderRowControls {
            header_id: h.id.clone(),
            default_name: h.name.clone(),
            check_hwnd: check,
            name_edit_hwnd: name_edit,
            led_edit_hwnd: led_edit,
            order_combo_hwnd: order_combo,
            swatch_rect: zero_rect(),
            row_rect: zero_rect(),
            name_field_rect: zero_rect(),
            led_field_rect: zero_rect(),
        });
    }
    st.updating_header_names = false;
    st.sync_position_inspector();

    // ==================== Settings Tab Controls ====================
    st.mode_combo = CreateWindowExW(
        0,
        to_wide("COMBOBOX").as_ptr(),
        null(),
        WS_CHILD | WS_TABSTOP | (CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32,
        0,
        0,
        240,
        220,
        hwnd,
        ID_MODE_COMBO as _,
        hinst,
        null(),
    );
    let mut selected_idx = 0usize;
    for (idx, m) in st.controller_info.supported_modes.iter().enumerate() {
        let label = to_wide(m.display_name());
        SendMessageW(st.mode_combo, CB_ADDSTRING, 0, label.as_ptr() as LPARAM);
        if *m == st.config.mode {
            selected_idx = idx;
        }
    }
    SendMessageW(st.mode_combo, CB_SETCURSEL, selected_idx, 0);

    st.set_two_color_chk = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Use 2 colors").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        0,
        0,
        150,
        24,
        hwnd,
        ID_SET_TWO_COLOR_CHK as _,
        hinst,
        null(),
    );
    SendMessageW(
        st.set_two_color_chk,
        BM_SETCHECK,
        if st.config.two_color_mode { 1 } else { 0 },
        0,
    );

    st.set_fan_leds_edit = CreateWindowExW(
        0,
        to_wide("EDIT").as_ptr(),
        to_wide(&st.config.leds_per_fan.to_string()).as_ptr(),
        WS_CHILD | WS_TABSTOP | ES_NUMBER as u32,
        0,
        0,
        54,
        24,
        hwnd,
        ID_SET_FAN_LEDS_EDIT as _,
        hinst,
        null(),
    );

    st.set_mode_add_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("+ Add").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        54,
        24,
        hwnd,
        ID_SET_MODE_ADD_BTN as _,
        hinst,
        null(),
    );

    st.set_mode_reset_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Reset").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        54,
        24,
        hwnd,
        ID_SET_MODE_RESET_BTN as _,
        hinst,
        null(),
    );

    st.set_music_gain_slider = CreateWindowExW(
        0,
        TRACKBAR_CLASSW,
        null(),
        WS_CHILD | WS_TABSTOP | TBS_HORZ,
        0,
        0,
        200,
        24,
        hwnd,
        ID_SET_MUSIC_GAIN_SLIDER as _,
        hinst,
        null(),
    );
    let set_gain_range = ((MAX_MUSIC_GAIN as usize) << 16) | (MIN_MUSIC_GAIN as usize);
    SendMessageW(
        st.set_music_gain_slider,
        TBM_SETRANGE,
        1,
        set_gain_range as LPARAM,
    );
    SendMessageW(
        st.set_music_gain_slider,
        TBM_SETPOS,
        1,
        st.config.music_gain as LPARAM,
    );

    st.set_speed_slider = CreateWindowExW(
        0,
        TRACKBAR_CLASSW,
        null(),
        WS_CHILD | WS_TABSTOP | TBS_HORZ,
        0,
        0,
        200,
        26,
        hwnd,
        ID_SET_SPEED_SLIDER as _,
        hinst,
        null(),
    );
    SendMessageW(st.set_speed_slider, TBM_SETRANGE, 1, (100 << 16) as LPARAM);
    SendMessageW(
        st.set_speed_slider,
        TBM_SETPOS,
        1,
        AppConfig::speed_to_slider(st.config.speed_for_mode(st.config.mode)) as LPARAM,
    );

    st.theme_combo = CreateWindowExW(
        0,
        to_wide("COMBOBOX").as_ptr(),
        null(),
        WS_CHILD | WS_TABSTOP | (CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32,
        0,
        0,
        240,
        140,
        hwnd,
        ID_THEME_COMBO as _,
        hinst,
        null(),
    );
    let mut theme_sel = 0usize;
    for (idx, pref) in ThemePreference::ALL.iter().enumerate() {
        let label = to_wide(pref.display_name());
        SendMessageW(st.theme_combo, CB_ADDSTRING, 0, label.as_ptr() as LPARAM);
        if *pref == st.config.theme {
            theme_sel = idx;
        }
    }
    SendMessageW(st.theme_combo, CB_SETCURSEL, theme_sel, 0);

    st.set_bg_chk = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Close button (X) minimizes to tray instead of quitting").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        0,
        0,
        390,
        24,
        hwnd,
        ID_SET_BG_CHK as _,
        hinst,
        null(),
    );
    SendMessageW(
        st.set_bg_chk,
        BM_SETCHECK,
        if st.config.run_in_background { 1 } else { 0 },
        0,
    );

    st.set_startup_chk = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Start automatically with Windows").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        0,
        0,
        360,
        24,
        hwnd,
        ID_SET_STARTUP_CHK as _,
        hinst,
        null(),
    );
    SendMessageW(
        st.set_startup_chk,
        BM_SETCHECK,
        if st.config.apply_at_startup { 1 } else { 0 },
        0,
    );

    st.set_gpu_chk = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Sync lighting with GPU RGB").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        0,
        0,
        220,
        24,
        hwnd,
        ID_SET_GPU_CHK as _,
        hinst,
        null(),
    );
    SendMessageW(
        st.set_gpu_chk,
        BM_SETCHECK,
        if st.config.sync_gpu { 1 } else { 0 },
        0,
    );

    st.set_rescan_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Re-scan Hardware").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        130,
        26,
        hwnd,
        ID_SET_RESCAN_BTN as _,
        hinst,
        null(),
    );

    st.set_install_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Install / Update App").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        158,
        28,
        hwnd,
        ID_SET_INSTALL_BTN as _,
        hinst,
        null(),
    );

    st.set_quit_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Quit Minimal RGB").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        148,
        30,
        hwnd,
        ID_SET_QUIT_BTN as _,
        hinst,
        null(),
    );

    for h in [
        st.bright_slider,
        st.contrast_slider,
        st.light_music_gain_slider,
        st.light_speed_slider,
        st.set_music_gain_slider,
        st.set_speed_slider,
    ] {
        install_trackbar_chrome(h);
        configure_slider_thumb_hit(h, st);
    }
}

unsafe fn handle_command(hwnd: HWND, st: &mut AppState, id: i32, code: u32) {
    match id as usize {
        ID_TRAY_OPEN => {
            restore_window(hwnd);
            return;
        }
        ID_TRAY_TOGGLE_POWER => {
            st.config.power_on = !st.config.power_on;
            st.sync_power_button();
            st.save_config_silent();
            InvalidateRect(hwnd, null(), 0);
            st.send_apply(hwnd, false);
            return;
        }
        ID_TRAY_SYNC_NOW => {
            st.send_apply(hwnd, false);
            return;
        }
        ID_TRAY_QUIT => {
            st.force_quit = true;
            st.save_config_silent();
            DestroyWindow(hwnd);
            return;
        }
        _ => {}
    }

    match id {
        ID_HEX_EDIT if code == EN_CHANGE => {
            if st.updating_color_inputs {
                return;
            }
            let text = read_window_text(st.hex_edit);
            if let Some(rgb) = Rgb::from_hex(&text) {
                st.set_color_and_apply_now(hwnd, rgb, st.hex_edit);
            }
        }
        ID_R_EDIT | ID_G_EDIT | ID_B_EDIT if code == EN_CHANGE => {
            if st.updating_color_inputs {
                return;
            }
            let r_txt = read_window_text(st.r_edit);
            let g_txt = read_window_text(st.g_edit);
            let b_txt = read_window_text(st.b_edit);
            if let (Ok(r), Ok(g), Ok(b)) = (
                r_txt.trim().parse::<u16>(),
                g_txt.trim().parse::<u16>(),
                b_txt.trim().parse::<u16>(),
            ) {
                let rgb = Rgb::new(r.min(255) as u8, g.min(255) as u8, b.min(255) as u8);
                let src = match id {
                    ID_R_EDIT => st.r_edit,
                    ID_G_EDIT => st.g_edit,
                    _ => st.b_edit,
                };
                st.set_color_and_apply_now(hwnd, rgb, src);
            }
        }
        ID_SAVE_CUSTOM_BTN => {
            st.save_current_to_next_custom_slot(hwnd);
        }
        ID_MODE_COMBO if code == CBN_SELCHANGE => {
            let sel = SendMessageW(st.mode_combo, CB_GETCURSEL, 0, 0) as usize;
            if let Some(&mode) = st.controller_info.supported_modes.get(sel) {
                st.apply_lighting_mode(hwnd, mode);
            }
        }
        ID_SET_FAN_LEDS_EDIT if code == EN_CHANGE && !st.updating_fan_leds => {
            if let Ok(val) = read_window_text(st.set_fan_leds_edit).trim().parse::<u16>() {
                let clamped = val.clamp(MIN_LEDS_PER_FAN, MAX_LEDS_PER_FAN);
                if clamped != st.config.leds_per_fan {
                    st.config.leds_per_fan = clamped;
                    st.save_config_silent();
                    st.send_apply(hwnd, false);
                }
            }
        }
        ID_SET_TWO_COLOR_CHK => {
            let checked = SendMessageW(st.set_two_color_chk, BM_GETCHECK, 0, 0) != 0;
            st.config.set_two_color_mode(checked);
            if !checked {
                st.active_color_slot = 0;
            }
            st.cancel_slot_param_anim(hwnd);
            st.config.adopt_slot_brightness(st.editing_slot());
            st.live_contrast = st.config.active_slot_contrast(st.editing_slot());
            st.hsv = st.editing_color().to_hsv();
            st.sync_color_inputs(null_mut());
            st.sync_brightness_slider();
            st.sync_contrast_slider();
            st.layout_controls(hwnd);
            st.save_config_silent();
            InvalidateRect(hwnd, null(), 0);
            st.send_apply(hwnd, false);
        }
        ID_SET_MODE_ADD_BTN => {
            st.add_mode_colour_on_lighting(hwnd);
        }
        ID_SET_MODE_RESET_BTN => {
            st.config.clear_mode_colors(st.config.mode);
            st.hsv = st.editing_color().to_hsv();
            st.sync_color_inputs(null_mut());
            st.save_config_silent();
            InvalidateRect(hwnd, null(), 0);
            st.send_apply(hwnd, false);
        }
        ID_THEME_COMBO if code == CBN_SELCHANGE => {
            let sel = SendMessageW(st.theme_combo, CB_GETCURSEL, 0, 0) as usize;
            if let Some(&pref) = ThemePreference::ALL.get(sel) {
                st.config.theme = pref;
                st.save_config_silent();
                st.apply_theme_live(hwnd);
            }
        }
        ID_POWER_BTN => {
            st.config.power_on = !st.config.power_on;
            st.sync_power_button();
            st.save_config_silent();
            InvalidateRect(hwnd, null(), 0);
            st.send_apply(hwnd, false);
        }
        ID_APPLY_SAVE_BTN => {
            st.save_config_silent();
            st.send_apply(hwnd, true);
        }
        ID_POS_SWEEP_COMBO if code == CBN_SELCHANGE => {
            let sel = SendMessageW(st.pos_sweep_combo, CB_GETCURSEL, 0, 0) as usize;
            if let Some(&dir) = SweepDirection::ALL.get(sel) {
                st.config.layout.sweep_direction = dir;
                st.commit_layout_change(hwnd, true);
            }
        }
        ID_POS_ADD_FAN_BTN => {
            // Link the newly added fan to the selected item's physical header (or first ARGB header)
            let sel_src = st
                .layout_item_source_header_id(&st.selected_layout_id)
                .to_string();
            let parent_hdr = if st.controller_info.headers.iter().any(|h| h.id == sel_src) {
                sel_src
            } else {
                st.controller_info
                    .headers
                    .iter()
                    .find(|h| h.kind == HeaderKind::Argb5V)
                    .or_else(|| st.controller_info.headers.first())
                    .map(|h| h.id.clone())
                    .unwrap_or_default()
            };
            if !parent_hdr.is_empty() {
                let new_id = st.config.layout.add_hub_fan(&parent_hdr);
                st.selected_layout_id = new_id;
                st.sync_position_inspector();
                st.commit_layout_change(hwnd, true);
                let parent_name = st.header_display_name(&parent_hdr);
                st.status_is_error = false;
                st.status_line =
                    format!("Added fan on {parent_name} hub · Drag to place or change Hub header");
                InvalidateRect(hwnd, null(), 0);
            }
        }
        ID_POS_REMOVE_FAN_BTN => {
            let sel_id = st.selected_layout_id.clone();
            let parent_hdr = st
                .config
                .layout
                .item(&sel_id)
                .map(|it| it.source_header_id().to_string())
                .unwrap_or_default();
            // Only the selected item: drop one daisy-chained fan, or delete one hub fan tile.
            match st.config.layout.remove_one_fan(&sel_id) {
                Some(RemoveOneFan::Decremented { remaining }) => {
                    st.sync_position_inspector();
                    st.commit_layout_change(hwnd, true);
                    st.status_is_error = false;
                    st.status_line = if remaining == 1 {
                        "Removed one fan · 1 fan left on this item".into()
                    } else {
                        format!("Removed one fan · {remaining} fans left on this item")
                    };
                    InvalidateRect(hwnd, null(), 0);
                }
                Some(RemoveOneFan::RemovedHubItem) => {
                    st.selected_layout_id = parent_hdr;
                    st.ensure_layout_defaults();
                    st.sync_position_inspector();
                    st.commit_layout_change(hwnd, true);
                    st.status_is_error = false;
                    st.status_line = "Removed selected hub fan".into();
                    InvalidateRect(hwnd, null(), 0);
                }
                None => {}
            }
        }
        ID_POS_HUB_HDR_COMBO if code == CBN_SELCHANGE => {
            let sel = SendMessageW(st.pos_hub_hdr_combo, CB_GETCURSEL, 0, 0) as usize;
            if let Some(target_hdr) = st.controller_info.headers.get(sel).map(|h| h.id.clone()) {
                let sel_id = st.selected_layout_id.clone();
                if let Some(item) = st.config.layout.item_mut(&sel_id) {
                    if item.is_hub_fan() {
                        item.header_id = Some(target_hdr.clone());
                    }
                }
                st.sync_position_inspector();
                st.commit_layout_change(hwnd, true);
                InvalidateRect(hwnd, null(), 0);
            }
        }
        ID_POS_RESET_LAYOUT_BTN => {
            let include_gpu = st.has_layout_gpu();
            let hdrs = st.controller_info.headers.clone();
            let cfgs = st.config.headers.clone();
            st.config.layout.reset_defaults(&hdrs, include_gpu, &cfgs);
            st.ensure_layout_defaults();
            st.sync_position_inspector();
            st.commit_layout_change(hwnd, true);
        }
        ID_POS_KIND_COMBO if code == CBN_SELCHANGE => {
            let sel = SendMessageW(st.pos_kind_combo, CB_GETCURSEL, 0, 0) as usize;
            if let Some(&kind) = LayoutItemKind::ALL.get(sel) {
                let sel_id = st.selected_layout_id.clone();
                if let Some(item) = st.config.layout.item_mut(&sel_id) {
                    item.kind = kind;
                }
                st.sync_position_inspector();
                st.commit_layout_change(hwnd, true);
            }
        }
        ID_POS_ROTATE_BTN => {
            let sel_id = st.selected_layout_id.clone();
            if let Some(item) = st.config.layout.item_mut(&sel_id) {
                item.rotate_90_cw();
            }
            st.sync_position_inspector();
            st.commit_layout_change(hwnd, true);
        }
        ID_POS_FLIP_BTN => {
            let sel_id = st.selected_layout_id.clone();
            if let Some(item) = st.config.layout.item_mut(&sel_id) {
                item.reversed = !item.reversed;
            }
            st.sync_position_inspector();
            st.commit_layout_change(hwnd, true);
        }
        ID_POS_FANS_COMBO if code == CBN_SELCHANGE => {
            let sel = SendMessageW(st.pos_fans_combo, CB_GETCURSEL, 0, 0);
            if sel >= 0 {
                let count = (MIN_LAYOUT_FAN_COUNT as isize + sel) as u8;
                let sel_id = st.selected_layout_id.clone();
                if let Some(item) = st.config.layout.item_mut(&sel_id) {
                    item.set_fan_count(count);
                }
                st.sync_position_inspector();
                st.commit_layout_change(hwnd, true);
            }
        }
        ID_POS_W_DEC_BTN => {
            let sel_id = st.selected_layout_id.clone();
            if let Some(item) = st.config.layout.item_mut(&sel_id) {
                item.adjust_scale_x(-0.15);
            }
            st.commit_layout_change(hwnd, true);
        }
        ID_POS_W_INC_BTN => {
            let sel_id = st.selected_layout_id.clone();
            if let Some(item) = st.config.layout.item_mut(&sel_id) {
                item.adjust_scale_x(0.15);
            }
            st.commit_layout_change(hwnd, true);
        }
        ID_POS_H_DEC_BTN => {
            let sel_id = st.selected_layout_id.clone();
            if let Some(item) = st.config.layout.item_mut(&sel_id) {
                item.adjust_scale_y(-0.15);
            }
            st.commit_layout_change(hwnd, true);
        }
        ID_POS_H_INC_BTN => {
            let sel_id = st.selected_layout_id.clone();
            if let Some(item) = st.config.layout.item_mut(&sel_id) {
                item.adjust_scale_y(0.15);
            }
            st.commit_layout_change(hwnd, true);
        }
        ID_HDR_RESET_BTN => {
            for h in &mut st.config.headers {
                h.enabled = true;
                h.color_override = None;
            }
            for row in &st.header_rows {
                SendMessageW(row.check_hwnd, BM_SETCHECK, 1, 0);
            }
            st.save_config_silent();
            InvalidateRect(hwnd, null(), 0);
            st.send_apply(hwnd, false);
        }
        ID_HDR_RESET_NAMES_BTN => {
            for h in &mut st.config.headers {
                h.custom_name = None;
            }
            st.updating_header_names = true;
            for row in &st.header_rows {
                let w = to_wide(&row.default_name);
                SetWindowTextW(row.name_edit_hwnd, w.as_ptr());
            }
            st.updating_header_names = false;
            st.save_config_silent();
            InvalidateRect(hwnd, &st.pos_canvas_rect, 0);
            InvalidateRect(hwnd, &st.pos_toolbar_rect, 0);
        }
        ID_SET_BG_CHK => {
            let checked = SendMessageW(st.set_bg_chk, BM_GETCHECK, 0, 0) != 0;
            st.config.run_in_background = checked;
            if checked {
                st.install_tray_icon(hwnd);
            } else {
                st.remove_tray_icon(hwnd);
            }
            // Close-to-tray must not rewrite Startup: logon always uses --minimized.
            st.save_config_silent();
        }
        ID_SET_STARTUP_CHK => {
            let checked = SendMessageW(st.set_startup_chk, BM_GETCHECK, 0, 0) != 0;
            st.config.apply_at_startup = checked;
            if let Ok(exe) = preferred_startup_exe() {
                let _ = set_startup_enabled(checked, &exe);
            }
            st.save_config_silent();
        }
        ID_SET_GPU_CHK => {
            let checked = SendMessageW(st.set_gpu_chk, BM_GETCHECK, 0, 0) != 0;
            st.config.sync_gpu = checked;
            st.save_config_silent();
            InvalidateRect(hwnd, null(), 0);
            if checked || st.effect_engine.is_some() {
                st.send_apply(hwnd, false);
            }
        }
        ID_SET_RESCAN_BTN => {
            st.rescan_hardware(hwnd);
        }
        ID_SET_INSTALL_BTN => {
            let res = std::env::current_exe()
                .map_err(|e| e.to_string())
                .and_then(|exe| install_windows_app(&exe));
            match res {
                Ok(r) => {
                    st.install_status_note = format!("Installed: {}", r.exe_path.display());
                    if st.config.apply_at_startup {
                        let _ = set_startup_enabled(true, &r.exe_path);
                    }
                    InvalidateRect(hwnd, null(), 0);
                }
                Err(e) => {
                    st.install_status_note = format!("Install error: {e}");
                    InvalidateRect(hwnd, null(), 0);
                }
            }
        }
        ID_SET_QUIT_BTN => {
            st.force_quit = true;
            st.save_config_silent();
            DestroyWindow(hwnd);
        }
        _ => {
            if (ID_HDR_CHECK_BASE..ID_HDR_NAME_EDIT_BASE).contains(&id) {
                let idx = (id - ID_HDR_CHECK_BASE) as usize;
                if let Some(row) = st.header_rows.get(idx) {
                    let checked = SendMessageW(row.check_hwnd, BM_GETCHECK, 0, 0) != 0;
                    if let Some(hcfg) = st
                        .config
                        .headers
                        .iter_mut()
                        .find(|c| c.id == row.header_id)
                    {
                        hcfg.enabled = checked;
                    }
                    st.save_config_silent();
                    InvalidateRect(hwnd, &st.pos_canvas_rect, 0);
                    st.send_apply(hwnd, false);
                }
            } else if (ID_HDR_NAME_EDIT_BASE..ID_HDR_LED_EDIT_BASE).contains(&id)
                && code == EN_SETFOCUS
            {
                let idx = (id - ID_HDR_NAME_EDIT_BASE) as usize;
                if let Some(row) = st.header_rows.get(idx) {
                    if st.selected_layout_id != row.header_id {
                        st.selected_layout_id = row.header_id.clone();
                        st.sync_position_inspector();
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
            } else if (ID_HDR_NAME_EDIT_BASE..ID_HDR_LED_EDIT_BASE).contains(&id)
                && code == EN_CHANGE
            {
                if st.updating_header_names {
                    return;
                }
                let idx = (id - ID_HDR_NAME_EDIT_BASE) as usize;
                if let Some(row) = st.header_rows.get(idx) {
                    let txt = read_window_text(row.name_edit_hwnd);
                    let trimmed = txt.trim();
                    if let Some(hcfg) = st
                        .config
                        .headers
                        .iter_mut()
                        .find(|c| c.id == row.header_id)
                    {
                        hcfg.custom_name =
                            if trimmed.is_empty() || trimmed == row.default_name {
                                None
                            } else {
                                Some(trimmed.to_string())
                            };
                    }
                    st.save_config_silent();
                    InvalidateRect(hwnd, &st.pos_canvas_rect, 0);
                    InvalidateRect(hwnd, &st.pos_toolbar_rect, 0);
                }
            } else if (ID_HDR_LED_EDIT_BASE..ID_HDR_ORDER_COMBO_BASE).contains(&id)
                && code == EN_SETFOCUS
            {
                let idx = (id - ID_HDR_LED_EDIT_BASE) as usize;
                if let Some(row) = st.header_rows.get(idx) {
                    if st.selected_layout_id != row.header_id {
                        st.selected_layout_id = row.header_id.clone();
                        st.sync_position_inspector();
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
            } else if (ID_HDR_LED_EDIT_BASE..ID_HDR_ORDER_COMBO_BASE).contains(&id)
                && code == EN_CHANGE
            {
                let idx = (id - ID_HDR_LED_EDIT_BASE) as usize;
                if let Some(row) = st.header_rows.get(idx) {
                    let txt = read_window_text(row.led_edit_hwnd);
                    if let Ok(n) = txt.trim().parse::<u16>() {
                        if let Some(hcfg) = st
                            .config
                            .headers
                            .iter_mut()
                            .find(|c| c.id == row.header_id)
                        {
                            hcfg.led_count = n.clamp(1, 512);
                        }
                        st.save_config_silent();
                        st.schedule_live_preview(hwnd);
                    }
                }
            } else if id >= ID_HDR_ORDER_COMBO_BASE && code == CBN_SELCHANGE {
                let idx = (id - ID_HDR_ORDER_COMBO_BASE) as usize;
                if let Some(row) = st.header_rows.get(idx) {
                    let sel = SendMessageW(row.order_combo_hwnd, CB_GETCURSEL, 0, 0) as usize;
                    if let Some(&order) = ChannelOrder::ALL.get(sel) {
                        if let Some(hcfg) = st
                            .config
                            .headers
                            .iter_mut()
                            .find(|c| c.id == row.header_id)
                        {
                            hcfg.channel_order = order;
                        }
                        st.save_config_silent();
                        st.send_apply(hwnd, false);
                    }
                }
            }
        }
    }
}

fn preferred_startup_exe() -> std::io::Result<std::path::PathBuf> {
    let installed = installed_exe_path();
    if installed.exists() {
        Ok(installed)
    } else {
        std::env::current_exe()
    }
}

fn plate_brush(st: &AppState, fill: COLORREF) -> HBRUSH {
    if fill == st.theme.surface_alt {
        st.surface_alt_brush
    } else if fill == st.theme.surface {
        st.surface_brush
    } else {
        st.input_brush
    }
}

/// The frosted panel a child control sits on, as `(fill, alpha)`. A control repaints its own
/// rectangle, so it must lay down the same plate as the panel behind it or the pixels outside
/// its rounded corners show up as a mismatched box.
fn control_plate(st: &AppState, ctrl: HWND) -> Option<(COLORREF, u8)> {
    let card = (st.theme.surface, st.theme.card_alpha);

    // Header table rows: opaque plate + matching child chrome (no nested input_bg spots).
    if let Some(row) = st.header_rows.iter().find(|row| {
        row.check_hwnd == ctrl
            || row.order_combo_hwnd == ctrl
            || row.name_edit_hwnd == ctrl
            || row.led_edit_hwnd == ctrl
    }) {
        let selected =
            row.header_id == st.layout_item_source_header_id(&st.selected_layout_id);
        return Some(if selected {
            (st.theme.surface_alt, 255)
        } else {
            (st.theme.surface, 255)
        });
    }

    // Lighting panel and Position inspector are frosted in both themes.
    let on_panel = [
        st.save_custom_btn,
        st.bright_slider,
        st.contrast_slider,
        st.light_music_gain_slider,
        st.light_speed_slider,
        st.power_btn,
        st.pos_kind_combo,
        st.pos_rotate_btn,
        st.pos_flip_btn,
        st.pos_fans_combo,
        st.pos_hub_hdr_combo,
        st.pos_remove_fan_btn,
        st.pos_w_dec_btn,
        st.pos_w_inc_btn,
        st.pos_h_dec_btn,
        st.pos_h_inc_btn,
    ]
    .contains(&ctrl);
    if on_panel {
        return Some(card);
    }

    // Settings cards are only panels in dark; light Settings sits on the open backdrop.
    let on_settings_card = [
        st.mode_combo,
        st.theme_combo,
        st.set_two_color_chk,
        st.set_mode_add_btn,
        st.set_mode_reset_btn,
        st.set_music_gain_slider,
        st.set_speed_slider,
        st.set_bg_chk,
        st.set_startup_chk,
        st.set_gpu_chk,
        st.set_rescan_btn,
        st.set_install_btn,
    ]
    .contains(&ctrl);
    if on_settings_card && st.theme.dark {
        return Some(card);
    }
    None
}

fn is_trackbar_ctrl(st: &AppState, ctrl: HWND) -> bool {
    ctrl == st.bright_slider
        || ctrl == st.contrast_slider
        || ctrl == st.light_music_gain_slider
        || ctrl == st.set_music_gain_slider
        || ctrl == st.light_speed_slider
        || ctrl == st.set_speed_slider
}

/// Store a larger circular grab radius for the subclassed trackbar proc.
/// Painted thumb size/shape stays the same — only the click/drag near-zone grows.
unsafe fn configure_slider_thumb_hit(hwnd: HWND, st: &AppState) {
    if hwnd.is_null() {
        return;
    }
    let hit_r = (st.s(SLIDER_THUMB_HIT_CSS) / 2).max(12);
    let _ = SetPropW(hwnd, trackbar_hit_prop().as_ptr(), hit_r as usize as _);
}

unsafe fn configure_all_slider_thumb_hits(st: &AppState) {
    for h in [
        st.bright_slider,
        st.contrast_slider,
        st.light_music_gain_slider,
        st.light_speed_slider,
        st.set_music_gain_slider,
        st.set_speed_slider,
    ] {
        configure_slider_thumb_hit(h, st);
    }
}

/// Show/hide Amp vs Speed without an intermediate stock-trackbar paint (white channel line).
/// Hide the outgoing control first (no redraw), enable/position the incoming while hidden,
/// then show with `SWP_NOREDRAW` and invalidate so only our custom-draw path paints.
///
/// Important: do **not** use `IsWindowVisible` to decide whether to clear `WS_VISIBLE`.
/// While the main window is still hidden (`WM_CREATE` → `start_open_animation`),
/// `IsWindowVisible(child)` is false even when the child itself has `WS_VISIBLE` —
/// skipping the hide left Speed painted on top of the open splash.
unsafe fn swap_rate_sliders(
    amp: HWND,
    speed: HWND,
    want_amp: bool,
    want_speed: bool,
    speed_enabled: bool,
) {
    let style_visible = |h: HWND| -> bool {
        !h.is_null() && (GetWindowLongPtrW(h, GWL_STYLE) & WS_VISIBLE as isize) != 0
    };
    let hide = |h: HWND| {
        if !style_visible(h) {
            return;
        }
        SetWindowPos(
            h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_HIDEWINDOW | SWP_NOREDRAW,
        );
    };
    let show = |h: HWND| {
        if h.is_null() {
            return;
        }
        if !style_visible(h) {
            SetWindowPos(
                h,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOZORDER
                    | SWP_NOACTIVATE
                    | SWP_SHOWWINDOW
                    | SWP_NOREDRAW,
            );
        }
        InvalidateRect(h, null(), 0);
    };

    if !want_amp {
        hide(amp);
    }
    if !want_speed {
        hide(speed);
    }
    if !speed.is_null() {
        EnableWindow(speed, if speed_enabled { 1 } else { 0 });
    }
    if want_amp {
        show(amp);
    }
    if want_speed {
        show(speed);
    }
}

fn trackbar_old_proc_prop() -> &'static [u16] {
    static NAME: OnceLock<Vec<u16>> = OnceLock::new();
    NAME.get_or_init(|| to_wide("MinimalRgbTrackbarProc"))
}

fn trackbar_hit_prop() -> &'static [u16] {
    static NAME: OnceLock<Vec<u16>> = OnceLock::new();
    NAME.get_or_init(|| to_wide("MinimalRgbTrackbarHit"))
}

/// Kill the stock trackbar's white erase/channel flash. Paint still goes through
/// the parent's `NM_CUSTOMDRAW` (`CDRF_SKIPDEFAULT`).
unsafe fn install_trackbar_chrome(trackbar: HWND) {
    if trackbar.is_null() {
        return;
    }
    let prop = trackbar_old_proc_prop().as_ptr();
    if !GetPropW(trackbar, prop).is_null() {
        return;
    }
    let proc_addr = trackbar_chrome_proc as *const () as isize;
    let old = SetWindowLongPtrW(trackbar, GWLP_WNDPROC, proc_addr);
    SetPropW(trackbar, prop, old as _);
}

/// If the click is near the painted thumb centre but outside the native thumb rect,
/// rewrite the point to the thumb centre so the stock control starts a drag.
/// Centre matches custom-draw (`TBM_GETPOS` + track inset) so a zero-size native thumb
/// still gets a usable circular grab zone.
unsafe fn remap_near_thumb_click(hwnd: HWND, lparam: LPARAM) -> LPARAM {
    let hit = GetPropW(hwnd, trackbar_hit_prop().as_ptr()) as isize;
    let hit_r = if hit > 0 { hit as i32 } else { 14 };
    let x = (lparam & 0xFFFF) as i16 as i32;
    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

    let mut client: RECT = zeroed();
    GetClientRect(hwnd, &mut client);
    let cw = client.right - client.left;
    let ch = client.bottom - client.top;
    if cw <= 4 || ch <= 0 {
        return lparam;
    }

    // Prefer the live native thumb when it has size; otherwise synthesize like paint does.
    let mut thumb: RECT = zeroed();
    SendMessageW(hwnd, TBM_GETTHUMBRECT, 0, &mut thumb as *mut RECT as LPARAM);
    let (cx, cy) = if thumb.right > thumb.left && thumb.bottom > thumb.top {
        (
            thumb.left + (thumb.right - thumb.left) / 2,
            thumb.top + (thumb.bottom - thumb.top) / 2,
        )
    } else {
        let min_v = SendMessageW(hwnd, TBM_GETRANGEMIN, 0, 0) as i32;
        let max_v = SendMessageW(hwnd, TBM_GETRANGEMAX, 0, 0) as i32;
        let pos_v = SendMessageW(hwnd, TBM_GETPOS, 0, 0) as i32;
        let span = (max_v - min_v).max(1) as f32;
        let frac = ((pos_v - min_v) as f32 / span).clamp(0.0, 1.0);
        let pad = hit_r.max(8);
        let track_l = pad.min(cw / 4);
        let track_r = (cw - pad).max(track_l + 4);
        let cx = track_l + ((track_r - track_l) as f32 * frac).round() as i32;
        (cx, ch / 2)
    };

    let dx = x - cx;
    let dy = y - cy;
    if dx * dx + dy * dy > hit_r * hit_r {
        return lparam;
    }
    // Already on the native thumb — leave alone.
    if thumb.right > thumb.left
        && x >= thumb.left
        && x < thumb.right
        && y >= thumb.top
        && y < thumb.bottom
    {
        return lparam;
    }
    let packed = ((cy as u32 & 0xFFFF) << 16) | (cx as u32 & 0xFFFF);
    packed as LPARAM
}

unsafe extern "system" fn trackbar_chrome_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let prop = trackbar_old_proc_prop().as_ptr();
    let old = GetPropW(hwnd, prop);
    let old_proc: WNDPROC = if old.is_null() {
        None
    } else {
        Some(core::mem::transmute(old))
    };
    let forward = |msg: u32, wparam: WPARAM, lparam: LPARAM| -> LRESULT {
        if let Some(proc) = old_proc {
            CallWindowProcW(Some(proc), hwnd, msg, wparam, lparam)
        } else {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    };
    match msg {
        WM_ERASEBKGND => 1,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let lp = remap_near_thumb_click(hwnd, lparam);
            forward(msg, wparam, lp)
        }
        WM_NCDESTROY => {
            if let Some(proc) = old_proc {
                SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc as *const () as isize);
            }
            RemovePropW(hwnd, prop);
            RemovePropW(hwnd, trackbar_hit_prop().as_ptr());
            forward(msg, wparam, lparam)
        }
        _ => forward(msg, wparam, lparam),
    }
}

unsafe fn paint_control_backdrop(
    st: &AppState,
    parent: HWND,
    ctrl: HWND,
    hdc: HDC,
    rc: &RECT,
) {
    let w = (rc.right - rc.left).max(1);
    let h = (rc.bottom - rc.top).max(1);
    let mut drawn_wave = false;
    if !st.bg_wave_bmp.is_null() {
        let mut wr: RECT = zeroed();
        if GetWindowRect(ctrl, &mut wr) != 0 {
            let mut tl = POINT {
                x: wr.left,
                y: wr.top,
            };
            ScreenToClient(parent, &mut tl);
            let wave_dc = CreateCompatibleDC(hdc);
            let old_bmp = SelectObject(wave_dc, st.bg_wave_bmp as _);
            BitBlt(
                hdc,
                rc.left,
                rc.top,
                w,
                h,
                wave_dc,
                tl.x.max(0),
                tl.y.max(0),
                SRCCOPY,
            );
            SelectObject(wave_dc, old_bmp);
            DeleteDC(wave_dc);
            drawn_wave = true;
        }
    }
    if !drawn_wave {
        let br = if let Some((fill, _)) = control_plate(st, ctrl) {
            plate_brush(st, fill)
        } else {
            st.bg_brush
        };
        FillRect(hdc, rc, br);
        return;
    }
    if let Some((fill, alpha)) = control_plate(st, ctrl) {
        if alpha >= 255 {
            let br = plate_brush(st, fill);
            FillRect(hdc, rc, br);
        } else {
            alpha_fill_rect(hdc, rc, fill, alpha);
        }
    }
}

/// Subclass owner-draw ComboBoxes so the closed field is fully custom-painted.
/// Win32 otherwise draws a hard rectangular (often white) frame around the control.
unsafe fn install_premium_combo_chrome(combo: HWND) {
    if combo.is_null() {
        return;
    }
    // Strip classic 3D / client-edge chrome that reads as a white box in dark UI.
    let ex = GetWindowLongPtrW(combo, GWL_EXSTYLE);
    let edge = (WS_EX_CLIENTEDGE | WS_EX_STATICEDGE) as isize;
    if (ex & edge) != 0 {
        SetWindowLongPtrW(combo, GWL_EXSTYLE, ex & !edge);
    }
    let style = GetWindowLongPtrW(combo, GWL_STYLE);
    if (style & WS_BORDER as isize) != 0 {
        SetWindowLongPtrW(combo, GWL_STYLE, style & !(WS_BORDER as isize));
    }

    let current = GetWindowLongPtrW(combo, GWLP_WNDPROC);
    let proc_addr = combo_chrome_proc as *const () as isize;
    if current != proc_addr {
        let old = SetWindowLongPtrW(combo, GWLP_WNDPROC, proc_addr);
        SetWindowLongPtrW(combo, GWLP_USERDATA, old);
    }
    SetWindowPos(
        combo,
        null_mut(),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
    );
    InvalidateRect(combo, null(), 1);
    install_combo_list_chrome(combo);
}

fn edit_old_proc_prop() -> &'static [u16] {
    static NAME: OnceLock<Vec<u16>> = OnceLock::new();
    NAME.get_or_init(|| to_wide("MinimalRgbEditProc"))
}

/// Have an edit field show its text the way every label is drawn. An edit control draws its
/// own text with GDI, which next to the smoothed labels looks blocky and colour-fringed.
unsafe fn install_edit_text_smoothing(edit: HWND) {
    let proc_addr = edit_text_proc as *const () as isize;
    if GetWindowLongPtrW(edit, GWLP_WNDPROC) != proc_addr {
        let old = SetWindowLongPtrW(edit, GWLP_WNDPROC, proc_addr);
        SetPropW(edit, edit_old_proc_prop().as_ptr(), old as _);
    }
}

/// Paints an edit field's text while it is not being edited. With the keyboard focus the
/// control draws itself, since the caret and the selection are its own.
unsafe extern "system" fn edit_text_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let old = GetPropW(hwnd, edit_old_proc_prop().as_ptr()) as isize;
    let old_proc: WNDPROC = if old == 0 {
        None
    } else {
        Some(core::mem::transmute(old))
    };
    let forward = || match old_proc {
        Some(_) => CallWindowProcW(old_proc, hwnd, msg, wparam, lparam),
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    };
    match msg {
        WM_PAINT if GetFocus() != hwnd && IsWindowEnabled(hwnd) != 0 => {
            let Some(st_ptr) = combo_parent_state(hwnd) else {
                return forward();
            };
            let st = &*st_ptr;
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            if let Some(buf) = Buffered::begin(hdc, &rc) {
                let fill_br = control_plate(st, hwnd)
                    .map(|(fill, _)| plate_brush(st, fill))
                    .unwrap_or(st.input_brush);
                FillRect(buf.dc, &rc, fill_br);
                // An edit control starts its text at the top-left corner of its client area.
                draw_text(
                    buf.dc,
                    st.font_regular,
                    st.theme.text,
                    &read_window_text(hwnd),
                    &rc,
                    DT_LEFT | DT_SINGLELINE,
                );
                buf.finish();
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE => {
            let r = forward();
            InvalidateRect(hwnd, null(), 0);
            r
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, old);
            RemovePropW(hwnd, edit_old_proc_prop().as_ptr());
            forward()
        }
        _ => forward(),
    }
}

fn list_old_proc_prop() -> &'static [u16] {
    static NAME: OnceLock<Vec<u16>> = OnceLock::new();
    NAME.get_or_init(|| to_wide("MinimalRgbListProc"))
}

fn list_owner_prop() -> &'static [u16] {
    static NAME: OnceLock<Vec<u16>> = OnceLock::new();
    NAME.get_or_init(|| to_wide("MinimalRgbListOwner"))
}

/// Subclass a combo's popup list so its 1px frame is ours. The themed list box paints that
/// frame in the system accent blue whenever the list is hot or focused, which is always
/// while it is open.
unsafe fn install_combo_list_chrome(combo: HWND) {
    let mut cbi: COMBOBOXINFO = zeroed();
    cbi.cbSize = size_of::<COMBOBOXINFO>() as u32;
    if GetComboBoxInfo(combo, &mut cbi) == 0 || cbi.hwndList.is_null() {
        return;
    }
    let list = cbi.hwndList;
    SetPropW(list, list_owner_prop().as_ptr(), GetParent(combo) as _);
    let proc_addr = combo_list_chrome_proc as *const () as isize;
    if GetWindowLongPtrW(list, GWLP_WNDPROC) != proc_addr {
        let old = SetWindowLongPtrW(list, GWLP_WNDPROC, proc_addr);
        SetPropW(list, list_old_proc_prop().as_ptr(), old as _);
    }
}

unsafe fn paint_combo_list_frame(list: HWND) {
    let owner = GetPropW(list, list_owner_prop().as_ptr()) as HWND;
    if owner.is_null() {
        return;
    }
    let st_ptr = GetWindowLongPtrW(owner, GWLP_USERDATA) as *const AppState;
    if st_ptr.is_null() {
        return;
    }
    let mut wr: RECT = zeroed();
    if GetWindowRect(list, &mut wr) == 0 {
        return;
    }
    let hdc = GetWindowDC(list);
    if hdc.is_null() {
        return;
    }
    let frame = RECT {
        left: 0,
        top: 0,
        right: wr.right - wr.left,
        bottom: wr.bottom - wr.top,
    };
    let br = CreateSolidBrush((*st_ptr).theme.border_strong);
    FrameRect(hdc, &frame, br);
    DeleteObject(br as _);
    ReleaseDC(list, hdc);
}

unsafe extern "system" fn combo_list_chrome_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let old = GetPropW(hwnd, list_old_proc_prop().as_ptr()) as isize;
    let old_proc: WNDPROC = if old == 0 {
        None
    } else {
        Some(core::mem::transmute(old))
    };
    match msg {
        WM_NCPAINT => {
            // DefWindowProc still draws the scroll bar; the themed list proc is skipped so
            // it never gets to draw its accent frame.
            let r = DefWindowProcW(hwnd, msg, wparam, lparam);
            paint_combo_list_frame(hwnd);
            r
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, old);
            RemovePropW(hwnd, list_old_proc_prop().as_ptr());
            RemovePropW(hwnd, list_owner_prop().as_ptr());
            match old_proc {
                Some(_) => CallWindowProcW(old_proc, hwnd, msg, wparam, lparam),
                None => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
        _ => match old_proc {
            Some(_) => CallWindowProcW(old_proc, hwnd, msg, wparam, lparam),
            None => DefWindowProcW(hwnd, msg, wparam, lparam),
        },
    }
}

unsafe fn combo_old_proc(hwnd: HWND) -> WNDPROC {
    let old = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if old == 0 {
        None
    } else {
        Some(core::mem::transmute(old))
    }
}

unsafe extern "system" fn combo_chrome_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let old = combo_old_proc(hwnd);
    match msg {
        WM_NCCALCSIZE => {
            // Client area = full window — no non-client frame for the white box to live in.
            0
        }
        WM_NCPAINT => 0,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            paint_premium_combo_closed(hwnd, hdc);
            EndPaint(hwnd, &mut ps);
            0
        }
        _ => {
            if let Some(proc) = old {
                CallWindowProcW(Some(proc), hwnd, msg, wparam, lparam)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
    }
}

unsafe fn combo_parent_state(combo: HWND) -> Option<*mut AppState> {
    let parent = GetParent(combo);
    if parent.is_null() {
        return None;
    }
    let ptr = GetWindowLongPtrW(parent, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(ptr)
    }
}

unsafe fn paint_premium_combo_closed(hwnd: HWND, hdc: HDC) {
    let Some(st_ptr) = combo_parent_state(hwnd) else {
        return;
    };
    let st = &*st_ptr;
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    if rc.right <= rc.left || rc.bottom <= rc.top {
        return;
    }

    let disabled = IsWindowEnabled(hwnd) == 0;
    let focused = GetFocus() == hwnd;

    // Paint off-screen, then blit once, so the field never flashes while it repaints.
    let screen_dc = hdc;
    let hdc = CreateCompatibleDC(screen_dc);
    let mem_bmp = CreateCompatibleBitmap(screen_dc, rc.right, rc.bottom);
    let old_bmp = SelectObject(hdc, mem_bmp as _);

    // Whatever is behind the field (backdrop, card, selected row) shows around its rounded
    // corners, so no corner pixel reads as a box in either theme.
    paint_control_backdrop(st, GetParent(hwnd), hwnd, hdc, &rc);

    // Header order combos match the row plate; other combos keep input chrome.
    let on_header_row = st
        .header_rows
        .iter()
        .any(|row| row.order_combo_hwnd == hwnd);
    let plate = control_plate(st, hwnd).map(|(fill, _)| fill);
    let fill = if disabled {
        st.theme.surface
    } else if let Some(plate) = plate.filter(|_| on_header_row) {
        if focused {
            st.theme.surface_alt
        } else {
            plate
        }
    } else if focused {
        st.theme.surface_alt
    } else {
        st.theme.input_bg
    };
    // Hairline only — border_strong reads as the hard box users keep flagging.
    draw_rounded_box(hdc, &rc, st.s(radii::MD), fill, st.theme.hairline);

    SetBkMode(hdc, TRANSPARENT as i32);
    let sel = SendMessageW(hwnd, CB_GETCURSEL, 0, 0);
    if sel >= 0 {
        let len = SendMessageW(hwnd, CB_GETLBTEXTLEN, sel as WPARAM, 0);
        if len >= 0 && len <= 512 {
            let mut buf = vec![0u16; (len as usize) + 2];
            let got = SendMessageW(
                hwnd,
                CB_GETLBTEXT,
                sel as WPARAM,
                buf.as_mut_ptr() as LPARAM,
            );
            if got > 0 {
                let text = String::from_utf16_lossy(&buf[..(got as usize)]);
                // Full-height rect: the text centres on the same axis as the row's label.
                let txt_rc = RECT {
                    left: rc.left + st.s(FIELD_TEXT_INSET),
                    top: rc.top,
                    right: (rc.right - st.s(26)).max(rc.left + st.s(space::MD)),
                    bottom: rc.bottom,
                };
                draw_text(
                    hdc,
                    st.font_regular,
                    if disabled {
                        st.theme.muted
                    } else {
                        st.theme.text
                    },
                    &text,
                    &txt_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            }
        }
    }

    // Chevron — replaces the system dropdown button glyph.
    let cx = rc.right - st.s(14);
    let cy = (rc.top + rc.bottom) / 2;
    let arm = st.s(4).max(3);
    aa::polyline(
        hdc,
        &[(cx - arm, cy - arm / 2), (cx, cy + arm / 2), (cx + arm, cy - arm / 2)],
        1,
        st.theme.muted,
    );

    BitBlt(screen_dc, 0, 0, rc.right, rc.bottom, hdc, 0, 0, SRCCOPY);
    SelectObject(hdc, old_bmp);
    DeleteObject(mem_bmp as _);
    DeleteDC(hdc);
}

unsafe fn draw_owner_combobox_item(st: &AppState, dis: &DRAWITEMSTRUCT) {
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let selected = (dis.itemState & ODS_SELECTED) != 0;
    let is_edit = (dis.itemState & ODS_COMBOBOXEDIT) != 0;
    let disabled = (dis.itemState & ODS_DISABLED) != 0;

    // The closed field is ours to paint. Windows does not only ask for it through WM_PAINT: when
    // the selection or focus changes (CB_SETCURSEL included) it wipes the field's text area on
    // the spot and sends this message to have it redrawn. Leaving it unanswered left the field
    // blank until something else repainted it.
    if is_edit {
        paint_premium_combo_closed(dis.hwndItem, hdc);
        return;
    }

    let Some(buf) = Buffered::begin(hdc, &rc) else {
        return;
    };
    draw_combobox_list_row(st, dis, buf.dc, selected, disabled);
    buf.finish();
}

/// One row of an open dropdown list: quiet neutrals, left ink bar on selection.
unsafe fn draw_combobox_list_row(st: &AppState, dis: &DRAWITEMSTRUCT, hdc: HDC, selected: bool, disabled: bool) {
    let rc = dis.rcItem;
    let (bg_col, border) = if selected {
        (st.theme.surface_alt, st.theme.border_strong)
    } else {
        (st.theme.input_bg, st.theme.hairline)
    };
    let bg_br = CreateSolidBrush(bg_col);
    FillRect(hdc, &rc, bg_br);
    DeleteObject(bg_br as _);
    if selected {
        let bar = RECT {
            left: rc.left,
            top: rc.top + st.s(4),
            right: rc.left + st.s(2).max(2),
            bottom: rc.bottom - st.s(4),
        };
        let bar_br = CreateSolidBrush(st.theme.text);
        FillRect(hdc, &bar, bar_br);
        DeleteObject(bar_br as _);
        let _ = border;
    }

    if dis.itemID == u32::MAX {
        return;
    }
    let len = SendMessageW(dis.hwndItem, CB_GETLBTEXTLEN, dis.itemID as WPARAM, 0);
    if len < 0 || len > 512 {
        return;
    }
    let mut buf = vec![0u16; (len as usize) + 2];
    let got = SendMessageW(
        dis.hwndItem,
        CB_GETLBTEXT,
        dis.itemID as WPARAM,
        buf.as_mut_ptr() as LPARAM,
    );
    if got <= 0 {
        return;
    }
    let text = String::from_utf16_lossy(&buf[..(got as usize)]);
    SetBkMode(hdc, TRANSPARENT as i32);
    let txt_col = if disabled {
        st.theme.muted
    } else {
        st.theme.text
    };
    let txt_rc = RECT {
        left: rc.left + st.s(FIELD_TEXT_INSET),
        top: rc.top,
        right: (rc.right - st.s(FIELD_TEXT_INSET)).max(rc.left + st.s(space::MD)),
        bottom: rc.bottom,
    };
    draw_text(
        hdc,
        st.font_regular,
        txt_col,
        &text,
        &txt_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );
}

unsafe fn handle_custom_draw(
    parent: HWND,
    st: &AppState,
    nmcd: *const NMCUSTOMDRAW,
) -> Option<LRESULT> {
    if nmcd.is_null() {
        return None;
    }
    let cd = &*nmcd;
    if cd.dwDrawStage != CDDS_PREPAINT {
        return None;
    }
    let ctrl = cd.hdr.hwndFrom;
    let hdc = cd.hdc;
    let rc = cd.rc;
    let state = cd.uItemState;
    let hot = (state & CDIS_HOT) != 0;
    let pressed = (state & CDIS_SELECTED) != 0;
    let focused = (state & CDIS_FOCUS) != 0;
    let disabled = (state & CDIS_DISABLED) != 0 || IsWindowEnabled(ctrl) == 0;

    // 1. Custom-drawn Trackbars / Sliders (double-buffered across full GetClientRect so dragging never smears!)
    if is_trackbar_ctrl(st, ctrl) {
        let mut rc: RECT = zeroed();
        GetClientRect(ctrl, &mut rc);
        let cw = rc.right - rc.left;
        let ch = rc.bottom - rc.top;
        if cw <= 0 || ch <= 0 {
            return Some(CDRF_SKIPDEFAULT as LRESULT);
        }

        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, cw, ch);
        let old_bmp = SelectObject(mem_dc, mem_bmp as _);
        let local_rc = RECT {
            left: 0,
            top: 0,
            right: cw,
            bottom: ch,
        };
        paint_control_backdrop(st, parent, ctrl, mem_dc, &local_rc);

        // Drive fill + thumb from TBM_GETPOS only. Preferring TBM_GETTHUMBRECT let a stale
        // thumb (e.g. another colour still at 100%) paint a full accent fill after SETPOS
        // moved the selected slot to 0% — readout/GETPOS were right, fill was not.
        let min_v = SendMessageW(ctrl, TBM_GETRANGEMIN, 0, 0) as i32;
        let max_v = SendMessageW(ctrl, TBM_GETRANGEMAX, 0, 0) as i32;
        let pos_v = SendMessageW(ctrl, TBM_GETPOS, 0, 0) as i32;
        let span = (max_v - min_v).max(1) as f32;
        let frac = ((pos_v - min_v) as f32 / span).clamp(0.0, 1.0);

        let pad_x = st.s(TRACK_INSET);
        let track_l = pad_x;
        let track_r = (cw - pad_x).max(track_l + 4);
        let mid_y = ch / 2;
        let track_h = st.s(6).max(5);
        let track_t = mid_y - track_h / 2;
        let track_b = track_t + track_h;

        let thumb_cx = track_l + ((track_r - track_l) as f32 * frac).round() as i32;

        let bg_track_col = st.theme.surface_alt;
        let track_border = st.theme.border;
        // One solid accent for every track (Brightness / Contrast / Speed / Amp).
        let fill_col = if disabled {
            st.theme.muted
        } else {
            st.theme.accent
        };
        let track_rc = RECT {
            left: track_l,
            top: track_t,
            right: track_r,
            bottom: track_b,
        };
        draw_rounded_box(mem_dc, &track_rc, track_h, bg_track_col, track_border);

        if thumb_cx > track_l + 1 {
            let fill_rc = RECT {
                left: track_l,
                top: track_t,
                right: thumb_cx,
                bottom: track_b,
            };
            draw_rounded_box(mem_dc, &fill_rc, track_h, fill_col, fill_col);
        }

        let thumb_r = if pressed || hot {
            st.s(8).max(7)
        } else {
            st.s(7).max(6)
        };
        let outer_col = if disabled {
            st.theme.muted
        } else if pressed {
            st.theme.accent_pressed
        } else if hot {
            st.theme.accent_hover
        } else {
            st.theme.accent
        };
        aa::ellipse(
            mem_dc,
            thumb_cx - thumb_r,
            mid_y - thumb_r,
            thumb_cx + thumb_r,
            mid_y + thumb_r,
            Some(outer_col),
            Some((0x00FFFFFF, st.s(2).max(2))),
        );

        BitBlt(hdc, 0, 0, cw, ch, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        DeleteObject(mem_bmp as _);
        DeleteDC(mem_dc);

        return Some(CDRF_SKIPDEFAULT as LRESULT);
    }

    // 2. Custom-drawn Checkboxes & Push Buttons
    let style = GetWindowLongPtrW(ctrl, GWL_STYLE) as u32;
    let btn_type = style & (BS_TYPEMASK as u32);
    if btn_type == BS_AUTOCHECKBOX as u32 {
        let buf = Buffered::begin(hdc, &rc)?;
        let hdc = buf.dc;
        paint_control_backdrop(st, parent, ctrl, hdc, &rc);
        SetBkMode(hdc, TRANSPARENT as i32);

        let checked = SendMessageW(ctrl, BM_GETCHECK, 0, 0) == BST_CHECKED_VAL as isize;
        let box_sz = st.s(16).max(13);
        let label = read_window_text(ctrl);
        let bx = if label.is_empty() {
            rc.left + ((rc.right - rc.left) - box_sz) / 2
        } else {
            rc.left + st.s(1)
        };
        let by = rc.top + ((rc.bottom - rc.top) - box_sz) / 2;
        let box_rc = RECT {
            left: bx,
            top: by,
            right: bx + box_sz,
            bottom: by + box_sz,
        };

        let (fill, border) = if checked {
            let ink = if pressed {
                blend_colorref(st.theme.text, st.theme.bg, 0.22)
            } else if hot {
                blend_colorref(st.theme.text, st.theme.bg, 0.10)
            } else {
                st.theme.text
            };
            (ink, ink)
        } else {
            let bdr = if hot || focused {
                st.theme.border_strong
            } else {
                st.theme.border
            };
            // Match the plate behind the control — input_bg on a header row reads as a
            // nested "black spot" square inside the row surface.
            let fill = control_plate(st, ctrl)
                .map(|(plate, _)| plate)
                .unwrap_or(st.theme.input_bg);
            (fill, bdr)
        };
        draw_rounded_box(hdc, &box_rc, st.s(radii::SM), fill, border);

        if checked {
            let chk_fg = if st.theme.dark {
                st.theme.bg
            } else {
                0x00FFFFFF
            };
            let x1 = bx + (box_sz * 24) / 100;
            let y1 = by + (box_sz * 52) / 100;
            let x2 = bx + (box_sz * 44) / 100;
            let y2 = by + (box_sz * 72) / 100;
            let x3 = bx + (box_sz * 78) / 100;
            let y3 = by + (box_sz * 30) / 100;
            aa::polyline(hdc, &[(x1, y1), (x2, y2), (x3, y3)], st.s(2).max(2), chk_fg);
        }

        if !label.is_empty() {
            let txt_rc = RECT {
                left: box_rc.right + st.s(8),
                top: rc.top,
                right: rc.right,
                bottom: rc.bottom,
            };
            draw_text(
                hdc,
                st.font_regular,
                if disabled {
                    st.theme.muted
                } else {
                    st.theme.text
                },
                &label,
                &txt_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }
        buf.finish();
        return Some(CDRF_SKIPDEFAULT as LRESULT);
    }

    if btn_type == BS_PUSHBUTTON as u32 || btn_type == BS_DEFPUSHBUTTON as u32 {
        let buf = Buffered::begin(hdc, &rc)?;
        let hdc = buf.dc;
        paint_control_backdrop(st, parent, ctrl, hdc, &rc);
        SetBkMode(hdc, TRANSPARENT as i32);

        let is_primary = ctrl == st.apply_save_btn;
        let is_power_on = ctrl == st.power_btn && st.config.power_on;
        // Ghost-button language for secondary chrome; solid ink fill for primary CTA
        let (fill, border, txt_col) = if disabled {
            (st.theme.surface, st.theme.hairline, st.theme.muted)
        } else if is_primary {
            let bg = if pressed {
                blend_colorref(st.theme.text, st.theme.bg, 0.18)
            } else if hot {
                blend_colorref(st.theme.text, st.theme.bg, 0.08)
            } else {
                st.theme.text
            };
            let fg = if st.theme.dark {
                st.theme.bg
            } else {
                0x00FFFFFF
            };
            (bg, bg, fg)
        } else {
            let bg = if pressed {
                st.theme.btn_pressed
            } else if hot {
                st.theme.btn_hover
            } else if is_power_on {
                st.theme.surface_alt
            } else {
                st.theme.btn_fill
            };
            // Quiet hairline — avoid border_strong / DrawFocusRect white boxes.
            let bdr = if hot || focused || is_power_on {
                st.theme.border
            } else {
                st.theme.hairline
            };
            (bg, bdr, st.theme.text)
        };

        if is_primary && !disabled {
            // Soft lift under the primary CTA.
            let shadow = if st.theme.dark {
                0x00000000
            } else {
                0x00202028
            };
            for (ox, oy, a) in [(2, 3, 36u8), (0, 1, 48u8)] {
                let sr = RECT {
                    left: rc.left + ox,
                    top: rc.top + oy,
                    right: rc.right + ox,
                    bottom: rc.bottom + oy,
                };
                aa::round_rect(
                    hdc,
                    &sr,
                    st.s(radii::MD),
                    aa::Fill::Solid(shadow, a),
                    None,
                    0,
                );
            }
        }
        draw_rounded_box(hdc, &rc, st.s(radii::MD), fill, border);
        let label = read_window_text(ctrl);
        let font = if is_primary {
            st.font_bold
        } else {
            st.font_regular
        };
        draw_text(
            hdc,
            font,
            txt_col,
            &label,
            &rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        buf.finish();
        return Some(CDRF_SKIPDEFAULT as LRESULT);
    }

    None
}

/// An off-screen copy of part of a control. The control is painted here and copied to the
/// screen in one step, so it never shows half drawn, and shapes that blend with what is under
/// them read that back from memory rather than from the screen.
struct Buffered {
    target: HDC,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    rc: RECT,
}

impl Buffered {
    /// `dc` takes the same coordinates as `target` within `rc`.
    unsafe fn begin(target: HDC, rc: &RECT) -> Option<Buffered> {
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 0 || h <= 0 {
            return None;
        }
        let dc = CreateCompatibleDC(target);
        let bmp = CreateCompatibleBitmap(target, w, h);
        if dc.is_null() || bmp.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp as _);
            }
            if !dc.is_null() {
                DeleteDC(dc);
            }
            return None;
        }
        let old = SelectObject(dc, bmp as _);
        SetViewportOrgEx(dc, -rc.left, -rc.top, null_mut());
        Some(Buffered {
            target,
            dc,
            bmp,
            old,
            rc: *rc,
        })
    }

    unsafe fn finish(self) {
        let (w, h) = (self.rc.right - self.rc.left, self.rc.bottom - self.rc.top);
        BitBlt(self.target, self.rc.left, self.rc.top, w, h, self.dc, self.rc.left, self.rc.top, SRCCOPY);
        SelectObject(self.dc, self.old);
        DeleteObject(self.bmp as _);
        DeleteDC(self.dc);
    }
}

/// The colour picker's position marker: the picked colour inside a white ring inside a dark one,
/// so it reads on any part of the colour field.
unsafe fn draw_clipped_picker_dot(hdc: HDC, cx: i32, cy: i32, r: i32, fill: Rgb) {
    let reach = r + 4;
    let Some(mut s) = aa::Surface::open(hdc, cx - reach, cy - reach, cx + reach + 1, cy + reach + 1) else {
        return;
    };
    let (fx, fy, fr) = (cx as f32 + 0.5, cy as f32 + 0.5, r as f32);
    s.disc(fx, fy, fr + 2.0, 0x00101014);
    s.disc(fx, fy, fr, 0x00FFFFFF);
    s.disc(fx, fy, fr - 2.0, rgb_to_colorref(fill));
    s.close();
}

/// A solid dot filling the box `Ellipse` would be given.
unsafe fn fill_dot(hdc: HDC, l: i32, t: i32, r: i32, b: i32, color: COLORREF) {
    aa::ellipse(hdc, l, t, r, b, Some(color), Some((color, 1)));
}

/// A filled rounded rectangle with a one pixel border, covering the pixels `RoundRect` would.
unsafe fn draw_rounded_box(hdc: HDC, rect: &RECT, radius: i32, fill: COLORREF, border: COLORREF) {
    aa::round_rect(hdc, rect, radius, aa::Fill::Solid(fill, 255), Some((border, 1)), 0);
}

/// Whether a ring would be hard to tell from the colour it surrounds (white on a pale swatch in
/// Dark, ink on a near-black swatch in Light).
fn ring_blends_into_fill(ring: COLORREF, fill: COLORREF) -> bool {
    let luma = |c: COLORREF| {
        0.2126 * (c & 0xFF) as f32 + 0.7152 * ((c >> 8) & 0xFF) as f32 + 0.0722 * ((c >> 16) & 0xFF) as f32
    };
    (luma(ring) - luma(fill)).abs() < 48.0
}

/// A colour swatch with one outline ring, drawn with anti-aliased corners.
///
/// `RoundRect` cannot do this: its corners are stepped and a thick pen gives an uneven ring, so
/// the shape is composited per pixel over whatever is already in `hdc`. `corner` is a
/// `theme::radii` token in pixels, used the way `RoundRect` uses it (the corner's diameter).
/// `gap_px` leaves a band of the background between the ring and the colour.
unsafe fn draw_swatch(
    hdc: HDC,
    rect: &RECT,
    corner: i32,
    fill: COLORREF,
    ring: COLORREF,
    ring_px: i32,
    gap_px: i32,
) {
    aa::round_rect(hdc, rect, corner, aa::Fill::Solid(fill, 255), Some((ring, ring_px)), gap_px);
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_fan_blades_symbol(
    hdc: HDC,
    cx: i32,
    cy: i32,
    r: i32,
    ring_col: COLORREF,
    hub_fill: COLORREF,
    blade_accent: COLORREF,
    min_stroke: i32,
) {
    let stroke = (r / 5).max(min_stroke).max(1);
    let reach = r + stroke + 2;
    let Some(mut s) = aa::Surface::open(hdc, cx - reach, cy - reach, cx + reach, cy + reach) else {
        return;
    };
    // The rim runs through the centres of the outermost pixels of the box cx-r..cx+r.
    let (fx, fy) = (cx as f32, cy as f32);
    let rim = r as f32 - 0.5;
    s.disc(fx, fy, rim, hub_fill);
    s.ring(fx, fy, rim, stroke as f32, ring_col);

    // 6 swept curved fan blades radiating from rotor hub to inner rim
    let hr = (r * 28 / 100).max(2) as f32;
    let inner_rim = (r - stroke) as f32;
    let inner_rim = inner_rim.max(hr + 1.0);
    let mid_r = (hr + inner_rim) * 0.52;
    let blade_w = (r / 7).max(1) as f32;
    for b in 0..6 {
        let a0 = (b as f32) * (core::f32::consts::TAU / 6.0);
        let a_mid = a0 + 0.34;
        let a_tip = a0 + 0.66;
        s.stroke(
            &[
                (fx + a0.cos() * hr, fy + a0.sin() * hr),
                (fx + a_mid.cos() * mid_r, fy + a_mid.sin() * mid_r),
                (fx + a_tip.cos() * inner_rim, fy + a_tip.sin() * inner_rim),
            ],
            blade_w,
            ring_col,
        );
    }

    // Center rotor hub
    s.disc(fx, fy, hr - 0.5, ring_col);
    s.ring(fx, fy, hr - 0.5, 1.0, blade_accent);
    s.close();
}

unsafe fn alpha_fill_rect(hdc: HDC, rect: &RECT, color: COLORREF, alpha: u8) {
    aa::alpha_rect(hdc, rect.left, rect.top, rect.right, rect.bottom, color, alpha);
}

/// A one pixel rounded outline, covering the pixels `RoundRect` with a hollow brush would.
unsafe fn draw_rounded_outline(hdc: HDC, rect: &RECT, radius: i32, border: COLORREF) {
    aa::round_rect(hdc, rect, radius, aa::Fill::None, Some((border, 1)), 0);
}

/// A translucent rounded panel with a one pixel border.
unsafe fn draw_frosted_box(
    hdc: HDC,
    rect: &RECT,
    radius: i32,
    fill: COLORREF,
    alpha: u8,
    border: COLORREF,
) {
    aa::round_rect(hdc, rect, radius, aa::Fill::Solid(fill, alpha), Some((border, 1)), 0);
}

/// Frosted panel with a soft drop shadow and a faint top highlight rim — elevated glass.
unsafe fn draw_elevated_frosted_box(
    hdc: HDC,
    rect: &RECT,
    radius: i32,
    fill: COLORREF,
    alpha: u8,
    border: COLORREF,
    dark: bool,
) {
    let w = (rect.right - rect.left).max(1);
    let h = (rect.bottom - rect.top).max(1);
    let shadow = if dark {
        0x00000000u32
    } else {
        0x00282830u32
    };
    // Soft stacked shadow under the card (offset down-right).
    let shadow_layers: [(i32, i32, u8); 3] = if dark {
        [(3, 5, 28), (1, 2, 40), (0, 1, 52)]
    } else {
        [(3, 5, 18), (1, 2, 28), (0, 1, 36)]
    };
    for (ox, oy, a) in shadow_layers {
        let sr = RECT {
            left: rect.left + ox,
            top: rect.top + oy,
            right: rect.left + ox + w,
            bottom: rect.top + oy + h,
        };
        aa::round_rect(
            hdc,
            &sr,
            radius,
            aa::Fill::Solid(shadow, a),
            None,
            0,
        );
    }
    aa::round_rect(
        hdc,
        rect,
        radius,
        aa::Fill::Solid(fill, alpha),
        Some((border, 1)),
        0,
    );
    // Top hairline highlight — reads as glass edge catchlight.
    let hi = if dark {
        0x00FFFFFF
    } else {
        0x00FFFFFF
    };
    let hi_a: u8 = if dark { 22 } else { 40 };
    let inset = (radius / 4).max(2);
    let top = RECT {
        left: rect.left + inset,
        top: rect.top + 1,
        right: rect.right - inset,
        bottom: rect.top + 2,
    };
    if top.right > top.left {
        aa::round_rect(
            hdc,
            &top,
            2,
            aa::Fill::Solid(hi, hi_a),
            None,
            0,
        );
    }
}

unsafe fn draw_soft_glow_ellipse(
    hdc: HDC,
    rc: &RECT,
    color: COLORREF,
    dark: bool,
    selected: bool,
) {
    // Avoid muddy dark shadows when the active RGB color is near-black/dim
    let r = (color & 0xFF) as u32;
    let g = ((color >> 8) & 0xFF) as u32;
    let b = ((color >> 16) & 0xFF) as u32;
    if r.max(g).max(b) < 42 {
        return;
    }

    let w = (rc.right - rc.left).max(10);
    let h = (rc.bottom - rc.top).max(10);
    let pad_base = ((w.min(h) / 5).clamp(5, 13)) as i32;
    let rings: [(i32, u8); 3] = if dark {
        if selected {
            [(pad_base + 6, 18), (pad_base + 1, 28), (pad_base / 2, 38)]
        } else {
            [(pad_base + 4, 12), (pad_base, 20), (pad_base / 2, 28)]
        }
    } else if selected {
        [(pad_base + 5, 14), (pad_base + 1, 22), (pad_base / 2, 30)]
    } else {
        [(pad_base + 3, 10), (pad_base, 16), (pad_base / 2, 22)]
    };

    let reach = rings[0].0 + 1;
    let Some(mut s) = aa::Surface::open(hdc, rc.left - reach, rc.top - reach, rc.right + reach, rc.bottom + reach)
    else {
        return;
    };
    let (rx, ry) = ((rc.right - rc.left) as f32 / 2.0, (rc.bottom - rc.top) as f32 / 2.0);
    let (cx, cy) = (rc.left as f32 + rx, rc.top as f32 + ry);
    for (inflate, alpha) in rings {
        s.ellipse(cx, cy, rx + inflate as f32, ry + inflate as f32, color, alpha as f32 / 255.0);
    }
    s.close();
}

/// Compute a realistically proportioned mid-tower PC case rectangle (aspect ~1.16:1) centered
/// cleanly inside the Position canvas so it looks like a real ATX tower rather than a wide box.
fn pc_case_outer_rect(cr: &RECT, dpi: u32) -> RECT {
    let s = |px: i32| (px * dpi as i32 + 48) / 96;
    let cw = (cr.right - cr.left).max(1);
    let ch = (cr.bottom - cr.top).max(1);
    let case_t = cr.top + s(18);
    let case_b = cr.bottom - s(24);
    let avail_h = (case_b - case_t).max(s(80));
    let max_w = (cw - s(108)).max(s(120));
    // Width-limited canvases shrink the case's height with it, so the tower keeps its shape.
    let case_w = ((avail_h * 116) / 100).min(max_w);
    let case_h = ((case_w * 100) / 116).clamp(s(80), avail_h);
    let case_l = cr.left + (cw - case_w) / 2;
    let case_top = case_t + (avail_h - case_h) / 2;
    let _ = ch;
    RECT {
        left: case_l,
        top: case_top,
        right: case_l + case_w,
        bottom: case_top + case_h,
    }
}

/// Draw a detailed 2D side-view mid-tower PC case inside the Position canvas so users can
/// place fans, AIO radiators, RAM, GPUs, and LED strips directly inside their real physical layout.
unsafe fn draw_pc_case_backdrop(hdc: HDC, cr: &RECT, theme: &Theme, dpi: u32) {
    let s = |px: i32| (px * dpi as i32 + 48) / 96;

    let case_rc = pc_case_outer_rect(cr, dpi);
    let case_l = case_rc.left;
    let case_r = case_rc.right;
    let case_t = case_rc.top;
    let case_b = case_rc.bottom;
    if case_r - case_l < s(120) || case_b - case_t < s(100) {
        return;
    }
    let case_w = case_r - case_l;
    let case_h = case_b - case_t;

    let shell_fill = if theme.dark {
        blend_colorref(theme.bg, theme.surface_alt, 0.45)
    } else {
        blend_colorref(theme.surface_alt, theme.border, 0.30)
    };
    let chamber_fill = if theme.dark {
        blend_colorref(theme.bg, theme.surface, 0.30)
    } else {
        blend_colorref(theme.surface, theme.surface_alt, 0.45)
    };
    let shroud_fill = if theme.dark {
        blend_colorref(theme.surface, theme.surface_alt, 0.55)
    } else {
        blend_colorref(theme.surface_alt, theme.border, 0.42)
    };
    let mobo_fill = if theme.dark {
        blend_colorref(theme.bg, theme.surface_alt, 0.38)
    } else {
        blend_colorref(theme.surface, theme.surface_alt, 0.72)
    };
    let detail_line = if theme.dark {
        blend_colorref(theme.border, theme.muted, 0.35)
    } else {
        blend_colorref(theme.border, theme.muted, 0.30)
    };
    let subtle_line = if theme.dark {
        blend_colorref(chamber_fill, theme.muted, 0.42)
    } else {
        blend_colorref(chamber_fill, theme.muted, 0.35)
    };
    let label_col = blend_colorref(subtle_line, theme.muted, 0.55);
    let foot_fill = if theme.dark {
        blend_colorref(theme.bg, theme.border, 0.35)
    } else {
        blend_colorref(theme.muted, theme.border, 0.45)
    };

    // 1. Two rubber case feet at bottom-left and bottom-right
    let foot_w = (case_w * 11 / 100).max(s(32));
    let foot_h = s(7).max(5);
    let foot_inset = (case_w * 7 / 100).max(s(22));
    for fx in [case_l + foot_inset, case_r - foot_inset - foot_w] {
        let frc = RECT {
            left: fx,
            top: case_b - 1,
            right: fx + foot_w,
            bottom: case_b + foot_h,
        };
        draw_rounded_box(hdc, &frc, s(3), foot_fill, detail_line);
    }

    // 2. Outer chassis shell + inner tempered-glass bezel
    draw_rounded_box(hdc, &case_rc, s(10), shell_fill, detail_line);

    let bezel_t = s(10);
    let bezel_l = s(12);
    let bezel_r = s(16);
    let bezel_b = s(8);
    let glass_rc = RECT {
        left: case_l + bezel_l,
        top: case_t + bezel_t,
        right: case_r - bezel_r,
        bottom: case_b - bezel_b,
    };
    draw_rounded_box(hdc, &glass_rc, s(6), chamber_fill, detail_line);

    // 3. Top radiator exhaust vent slots along the top chassis bezel
    let vent_pen = CreatePen(PS_SOLID, 1, subtle_line);
    let old_vp = SelectObject(hdc, vent_pen as _);
    let top_vent_l = glass_rc.left + (case_w * 14 / 100);
    let top_vent_r = glass_rc.right - (case_w * 14 / 100);
    let top_vent_y1 = case_t + s(3);
    let top_vent_y2 = case_t + s(6);
    let slots = 16;
    let slot_span = (top_vent_r - top_vent_l).max(slots * 4);
    for i in 0..slots {
        let sx = top_vent_l + (slot_span * i) / slots + s(2);
        let ex = top_vent_l + (slot_span * (i + 1)) / slots - s(3);
        if ex > sx {
            MoveToEx(hdc, sx, top_vent_y1, null_mut());
            LineTo(hdc, ex, top_vent_y1);
            MoveToEx(hdc, sx, top_vent_y2, null_mut());
            LineTo(hdc, ex, top_vent_y2);
        }
    }

    // 4. Front intake mesh / vertical louver panel on right chassis bezel
    let front_x1 = case_r - bezel_r + s(4);
    let front_x2 = case_r - s(4);
    let front_step = s(7).max(5);
    let mut fy = glass_rc.top + s(12);
    while fy < glass_rc.bottom - s(16) {
        MoveToEx(hdc, front_x1, fy, null_mut());
        LineTo(hdc, front_x2, fy);
        fy += front_step;
    }

    // 5. Rear panel cutouts on left chassis bezel: rear exhaust grille, I/O shield, PCIe brackets
    let rear_x1 = case_l + s(3);
    let rear_x2 = case_l + bezel_l - s(3);
    // Rear exhaust grille near upper-left
    let mut ry = glass_rc.top + s(10);
    let rear_ex_end = glass_rc.top + (case_h * 30 / 100);
    while ry < rear_ex_end {
        MoveToEx(hdc, rear_x1, ry, null_mut());
        LineTo(hdc, rear_x2, ry);
        ry += s(5).max(4);
    }
    // Rear I/O shield block
    let io_rc = RECT {
        left: rear_x1,
        top: rear_ex_end + s(6),
        right: rear_x2 + 1,
        bottom: rear_ex_end + (case_h * 18 / 100),
    };
    draw_rounded_box(hdc, &io_rc, s(2), shroud_fill, detail_line);
    // 5 horizontal PCIe expansion bracket slots below I/O shield
    let pcie_y0 = io_rc.bottom + s(10);
    for i in 0..5 {
        let py = pcie_y0 + i * s(8);
        if py < glass_rc.bottom - (case_h * 24 / 100) {
            MoveToEx(hdc, rear_x1, py, null_mut());
            LineTo(hdc, rear_x2, py);
        }
    }
    SelectObject(hdc, old_vp);
    DeleteObject(vent_pen as _);

    // 6. Bottom PSU shroud compartment with angled front radiator clearance cutout
    let shroud_h = (case_h * 21 / 100).max(s(36));
    let shroud_t = glass_rc.bottom - shroud_h;
    let shroud_r = glass_rc.right - (case_w * 15 / 100);
    let shroud_rc = RECT {
        left: glass_rc.left + 1,
        top: shroud_t,
        right: shroud_r,
        bottom: glass_rc.bottom - 1,
    };
    draw_rounded_box(hdc, &shroud_rc, s(4), shroud_fill, detail_line);

    // Top PSU shroud vent dots + minimal "PSU" label
    let dot_br = CreateSolidBrush(subtle_line);
    let mut dx = shroud_rc.left + s(14);
    while dx < shroud_rc.right - s(54) {
        let drc = RECT {
            left: dx,
            top: shroud_rc.top + s(5),
            right: dx + s(6),
            bottom: shroud_rc.top + s(7),
        };
        FillRect(hdc, &drc, dot_br);
        dx += s(11);
    }
    DeleteObject(dot_br as _);

    let psu_lbl_rc = RECT {
        left: shroud_rc.left + s(12),
        top: shroud_rc.top + s(12),
        right: shroud_rc.left + s(62),
        bottom: shroud_rc.bottom - s(4),
    };
    let tiny_font = make_font(s(9).max(9));
    draw_text(
        hdc,
        tiny_font,
        label_col,
        "PSU",
        &psu_lbl_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // 7. Subtle ATX Motherboard outline inside the main chamber
    let mb_l = glass_rc.left + s(16);
    let mb_t = glass_rc.top + (case_h * 11 / 100);
    let mb_r = mb_l + (case_w * 46 / 100);
    let mb_b = shroud_t - s(8);
    if mb_r > mb_l + s(80) && mb_b > mb_t + s(70) {
        let mb_rc = RECT {
            left: mb_l,
            top: mb_t,
            right: mb_r,
            bottom: mb_b,
        };
        draw_rounded_box(hdc, &mb_rc, s(4), mobo_fill, subtle_line);

        let mb_w = mb_r - mb_l;
        let mb_h = mb_b - mb_t;

        // Top & left VRM heatsinks
        let vrm_l = RECT {
            left: mb_l + s(8),
            top: mb_t + s(16),
            right: mb_l + s(20),
            bottom: mb_t + (mb_h * 44 / 100),
        };
        let vrm_t = RECT {
            left: mb_l + s(26),
            top: mb_t + s(6),
            right: mb_l + (mb_w * 56 / 100),
            bottom: mb_t + s(16),
        };
        draw_rounded_box(hdc, &vrm_l, s(2), shroud_fill, subtle_line);
        draw_rounded_box(hdc, &vrm_t, s(2), shroud_fill, subtle_line);

        // CPU socket square (intuitive drop target for AIO / CPU cooler)
        let sock_sz = (mb_w.min(mb_h) * 28 / 100).clamp(s(24), s(40));
        let sock_cx = mb_l + (mb_w * 42 / 100);
        let sock_cy = mb_t + (mb_h * 34 / 100);
        let sock_rc = RECT {
            left: sock_cx - sock_sz / 2,
            top: sock_cy - sock_sz / 2,
            right: sock_cx + sock_sz / 2,
            bottom: sock_cy + sock_sz / 2,
        };
        draw_rounded_box(hdc, &sock_rc, s(3), chamber_fill, detail_line);
        draw_text(
            hdc,
            tiny_font,
            label_col,
            "CPU",
            &sock_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // 4 subtle RAM / DIMM slot guides beside the CPU socket
        let ram_x0 = sock_rc.right + s(12);
        let ram_t = mb_t + s(14);
        let ram_b = sock_rc.bottom + s(10);
        let slot_pen = CreatePen(PS_SOLID, s(2).max(1), subtle_line);
        let old_sp = SelectObject(hdc, slot_pen as _);
        for i in 0..4 {
            let rx = ram_x0 + i * s(6);
            if rx < mb_r - s(8) {
                MoveToEx(hdc, rx, ram_t, null_mut());
                LineTo(hdc, rx, ram_b);
            }
        }

        // 2 horizontal PCIe x16 slot guides below CPU socket (intuitive GPU target)
        let pcie1_y = mb_t + (mb_h * 66 / 100);
        let pcie2_y = mb_t + (mb_h * 82 / 100);
        let pcie_l = mb_l + s(14);
        let pcie_r = mb_l + (mb_w * 64 / 100);
        for py in [pcie1_y, pcie2_y] {
            MoveToEx(hdc, pcie_l, py, null_mut());
            LineTo(hdc, pcie_r, py);
        }
        SelectObject(hdc, old_sp);
        DeleteObject(slot_pen as _);

        // Subtle chipset heatsink at bottom-right of motherboard
        let chip_rc = RECT {
            left: mb_r - (mb_w * 28 / 100),
            top: mb_b - (mb_h * 26 / 100),
            right: mb_r - s(10),
            bottom: mb_b - s(10),
        };
        draw_rounded_box(hdc, &chip_rc, s(3), shroud_fill, subtle_line);

        // 3 vertical rubber cable-routing grommets along right side of motherboard tray
        let grom_x = mb_r + ((glass_rc.right - mb_r) * 24 / 100);
        let grom_w = s(10).max(7);
        let grom_h = (mb_h * 22 / 100).max(s(22));
        if grom_x + grom_w < glass_rc.right - s(16) {
            for i in 0..3 {
                let gy = mb_t + s(8) + i * (grom_h + s(12));
                if gy + grom_h < shroud_t - s(4) {
                    let grc = RECT {
                        left: grom_x,
                        top: gy,
                        right: grom_x + grom_w,
                        bottom: gy + grom_h,
                    };
                    draw_rounded_box(hdc, &grc, s(4), foot_fill, subtle_line);
                }
            }
        }
    }

    DeleteObject(tiny_font as _);
}

/// Sweep direction as a small line arrow, or a ring for radial. Drawn rather than typed:
/// Russo One has no arrow glyphs, and a fallback face would not match the rest of the text.
unsafe fn draw_sweep_glyph(hdc: HDC, rc: &RECT, dir: SweepDirection, color: COLORREF) {
    let cx = (rc.left + rc.right) / 2;
    let cy = (rc.top + rc.bottom) / 2;
    let half = ((rc.right - rc.left).min(rc.bottom - rc.top) / 2).max(3);
    let (dx, dy) = match dir {
        SweepDirection::LeftToRight => (1, 0),
        SweepDirection::RightToLeft => (-1, 0),
        SweepDirection::TopToBottom => (0, 1),
        SweepDirection::BottomToTop => (0, -1),
        SweepDirection::Radial => (0, 0),
    };
    if dx == 0 && dy == 0 {
        let r = half - 1;
        aa::ellipse(hdc, cx - r, cy - r, cx + r + 1, cy + r + 1, None, Some((color, 1)));
    } else {
        let (tip_x, tip_y) = (cx + dx * half, cy + dy * half);
        let head = (half * 3 / 5).max(2);
        aa::polyline(hdc, &[(cx - dx * half, cy - dy * half), (tip_x, tip_y)], 1, color);
        aa::polyline(
            hdc,
            &[
                (tip_x - dx * head - dy * head, tip_y - dy * head - dx * head),
                (tip_x, tip_y),
                (tip_x - dx * head + dy * head, tip_y - dy * head + dx * head),
            ],
            1,
            color,
        );
    }
}
/// Line height of a font in px (ascent + descent), the unit `DT_VCENTER` centres on.
unsafe fn font_cell_height(font: HFONT) -> i32 {
    let hdc = CreateCompatibleDC(null_mut());
    let old = SelectObject(hdc, font as _);
    let mut tm: TEXTMETRICW = zeroed();
    GetTextMetricsW(hdc, &mut tm);
    SelectObject(hdc, old);
    DeleteDC(hdc);
    tm.tmHeight.max(1)
}

unsafe fn measure_text_width(font: HFONT, text: &str) -> i32 {
    let hdc = CreateCompatibleDC(null_mut());
    let old = SelectObject(hdc, font as _);
    let w = to_wide(text);
    let mut size = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut size);
    SelectObject(hdc, old);
    DeleteDC(hdc);
    size.cx
}

/// A child control's rect in its parent's client coordinates. For a dropdown this is the
/// closed field, so labels derived from it line up with what is actually on screen.
unsafe fn ctrl_client_rect(ctrl: HWND) -> RECT {
    let mut wr: RECT = zeroed();
    if ctrl.is_null() || GetWindowRect(ctrl, &mut wr) == 0 {
        return zero_rect();
    }
    let parent = GetParent(ctrl);
    let mut tl = POINT {
        x: wr.left,
        y: wr.top,
    };
    let mut br = POINT {
        x: wr.right,
        y: wr.bottom,
    };
    ScreenToClient(parent, &mut tl);
    ScreenToClient(parent, &mut br);
    RECT {
        left: tl.x,
        top: tl.y,
        right: br.x,
        bottom: br.y,
    }
}

/// Position a borderless single-line EDIT inside its painted field frame. A single-line edit
/// always draws its text at the top of its client area, so the control is made exactly one
/// text line tall and centred; that puts its text on the same baseline as a `DT_VCENTER`
/// label drawn across the field's height.
unsafe fn place_field_edit(edit: HWND, field: &RECT, inset_x: i32, cell_h: i32) {
    if edit.is_null() {
        return;
    }
    let field_h = field.bottom - field.top;
    let h = cell_h.min(field_h - 2).max(1);
    MoveWindow(
        edit,
        field.left + inset_x,
        field.top + (field_h - h) / 2,
        (field.right - field.left - inset_x * 2).max(1),
        h,
        1,
    );
}

/// Make a dropdown's closed field exactly `target_h` px tall. The control adds its own frame
/// allowance to the item height, so measure what it produced and correct for the difference.
unsafe fn set_combo_closed_height(combo: HWND, target_h: i32) {
    let mut item_h = (target_h - 6).max(8);
    for _ in 0..3 {
        SendMessageW(combo, CB_SETITEMHEIGHT, usize::MAX, item_h as LPARAM);
        let mut wr: RECT = zeroed();
        if GetWindowRect(combo, &mut wr) == 0 {
            return;
        }
        let actual = wr.bottom - wr.top;
        if actual == target_h {
            return;
        }
        item_h = (item_h + target_h - actual).max(8);
    }
}
/// One line of text. GDI's own text is smoothed side to side only and snapped to the pixel
/// grid, which leaves Russo One's curves blocky; `aa::text` draws it enlarged and averages it
/// down, at the same position and width `DrawTextW` would use.
unsafe fn draw_text(hdc: HDC, font: HFONT, color: COLORREF, text: &str, rect: &RECT, flags: u32) {
    aa::text(hdc, font, color, text, rect, flags);
}

/// Russo One has a single weight. Asking GDI for a heavier one would only smear the outlines,
/// so every font is created at the weight the file holds and emphasis comes from size and ink.
pub(crate) unsafe fn make_font(height: i32) -> HFONT {
    let face = to_wide(font::face_name());
    CreateFontW(
        -height,
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_SWISS) as u32,
        face.as_ptr(),
    )
}

unsafe fn read_window_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) as usize;
    String::from_utf16_lossy(&buf[..len])
}

fn write_tray_tip(dst: &mut [u16; 128], text: &str) {
    write_wide_slice(dst, text);
}

fn write_wide_slice(dst: &mut [u16], text: &str) {
    dst.fill(0);
    if dst.is_empty() {
        return;
    }
    let max_chars = dst.len() - 1;
    for (i, ch) in text.encode_utf16().take(max_chars).enumerate() {
        dst[i] = ch;
    }
}

fn pt_in_rect(x: i32, y: i32, r: &RECT) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn rgb_to_colorref(c: Rgb) -> COLORREF {
    c.to_colorref()
}

const fn zero_rect() -> RECT {
    RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_job(
        power_on: bool,
        sync_gpu: bool,
        save: bool,
        generation: u64,
        is_animation_frame: bool,
    ) -> WorkerJob {
        WorkerJob {
            hwnd_raw: 0,
            controller: None,
            gpu: None,
            sync_gpu,
            request: rgb_core::ApplyRequest {
                power_on,
                color: Rgb::new(255, 214, 153),
                brightness: 100,
                mode: HardwareMode::Static,
                save_to_flash: save,
                headers: Vec::new(),
                zone_colors: Vec::new(),
                fan_led_colors: Vec::new(),
                header_led_colors: Vec::new(),
                gpu_zone_colors: Vec::new(),
                smooth_rgb_scaling: is_animation_frame,
                gpu_steady_brightness: None,
            },
            use_mock: true,
            silent_status: is_animation_frame,
            generation,
            is_animation_frame,
            done: None,
        }
    }

    #[test]
    fn lights_off_supersedes_stale_animation_frames_in_either_order() {
        let anim_old = mk_job(true, true, false, 4, true);
        let off_new = mk_job(false, true, false, 5, false);

        // Normal order: animation queued first, then Lights Off arrives
        let merged = coalesce_worker_job(anim_old, off_new, 5).expect("Lights Off must remain");
        assert!(!merged.request.power_on);
        assert!(!merged.is_animation_frame);
        assert_eq!(merged.generation, 5);
        assert!(merged.sync_gpu);

        // Race order: late animation frame from generation 4 arrives after Lights Off (gen 5)
        let off_cur = mk_job(false, true, false, 5, false);
        let anim_late = mk_job(true, true, false, 4, true);
        let merged2 = coalesce_worker_job(off_cur, anim_late, 5).expect("Lights Off must win");
        assert!(!merged2.request.power_on);
        assert_eq!(merged2.generation, 5);
    }

    #[test]
    fn coalesce_keeps_save_to_flash_when_merging_power_off() {
        let live = mk_job(true, true, false, 6, false);
        let off_save = mk_job(false, true, true, 7, false);
        let merged = coalesce_worker_job(live, off_save, 7).expect("merge");
        assert!(!merged.request.power_on);
        assert!(merged.request.save_to_flash);
    }

    /// Ring and fill coverage of the pixel at (`x`, `y`) in a `size`-pixel square swatch.
    fn swatch_pixel(size: i32, corner: i32, ring_px: i32, gap_px: i32, x: i32, y: i32) -> (f32, f32) {
        let half = size as f32 / 2.0;
        let d =
            aa::rounded_rect_distance(x as f32 + 0.5 - half, y as f32 + 0.5 - half, half, half, corner as f32 / 2.0);
        aa::swatch_coverage(d, ring_px as f32, gap_px as f32)
    }

    #[test]
    fn selected_swatch_has_one_ring_of_even_thickness() {
        let (size, corner, ring_px) = (37, 12, 2);
        // Walking in from the middle of any side: exactly `ring_px` solid ring pixels, then
        // nothing but fill. No second line further in.
        for row in [size / 2, size / 3] {
            let across: Vec<(f32, f32)> = (0..size).map(|x| swatch_pixel(size, corner, ring_px, 0, x, row)).collect();
            let down: Vec<(f32, f32)> = (0..size).map(|y| swatch_pixel(size, corner, ring_px, 0, row, y)).collect();
            for line in [across, down] {
                for (i, &(ring, fill)) in line.iter().enumerate() {
                    let from_edge = (i as i32).min(size - 1 - i as i32);
                    if from_edge < ring_px {
                        assert_eq!((ring, fill), (1.0, 0.0), "pixel {i} belongs to the ring");
                    } else {
                        assert_eq!((ring, fill), (0.0, 1.0), "pixel {i} belongs to the fill");
                    }
                }
            }
        }
    }

    #[test]
    fn swatch_corners_are_blended_and_stay_inside_the_rectangle() {
        let (size, corner, ring_px) = (37, 12, 2);
        // The very corner pixel is outside the rounded shape and is left untouched.
        assert_eq!(swatch_pixel(size, corner, ring_px, 0, 0, 0), (0.0, 0.0));
        // Along the corner arc there are partially covered pixels: that is the anti-aliasing.
        let partial = (0..corner)
            .flat_map(|y| (0..corner).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let (ring, fill) = swatch_pixel(size, corner, ring_px, 0, x, y);
                ring + fill > 0.02 && ring + fill < 0.98
            })
            .count();
        assert!(partial >= 4, "expected blended corner pixels, found {partial}");
        // The four corners are mirror images of each other.
        for (x, y) in [(1, 3), (2, 2), (4, 1), (5, 5)] {
            let a = swatch_pixel(size, corner, ring_px, 0, x, y);
            let b = swatch_pixel(size, corner, ring_px, 0, size - 1 - x, size - 1 - y);
            assert!((a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4);
        }
    }

    #[test]
    fn swatch_gap_separates_ring_from_fill_without_overlap() {
        let (size, corner, ring_px, gap_px) = (37, 12, 2, 2);
        let mid = size / 2;
        let line: Vec<(f32, f32)> = (0..=mid).map(|x| swatch_pixel(size, corner, ring_px, gap_px, x, mid)).collect();
        assert_eq!(&line[..5], &[(1.0, 0.0), (1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 1.0)]);
        for y in 0..size {
            for x in 0..size {
                let (ring, fill) = swatch_pixel(size, corner, ring_px, gap_px, x, y);
                assert!(ring >= 0.0 && fill >= 0.0 && ring + fill <= 1.0 + 1e-4);
            }
        }
    }

    #[test]
    fn app_icon_resource_is_embedded() {
        // The header logo, the tray icon and the window icons all come from this resource. A
        // build without a resource compiler links without it and would ship with none of them.
        unsafe {
            let icon = LoadImageW(
                GetModuleHandleW(null()),
                APP_ICON_RES_ID as *const u16,
                IMAGE_ICON,
                256,
                256,
                LR_DEFAULTCOLOR,
            ) as HICON;
            assert!(!icon.is_null(), "the executable has no icon resource");
            let small = aa::make_icon(icon, 20);
            assert!(!small.is_null(), "could not scale the icon to 20 px");
            DestroyIcon(small);
            DestroyIcon(icon);
        }
    }

    #[test]
    fn ring_gets_a_gap_only_when_it_would_vanish_into_the_colour() {
        let white = 0x00FF_FFFF;
        let ink = rgb_to_colorref(Rgb::new(18, 18, 20));
        // Dark theme, white ring.
        assert!(ring_blends_into_fill(white, rgb_to_colorref(Rgb::new(255, 255, 255))));
        assert!(ring_blends_into_fill(white, rgb_to_colorref(Rgb::new(255, 246, 238))));
        assert!(!ring_blends_into_fill(white, rgb_to_colorref(Rgb::new(206, 169, 114))));
        assert!(!ring_blends_into_fill(white, rgb_to_colorref(Rgb::new(40, 38, 36))));
        // Light theme, ink ring.
        assert!(ring_blends_into_fill(ink, rgb_to_colorref(Rgb::new(40, 38, 36))));
        assert!(!ring_blends_into_fill(ink, rgb_to_colorref(Rgb::new(206, 169, 114))));
        assert!(!ring_blends_into_fill(ink, rgb_to_colorref(Rgb::new(255, 255, 255))));
    }

    #[test]
    fn stale_only_animation_frames_are_dropped() {
        let stale_a = mk_job(true, true, false, 3, true);
        let stale_b = mk_job(true, false, false, 4, true);
        assert!(is_stale_animation_job(&stale_a, 5));
        assert!(coalesce_worker_job(stale_a, stale_b, 5).is_none());
    }

    #[test]
    fn active_animation_frames_preserve_gpu_sync_flag_when_coalesced() {
        let f1 = mk_job(true, true, false, 6, true);
        let f2 = mk_job(true, false, false, 6, true);
        let merged = coalesce_worker_job(f1, f2, 6).expect("active animation kept");
        assert!(merged.sync_gpu);
        assert!(merged.request.power_on);
    }
}
