//! macOS shell: an NSStatusItem whose menu is sampled only while it is open (ADR 0004).
//! All Objective-C ownership (`Retained`) and all `unsafe` code stays in this module.

mod menu;
mod power;
mod smc;

pub use menu::run_menu_bar;
pub use power::{read_power_draw_watts, read_power_in_watts};
