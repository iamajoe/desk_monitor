# macOS first, portable core

Date: 2026-12-20
Status: accepted
Deciders: Joel Santos

## Context
Power readings are platform-specific; app must stay simple.

## Decision
Target macOS first; keep the stats core platform-independent behind a trait.

## Consequences
Other platforms need only a new reader and shell. Not supported until an ADR says so.

## Alternatives rejected
macOS-only with no portability; cross-platform from day one.
