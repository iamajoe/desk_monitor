# Standards
- Language: Rust. Crates: `sysinfo` (CPU, memory, disk), a tray crate (e.g. `tray-icon`), IOKit FFI for power in one isolated module (ADR 0003).
- Structure: portable stats core; OS reads behind a trait; thin native shell.
- Gate: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; CI runs the same three.
- Tests: Arrange-Act-Assert, table-driven for pure logic (core-equivalents, unit formatting, power-state mapping); OS readers faked via the trait. No UI smoke tests.
- Conventions: Rust API guidelines and clippy idioms; `anyhow` only if the repo adopts it; `unsafe` only in the IOKit module with a comment citing Apple docs.
- Dependencies: add none beyond the above without an ADR.
- Privacy: no network access, no telemetry.
