//! Windows is not supported yet, see docs/adr/0002-macos-first-portable-core.md.

use std::process::ExitCode;

use crate::monitor::Monitor;
use crate::source::{Readings, StatsSource};
use crate::stats::Target;

#[derive(Debug)]
pub struct Source;

impl Source {
    pub fn new() -> Result<Self, String> {
        todo!("windows not supported yet, see ADR 0002")
    }
}

impl StatsSource for Source {
    fn refresh(&mut self) {
        todo!("windows not supported yet, see ADR 0002")
    }

    fn read_stats(&self) -> Readings {
        todo!("windows not supported yet, see ADR 0002")
    }
}

pub fn run_menu_bar(monitor: Monitor<Source>) -> ExitCode {
    let _ = monitor;
    todo!("windows not supported yet, see ADR 0002")
}

pub fn open_target(target: &Target) {
    let _ = target;
    todo!("windows not supported yet, see ADR 0002")
}
