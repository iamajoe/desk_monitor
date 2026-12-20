# Domain
Menu-bar app; clicking opens a menu of key/value Stat rows.
## Rows
- Max core: highest single-core utilization, 0–100%.
- Core usage: sum of per-core load in core-equivalents / total cores (4.3 / 10).
- Memory: used / total, GiB.
- Disk: one row per mounted volume, used / total, GB (base 10).
- Power in: charger input watts; "—" when unplugged.
- Power draw: system draw watts; shown only when the platform reports it.
## Lifecycle of a Sample
- Menu opens: one poll (two CPU readings ~200ms apart), then refresh every 5s.
- Menu closes: sampling stops. No background work while closed.
## Invariants
- Every value carries its unit.
- A missing reading shows "—", never 0.
- Stats core is platform-independent; OS reads sit behind a trait.
- Platform: macOS first; others later (ADR 0002).
