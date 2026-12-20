# Sample only while menu is open

Date: 2026-12-20
Status: accepted
Deciders: Joel Santos

## Context
A monitor should not burn CPU or battery while nobody looks.

## Decision
Poll on open (two CPU readings ~200ms apart), refresh every 5s until the menu closes; no background sampling.

## Consequences
Zero idle cost. Opening poll adds ~200ms before first display.

## Alternatives rejected
Always-on polling every ~2s; configurable interval (adds settings surface).
