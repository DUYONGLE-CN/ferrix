// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/memcat_p.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_MEMCAT_P`.

use core::ffi::c_void;

use kernel::{bindings, prelude::*};

/// Merge two NULL-terminated pointer arrays into a newly allocated array.
#[no_mangle]
pub extern "C" fn __memcat_p(
    a: *mut *mut c_void,
    b: *mut *mut c_void,
) -> *mut *mut c_void {
    unsafe {
        let mut nr = 0usize;
        let mut p = a;
        while !(*p).is_null() {
            nr += 1;
            p = p.add(1);
        }
        p = b;
        while !(*p).is_null() {
            nr += 1;
            p = p.add(1);
        }
        nr += 1;

        let bytes = match nr.checked_mul(core::mem::size_of::<*mut c_void>()) {
            Some(bytes) => bytes,
            None => return core::ptr::null_mut(),
        };
        let new = bindings::__kmalloc_noprof(
            bytes,
            bindings::GFP_KERNEL,
        ) as *mut *mut c_void;
        if new.is_null() {
            return core::ptr::null_mut();
        }

        let mut i = 0usize;
        p = a;
        while !(*p).is_null() {
            *new.add(i) = *p;
            i += 1;
            p = p.add(1);
        }
        p = b;
        while !(*p).is_null() {
            *new.add(i) = *p;
            i += 1;
            p = p.add(1);
        }
        *new.add(i) = core::ptr::null_mut();
        new
    }
}

#[kunit_tests(ferrix_memcat_p)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    #[test]
    fn memcat_p_merges_arrays() {
        unsafe {
            let p1 = 0x1000usize as *mut c_void;
            let p2 = 0x2000usize as *mut c_void;
            let p3 = 0x3000usize as *mut c_void;
            let p4 = 0x4000usize as *mut c_void;
            let mut a = [p1, p2, core::ptr::null_mut()];
            let mut b = [p3, p4, core::ptr::null_mut()];

            let out = __memcat_p(a.as_mut_ptr(), b.as_mut_ptr());
            assert!(!out.is_null());
            assert_eq!(*out.add(0), p1);
            assert_eq!(*out.add(1), p2);
            assert_eq!(*out.add(2), p3);
            assert_eq!(*out.add(3), p4);
            assert!((*out.add(4)).is_null());
            bindings::kfree(out as *const c_void);
        }
    }

    #[test]
    fn memcat_p_handles_empty_arrays() {
        unsafe {
            let p1 = 0x5000usize as *mut c_void;
            let mut empty = [core::ptr::null_mut::<c_void>()];
            let mut one = [p1, core::ptr::null_mut::<c_void>()];

            let out = __memcat_p(empty.as_mut_ptr(), one.as_mut_ptr());
            assert!(!out.is_null());
            assert_eq!(*out.add(0), p1);
            assert!((*out.add(1)).is_null());
            bindings::kfree(out as *const c_void);

            let out = __memcat_p(one.as_mut_ptr(), empty.as_mut_ptr());
            assert!(!out.is_null());
            assert_eq!(*out.add(0), p1);
            assert!((*out.add(1)).is_null());
            bindings::kfree(out as *const c_void);

            let out = __memcat_p(empty.as_mut_ptr(), empty.as_mut_ptr());
            assert!(!out.is_null());
            assert!((*out.add(0)).is_null());
            bindings::kfree(out as *const c_void);
        }
    }
}
