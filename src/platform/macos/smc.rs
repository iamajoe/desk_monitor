//! System power through the System Management Controller (SMC), read-only.
//!
//! The SMC key `PSTR` is the total system power in watts. Unlike the battery, it exists on
//! desktops and while on AC, which is what "Power draw" needs everywhere. The SMC user client has
//! no public header; the struct layout and selectors below follow the long-standing community
//! reverse engineering used by open source monitors (e.g. <https://github.com/exelban/stats>) and
//! are checked at compile time for size. Reads fail soft: any unexpected answer is `None`.
//! <https://developer.apple.com/documentation/iokit/iokitlib_h>

use std::ffi::c_char;
use std::mem::size_of;

type IoObject = u32;
type KernReturn = i32;

const KERN_SUCCESS: KernReturn = 0;
/// `kIOMainPortDefault` is `MACH_PORT_NULL`.
const IO_MAIN_PORT_DEFAULT: u32 = 0;
/// SMC user client selector that takes a [`KeyData`] command.
const SELECTOR_HANDLE_COMMAND: u32 = 2;
const COMMAND_READ_KEY: u8 = 5;
const COMMAND_GET_KEY_INFO: u8 = 9;
/// Four character codes, big endian.
const KEY_SYSTEM_POWER: u32 = u32::from_be_bytes(*b"PSTR");
const TYPE_FLOAT: u32 = u32::from_be_bytes(*b"flt ");

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Version {
    major: u8,
    minor: u8,
    build: u8,
    reserved: u8,
    release: u16,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct PowerLimit {
    version: u16,
    length: u16,
    cpu: u32,
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct KeyInfo {
    data_size: u32,
    data_type: u32,
    attributes: u8,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct KeyData {
    key: u32,
    version: Version,
    power_limit: PowerLimit,
    key_info: KeyInfo,
    result: u8,
    status: u8,
    command: u8,
    data32: u32,
    bytes: [u8; 32],
}

// The kernel rejects any other size.
const _: () = assert!(size_of::<KeyData>() == 80);

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *const std::ffi::c_void;
    fn IOServiceGetMatchingService(main_port: u32, matching: *const std::ffi::c_void) -> IoObject;
    fn IOServiceOpen(
        service: IoObject,
        owning_task: u32,
        kind: u32,
        connection: *mut IoObject,
    ) -> KernReturn;
    fn IOServiceClose(connection: IoObject) -> KernReturn;
    fn IOObjectRelease(object: IoObject) -> KernReturn;
    fn IOConnectCallStructMethod(
        connection: IoObject,
        selector: u32,
        input: *const KeyData,
        input_size: usize,
        output: *mut KeyData,
        output_size: *mut usize,
    ) -> KernReturn;
}

unsafe extern "C" {
    /// The current task's port, from libSystem.
    static mach_task_self_: u32;
}

/// An open connection to the SMC, closed on drop.
struct SmcConnection(IoObject);

impl SmcConnection {
    fn open() -> Option<Self> {
        // SAFETY: the name is NUL-terminated and the matching dictionary is consumed by
        // IOServiceGetMatchingService; the service and the connection are released below.
        unsafe {
            let matching = IOServiceMatching(c"AppleSMC".as_ptr());
            let service = IOServiceGetMatchingService(IO_MAIN_PORT_DEFAULT, matching);
            if service == 0 {
                return None;
            }
            let mut connection: IoObject = 0;
            let status = IOServiceOpen(service, mach_task_self_, 0, &raw mut connection);
            IOObjectRelease(service);
            (status == KERN_SUCCESS).then_some(Self(connection))
        }
    }

    fn call(&self, input: &KeyData) -> Option<KeyData> {
        let mut output = KeyData::default();
        let mut output_size = size_of::<KeyData>();
        // SAFETY: both structs are `repr(C)`, 80 bytes, and live for the whole call.
        let status = unsafe {
            IOConnectCallStructMethod(
                self.0,
                SELECTOR_HANDLE_COMMAND,
                input,
                size_of::<KeyData>(),
                &raw mut output,
                &raw mut output_size,
            )
        };
        (status == KERN_SUCCESS && output.result == 0).then_some(output)
    }

    /// Raw bytes and type of a key.
    fn read_key(&self, key: u32) -> Option<([u8; 32], u32, u32)> {
        let info_request = KeyData {
            key,
            command: COMMAND_GET_KEY_INFO,
            ..KeyData::default()
        };
        let key_info = self.call(&info_request)?.key_info;
        let read_request = KeyData {
            key,
            key_info,
            command: COMMAND_READ_KEY,
            ..KeyData::default()
        };
        let answer = self.call(&read_request)?;
        Some((answer.bytes, key_info.data_type, key_info.data_size))
    }
}

impl Drop for SmcConnection {
    fn drop(&mut self) {
        // SAFETY: the connection is owned by this wrapper.
        unsafe { IOServiceClose(self.0) };
    }
}

/// Total system power in watts, or `None` when the SMC or the key is unavailable.
pub fn read_system_power_watts() -> Option<f32> {
    let connection = SmcConnection::open()?;
    let (bytes, data_type, data_size) = connection.read_key(KEY_SYSTEM_POWER)?;
    watts_from_float_key(&bytes, data_type, data_size)
}

/// Decodes a little endian `flt ` SMC value. Anything else (other type, size, or a value that
/// is not a plausible power) is `None`, never a made up number.
fn watts_from_float_key(bytes: &[u8; 32], data_type: u32, data_size: u32) -> Option<f32> {
    if data_type != TYPE_FLOAT || data_size != 4 {
        return None;
    }
    let watts = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    (watts.is_finite() && watts >= 0.0).then_some(watts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes_of(value: f32) -> [u8; 32] {
        let mut bytes = [0; 32];
        bytes[..4].copy_from_slice(&value.to_le_bytes());
        bytes
    }

    #[test]
    fn watts_from_float_key_decodes_and_rejects() {
        let cases = [
            ("valid", bytes_of(12.5), TYPE_FLOAT, 4, Some(12.5)),
            ("zero is a reading", bytes_of(0.0), TYPE_FLOAT, 4, Some(0.0)),
            (
                "other type",
                bytes_of(12.5),
                u32::from_be_bytes(*b"sp78"),
                4,
                None,
            ),
            ("other size", bytes_of(12.5), TYPE_FLOAT, 2, None),
            ("nan", bytes_of(f32::NAN), TYPE_FLOAT, 4, None),
            ("negative", bytes_of(-1.0), TYPE_FLOAT, 4, None),
        ];
        for (name, bytes, data_type, data_size, expected) in cases {
            // Act
            let actual = watts_from_float_key(&bytes, data_type, data_size);
            // Assert
            assert_eq!(actual, expected, "{name}");
        }
    }
}
