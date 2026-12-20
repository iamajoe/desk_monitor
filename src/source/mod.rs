//! The seam between the portable core and the platform: raw OS readings and the sampler that
//! turns them into a [`Sample`](crate::stats::Sample).

mod sampler;

#[cfg(test)]
pub(crate) mod fake;

pub use sampler::Sampler;

use crate::stats::Volume;

/// Everything the core reads from the operating system, in one common shape. A platform fills it
/// in however its OS works (formats, filtering of its own oddities, units); the core never needs
/// to know. `None` and empty mean "unavailable".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Readings {
    /// Utilization per core, 0-100, measured since the last [`StatsSource::refresh`].
    pub cpu_usages: Vec<f32>,
    /// Used and total bytes.
    pub memory: Option<(u64, u64)>,
    pub volumes: Vec<Volume>,
    /// Cumulative received and transmitted bytes over the interfaces that carry real traffic.
    pub network_bytes: Option<(u64, u64)>,
    pub power_in_watts: Option<f32>,
    pub power_draw_watts: Option<f32>,
}

/// What a platform provides to read the system. Implemented once per platform.
pub trait StatsSource {
    /// Starts a new CPU measurement window; CPU usage is the load since the previous call.
    fn refresh(&mut self);
    /// Reads everything now.
    fn read_stats(&self) -> Readings;
}
