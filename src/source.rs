//! OS reads behind a trait, and the sampler that turns them into a [`Sample`].

use std::time::{Duration, Instant};

use sysinfo::{Disks, Networks, System};

use crate::platform;
use crate::stats::{NetworkRate, Sample, Volume, cpu, network, volume};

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
        let Ok(disks) = Disks::new_with_refreshed_list() else {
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

/// Builds Samples from a source, remembering the last network counters between reads.
#[derive(Debug)]
pub struct Sampler<S: StatsSource> {
    source: S,
    previous_network: Option<(u64, u64, Instant)>,
}

impl<S: StatsSource> Sampler<S> {
    pub fn new(source: S) -> Self {
        Self {
            source,
            previous_network: None,
        }
    }

    /// Opening sample: two CPU readings `gap` apart. `pause` waits for the gap and `now` is the clock.
    pub fn open_with<P, C>(&mut self, gap: Duration, pause: P, mut now: C) -> Sample
    where
        P: FnOnce(Duration),
        C: FnMut() -> Instant,
    {
        self.source.refresh_cpu();
        self.previous_network = self.read_network(now());
        pause(gap);
        self.source.refresh_cpu();
        self.build_sample(now())
    }

    /// Later sample: one CPU reading, network rate against the previous sample.
    pub fn refresh_with<C>(&mut self, mut now: C) -> Sample
    where
        C: FnMut() -> Instant,
    {
        self.source.refresh_cpu();
        self.build_sample(now())
    }

    fn read_network(&self, at: Instant) -> Option<(u64, u64, Instant)> {
        let (down, up) = self.source.network_bytes()?;
        Some((down, up, at))
    }

    fn build_sample(&mut self, at: Instant) -> Sample {
        let usages = self.source.cpu_usages();
        let current = self.read_network(at);
        let network = network_rate(self.previous_network, current);
        self.previous_network = current;
        Sample {
            max_core_percent: cpu::max_core_percent(&usages),
            core_equivalents: cpu::core_equivalents(&usages),
            memory: self.source.memory(),
            volumes: volume::select_volumes(self.source.volumes()),
            network,
            power_in_watts: self.source.power_in_watts(),
            power_draw_watts: self.source.power_draw_watts(),
        }
    }
}

fn network_rate(
    previous: Option<(u64, u64, Instant)>,
    current: Option<(u64, u64, Instant)>,
) -> Option<NetworkRate> {
    let (previous_down, previous_up, previous_at) = previous?;
    let (current_down, current_up, current_at) = current?;
    let elapsed = current_at.saturating_duration_since(previous_at);
    Some(NetworkRate {
        down_bytes_per_second: network::rate(previous_down, current_down, elapsed)?,
        up_bytes_per_second: network::rate(previous_up, current_up, elapsed)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct FakeSource {
        cpu_refreshes: usize,
        cpu: Vec<f32>,
        network: Vec<(u64, u64)>,
        network_reads: std::cell::Cell<usize>,
        volumes: Vec<Volume>,
    }

    impl StatsSource for FakeSource {
        fn refresh_cpu(&mut self) {
            self.cpu_refreshes += 1;
        }
        fn cpu_usages(&self) -> Vec<f32> {
            self.cpu.clone()
        }
        fn memory(&self) -> Option<(u64, u64)> {
            None
        }
        fn volumes(&self) -> Vec<Volume> {
            self.volumes.clone()
        }
        fn network_bytes(&self) -> Option<(u64, u64)> {
            let index = self.network_reads.get();
            self.network_reads.set(index + 1);
            self.network.get(index).copied()
        }
        fn power_in_watts(&self) -> Option<f32> {
            None
        }
        fn power_draw_watts(&self) -> Option<f32> {
            None
        }
    }

    /// Clock that advances `step` on every call.
    fn stepping_clock(step: Duration) -> impl FnMut() -> Instant {
        let mut current = Instant::now();
        move || {
            let reading = current;
            current += step;
            reading
        }
    }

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
    fn opening_sample_reads_cpu_twice_and_later_samples_once() {
        // Arrange
        let source = FakeSource {
            cpu: vec![50.0, 100.0],
            ..FakeSource::default()
        };
        let mut sampler = Sampler::new(source);
        let gap = Duration::from_millis(200);
        // Act
        let opening = sampler.open_with(gap, |_| {}, stepping_clock(gap));
        let opening_reads = sampler.source.cpu_refreshes;
        sampler.refresh_with(stepping_clock(gap));
        // Assert
        assert_eq!(opening_reads, 2);
        assert_eq!(sampler.source.cpu_refreshes, 3);
        assert_eq!(opening.max_core_percent, Some(100.0));
    }

    #[test]
    fn opening_sample_waits_for_the_gap() {
        let mut sampler = Sampler::new(FakeSource::default());
        let gap = Duration::from_millis(200);
        let mut waited = None;
        sampler.open_with(gap, |duration| waited = Some(duration), stepping_clock(gap));
        assert_eq!(waited, Some(gap));
    }

    #[test]
    fn opening_network_rate_uses_both_opening_readings() {
        // Arrange: 1 s between readings, 1 MB down, 85 kB up.
        let source = FakeSource {
            network: vec![(0, 0), (1_000_000, 85_000)],
            ..FakeSource::default()
        };
        let mut sampler = Sampler::new(source);
        // Act
        let sample = sampler.open_with(
            Duration::from_secs(1),
            |_| {},
            stepping_clock(Duration::from_secs(1)),
        );
        // Assert
        let network = sample.network.expect("network rate");
        assert_eq!(network.down_bytes_per_second, 1_000_000);
        assert_eq!(network.up_bytes_per_second, 85_000);
    }

    #[test]
    fn first_refresh_after_opening_uses_opening_counters() {
        // Arrange
        let source = FakeSource {
            network: vec![(0, 0), (1_000, 1_000), (6_000, 11_000)],
            ..FakeSource::default()
        };
        let mut sampler = Sampler::new(source);
        let step = Duration::from_secs(5);
        let mut clock = stepping_clock(step);
        sampler.open_with(Duration::from_secs(5), |_| {}, &mut clock);
        // Act
        let sample = sampler.refresh_with(&mut clock);
        // Assert: (6000 - 1000) bytes down and (11000 - 1000) up over 5 s.
        let network = sample.network.expect("network rate");
        assert_eq!(network.down_bytes_per_second, 1_000);
        assert_eq!(network.up_bytes_per_second, 2_000);
    }

    #[test]
    fn sample_from_source_with_nothing_available_does_not_panic() {
        // Arrange
        let mut sampler = Sampler::new(FakeSource::default());
        // Act
        let opening = sampler.open_with(Duration::ZERO, |_| {}, Instant::now);
        let refreshed = sampler.refresh_with(Instant::now);
        // Assert
        assert_eq!(opening, Sample::default());
        assert_eq!(refreshed, Sample::default());
    }

    #[test]
    fn sample_filters_volumes() {
        let source = FakeSource {
            volumes: vec![Volume {
                name: "Data".into(),
                mount_point: "/System/Volumes/Data".into(),
                used_bytes: 1,
                total_bytes: 2,
            }],
            ..FakeSource::default()
        };
        let mut sampler = Sampler::new(source);
        let sample = sampler.refresh_with(Instant::now);
        assert!(sample.volumes.is_empty());
    }
}
