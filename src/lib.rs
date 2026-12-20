//! desk_monitor: a menu bar system monitor that samples only while its menu is open.
//!
//! The stats core is platform independent; OS specific code lives in [`platform`].

pub mod config;
pub mod monitor;
pub mod platform;
pub mod source;
pub mod stats;
