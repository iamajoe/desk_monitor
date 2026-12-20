# Domain
Menu-bar app; clicking opens a menu of key/value Stat rows.
## Rows
- Max core: highest single-core utilization, 0–100%.
- Core usage: sum of per-core load in core-equivalents / total cores (4.3 / 10).
- Memory: used / total, GiB.
- Disk: one row per mounted volume, used / total, GB (base 10). Volumes under `/System/Volumes/`, with zero size or with a repeated mount point are skipped; an unnamed volume is labelled by its mount point.
- Network: down and up Network rate, e.g. `↓ 1.2 MB/s ↑ 85.0 kB/s`; base 10, auto-scaled B/s, kB/s, MB/s, GB/s; one decimal below 100 of a unit, integer from 100. Known limitation: VPN and bridge interfaces (`utun*`, `bridge0`) that carry the same traffic as a physical one are summed too, so the rate can read high.
- Power in: charger input watts; "—" when unplugged.
- Power draw: system draw watts; shown only when the platform reports it. On macOS only while on battery (on AC the battery current reflects charging, not system draw).
## Lifecycle of a Sample
- Menu opens: one poll (two CPU readings ~200ms apart), then refresh every 5s.
- Menu closes: sampling stops. No background work while closed.
## Invariants
- Every value carries its unit.
- A missing reading shows "—", never 0.
- Stats core is platform-independent; OS reads sit behind a trait.
- Platform: macOS first; others later (ADR 0002).
