// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the `_ctype[]` table from `lib/ctype.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_CTYPE` instead of the C table.

use core::ffi::c_uchar;

use kernel::prelude::*;

const _U: u8 = 0x01;
const _L: u8 = 0x02;
const _D: u8 = 0x04;
const _C: u8 = 0x08;
const _P: u8 = 0x10;
const _S: u8 = 0x20;
const _X: u8 = 0x40;
const _SP: u8 = 0x80;

const fn classify(c: u8) -> u8 {
    let mut v = 0u8;

    if c <= 0x1f || c == 0x7f {
        v |= _C;
    }
    if (c >= 0x09 && c <= 0x0d) || c == 0x20 || c == 0xa0 {
        v |= _S;
    }
    if c == 0x20 || c == 0xa0 {
        v |= _SP;
    }
    if c >= 0x30 && c <= 0x39 {
        v |= _D;
    }
    if c >= 0x41 && c <= 0x5a {
        v |= _U;
    }
    if c >= 0x61 && c <= 0x7a {
        v |= _L;
    }
    if (c >= 0x41 && c <= 0x46) || (c >= 0x61 && c <= 0x66) {
        v |= _X;
    }
    if (c >= 0x21 && c <= 0x2f)
        || (c >= 0x3a && c <= 0x40)
        || (c >= 0x5b && c <= 0x60)
        || (c >= 0x7b && c <= 0x7e)
        || (c >= 0xa1 && c <= 0xbf)
        || c == 0xf7
    {
        v |= _P;
    }
    if c >= 0xc0 && c <= 0xde {
        v |= _U;
    }
    if c == 0xdf || (c >= 0xe0 && c <= 0xf6) || c >= 0xf8 {
        v |= _L;
    }

    v
}

/// Linux character classification table exported as `_ctype`.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static _ctype: [c_uchar; 256] = {
    let mut table = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        table[i] = classify(i as u8);
        i += 1;
    }
    table
};

#[kunit_tests(ferrix_ctype)]
mod tests {
    use super::*;

    #[test]
    fn ctype_ascii_classification() {
        for c in 0u8..0x80 {
            let m = _ctype[c as usize];
            let is_upper = (b'A'..=b'Z').contains(&c);
            let is_lower = (b'a'..=b'z').contains(&c);
            let is_digit = (b'0'..=b'9').contains(&c);
            let is_hex = (b'0'..=b'9').contains(&c)
                || (b'A'..=b'F').contains(&c)
                || (b'a'..=b'f').contains(&c);
            let is_white = c == b' ' || (0x09..=0x0d).contains(&c);
            let is_cntrl = c <= 0x1f || c == 0x7f;
            let is_punct = (0x21..=0x2f).contains(&c)
                || (0x3a..=0x40).contains(&c)
                || (0x5b..=0x60).contains(&c)
                || (0x7b..=0x7e).contains(&c);

            assert!(((m & _U) != 0) == is_upper);
            assert!(((m & _L) != 0) == is_lower);
            assert!(((m & _D) != 0) == is_digit);
            assert!(((m & _X) != 0) == (is_hex && !is_digit));
            assert!(((m & _S) != 0) == is_white);
            assert!(((m & _SP) != 0) == (c == b' '));
            assert!(((m & _C) != 0) == is_cntrl);
            assert!(((m & _P) != 0) == is_punct);
        }
    }

    #[test]
    fn ctype_high_bytes_and_common_values() {
        for c in 0x80u8..=0xff {
            let m = _ctype[c as usize];
            let expected = match c {
                0x80..=0x9f => 0u8,
                0xa0 => _S | _SP,
                0xa1..=0xbf => _P,
                0xc0..=0xde => _U,
                0xdf => _L,
                0xe0..=0xf6 => _L,
                0xf7 => _P,
                0xf8..=0xff => _L,
                _ => 0,
            };
            assert_eq!(m, expected);
        }

        assert_eq!(_ctype[b'0' as usize] & (_D | _X), _D);
        assert_eq!(_ctype[b'A' as usize] & (_U | _X), _U | _X);
        assert_eq!(_ctype[b'a' as usize] & (_L | _X), _L | _X);
        assert_eq!(_ctype[b' ' as usize], _S | _SP);
    }
}
