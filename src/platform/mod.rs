//! Per-platform code, selected at compile time. Every platform module is dumb: it reads the OS,
//! draws what it is told and opens what it is told. It exposes the same three items:
//!
//! - `Source`: implements [`StatsSource`](crate::source::StatsSource); `Source::new()` returns
//!   `Result<Source, String>`. It fills the common [`Readings`](crate::source::Readings), absorbing
//!   every OS specific format or quirk.
//! - `run_menu_bar(monitor)`: shows the menu bar item and runs the event loop, forwarding events to
//!   the [`Monitor`](crate::monitor::Monitor) and performing the commands it returns.
//! - `open_target(&Target)`: opens the app or settings screen the target stands for.
//!
//! No state or logic belongs here (ADR 0005).

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{Source, open_target, run_menu_bar};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{Source, open_target, run_menu_bar};

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::{Source, open_target, run_menu_bar};

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
compile_error!("desk_monitor supports macOS, Linux and Windows only (see ADR 0002)");
