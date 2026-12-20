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

/// Where picking a Stat leads. Platform independent: each platform decides which of its apps or
/// settings screens fulfils it (see `platform::open_target`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The system's process and resource monitor.
    ProcessMonitor,
    /// A mounted volume, shown in the file manager.
    Volume {
        mount_point: String,
    },
    PowerSettings,
}

impl Target {
    /// Spoken hint for assistive technology.
    pub fn hint(&self) -> String {
        match self {
            Target::ProcessMonitor => "Opens the process monitor".to_string(),
            Target::Volume { mount_point } => format!("Opens the volume {mount_point}"),
            Target::PowerSettings => "Opens the power settings".to_string(),
        }
    }
}

/// One labelled key/value row in the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    pub group: Group,
    pub target: Target,
    pub label: String,
    pub value: String,
    pub accessibility_label: String,
}

impl Stat {
    /// The row text as shown in the menu.
    pub fn title(&self) -> String {
        format!("{}: {}", self.label, self.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stat_title_joins_label_and_value() {
        let stat = Stat {
            group: Group::Cpu,
            target: Target::ProcessMonitor,
            label: "Busiest core".into(),
            value: "37%".into(),
            accessibility_label: "Busiest core: 37%".into(),
        };
        assert_eq!(stat.title(), "Busiest core: 37%");
    }
}
