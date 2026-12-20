//! Builds Samples from a [`StatsSource`].

use std::time::{Duration, Instant};

use super::{Readings, StatsSource};
use crate::stats::{NetworkRate, Sample, cpu, network, volume};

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

    /// The wrapped source, so tests can inspect and script it.
    #[cfg(test)]
    pub(crate) fn source(&self) -> &S {
        &self.source
    }

    #[cfg(test)]
    pub(crate) fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    /// Opening sample: two CPU measurements about `gap` apart. `pause` waits and `now` is the clock.
    /// The time the first read took counts towards the gap, so opening is not slower than `gap`
    /// plus one read.
    pub fn open_with<P, C>(&mut self, gap: Duration, pause: P, mut now: C) -> Sample
    where
        P: FnOnce(Duration),
        C: FnMut() -> Instant,
    {
        self.source.refresh();
        let started_at = now();
        let first = self.source.read_stats();
        let first_read_at = now();
        self.previous_network = network_counters(&first, first_read_at);
        pause(gap.saturating_sub(first_read_at.saturating_duration_since(started_at)));
        self.source.refresh();
        let readings = self.source.read_stats();
        self.build_sample(readings, now())
    }

    /// Later sample: one CPU measurement, network rate against the previous sample.
    pub fn refresh_with<C>(&mut self, mut now: C) -> Sample
    where
        C: FnMut() -> Instant,
    {
        self.source.refresh();
        let readings = self.source.read_stats();
        self.build_sample(readings, now())
    }

    fn build_sample(&mut self, readings: Readings, at: Instant) -> Sample {
        let current = network_counters(&readings, at);
        let network = network_rate(self.previous_network, current);
        self.previous_network = current;
        Sample {
            max_core_percent: cpu::max_core_percent(&readings.cpu_usages),
            core_equivalents: cpu::core_equivalents(&readings.cpu_usages),
            memory: readings.memory,
            volumes: volume::select_volumes(readings.volumes),
            network,
            power_in_watts: readings.power_in_watts,
            power_draw_watts: readings.power_draw_watts,
        }
    }
}

fn network_counters(readings: &Readings, at: Instant) -> Option<(u64, u64, Instant)> {
    let (down, up) = readings.network_bytes?;
    Some((down, up, at))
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
    use crate::source::fake::FakeSource;
    use crate::stats::Volume;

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
        let opening_reads = sampler.source.refreshes;
        sampler.refresh_with(stepping_clock(gap));
        // Assert
        assert_eq!(opening_reads, 2);
        assert_eq!(sampler.source.refreshes, 3);
        assert_eq!(opening.max_core_percent, Some(100.0));
    }

    #[test]
    fn opening_sample_waits_for_the_gap_minus_the_first_read() {
        let gap = Duration::from_millis(200);
        let cases = [
            ("instant read", Duration::ZERO, gap),
            (
                "50 ms read",
                Duration::from_millis(50),
                Duration::from_millis(150),
            ),
            (
                "read slower than the gap",
                Duration::from_millis(300),
                Duration::ZERO,
            ),
        ];
        for (name, read_time, expected) in cases {
            // Arrange
            let mut sampler = Sampler::new(FakeSource::default());
            let mut waited = None;
            // Act
            sampler.open_with(
                gap,
                |duration| waited = Some(duration),
                stepping_clock(read_time),
            );
            // Assert
            assert_eq!(waited, Some(expected), "{name}");
        }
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
        // Arrange
        let source = FakeSource {
            volumes: vec![Volume {
                name: "Empty".into(),
                mount_point: "/Volumes/Empty".into(),
                used_bytes: 0,
                total_bytes: 0,
            }],
            ..FakeSource::default()
        };
        let mut sampler = Sampler::new(source);
        // Act
        let sample = sampler.refresh_with(Instant::now);
        // Assert
        assert!(sample.volumes.is_empty());
    }
}
