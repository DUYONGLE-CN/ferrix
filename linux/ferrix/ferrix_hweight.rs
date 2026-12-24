// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/hweight.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_HWEIGHT` instead of the generic C
//! software Hamming-weight helpers.

use kernel::prelude::*;

/// Hamming weight of a 32-bit word.
#[no_mangle]
pub extern "C" fn __sw_hweight32(w: c_uint) -> c_uint {
    w.count_ones()
}

/// Hamming weight of a 16-bit word.
#[no_mangle]
pub extern "C" fn __sw_hweight16(w: c_uint) -> c_uint {
    (w as u16).count_ones() as c_uint
}

/// Hamming weight of an 8-bit word.
#[no_mangle]
pub extern "C" fn __sw_hweight8(w: c_uint) -> c_uint {
    (w as u8).count_ones() as c_uint
}

/// Hamming weight of a 64-bit word.
#[no_mangle]
pub extern "C" fn __sw_hweight64(w: u64) -> c_ulong {
    w.count_ones() as c_ulong
}

#[kunit_tests(ferrix_hweight)]
mod tests {
    use super::*;

    #[test]
    fn hweight_byte_and_u16_masks() {
        for v in 0u16..256 {
            assert_eq!(__sw_hweight8(v as c_uint), (v as u8).count_ones() as c_uint);
        }
        assert_eq!(__sw_hweight8(0xffff_ff00), 0);
        assert_eq!(__sw_hweight16(0xffff_0000), 0);
        assert_eq!(__sw_hweight16(0xffff_ffff), 16);
    }

    #[test]
    fn hweight_32_64_values() {
        assert_eq!(__sw_hweight32(0), 0);
        assert_eq!(__sw_hweight32(0xffff_ffff), 32);
        assert_eq!(__sw_hweight32(0x5555_aaaa), 16);
        assert_eq!(__sw_hweight64(0), 0);
        assert_eq!(__sw_hweight64(u64::MAX), 64);
        assert_eq!(__sw_hweight64(0xffff_ffff_0000_0000), 32);
    }
}
