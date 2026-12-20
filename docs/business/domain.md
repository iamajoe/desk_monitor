# Domain
Menu-bar app; clicking opens a menu of key/value Stat rows.
## Groups and rows
Rows are listed under a header per Group, in this order. A native section header is used on macOS 14+, a bold non-selectable item before that.
- CPU
  - Busiest core: highest single-core utilization, 0–100%.
  - Total load: sum of per-core load in core-equivalents and the core count (`4.3 of 10 cores`).
- Memory
  - Used: used / total, GiB.
- Disk: one row per mounted volume, labelled by volume name, used / total, GB (base 10). Volumes with zero size or a repeated mount point are skipped and an unnamed volume is labelled by its mount point. macOS also skips the APFS system sub-volumes under `/System/Volumes/` (its own rule, in the macOS source).
- Network (summed over non-loopback interfaces; base 10, auto-scaled B/s, kB/s, MB/s, GB/s; one decimal below 100 of a unit, integer from 100)
  - Download: Network rate received, e.g. `1.2 MB/s`.
  - Upload: Network rate sent, e.g. `85.0 kB/s`.
  - Known limitation: VPN and bridge interfaces (`utun*`, `bridge0`) that carry the same traffic as a physical one are summed too, so the rate can read high.
- Power (named "Power", not "Battery", because it also applies to systems without a battery)
  - Power in: charger input watts; "—" when no charger is connected.
  - Power draw: total system power in watts, on battery, on AC and on desktops; shown only when the platform reports it. On macOS it comes from the SMC key `PSTR`, falling back to battery voltage × current while on battery.
## Where a row leads
Picking a row opens its Target and closes the menu. The Target is platform independent; each platform decides which app or screen fulfils it.
- Busiest core, Total load, Used, Download, Upload: the process monitor (macOS: Activity Monitor, just launched, no scripting).
- Disk rows: that volume in the file manager (macOS: Finder).
- Power in, Power draw: the power settings (macOS: System Settings, Battery; before macOS 13 the preference panes).
- Every row carries a spoken hint of where it leads, e.g. "Opens the process monitor".
## Lifecycle of a Sample
- Menu opens: one poll (two CPU readings ~200ms apart), then refresh every 5s.
- Menu closes: sampling stops. No background work while closed.
## Invariants
- Every value carries its unit.
- A missing reading shows "—", never 0.
- State and logic are platform-independent (`Monitor`); a platform only fills the common Readings, draws and opens what it is told (ADR 0005).
- Platform: macOS first; others later (ADR 0002).
