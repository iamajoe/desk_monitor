//! Power reads through IOKit and CoreFoundation FFI.
//!
//! No crate is used: only a handful of C functions are needed, and a hand-written binding keeps
//! the dependency list short (ADR 0005).
//! - <https://developer.apple.com/documentation/iokit/1523859-iopscopyexternalpoweradapterdeta>
//! - <https://developer.apple.com/documentation/iokit/iokitlib_h>

use std::ffi::{CStr, c_char, c_void};
use std::ptr;

use super::smc;

type CFTypeRef = *const c_void;
type CFStringRef = *const c_void;
type CFDictionaryRef = *const c_void;
type IoObject = u32;

const CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const CF_NUMBER_SINT64_TYPE: i32 = 4;
/// `kIOMainPortDefault` is `MACH_PORT_NULL`.
const IO_MAIN_PORT_DEFAULT: u32 = 0;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(
        allocator: *const c_void,
        c_str: *const c_char,
        encoding: u32,
    ) -> CFStringRef;
    fn CFDictionaryGetValue(dictionary: CFDictionaryRef, key: *const c_void) -> CFTypeRef;
    fn CFNumberGetValue(number: CFTypeRef, number_type: i32, value: *mut i64) -> bool;
    fn CFBooleanGetValue(boolean: CFTypeRef) -> bool;
    fn CFRelease(object: CFTypeRef);
    fn CFGetTypeID(object: CFTypeRef) -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFBooleanGetTypeID() -> usize;
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPSCopyExternalPowerAdapterDetails() -> CFDictionaryRef;
    fn IOServiceMatching(name: *const c_char) -> CFDictionaryRef;
    fn IOServiceGetMatchingService(main_port: u32, matching: CFDictionaryRef) -> IoObject;
    fn IORegistryEntryCreateCFProperty(
        entry: IoObject,
        key: CFStringRef,
        allocator: *const c_void,
        options: u32,
    ) -> CFTypeRef;
    fn IOObjectRelease(object: IoObject) -> i32;
}

/// A CoreFoundation object released on drop (the "Create rule").
/// <https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFMemoryMgmt/Concepts/Ownership.html>
struct CfOwned(CFTypeRef);

impl CfOwned {
    fn from_create(object: CFTypeRef) -> Option<Self> {
        if object.is_null() {
            None
        } else {
            Some(Self(object))
        }
    }
}

impl Drop for CfOwned {
    fn drop(&mut self) {
        // SAFETY: the pointer is non-null and owned by this wrapper (created by a Create/Copy function).
        unsafe { CFRelease(self.0) };
    }
}

fn cf_string(text: &CStr) -> Option<CfOwned> {
    // SAFETY: `text` is a valid NUL-terminated string; a null allocator selects the default one.
    let string =
        unsafe { CFStringCreateWithCString(ptr::null(), text.as_ptr(), CF_STRING_ENCODING_UTF8) };
    CfOwned::from_create(string)
}

fn number_value(number: CFTypeRef) -> Option<i64> {
    // SAFETY: `number` is a live CF object; the type is checked before it is read as a CFNumber.
    unsafe {
        if CFGetTypeID(number) != CFNumberGetTypeID() {
            return None;
        }
        let mut value: i64 = 0;
        let is_read = CFNumberGetValue(number, CF_NUMBER_SINT64_TYPE, &raw mut value);
        is_read.then_some(value)
    }
}

/// Watts delivered by the connected charger. `None` when no adapter is connected.
pub(super) fn read_power_in_watts() -> Option<f32> {
    // SAFETY: returns a retained dictionary or null; ownership passes to `CfOwned`.
    let details = CfOwned::from_create(unsafe { IOPSCopyExternalPowerAdapterDetails() })?;
    let key = cf_string(c"Watts")?;
    // SAFETY: both pointers are live; the returned value is borrowed from the dictionary (Get rule).
    let value = unsafe { CFDictionaryGetValue(details.0, key.0) };
    if value.is_null() {
        return None;
    }
    number_value(value).map(|watts| watts as f32)
}

/// Watts the whole system draws. Read from the SMC, which also exists on desktops and on AC.
/// Falls back to the battery's own voltage and current, which only means system draw on battery.
pub(super) fn read_power_draw_watts() -> Option<f32> {
    smc::read_system_power_watts().or_else(read_battery_draw_watts)
}

/// `None` on external power or without a battery: on AC the battery current reflects charging,
/// not system draw.
fn read_battery_draw_watts() -> Option<f32> {
    let battery = BatteryService::open()?;
    if battery.is_external_power_connected()? {
        return None;
    }
    let voltage_millivolts = battery.number_property(c"Voltage")?;
    let amperage_milliamps = battery.number_property(c"Amperage")?;
    Some(watts_from_battery(voltage_millivolts, amperage_milliamps))
}

/// Voltage (mV) times the magnitude of the current (mA), in watts.
/// The current is negative while discharging, hence the absolute value.
fn watts_from_battery(voltage_millivolts: i64, amperage_milliamps: i64) -> f32 {
    (voltage_millivolts as f64 * amperage_milliamps.unsigned_abs() as f64 / 1_000_000.0) as f32
}

/// The `AppleSmartBattery` IORegistry service, released on drop.
struct BatteryService(IoObject);

impl BatteryService {
    fn open() -> Option<Self> {
        // SAFETY: the name is NUL-terminated; IOServiceGetMatchingService consumes the matching dictionary.
        let service = unsafe {
            let matching = IOServiceMatching(c"AppleSmartBattery".as_ptr());
            IOServiceGetMatchingService(IO_MAIN_PORT_DEFAULT, matching)
        };
        (service != 0).then_some(Self(service))
    }

    fn property(&self, name: &CStr) -> Option<CfOwned> {
        let key = cf_string(name)?;
        // SAFETY: `self.0` is a live service and `key` a live CFString; the result follows the Create rule.
        let value = unsafe { IORegistryEntryCreateCFProperty(self.0, key.0, ptr::null(), 0) };
        CfOwned::from_create(value)
    }

    fn number_property(&self, name: &CStr) -> Option<i64> {
        number_value(self.property(name)?.0)
    }

    fn is_external_power_connected(&self) -> Option<bool> {
        let value = self.property(c"ExternalConnected")?;
        // SAFETY: the value is live; the type is checked before it is read as a CFBoolean.
        unsafe {
            if CFGetTypeID(value.0) != CFBooleanGetTypeID() {
                return None;
            }
            Some(CFBooleanGetValue(value.0))
        }
    }
}

impl Drop for BatteryService {
    fn drop(&mut self) {
        // SAFETY: the service object is owned by this wrapper.
        unsafe { IOObjectRelease(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watts_from_battery_uses_current_magnitude() {
        // Arrange: 12.0 V discharging at 1.5 A, current reported negative.
        // Act
        let watts = watts_from_battery(12_000, -1_500);
        // Assert
        assert!((watts - 18.0).abs() < 1e-3);
    }
}
