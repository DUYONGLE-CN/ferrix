// SPDX-License-Identifier: GPL-2.0-only

// Copyright (C) 2026 The FERRIX Authors
// Based on samples/rust/rust_misc_device.rs, Copyright (C) 2024 Google LLC.

//! FERRIX character device.
//!
//! Exposes `/dev/ferrix` as a misc device with:
//! - an in-memory per-open buffer supporting read/write;
//! - ioctls to read/set an i32 value and say hello.
//!
//! User-space ioctl numbers (see `scripts/baseline-init.c`):
//! - `FERRIX_IOC_HELLO = _IO('F', 0x80)`
//! - `FERRIX_IOC_GET   = _IOR('F', 0x81, int)`
//! - `FERRIX_IOC_SET   = _IOW('F', 0x82, int)`

use kernel::{
    device::Device,
    fs::{
        File,
        Kiocb, //
    },
    ioctl::{
        _IOC_SIZE,
        _IO,
        _IOR,
        _IOW, //
    },
    iov::{
        IovIterDest,
        IovIterSource, //
    },
    miscdevice::{
        MiscDevice,
        MiscDeviceOptions,
        MiscDeviceRegistration, //
    },
    new_mutex,
    prelude::*,
    sync::{
        aref::ARef,
        Mutex, //
    },
    uaccess::{
        UserSlice,
        UserSliceReader,
        UserSliceWriter, //
    },
};

const FERRIX_IOC_HELLO: u32 = _IO('F' as u32, 0x80);
const FERRIX_IOC_GET_VALUE: u32 = _IOR::<i32>('F' as u32, 0x81);
const FERRIX_IOC_SET_VALUE: u32 = _IOW::<i32>('F' as u32, 0x82);

module! {
    type: FerrixDevModule,
    name: "ferrix_dev",
    authors: ["The FERRIX Authors"],
    description: "FERRIX character device",
    license: "GPL",
}

#[pin_data]
struct FerrixDevModule {
    #[pin]
    _miscdev: MiscDeviceRegistration<FerrixDev>,
}

impl kernel::InPlaceModule for FerrixDevModule {
    fn init(_module: &'static ThisModule) -> impl PinInit<Self, Error> {
        pr_info!("FERRIX char device initialising\n");

        let options = MiscDeviceOptions { name: c"ferrix" };

        try_pin_init!(Self {
            // SAFETY: `_miscdev` is stored in `FerrixDevModule` and dropped when the module
            // is unloaded; `mem::forget()` is never called on it.
            _miscdev <- unsafe {
                MiscDeviceRegistration::register(options, try_pin_init!(FerrixDev {}))
            },
        })
    }
}

struct Inner {
    value: i32,
    buffer: KVVec<u8>,
}

/// Data shared by all open files for the device.
#[pin_data]
struct FerrixDev {}

/// Data stored per open file.
#[pin_data(PinnedDrop)]
struct FerrixDevFile {
    #[pin]
    inner: Mutex<Inner>,
    dev: ARef<Device>,
}

#[vtable]
impl MiscDevice for FerrixDev {
    type File = Pin<KBox<FerrixDevFile>>;

    fn open(_file: &File, misc: &MiscDeviceRegistration<Self>) -> Result<Self::File> {
        let dev = ARef::from(misc.device());

        KBox::try_pin_init(
            try_pin_init! {
                FerrixDevFile {
                    inner <- new_mutex!(Inner {
                        value: 0_i32,
                        buffer: KVVec::new(),
                    }),
                    dev: dev,
                }
            },
            GFP_KERNEL,
        )
    }

    fn read_iter(mut kiocb: Kiocb<'_, Self::File>, iov: &mut IovIterDest<'_>) -> Result<usize> {
        let me = kiocb.file();
        let inner = me.inner.lock();

        let read = iov.simple_read_from_buffer(kiocb.ki_pos_mut(), &inner.buffer)?;
        Ok(read)
    }

    fn write_iter(mut kiocb: Kiocb<'_, Self::File>, iov: &mut IovIterSource<'_>) -> Result<usize> {
        let me = kiocb.file();
        let mut inner = me.inner.lock();

        inner.buffer.clear();
        let len = iov.copy_from_iter_vec(&mut inner.buffer, GFP_KERNEL)?;
        *kiocb.ki_pos_mut() = 0;

        Ok(len)
    }

    fn ioctl(me: Pin<&FerrixDevFile>, _file: &File, cmd: u32, arg: usize) -> Result<isize> {
        let arg = UserPtr::from_addr(arg);
        let size = _IOC_SIZE(cmd);

        match cmd {
            FERRIX_IOC_GET_VALUE => me.get_value(UserSlice::new(arg, size).writer())?,
            FERRIX_IOC_SET_VALUE => me.set_value(UserSlice::new(arg, size).reader())?,
            FERRIX_IOC_HELLO => me.hello()?,
            _ => {
                dev_err!(me.dev, "FERRIX: unknown ioctl {:#x}\n", cmd);
                return Err(ENOTTY);
            }
        };

        Ok(0)
    }
}

#[pinned_drop]
impl PinnedDrop for FerrixDevFile {
    fn drop(self: Pin<&mut Self>) {
        dev_info!(self.dev, "FERRIX: device closed\n");
    }
}

impl FerrixDevFile {
    fn set_value(&self, mut reader: UserSliceReader) -> Result<isize> {
        let new_value = reader.read::<i32>()?;
        let mut guard = self.inner.lock();

        dev_info!(self.dev, "FERRIX: set value {}\n", new_value);
        guard.value = new_value;
        Ok(0)
    }

    fn get_value(&self, mut writer: UserSliceWriter) -> Result<isize> {
        let value = {
            let guard = self.inner.lock();
            guard.value
        };

        writer.write::<i32>(&value)?;
        Ok(0)
    }

    fn hello(&self) -> Result<isize> {
        dev_info!(self.dev, "FERRIX: hello from /dev/ferrix\n");
        Ok(0)
    }
}
