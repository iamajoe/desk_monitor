//! Operating system version checks.

use objc2_foundation::{NSOperatingSystemVersion, NSProcessInfo};

/// Whether the running macOS is at least `major`.0.0.
/// <https://developer.apple.com/documentation/foundation/nsprocessinfo/isoperatingsystematleast(_:)>
pub fn is_macos_at_least(major: isize) -> bool {
    let version = NSOperatingSystemVersion {
        majorVersion: major,
        minorVersion: 0,
        patchVersion: 0,
    };
    NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(version)
}
