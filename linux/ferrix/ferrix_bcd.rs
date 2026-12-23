// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the BCD helpers from `lib/bcd.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_BCD` instead of the C implementation.

use kernel::prelude::*;

/// Convert a binary-coded decimal byte to its numeric value.
///
/// Mirrors `_bcd2bin()` in `lib/bcd.c`.
#[no_mangle]
pub extern "C" fn _bcd2bin(val: u8) -> u32 {
    let v = val as u32;
    (v & 0x0f) + (v >> 4) * 10
}

/// Convert a numeric value to a binary-coded decimal byte.
///
/// Mirrors `_bin2bcd()` in `lib/bcd.c`, including wrapping arithmetic.
#[no_mangle]
pub extern "C" fn _bin2bcd(val: u32) -> u8 {
    let t = val.wrapping_mul(103) >> 10;
    ((t << 4) | val.wrapping_sub(t.wrapping_mul(10))) as u8
}

#[kunit_tests(ferrix_bcd)]
mod tests {
    use super::*;

    #[test]
    fn bcd_known_values() {
        assert_eq!(_bcd2bin(0x00), 0);
        assert_eq!(_bcd2bin(0x09), 9);
        assert_eq!(_bcd2bin(0x10), 10);
        assert_eq!(_bcd2bin(0x59), 59);
        assert_eq!(_bcd2bin(0x99), 99);

        assert_eq!(_bin2bcd(0), 0x00);
        assert_eq!(_bin2bcd(9), 0x09);
        assert_eq!(_bin2bcd(10), 0x10);
        assert_eq!(_bin2bcd(59), 0x59);
        assert_eq!(_bin2bcd(99), 0x99);
    }

    #[test]
    fn bcd_roundtrip_0_to_99() {
        for value in 0u32..100 {
            assert_eq!(_bcd2bin(_bin2bcd(value)), value);
        }
    }
}
