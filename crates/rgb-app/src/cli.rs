use crate::ui::font::RUSSO_ONE_LICENSE;
use crate::ui::{WINDOW_CLASS, WM_RELOAD_CONFIG};
use core::ptr::null;
use rgb_core::{AppConfig, Controller, HardwareMode, Rgb, MAX_MODE_SPEED, MIN_MODE_SPEED};
use rgb_drivers::{
    apply_to_detected, apply_to_gpu, detect_controllers, detect_gpu_rgb, MockController,
};
use rgb_hid::enumerate_hid_devices;
use rgb_platform::{
    detect_conflicts, install_windows_app, read_motherboard_info, uninstall_windows_app,
    InstanceGuard,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SendMessageTimeoutW, SMTO_ABORTIFHUNG,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Gui {
        use_mock: bool,
        start_minimized: bool,
    },
    Help,
    Licenses,
    Detect,
    DumpHid,
    Install,
    Uninstall,
    Apply {
        color: Option<Rgb>,
        brightness: Option<u8>,
        mode: Option<HardwareMode>,
        speed: Option<u16>,
        off: bool,
        use_mock: bool,
        save_config: bool,
    },
}

pub fn parse_args(args: &[String]) -> Result<CliCommand, String> {
    if args.is_empty() {
        return Ok(CliCommand::Gui {
            use_mock: false,
            start_minimized: false,
        });
    }

    let mut use_mock = false;
    let mut start_minimized = false;
    let mut detect = false;
    let mut dump_hid = false;
    let mut install = false;
    let mut uninstall = false;
    let mut apply = false;
    let mut off = false;
    let mut color: Option<Rgb> = None;
    let mut brightness: Option<u8> = None;
    let mut mode: Option<HardwareMode> = None;
    let mut speed: Option<u16> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(CliCommand::Help),
            "--licenses" => return Ok(CliCommand::Licenses),
            "--detect" | "--list" => detect = true,
            "--dump-hid" => dump_hid = true,
            "--install" => install = true,
            "--uninstall" => uninstall = true,
            "--minimized" | "--tray" => start_minimized = true,
            "--apply" => apply = true,
            "--off" => {
                off = true;
                apply = true;
            }
            "--mock" => use_mock = true,
            "--color" => {
                i += 1;
                let val = args.get(i).ok_or("--color requires a #RRGGBB value")?;
                let parsed = Rgb::from_hex(val)
                    .ok_or_else(|| format!("invalid hex color '{val}' (expected #RRGGBB)"))?;
                color = Some(parsed);
                apply = true;
            }
            "--brightness" => {
                i += 1;
                let val = args.get(i).ok_or("--brightness requires 0-100")?;
                let parsed: u8 = val
                    .parse()
                    .map_err(|_| format!("invalid brightness '{val}' (expected 0-100)"))?;
                if parsed > 100 {
                    return Err("brightness must be between 0 and 100".into());
                }
                brightness = Some(parsed);
                apply = true;
            }
            "--mode" => {
                i += 1;
                let val = args.get(i).ok_or(
                    "--mode requires static|breathing|wave|sweep|music_sync|cycle|comet|off",
                )?;
                let parsed = HardwareMode::parse(val)
                    .ok_or_else(|| format!("unsupported mode '{val}'"))?;
                mode = Some(parsed);
                apply = true;
            }
            "--speed" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or("--speed requires 25-250 (100 = default)")?;
                let parsed: u16 = val
                    .parse()
                    .map_err(|_| format!("invalid speed '{val}' (expected 25-250)"))?;
                if parsed < MIN_MODE_SPEED || parsed > MAX_MODE_SPEED {
                    return Err("speed must be between 25 and 250".into());
                }
                speed = Some(parsed);
                apply = true;
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
        i += 1;
    }

    if install {
        return Ok(CliCommand::Install);
    }
    if uninstall {
        return Ok(CliCommand::Uninstall);
    }
    if dump_hid {
        return Ok(CliCommand::DumpHid);
    }
    if detect {
        return Ok(CliCommand::Detect);
    }
    if apply {
        let save_config =
            color.is_some() || brightness.is_some() || mode.is_some() || speed.is_some() || off;
        return Ok(CliCommand::Apply {
            color,
            brightness,
            mode,
            speed,
            off,
            use_mock,
            save_config,
        });
    }

    Ok(CliCommand::Gui {
        use_mock,
        start_minimized,
    })
}

pub fn print_help() {
    println!(
        "\
Minimal RGB — Lightweight Native Windows Motherboard & GPU RGB Controller

USAGE:
  minimal-rgb.exe [OPTIONS]

OPTIONS:
  (no args)              Launch the native Win32 GUI
  --minimized, --tray    Launch hidden in the system tray and apply saved lighting
  --detect, --list       Read-only detection of motherboard, HID & GPU RGB controllers
  --dump-hid             Read-only dump of all attached Windows HID interfaces
  --apply                Headless: apply saved config.toml to hardware and exit
  --color <#RRGGBB>      Headless: set color (saves config) and exit
  --brightness <0-100>   Headless: set brightness percentage (saves config) and exit
  --mode <mode>          Headless: static | breathing | wave | sweep | music_sync | cycle | comet | off
  --speed <25-250>       Headless: animation speed percent (100 = default; ignored for Music Sync)
  --off                  Headless: turn lighting off and exit
  --install              Install as a per-user Windows app (Start Menu & Installed Apps)
  --uninstall            Remove Windows app registration and Start Menu shortcut
  --mock                 Use virtual mock motherboard (safe for UI/CLI testing)
  --licenses             Print the licence of the bundled Russo One font
  -h, --help             Print this help message"
    );
}

pub fn print_licenses() {
    println!(
        "Minimal RGB draws its text in Russo One, which is built into this executable.\n\n\
         Russo One\n{RUSSO_ONE_LICENSE}"
    );
}

pub fn execute(cmd: CliCommand) -> i32 {
    match cmd {
        CliCommand::Help => {
            print_help();
            0
        }
        CliCommand::Licenses => {
            print_licenses();
            0
        }
        CliCommand::Detect => run_detect(),
        CliCommand::DumpHid => run_dump_hid(),
        CliCommand::Install => run_install(),
        CliCommand::Uninstall => run_uninstall(),
        CliCommand::Apply {
            color,
            brightness,
            mode,
            speed,
            off,
            use_mock,
            save_config,
        } => run_apply(color, brightness, mode, speed, off, use_mock, save_config),
        CliCommand::Gui { .. } => 0,
    }
}

fn run_install() -> i32 {
    let Ok(exe) = std::env::current_exe() else {
        eprintln!("Install failed: could not resolve current executable path.");
        return 1;
    };
    match install_windows_app(&exe) {
        Ok(res) => {
            println!("Installed Minimal RGB as a Windows app:");
            println!("  Executable: {}", res.exe_path.display());
            println!("  Start Menu: {}", res.shortcut_path.display());
            0
        }
        Err(e) => {
            eprintln!("Install failed: {e}");
            1
        }
    }
}

fn run_uninstall() -> i32 {
    match uninstall_windows_app() {
        Ok(()) => {
            println!("Removed Minimal RGB Start Menu shortcut and Windows app registration.");
            0
        }
        Err(e) => {
            eprintln!("Uninstall failed: {e}");
            1
        }
    }
}

fn run_detect() -> i32 {
    let board = read_motherboard_info();
    println!("Motherboard: {}", board.display_label());
    if !board.bios_version.is_empty() {
        println!("BIOS:        {}", board.bios_version);
    }

    let controllers = detect_controllers();
    if controllers.is_empty() {
        println!("\nDetected Motherboard RGB Controllers: none");
        println!("Hint: Run --dump-hid to inspect attached USB HID devices.");
    } else {
        println!(
            "\nDetected Motherboard RGB Controllers ({}):",
            controllers.len()
        );
        for (idx, c) in controllers.iter().enumerate() {
            println!(
                "  [{}] {}  (VID=0x{:04X} PID=0x{:04X} UP=0x{:04X} U=0x{:04X} Feat={} Out={} In={})",
                idx + 1,
                c.info.name,
                c.info.vid,
                c.info.pid,
                c.usage_page,
                c.usage,
                c.feature_report_len,
                c.output_report_len,
                c.input_report_len
            );
            if !c.manufacturer_string.is_empty() || !c.product_string.is_empty() {
                println!(
                    "      USB: '{}' / '{}'",
                    c.manufacturer_string, c.product_string
                );
            }
            let hdrs: Vec<String> = c
                .info
                .headers
                .iter()
                .map(|h| format!("{} [{}]", h.name, h.kind.label()))
                .collect();
            println!("      Headers ({}): {}", hdrs.len(), hdrs.join(", "));
            let modes: Vec<&str> = c
                .info
                .supported_modes
                .iter()
                .map(|m| m.display_name())
                .collect();
            println!(
                "      Modes: {} | Flash persist: {}",
                modes.join(", "),
                if c.info.supports_flash_save {
                    "yes"
                } else {
                    "no"
                }
            );
        }
    }

    let gpus = detect_gpu_rgb();
    if gpus.is_empty() {
        println!("\nDetected GPU RGB Controllers: none");
    } else {
        println!("\nDetected GPU RGB Controllers ({}):", gpus.len());
        for (idx, g) in gpus.iter().enumerate() {
            println!(
                "  [{}] {}  ({} line={} addr=0x{:02X} zones={})",
                idx + 1,
                g.name,
                g.backend,
                g.i2c_line,
                g.i2c_addr,
                g.zone_count
            );
        }
    }

    let conflicts = detect_conflicts();
    if let Some(summary) = conflicts.summary_line() {
        println!("\nActive Conflicts: {summary}");
    } else {
        println!("\nActive Conflicts: none");
    }

    0
}

fn run_dump_hid() -> i32 {
    let board = read_motherboard_info();
    println!("Motherboard: {}", board.display_label());
    let devices = enumerate_hid_devices();
    println!("Enumerated HID Interfaces ({}):", devices.len());
    for d in devices {
        println!(
            "  VID=0x{:04X} PID=0x{:04X} Rev=0x{:04X} UP=0x{:04X} U=0x{:04X} In={:<3} Out={:<3} Feat={:<3} RW={:<5} Mfg='{}' Prod='{}'",
            d.vid,
            d.pid,
            d.version_number,
            d.usage_page,
            d.usage,
            d.input_report_len,
            d.output_report_len,
            d.feature_report_len,
            d.can_open_rw,
            d.manufacturer,
            d.product
        );
    }
    0
}

fn notify_running_gui_reload() {
    let class_w: Vec<u16> = WINDOW_CLASS.encode_utf16().chain(core::iter::once(0)).collect();
    unsafe {
        let hwnd = FindWindowW(class_w.as_ptr(), null());
        if !hwnd.is_null() {
            let mut result: usize = 0;
            // Synchronously let the running tray/GUI instance reload config.toml and stop any
            // active Music Sync / animation thread before CLI writes the final off/static state.
            let _ = SendMessageTimeoutW(
                hwnd,
                WM_RELOAD_CONFIG,
                1,
                0,
                SMTO_ABORTIFHUNG,
                1500,
                &mut result,
            );
        }
    }
}

fn run_apply(
    color: Option<Rgb>,
    brightness: Option<u8>,
    mode: Option<HardwareMode>,
    speed: Option<u16>,
    off: bool,
    use_mock: bool,
    save_config: bool,
) -> i32 {
    let _guard = InstanceGuard::acquire("Local\\MinimalRgbApplyMutex");

    let cfg_path = AppConfig::default_path();
    let mut cfg = AppConfig::load_or_default(&cfg_path);

    if let Some(m) = mode {
        cfg.mode = m;
        if m == HardwareMode::Off {
            cfg.power_on = false;
        }
    }
    if let Some(c) = color {
        cfg.set_active_slot_color(0, c);
        cfg.power_on = true;
    }
    if let Some(b) = brightness {
        cfg.brightness = b;
    }
    if let Some(s) = speed {
        cfg.set_mode_speed(cfg.mode, s);
    }
    if off {
        cfg.power_on = false;
    }

    let request = cfg.to_apply_request(true);

    if use_mock {
        let mut mock = MockController::new();
        if let Err(e) = mock.apply(&request) {
            eprintln!("Mock apply failed: {e}");
            return 1;
        }
        println!(
            "Applied to {}: power={} color={} brightness={}% mode={}",
            mock.info().name,
            request.power_on,
            request.color.to_hex(),
            request.brightness,
            request.mode.display_name()
        );
        return 0;
    }

    if save_config {
        if let Err(e) = cfg.save(&cfg_path) {
            eprintln!("Warning: failed to save config: {e}");
        } else {
            notify_running_gui_reload();
        }
    }

    let controllers = detect_controllers();
    let mut applied_any = false;
    let mut had_error = false;

    if let Some(target) = controllers.first() {
        if let Err(e) = apply_to_detected(target, &request) {
            eprintln!("Failed to apply to {}: {e}", target.info.name);
            had_error = true;
        } else {
            applied_any = true;
            println!(
                "Applied to {}: power={} color={} brightness={}% mode={}",
                target.info.name,
                request.power_on,
                request.color.to_hex(),
                request.brightness,
                request.mode.display_name()
            );
        }
    } else if !cfg.sync_gpu {
        eprintln!("No supported motherboard RGB HID controller detected.");
        return 1;
    }

    if cfg.sync_gpu {
        let gpus = detect_gpu_rgb();
        if gpus.is_empty() && !applied_any {
            eprintln!("No supported motherboard or GPU RGB controller detected.");
            return 1;
        }
        for gpu in gpus {
            match apply_to_gpu(&gpu, &request) {
                Ok(()) => {
                    applied_any = true;
                    println!("Synced GPU: {}", gpu.short_label());
                }
                Err(e) => {
                    had_error = true;
                    eprintln!("Warning: GPU sync failed for {}: {e}", gpu.name);
                }
            }
        }
    }

    if !applied_any || had_error {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_flags() {
        let args = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            parse_args(&args(&[])).unwrap(),
            CliCommand::Gui {
                use_mock: false,
                start_minimized: false
            }
        );
        assert_eq!(
            parse_args(&args(&["--minimized"])).unwrap(),
            CliCommand::Gui {
                use_mock: false,
                start_minimized: true
            }
        );
        assert_eq!(parse_args(&args(&["--detect"])).unwrap(), CliCommand::Detect);
        assert_eq!(parse_args(&args(&["--list"])).unwrap(), CliCommand::Detect);
        assert_eq!(
            parse_args(&args(&["--dump-hid"])).unwrap(),
            CliCommand::DumpHid
        );
        assert_eq!(
            parse_args(&args(&["--install"])).unwrap(),
            CliCommand::Install
        );
        assert_eq!(
            parse_args(&args(&["--uninstall"])).unwrap(),
            CliCommand::Uninstall
        );
        assert_eq!(
            parse_args(&args(&["--color", "#FF6B00", "--brightness", "80", "--mode", "wave"]))
                .unwrap(),
            CliCommand::Apply {
                color: Some(Rgb::new(255, 107, 0)),
                brightness: Some(80),
                mode: Some(HardwareMode::Wave),
                speed: None,
                off: false,
                use_mock: false,
                save_config: true,
            }
        );
        assert!(parse_args(&args(&["--brightness", "105"])).is_err());
        assert!(parse_args(&args(&["--color", "nothex"])).is_err());
        assert_eq!(
            parse_args(&args(&["--off", "--mock"])).unwrap(),
            CliCommand::Apply {
                color: None,
                brightness: None,
                mode: None,
                speed: None,
                off: true,
                use_mock: true,
                save_config: true,
            }
        );
        assert_eq!(
            parse_args(&args(&["--apply"])).unwrap(),
            CliCommand::Apply {
                color: None,
                brightness: None,
                mode: None,
                speed: None,
                off: false,
                use_mock: false,
                save_config: false,
            }
        );
        assert_eq!(parse_args(&args(&["--help"])).unwrap(), CliCommand::Help);
        assert_eq!(
            parse_args(&args(&["--licenses"])).unwrap(),
            CliCommand::Licenses
        );
        assert!(parse_args(&args(&["--unknown"])).is_err());
        assert!(parse_args(&args(&["--mode", "flash"])).is_err());
        assert!(parse_args(&args(&["--mode", "double_flash"])).is_err());
        assert!(matches!(
            parse_args(&args(&["--mode", "cycle"])).unwrap(),
            CliCommand::Apply {
                mode: Some(HardwareMode::Cycle),
                ..
            }
        ));
        assert!(matches!(
            parse_args(&args(&["--mode", "spectrum"])).unwrap(),
            CliCommand::Apply {
                mode: Some(HardwareMode::Cycle),
                ..
            }
        ));
        assert!(matches!(
            parse_args(&args(&["--mode", "comet"])).unwrap(),
            CliCommand::Apply {
                mode: Some(HardwareMode::Comet),
                ..
            }
        ));
        // Legacy alias still means Wave — not Cycle (removed Rainbow / spectrum).
        assert!(matches!(
            parse_args(&args(&["--mode", "rainbow"])).unwrap(),
            CliCommand::Apply {
                mode: Some(HardwareMode::Wave),
                ..
            }
        ));
    }
}
