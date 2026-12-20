//! Pure CPU calculations over per-core usage percentages.

/// Utilization of the busiest core. `None` when there are no cores.
pub fn max_core_percent(usages: &[f32]) -> Option<f32> {
    usages.iter().copied().map(valid_percent).reduce(f32::max)
}

/// Sum of per-core load expressed in cores, and the core count. `None` when there are no cores.
pub fn core_equivalents(usages: &[f32]) -> Option<(f32, usize)> {
    if usages.is_empty() {
        return None;
    }
    let total_percent: f32 = usages.iter().copied().map(valid_percent).sum();
    Some((total_percent / 100.0, usages.len()))
}

/// OS readings can glitch (NaN, negative, above 100). They must not leak into the menu.
fn valid_percent(percent: f32) -> f32 {
    if percent.is_nan() {
        return 0.0;
    }
    percent.clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Case {
        name: &'static str,
        usages: Vec<f32>,
        max: Option<f32>,
        equivalents: Option<(f32, usize)>,
    }

    fn cases() -> Vec<Case> {
        vec![
            Case {
                name: "typical",
                usages: vec![10.0, 87.4, 3.0],
                max: Some(87.4),
                equivalents: Some((1.004, 3)),
            },
            Case {
                name: "mixed",
                usages: vec![50.0, 100.0, 0.0, 30.0],
                max: Some(100.0),
                equivalents: Some((1.8, 4)),
            },
            Case {
                name: "single core",
                usages: vec![42.0],
                max: Some(42.0),
                equivalents: Some((0.42, 1)),
            },
            Case {
                name: "all zero",
                usages: vec![0.0, 0.0],
                max: Some(0.0),
                equivalents: Some((0.0, 2)),
            },
            Case {
                name: "all hundred",
                usages: vec![100.0; 4],
                max: Some(100.0),
                equivalents: Some((4.0, 4)),
            },
            Case {
                name: "empty",
                usages: vec![],
                max: None,
                equivalents: None,
            },
        ]
    }

    #[test]
    fn max_core_percent_returns_busiest_core() {
        for case in cases() {
            // Act
            let actual = max_core_percent(&case.usages);
            // Assert
            assert_eq!(actual, case.max, "{}", case.name);
        }
    }

    #[test]
    fn core_equivalents_sums_load_in_cores() {
        for case in cases() {
            // Act
            let actual = core_equivalents(&case.usages);
            // Assert
            match (actual, case.equivalents) {
                (Some((got, got_count)), Some((want, want_count))) => {
                    assert!((got - want).abs() < 1e-4, "{}: {got} vs {want}", case.name);
                    assert_eq!(got_count, want_count, "{}", case.name);
                }
                (got, want) => assert_eq!(got, want, "{}", case.name),
            }
        }
    }

    #[test]
    fn unusable_readings_are_clamped_to_the_valid_range() {
        let usages = [f32::NAN, -5.0, 250.0, f32::INFINITY];
        // Act
        let max = max_core_percent(&usages);
        let equivalents = core_equivalents(&usages);
        // Assert: NaN and negative count as 0, anything above 100 counts as 100.
        assert_eq!(max, Some(100.0));
        assert_eq!(equivalents, Some((2.0, 4)));
    }

    #[test]
    fn core_equivalents_matches_spec_example_exactly() {
        assert_eq!(core_equivalents(&[50.0, 100.0, 0.0, 30.0]), Some((1.8, 4)));
    }
}
