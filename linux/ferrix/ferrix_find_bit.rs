// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/find_bit.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_FIND_BIT` instead of the C
//! implementation. The exported symbol names, prototypes and bit search
//! semantics follow the upstream helpers.

use kernel::{bindings, prelude::*};

const BITS: usize = usize::BITS as usize;

#[derive(Copy, Clone)]
enum FetchKind {
    A,
    NotA,
    AAndB,
    AAndNotB,
    AOrB,
    AAndBAndC,
    AAndBAndNotC,
}

#[inline]
fn bits_to_longs(bits: usize) -> usize {
    bits / BITS + usize::from(bits % BITS != 0)
}

#[inline]
fn last_word_mask(bits: usize) -> usize {
    let shift = 0usize.wrapping_sub(bits) & (BITS - 1);
    usize::MAX >> shift
}

#[inline]
fn first_word_mask(start: usize) -> usize {
    usize::MAX << (start & (BITS - 1))
}

#[inline]
fn fns(mut word: usize, mut n: usize) -> usize {
    loop {
        if word == 0 || n == 0 {
            break;
        }
        word &= word - 1;
        n -= 1;
    }
    if word != 0 {
        word.trailing_zeros() as usize
    } else {
        BITS
    }
}

#[inline]
unsafe fn fetch_word(
    kind: FetchKind,
    a1: *const c_ulong,
    a2: *const c_ulong,
    a3: *const c_ulong,
    idx: usize,
) -> usize {
    unsafe {
        match kind {
            FetchKind::A => *a1.add(idx),
            FetchKind::NotA => !*a1.add(idx),
            FetchKind::AAndB => *a1.add(idx) & *a2.add(idx),
            FetchKind::AAndNotB => *a1.add(idx) & !*a2.add(idx),
            FetchKind::AOrB => *a1.add(idx) | *a2.add(idx),
            FetchKind::AAndBAndC => *a1.add(idx) & *a2.add(idx) & *a3.add(idx),
            FetchKind::AAndBAndNotC => *a1.add(idx) & *a2.add(idx) & !*a3.add(idx),
        }
    }
}

unsafe fn find_first_impl(
    kind: FetchKind,
    swab: bool,
    a1: *const c_ulong,
    a2: *const c_ulong,
    a3: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    unsafe {
        let size = size as usize;
        let mut sz = size;
        let words = bits_to_longs(size);
        let mut idx = 0usize;

        while idx < words {
            let mut val = fetch_word(kind, a1, a2, a3, idx);
            if swab {
                val = val.swap_bytes();
            }
            if val != 0 {
                let pos = idx * BITS + val.trailing_zeros() as usize;
                if pos < sz {
                    sz = pos;
                }
                break;
            }
            idx += 1;
        }

        sz as c_ulong
    }
}

unsafe fn find_next_impl(
    kind: FetchKind,
    swab: bool,
    a1: *const c_ulong,
    a2: *const c_ulong,
    a3: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    unsafe {
        let size = nbits as usize;
        let start = start as usize;
        if start >= size {
            return size as c_ulong;
        }

        let mask = first_word_mask(start);
        let mut idx = start / BITS;
        let mut tmp = {
            let mut word = fetch_word(kind, a1, a2, a3, idx);
            if swab {
                word = word.swap_bytes();
            }
            word & mask
        };

        while tmp == 0 {
            if (idx + 1) * BITS >= size {
                return size as c_ulong;
            }
            idx += 1;
            let mut word = fetch_word(kind, a1, a2, a3, idx);
            if swab {
                word = word.swap_bytes();
            }
            tmp = word;
        }

        let pos = idx * BITS + tmp.trailing_zeros() as usize;
        if pos < size {
            pos as c_ulong
        } else {
            size as c_ulong
        }
    }
}

unsafe fn find_nth_impl(
    kind: FetchKind,
    a1: *const c_ulong,
    a2: *const c_ulong,
    a3: *const c_ulong,
    size: c_ulong,
    num: c_ulong,
) -> c_ulong {
    unsafe {
        let size = size as usize;
        let mut nr = num as usize;
        let mut idx = 0usize;
        let mut tmp: usize = 0;

        while (idx + 1) * BITS <= size {
            if idx * BITS + nr >= size {
                return size as c_ulong;
            }
            tmp = fetch_word(kind, a1, a2, a3, idx);
            let w = tmp.count_ones() as usize;
            if w > nr {
                return (idx * BITS + fns(tmp, nr)) as c_ulong;
            }
            nr -= w;
            idx += 1;
        }

        if size % BITS != 0 {
            tmp = fetch_word(kind, a1, a2, a3, idx) & last_word_mask(size);
        }

        (idx * BITS + fns(tmp, nr)) as c_ulong
    }
}

/// Find the first set bit.
#[no_mangle]
pub extern "C" fn _find_first_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    unsafe {
        find_first_impl(
            FetchKind::A,
            false,
            addr,
            core::ptr::null(),
            core::ptr::null(),
            size,
        )
    }
}

/// Find the first bit set in both bitmaps.
#[no_mangle]
pub extern "C" fn _find_first_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    unsafe {
        find_first_impl(
            FetchKind::AAndB,
            false,
            addr1,
            addr2,
            core::ptr::null(),
            size,
        )
    }
}

/// Find the first bit set in the first bitmap and clear in the second.
#[no_mangle]
pub extern "C" fn _find_first_andnot_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    unsafe {
        find_first_impl(
            FetchKind::AAndNotB,
            false,
            addr1,
            addr2,
            core::ptr::null(),
            size,
        )
    }
}

/// Find the first bit set in all three bitmaps.
#[no_mangle]
pub extern "C" fn _find_first_and_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    addr3: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    unsafe { find_first_impl(FetchKind::AAndBAndC, false, addr1, addr2, addr3, size) }
}

/// Find the first cleared bit.
#[no_mangle]
pub extern "C" fn _find_first_zero_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    unsafe {
        find_first_impl(
            FetchKind::NotA,
            false,
            addr,
            core::ptr::null(),
            core::ptr::null(),
            size,
        )
    }
}

/// Find the next set bit at or after start.
#[no_mangle]
pub extern "C" fn _find_next_bit(
    addr: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    unsafe {
        find_next_impl(
            FetchKind::A,
            false,
            addr,
            core::ptr::null(),
            core::ptr::null(),
            nbits,
            start,
        )
    }
}

/// Find the N-th set bit.
#[no_mangle]
pub extern "C" fn __find_nth_bit(
    addr: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    unsafe {
        find_nth_impl(
            FetchKind::A,
            addr,
            core::ptr::null(),
            core::ptr::null(),
            size,
            n,
        )
    }
}

/// Find the N-th bit set in both bitmaps.
#[no_mangle]
pub extern "C" fn __find_nth_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    unsafe {
        find_nth_impl(
            FetchKind::AAndB,
            addr1,
            addr2,
            core::ptr::null(),
            size,
            n,
        )
    }
}

/// Find the N-th bit set in the first two bitmaps and clear in the third.
#[no_mangle]
pub extern "C" fn __find_nth_and_andnot_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    addr3: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    unsafe { find_nth_impl(FetchKind::AAndBAndNotC, addr1, addr2, addr3, size, n) }
}

/// Find the next bit set in both bitmaps.
#[no_mangle]
pub extern "C" fn _find_next_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    unsafe {
        find_next_impl(
            FetchKind::AAndB,
            false,
            addr1,
            addr2,
            core::ptr::null(),
            nbits,
            start,
        )
    }
}

/// Find the next bit set in the first bitmap and clear in the second.
#[no_mangle]
pub extern "C" fn _find_next_andnot_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    unsafe {
        find_next_impl(
            FetchKind::AAndNotB,
            false,
            addr1,
            addr2,
            core::ptr::null(),
            nbits,
            start,
        )
    }
}

/// Find the next bit set in either bitmap.
#[no_mangle]
pub extern "C" fn _find_next_or_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    unsafe {
        find_next_impl(
            FetchKind::AOrB,
            false,
            addr1,
            addr2,
            core::ptr::null(),
            nbits,
            start,
        )
    }
}

/// Find the next cleared bit at or after start.
#[no_mangle]
pub extern "C" fn _find_next_zero_bit(
    addr: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    unsafe {
        find_next_impl(
            FetchKind::NotA,
            false,
            addr,
            core::ptr::null(),
            core::ptr::null(),
            nbits,
            start,
        )
    }
}

/// Find the last set bit.
#[no_mangle]
pub extern "C" fn _find_last_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    unsafe {
        let size = size as usize;
        if size == 0 {
            return 0;
        }

        let mut val = last_word_mask(size);
        let mut idx = (size - 1) / BITS;

        loop {
            val &= *addr.add(idx);
            if val != 0 {
                return (idx * BITS + (BITS - 1 - val.leading_zeros() as usize)) as c_ulong;
            }
            val = usize::MAX;
            if idx == 0 {
                break;
            }
            idx -= 1;
        }

        size as c_ulong
    }
}

/// Find the next 8-bit clump containing a set bit.
#[no_mangle]
pub extern "C" fn find_next_clump8(
    clump: *mut c_ulong,
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    unsafe {
        let mut off = _find_next_bit(addr, size, offset);
        if off == size {
            return size;
        }

        off &= !7;
        let word = *addr.add((off as usize) / BITS);
        let shift = (off as usize) % BITS;
        *clump = ((word >> shift) & 0xff) as c_ulong;
        off
    }
}

fn random_below(ceil: u32) -> u32 {
    if ceil <= 1 {
        return 0;
    }
    loop {
        let mult = ceil as u64 * {
            unsafe { bindings::get_random_u32() as u64 }
        };
        let low = mult as u32;
        let threshold = 0u32.wrapping_sub(ceil) % ceil;
        if low >= threshold {
            return (mult >> 32) as u32;
        }
    }
}

fn bitmap_weight_local(addr: *const c_ulong, size: usize) -> u32 {
    unsafe {
        let words = bits_to_longs(size);
        let mut w = 0u32;
        let mut idx = 0usize;
        while idx < words {
            let mut word = *addr.add(idx);
            if idx + 1 == words && size % BITS != 0 {
                word &= last_word_mask(size);
            }
            w += word.count_ones();
            idx += 1;
        }
        w
    }
}

/// Find a set bit at a random position.
#[no_mangle]
pub extern "C" fn find_random_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    let w = bitmap_weight_local(addr, size as usize);
    match w {
        0 => size,
        1 => _find_first_bit(addr, size),
        _ => {
            let n = random_below(w) as c_ulong;
            __find_nth_bit(addr, size, n)
        }
    }
}

#[cfg(target_endian = "big")]
/// Find the first cleared bit in an LE memory region (big-endian host).
#[no_mangle]
pub extern "C" fn _find_first_zero_bit_le(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    unsafe {
        find_first_impl(
            FetchKind::NotA,
            true,
            addr,
            core::ptr::null(),
            core::ptr::null(),
            size,
        )
    }
}

#[cfg(target_endian = "big")]
/// Find the next cleared bit in an LE memory region (big-endian host).
#[no_mangle]
pub extern "C" fn _find_next_zero_bit_le(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    unsafe {
        find_next_impl(
            FetchKind::NotA,
            true,
            addr,
            core::ptr::null(),
            core::ptr::null(),
            size,
            offset,
        )
    }
}

#[cfg(target_endian = "big")]
/// Find the next set bit in an LE memory region (big-endian host).
#[no_mangle]
pub extern "C" fn _find_next_bit_le(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    unsafe {
        find_next_impl(
            FetchKind::A,
            true,
            addr,
            core::ptr::null(),
            core::ptr::null(),
            size,
            offset,
        )
    }
}

#[kunit_tests(ferrix_find_bit)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    #[inline]
    unsafe fn set_bit(arr: *mut c_ulong, bit: usize) {
        unsafe {
            let p = arr.add(bit / BITS);
            *p |= 1usize << (bit % BITS);
        }
    }

    #[test]
    fn find_first_and_last_vectors() {
        unsafe {
            let mut a = [0usize; 3];
            let mut b = [0usize; 3];
            let mut c = [0usize; 3];

            for bit in [5usize, 64, 129] {
                set_bit(a.as_mut_ptr(), bit);
            }
            for bit in [5usize, 64, 129] {
                set_bit(b.as_mut_ptr(), bit);
            }
            for bit in [5usize, 129] {
                set_bit(c.as_mut_ptr(), bit);
            }

            assert_eq!(_find_first_bit(a.as_ptr(), 192), 5);
            assert_eq!(_find_first_zero_bit(a.as_ptr(), 192), 0);
            assert_eq!(_find_first_and_bit(a.as_ptr(), b.as_ptr(), 192), 5);
            assert_eq!(_find_first_and_and_bit(a.as_ptr(), b.as_ptr(), c.as_ptr(), 192), 5);
            assert_eq!(_find_first_andnot_bit(a.as_ptr(), c.as_ptr(), 192), 64);
            assert_eq!(_find_last_bit(a.as_ptr(), 192), 129);

            let none = [0usize; 3];
            assert_eq!(_find_first_bit(none.as_ptr(), 192), 192);
            assert_eq!(_find_last_bit(none.as_ptr(), 192), 192);
            assert_eq!(_find_first_zero_bit(none.as_ptr(), 192), 0);
            assert_eq!(_find_first_bit(core::ptr::null(), 0), 0);
            assert_eq!(_find_last_bit(core::ptr::null(), 0), 0);

            let mut tail = [0usize; 2];
            set_bit(tail.as_mut_ptr(), 74);
            assert_eq!(_find_first_bit(tail.as_ptr(), 70), 70);
            assert_eq!(_find_last_bit(tail.as_ptr(), 70), 70);
            assert_eq!(_find_next_bit(tail.as_ptr(), 70, 0), 70);
        }
    }

    #[test]
    fn find_next_vectors() {
        unsafe {
            let mut a = [0usize; 3];
            let mut b = [0usize; 3];
            let mut c = [0usize; 3];

            for bit in [0usize, 5, 63, 64, 127, 129] {
                set_bit(a.as_mut_ptr(), bit);
            }
            for bit in [5usize, 64, 65] {
                set_bit(b.as_mut_ptr(), bit);
            }
            for bit in [5usize, 64] {
                set_bit(c.as_mut_ptr(), bit);
            }

            assert_eq!(_find_next_bit(a.as_ptr(), 130, 0), 0);
            assert_eq!(_find_next_bit(a.as_ptr(), 130, 1), 5);
            assert_eq!(_find_next_bit(a.as_ptr(), 130, 6), 63);
            assert_eq!(_find_next_bit(a.as_ptr(), 130, 65), 127);
            assert_eq!(_find_next_bit(a.as_ptr(), 130, 130), 130);

            assert_eq!(_find_next_zero_bit(a.as_ptr(), 130, 0), 1);
            assert_eq!(_find_next_zero_bit(a.as_ptr(), 130, 64), 65);
            assert_eq!(_find_next_zero_bit(a.as_ptr(), 130, 129), 130);

            assert_eq!(_find_next_and_bit(a.as_ptr(), b.as_ptr(), 130, 0), 5);
            assert_eq!(_find_next_and_bit(a.as_ptr(), b.as_ptr(), 130, 6), 64);
            assert_eq!(_find_next_and_bit(a.as_ptr(), b.as_ptr(), 130, 65), 130);
            assert_eq!(_find_next_andnot_bit(a.as_ptr(), c.as_ptr(), 130, 1), 63);
            assert_eq!(_find_next_andnot_bit(a.as_ptr(), c.as_ptr(), 130, 64), 127);
            assert_eq!(_find_next_or_bit(a.as_ptr(), b.as_ptr(), 130, 66), 127);
        }
    }

    #[test]
    fn find_nth_and_clump() {
        unsafe {
            let mut a = [0usize; 3];
            let mut b = [0usize; 3];
            let mut c = [0usize; 3];

            for bit in [0usize, 5, 63, 64, 127, 129] {
                set_bit(a.as_mut_ptr(), bit);
            }
            for bit in [5usize, 64] {
                set_bit(b.as_mut_ptr(), bit);
            }
            for bit in [5usize] {
                set_bit(c.as_mut_ptr(), bit);
            }

            assert_eq!(__find_nth_bit(a.as_ptr(), 130, 0), 0);
            assert_eq!(__find_nth_bit(a.as_ptr(), 130, 1), 5);
            assert_eq!(__find_nth_bit(a.as_ptr(), 130, 2), 63);
            assert_eq!(__find_nth_bit(a.as_ptr(), 130, 3), 64);
            assert_eq!(__find_nth_bit(a.as_ptr(), 130, 4), 127);
            assert_eq!(__find_nth_bit(a.as_ptr(), 130, 5), 129);
            assert!(__find_nth_bit(a.as_ptr(), 130, 6) >= 130);
            assert_eq!(__find_nth_and_bit(a.as_ptr(), b.as_ptr(), 130, 0), 5);
            assert_eq!(__find_nth_and_bit(a.as_ptr(), b.as_ptr(), 130, 1), 64);
            assert!(__find_nth_and_bit(a.as_ptr(), b.as_ptr(), 130, 2) >= 130);
            assert_eq!(__find_nth_and_andnot_bit(a.as_ptr(), b.as_ptr(), c.as_ptr(), 130, 0), 64);

            let mut bits = [0usize; 3];
            set_bit(bits.as_mut_ptr(), 10);
            set_bit(bits.as_mut_ptr(), 12);
            set_bit(bits.as_mut_ptr(), 70);
            let mut clump = 0usize;
            assert_eq!(find_next_clump8(&mut clump, bits.as_ptr(), 130, 0), 8);
            assert_eq!(clump, 0x14);
            assert_eq!(find_next_clump8(&mut clump, bits.as_ptr(), 130, 16), 64);
            assert_eq!(clump, 0x40);
            assert_eq!(find_next_clump8(&mut clump, bits.as_ptr(), 130, 128), 130);
        }
    }

    #[test]
    fn find_random_and_tails() {
        unsafe {
            let mut zero = [0usize; 2];
            assert_eq!(find_random_bit(zero.as_ptr(), 100), 100);

            set_bit(zero.as_mut_ptr(), 37);
            assert_eq!(find_random_bit(zero.as_ptr(), 100), 37);

            let mut multi = [0usize; 2];
            for bit in [3usize, 17, 99] {
                set_bit(multi.as_mut_ptr(), bit);
            }
            for _ in 0..8 {
                let bit = find_random_bit(multi.as_ptr(), 100) as usize;
                assert!(bit == 3 || bit == 17 || bit == 99);
            }

            let mut a = [0usize; 2];
            set_bit(a.as_mut_ptr(), 65);
            assert_eq!(_find_first_bit(a.as_ptr(), 65), 65);
            assert_eq!(_find_last_bit(a.as_ptr(), 65), 65);
            assert_eq!(_find_next_bit(a.as_ptr(), 65, 0), 65);
            assert_eq!(_find_next_zero_bit(a.as_ptr(), 65, 0), 0);
        }
    }
}
