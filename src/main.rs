#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod panel;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod shell;

#[cfg(windows)]
fn main() {
    if let Err(message) = desktop::run() {
        desktop::error(&message)
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!(
        "AIgotchi requires Windows. Use cargo test to run simulation tests on this platform."
    );
    std::process::exit(1)
}
