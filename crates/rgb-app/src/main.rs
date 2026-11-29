#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod ui;

use cli::{parse_args, CliCommand};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Console::{
    AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE,
};

fn attach_parent_console_if_needed() {
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(CliCommand::Gui {
            use_mock,
            start_minimized,
        }) => {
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
