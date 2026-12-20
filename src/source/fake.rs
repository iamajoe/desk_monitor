//! A scripted [`StatsSource`] for tests.

use std::cell::Cell;

use super::{Readings, StatsSource};
use crate::stats::Volume;

/// Counts refreshes and returns the scripted network counters one read at a time.
#[derive(Debug, Default)]
pub(crate) struct FakeSource {
    pub refreshes: usize,
    pub cpu: Vec<f32>,
    pub network: Vec<(u64, u64)>,
    pub volumes: Vec<Volume>,
    pub reads: Cell<usize>,
}

impl StatsSource for FakeSource {
    fn refresh(&mut self) {
        self.refreshes += 1;
    }

    fn read_stats(&self) -> Readings {
        let index = self.reads.get();
        self.reads.set(index + 1);
        Readings {
            cpu_usages: self.cpu.clone(),
            volumes: self.volumes.clone(),
            network_bytes: self.network.get(index).copied(),
            ..Readings::default()
        }
    }
}
