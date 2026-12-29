mod config;
mod icons;
mod ui;

use crate::config::{
    bind_quickset_button2, quickset_user_config, unbind_quickset_button2, APP_VERSION,
};
use std::env;
use std::process::ExitCode;

fn print_help() {
    println!(
        "dell5323-maxxaudio-app {APP_VERSION}
Minimal native GTK 3 profile switcher for Dell 5323 Waves MaxxAudio 4 DSP.

Usage:
  dell5323-maxxaudio-app [OPTIONS]

Options:
  -t, --toggle           Toggle the popup window open/closed (ideal for QuickSet Button 2)
      --bind-quickset    Bind WhatsQuickSet Button 2 (KEY_PROG2) to toggle this app
      --unbind-quickset  Restore WhatsQuickSet Button 2 (KEY_PROG2) back to cycle-maxxaudio
  -V, --version          Print version information
  -h, --help             Print this help message"
    );
}

fn main() -> ExitCode {
    let mut toggle_mode = false;
    let mut do_bind = false;
    let mut do_unbind = false;

    for arg in env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("dell5323-maxxaudio-app {APP_VERSION}");
                return ExitCode::SUCCESS;
            }
            "-t" | "--toggle" => toggle_mode = true,
            "--bind-quickset" => do_bind = true,
            "--unbind-quickset" => do_unbind = true,
            _ => {}
        }
    }

    if do_bind {
        match bind_quickset_button2(None) {
            Ok((path, target)) => {
                println!(
                    "Bound Dell QuickSet Button 2 (KEY_PROG2) -> {} ({})",
                    target,
                    path.display()
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("ERROR: Failed to bind QuickSet Button 2: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    if do_unbind {
        match unbind_quickset_button2() {
            Ok(true) => {
                println!(
                    "Restored Dell QuickSet Button 2 (KEY_PROG2) -> cycle-maxxaudio ({})",
                    quickset_user_config().display()
                );
                return ExitCode::SUCCESS;
            }
            Ok(false) => return ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("ERROR: Failed to unbind QuickSet Button 2: {e}");
                return ExitCode::FAILURE;
            }
        }
    }

    let rc = ui::run_gui(toggle_mode);
    ExitCode::from(u8::try_from(rc.clamp(0, 255)).unwrap_or(1))
}
