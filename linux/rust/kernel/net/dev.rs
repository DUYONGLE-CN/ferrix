// SPDX-License-Identifier: GPL-2.0

//! Minimal network device allocation and registration.
//!
//! C header: [`include/linux/netdevice.h`](srctree/include/linux/netdevice.h)

use core::{
    ffi::c_void,
    ptr::NonNull, //
};

use crate::{
    bindings,
    error::{
        to_result,
        Result, //
    },
    prelude::*,
};

/// An owned `struct net_device` allocated with an Ethernet private area.
pub struct Device {
    ptr: NonNull<bindings::net_device>,
    registered: bool,
}

// SAFETY: `net_device` is reference counted by the network stack and all
// operations used here take the necessary locks. The device is removed from
// the network stack before the wrapper is dropped.
unsafe impl Send for Device {}

impl Device {
    /// Allocate an Ethernet net_device with `priv_size` bytes of private data.
    pub fn alloc_etherdev(priv_size: usize) -> Result<Self> {
        let priv_size: core::ffi::c_int = priv_size.try_into().map_err(|_| EINVAL)?;
        // SAFETY: `priv_size` is a valid non-negative size.
        let ptr = unsafe { bindings::netdev_alloc_etherdev(priv_size) };

        let ptr = NonNull::new(ptr).ok_or(ENOMEM)?;
        Ok(Self {
            ptr,
            registered: false,
        })
    }

    /// Return the raw `struct net_device *`.
    pub fn as_raw(&self) -> *mut bindings::net_device {
        self.ptr.as_ptr()
    }

    /// Install the net_device_ops table. The table must outlive the device.
    pub fn set_ops(&self, ops: &'static bindings::net_device_ops) {
        // SAFETY: `self.as_raw()` is a valid net_device and `ops` is static.
        unsafe { bindings::netdev_set_ops(self.as_raw(), ops) };
    }

    /// Set the Ethernet MAC address.
    pub fn set_mac(&self, mac: &[u8; 6]) {
        // SAFETY: `mac` is a valid six-byte Ethernet address and the device is
        // not registered yet.
        unsafe { bindings::netdev_set_mac(self.as_raw(), mac.as_ptr()) };
    }

    /// Store a pointer in the driver-private area of the net_device.
    pub fn set_priv_ptr<T>(&self, ptr: *const T) {
        // SAFETY: The private area is eight bytes large (allocated by the
        // caller) and stores a single pointer.
        unsafe {
            bindings::netdev_priv_set(self.as_raw(), ptr as *mut c_void);
        }
    }

    /// Read the pointer stored in the driver-private area of `dev`.
    ///
    /// # Safety
    ///
    /// `dev` must be a live net_device whose private area contains a pointer.
    pub unsafe fn priv_ptr<T>(dev: *mut bindings::net_device) -> *const T {
        // SAFETY: The caller guarantees the private area is valid and contains
        // a pointer.
        unsafe { bindings::netdev_priv_get(dev).cast::<T>() }
    }

    /// Register the device with the network stack.
    pub fn register(&mut self) -> Result {
        if self.registered {
            return Ok(());
        }

        // SAFETY: `self.as_raw()` is a valid allocated net_device.
        to_result(unsafe { bindings::netdev_register(self.as_raw()) })?;
        self.registered = true;
        Ok(())
    }

    /// Unregister the device from the network stack.
    pub fn unregister(&mut self) {
        if self.registered {
            // SAFETY: `self.as_raw()` is a valid registered net_device.
            unsafe { bindings::netdev_unregister(self.as_raw()) };
            self.registered = false;
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.unregister();
        // SAFETY: `self.as_raw()` was allocated by the network stack and is
        // not registered anymore.
        unsafe { bindings::netdev_free(self.as_raw()) };
    }
}
