//! OS reads behind a trait, and the sampler that turns them into a [`Sample`](crate::stats::Sample).

mod sampler;
mod sysinfo_source;

pub use sampler::Sampler;
pub use sysinfo_source::SysinfoSource;

use crate::stats::Volume;

/// Everything the stats core needs from the operating system.
pub trait StatsSource {
    fn refresh_cpu(&mut self);
    fn cpu_usages(&self) -> Vec<f32>;
    /// Used and total bytes.
    fn memory(&self) -> Option<(u64, u64)>;
    fn volumes(&self) -> Vec<Volume>;
    /// Cumulative received and transmitted bytes over all non-loopback interfaces.
    fn network_bytes(&self) -> Option<(u64, u64)>;
    fn power_in_watts(&self) -> Option<f32>;
    fn power_draw_watts(&self) -> Option<f32>;
}
