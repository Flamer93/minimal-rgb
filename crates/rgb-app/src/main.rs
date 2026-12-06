#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod ui;

use cli::{parse_args, CliCommand};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Console::{
    AttachConsole, FreeConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE,
};

/// Attach to the parent process's console when one exists (so `minimal-rgb --detect`
/// typed in an existing terminal still prints). Never allocates a new console —
/// that would flash a black terminal window on double-click / Startup / tray launch.
fn attach_parent_console_if_needed() {
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

/// GUI / tray launches must not keep any console inherited from a `cmd.exe` / script
/// parent. Detach immediately so a black terminal never appears beside the UI.
fn detach_console_for_gui() {
    unsafe {
        let _ = FreeConsole();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(CliCommand::Gui {
            use_mock,
            start_minimized,
        }) => {
            detach_console_for_gui();
            if let Err(e) = ui::run_gui(use_mock, start_minimized) {
                attach_parent_console_if_needed();
                eprintln!("minimal-rgb UI error: {e}");
                std::process::exit(1);
            }
        }
        Ok(cmd) => {
            attach_parent_console_if_needed();
            let code = cli::execute(cmd);
            std::process::exit(code);
        }
        Err(err) => {
            attach_parent_console_if_needed();
            eprintln!("Error: {err}\n");
            cli::print_help();
            std::process::exit(2);
        }
    }
}
