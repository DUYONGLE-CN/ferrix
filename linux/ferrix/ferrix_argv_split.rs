// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/argv_split.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_ARGV_SPLIT` instead of the C
//! implementation.

use kernel::{bindings, prelude::*};

#[inline]
fn ctype_mask(c: u8) -> u8 {
    unsafe { *core::ptr::addr_of!(bindings::_ctype).cast::<u8>().add(c as usize) }
}

#[inline]
fn is_space(c: u8) -> bool {
    (ctype_mask(c) & 0x20) != 0
}

fn count_argc(str_: *const c_char) -> c_int {
    unsafe {
        let mut count: c_int = 0;
        let mut was_space = true;
        let mut p = str_.cast::<u8>();

        while *p != 0 {
            if is_space(*p) {
                was_space = true;
            } else if was_space {
                was_space = false;
                count += 1;
            }
            p = p.add(1);
        }

        count
    }
}

/// Free an argv array returned by `argv_split()`.
#[no_mangle]
pub extern "C" fn argv_free(argv: *mut *mut c_char) {
    unsafe {
        if argv.is_null() {
            return;
        }
        let base = argv.wrapping_sub(1);
        bindings::kfree((*base).cast());
        bindings::kfree(base.cast());
    }
}

/// Split a string at whitespace into a NULL-terminated argv array.
#[no_mangle]
pub extern "C" fn argv_split(
    gfp: bindings::gfp_t,
    str_: *const c_char,
    argcp: *mut c_int,
) -> *mut *mut c_char {
    unsafe {
        let argv_str = bindings::kstrndup(
            str_,
            (bindings::KMALLOC_MAX_SIZE as usize) - 1,
            gfp,
        );
        if argv_str.is_null() {
            return core::ptr::null_mut();
        }

        let argc = count_argc(argv_str);
        let bytes = match (argc as usize + 2).checked_mul(core::mem::size_of::<*mut c_char>()) {
            Some(bytes) => bytes,
            None => {
                bindings::kfree(argv_str.cast());
                return core::ptr::null_mut();
            }
        };
        let argv = bindings::__kmalloc_noprof(bytes, gfp) as *mut *mut c_char;
        if argv.is_null() {
            bindings::kfree(argv_str.cast());
            return core::ptr::null_mut();
        }

        *argv = argv_str;
        let argv_ret = argv.add(1);
        let mut arg = argv_ret;
        let mut p = argv_str.cast::<u8>();
        let mut was_space = true;

        while *p != 0 {
            if is_space(*p) {
                was_space = true;
                *p = 0;
            } else if was_space {
                was_space = false;
                *arg = p.cast();
                arg = arg.add(1);
            }
            p = p.add(1);
        }
        *arg = core::ptr::null_mut();

        if !argcp.is_null() {
            *argcp = argc;
        }
        argv_ret
    }
}

#[kunit_tests(ferrix_argv_split)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    unsafe fn assert_cstr(ptr: *const c_char, expected: &[u8]) {
        unsafe {
            let p = ptr.cast::<u8>();
            let mut i = 0usize;
            while i < expected.len() {
                assert_eq!(*p.add(i), expected[i]);
                i += 1;
            }
            assert_eq!(*p.add(expected.len()), 0);
        }
    }

    #[test]
    fn argv_split_basic() {
        unsafe {
            let mut argc: c_int = -1;
            let argv = argv_split(
                bindings::GFP_KERNEL,
                b"  foo bar  baz \0".as_ptr().cast(),
                &mut argc,
            );
            assert!(!argv.is_null());
            assert_eq!(argc, 3);
            assert_cstr(*argv, b"foo");
            assert_cstr(*argv.add(1), b"bar");
            assert_cstr(*argv.add(2), b"baz");
            assert!((*argv.add(3)).is_null());
            argv_free(argv);
        }
    }

    #[test]
    fn argv_split_empty_and_single() {
        unsafe {
            let mut argc: c_int = 99;
            let argv = argv_split(
                bindings::GFP_KERNEL,
                b"   \t\n  \0".as_ptr().cast(),
                &mut argc,
            );
            assert!(!argv.is_null());
            assert_eq!(argc, 0);
            assert!((*argv).is_null());
            argv_free(argv);

            let argv = argv_split(
                bindings::GFP_KERNEL,
                b"single\0".as_ptr().cast(),
                core::ptr::null_mut(),
            );
            assert!(!argv.is_null());
            assert_cstr(*argv, b"single");
            assert!((*argv.add(1)).is_null());
            argv_free(argv);
        }
    }
}
