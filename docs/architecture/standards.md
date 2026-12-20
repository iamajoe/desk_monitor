# Standards
- Language: Rust. Crates: `sysinfo` (CPU, memory, disk, network), `objc2`, `objc2-foundation`, `objc2-app-kit` (macOS menu bar, ADR 0005), IOKit FFI for power in one isolated module (ADR 0003).
- Structure: portable stats core and state machine (`Monitor`); a platform only reads the OS into the common `Readings`, draws what it is told and opens what it is told. No logic or state in a platform.
- Gate: `just ci` (`deps-check`, `fmt-check`, `clippy -D warnings`, `test`, `license-audit`); CI runs the same recipe.
- Banned in our code: `Arc`, `Box`, `dyn`, `Rc`, `Ref`, `RefCell`. `Retained` (objc2) and `unsafe` only under `src/platform/macos/`.
- Tests: Arrange-Act-Assert, table-driven for pure logic (core-equivalents, unit formatting, power-state mapping); OS readers faked via the trait. No UI smoke tests.
- Conventions: Rust API guidelines and clippy idioms; `anyhow` only if the repo adopts it; `unsafe` only in `src/platform/macos/`, with a comment citing Apple docs; enforced by `unsafe_code = "deny"` and clippy `unwrap_used`/`expect_used` (tests excepted).
- Dependencies: exact `=` pins, `Cargo.lock` committed, enforced by `just deps-check`; licences by `just license-audit`. Add none beyond the above without an ADR.
- Privacy: no network access, no telemetry.
