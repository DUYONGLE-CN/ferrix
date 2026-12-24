// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/bitrev.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_BITREV` instead of the C table.

use kernel::prelude::kunit_tests;

const fn reverse_byte(mut v: u8) -> u8 {
    let mut out = 0u8;
    let mut i = 0;
    while i < 8 {
        out = (out << 1) | (v & 1);
        v >>= 1;
        i += 1;
    }
    out
}

/// Reversed-bit lookup table for one byte.
#[no_mangle]
pub static byte_rev_table: [u8; 256] = {
    let mut table = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        table[i] = reverse_byte(i as u8);
        i += 1;
    }
    table
};

#[kunit_tests(ferrix_bitrev)]
mod tests {
    use super::*;

    #[test]
    fn bitrev_known_values() {
        assert_eq!(byte_rev_table[0x00], 0x00);
        assert_eq!(byte_rev_table[0x01], 0x80);
        assert_eq!(byte_rev_table[0x80], 0x01);
        assert_eq!(byte_rev_table[0x12], 0x48);
        assert_eq!(byte_rev_table[0xaa], 0x55);
        assert_eq!(byte_rev_table[0xff], 0xff);
    }

    #[test]
    fn bitrev_roundtrip() {
        for v in 0u16..256 {
            let b = v as u8;
            assert_eq!(byte_rev_table[byte_rev_table[b as usize] as usize], b);
        }
    }
}
