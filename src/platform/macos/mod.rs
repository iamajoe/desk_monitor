//! macOS shell and power reads.
//! All Objective-C ownership (`Retained`) and all `unsafe` code stays in this module.

mod menu;
mod open;
mod os;
mod power;
mod smc;

pub use menu::run_menu_bar;
pub use open::open_target;
pub use power::{read_power_draw_watts, read_power_in_watts};
