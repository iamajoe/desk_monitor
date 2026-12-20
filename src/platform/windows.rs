//! Windows is not supported yet, see docs/adr/0002-macos-first-portable-core.md.

use std::process::ExitCode;

use crate::stats::Target;

pub fn run_menu_bar() -> ExitCode {
    todo!("windows not supported yet, see ADR 0002")
}

pub fn read_power_in_watts() -> Option<f32> {
    todo!("windows not supported yet, see ADR 0002")
}

pub fn read_power_draw_watts() -> Option<f32> {
    todo!("windows not supported yet, see ADR 0002")
}

pub fn open_target(target: &Target) {
    let _ = target;
    todo!("windows not supported yet, see ADR 0002")
}
