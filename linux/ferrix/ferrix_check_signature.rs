// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/check_signature.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_CHECK_SIGNATURE`.

use core::ffi::c_void;

use kernel::prelude::*;

unsafe extern "C" {
    fn rust_helper_ferrix_check_signature_readb(addr: *const c_void) -> u8;
}

/// Compare a byte signature at an MMIO address.
#[no_mangle]
pub extern "C" fn check_signature(
    io_addr: *const c_void,
    signature: *const u8,
    length: c_int,
) -> c_int {
    unsafe {
        let mut addr = io_addr;
        let mut sig = signature;
        let mut len = length;

        loop {
            let old = len;
            len = len.wrapping_sub(1);
            if old == 0 {
                break;
            }
            if rust_helper_ferrix_check_signature_readb(addr) != *sig {
                return 0;
            }
            addr = (addr as usize).wrapping_add(1) as *const c_void;
            sig = sig.add(1);
        }
        1
    }
}

#[kunit_tests(ferrix_check_signature)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    #[test]
    fn check_signature_match_and_mismatch() {
        unsafe {
            let data = [1u8, 2, 3, 4];
            let sig = [1u8, 2, 3, 4];
            assert_eq!(
                check_signature(
                    data.as_ptr() as *const c_void,
                    sig.as_ptr(),
                    sig.len() as c_int
                ),
                1
            );

            let bad = [1u8, 2, 9, 4];
            assert_eq!(
                check_signature(
                    data.as_ptr() as *const c_void,
                    bad.as_ptr(),
                    bad.len() as c_int
                ),
                0
            );

            let prefix = [1u8, 2, 3];
            assert_eq!(
                check_signature(
                    data.as_ptr() as *const c_void,
                    prefix.as_ptr(),
                    prefix.len() as c_int
                ),
                1
            );
        }
    }

    #[test]
    fn check_signature_zero_length_and_nul_bytes() {
        unsafe {
            let data = [0u8, 0xff, 0, 7];
            assert_eq!(
                check_signature(data.as_ptr() as *const c_void, data.as_ptr(), 0),
                1
            );
            assert_eq!(
                check_signature(
                    data.as_ptr() as *const c_void,
                    data.as_ptr(),
                    data.len() as c_int
                ),
                1
            );
            let bad = [0u8, 0xfe, 0, 7];
            assert_eq!(
                check_signature(
                    data.as_ptr() as *const c_void,
                    bad.as_ptr(),
                    bad.len() as c_int
                ),
                0
            );
        }
    }
}
