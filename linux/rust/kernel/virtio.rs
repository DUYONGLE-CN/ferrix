// SPDX-License-Identifier: GPL-2.0-only

//! Minimal virtio driver abstractions for FERRIX.
//!
//! C headers: [`include/linux/virtio.h`](srctree/include/linux/virtio.h),
//! [`include/linux/virtio_config.h`](srctree/include/linux/virtio_config.h).
//!
//! This currently provides the driver registration glue and a typed wrapper
//! around `struct virtio_device`; virtqueue operations are added on top of
//! this as drivers need them.

use core::{
    ffi::c_void,
    marker::PhantomData,
    mem::offset_of,
    pin::Pin,
    ptr::{
        addr_of_mut,
        NonNull, //
    },
};

use crate::{
    alloc::Flags,
    bindings,
    device,
    device_id::RawDeviceId,
    driver,
    error::{
        from_result,
        to_result, //
    },
    prelude::*,
    sync::aref::AlwaysRefCounted,
    types::Opaque,
    ThisModule,
};

/// An adapter for the registration of virtio drivers.
pub struct Adapter<T: Driver>(T);

// SAFETY:
// - `bindings::virtio_driver` is a C type declared as `repr(C)`.
// - `T::Data` is the type of the driver's device private data.
// - `struct virtio_driver` embeds a `struct device_driver`.
// - `DEVICE_DRIVER_OFFSET` is the correct byte offset to the embedded `struct device_driver`.
unsafe impl<T: Driver> driver::DriverLayout for Adapter<T> {
    type DriverType = bindings::virtio_driver;
    type DriverData<'bound> = T::Data<'bound>;
    const DEVICE_DRIVER_OFFSET: usize = offset_of!(bindings::virtio_driver, driver);
}

// SAFETY: A call to `unregister` for a given instance of `DriverType` is guaranteed to be valid if
// a preceding call to `register` has been successful.
unsafe impl<T: Driver> driver::RegistrationOps for Adapter<T> {
    unsafe fn register(
        vdrv: &Opaque<Self::DriverType>,
        name: &'static CStr,
        module: &'static ThisModule,
    ) -> Result {
        // SAFETY: It's safe to set the fields of `struct virtio_driver` on initialization.
        unsafe {
            (*vdrv.get()).driver.name = name.as_char_ptr();
            (*vdrv.get()).probe = Some(Self::probe_callback);
            (*vdrv.get()).remove = Some(Self::remove_callback);
            (*vdrv.get()).id_table = T::ID_TABLE.as_ptr();
        }

        // SAFETY: `vdrv` is guaranteed to be a valid `DriverType`.
        to_result(unsafe {
            bindings::__register_virtio_driver(vdrv.get(), module.as_ptr())
        })
    }

    unsafe fn unregister(vdrv: &Opaque<Self::DriverType>) {
        // SAFETY: `vdrv` is guaranteed to be a valid `DriverType`.
        unsafe { bindings::unregister_virtio_driver(vdrv.get()) }
    }
}

impl<T: Driver> Adapter<T> {
    extern "C" fn probe_callback(
        vdev: *mut bindings::virtio_device,
    ) -> crate::ffi::c_int {
        // SAFETY: The virtio core only ever calls probe with a valid pointer to a
        // `struct virtio_device`.
        let dev = unsafe { &*vdev.cast::<Device<device::CoreInternal<'_>>>() };

        from_result(|| {
            let data = T::probe(dev);
            dev.as_ref().set_drvdata(data)?;
            Ok(0)
        })
    }

    extern "C" fn remove_callback(vdev: *mut bindings::virtio_device) {
        // SAFETY: `remove_callback` is only called after a successful probe, so drvdata is set.
        let dev = unsafe { &*vdev.cast::<Device<device::CoreInternal<'_>>>() };
        // SAFETY: `remove_callback` is only called after a successful probe.
        let data = unsafe { dev.as_ref().drvdata_borrow::<T::Data<'_>>() };

        T::unbind(dev, data);
    }
}

/// Declares a kernel module that exposes a single virtio driver.
#[macro_export]
macro_rules! module_virtio_driver {
    ($($f:tt)*) => {
        $crate::module_driver!(<T>, $crate::virtio::Adapter<T>, { $($f)* });
    };
}

/// Abstraction for `bindings::virtio_device_id`.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct DeviceId(bindings::virtio_device_id);

impl DeviceId {
    /// Create a new virtio device ID from a device type and vendor ID.
    pub const fn new(device: u32, vendor: u32) -> Self {
        Self(bindings::virtio_device_id { device, vendor })
    }
}

// SAFETY: `DeviceId` is a `#[repr(transparent)]` wrapper of `virtio_device_id` and does not add
// additional invariants.
unsafe impl RawDeviceId for DeviceId {
    type RawType = bindings::virtio_device_id;
}

/// ID table type for virtio drivers without per-ID context data.
pub type IdTable = &'static dyn crate::device_id::IdTable<DeviceId, ()>;

/// Creates a zero-terminated ID array for a virtio driver.
#[macro_export]
macro_rules! virtio_id_array {
    ([$($id:expr),* $(,)?]) => {
        $crate::device_id::IdArray::<$crate::virtio::DeviceId, (), { <[$crate::virtio::DeviceId]>::len(&[$($id,)*]) }>::new_without_index([$($id,)*])
    };
}

/// The virtio driver trait.
pub trait Driver {
    /// The type of the driver's device private data.
    type Data<'bound>: Send + 'bound;

    /// The table of virtio device IDs supported by the driver.
    const ID_TABLE: IdTable;

    /// Virtio driver probe.
    fn probe<'bound>(
        dev: &'bound Device<device::Core<'_>>,
    ) -> impl PinInit<Self::Data<'bound>, Error> + 'bound;

    /// Virtio driver unbind.
    fn unbind<'bound>(
        dev: &'bound Device<device::Core<'_>>,
        this: Pin<&'bound Self::Data<'bound>>,
    ) {
        let _ = (dev, this);
    }
}

/// The virtio device representation.
///
/// This is a transparent wrapper around `struct virtio_device` for the lifetime of a probe.
#[repr(transparent)]
pub struct Device<Ctx: device::DeviceContext = device::Normal>(
    Opaque<bindings::virtio_device>,
    PhantomData<Ctx>,
);

impl<Ctx: device::DeviceContext> Device<Ctx> {
    fn as_raw(&self) -> *mut bindings::virtio_device {
        self.0.get()
    }

    /// Returns the device ID and vendor ID of this virtio device.
    pub fn id(&self) -> bindings::virtio_device_id {
        // SAFETY: By the type invariant `self.as_raw()` is a valid pointer to a
        // `struct virtio_device`.
        unsafe { (*self.as_raw()).id }
    }

    /// Allocate a single virtqueue with the given name and optional callback.
    pub fn find_one_vq(
        &self,
        name: &CStr,
        callback: Option<unsafe extern "C" fn(*mut bindings::virtqueue)>,
    ) -> Result<VirtQueue> {
        let mut vq: *mut bindings::virtqueue = core::ptr::null_mut();

        // SAFETY: `self.as_raw()` is a valid virtio device; `name` is a valid C string and
        // `callback` is either NULL or a valid callback pointer.
        to_result(unsafe {
            bindings::virtio_find_one_vq(
                self.as_raw(),
                &mut vq,
                name.as_char_ptr(),
                callback,
            )
        })?;

        // SAFETY: On success the helper returns a valid virtqueue pointer.
        unsafe { VirtQueue::from_raw(vq) }
    }

    /// Allocate two virtqueues in one find_vqs call.
    pub fn find_two_vqs(
        &self,
        name0: &CStr,
        name1: &CStr,
        callback0: Option<unsafe extern "C" fn(*mut bindings::virtqueue)>,
        callback1: Option<unsafe extern "C" fn(*mut bindings::virtqueue)>,
    ) -> Result<(VirtQueue, VirtQueue)> {
        let mut vq0: *mut bindings::virtqueue = core::ptr::null_mut();
        let mut vq1: *mut bindings::virtqueue = core::ptr::null_mut();

        // SAFETY: `self.as_raw()` is a valid virtio device; the names are valid C strings and
        // callbacks are either NULL or valid callback pointers.
        to_result(unsafe {
            bindings::virtio_find_two_vqs(
                self.as_raw(),
                &mut vq0,
                &mut vq1,
                name0.as_char_ptr(),
                name1.as_char_ptr(),
                callback0,
                callback1,
            )
        })?;

        // SAFETY: On success the helper returns valid virtqueue pointers.
        unsafe { Ok((VirtQueue::from_raw(vq0)?, VirtQueue::from_raw(vq1)?)) }
    }

    /// Notify the device that the driver is ready to use its queues.
    pub fn device_ready(&self) {
        // SAFETY: `self.as_raw()` is a valid virtio device.
        unsafe { bindings::virtio_device_ready(self.as_raw()) };
    }

    /// Delete all virtqueues created by find_vqs().
    pub fn del_vqs(&self) {
        // SAFETY: `self.as_raw()` is a valid virtio device.
        unsafe { bindings::virtio_del_vqs(self.as_raw()) };
    }

    /// Read a configuration field from the device.
    ///
    /// The virtio-pci transport only accepts 1/2/4/8-byte config accesses, so
    /// larger reads are split into supported chunks.
    pub fn config_get(&self, offset: u32, buf: &mut [u8]) {
        let mut pos = 0usize;
        let mut off = offset;

        while pos < buf.len() {
            let remaining = buf.len() - pos;
            let chunk = if remaining >= 8 {
                8
            } else if remaining >= 4 {
                4
            } else if remaining >= 2 {
                2
            } else {
                1
            };

            // SAFETY: `self.as_raw()` is a valid virtio device and the slice is writable.
            unsafe {
                bindings::virtio_config_get(
                    self.as_raw(),
                    off,
                    buf[pos..].as_mut_ptr().cast(),
                    chunk as u32,
                );
            };

            pos += chunk;
            off += chunk as u32;
        }
    }

    /// Check whether the device offers a feature bit.
    pub fn has_feature(&self, bit: u32) -> bool {
        // SAFETY: `self.as_raw()` is a valid virtio device.
        unsafe { bindings::virtio_has_feature(self.as_raw(), bit) }
    }
}

/// A virtqueue returned by `Device::find_one_vq`.
///
/// The queue itself is owned by the virtio device and freed by `Device::del_vqs`.
pub struct VirtQueue(NonNull<bindings::virtqueue>);

// SAFETY: A `struct virtqueue` is reference-counted by the virtio device and
// all operations exposed here are internally synchronized by the virtqueue
// implementation. The queue itself remains valid until `Device::del_vqs` is
// called, which the driver must order after all users of this handle are gone.
unsafe impl Send for VirtQueue {}

// SAFETY: See the `Send` implementation above.
unsafe impl Sync for VirtQueue {}

impl VirtQueue {
    /// # Safety
    ///
    /// `ptr` must be a valid virtqueue pointer returned by `find_vqs`.
    unsafe fn from_raw(ptr: *mut bindings::virtqueue) -> Result<Self> {
        NonNull::new(ptr).map(Self).ok_or(EINVAL)
    }

    /// Returns the raw `struct virtqueue *`.
    pub fn as_raw(&self) -> *mut bindings::virtqueue {
        self.0.as_ptr()
    }

    /// Returns the ring size of this virtqueue.
    pub fn size(&self) -> u32 {
        // SAFETY: `self.as_raw()` is a valid virtqueue pointer.
        unsafe { bindings::virtqueue_get_vring_size(self.as_raw()) as u32 }
    }

    /// Returns whether the queue is broken.
    pub fn is_broken(&self) -> bool {
        // SAFETY: `self.as_raw()` is a valid virtqueue pointer.
        unsafe { bindings::virtqueue_is_broken(self.as_raw()) }
    }

    /// Adds an out buffer described by `sg`.
    pub fn add_outbuf(
        &self,
        sg: &mut [bindings::scatterlist],
        data: *mut c_void,
        gfp: Flags,
    ) -> Result {
        // SAFETY: The caller passes a valid scatterlist array and gfp mask.
        to_result(unsafe {
            bindings::virtqueue_add_outbuf(
                self.as_raw(),
                sg.as_mut_ptr(),
                sg.len() as u32,
                data,
                gfp.as_raw(),
            )
        })
    }

    /// Adds an in buffer described by `sg`.
    pub fn add_inbuf(
        &self,
        sg: &mut [bindings::scatterlist],
        data: *mut c_void,
        gfp: Flags,
    ) -> Result {
        // SAFETY: The caller passes a valid scatterlist array and gfp mask.
        to_result(unsafe {
            bindings::virtqueue_add_inbuf(
                self.as_raw(),
                sg.as_mut_ptr(),
                sg.len() as u32,
                data,
                gfp.as_raw(),
            )
        })
    }

    /// Adds a single out buffer and returns the add result.
    ///
    /// The caller must keep `buf` alive until the device has consumed it.
    pub fn add_outbuf_single(&self, buf: &[u8], gfp: Flags) -> Result {
        self.add_outbuf_single_with_data(buf, buf.as_ptr() as *mut c_void, gfp)
    }

    /// Adds a single out buffer with an explicit completion cookie.
    ///
    /// The cookie is returned by `get_buf()` when the device completes the
    /// buffer. The caller must keep both `buf` and any memory referenced by
    /// `data` alive until completion.
    pub fn add_outbuf_single_with_data(
        &self,
        buf: &[u8],
        data: *mut c_void,
        gfp: Flags,
    ) -> Result {
        let mut sg: bindings::scatterlist = unsafe { core::mem::zeroed() };

        // SAFETY: `buf` is a valid slice and the scatterlist is writable.
        unsafe {
            bindings::sg_init_one(&mut sg, buf.as_ptr().cast(), buf.len() as u32);
        }

        self.add_outbuf(core::slice::from_mut(&mut sg), data, gfp)
    }

    /// Adds a single in buffer and returns the add result.
    ///
    /// The caller must keep `buf` alive until the device has filled it.
    pub fn add_inbuf_single(&self, buf: &mut [u8], gfp: Flags) -> Result {
        let mut sg: bindings::scatterlist = unsafe { core::mem::zeroed() };

        // SAFETY: `buf` is a valid writable slice and the scatterlist is writable.
        unsafe {
            bindings::sg_init_one(&mut sg, buf.as_mut_ptr().cast(), buf.len() as u32);
        }

        self.add_inbuf(
            core::slice::from_mut(&mut sg),
            buf.as_mut_ptr() as *mut c_void,
            gfp,
        )
    }

    /// Adds a scatterlist chain pair (out_sgs entries, in_sgs entries).
    pub fn add_sgs(
        &self,
        sgs: &mut [*mut bindings::scatterlist],
        out_sgs: u32,
        in_sgs: u32,
        data: *mut c_void,
        gfp: Flags,
    ) -> Result {
        // SAFETY: Caller passes valid scatterlist chains and a non-NULL data cookie.
        to_result(unsafe {
            bindings::virtqueue_add_sgs(
                self.as_raw(),
                sgs.as_mut_ptr(),
                out_sgs,
                in_sgs,
                data,
                gfp.as_raw(),
            )
        })
    }

    /// Returns a completed buffer pointer, or NULL if none is available.
    pub fn get_buf(&self, len: &mut u32) -> *mut c_void {
        // SAFETY: `self.as_raw()` is a valid virtqueue pointer.
        unsafe { bindings::virtqueue_get_buf(self.as_raw(), len) }
    }

    /// Kicks the device after adding buffers.
    pub fn kick(&self) -> bool {
        // SAFETY: `self.as_raw()` is a valid virtqueue pointer.
        unsafe { bindings::virtqueue_kick(self.as_raw()) }
    }

    /// Disables callbacks for this queue.
    pub fn disable_cb(&self) {
        // SAFETY: `self.as_raw()` is a valid virtqueue pointer.
        unsafe { bindings::virtqueue_disable_cb(self.as_raw()) };
    }

    /// Enables callbacks for this queue.
    pub fn enable_cb(&self) -> bool {
        // SAFETY: `self.as_raw()` is a valid virtqueue pointer.
        unsafe { bindings::virtqueue_enable_cb(self.as_raw()) }
    }
}

// SAFETY: `virtio::Device` is a transparent wrapper of `struct virtio_device`.
// The offset is guaranteed to point to a valid device field inside `virtio::Device`.
unsafe impl<Ctx: device::DeviceContext> device::AsBusDevice<Ctx> for Device<Ctx> {
    const OFFSET: usize = offset_of!(bindings::virtio_device, dev);
}

// SAFETY: `Device` is a transparent wrapper of a type that doesn't depend on `Device`'s generic
// argument.
kernel::impl_device_context_deref!(unsafe { Device });
kernel::impl_device_context_into_aref!(Device);

// SAFETY: Instances of `Device` are always reference-counted.
unsafe impl AlwaysRefCounted for Device {
    fn inc_ref(&self) {
        // SAFETY: The existence of a shared reference guarantees that the refcount is non-zero.
        unsafe { bindings::get_device(self.as_ref().as_raw()) };
    }

    unsafe fn dec_ref(obj: NonNull<Self>) {
        // CAST: `Self` is a transparent wrapper of `bindings::virtio_device`.
        let vdev: *mut bindings::virtio_device = obj.cast().as_ptr();

        // SAFETY: By the type invariant of `Self`, `vdev` is a valid `struct virtio_device`.
        let dev = unsafe { addr_of_mut!((*vdev).dev) };

        // SAFETY: The safety requirements guarantee that the refcount is non-zero.
        unsafe { bindings::put_device(dev) }
    }
}

impl<Ctx: device::DeviceContext> AsRef<device::Device<Ctx>> for Device<Ctx> {
    fn as_ref(&self) -> &device::Device<Ctx> {
        // SAFETY: By the type invariant of `Self`, `self.as_raw()` is a valid pointer.
        let dev = unsafe { addr_of_mut!((*self.as_raw()).dev) };

        // SAFETY: `dev` points to the embedded valid `struct device`.
        unsafe { device::Device::from_raw(dev) }
    }
}

// SAFETY: A `Device` is always reference-counted and can be released from any thread.
unsafe impl Send for Device {}

// SAFETY: `Device` can be shared among threads because all methods are thread safe.
unsafe impl Sync for Device {}
