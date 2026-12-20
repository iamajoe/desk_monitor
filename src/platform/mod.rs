//! Per-platform code, selected at compile time. Every platform module exposes the same
//! functions with the same signatures, so no trait objects are needed (ADR 0005).

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{open_target, read_power_draw_watts, read_power_in_watts, run_menu_bar};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{open_target, read_power_draw_watts, read_power_in_watts, run_menu_bar};

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::{open_target, read_power_draw_watts, read_power_in_watts, run_menu_bar};

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
compile_error!("desk_monitor supports macOS, Linux and Windows only (see ADR 0002)");
