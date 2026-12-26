#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod clicker;
mod log;
mod settings;

#[cfg(all(unix, not(target_os = "macos")))]
#[path = "linux/mod.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

fn main() {
    std::panic::set_hook(Box::new(|p| {
        log::error(format!("Panic: {p}"));
        eprintln!("{p}");
    }));
    match std::env::args().nth(1).as_deref() {
        Some("--version") => println!("AutoClicker {}", env!("CARGO_PKG_VERSION")),
        Some("--help") => println!("AutoClicker {}\nOpens a window. Options: --version, --help", env!("CARGO_PKG_VERSION")),
        _ => {
            if let Err(e) = platform::run() {
                log::error(&e);
                platform::show_error(&e);
                std::process::exit(1);
            }
        }
    }
}
