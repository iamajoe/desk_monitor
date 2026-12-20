//! macOS readings: `sysinfo` for CPU, memory, disks and network, IOKit/SMC for power.
//! <https://docs.rs/sysinfo/0.40.5/sysinfo/>

use sysinfo::{DiskRefreshKind, Disks, Networks, System};

use super::power::{read_power_draw_watts, read_power_in_watts};
use crate::source::{Readings, StatsSource};
use crate::stats::Volume;

/// Reads this Mac. CPU and memory keep a `System`; disks and networks are listed afresh on every
/// read, since a read happens at most every few seconds.
#[derive(Debug)]
pub struct MacosSource {
    system: System,
}

impl MacosSource {
    pub fn new() -> Result<Self, String> {
        let system = System::new().map_err(|error| error.to_string())?;
        Ok(Self { system })
    }

    fn cpu_usages(&self) -> Vec<f32> {
        self.system.cpus().iter().map(sysinfo::Cpu::usage).collect()
    }

    fn memory(&self) -> Option<(u64, u64)> {
        match self.system.total_memory() {
            0 => None,
            total => Some((self.system.used_memory(), total)),
        }
    }
}

impl StatsSource for MacosSource {
    fn refresh(&mut self) {
        // Memory is refreshed with the CPU so one refresh per sample keeps the System reads current.
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
    }

    fn read_stats(&self) -> Readings {
        Readings {
            cpu_usages: self.cpu_usages(),
            memory: self.memory(),
            volumes: read_volumes(),
            network_bytes: read_network_bytes(),
            power_in_watts: read_power_in_watts(),
            power_draw_watts: read_power_draw_watts(),
        }
    }
}

/// Volumes without the APFS system sub-volumes, which duplicate `/`.
fn read_volumes() -> Vec<Volume> {
    // Only sizes are shown; skipping the kind and I/O usage lookups keeps the opening sample fast.
    let Ok(disks) =
        Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage())
    else {
        return Vec::new();
    };
    disks
        .iter()
        .map(|disk| Volume {
            name: disk.name().to_string_lossy().into_owned(),
            mount_point: disk.mount_point().to_string_lossy().into_owned(),
            used_bytes: disk.total_space().saturating_sub(disk.available_space()),
            total_bytes: disk.total_space(),
        })
        .filter(|volume| !is_system_sub_volume(&volume.mount_point))
        .collect()
}

const SYSTEM_VOLUMES_PREFIX: &str = "/System/Volumes/";

fn is_system_sub_volume(mount_point: &str) -> bool {
    mount_point.starts_with(SYSTEM_VOLUMES_PREFIX)
}

/// Cumulative bytes over all interfaces except loopback.
fn read_network_bytes() -> Option<(u64, u64)> {
    let networks = Networks::new_with_refreshed_list().ok()?;
    let totals = networks
        .iter()
        .filter(|(name, _)| !is_loopback(&name.to_string_lossy()))
        .fold((0, 0), |(down, up), (_, data)| {
            (down + data.total_received(), up + data.total_transmitted())
        });
    Some(totals)
}

/// Loopback interface names (`lo`, `lo0`) are excluded from network totals.
fn is_loopback(interface_name: &str) -> bool {
    match interface_name.strip_prefix("lo") {
        Some(suffix) => suffix.chars().all(|character| character.is_ascii_digit()),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_loopback_matches_only_loopback_names() {
        let cases = [
            ("lo", true),
            ("lo0", true),
            ("en0", false),
            ("lowpan0", false),
            ("bridge0", false),
        ];
        for (name, expected) in cases {
            // Act
            let actual = is_loopback(name);
            // Assert
            assert_eq!(actual, expected, "{name}");
        }
    }

    #[test]
    fn is_system_sub_volume_matches_apfs_helpers_only() {
        let cases = [
            ("/System/Volumes/Data", true),
            ("/System/Volumes/VM", true),
            ("/", false),
            ("/Volumes/Backup", false),
        ];
        for (mount_point, expected) in cases {
            assert_eq!(is_system_sub_volume(mount_point), expected, "{mount_point}");
        }
    }

    /// The opening gap is a portable constant; `sysinfo` refuses CPU readings closer than its minimum.
    #[test]
    fn opening_gap_is_not_below_the_sysinfo_minimum() {
        assert!(crate::config::OPENING_CPU_GAP >= sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    }
}
