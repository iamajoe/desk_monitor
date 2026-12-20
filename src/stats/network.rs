//! Pure network rate calculation.

use std::time::Duration;

/// Bytes per second between two cumulative counter readings.
/// `None` when no time elapsed or the counter went backwards (interface reset or wrap).
pub fn rate(previous_bytes: u64, current_bytes: u64, elapsed: Duration) -> Option<u64> {
    if elapsed.is_zero() {
        return None;
    }
    let delta = current_bytes.checked_sub(previous_bytes)?;
    Some((delta as f64 / elapsed.as_secs_f64()) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Case {
        name: &'static str,
        previous: u64,
        current: u64,
        elapsed: Duration,
        expected: Option<u64>,
    }

    #[test]
    fn rate_is_bytes_per_second() {
        let cases = [
            Case {
                name: "normal delta",
                previous: 1_000,
                current: 1_001_000,
                elapsed: Duration::from_secs(1),
                expected: Some(1_000_000),
            },
            Case {
                name: "delta over two seconds",
                previous: 0,
                current: 170_000,
                elapsed: Duration::from_secs(2),
                expected: Some(85_000),
            },
            Case {
                name: "sub-second window",
                previous: 0,
                current: 500,
                elapsed: Duration::from_millis(250),
                expected: Some(2_000),
            },
            Case {
                name: "zero delta",
                previous: 500,
                current: 500,
                elapsed: Duration::from_secs(1),
                expected: Some(0),
            },
            Case {
                name: "zero elapsed",
                previous: 0,
                current: 500,
                elapsed: Duration::ZERO,
                expected: None,
            },
            Case {
                name: "counter decrease",
                previous: 900,
                current: 100,
                elapsed: Duration::from_secs(1),
                expected: None,
            },
        ];
        for case in cases {
            // Act
            let actual = rate(case.previous, case.current, case.elapsed);
            // Assert
            assert_eq!(actual, case.expected, "{}", case.name);
        }
    }
}
