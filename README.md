# desk_monitor

A tiny menu bar system monitor. Click the menu bar item to see a menu of key/value Stats: grouped under CPU (busiest core, total load), Memory, Disk (per volume), Network (download, upload) and Power (power in, power draw).

It samples **only while the menu is open**: nothing runs in the background while it is closed. No network access, no telemetry, no configuration.

Picking a row opens where it leads: Activity Monitor, the volume in Finder, or the Battery settings.

macOS first; Linux and Windows are stubbed (see `docs/adr/0002-macos-first-portable-core.md`).

## Development

Needs the Rust toolchain from `rust-toolchain.toml` and [`just`](https://github.com/casey/just).

| Recipe | What it does |
| --- | --- |
| `just run` | Run the menu bar app |
| `just check` | `cargo check` |
| `just fmt` / `just fmt-check` | Format / verify formatting |
| `just clippy` / `just lint` | Clippy with `-D warnings` / format check + clippy |
| `just test` | Run the tests |
| `just deps-check` | Fail on dependencies that are not exact `=` pins |
| `just license-audit` | Fail on licences outside the allowlist |
| `just check-platforms` | Type-check the Linux and Windows stubs |
| `just ci` | The full gate (what CI runs) |
| `just bundle` | Build `target/bundle/desk_monitor.app` |
| `just release` | Zip the app into `dist/desk_monitor-<version>-macos-<arch>.zip` |

## Running a release build

The `.app` is ad-hoc signed, not notarized, so Gatekeeper blocks the first launch. Right-click the app, choose **Open**, then confirm. Or remove the quarantine flag: `xattr -dr com.apple.quarantine desk_monitor.app`.

## Documentation

Decisions are in `docs/adr/`, the domain in `docs/business/`, standards in `docs/architecture/standards.md`.

## Licence

MIT, see `LICENSE`.
