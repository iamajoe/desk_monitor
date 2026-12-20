//! Opens the app or settings screen a [`Target`] stands for.

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};

use super::os::is_macos_at_least;
use crate::stats::Target;

const ACTIVITY_MONITOR_BUNDLE_ID: &str = "com.apple.ActivityMonitor";
/// System Settings replaced System Preferences, and renamed its panes, in macOS 13.
const SYSTEM_SETTINGS_MACOS_MAJOR: isize = 13;

/// Opens the target, doing nothing when the destination cannot be found or opened.
pub fn open_target(target: &Target) {
    let Some(url) = url_for(target) else {
        return;
    };
    // The only failure is "nothing could open it", which has no useful recovery for a menu click.
    // https://developer.apple.com/documentation/appkit/nsworkspace/open(_:)
    let _ = NSWorkspace::sharedWorkspace().openURL(&url);
}

fn url_for(target: &Target) -> Option<objc2::rc::Retained<NSURL>> {
    match target {
        Target::ProcessMonitor => NSWorkspace::sharedWorkspace()
            .URLForApplicationWithBundleIdentifier(&NSString::from_str(ACTIVITY_MONITOR_BUNDLE_ID)),
        Target::Volume { mount_point } => {
            Some(NSURL::fileURLWithPath(&NSString::from_str(mount_point)))
        }
        Target::NetworkSettings | Target::PowerSettings => {
            let address = settings_url(target, is_macos_at_least(SYSTEM_SETTINGS_MACOS_MAJOR))?;
            NSURL::URLWithString(&NSString::from_str(address))
        }
    }
}

/// System Settings pane addresses. Newer macOS uses `*.extension` panes, older uses preference panes.
/// https://developer.apple.com/documentation/devicemanagement/systempreferences-url-schemes
fn settings_url(target: &Target, has_system_settings: bool) -> Option<&'static str> {
    match (target, has_system_settings) {
        (Target::NetworkSettings, true) => {
            Some("x-apple.systempreferences:com.apple.Network-Settings.extension")
        }
        (Target::NetworkSettings, false) => {
            Some("x-apple.systempreferences:com.apple.preference.network")
        }
        (Target::PowerSettings, true) => {
            Some("x-apple.systempreferences:com.apple.Battery-Settings.extension")
        }
        (Target::PowerSettings, false) => {
            Some("x-apple.systempreferences:com.apple.preference.battery")
        }
        (Target::ProcessMonitor | Target::Volume { .. }, _) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_url_depends_on_the_macos_generation() {
        let cases = [
            (
                "network new",
                Target::NetworkSettings,
                true,
                Some("x-apple.systempreferences:com.apple.Network-Settings.extension"),
            ),
            (
                "network old",
                Target::NetworkSettings,
                false,
                Some("x-apple.systempreferences:com.apple.preference.network"),
            ),
            (
                "power new",
                Target::PowerSettings,
                true,
                Some("x-apple.systempreferences:com.apple.Battery-Settings.extension"),
            ),
            (
                "power old",
                Target::PowerSettings,
                false,
                Some("x-apple.systempreferences:com.apple.preference.battery"),
            ),
            ("not a settings target", Target::ProcessMonitor, true, None),
        ];
        for (name, target, has_system_settings, expected) in cases {
            // Act
            let actual = settings_url(&target, has_system_settings);
            // Assert
            assert_eq!(actual, expected, "{name}");
        }
    }
}
