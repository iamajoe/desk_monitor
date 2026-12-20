//! Portable OS reads through `sysinfo`.

use sysinfo::{DiskRefreshKind, Disks, Networks, System};

use super::StatsSource;
use crate::platform;
use crate::stats::Volume;

/// Portable reads through `sysinfo`; power reads are delegated to the platform module.
///
/// Disks and networks are read through fresh handles on every call: a Sample is taken
/// at most every few seconds, so there is no state worth keeping between reads.
/// https://docs.rs/sysinfo/0.40.5/sysinfo/
#[derive(Debug)]
pub struct SysinfoSource {
    system: System,
}

impl SysinfoSource {
    pub fn new() -> Result<Self, sysinfo::Error> {
        Ok(Self {
            system: System::new()?,
        })
    }
}

/// Loopback interface names (`lo`, `lo0`) are excluded from network totals.
fn is_loopback(interface_name: &str) -> bool {
    match interface_name.strip_prefix("lo") {
        Some(suffix) => suffix.chars().all(|character| character.is_ascii_digit()),
        None => false,
    }
}

impl StatsSource for SysinfoSource {
    fn refresh_cpu(&mut self) {
        // Memory is refreshed here too so one refresh per sample keeps all System reads current.
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
    }

    fn cpu_usages(&self) -> Vec<f32> {
        self.system.cpus().iter().map(|cpu| cpu.usage()).collect()
    }

    fn memory(&self) -> Option<(u64, u64)> {
        match self.system.total_memory() {
            0 => None,
            total => Some((self.system.used_memory(), total)),
        }
    }

    fn volumes(&self) -> Vec<Volume> {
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
            .collect()
    }

    fn network_bytes(&self) -> Option<(u64, u64)> {
        let networks = Networks::new_with_refreshed_list().ok()?;
        let totals = networks
            .iter()
            .filter(|(name, _)| !is_loopback(&name.to_string_lossy()))
            .fold((0, 0), |(down, up), (_, data)| {
                (down + data.total_received(), up + data.total_transmitted())
            });
        Some(totals)
    }

    fn power_in_watts(&self) -> Option<f32> {
        platform::read_power_in_watts()
    }

    fn power_draw_watts(&self) -> Option<f32> {
        platform::read_power_draw_watts()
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
}
