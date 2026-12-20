//! macOS: the menu bar shell, readings and opening of targets. It only performs; what to show and
//! when lives in the portable [`Monitor`](crate::monitor::Monitor).
//! All Objective-C ownership (`Retained`) and all `unsafe` code stays in this module.

mod menu;
mod open;
mod os;
mod power;
mod smc;
mod source;

pub use menu::run_menu_bar;
pub use open::open_target;
pub use source::MacosSource as Source;
