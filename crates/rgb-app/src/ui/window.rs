use crate::ui::color_picker::PickerBitmaps;
use crate::ui::theme::{apply_titlebar_theme, Theme};
use core::mem::{size_of, zeroed};
use core::ptr::{null, null_mut};
use rgb_core::{
    AppConfig, ChannelOrder, Controller, ControllerInfo, DetectedController, HeaderConfig,
    HeaderKind, Hsv, Rgb, CUSTOM_COLOR_SLOTS, PRESET_SWATCHES,
};
use rgb_drivers::{
    apply_to_detected, apply_to_gpu, detect_controllers, detect_gpu_rgb, GpuDeviceInfo,
    MockController,
};
use rgb_platform::{
    detect_conflicts, install_windows_app, installed_exe_path, is_startup_enabled,
    read_motherboard_info, set_startup_enabled, ConflictReport, APP_USER_MODEL_ID,
};
use std::sync::{mpsc, Mutex, OnceLock};
use std::thread;
use windows_sys::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, FrameRect,
    IntersectClipRect, InvalidateRect, LineTo, MoveToEx, RestoreDC, RoundRect, SaveDC,
    SelectObject, SetBkColor, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, FF_SWISS, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC, HFONT, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_BAR_CLASSES, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, TBM_SETPOS,
    TBM_SETRANGE, TBS_AUTOTICKS, TBS_HORZ, TRACKBAR_CLASSW,
};
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::Shell::{
    SetCurrentProcessExplicitAppUserModelID, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, DrawIconEx, FindWindowW, GetClientRect, GetCursorPos,
    GetMessageW, GetWindowLongPtrW, GetWindowTextW, KillTimer, LoadCursorW, LoadImageW, MoveWindow,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SendMessageW,
    SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    TrackPopupMenu, TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON,
    BS_PUSHBUTTON, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST,
    CW_USEDEFAULT, DI_NORMAL, EN_CHANGE, ES_AUTOHSCROLL, ES_NUMBER, GWLP_USERDATA, HICON,
    ICON_BIG, ICON_SMALL, IDC_ARROW, IMAGE_ICON, LR_DEFAULTCOLOR, MF_SEPARATOR, MF_STRING, MSG,
    SWP_NOMOVE, SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLOREDIT,
    WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_HSCROLL,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SETFONT, WM_SETICON, WM_TIMER, WM_USER, WNDCLASSEXW, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const TBM_GETPOS: u32 = WM_USER;
const WM_TRAY_ICON: u32 = WM_APP + 1;
const WM_APPLY_RESULT: u32 = WM_APP + 2;

const WINDOW_CLASS: &str = "MinimalRgbMainWindow";
const WAKE_MESSAGE_NAME: &str = "MinimalRgbWakeExistingWindow";
const APP_ICON_RES_ID: usize = 1;
const TRAY_ICON_UID: u32 = 1;

const BASE_WIDTH: i32 = 476;
const BASE_HEIGHT: i32 = 626;
const ROW_HEIGHT_HEADER: i32 = 38;

const TIMER_DEBOUNCE_PREVIEW: usize = 1;
const DEBOUNCE_MS: u32 = 30;

// Control IDs — Lighting tab
const ID_HEX_EDIT: i32 = 101;
const ID_R_EDIT: i32 = 102;
const ID_G_EDIT: i32 = 103;
const ID_B_EDIT: i32 = 104;
const ID_SAVE_CUSTOM_BTN: i32 = 105;
const ID_BRIGHT_SLIDER: i32 = 106;
const ID_MODE_COMBO: i32 = 107;
const ID_POWER_BTN: i32 = 108;
const ID_APPLY_SAVE_BTN: i32 = 109;

// Control IDs — Headers tab
const ID_HDR_RESET_BTN: i32 = 201;
const ID_HDR_CHECK_BASE: i32 = 300;
const ID_HDR_LED_EDIT_BASE: i32 = 400;
const ID_HDR_ORDER_COMBO_BASE: i32 = 500;

// Control IDs — Settings tab
const ID_SET_BG_CHK: i32 = 601;
const ID_SET_STARTUP_CHK: i32 = 602;
const ID_SET_GPU_CHK: i32 = 603;
const ID_SET_RESCAN_BTN: i32 = 604;
const ID_SET_INSTALL_BTN: i32 = 605;
const ID_SET_QUIT_BTN: i32 = 606;

// Tray popup menu command IDs
const ID_TRAY_OPEN: usize = 9001;
const ID_TRAY_TOGGLE_POWER: usize = 9002;
const ID_TRAY_SYNC_NOW: usize = 9003;
const ID_TRAY_QUIT: usize = 9004;

static LAST_WORKER_STATUS: OnceLock<Mutex<Option<String>>> = OnceLock::new();
static WAKE_MSG_ID: OnceLock<u32> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Lighting = 0,
    Headers = 1,
    Settings = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragTarget {
    None,
    SvBox,
    HueBar,
}

struct WorkerJob {
    hwnd_raw: usize,
    controller: Option<DetectedController>,
    gpu: Option<GpuDeviceInfo>,
    sync_gpu: bool,
    request: rgb_core::ApplyRequest,
    use_mock: bool,
}

struct HeaderRowControls {
    header_id: String,
    check_hwnd: HWND,
    led_edit_hwnd: HWND,
    order_combo_hwnd: HWND,
    swatch_rect: RECT,
    row_rect: RECT,
}

struct AppState {
    theme: Theme,
    dpi: u32,
    font_title: HFONT,
    font_regular: HFONT,
    font_bold: HFONT,
    font_small: HFONT,
    bg_brush: HBRUSH,
    surface_brush: HBRUSH,
    app_icon_small: HICON,
    app_icon_large: HICON,

    config: AppConfig,
    hsv: Hsv,
    updating_color_inputs: bool,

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
    force_quit: bool,

    // Layout rects (physical px)
    tab_rects: [RECT; 3],
    sv_rect: RECT,
    hue_rect: RECT,
    preview_swatch_rect: RECT,
    preset_rects: [RECT; 8],
    custom_rects: [RECT; CUSTOM_COLOR_SLOTS],
    brightness_row_rect: RECT,
    mode_row_rect: RECT,
    status_bar_rect: RECT,
    conflict_rect: RECT,

    // Settings card rects (for clean painted cards)
    set_card_bg_rect: RECT,
    set_card_gpu_rect: RECT,
    set_card_app_rect: RECT,
    set_card_info_rect: RECT,

    // Lighting child controls
    hex_edit: HWND,
    r_edit: HWND,
    g_edit: HWND,
    b_edit: HWND,
    save_custom_btn: HWND,
    bright_slider: HWND,
    mode_combo: HWND,
    power_btn: HWND,
    apply_save_btn: HWND,

    // Headers child controls
    hdr_reset_btn: HWND,
    header_rows: Vec<HeaderRowControls>,

    // Settings child controls
    set_bg_chk: HWND,
    set_startup_chk: HWND,
    set_gpu_chk: HWND,
    set_rescan_btn: HWND,
    set_install_btn: HWND,
    set_quit_btn: HWND,

    worker_tx: Option<mpsc::Sender<WorkerJob>>,
}

impl AppState {
    fn new(use_mock: bool) -> Self {
        let theme = Theme::detect();
        let cfg_path = AppConfig::default_path();
        let mut config = AppConfig::load_or_default(&cfg_path);
        config.apply_at_startup = is_startup_enabled();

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

        let hsv = config.color.to_hsv();

        let (tx, rx) = mpsc::channel::<WorkerJob>();
        thread::spawn(move || {
            while let Ok(mut job) = rx.recv() {
                // Coalesce queued live preview jobs while keeping save_to_flash if any queued job requested it.
                while let Ok(newer) = rx.try_recv() {
                    let keep_save = job.request.save_to_flash || newer.request.save_to_flash;
                    job = newer;
                    job.request.save_to_flash = keep_save;
                }

                let mut errors: Vec<String> = Vec::new();
                let mut synced_parts: Vec<&str> = Vec::new();

                if !job.use_mock {
                    if let Some(ref target) = job.controller {
                        match apply_to_detected(target, &job.request) {
                            Ok(()) => synced_parts.push("Motherboard"),
                            Err(e) => errors.push(format!("Board: {e}")),
                        }
                    }
                    if job.sync_gpu {
                        if let Some(ref gpu_dev) = job.gpu {
                            match apply_to_gpu(gpu_dev, &job.request) {
                                Ok(()) => synced_parts.push("GPU"),
                                Err(e) => errors.push(format!("GPU: {e}")),
                            }
                        }
                    }
                } else {
                    synced_parts.push("Mock");
                }

                let (is_err, msg) = if !errors.is_empty() {
                    (true, errors.join(" | "))
                } else if synced_parts.is_empty() {
                    (true, "No active RGB hardware detected".to_string())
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
            font_regular: null_mut(),
            font_bold: null_mut(),
            font_small: null_mut(),
            bg_brush: null_mut(),
            surface_brush: null_mut(),
            app_icon_small: null_mut(),
            app_icon_large: null_mut(),
            config,
            hsv,
            updating_color_inputs: false,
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
            force_quit: false,
            tab_rects: [zero_rect(); 3],
            sv_rect: zero_rect(),
            hue_rect: zero_rect(),
            preview_swatch_rect: zero_rect(),
            preset_rects: [zero_rect(); 8],
            custom_rects: [zero_rect(); CUSTOM_COLOR_SLOTS],
            brightness_row_rect: zero_rect(),
            mode_row_rect: zero_rect(),
            status_bar_rect: zero_rect(),
            conflict_rect: zero_rect(),
            set_card_bg_rect: zero_rect(),
            set_card_gpu_rect: zero_rect(),
            set_card_app_rect: zero_rect(),
            set_card_info_rect: zero_rect(),
            hex_edit: null_mut(),
            r_edit: null_mut(),
            g_edit: null_mut(),
            b_edit: null_mut(),
            save_custom_btn: null_mut(),
            bright_slider: null_mut(),
            mode_combo: null_mut(),
            power_btn: null_mut(),
            apply_save_btn: null_mut(),
            hdr_reset_btn: null_mut(),
            header_rows: Vec::new(),
            set_bg_chk: null_mut(),
            set_startup_chk: null_mut(),
            set_gpu_chk: null_mut(),
            set_rescan_btn: null_mut(),
            set_install_btn: null_mut(),
            set_quit_btn: null_mut(),
            worker_tx: Some(tx),
        }
    }

    fn s(&self, px: i32) -> i32 {
        (px * self.dpi as i32 + 48) / 96
    }

    fn create_gdi_resources(&mut self) {
        self.free_gdi_resources();
        unsafe {
            self.bg_brush = CreateSolidBrush(self.theme.bg);
            self.surface_brush = CreateSolidBrush(self.theme.surface);
            self.font_title = make_font(self.s(18), FW_BOLD);
            self.font_regular = make_font(self.s(14), FW_NORMAL);
            self.font_bold = make_font(self.s(14), FW_SEMIBOLD);
            self.font_small = make_font(self.s(12), FW_NORMAL);
        }
    }

    fn free_gdi_resources(&mut self) {
        unsafe {
            for h in [
                self.bg_brush as *mut core::ffi::c_void,
                self.surface_brush as _,
                self.font_title as _,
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
            self.font_title = null_mut();
            self.font_regular = null_mut();
            self.font_bold = null_mut();
            self.font_small = null_mut();
        }
    }

    fn load_app_icons(&mut self, hinst: HINSTANCE) {
        unsafe {
            self.app_icon_small = LoadImageW(
                hinst,
                APP_ICON_RES_ID as *const u16,
                IMAGE_ICON,
                self.s(20).max(16),
                self.s(20).max(16),
                LR_DEFAULTCOLOR,
            ) as HICON;
            self.app_icon_large = LoadImageW(
                hinst,
                APP_ICON_RES_ID as *const u16,
                IMAGE_ICON,
                self.s(32).max(32),
                self.s(32).max(32),
                LR_DEFAULTCOLOR,
            ) as HICON;
        }
    }

    fn install_tray_icon(&mut self, hwnd: HWND) {
        if self.tray_installed {
            self.update_tray_tooltip(hwnd);
            return;
        }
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
            }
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

    fn tray_tooltip_text(&self) -> String {
        if self.config.power_on {
            format!(
                "Minimal RGB — {} ({}% · {})",
                self.config.color.to_hex(),
                self.config.brightness,
                self.config.mode.display_name()
            )
        } else {
            "Minimal RGB — Off".to_string()
        }
    }

    fn schedule_live_preview(&self, hwnd: HWND) {
        unsafe {
            SetTimer(hwnd, TIMER_DEBOUNCE_PREVIEW, DEBOUNCE_MS, None);
        }
    }

    fn send_apply(&self, hwnd: HWND, save_to_flash: bool) {
        if let Some(ref tx) = self.worker_tx {
            let req = self.config.to_apply_request(save_to_flash);
            let _ = tx.send(WorkerJob {
                hwnd_raw: hwnd as usize,
                controller: self.controller.clone(),
                gpu: self.gpu.clone(),
                sync_gpu: self.config.sync_gpu,
                request: req,
                use_mock: self.use_mock,
            });
        }
        self.update_tray_tooltip(hwnd);
    }

    fn save_config_silent(&self) {
        let _ = self.config.save(&AppConfig::default_path());
    }

    fn sync_color_inputs(&mut self, skip_ctrl: HWND) {
        self.updating_color_inputs = true;
        unsafe {
            if !self.hex_edit.is_null() && self.hex_edit != skip_ctrl {
                let w = to_wide(&self.config.color.to_hex());
                SetWindowTextW(self.hex_edit, w.as_ptr());
            }
            if !self.r_edit.is_null() && self.r_edit != skip_ctrl {
                let w = to_wide(&self.config.color.r.to_string());
                SetWindowTextW(self.r_edit, w.as_ptr());
            }
            if !self.g_edit.is_null() && self.g_edit != skip_ctrl {
                let w = to_wide(&self.config.color.g.to_string());
                SetWindowTextW(self.g_edit, w.as_ptr());
            }
            if !self.b_edit.is_null() && self.b_edit != skip_ctrl {
                let w = to_wide(&self.config.color.b.to_string());
                SetWindowTextW(self.b_edit, w.as_ptr());
            }
        }
        self.updating_color_inputs = false;
    }

    fn sync_power_button(&self) {
        if self.power_btn.is_null() {
            return;
        }
        let label = if self.config.power_on {
            "Lights: On"
        } else {
            "Lights: Off"
        };
        let w = to_wide(label);
        unsafe {
            SetWindowTextW(self.power_btn, w.as_ptr());
        }
    }

    fn sync_tab_visibility(&self) {
        let show_light = if self.active_tab == ActiveTab::Lighting {
            SW_SHOW
        } else {
            SW_HIDE
        };
        let show_hdr = if self.active_tab == ActiveTab::Headers {
            SW_SHOW
        } else {
            SW_HIDE
        };
        let show_set = if self.active_tab == ActiveTab::Settings {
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
                self.mode_combo,
                self.power_btn,
                self.apply_save_btn,
            ] {
                if !h.is_null() {
                    ShowWindow(h, show_light);
                }
            }

            if !self.hdr_reset_btn.is_null() {
                ShowWindow(self.hdr_reset_btn, show_hdr);
            }
            for row in &self.header_rows {
                ShowWindow(row.check_hwnd, show_hdr);
                if !row.led_edit_hwnd.is_null() {
                    ShowWindow(row.led_edit_hwnd, show_hdr);
                }
                if !row.order_combo_hwnd.is_null() {
                    ShowWindow(row.order_combo_hwnd, show_hdr);
                }
            }

            for h in [
                self.set_bg_chk,
                self.set_startup_chk,
                self.set_gpu_chk,
                self.set_rescan_btn,
                self.set_install_btn,
                self.set_quit_btn,
            ] {
                if !h.is_null() {
                    ShowWindow(h, show_set);
                }
            }
        }
    }

    fn layout_controls(&mut self, hwnd: HWND) {
        let pad = self.s(18);
        let w = self.s(BASE_WIDTH);
        let inner_w = w - pad * 2;

        // Top brand bar: y = 12..54
        // Tab bar: y = 58..90
        let tab_top = self.s(58);
        let tab_h = self.s(30);
        let tab_gap = self.s(6);
        let tab_w = (inner_w - tab_gap * 2) / 3;
        for i in 0..3 {
            let left = pad + i as i32 * (tab_w + tab_gap);
            self.tab_rects[i] = RECT {
                left,
                top: tab_top,
                right: left + tab_w,
                bottom: tab_top + tab_h,
            };
        }

        let mut content_y = tab_top + tab_h + self.s(12);
        if self.conflicts.has_any() {
            self.conflict_rect = RECT {
                left: pad,
                top: content_y,
                right: pad + inner_w,
                bottom: content_y + self.s(24),
            };
            content_y += self.s(30);
        } else {
            self.conflict_rect = zero_rect();
        }

        // ==================== TAB 1: LIGHTING ====================
        let mut y = content_y;

        // Large 2D SV gradient box
        let sv_h = self.s(182);
        self.sv_rect = RECT {
            left: pad,
            top: y,
            right: pad + inner_w,
            bottom: y + sv_h,
        };
        y += sv_h + self.s(10);

        // Hue rainbow bar
        let hue_h = self.s(20);
        self.hue_rect = RECT {
            left: pad,
            top: y,
            right: pad + inner_w,
            bottom: y + hue_h,
        };
        y += hue_h + self.s(14);

        // Color Inspector Row: [Preview Swatch] [#HEX]  R [___] G [___] B [___]
        let row_h = self.s(26);
        let preview_w = self.s(34);
        self.preview_swatch_rect = RECT {
            left: pad,
            top: y,
            right: pad + preview_w,
            bottom: y + row_h,
        };
        let hex_x = pad + preview_w + self.s(10);
        let hex_w = self.s(86);

        let rgb_lbl_w = self.s(16);
        let rgb_box_w = self.s(54);
        let rgb_gap = self.s(10);
        let total_rgb_w = 3 * (rgb_lbl_w + rgb_box_w) + 2 * rgb_gap;
        let rgb_start_x = pad + inner_w - total_rgb_w;

        let r_x = rgb_start_x + rgb_lbl_w;
        let g_x = r_x + rgb_box_w + rgb_gap + rgb_lbl_w;
        let b_x = g_x + rgb_box_w + rgb_gap + rgb_lbl_w;

        unsafe {
            MoveWindow(self.hex_edit, hex_x, y, hex_w, row_h, 1);
            MoveWindow(self.r_edit, r_x, y, rgb_box_w, row_h, 1);
            MoveWindow(self.g_edit, g_x, y, rgb_box_w, row_h, 1);
            MoveWindow(self.b_edit, b_x, y, rgb_box_w, row_h, 1);
        }
        y += row_h + self.s(14);

        // Preset colors row (label left, 8 swatches)
        let sw_lbl_w = self.s(66);
        let save_btn_w = self.s(62);
        let sw_area_x = pad + sw_lbl_w;
        let sw_area_w = inner_w - sw_lbl_w - save_btn_w - self.s(10);
        let sw_step = sw_area_w / 8;
        let sw_size = self.s(24).min(sw_step - self.s(4));

        for i in 0..8 {
            let left = sw_area_x + i as i32 * sw_step + (sw_step - sw_size) / 2;
            self.preset_rects[i] = RECT {
                left,
                top: y,
                right: left + sw_size,
                bottom: y + sw_size,
            };
        }
        y += sw_size + self.s(10);

        // Custom colors row directly underneath + "+ Save" button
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
        y += sw_size + self.s(16);

        // Brightness row
        let lbl_w = self.s(82);
        let pct_w = self.s(44);
        self.brightness_row_rect = RECT {
            left: pad,
            top: y,
            right: pad + inner_w,
            bottom: y + self.s(26),
        };
        unsafe {
            MoveWindow(
                self.bright_slider,
                pad + lbl_w,
                y,
                inner_w - lbl_w - pct_w,
                self.s(26),
                1,
            );
        }
        y += self.s(34);

        // Mode dropdown + Lights On/Off toggle
        let power_w = self.s(96);
        let mode_w = inner_w - lbl_w - power_w - self.s(10);
        self.mode_row_rect = RECT {
            left: pad,
            top: y,
            right: pad + inner_w,
            bottom: y + self.s(28),
        };
        unsafe {
            MoveWindow(self.mode_combo, pad + lbl_w, y, mode_w, self.s(200), 1);
            MoveWindow(
                self.power_btn,
                pad + inner_w - power_w,
                y,
                power_w,
                self.s(26),
                1,
            );
        }
        y += self.s(42);

        // Bottom bar: status on left, Apply & Save primary button on right
        let apply_w = self.s(124);
        let apply_h = self.s(32);
        let bottom_y = (self.s(BASE_HEIGHT) - self.s(46)).max(y);
        self.status_bar_rect = RECT {
            left: pad,
            top: bottom_y,
            right: pad + inner_w - apply_w - self.s(10),
            bottom: bottom_y + apply_h,
        };
        unsafe {
            MoveWindow(
                self.apply_save_btn,
                pad + inner_w - apply_w,
                bottom_y,
                apply_w,
                apply_h,
                1,
            );
        }

        // ==================== TAB 2: HEADERS ====================
        let mut hy = content_y + self.s(26);
        let hdr_row_step = self.s(ROW_HEIGHT_HEADER);
        let hdr_box_h = self.s(ROW_HEIGHT_HEADER - 4);
        let hdr_cy_off = self.s(5);
        let hdr_chk_w = self.s(210);
        let hdr_chk_h = self.s(24);
        let hdr_pad_in = self.s(10);
        let hdr_sw_sz = self.s(20);
        let hdr_sw_gap = self.s(16);
        let hdr_right_w = self.s(86);
        let hdr_combo_h = self.s(160);
        for row in &mut self.header_rows {
            row.row_rect = RECT {
                left: pad,
                top: hy,
                right: pad + inner_w,
                bottom: hy + hdr_box_h,
            };
            let cy = hy + hdr_cy_off;
            unsafe {
                MoveWindow(row.check_hwnd, pad + hdr_pad_in, cy, hdr_chk_w, hdr_chk_h, 1);
            }
            let sw_x = pad + hdr_chk_w + hdr_sw_gap;
            let sw_y = hy + (hdr_box_h - hdr_sw_sz) / 2;
            row.swatch_rect = RECT {
                left: sw_x,
                top: sw_y,
                right: sw_x + hdr_sw_sz,
                bottom: sw_y + hdr_sw_sz,
            };
            let right_x = pad + inner_w - hdr_right_w - hdr_pad_in;
            unsafe {
                if !row.led_edit_hwnd.is_null() {
                    MoveWindow(row.led_edit_hwnd, right_x, cy, hdr_right_w, hdr_chk_h, 1);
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
                hy + self.s(12),
                self.s(170),
                self.s(30),
                1,
            );
        }

        // ==================== TAB 3: SETTINGS ====================
        let mut sy = content_y;

        // Card 1: Background & Startup
        let card1_h = self.s(98);
        self.set_card_bg_rect = RECT {
            left: pad,
            top: sy,
            right: pad + inner_w,
            bottom: sy + card1_h,
        };
        unsafe {
            MoveWindow(
                self.set_bg_chk,
                pad + self.s(14),
                sy + self.s(34),
                inner_w - self.s(28),
                self.s(24),
                1,
            );
            MoveWindow(
                self.set_startup_chk,
                pad + self.s(14),
                sy + self.s(62),
                inner_w - self.s(28),
                self.s(24),
                1,
            );
        }
        sy += card1_h + self.s(12);

        // Card 2: GPU RGB Sync
        let card2_h = self.s(96);
        self.set_card_gpu_rect = RECT {
            left: pad,
            top: sy,
            right: pad + inner_w,
            bottom: sy + card2_h,
        };
        let rescan_w = self.s(132);
        unsafe {
            MoveWindow(
                self.set_gpu_chk,
                pad + self.s(14),
                sy + self.s(34),
                inner_w - rescan_w - self.s(36),
                self.s(24),
                1,
            );
            MoveWindow(
                self.set_rescan_btn,
                pad + inner_w - rescan_w - self.s(12),
                sy + self.s(32),
                rescan_w,
                self.s(28),
                1,
            );
        }
        sy += card2_h + self.s(12);

        // Card 3: Windows App Integration
        let card3_h = self.s(82);
        self.set_card_app_rect = RECT {
            left: pad,
            top: sy,
            right: pad + inner_w,
            bottom: sy + card3_h,
        };
        let inst_w = self.s(164);
        unsafe {
            MoveWindow(
                self.set_install_btn,
                pad + inner_w - inst_w - self.s(12),
                sy + self.s(34),
                inst_w,
                self.s(30),
                1,
            );
        }
        sy += card3_h + self.s(12);

        // Card 4: Hardware Diagnostics
        let card4_h = self.s(106);
        self.set_card_info_rect = RECT {
            left: pad,
            top: sy,
            right: pad + inner_w,
            bottom: sy + card4_h,
        };
        sy += card4_h + self.s(14);

        // Quit button bottom-right
        let quit_w = self.s(148);
        unsafe {
            MoveWindow(
                self.set_quit_btn,
                pad + inner_w - quit_w,
                sy.min(self.s(BASE_HEIGHT) - self.s(46)),
                quit_w,
                self.s(30),
                1,
            );
        }

        // Resize outer window frame cleanly for current DPI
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
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                wr.right - wr.left,
                wr.bottom - wr.top,
                SWP_NOMOVE | SWP_NOZORDER,
            );
        }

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
            self.mode_combo,
            self.power_btn,
            self.hdr_reset_btn,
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
        }
    }

    fn update_from_sv_point(&mut self, hwnd: HWND, x: i32, y: i32) {
        let w = (self.sv_rect.right - self.sv_rect.left - 1).max(1);
        let h = (self.sv_rect.bottom - self.sv_rect.top - 1).max(1);
        let cx = (x - self.sv_rect.left).clamp(0, w);
        let cy = (y - self.sv_rect.top).clamp(0, h);
        self.hsv.s = cx as f32 / w as f32;
        self.hsv.v = 1.0 - (cy as f32 / h as f32);
        self.config.color = self.hsv.to_rgb();
        self.config.power_on = true;
        self.sync_color_inputs(null_mut());
        self.sync_power_button();
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
        self.schedule_live_preview(hwnd);
    }

    fn update_from_hue_point(&mut self, hwnd: HWND, x: i32) {
        let w = (self.hue_rect.right - self.hue_rect.left - 1).max(1);
        let cx = (x - self.hue_rect.left).clamp(0, w);
        self.hsv.h = (cx as f32 / w as f32) * 359.9;
        self.config.color = self.hsv.to_rgb();
        self.config.power_on = true;
        self.sync_color_inputs(null_mut());
        self.sync_power_button();
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
        self.schedule_live_preview(hwnd);
    }

    fn set_color_and_apply_now(&mut self, hwnd: HWND, c: Rgb, skip_ctrl: HWND) {
        self.config.color = c;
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
        let c = self.config.color;
        if let Some(empty_idx) = self.config.custom_colors.iter().position(|s| s.is_none()) {
            self.config.custom_colors[empty_idx] = Some(c);
        } else {
            // Rotate slots right and place newest in slot 0 so "+ Save" always feels responsive
            for i in (1..CUSTOM_COLOR_SLOTS).rev() {
                self.config.custom_colors[i] = self.config.custom_colors[i - 1];
            }
            self.config.custom_colors[0] = Some(c);
        }
        self.save_config_silent();
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn rescan_hardware(&mut self, hwnd: HWND) {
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

            // Full offscreen double-buffer: eliminates flicker and prevents any dot/cursor artifacts.
            let mem_dc = CreateCompatibleDC(screen_dc);
            let mem_bmp = CreateCompatibleBitmap(screen_dc, width, height);
            let old_bmp = SelectObject(mem_dc, mem_bmp as _);

            FillRect(mem_dc, &rc, self.bg_brush);
            SetBkMode(mem_dc, TRANSPARENT as i32);

            self.paint_header_and_tabs(mem_dc, width);

            if self.conflicts.has_any() {
                if let Some(summary) = self.conflicts.summary_line() {
                    let warn_br = CreateSolidBrush(self.theme.warning_bg);
                    let warn_pen = CreatePen(PS_SOLID, 1, self.theme.border);
                    let old_br = SelectObject(mem_dc, warn_br as _);
                    let old_pen = SelectObject(mem_dc, warn_pen as _);
                    RoundRect(
                        mem_dc,
                        self.conflict_rect.left,
                        self.conflict_rect.top,
                        self.conflict_rect.right,
                        self.conflict_rect.bottom,
                        self.s(6),
                        self.s(6),
                    );
                    SelectObject(mem_dc, old_br);
                    SelectObject(mem_dc, old_pen);
                    DeleteObject(warn_br as _);
                    DeleteObject(warn_pen as _);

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
                ActiveTab::Headers => self.paint_headers_tab(mem_dc),
                ActiveTab::Settings => self.paint_settings_tab(mem_dc),
            }

            BitBlt(screen_dc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
            DeleteObject(mem_bmp as _);
            DeleteDC(mem_dc);

            EndPaint(hwnd, &ps);
        }
    }

    unsafe fn paint_header_and_tabs(&self, hdc: HDC, width: i32) {
        let pad = self.s(18);

        // Brand icon
        let icon_sz = self.s(28);
        if !self.app_icon_large.is_null() {
            DrawIconEx(
                hdc,
                pad,
                self.s(13),
                self.app_icon_large,
                icon_sz,
                icon_sz,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }

        // Title + concise subtitle (board + GPU)
        let title_rc = RECT {
            left: pad + icon_sz + self.s(10),
            top: self.s(10),
            right: width - pad,
            bottom: self.s(30),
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
            left: pad + icon_sz + self.s(10),
            top: self.s(30),
            right: width - pad,
            bottom: self.s(46),
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            &subtitle,
            &sub_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // 3 Tabs
        let labels = ["Lighting", "Headers", "Settings"];
        for (i, label) in labels.iter().enumerate() {
            let r = self.tab_rects[i];
            let selected = self.active_tab as usize == i;
            let fill = if selected {
                self.theme.surface_alt
            } else {
                self.theme.surface
            };
            let border = if selected {
                self.theme.accent
            } else {
                self.theme.border
            };
            draw_rounded_box(hdc, &r, self.s(8), fill, border);

            draw_text(
                hdc,
                if selected {
                    self.font_bold
                } else {
                    self.font_regular
                },
                if selected {
                    self.theme.text
                } else {
                    self.theme.muted
                },
                label,
                &r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Sleek bottom accent indicator on active tab
            if selected {
                let bar = RECT {
                    left: r.left + self.s(18),
                    top: r.bottom - self.s(3),
                    right: r.right - self.s(18),
                    bottom: r.bottom - self.s(1),
                };
                let acc_br = CreateSolidBrush(self.theme.accent);
                FillRect(hdc, &bar, acc_br);
                DeleteObject(acc_br as _);
            }
        }
    }

    unsafe fn paint_lighting_tab(&mut self, hdc: HDC) {
        let sv_w = (self.sv_rect.right - self.sv_rect.left).max(1);
        let sv_h = (self.sv_rect.bottom - self.sv_rect.top).max(1);
        let hue_w = (self.hue_rect.right - self.hue_rect.left).max(1);
        let hue_h = (self.hue_rect.bottom - self.hue_rect.top).max(1);

        self.bitmaps.ensure_size(hdc, sv_w, sv_h, hue_w, hue_h);
        self.bitmaps.render_sv_if_needed(self.hsv.h);

        // 2D SV gradient box + strictly clipped crosshair dot (NEVER detaches or bleeds outside!)
        self.bitmaps.blit_sv(hdc, self.sv_rect.left, self.sv_rect.top);
        let saved_sv = SaveDC(hdc);
        IntersectClipRect(
            hdc,
            self.sv_rect.left,
            self.sv_rect.top,
            self.sv_rect.right,
            self.sv_rect.bottom,
        );
        let dot_x = (self.sv_rect.left + (self.hsv.s * (sv_w - 1) as f32).round() as i32)
            .clamp(self.sv_rect.left, self.sv_rect.right - 1);
        let dot_y = (self.sv_rect.top + ((1.0 - self.hsv.v) * (sv_h - 1) as f32).round() as i32)
            .clamp(self.sv_rect.top, self.sv_rect.bottom - 1);
        draw_clipped_picker_dot(hdc, dot_x, dot_y, self.s(7), self.config.color);
        RestoreDC(hdc, saved_sv);
        draw_frame(hdc, &self.sv_rect, self.theme.border);

        // Hue rainbow bar + clipped thumb indicator
        self.bitmaps
            .blit_hue(hdc, self.hue_rect.left, self.hue_rect.top);
        let saved_hue = SaveDC(hdc);
        IntersectClipRect(
            hdc,
            self.hue_rect.left,
            self.hue_rect.top,
            self.hue_rect.right,
            self.hue_rect.bottom,
        );
        let hx = (self.hue_rect.left
            + ((self.hsv.h / 360.0) * (hue_w - 1) as f32).round() as i32)
            .clamp(self.hue_rect.left + self.s(3), self.hue_rect.right - self.s(4));
        let thumb_rc = RECT {
            left: hx - self.s(3),
            top: self.hue_rect.top + 1,
            right: hx + self.s(4),
            bottom: self.hue_rect.bottom - 1,
        };
        draw_rounded_box(hdc, &thumb_rc, self.s(3), 0x00FFFFFF, 0x00101014);
        RestoreDC(hdc, saved_hue);
        draw_frame(hdc, &self.hue_rect, self.theme.border);

        // Live color preview swatch
        let preview_col = if self.config.power_on {
            rgb_to_colorref(self.config.color)
        } else {
            self.theme.surface
        };
        draw_rounded_box(
            hdc,
            &self.preview_swatch_rect,
            self.s(6),
            preview_col,
            self.theme.border,
        );

        // R / G / B labels right next to their edit boxes
        let rgb_lbl_w = self.s(16);
        let rgb_box_w = self.s(54);
        let rgb_gap = self.s(10);
        let pad = self.s(18);
        let inner_w = self.s(BASE_WIDTH) - pad * 2;
        let total_rgb_w = 3 * (rgb_lbl_w + rgb_box_w) + 2 * rgb_gap;
        let rgb_start_x = pad + inner_w - total_rgb_w;
        let row_top = self.preview_swatch_rect.top;
        let row_bot = self.preview_swatch_rect.bottom;

        for (idx, (ch, col)) in [
            ("R", 0x006666F8u32), // subtle red tint
            ("G", 0x0077DE4Au32), // subtle green tint
            ("B", 0x00FA9E60u32), // subtle blue tint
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
                if self.theme.dark { *col } else { self.theme.muted },
                ch,
                &lrc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        }

        // "Presets" label + 8 preset swatches
        let preset_lbl_rc = RECT {
            left: pad,
            top: self.preset_rects[0].top,
            right: pad + self.s(64),
            bottom: self.preset_rects[0].bottom,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "Presets",
            &preset_lbl_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        for (i, &(_name, c)) in PRESET_SWATCHES.iter().enumerate() {
            let r = self.preset_rects[i];
            let active = self.config.color == c && self.config.power_on;
            let border = if active {
                self.theme.accent
            } else {
                self.theme.border
            };
            draw_rounded_box(hdc, &r, self.s(6), rgb_to_colorref(c), border);
            if active {
                let inner = RECT {
                    left: r.left + 2,
                    top: r.top + 2,
                    right: r.right - 2,
                    bottom: r.bottom - 2,
                };
                draw_frame(hdc, &inner, 0x00FFFFFF);
            }
        }

        // "Custom" label + 8 persistent custom swatches
        let custom_lbl_rc = RECT {
            left: pad,
            top: self.custom_rects[0].top,
            right: pad + self.s(64),
            bottom: self.custom_rects[0].bottom,
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "Custom",
            &custom_lbl_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        for (i, slot) in self.config.custom_colors.iter().enumerate() {
            let r = self.custom_rects[i];
            if let Some(c) = *slot {
                let active = self.config.color == c && self.config.power_on;
                let border = if active {
                    self.theme.accent
                } else {
                    self.theme.border
                };
                draw_rounded_box(hdc, &r, self.s(6), rgb_to_colorref(c), border);
                if active {
                    let inner = RECT {
                        left: r.left + 2,
                        top: r.top + 2,
                        right: r.right - 2,
                        bottom: r.bottom - 2,
                    };
                    draw_frame(hdc, &inner, 0x00FFFFFF);
                }
            } else {
                draw_rounded_box(hdc, &r, self.s(6), self.theme.surface, self.theme.border);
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
            right: self.brightness_row_rect.left + self.s(80),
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
            left: self.brightness_row_rect.right - self.s(42),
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

        // Mode label
        let mode_lbl = RECT {
            left: self.mode_row_rect.left,
            top: self.mode_row_rect.top,
            right: self.mode_row_rect.left + self.s(80),
            bottom: self.mode_row_rect.bottom,
        };
        draw_text(
            hdc,
            self.font_regular,
            self.theme.text,
            "Effect",
            &mode_lbl,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Subtle divider above footer
        let div_y = self.status_bar_rect.top - self.s(10);
        let pen = CreatePen(PS_SOLID, 1, self.theme.border);
        let old_pen = SelectObject(hdc, pen as _);
        MoveToEx(hdc, pad, div_y, null_mut());
        LineTo(hdc, self.s(BASE_WIDTH) - pad, div_y);
        SelectObject(hdc, old_pen);
        DeleteObject(pen as _);

        // Live status indicator
        let status_col = if self.status_is_error {
            self.theme.warning_text
        } else {
            self.theme.muted
        };
        draw_text(
            hdc,
            self.font_small,
            status_col,
            &self.status_line,
            &self.status_bar_rect,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }

    unsafe fn paint_headers_tab(&self, hdc: HDC) {
        let pad = self.s(18);
        let inner_w = self.s(BASE_WIDTH) - pad * 2;
        let top = if self.conflicts.has_any() {
            self.conflict_rect.bottom + self.s(6)
        } else {
            self.tab_rects[0].bottom + self.s(12)
        };

        let hint_rc = RECT {
            left: pad,
            top,
            right: pad + inner_w,
            bottom: top + self.s(20),
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            "Left-click a swatch to override with current color · Right-click to re-sync",
            &hint_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        for row in &self.header_rows {
            draw_rounded_box(
                hdc,
                &row.row_rect,
                self.s(8),
                self.theme.surface,
                self.theme.border,
            );
            let cfg_opt = self.config.headers.iter().find(|c| c.id == row.header_id);
            let is_custom = cfg_opt.and_then(|c| c.color_override).is_some();
            let c = cfg_opt
                .and_then(|c| c.color_override)
                .unwrap_or(self.config.color);
            draw_rounded_box(
                hdc,
                &row.swatch_rect,
                self.s(5),
                rgb_to_colorref(c),
                if is_custom {
                    self.theme.accent
                } else {
                    self.theme.border
                },
            );

            let badge_rc = RECT {
                left: row.swatch_rect.right + self.s(10),
                top: row.row_rect.top,
                right: row.row_rect.right - self.s(102),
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
    }

    unsafe fn paint_settings_tab(&self, hdc: HDC) {
        // Card 1: Background & Startup
        draw_card(
            hdc,
            &self.set_card_bg_rect,
            "Background & Startup",
            self.font_bold,
            &self.theme,
            self.s(10),
        );

        // Card 2: GPU RGB Sync
        draw_card(
            hdc,
            &self.set_card_gpu_rect,
            "GPU RGB Sync",
            self.font_bold,
            &self.theme,
            self.s(10),
        );
        let gpu_text = match &self.gpu {
            Some(g) => format!("Detected: {}", g.short_label()),
            None => "No supported GPU RGB controller detected via user-mode I2C".into(),
        };
        let gpu_rc = RECT {
            left: self.set_card_gpu_rect.left + self.s(14),
            top: self.set_card_gpu_rect.top + self.s(64),
            right: self.set_card_gpu_rect.right - self.s(14),
            bottom: self.set_card_gpu_rect.bottom - self.s(8),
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

        // Card 3: Windows App Integration
        draw_card(
            hdc,
            &self.set_card_app_rect,
            "Windows App Integration",
            self.font_bold,
            &self.theme,
            self.s(10),
        );
        let inst_rc = RECT {
            left: self.set_card_app_rect.left + self.s(14),
            top: self.set_card_app_rect.top + self.s(36),
            right: self.set_card_app_rect.right - self.s(186),
            bottom: self.set_card_app_rect.bottom - self.s(10),
        };
        draw_text(
            hdc,
            self.font_small,
            self.theme.muted,
            &self.install_status_note,
            &inst_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Card 4: Hardware Info
        draw_card(
            hdc,
            &self.set_card_info_rect,
            "Hardware Diagnostics",
            self.font_bold,
            &self.theme,
            self.s(10),
        );
        let ctrl_line = if let Some(ref c) = self.controller {
            format!(
                "Controller: {} (VID {:04X} PID {:04X})",
                c.info.name, c.info.vid, c.info.pid
            )
        } else if self.use_mock {
            "Controller: Virtual Mock Controller".into()
        } else {
            "Controller: Not detected".into()
        };
        let board_line = if self.bios_version.is_empty() {
            format!("Board: {}", self.board_label)
        } else {
            format!("Board: {} (BIOS {})", self.board_label, self.bios_version)
        };
        let conflict_line = self
            .conflicts
            .summary_line()
            .map(|s| format!("Conflicts: {s}"))
            .unwrap_or_else(|| "Conflicts: None detected".into());

        for (i, line) in [board_line, ctrl_line, conflict_line].iter().enumerate() {
            let y = self.set_card_info_rect.top + self.s(32) + i as i32 * self.s(22);
            let lrc = RECT {
                left: self.set_card_info_rect.left + self.s(14),
                top: y,
                right: self.set_card_info_rect.right - self.s(14),
                bottom: y + self.s(20),
            };
            draw_text(
                hdc,
                self.font_small,
                self.theme.muted,
                line,
                &lrc,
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

        // If another instance is already running (even hidden in the tray), wake and focus it.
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

        let icon_big = LoadImageW(
            hinst,
            APP_ICON_RES_ID as *const u16,
            IMAGE_ICON,
            32,
            32,
            LR_DEFAULTCOLOR,
        ) as HICON;
        let icon_sm = LoadImageW(
            hinst,
            APP_ICON_RES_ID as *const u16,
            IMAGE_ICON,
            16,
            16,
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

        SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, icon_big as LPARAM);
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, icon_sm as LPARAM);

        if start_minimized {
            let st = &mut *state_ptr;
            st.install_tray_icon(hwnd);
            st.send_apply(hwnd, false);
            ShowWindow(hwnd, SW_HIDE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    Ok(())
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(&wake) = WAKE_MSG_ID.get() {
        if wake != 0 && msg == wake {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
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
        apply_titlebar_theme(hwnd, st.theme.dark);
        create_child_controls(hwnd, st);
        st.apply_fonts_to_children();
        st.layout_controls(hwnd);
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
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            st.paint(hwnd);
            0
        }
        WM_DPICHANGED => {
            st.dpi = ((wparam & 0xFFFF) as u32).max(96);
            st.create_gdi_resources();
            st.apply_fonts_to_children();
            st.layout_controls(hwnd);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            let ctrl = lparam as HWND;
            SetTextColor(hdc, st.theme.text);
            if is_settings_checkbox(st, ctrl) || is_header_checkbox(st, ctrl) {
                SetBkColor(hdc, st.theme.surface);
                st.surface_brush as LRESULT
            } else {
                SetBkColor(hdc, st.theme.bg);
                st.bg_brush as LRESULT
            }
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, st.theme.text);
            SetBkColor(hdc, st.theme.surface);
            st.surface_brush as LRESULT
        }
        WM_APPLY_RESULT => {
            st.status_is_error = wparam != 0;
            if let Some(store) = LAST_WORKER_STATUS.get() {
                if let Ok(guard) = store.lock() {
                    if let Some(ref text) = *guard {
                        st.status_line = text.clone();
                    }
                }
            }
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_TRAY_ICON => {
            let evt = (lparam & 0xFFFF) as u32;
            if evt == WM_LBUTTONUP || evt == WM_LBUTTONDBLCLK {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            } else if evt == WM_RBUTTONUP {
                st.show_tray_menu(hwnd);
            }
            0
        }
        WM_CLOSE => {
            st.save_config_silent();
            if st.config.run_in_background && !st.force_quit {
                st.install_tray_icon(hwnd);
                ShowWindow(hwnd, SW_HIDE);
                0
            } else {
                DestroyWindow(hwnd);
                0
            }
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;

            // Tab switching
            for (i, r) in st.tab_rects.iter().enumerate() {
                if pt_in_rect(x, y, r) {
                    st.active_tab = match i {
                        0 => ActiveTab::Lighting,
                        1 => ActiveTab::Headers,
                        _ => ActiveTab::Settings,
                    };
                    st.sync_tab_visibility();
                    InvalidateRect(hwnd, null(), 0);
                    return 0;
                }
            }

            if st.active_tab == ActiveTab::Lighting {
                if pt_in_rect(x, y, &st.sv_rect) {
                    st.drag = DragTarget::SvBox;
                    SetCapture(hwnd);
                    st.update_from_sv_point(hwnd, x, y);
                    return 0;
                }
                if pt_in_rect(x, y, &st.hue_rect) {
                    st.drag = DragTarget::HueBar;
                    SetCapture(hwnd);
                    st.update_from_hue_point(hwnd, x);
                    return 0;
                }
                for (i, r) in st.preset_rects.iter().enumerate() {
                    if pt_in_rect(x, y, r) {
                        st.set_color_and_apply_now(hwnd, PRESET_SWATCHES[i].1, null_mut());
                        return 0;
                    }
                }
                for i in 0..CUSTOM_COLOR_SLOTS {
                    if pt_in_rect(x, y, &st.custom_rects[i]) {
                        if let Some(c) = st.config.custom_colors[i] {
                            st.set_color_and_apply_now(hwnd, c, null_mut());
                        } else {
                            st.config.custom_colors[i] = Some(st.config.color);
                            st.save_config_silent();
                            InvalidateRect(hwnd, null(), 0);
                        }
                        return 0;
                    }
                }
            } else if st.active_tab == ActiveTab::Headers {
                for row in &st.header_rows {
                    if pt_in_rect(x, y, &row.swatch_rect) {
                        if let Some(hcfg) = st
                            .config
                            .headers
                            .iter_mut()
                            .find(|c| c.id == row.header_id)
                        {
                            hcfg.color_override = Some(st.config.color);
                        }
                        InvalidateRect(hwnd, null(), 0);
                        st.send_apply(hwnd, false);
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
                for i in 0..CUSTOM_COLOR_SLOTS {
                    if pt_in_rect(x, y, &st.custom_rects[i]) {
                        if st.config.custom_colors[i] == Some(st.config.color) {
                            st.config.custom_colors[i] = None;
                        } else {
                            st.config.custom_colors[i] = Some(st.config.color);
                        }
                        st.save_config_silent();
                        InvalidateRect(hwnd, null(), 0);
                        return 0;
                    }
                }
            } else if st.active_tab == ActiveTab::Headers {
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
                        InvalidateRect(hwnd, null(), 0);
                        st.send_apply(hwnd, false);
                        return 0;
                    }
                }
            }
            0
        }
        WM_MOUSEMOVE => {
            if st.drag != DragTarget::None {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                match st.drag {
                    DragTarget::SvBox => st.update_from_sv_point(hwnd, x, y),
                    DragTarget::HueBar => st.update_from_hue_point(hwnd, x),
                    DragTarget::None => {}
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if st.drag != DragTarget::None {
                st.drag = DragTarget::None;
                ReleaseCapture();
                KillTimer(hwnd, TIMER_DEBOUNCE_PREVIEW);
                st.send_apply(hwnd, false);
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_DEBOUNCE_PREVIEW {
                KillTimer(hwnd, TIMER_DEBOUNCE_PREVIEW);
                st.send_apply(hwnd, false);
            }
            0
        }
        WM_HSCROLL => {
            if (lparam as HWND) == st.bright_slider {
                let pos = SendMessageW(st.bright_slider, TBM_GETPOS, 0, 0) as i32;
                let clamped = pos.clamp(0, 100) as u8;
                if clamped != st.config.brightness {
                    st.config.brightness = clamped;
                    InvalidateRect(hwnd, null(), 0);
                    st.schedule_live_preview(hwnd);
                }
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            handle_command(hwnd, st, id, code);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_DEBOUNCE_PREVIEW);
            st.remove_tray_icon(hwnd);
            st.free_gdi_resources();
            if !st.app_icon_small.is_null() {
                DestroyIcon(st.app_icon_small);
            }
            if !st.app_icon_large.is_null() {
                DestroyIcon(st.app_icon_large);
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

    // Lighting controls
    st.hex_edit = CreateWindowExW(
        0,
        to_wide("EDIT").as_ptr(),
        to_wide(&st.config.color.to_hex()).as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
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
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32,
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
    st.r_edit = make_rgb_edit(st.config.color.r, ID_R_EDIT);
    st.g_edit = make_rgb_edit(st.config.color.g, ID_G_EDIT);
    st.b_edit = make_rgb_edit(st.config.color.b, ID_B_EDIT);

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

    st.mode_combo = CreateWindowExW(
        0,
        to_wide("COMBOBOX").as_ptr(),
        null(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST as u32,
        0,
        0,
        180,
        200,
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

    st.power_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide(if st.config.power_on {
            "Lights: On"
        } else {
            "Lights: Off"
        })
        .as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        96,
        26,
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

    // Headers tab controls
    st.hdr_reset_btn = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Reset All to Synced").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_PUSHBUTTON as u32,
        0,
        0,
        170,
        30,
        hwnd,
        ID_HDR_RESET_BTN as _,
        hinst,
        null(),
    );

    let headers = st.controller_info.headers.clone();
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
            to_wide(&h.name).as_ptr(),
            WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            0,
            0,
            200,
            24,
            hwnd,
            (ID_HDR_CHECK_BASE + idx as i32) as _,
            hinst,
            null(),
        );
        SendMessageW(check, BM_SETCHECK, if hcfg.enabled { 1 } else { 0 }, 0);

        let (led_edit, order_combo) = match h.kind {
            HeaderKind::Argb5V => {
                let edit = CreateWindowExW(
                    0,
                    to_wide("EDIT").as_ptr(),
                    to_wide(&hcfg.led_count.to_string()).as_ptr(),
                    WS_CHILD | WS_BORDER | WS_TABSTOP | ES_NUMBER as u32,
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
                    WS_CHILD | WS_TABSTOP | CBS_DROPDOWNLIST as u32,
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
            check_hwnd: check,
            led_edit_hwnd: led_edit,
            order_combo_hwnd: order_combo,
            swatch_rect: zero_rect(),
            row_rect: zero_rect(),
        });
    }

    // Settings tab controls
    st.set_bg_chk = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Run in background (hide to system tray when closed)").as_ptr(),
        WS_CHILD | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        0,
        0,
        360,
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
        132,
        28,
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
        164,
        30,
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
}

unsafe fn handle_command(hwnd: HWND, st: &mut AppState, id: i32, code: u32) {
    // Tray menu commands
    match id as usize {
        ID_TRAY_OPEN => {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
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
                st.config.mode = mode;
                st.config.power_on = true;
                st.sync_power_button();
                st.save_config_silent();
                InvalidateRect(hwnd, null(), 0);
                st.send_apply(hwnd, false);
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
        ID_SET_BG_CHK => {
            let checked = SendMessageW(st.set_bg_chk, BM_GETCHECK, 0, 0) != 0;
            st.config.run_in_background = checked;
            if checked {
                st.install_tray_icon(hwnd);
            } else {
                st.remove_tray_icon(hwnd);
            }
            if st.config.apply_at_startup {
                if let Ok(exe) = preferred_startup_exe() {
                    let _ = set_startup_enabled(true, &exe, checked);
                }
            }
            st.save_config_silent();
        }
        ID_SET_STARTUP_CHK => {
            let checked = SendMessageW(st.set_startup_chk, BM_GETCHECK, 0, 0) != 0;
            st.config.apply_at_startup = checked;
            if let Ok(exe) = preferred_startup_exe() {
                let _ = set_startup_enabled(checked, &exe, st.config.run_in_background);
            }
            st.save_config_silent();
        }
        ID_SET_GPU_CHK => {
            let checked = SendMessageW(st.set_gpu_chk, BM_GETCHECK, 0, 0) != 0;
            st.config.sync_gpu = checked;
            st.save_config_silent();
            InvalidateRect(hwnd, null(), 0);
            if checked {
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
                        let _ = set_startup_enabled(true, &r.exe_path, st.config.run_in_background);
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
            if (ID_HDR_CHECK_BASE..ID_HDR_LED_EDIT_BASE).contains(&id) {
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
                    st.send_apply(hwnd, false);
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

fn is_settings_checkbox(st: &AppState, ctrl: HWND) -> bool {
    ctrl == st.set_bg_chk || ctrl == st.set_startup_chk || ctrl == st.set_gpu_chk
}

fn is_header_checkbox(st: &AppState, ctrl: HWND) -> bool {
    st.header_rows.iter().any(|r| r.check_hwnd == ctrl)
}

unsafe fn draw_clipped_picker_dot(hdc: HDC, cx: i32, cy: i32, r: i32, fill: Rgb) {
    // Outer dark halo + bright white ring + live color center dot (all clipped strictly to sv_rect).
    let outer_pen = CreatePen(PS_SOLID, 2, 0x00101014);
    let inner_pen = CreatePen(PS_SOLID, 2, 0x00FFFFFF);
    let fill_br = CreateSolidBrush(rgb_to_colorref(fill));

    let old_br = SelectObject(hdc, fill_br as _);
    let old_pen = SelectObject(hdc, outer_pen as _);
    Ellipse(hdc, cx - r - 1, cy - r - 1, cx + r + 2, cy + r + 2);
    SelectObject(hdc, inner_pen as _);
    Ellipse(hdc, cx - r + 1, cy - r + 1, cx + r, cy + r);

    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(outer_pen as _);
    DeleteObject(inner_pen as _);
    DeleteObject(fill_br as _);
}

unsafe fn draw_rounded_box(hdc: HDC, rect: &RECT, radius: i32, fill: COLORREF, border: COLORREF) {
    let br = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_br = SelectObject(hdc, br as _);
    let old_pen = SelectObject(hdc, pen as _);
    RoundRect(
        hdc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius,
        radius,
    );
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(br as _);
    DeleteObject(pen as _);
}

unsafe fn draw_card(
    hdc: HDC,
    rect: &RECT,
    title: &str,
    font_bold: HFONT,
    theme: &Theme,
    radius: i32,
) {
    draw_rounded_box(hdc, rect, radius, theme.surface, theme.border);
    let title_rc = RECT {
        left: rect.left + 14,
        top: rect.top + 8,
        right: rect.right - 14,
        bottom: rect.top + 28,
    };
    draw_text(
        hdc,
        font_bold,
        theme.text,
        title,
        &title_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
}

unsafe fn draw_frame(hdc: HDC, rect: &RECT, color: COLORREF) {
    let br = CreateSolidBrush(color);
    FrameRect(hdc, rect, br);
    DeleteObject(br as _);
}

unsafe fn draw_text(hdc: HDC, font: HFONT, color: COLORREF, text: &str, rect: &RECT, flags: u32) {
    let old = SelectObject(hdc, font as _);
    SetTextColor(hdc, color);
    let w = to_wide(text);
    let mut r = *rect;
    DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut r, flags);
    SelectObject(hdc, old);
}

unsafe fn make_font(height: i32, weight: u32) -> HFONT {
    let face = to_wide("Segoe UI");
    CreateFontW(
        -height,
        0,
        0,
        0,
        weight as i32,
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
    dst.fill(0);
    for (i, ch) in text.encode_utf16().take(127).enumerate() {
        dst[i] = ch;
    }
}

fn pt_in_rect(x: i32, y: i32, r: &RECT) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn rgb_to_colorref(c: Rgb) -> COLORREF {
    (c.r as u32) | ((c.g as u32) << 8) | ((c.b as u32) << 16)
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
