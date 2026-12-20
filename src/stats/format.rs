//! Pure formatting of a [`Sample`] into menu rows.

use super::{Group, Sample, Stat, Target};

/// Shown for any reading that is unavailable. Never `0`.
pub const MISSING: &str = "—";

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
const GB: f64 = 1_000_000_000.0;
/// Smallest value in a unit that rounds to 1000, shown as "1000" at the integer precision of 100+.
const PROMOTION_THRESHOLD: f64 = 999.5;
const RATE_UNITS: [&str; 4] = ["B/s", "kB/s", "MB/s", "GB/s"];

/// Bytes per second auto-scaled in base 10 (`B/s`, `kB/s`, `MB/s`, `GB/s`).
/// Values of 100 or more in a unit drop the decimal.
pub fn format_bytes_per_second(bytes_per_second: u64) -> String {
    let mut unit_index = 0;
    let mut value = bytes_per_second as f64;
    while value >= 1000.0 && unit_index < RATE_UNITS.len() - 1 {
        value /= 1000.0;
        unit_index += 1;
    }
    // 999_500 B/s would print as "1000 kB/s" once rounded; promote it to the next unit instead.
    if unit_index < RATE_UNITS.len() - 1 && value >= PROMOTION_THRESHOLD {
        value /= 1000.0;
        unit_index += 1;
    }
    let unit = RATE_UNITS[unit_index];
    if unit_index == 0 || value >= 100.0 {
        return format!("{value:.0} {unit}");
    }
    format!("{value:.1} {unit}")
}

/// Spoken form of a row: `"<label>: <value>"` with the missing marker spelled out.
pub fn accessibility_label(label: &str, value: &str) -> String {
    let spoken = value.replace(MISSING, "unavailable");
    format!("{label}: {spoken}")
}

/// Formats the sample as rows grouped in menu order: CPU, Memory, Disk (one row per Volume),
/// Network, Power. Power draw is only listed when it is available.
pub fn stats_from_sample(sample: &Sample) -> Vec<Stat> {
    let mut stats = vec![
        stat(
            Group::Cpu,
            Target::ProcessMonitor,
            "Busiest core",
            sample.max_core_percent.map(format_percent),
        ),
        stat(
            Group::Cpu,
            Target::ProcessMonitor,
            "Total load",
            sample.core_equivalents.map(format_total_load),
        ),
        stat(
            Group::Memory,
            Target::ProcessMonitor,
            "Used",
            sample.memory.map(format_memory),
        ),
    ];
    for volume in &sample.volumes {
        let value = format!(
            "{} / {} GB",
            format_gigabytes(volume.used_bytes),
            format_gigabytes(volume.total_bytes)
        );
        let target = Target::Volume {
            mount_point: volume.mount_point.clone(),
        };
        stats.push(stat(Group::Disk, target, &volume.name, Some(value)));
    }
    let rate = sample.network;
    stats.push(stat(
        Group::Network,
        Target::NetworkSettings,
        "Download",
        rate.map(|rate| format_bytes_per_second(rate.down_bytes_per_second)),
    ));
    stats.push(stat(
        Group::Network,
        Target::NetworkSettings,
        "Upload",
        rate.map(|rate| format_bytes_per_second(rate.up_bytes_per_second)),
    ));
    stats.push(stat(
        Group::Power,
        Target::PowerSettings,
        "Power in",
        sample.power_in_watts.map(format_watts),
    ));
    if let Some(watts) = sample.power_draw_watts {
        stats.push(stat(
            Group::Power,
            Target::PowerSettings,
            "Power draw",
            Some(format_watts(watts)),
        ));
    }
    stats
}

fn stat(group: Group, target: Target, label: &str, value: Option<String>) -> Stat {
    let value = value.unwrap_or_else(|| MISSING.to_string());
    Stat {
        group,
        target,
        label: label.to_string(),
        accessibility_label: accessibility_label(label, &value),
        value,
    }
}

fn format_percent(percent: f32) -> String {
    // `round` rounds half away from zero; `{:.0}` alone rounds half to even.
    format!("{:.0}%", percent.round())
}

fn format_total_load(load: (f32, usize)) -> String {
    let (core_equivalents, cores) = load;
    format!("{core_equivalents:.1} of {cores} cores")
}

fn format_memory(memory: (u64, u64)) -> String {
    let (used, total) = memory;
    format!("{:.1} / {:.1} GiB", used as f64 / GIB, total as f64 / GIB)
}

fn format_gigabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / GB)
}

fn format_watts(watts: f32) -> String {
    format!("{:.0} W", watts.round())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::{NetworkRate, Volume};

    #[test]
    fn format_bytes_per_second_scales_units() {
        let cases = [
            ("zero", 0, "0 B/s"),
            ("below one kilobyte", 999, "999 B/s"),
            ("one kilobyte", 1_000, "1.0 kB/s"),
            ("below hundred kilobytes", 99_900, "99.9 kB/s"),
            ("hundred kilobytes", 100_000, "100 kB/s"),
            ("one megabyte", 1_000_000, "1.0 MB/s"),
            ("megabyte decimal", 1_234_567, "1.2 MB/s"),
            ("eighty five kilobytes", 85_000, "85.0 kB/s"),
            ("one gigabyte", 1_000_000_000, "1.0 GB/s"),
            ("rounds up into next unit", 999_960, "1.0 MB/s"),
            ("integer rounding promotes unit", 999_500, "1.0 MB/s"),
            ("just below promotion", 999_499, "999 kB/s"),
        ];
        for (name, input, expected) in cases {
            // Act
            let actual = format_bytes_per_second(input);
            // Assert
            assert_eq!(actual, expected, "{name}");
        }
    }

    fn full_sample() -> Sample {
        Sample {
            max_core_percent: Some(37.4),
            core_equivalents: Some((4.3, 10)),
            memory: Some((13_314_398_618, 34_359_738_368)),
            volumes: vec![
                Volume {
                    name: "Macintosh HD".into(),
                    mount_point: "/".into(),
                    used_bytes: 245_100_000_000,
                    total_bytes: 494_400_000_000,
                },
                Volume {
                    name: "Backup".into(),
                    mount_point: "/Volumes/Backup".into(),
                    used_bytes: 1_000_000_000,
                    total_bytes: 2_000_000_000,
                },
            ],
            network: Some(NetworkRate {
                down_bytes_per_second: 1_200_000,
                up_bytes_per_second: 85_000,
            }),
            power_in_watts: Some(60.6),
            power_draw_watts: Some(12.4),
        }
    }

    fn rows(stats: &[Stat]) -> Vec<(Group, String, String)> {
        stats
            .iter()
            .map(|stat| (stat.group, stat.label.clone(), stat.value.clone()))
            .collect()
    }

    fn expected(rows: &[(Group, &str, &str)]) -> Vec<(Group, String, String)> {
        rows.iter()
            .map(|(group, label, value)| (*group, label.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn stats_from_sample_formats_full_sample_grouped_in_order() {
        // Act
        let stats = stats_from_sample(&full_sample());
        // Assert
        assert_eq!(
            rows(&stats),
            expected(&[
                (Group::Cpu, "Busiest core", "37%"),
                (Group::Cpu, "Total load", "4.3 of 10 cores"),
                (Group::Memory, "Used", "12.4 / 32.0 GiB"),
                (Group::Disk, "Macintosh HD", "245.1 / 494.4 GB"),
                (Group::Disk, "Backup", "1.0 / 2.0 GB"),
                (Group::Network, "Download", "1.2 MB/s"),
                (Group::Network, "Upload", "85.0 kB/s"),
                (Group::Power, "Power in", "61 W"),
                (Group::Power, "Power draw", "12 W"),
            ])
        );
    }

    #[test]
    fn stats_from_sample_points_each_row_at_its_target() {
        // Act
        let stats = stats_from_sample(&full_sample());
        // Assert
        let targets: Vec<(String, Target)> = stats
            .iter()
            .map(|stat| (stat.label.clone(), stat.target.clone()))
            .collect();
        let volume = |mount_point: &str| Target::Volume {
            mount_point: mount_point.to_string(),
        };
        let expected = vec![
            ("Busiest core".to_string(), Target::ProcessMonitor),
            ("Total load".to_string(), Target::ProcessMonitor),
            ("Used".to_string(), Target::ProcessMonitor),
            ("Macintosh HD".to_string(), volume("/")),
            ("Backup".to_string(), volume("/Volumes/Backup")),
            ("Download".to_string(), Target::NetworkSettings),
            ("Upload".to_string(), Target::NetworkSettings),
            ("Power in".to_string(), Target::PowerSettings),
            ("Power draw".to_string(), Target::PowerSettings),
        ];
        assert_eq!(targets, expected);
    }

    #[test]
    fn target_hint_tells_where_the_row_leads() {
        let cases = [
            (Target::ProcessMonitor, "Opens the process monitor"),
            (
                Target::Volume {
                    mount_point: "/Volumes/Backup".into(),
                },
                "Opens the volume /Volumes/Backup",
            ),
            (Target::NetworkSettings, "Opens the network settings"),
            (Target::PowerSettings, "Opens the power settings"),
        ];
        for (target, expected) in cases {
            // Act
            let actual = target.hint();
            // Assert
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn stats_from_sample_with_nothing_available_shows_dashes() {
        // Act
        let stats = stats_from_sample(&Sample::default());
        // Assert
        assert_eq!(
            rows(&stats),
            expected(&[
                (Group::Cpu, "Busiest core", "—"),
                (Group::Cpu, "Total load", "—"),
                (Group::Memory, "Used", "—"),
                (Group::Network, "Download", "—"),
                (Group::Network, "Upload", "—"),
                (Group::Power, "Power in", "—"),
            ])
        );
    }

    #[test]
    fn stats_from_sample_omits_power_draw_only_when_missing() {
        let mut sample = full_sample();
        sample.power_draw_watts = None;
        let stats = stats_from_sample(&sample);
        assert!(stats.iter().all(|stat| stat.label != "Power draw"));
        assert!(stats.iter().any(|stat| stat.label == "Power in"));
    }

    #[test]
    fn stats_from_sample_never_shows_zero_for_missing_reading() {
        let stats = stats_from_sample(&Sample::default());
        assert!(stats.iter().all(|stat| !stat.value.starts_with('0')));
    }

    #[test]
    fn rounding_of_percent_and_watts() {
        let cases = [
            (
                "percent rounds down",
                Some(36.4_f32),
                Some(0.4_f32),
                "36%",
                "0 W",
            ),
            ("percent rounds up", Some(36.5), Some(0.5), "37%", "1 W"),
            ("full", Some(100.0), Some(99.6), "100%", "100 W"),
        ];
        for (name, percent, watts, expected_percent, expected_watts) in cases {
            let sample = Sample {
                max_core_percent: percent,
                power_in_watts: watts,
                ..Sample::default()
            };
            let stats = stats_from_sample(&sample);
            assert_eq!(stats[0].value, expected_percent, "{name}");
            assert_eq!(
                stats.last().map(|stat| stat.value.as_str()),
                Some(expected_watts),
                "{name}"
            );
        }
    }

    #[test]
    fn accessibility_label_spells_out_the_missing_marker() {
        let cases = [
            ("missing", "Power in", "—", "Power in: unavailable"),
            ("rate", "Download", "1.2 MB/s", "Download: 1.2 MB/s"),
            ("plain", "Busiest core", "37%", "Busiest core: 37%"),
        ];
        for (name, label, value, expected) in cases {
            assert_eq!(accessibility_label(label, value), expected, "{name}");
        }
    }

    #[test]
    fn stats_carry_accessibility_labels() {
        let stats = stats_from_sample(&Sample::default());
        let power_in = stats.iter().find(|stat| stat.label == "Power in");
        assert_eq!(
            power_in.map(|stat| stat.accessibility_label.as_str()),
            Some("Power in: unavailable")
        );
    }
}
