# Glossary

**Stat**: One labelled key/value row in the menu.
_Avoid_: metric, widget, item

**Readings**: The raw values one platform reads from its OS in one go (CPU, memory, volumes, network counters, power), in a shape common to all platforms.
_Avoid_: stats, metrics

**Sample**: One reading of all Stats at a moment in time.
_Avoid_: snapshot, tick

**Busiest core**: Utilization of the busiest single CPU core, 0–100%.
_Avoid_: max core, peak CPU

**Total load**: Sum of per-core load expressed in cores (4.3 of 10 cores).
_Avoid_: core usage, core-equivalents, cores used

**Group**: A titled section of the menu that holds related Stats (CPU, Memory, Disk, Network, Power).
_Avoid_: category, section

**Power in**: Watts received from the charger.
_Avoid_: charging speed

**Power draw**: Watts the whole system consumes, with or without a battery.
_Avoid_: battery drain

**Network rate**: Bytes per second received and sent, summed over non-loopback interfaces.
_Avoid_: bandwidth, speed

**Target**: Where picking a Stat leads (process monitor, a volume, power settings). Platform independent; a platform maps it to its own app.
_Avoid_: link, shortcut, destination

**Volume**: A mounted disk shown as one Stat.
_Avoid_: drive, partition

**Menu bar item**: The OS menu-header button that opens the menu.
_Avoid_: tray icon, status icon
