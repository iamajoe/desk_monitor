# objc2 menu layer and cfg-selected platforms

Date: 2026-12-20
Status: accepted
Deciders: Joel Santos

## Context
ADR 0004 needs to know when the menu opens and closes. The issue bans `Arc`, `Box`, `dyn`, `Rc`, `Ref` and `RefCell`, and the app will later run on Linux and Windows (ADR 0002).

## Decision
- The menu layer uses `objc2`, `objc2-foundation` and `objc2-app-kit` directly. `tray-icon`/`muda` expose no menu open/close event and `with_menu` requires `Box<dyn ContextMenu>`.
- Platforms are `#[cfg(target_os)]` modules (`src/platform/{macos,linux,windows}`) with identical function signatures, so no trait objects are needed. Unfinished platforms use `todo!()`.
- The platform contract is four functions with identical signatures on every platform: `run_menu_bar`, `read_power_in_watts`, `read_power_draw_watts` and `open_target`. Which Stat leads where (`Target`) and every label, format, group and hint are portable logic; a new platform only implements those four functions.
- Portable OS reads sit behind the `StatsSource` trait, consumed through generics, so tests use a fake.
- `Retained` and `unsafe` are allowed only under `src/platform/macos/`: `Retained` is objc2's mandatory ownership type for Objective-C objects. Delegate state uses `Cell<Option<T>>` with take/set.
- Power reads use hand-written IOKit/CoreFoundation FFI in `power.rs` and `smc.rs` (a few functions), not `objc2-io-kit`/`objc2-core-foundation`, to keep the dependency list short. System power draw is the read-only SMC key `PSTR` so it also works on desktops and on AC; the battery's voltage × current is only a fallback while on battery. The SMC user client is undocumented, so every answer is validated and failures read as unavailable.
- Menu rows are grouped under headers: native section headers on macOS 14+, bold non-selectable items before. Rows are enabled items without an action, so they keep the normal text color.
- Dependencies are exact `=` pins with a committed `Cargo.lock`, enforced by `just deps-check`; licences by `just license-audit`.
- Releases are an unsigned, ad-hoc signed `.app` zipped into `dist/`.

## Consequences
More hand-written Objective-C glue than a tray crate. No trait objects or shared ownership anywhere in our code. Linux and Windows need only fill in their stub files.

## Alternatives rejected
`tray-icon`/`muda` (no open/close event, `Box<dyn>`); a `PlatformApi` trait object (banned `dyn`).
