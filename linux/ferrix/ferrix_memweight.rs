// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `memweight()` from `lib/memweight.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_MEMWEIGHT` instead of the C implementation.

use core::ffi::c_void;

use kernel::prelude::*;

/// Count the total number of set bits in a memory area.
///
/// Mirrors `memweight()` in `lib/memweight.c`. This implementation walks
/// bytes, so it is alignment- and endianness-independent.
///
/// # Safety
///
/// `ptr` must be valid for reads of `bytes` bytes.
#[no_mangle]
pub unsafe extern "C" fn memweight(ptr: *const c_void, bytes: usize) -> usize {
    let base = ptr.cast::<u8>();
    let mut count = 0usize;
    let mut i = 0usize;

    while i < bytes {
        // SAFETY: The caller guarantees `ptr` is valid for `bytes` reads.
        let byte = unsafe { *base.add(i) };
        count += byte.count_ones() as usize;
        i += 1;
    }

    count
}

#[kunit_tests(ferrix_memweight)]
mod tests {
    use super::*;

    #[test]
    fn memweight_empty() {
        let data = [0xffu8; 4];
        assert_eq!(unsafe { memweight(core::ptr::null(), 0) }, 0);
        assert_eq!(unsafe { memweight(data.as_ptr().cast(), 0) }, 0);
    }

    #[test]
    fn memweight_known_bytes() {
        let data = [0x00u8, 0x01, 0x80, 0xff, 0x55, 0xaa];
        let expected: usize = data.iter().map(|b| b.count_ones() as usize).sum();

        assert_eq!(expected, 18);
        assert_eq!(unsafe { memweight(data.as_ptr().cast(), data.len()) }, expected);

        // Unaligned start should behave identically.
        assert_eq!(
            unsafe { memweight(data.as_ptr().add(1).cast(), data.len() - 1) },
            expected - data[0].count_ones() as usize
        );
    }
}
