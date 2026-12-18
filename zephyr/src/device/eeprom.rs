//! Device wrapper for Zephyr EEPROM driver.

use super::{NoStatic, Unique};
use crate::{
    error::{to_result_void, Error},
    raw, Result,
};

/// A Zephyr EEPROM device
///
/// This wrapper maps to Zephyr's `eeprom_*` API.
#[allow(dead_code)]
pub struct Eeprom {
    pub(crate) device: *const raw::device,
}

// SAFETY: The device pointer refers to a statically allocated Zephyr device,
// and the `eeprom_*` calls are not tied to the thread that obtained it, so
// moving an `Eeprom` to another thread is sound. The `Unique` passed to `new`
// ensures only one `Eeprom` exists per device, and `Eeprom` is not `Sync`, so
// the device is only driven from one thread at a time.
unsafe impl Send for Eeprom {}

impl Eeprom {
    /// Constructor, intended to be called by devicetree generated code.
    #[allow(dead_code)]
    pub(crate) unsafe fn new(
        unique: &Unique,
        _static: &NoStatic,
        device: *const raw::device,
    ) -> Option<Eeprom> {
        if !unique.once() {
            return None;
        }

        Some(Eeprom { device })
    }

    /// Read `buf.len()` bytes from the EEPROM, starting at byte `offset`.
    ///
    /// On success every byte of `buf` has been filled. To read fewer bytes,
    /// pass a sub-slice such as `&mut buf[..n]`.
    ///
    /// Returns an `EINVAL` error if `offset` is negative. Most drivers,
    /// including the simulator and AT24/AT25, also return `EINVAL` if
    /// `offset + buf.len()` is past [`size`](Self::size). Other errors come
    /// from the driver.
    pub fn read(&mut self, offset: raw::off_t, buf: &mut [u8]) -> Result<()> {
        if offset < 0 {
            return Err(Error(raw::EINVAL));
        }
        // SAFETY: `self.device` points to the static `struct device` of an
        // EEPROM driver: it comes from devicetree-generated code. `buf` is an
        // exclusive borrow, valid for writes of `buf.len()` bytes for the whole
        // call. `eeprom_read` is synchronous: it copies `buf.len()` bytes from
        // the EEPROM into `buf` and keeps no pointer to it after returning.
        to_result_void(unsafe {
            raw::eeprom_read(self.device, offset, buf.as_mut_ptr().cast(), buf.len())
        })
    }

    /// Write all of `buf` to the EEPROM, starting at byte `offset`.
    ///
    /// Returns `Ok(())` only if every byte was written. On error, part of the
    /// range may already have been written. Some drivers like AT24/AT25, write
    /// page by page. A read-only device returns an `EACCES` error, and
    /// out-of-range accesses fail as described for [`read`](Self::read).
    pub fn write(&mut self, offset: raw::off_t, buf: &[u8]) -> Result<()> {
        if offset < 0 {
            return Err(Error(raw::EINVAL));
        }

        // SAFETY: `self.device` points to the static `struct device` of an
        // EEPROM driver: it comes from devicetree-generated code. `buf` is a
        // shared borrow, so its `buf.len()` bytes are initialized and cannot
        // change during the call. `eeprom_write` takes `const void *`: it only
        // reads from `buf`, at most `buf.len()` bytes, and keeps no pointer to
        // it after returning.
        to_result_void(unsafe {
            raw::eeprom_write(self.device, offset, buf.as_ptr().cast(), buf.len())
        })
    }

    /// Return `true` if the EEPROM driver initialized successfully and the
    /// device is ready for use.
    pub fn is_ready(&self) -> bool {
        // SAFETY: device pointer is unique and valid
        unsafe { raw::device_is_ready(self.device) }
    }

    /// Return the size of the EEPROM in bytes.
    pub fn size(&self) -> usize {
        // SAFETY: `self.device` points to the static `struct device` of an
        // EEPROM driver: it comes from devicetree-generated code. `size` is a
        // mandatory EEPROM driver operation, so the driver provides it. No
        // other pointers are passed.
        unsafe { raw::eeprom_get_size(self.device) }
    }
}
