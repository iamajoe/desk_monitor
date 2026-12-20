//! Hardcoded configuration. There are no config files or flags by design.

use std::time::Duration;

pub const APP_NAME: &str = "desk_monitor";

/// Time between refreshes while the menu stays open (ADR 0004).
pub const REFRESH_INTERVAL: Duration = Duration::from_secs(5);

/// Gap between the two CPU readings of the opening sample. CPU usage is a delta between
/// two readings, so the first one alone is meaningless.
pub const OPENING_CPU_GAP: Duration =
    if sysinfo::MINIMUM_CPU_UPDATE_INTERVAL.as_nanos() > CPU_GAP.as_nanos() {
        sysinfo::MINIMUM_CPU_UPDATE_INTERVAL
    } else {
        CPU_GAP
    };

const CPU_GAP: Duration = Duration::from_millis(200);

/// Template SF Symbol shown in the menu bar.
/// https://developer.apple.com/sf-symbols/
pub const SF_SYMBOL_NAME: &str = "gauge.with.dots.needle.33percent";

/// Spoken description of the menu bar item.
pub const ACCESSIBILITY_DESCRIPTION: &str = "Desk monitor";

/// Text title used when the SF Symbol is unavailable.
pub const FALLBACK_TITLE: &str = "SYS";
