# Rust implementation

Date: 2026-12-20
Status: accepted
Deciders: Joel Santos

## Context
Needs small footprint and a portable core; monitor must not add load.

## Decision
Rust with sysinfo, a tray crate, and IOKit FFI isolated in one module for power.

## Consequences
Rust guidelines and clippy gate apply. Unsafe confined to the IOKit module.

## Alternatives rejected
Swift/SwiftUI (not portable); TypeScript with Tauri/Electron (heavy).
