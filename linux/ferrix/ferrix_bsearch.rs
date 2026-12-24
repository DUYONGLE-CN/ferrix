// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/bsearch.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_BSEARCH` instead of the C wrapper.

use core::ffi::c_void;

use kernel::{bindings, prelude::*};

/// Binary search a sorted array.
#[no_mangle]
pub extern "C" fn bsearch(
    key: *const c_void,
    base: *const c_void,
    mut num: usize,
    size: usize,
    cmp: bindings::cmp_func_t,
) -> *mut c_void {
    unsafe {
        let cmp = match cmp {
            Some(f) => f,
            None => return core::ptr::null_mut(),
        };

        let mut base = base.cast::<u8>();
        while num > 0 {
            let pivot = base.add((num >> 1) * size);
            let result = cmp(key, pivot.cast());

            if result == 0 {
                return pivot.cast_mut().cast();
            }

            if result > 0 {
                base = pivot.add(size);
                num -= 1;
            }
            num >>= 1;
        }

        core::ptr::null_mut()
    }
}

#[kunit_tests(ferrix_bsearch)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    unsafe extern "C" fn cmp_i32(a: *const c_void, b: *const c_void) -> c_int {
        unsafe {
            let x = *(a as *const i32);
            let y = *(b as *const i32);
            if x < y {
                -1
            } else if x > y {
                1
            } else {
                0
            }
        }
    }

    #[test]
    fn bsearch_ints_found_and_missing() {
        unsafe {
            let arr = [1i32, 3, 5, 7, 9, 11, 13];
            let mut key = 7i32;
            let got = bsearch(
                &key as *const i32 as *const c_void,
                arr.as_ptr() as *const c_void,
                arr.len(),
                core::mem::size_of::<i32>(),
                Some(cmp_i32),
            );
            assert_eq!(got, arr.as_ptr().add(3) as *mut c_void);

            key = 4;
            let got = bsearch(
                &key as *const i32 as *const c_void,
                arr.as_ptr() as *const c_void,
                arr.len(),
                core::mem::size_of::<i32>(),
                Some(cmp_i32),
            );
            assert!(got.is_null());
        }
    }

    unsafe extern "C" fn cmp_i64(a: *const c_void, b: *const c_void) -> c_int {
        unsafe {
            let x = *(a as *const i64);
            let y = *(b as *const i64);
            if x < y {
                -1
            } else if x > y {
                1
            } else {
                0
            }
        }
    }

    #[test]
    fn bsearch_boundaries_and_empty() {
        unsafe {
            let arr = [2i64, 4, 6, 8];
            let mut key = 2i64;
            assert_eq!(
                bsearch(
                    &key as *const i64 as *const c_void,
                    arr.as_ptr() as *const c_void,
                    arr.len(),
                    core::mem::size_of::<i64>(),
                    Some(cmp_i64),
                ),
                arr.as_ptr() as *mut c_void
            );
            key = 8;
            assert_eq!(
                bsearch(
                    &key as *const i64 as *const c_void,
                    arr.as_ptr() as *const c_void,
                    arr.len(),
                    core::mem::size_of::<i64>(),
                    Some(cmp_i64),
                ),
                arr.as_ptr().add(3) as *mut c_void
            );
            assert!(bsearch(
                &key as *const i64 as *const c_void,
                arr.as_ptr() as *const c_void,
                0,
                core::mem::size_of::<i64>(),
                Some(cmp_i64),
            )
            .is_null());
        }
    }
}
