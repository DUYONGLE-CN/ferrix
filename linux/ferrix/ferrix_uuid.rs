// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/uuid.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_UUID`.

use core::ffi::c_void;

use kernel::{bindings, prelude::*};

/// Canonical all-zero GUID.
#[no_mangle]
pub static guid_null: bindings::guid_t = bindings::guid_t { b: [0; 16] };
/// Canonical all-zero UUID.
#[no_mangle]
pub static uuid_null: bindings::uuid_t = bindings::uuid_t { b: [0; 16] };
/// GUID byte reordering index used by `guid_parse()`.
#[no_mangle]
pub static guid_index: [u8; 16] = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];
/// UUID byte ordering index used by `uuid_parse()`.
#[no_mangle]
pub static uuid_index: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

#[inline]
fn is_xdigit(ch: u8) -> bool {
    ch.is_ascii_digit() || (b'a'..=b'f').contains(&ch) || (b'A'..=b'F').contains(&ch)
}

#[inline]
fn hex_to_bin(ch: u8) -> c_int {
    match ch {
        b'0'..=b'9' => (ch - b'0') as c_int,
        b'a'..=b'f' => (ch - b'a' + 10) as c_int,
        b'A'..=b'F' => (ch - b'A' + 10) as c_int,
        _ => -1,
    }
}

unsafe fn uuid_gen_common(b: *mut u8) {
    unsafe {
        bindings::get_random_bytes(b as *mut c_void, 16);
        *b.add(8) = (*b.add(8) & 0x3f) | 0x80;
    }
}

/// Generate a random UUID (version 4, DCE variant).
#[no_mangle]
pub extern "C" fn generate_random_uuid(uuid: *mut u8) {
    unsafe {
        bindings::get_random_bytes(uuid as *mut c_void, 16);
        *uuid.add(6) = (*uuid.add(6) & 0x0f) | 0x40;
        *uuid.add(8) = (*uuid.add(8) & 0x3f) | 0x80;
    }
}

/// Generate a random GUID (version 4, DCE variant).
#[no_mangle]
pub extern "C" fn generate_random_guid(guid: *mut u8) {
    unsafe {
        bindings::get_random_bytes(guid as *mut c_void, 16);
        *guid.add(7) = (*guid.add(7) & 0x0f) | 0x40;
        *guid.add(8) = (*guid.add(8) & 0x3f) | 0x80;
    }
}

/// Generate a GUID.
#[no_mangle]
pub extern "C" fn guid_gen(lu: *mut bindings::guid_t) {
    unsafe {
        let b = core::ptr::addr_of_mut!((*lu).b) as *mut u8;
        uuid_gen_common(b);
        *b.add(7) = (*b.add(7) & 0x0f) | 0x40;
    }
}

/// Generate a UUID.
#[no_mangle]
pub extern "C" fn uuid_gen(bu: *mut bindings::uuid_t) {
    unsafe {
        let b = core::ptr::addr_of_mut!((*bu).b) as *mut u8;
        uuid_gen_common(b);
        *b.add(6) = (*b.add(6) & 0x0f) | 0x40;
    }
}

/// Check whether a string has the canonical UUID textual format.
#[no_mangle]
pub extern "C" fn uuid_is_valid(uuid: *const c_char) -> bool {
    unsafe {
        for i in 0..bindings::UUID_STRING_LEN as usize {
            let ch = *uuid.add(i) as u8;
            if i == 8 || i == 13 || i == 18 || i == 23 {
                if ch != b'-' {
                    return false;
                }
            } else if !is_xdigit(ch) {
                return false;
            }
        }
        true
    }
}

unsafe fn uuid_parse_impl(
    uuid: *const c_char,
    b: *mut u8,
    ei: *const u8,
) -> c_int {
    unsafe {
        static SI: [u8; 16] = [0, 2, 4, 6, 9, 11, 14, 16, 19, 21, 24, 26, 28, 30, 32, 34];

        if !uuid_is_valid(uuid) {
            return -(bindings::EINVAL as c_int);
        }
        for i in 0..16 {
            let hi = hex_to_bin(*uuid.add(SI[i] as usize) as u8);
            let lo = hex_to_bin(*uuid.add(SI[i] as usize + 1) as u8);
            *b.add(*ei.add(i) as usize) = ((hi << 4) | lo) as u8;
        }
        0
    }
}

/// Parse a GUID from its canonical string form.
#[no_mangle]
pub extern "C" fn guid_parse(uuid: *const c_char, u: *mut bindings::guid_t) -> c_int {
    unsafe {
        uuid_parse_impl(
            uuid,
            core::ptr::addr_of_mut!((*u).b) as *mut u8,
            guid_index.as_ptr(),
        )
    }
}

/// Parse a UUID from its canonical string form.
#[no_mangle]
pub extern "C" fn uuid_parse(uuid: *const c_char, u: *mut bindings::uuid_t) -> c_int {
    unsafe {
        uuid_parse_impl(
            uuid,
            core::ptr::addr_of_mut!((*u).b) as *mut u8,
            uuid_index.as_ptr(),
        )
    }
}

#[kunit_tests(ferrix_uuid)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    #[test]
    fn uuid_validate_and_parse() {
        unsafe {
            let valid = c"12345678-1234-5678-9abc-def012345678";
            let invalid_dash = c"1234567x-1234-5678-9abc-def012345678";
            let invalid_hex = c"12345678-1234-567g-9abc-def012345678";

            assert!(uuid_is_valid(valid.as_ptr() as *const c_char));
            assert!(!uuid_is_valid(invalid_dash.as_ptr() as *const c_char));
            assert!(!uuid_is_valid(invalid_hex.as_ptr() as *const c_char));

            let mut u = bindings::uuid_t { b: [0; 16] };
            let mut g = bindings::guid_t { b: [0; 16] };
            assert_eq!(
                uuid_parse(valid.as_ptr() as *const c_char, &mut u),
                0
            );
            assert_eq!(
                u.b,
                [0x12, 0x34, 0x56, 0x78, 0x12, 0x34, 0x56, 0x78,
                 0x9a, 0xbc, 0xde, 0xf0, 0x12, 0x34, 0x56, 0x78]
            );
            assert_eq!(
                guid_parse(valid.as_ptr() as *const c_char, &mut g),
                0
            );
            assert_eq!(
                g.b,
                [0x78, 0x56, 0x34, 0x12, 0x34, 0x12, 0x78, 0x56,
                 0x9a, 0xbc, 0xde, 0xf0, 0x12, 0x34, 0x56, 0x78]
            );
            assert_eq!(
                uuid_parse(invalid_hex.as_ptr() as *const c_char, &mut u),
                -(bindings::EINVAL as c_int)
            );
        }
    }

    #[test]
    fn uuid_generate_and_null_values() {
        unsafe {
            assert!(guid_null.b.iter().all(|&b| b == 0));
            assert!(uuid_null.b.iter().all(|&b| b == 0));
            assert_eq!(
                guid_index,
                [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15]
            );
            assert_eq!(uuid_index, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);

            let mut raw = [0u8; 16];
            generate_random_uuid(raw.as_mut_ptr());
            assert_eq!(raw[6] & 0xf0, 0x40);
            assert_eq!(raw[8] & 0xc0, 0x80);

            raw = [0u8; 16];
            generate_random_guid(raw.as_mut_ptr());
            assert_eq!(raw[7] & 0xf0, 0x40);
            assert_eq!(raw[8] & 0xc0, 0x80);

            let mut u = bindings::uuid_t { b: [0; 16] };
            let mut g = bindings::guid_t { b: [0; 16] };
            uuid_gen(&mut u);
            guid_gen(&mut g);
            assert_eq!(u.b[6] & 0xf0, 0x40);
            assert_eq!(u.b[8] & 0xc0, 0x80);
            assert_eq!(g.b[7] & 0xf0, 0x40);
            assert_eq!(g.b[8] & 0xc0, 0x80);
        }
    }
}
