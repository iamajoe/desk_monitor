//! Portable stats core: the data model, pure calculations and formatting.

pub mod cpu;
pub mod format;
pub mod layout;
pub mod network;
pub mod volume;

/// A mounted disk shown as one Stat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    pub name: String,
    pub mount_point: String,
    pub used_bytes: u64,
    pub total_bytes: u64,
}

/// Network throughput summed over all non-loopback interfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkRate {
    pub down_bytes_per_second: u64,
    pub up_bytes_per_second: u64,
}

/// One reading of all Stats at a moment in time. `None` means the reading is unavailable.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sample {
    pub max_core_percent: Option<f32>,
    /// Core-equivalents in use and the total core count.
    pub core_equivalents: Option<(f32, usize)>,
    /// Used and total bytes.
    pub memory: Option<(u64, u64)>,
    pub volumes: Vec<Volume>,
    pub network: Option<NetworkRate>,
    pub power_in_watts: Option<f32>,
    pub power_draw_watts: Option<f32>,
}

/// The menu section a Stat belongs to, in menu order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Cpu,
    Memory,
    Disk,
    Network,
    Power,
}

impl Group {
    /// Header text shown above the group's rows.
    pub fn title(self) -> &'static str {
        match self {
            Group::Cpu => "CPU",
            Group::Memory => "Memory",
            Group::Disk => "Disk",
            Group::Network => "Network",
            Group::Power => "Power",
        }
    }
}

/// One labelled key/value row in the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    pub group: Group,
    pub label: String,
    pub value: String,
    pub accessibility_label: String,
}
