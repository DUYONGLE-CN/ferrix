// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/bitmap.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_BITMAP` instead of the C
//! implementation. The exported symbol names, prototypes and observable
//! behavior follow the upstream C helpers.

use kernel::{bindings, prelude::*};

const BITS: usize = usize::BITS as usize;

#[inline]
fn bits_to_longs(bits: usize) -> usize {
    bits / BITS + usize::from(bits % BITS != 0)
}

#[inline]
fn last_word_mask(bits: u32) -> usize {
    let shift = 0usize.wrapping_sub(bits as usize) & (BITS - 1);
    usize::MAX >> shift
}

#[inline]
fn first_word_mask(start: u32) -> usize {
    usize::MAX << (start as usize & (BITS - 1))
}

#[inline]
unsafe fn test_bit_raw(map: *const usize, bit: usize) -> bool {
    unsafe { ((*map.add(bit / BITS)) >> (bit % BITS)) & 1 != 0 }
}

#[inline]
unsafe fn set_bit_raw(map: *mut usize, bit: usize) {
    unsafe {
        let p = map.add(bit / BITS);
        *p |= 1usize << (bit % BITS);
    }
}

#[inline]
unsafe fn clear_bit_raw(map: *mut usize, bit: usize) {
    unsafe {
        let p = map.add(bit / BITS);
        *p &= !(1usize << (bit % BITS));
    }
}

#[inline]
unsafe fn find_next_bit_ptr(
    addr: *const usize,
    size: usize,
    offset: usize,
    want_zero: bool,
) -> usize {
    unsafe {
        if offset >= size {
            return size;
        }

        let mut idx = offset / BITS;
        let mut bit = offset % BITS;
        let last_idx = (size - 1) / BITS;

        loop {
            let mut word = *addr.add(idx);
            if want_zero {
                word = !word;
            }
            if idx == last_idx {
                let valid = size - idx * BITS;
                if valid < BITS {
                    word &= (1usize << valid) - 1;
                }
            }
            word &= usize::MAX << bit;
            if word != 0 {
                return idx * BITS + word.trailing_zeros() as usize;
            }
            if idx >= last_idx {
                return size;
            }
            idx += 1;
            bit = 0;
        }
    }
}

#[inline]
unsafe fn find_next_set_bit_ptr(addr: *const usize, size: usize, offset: usize) -> usize {
    unsafe { find_next_bit_ptr(addr, size, offset, false) }
}

#[inline]
unsafe fn find_next_zero_bit_ptr(addr: *const usize, size: usize, offset: usize) -> usize {
    unsafe { find_next_bit_ptr(addr, size, offset, true) }
}

unsafe fn find_last_bit_ptr(addr: *const usize, size: usize) -> usize {
    unsafe {
        if size == 0 {
            return 0;
        }

        let last_idx = (size - 1) / BITS;
        let bound = size - last_idx * BITS;
        let mut idx = last_idx;

        loop {
            let mut word = *addr.add(idx);
            if idx == last_idx && bound < BITS {
                word &= (1usize << bound) - 1;
            }
            if word != 0 {
                return idx * BITS + (BITS - 1 - word.leading_zeros() as usize);
            }
            if idx == 0 {
                return size;
            }
            idx -= 1;
        }
    }
}

unsafe fn find_nth_bit_ptr(addr: *const usize, size: usize, n: usize) -> usize {
    unsafe {
        if n >= size {
            return size;
        }

        let words = bits_to_longs(size);
        let mut remaining = n;
        let mut idx = 0usize;

        while idx < words {
            let mut word = *addr.add(idx);
            if idx + 1 == words {
                let valid = size - idx * BITS;
                if valid < BITS {
                    word &= (1usize << valid) - 1;
                }
            }

            let count = word.count_ones() as usize;
            if remaining < count {
                let mut w = word;
                let mut skip = 0usize;
                while skip < remaining {
                    w &= w - 1;
                    skip += 1;
                }
                return idx * BITS + w.trailing_zeros() as usize;
            }

            remaining -= count;
            idx += 1;
        }

        size
    }
}

#[inline]
unsafe fn zero_words(dst: *mut usize, count: usize) {
    unsafe {
        let mut i = 0usize;
        while i < count {
            *dst.add(i) = 0;
            i += 1;
        }
    }
}

#[inline]
fn kmalloc_bytes(size: usize, flags: bindings::gfp_t) -> *mut c_void {
    unsafe { bindings::__kmalloc_noprof(size, flags) }
}

#[inline]
fn kmalloc_node_bytes(size: usize, flags: bindings::gfp_t, node: c_int) -> *mut c_void {
    unsafe { bindings::__kmalloc_node_noprof(size, flags, node) }
}

/// Return whether two bitmaps are equal.
#[no_mangle]
pub extern "C" fn __bitmap_equal(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits as usize / BITS;
        let mut k = 0usize;
        while k < lim {
            if *bitmap1.add(k) != *bitmap2.add(k) {
                return false;
            }
            k += 1;
        }

        if bits as usize % BITS != 0
            && ((*bitmap1.add(k) ^ *bitmap2.add(k)) & last_word_mask(bits)) != 0
        {
            return false;
        }
        true
    }
}

/// Return whether `(bitmap1 | bitmap2) == bitmap3`.
#[no_mangle]
pub extern "C" fn __bitmap_or_equal(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bitmap3: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits as usize / BITS;
        let mut k = 0usize;
        while k < lim {
            if (*bitmap1.add(k) | *bitmap2.add(k)) != *bitmap3.add(k) {
                return false;
            }
            k += 1;
        }

        if bits as usize % BITS == 0 {
            return true;
        }
        let tmp = (*bitmap1.add(k) | *bitmap2.add(k)) ^ *bitmap3.add(k);
        (tmp & last_word_mask(bits)) == 0
    }
}

/// Complement a bitmap.
#[no_mangle]
pub extern "C" fn __bitmap_complement(
    dst: *mut c_ulong,
    src: *const c_ulong,
    bits: c_uint,
) {
    unsafe {
        let lim = bits_to_longs(bits as usize);
        let mut k = 0usize;
        while k < lim {
            *dst.add(k) = !*src.add(k);
            k += 1;
        }
    }
}

/// Logical right shift of a bitmap.
#[no_mangle]
pub extern "C" fn __bitmap_shift_right(
    dst: *mut c_ulong,
    src: *const c_ulong,
    shift: c_uint,
    nbits: c_uint,
) {
    unsafe {
        let lim = bits_to_longs(nbits as usize);
        let off = shift as usize / BITS;
        let rem = shift as usize % BITS;
        let mask = last_word_mask(nbits);
        let mut k = 0usize;

        while off + k < lim {
            let upper = if rem == 0 || off + k + 1 >= lim {
                0usize
            } else {
                let mut u = *src.add(off + k + 1);
                if off + k + 1 == lim - 1 {
                    u &= mask;
                }
                u << (BITS - rem)
            };

            let mut lower = *src.add(off + k);
            if off + k == lim - 1 {
                lower &= mask;
            }
            lower >>= rem;
            *dst.add(k) = lower | upper;
            k += 1;
        }

        if off != 0 {
            let start = lim - off;
            let mut i = start;
            while i < lim {
                *dst.add(i) = 0;
                i += 1;
            }
        }
    }
}

/// Logical left shift of a bitmap.
#[no_mangle]
pub extern "C" fn __bitmap_shift_left(
    dst: *mut c_ulong,
    src: *const c_ulong,
    shift: c_uint,
    nbits: c_uint,
) {
    unsafe {
        let lim = bits_to_longs(nbits as usize);
        if lim == 0 {
            return;
        }
        let off = shift as usize / BITS;
        let rem = shift as usize % BITS;
        let mut k = lim as isize - off as isize - 1;

        while k >= 0 {
            let idx = k as usize;
            let lower = if rem != 0 && idx > 0 {
                *src.add(idx - 1) >> (BITS - rem)
            } else {
                0
            };
            let upper = *src.add(idx) << rem;
            *dst.add(idx + off) = lower | upper;
            k -= 1;
        }

        if off != 0 {
            zero_words(dst, off);
        }
    }
}

/// Remove a bit range from a bitmap and right-shift the remaining bits.
#[no_mangle]
pub extern "C" fn bitmap_cut(
    dst: *mut c_ulong,
    src: *const c_ulong,
    first: c_uint,
    mut cut: c_uint,
    nbits: c_uint,
) {
    unsafe {
        let len = bits_to_longs(nbits as usize);
        let mut keep = 0usize;
        let first_idx = first as usize / BITS;
        let first_rem = first as usize % BITS;

        if first_rem != 0 {
            keep = *src.add(first_idx) & (usize::MAX >> (BITS - first_rem));
        }

        core::ptr::copy(src, dst, len);

        while cut != 0 {
            cut -= 1;
            let mut i = first_idx;
            while i < len {
                let carry = if i + 1 < len {
                    *dst.add(i + 1) & 1
                } else {
                    0
                };
                *dst.add(i) = (*dst.add(i) >> 1) | (carry << (BITS - 1));
                i += 1;
            }
        }

        *dst.add(first_idx) &= usize::MAX << first_rem;
        *dst.add(first_idx) |= keep;
    }
}

/// Compute `dst = bitmap1 & bitmap2`, returning whether the result is non-zero.
#[no_mangle]
pub extern "C" fn __bitmap_and(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits as usize / BITS;
        let mut result = 0usize;
        let mut k = 0usize;
        while k < lim {
            let v = *bitmap1.add(k) & *bitmap2.add(k);
            *dst.add(k) = v;
            result |= v;
            k += 1;
        }
        if bits as usize % BITS != 0 {
            let v = *bitmap1.add(k) & *bitmap2.add(k) & last_word_mask(bits);
            *dst.add(k) = v;
            result |= v;
        }
        result != 0
    }
}

/// Compute `dst = bitmap1 | bitmap2`.
#[no_mangle]
pub extern "C" fn __bitmap_or(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) {
    unsafe {
        let nr = bits_to_longs(bits as usize);
        let mut k = 0usize;
        while k < nr {
            *dst.add(k) = *bitmap1.add(k) | *bitmap2.add(k);
            k += 1;
        }
    }
}

/// Compute `dst = bitmap1 ^ bitmap2`.
#[no_mangle]
pub extern "C" fn __bitmap_xor(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) {
    unsafe {
        let nr = bits_to_longs(bits as usize);
        let mut k = 0usize;
        while k < nr {
            *dst.add(k) = *bitmap1.add(k) ^ *bitmap2.add(k);
            k += 1;
        }
    }
}

/// Compute `dst = bitmap1 & ~bitmap2`, returning whether the result is non-zero.
#[no_mangle]
pub extern "C" fn __bitmap_andnot(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits as usize / BITS;
        let mut result = 0usize;
        let mut k = 0usize;
        while k < lim {
            let v = *bitmap1.add(k) & !*bitmap2.add(k);
            *dst.add(k) = v;
            result |= v;
            k += 1;
        }
        if bits as usize % BITS != 0 {
            let v = *bitmap1.add(k) & !*bitmap2.add(k) & last_word_mask(bits);
            *dst.add(k) = v;
            result |= v;
        }
        result != 0
    }
}

/// Replace bits in `old` selected by `mask` with bits from `new`.
#[no_mangle]
pub extern "C" fn __bitmap_replace(
    dst: *mut c_ulong,
    old: *const c_ulong,
    new: *const c_ulong,
    mask: *const c_ulong,
    nbits: c_uint,
) {
    unsafe {
        let nr = bits_to_longs(nbits as usize);
        let mut k = 0usize;
        while k < nr {
            *dst.add(k) = (*old.add(k) & !*mask.add(k)) | (*new.add(k) & *mask.add(k));
            k += 1;
        }
    }
}

/// Return whether two bitmaps have any bit set in common.
#[no_mangle]
pub extern "C" fn __bitmap_intersects(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits as usize / BITS;
        let mut k = 0usize;
        while k < lim {
            if (*bitmap1.add(k) & *bitmap2.add(k)) != 0 {
                return true;
            }
            k += 1;
        }
        if bits as usize % BITS != 0
            && ((*bitmap1.add(k) & *bitmap2.add(k)) & last_word_mask(bits)) != 0
        {
            return true;
        }
        false
    }
}

/// Return whether three bitmaps have any bit set in all three.
#[no_mangle]
pub extern "C" fn __bitmap_intersects_and(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bitmap3: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits as usize / BITS;
        let mut k = 0usize;
        while k < lim {
            if (*bitmap1.add(k) & *bitmap2.add(k) & *bitmap3.add(k)) != 0 {
                return true;
            }
            k += 1;
        }
        if bits as usize % BITS != 0
            && ((*bitmap1.add(k) & *bitmap2.add(k) & *bitmap3.add(k)) & last_word_mask(bits)) != 0
        {
            return true;
        }
        false
    }
}

/// Return whether `bitmap1` is a subset of `bitmap2`.
#[no_mangle]
pub extern "C" fn __bitmap_subset(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits as usize / BITS;
        let mut k = 0usize;
        while k < lim {
            if (*bitmap1.add(k) & !*bitmap2.add(k)) != 0 {
                return false;
            }
            k += 1;
        }
        if bits as usize % BITS != 0
            && ((*bitmap1.add(k) & !*bitmap2.add(k)) & last_word_mask(bits)) != 0
        {
            return false;
        }
        true
    }
}

#[inline]
unsafe fn bitmap_weight_impl(bitmap: *const c_ulong, bits: c_uint) -> c_uint {
    unsafe {
        let lim = bits as usize / BITS;
        let mut w: c_uint = 0;
        let mut idx = 0usize;
        while idx < lim {
            w += (*bitmap.add(idx)).count_ones();
            idx += 1;
        }
        if bits as usize % BITS != 0 {
            w += ((*bitmap.add(idx)) & last_word_mask(bits)).count_ones();
        }
        w
    }
}

/// Return the Hamming weight of a bitmap.
#[no_mangle]
pub extern "C" fn __bitmap_weight(bitmap: *const c_ulong, bits: c_uint) -> c_uint {
    unsafe { bitmap_weight_impl(bitmap, bits) }
}

/// Return the Hamming weight of `bitmap1 & bitmap2`.
#[no_mangle]
pub extern "C" fn __bitmap_weight_and(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> c_uint {
    unsafe {
        let lim = bits as usize / BITS;
        let mut w: c_uint = 0;
        let mut idx = 0usize;
        while idx < lim {
            w += (*bitmap1.add(idx) & *bitmap2.add(idx)).count_ones();
            idx += 1;
        }
        if bits as usize % BITS != 0 {
            w += ((*bitmap1.add(idx) & *bitmap2.add(idx)) & last_word_mask(bits)).count_ones();
        }
        w
    }
}

/// Return the Hamming weight of `bitmap1 & ~bitmap2`.
#[no_mangle]
pub extern "C" fn __bitmap_weight_andnot(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> c_uint {
    unsafe {
        let lim = bits as usize / BITS;
        let mut w: c_uint = 0;
        let mut idx = 0usize;
        while idx < lim {
            w += (*bitmap1.add(idx) & !*bitmap2.add(idx)).count_ones();
            idx += 1;
        }
        if bits as usize % BITS != 0 {
            w +=
                ((*bitmap1.add(idx) & !*bitmap2.add(idx)) & last_word_mask(bits)).count_ones();
        }
        w
    }
}

/// Compute `dst = bitmap1 | bitmap2` and return its Hamming weight.
#[no_mangle]
pub extern "C" fn __bitmap_weighted_or(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> c_uint {
    unsafe {
        let lim = bits as usize / BITS;
        let mut w: c_uint = 0;
        let mut idx = 0usize;
        while idx < lim {
            let v = *bitmap1.add(idx) | *bitmap2.add(idx);
            *dst.add(idx) = v;
            w += v.count_ones();
            idx += 1;
        }
        if bits as usize % BITS != 0 {
            let v = *bitmap1.add(idx) | *bitmap2.add(idx);
            *dst.add(idx) = v;
            w += (v & last_word_mask(bits)).count_ones();
        }
        w
    }
}

/// Compute `dst = bitmap1 ^ bitmap2` and return its Hamming weight.
#[no_mangle]
pub extern "C" fn __bitmap_weighted_xor(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> c_uint {
    unsafe {
        let lim = bits as usize / BITS;
        let mut w: c_uint = 0;
        let mut idx = 0usize;
        while idx < lim {
            let v = *bitmap1.add(idx) ^ *bitmap2.add(idx);
            *dst.add(idx) = v;
            w += v.count_ones();
            idx += 1;
        }
        if bits as usize % BITS != 0 {
            let v = *bitmap1.add(idx) ^ *bitmap2.add(idx);
            *dst.add(idx) = v;
            w += (v & last_word_mask(bits)).count_ones();
        }
        w
    }
}

/// Set a contiguous bit range in a bitmap.
#[no_mangle]
pub extern "C" fn __bitmap_set(map: *mut c_ulong, start: c_uint, mut len: c_int) {
    unsafe {
        let mut p = map.add(start as usize / BITS);
        let size = start.wrapping_add(len as c_uint);
        let mut bits_to_set = (BITS - (start as usize % BITS)) as c_int;
        let mut mask_to_set = first_word_mask(start);

        while len >= bits_to_set {
            *p |= mask_to_set;
            len -= bits_to_set;
            bits_to_set = BITS as c_int;
            mask_to_set = usize::MAX;
            p = p.add(1);
        }
        if len != 0 {
            mask_to_set &= last_word_mask(size);
            *p |= mask_to_set;
        }
    }
}

/// Clear a contiguous bit range in a bitmap.
#[no_mangle]
pub extern "C" fn __bitmap_clear(map: *mut c_ulong, start: c_uint, mut len: c_int) {
    unsafe {
        let mut p = map.add(start as usize / BITS);
        let size = start.wrapping_add(len as c_uint);
        let mut bits_to_clear = (BITS - (start as usize % BITS)) as c_int;
        let mut mask_to_clear = first_word_mask(start);

        while len >= bits_to_clear {
            *p &= !mask_to_clear;
            len -= bits_to_clear;
            bits_to_clear = BITS as c_int;
            mask_to_clear = usize::MAX;
            p = p.add(1);
        }
        if len != 0 {
            mask_to_clear &= last_word_mask(size);
            *p &= !mask_to_clear;
        }
    }
}

/// Find a contiguous aligned zero area in a bitmap.
#[no_mangle]
pub extern "C" fn bitmap_find_next_zero_area_off(
    map: *mut c_ulong,
    size: c_ulong,
    start: c_ulong,
    nr: c_uint,
    align_mask: c_ulong,
    align_offset: c_ulong,
) -> c_ulong {
    unsafe {
        let mut bit = start;

        loop {
            bit = find_next_zero_bit_ptr(map, size as usize, bit as usize) as c_ulong;
            if bit >= size {
                break;
            }

            let cand = bit
                .wrapping_add(align_offset)
                .wrapping_add(align_mask)
                & !align_mask;
            let start = cand.wrapping_sub(align_offset);
            let end = start.wrapping_add(nr as c_ulong);
            if end > size {
                break;
            }

            let off = start & !((BITS as c_ulong) - 1);
            let i = find_last_bit_ptr(map.add((start / BITS as c_ulong) as usize), (end - off) as usize)
                .wrapping_add(off as usize) as c_ulong;
            if i >= end || i < start {
                return start;
            }

            bit = i.wrapping_add(1);
        }

        size
    }
}

#[inline]
fn bitmap_pos_to_ord(buf: *const c_ulong, pos: c_uint, nbits: c_uint) -> c_int {
    unsafe {
        if pos >= nbits || !test_bit_raw(buf, pos as usize) {
            return -1;
        }
        bitmap_weight_impl(buf, pos) as c_int
    }
}

/// Remap a bitmap according to old/new bitmaps.
#[no_mangle]
pub extern "C" fn bitmap_remap(
    dst: *mut c_ulong,
    src: *const c_ulong,
    old: *const c_ulong,
    new: *const c_ulong,
    nbits: c_uint,
) {
    unsafe {
        if dst as *const c_ulong == src {
            return;
        }
        zero_words(dst, bits_to_longs(nbits as usize));

        let w = bitmap_weight_impl(new, nbits);
        let mut oldbit: c_uint = 0;
        loop {
            let found =
                find_next_set_bit_ptr(src, nbits as usize, oldbit as usize) as c_uint;
            if found >= nbits {
                break;
            }
            oldbit = found;

            let n = bitmap_pos_to_ord(old, oldbit, nbits);
            if n < 0 || w == 0 {
                set_bit_raw(dst, oldbit as usize);
            } else {
                let target = find_nth_bit_ptr(
                    new,
                    nbits as usize,
                    ((n as c_uint) % w) as usize,
                );
                set_bit_raw(dst, target);
            }

            oldbit = oldbit.wrapping_add(1);
        }
    }
}

/// Remap one bit position according to old/new bitmaps.
#[no_mangle]
pub extern "C" fn bitmap_bitremap(
    oldbit: c_int,
    old: *const c_ulong,
    new: *const c_ulong,
    bits: c_int,
) -> c_int {
    unsafe {
        let w = bitmap_weight_impl(new, bits as c_uint) as c_int;
        let n = bitmap_pos_to_ord(old, oldbit as c_uint, bits as c_uint);
        if n < 0 || w == 0 {
            oldbit
        } else {
            find_nth_bit_ptr(new, bits as usize, (n % w) as usize) as c_int
        }
    }
}

/// Translate a bitmap relative to another bitmap.
#[no_mangle]
pub extern "C" fn bitmap_onto(
    dst: *mut c_ulong,
    orig: *const c_ulong,
    relmap: *const c_ulong,
    bits: c_uint,
) {
    unsafe {
        if dst as *const c_ulong == orig {
            return;
        }
        zero_words(dst, bits_to_longs(bits as usize));

        let mut m: c_uint = 0;
        let mut n: c_uint = 0;
        loop {
            let found =
                find_next_set_bit_ptr(relmap, bits as usize, n as usize) as c_uint;
            if found >= bits {
                break;
            }
            n = found;
            if test_bit_raw(orig, m as usize) {
                set_bit_raw(dst, n as usize);
            }
            m = m.wrapping_add(1);
            n = n.wrapping_add(1);
        }
    }
}

/// Fold a larger bitmap into a smaller one modulo `sz`.
#[no_mangle]
pub extern "C" fn bitmap_fold(
    dst: *mut c_ulong,
    orig: *const c_ulong,
    sz: c_uint,
    nbits: c_uint,
) {
    unsafe {
        if dst as *const c_ulong == orig {
            return;
        }
        zero_words(dst, bits_to_longs(nbits as usize));

        let mut oldbit: c_uint = 0;
        loop {
            let found =
                find_next_set_bit_ptr(orig, nbits as usize, oldbit as usize) as c_uint;
            if found >= nbits {
                break;
            }
            oldbit = found;
            set_bit_raw(dst, (oldbit % sz) as usize);
            oldbit = oldbit.wrapping_add(1);
        }
    }
}

/// Allocate a bitmap with `nbits` bits.
#[no_mangle]
pub extern "C" fn bitmap_alloc(nbits: c_uint, flags: bindings::gfp_t) -> *mut c_ulong {
    let longs = bits_to_longs(nbits as usize);
    let bytes = match longs.checked_mul(core::mem::size_of::<c_ulong>()) {
        Some(bytes) => bytes,
        None => return core::ptr::null_mut(),
    };
    kmalloc_bytes(bytes, flags) as *mut c_ulong
}

/// Allocate a zeroed bitmap with `nbits` bits.
#[no_mangle]
pub extern "C" fn bitmap_zalloc(nbits: c_uint, flags: bindings::gfp_t) -> *mut c_ulong {
    bitmap_alloc(nbits, flags | bindings::__GFP_ZERO)
}

/// Allocate a bitmap on a specific NUMA node.
#[no_mangle]
pub extern "C" fn bitmap_alloc_node(
    nbits: c_uint,
    flags: bindings::gfp_t,
    node: c_int,
) -> *mut c_ulong {
    let longs = bits_to_longs(nbits as usize);
    let bytes = match longs.checked_mul(core::mem::size_of::<c_ulong>()) {
        Some(bytes) => bytes,
        None => return core::ptr::null_mut(),
    };
    kmalloc_node_bytes(bytes, flags, node) as *mut c_ulong
}

/// Allocate a zeroed bitmap on a specific NUMA node.
#[no_mangle]
pub extern "C" fn bitmap_zalloc_node(
    nbits: c_uint,
    flags: bindings::gfp_t,
    node: c_int,
) -> *mut c_ulong {
    bitmap_alloc_node(nbits, flags | bindings::__GFP_ZERO, node)
}

/// Free an allocated bitmap.
#[no_mangle]
pub extern "C" fn bitmap_free(bitmap: *const c_ulong) {
    unsafe {
        bindings::kfree(bitmap.cast());
    }
}

unsafe extern "C" fn devm_bitmap_free(data: *mut c_void) {
    bitmap_free(data as *const c_ulong);
}

/// Device-managed bitmap allocation.
#[no_mangle]
pub extern "C" fn devm_bitmap_alloc(
    dev: *mut bindings::device,
    nbits: c_uint,
    flags: bindings::gfp_t,
) -> *mut c_ulong {
    unsafe {
        let bitmap = bitmap_alloc(nbits, flags);
        if bitmap.is_null() {
            return core::ptr::null_mut();
        }
        let ret = bindings::devm_add_action_or_reset(
            dev,
            Some(devm_bitmap_free),
            bitmap.cast(),
        );
        if ret != 0 {
            return core::ptr::null_mut();
        }
        bitmap
    }
}

/// Device-managed zeroed bitmap allocation.
#[no_mangle]
pub extern "C" fn devm_bitmap_zalloc(
    dev: *mut bindings::device,
    nbits: c_uint,
    flags: bindings::gfp_t,
) -> *mut c_ulong {
    devm_bitmap_alloc(dev, nbits, flags | bindings::__GFP_ZERO)
}

/// Copy a u32 bit array into a bitmap.
#[cfg(target_pointer_width = "64")]
#[no_mangle]
pub extern "C" fn bitmap_from_arr32(
    bitmap: *mut c_ulong,
    buf: *const u32,
    nbits: c_uint,
) {
    unsafe {
        let halfwords = (nbits as usize + 31) / 32;
        let mut i = 0usize;

        while i < halfwords {
            *bitmap.add(i / 2) = *buf.add(i) as c_ulong;
            i += 1;
            if i < halfwords {
                *bitmap.add(i / 2) |= (*buf.add(i) as c_ulong) << 32;
                i += 1;
            }
        }

        if nbits as usize % BITS != 0 {
            *bitmap.add((halfwords - 1) / 2) &= last_word_mask(nbits);
        }
    }
}

/// Copy a bitmap into a u32 bit array.
#[cfg(target_pointer_width = "64")]
#[no_mangle]
pub extern "C" fn bitmap_to_arr32(
    buf: *mut u32,
    bitmap: *const c_ulong,
    nbits: c_uint,
) {
    unsafe {
        let halfwords = (nbits as usize + 31) / 32;
        let mut i = 0usize;

        while i < halfwords {
            *buf.add(i) = (*bitmap.add(i / 2) & u32::MAX as c_ulong) as u32;
            i += 1;
            if i < halfwords {
                *buf.add(i) = (*bitmap.add(i / 2) >> 32) as u32;
                i += 1;
            }
        }

        if nbits as usize % BITS != 0 {
            let shift = 0u32.wrapping_sub(nbits) & 31;
            *buf.add(halfwords - 1) &= u32::MAX >> shift;
        }
    }
}

/// Copy a u64 bit array into a bitmap.
#[cfg(target_pointer_width = "32")]
#[no_mangle]
pub extern "C" fn bitmap_from_arr64(
    bitmap: *mut c_ulong,
    buf: *const u64,
    nbits: c_uint,
) {
    unsafe {
        let mut n = nbits as c_int;
        let mut bp = bitmap;
        let mut bufp = buf;

        while n > 0 {
            let val = *bufp;
            bufp = bufp.add(1);
            *bp = val as c_ulong;
            bp = bp.add(1);
            if n > 32 {
                *bp = (val >> 32) as c_ulong;
                bp = bp.add(1);
            }
            n -= 64;
        }

        if nbits as usize % BITS != 0 {
            let last = bp.sub(1);
            *last &= last_word_mask(nbits);
        }
    }
}

/// Copy a bitmap into a u64 bit array.
#[cfg(target_pointer_width = "32")]
#[no_mangle]
pub extern "C" fn bitmap_to_arr64(
    buf: *mut u64,
    bitmap: *const c_ulong,
    nbits: c_uint,
) {
    unsafe {
        let words = bits_to_longs(nbits as usize);
        let mut idx = 0usize;
        let mut out = 0usize;

        while idx < words {
            let mut val = *bitmap.add(idx) as u64;
            idx += 1;
            if idx < words {
                val |= (*bitmap.add(idx) as u64) << 32;
                idx += 1;
            }
            *buf.add(out) = val;
            out += 1;
        }

        if nbits as usize % 64 != 0 {
            let hi = (nbits as usize - 1) % 64;
            let mask = if hi == 63 {
                u64::MAX
            } else {
                (1u64 << (hi + 1)) - 1
            };
            let last = buf.add(out - 1);
            *last &= mask;
        }
    }
}

#[kunit_tests(ferrix_bitmap)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    #[test]
    fn bitmap_basic_ops_and_tail() {
        unsafe {
            let mut a = [0usize; 2];
            let mut b = [0usize; 2];
            let mut c = [0usize; 2];
            let mut dst = [0usize; 2];
            let mut extra = [0usize; 2];

            for bit in [0usize, 1, 63, 64, 69] {
                set_bit_raw(a.as_mut_ptr(), bit);
            }
            for bit in [0usize, 64, 69] {
                set_bit_raw(b.as_mut_ptr(), bit);
            }
            for bit in [1usize, 63] {
                set_bit_raw(c.as_mut_ptr(), bit);
            }

            assert_eq!(__bitmap_weight(a.as_mut_ptr(), 70), 5);
            assert_eq!(__bitmap_weight(b.as_mut_ptr(), 70), 3);
            assert_eq!(__bitmap_weight_and(a.as_ptr(), b.as_ptr(), 70), 3);
            assert_eq!(__bitmap_weight_andnot(a.as_ptr(), b.as_ptr(), 70), 2);
            assert_eq!(__bitmap_weight_andnot(b.as_ptr(), a.as_ptr(), 70), 0);
            assert!(!__bitmap_equal(a.as_ptr(), b.as_ptr(), 70));
            assert!(__bitmap_intersects(a.as_ptr(), b.as_ptr(), 70));
            assert!(!__bitmap_intersects_and(a.as_ptr(), b.as_ptr(), c.as_ptr(), 70));
            assert!(__bitmap_subset(b.as_ptr(), a.as_ptr(), 70));
            assert!(!__bitmap_subset(a.as_ptr(), b.as_ptr(), 70));
            assert!(__bitmap_and(dst.as_mut_ptr(), a.as_ptr(), b.as_ptr(), 70));
            assert_eq!(__bitmap_weight(dst.as_ptr(), 70), 3);
            assert!(!__bitmap_andnot(dst.as_mut_ptr(), b.as_ptr(), a.as_ptr(), 70));
            assert!(__bitmap_andnot(dst.as_mut_ptr(), a.as_ptr(), b.as_ptr(), 70));
            assert_eq!(__bitmap_weight(dst.as_ptr(), 70), 2);
            __bitmap_or(dst.as_mut_ptr(), a.as_ptr(), b.as_ptr(), 70);
            assert_eq!(__bitmap_weight(dst.as_ptr(), 70), 5);
            __bitmap_xor(dst.as_mut_ptr(), a.as_ptr(), b.as_ptr(), 70);
            assert_eq!(__bitmap_weight(dst.as_ptr(), 70), 2);
            __bitmap_replace(dst.as_mut_ptr(), a.as_ptr(), c.as_ptr(), b.as_ptr(), 70);
            assert_eq!(__bitmap_weight(dst.as_ptr(), 70), 2);
            assert!(test_bit_raw(dst.as_ptr(), 1));
            assert!(test_bit_raw(dst.as_ptr(), 63));
            assert!(!test_bit_raw(dst.as_ptr(), 0));
            assert!(!test_bit_raw(dst.as_ptr(), 64));

            let mut comp = [0usize; 2];
            __bitmap_complement(comp.as_mut_ptr(), a.as_ptr(), 70);
            assert_eq!(__bitmap_weight(comp.as_ptr(), 70), 65);

            extra.copy_from_slice(&a);
            extra[1] |= 1usize << 10;
            let mut extra2 = a;
            extra2[1] |= 1usize << 20;
            assert!(__bitmap_equal(extra.as_ptr(), extra2.as_ptr(), 70));
            assert!(__bitmap_or_equal(extra.as_ptr(), extra2.as_ptr(), a.as_ptr(), 70));

            // nbits == 0 must not dereference any bitmap.
            assert!(__bitmap_equal(core::ptr::null(), core::ptr::null(), 0));
            __bitmap_complement(core::ptr::null_mut(), core::ptr::null(), 0);
            assert_eq!(__bitmap_weight(core::ptr::null(), 0), 0);
        }
    }

    #[test]
    fn bitmap_shift_and_cut() {
        unsafe {
            let mut src = [0usize; 2];
            let mut dst = [0usize; 2];
            for bit in [5usize, 64, 69] {
                set_bit_raw(src.as_mut_ptr(), bit);
            }
            __bitmap_shift_right(dst.as_mut_ptr(), src.as_ptr(), 4, 100);
            assert_eq!(__bitmap_weight(dst.as_ptr(), 100), 3);
            assert!(test_bit_raw(dst.as_ptr(), 1));
            assert!(test_bit_raw(dst.as_ptr(), 60));
            assert!(test_bit_raw(dst.as_ptr(), 65));

            __bitmap_shift_left(dst.as_mut_ptr(), src.as_ptr(), 4, 100);
            assert_eq!(__bitmap_weight(dst.as_ptr(), 100), 3);
            assert!(test_bit_raw(dst.as_ptr(), 9));
            assert!(test_bit_raw(dst.as_ptr(), 68));
            assert!(test_bit_raw(dst.as_ptr(), 73));

            let mut arr = [0usize; 5];
            arr[1] = 0xaa;
            bitmap_cut(
                arr.as_mut_ptr(),
                arr.as_ptr().add(1),
                0,
                3,
                8,
            );
            assert_eq!(arr[0], 0x15);

            arr[1] = 0xaa;
            bitmap_cut(arr.as_mut_ptr(), arr.as_ptr().add(1), 3, 3, 8);
            assert_eq!(arr[0], 0x12);

            arr[1] = 0xdeadc0de;
            bitmap_cut(arr.as_mut_ptr(), arr.as_ptr().add(1), 0, 8, 32);
            assert_eq!(arr[0], 0x00deadc0);

            arr[1] = 0x5a5a5a5a;
            bitmap_cut(arr.as_mut_ptr(), arr.as_ptr().add(1), 1, 1, 32);
            assert_eq!(arr[0], 0x2d2d2d2c);
        }
    }

    #[test]
    fn bitmap_find_zero_and_remap() {
        unsafe {
            let mut map = [0usize; 3];
            __bitmap_set(map.as_mut_ptr(), 0, 192);
            __bitmap_clear(map.as_mut_ptr(), 0, 8);
            clear_bit_raw(map.as_mut_ptr(), 50);
            __bitmap_clear(map.as_mut_ptr(), 60, 18);
            set_bit_raw(map.as_mut_ptr(), 69);
            clear_bit_raw(map.as_mut_ptr(), 80);
            __bitmap_clear(map.as_mut_ptr(), 100, 10);
            clear_bit_raw(map.as_mut_ptr(), 120);
            __bitmap_clear(map.as_mut_ptr(), 145, 8);
            __bitmap_clear(map.as_mut_ptr(), 160, 32);

            assert_eq!(
                bitmap_find_next_zero_area_off(map.as_mut_ptr(), 192, 0, 8, 0, 0),
                0
            );
            assert_eq!(
                bitmap_find_next_zero_area_off(map.as_mut_ptr(), 192, 0, 8, 3, 0),
                0
            );
            assert_eq!(
                bitmap_find_next_zero_area_off(map.as_mut_ptr(), 192, 0, 8, 3, 1),
                163
            );
            assert_eq!(
                bitmap_find_next_zero_area_off(map.as_mut_ptr(), 192, 1, 8, 0, 0),
                60
            );
            assert_eq!(
                bitmap_find_next_zero_area_off(map.as_mut_ptr(), 192, 1, 8, 7, 0),
                160
            );
            assert_eq!(
                bitmap_find_next_zero_area_off(map.as_mut_ptr(), 192, 1, 8, 7, 4),
                60
            );
            assert_eq!(
                bitmap_find_next_zero_area_off(map.as_mut_ptr(), 192, 0, 10, 0, 0),
                100
            );
            assert_eq!(
                bitmap_find_next_zero_area_off(map.as_mut_ptr(), 192, 0, 32, 0, 0),
                160
            );
            assert!(
                bitmap_find_next_zero_area_off(map.as_mut_ptr(), 192, 0, 33, 0, 0) >= 192
            );

            let mut old = [0usize; 1];
            let mut new = [0usize; 1];
            let mut src = [0usize; 1];
            let mut dst = [0usize; 1];
            for bit in 4usize..=7 {
                set_bit_raw(old.as_mut_ptr(), bit);
            }
            for bit in 12usize..=15 {
                set_bit_raw(new.as_mut_ptr(), bit);
            }
            for bit in [1usize, 5, 7] {
                set_bit_raw(src.as_mut_ptr(), bit);
            }
            bitmap_remap(
                dst.as_mut_ptr(),
                src.as_ptr(),
                old.as_ptr(),
                new.as_ptr(),
                64,
            );
            assert!(test_bit_raw(dst.as_ptr(), 1));
            assert!(test_bit_raw(dst.as_ptr(), 13));
            assert!(test_bit_raw(dst.as_ptr(), 15));
            assert_eq!(__bitmap_weight(dst.as_ptr(), 64), 3);
            assert_eq!(bitmap_bitremap(5, old.as_ptr(), new.as_ptr(), 64), 13);
            assert_eq!(bitmap_bitremap(3, old.as_ptr(), new.as_ptr(), 64), 3);

            let mut relmap = [0usize; 1];
            let mut orig = [0usize; 1];
            for bit in 30usize..=39 {
                set_bit_raw(relmap.as_mut_ptr(), bit);
            }
            for bit in [1usize, 3, 5, 7, 9, 11] {
                set_bit_raw(orig.as_mut_ptr(), bit);
            }
            bitmap_onto(
                dst.as_mut_ptr(),
                orig.as_ptr(),
                relmap.as_ptr(),
                40,
            );
            assert_eq!(__bitmap_weight(dst.as_ptr(), 40), 5);
            assert!(test_bit_raw(dst.as_ptr(), 31));
            assert!(test_bit_raw(dst.as_ptr(), 39));

            let mut fold = [0usize; 1];
            let mut big = [0usize; 1];
            for bit in [0usize, 10, 20] {
                set_bit_raw(big.as_mut_ptr(), bit);
            }
            bitmap_fold(fold.as_mut_ptr(), big.as_ptr(), 3, 64);
            assert_eq!(__bitmap_weight(fold.as_ptr(), 64), 3);
            assert!(test_bit_raw(fold.as_ptr(), 0));
            assert!(test_bit_raw(fold.as_ptr(), 1));
            assert!(test_bit_raw(fold.as_ptr(), 2));
        }
    }

    #[test]
    fn bitmap_alloc_and_arr32() {
        unsafe {
            let p = bitmap_zalloc(130, bindings::GFP_KERNEL);
            assert!(!p.is_null());
            assert_eq!(__bitmap_weight(p, 130), 0);
            set_bit_raw(p, 129);
            assert_eq!(__bitmap_weight(p, 130), 1);
            bitmap_free(p);

            let p = bitmap_alloc_node(65, bindings::GFP_KERNEL, bindings::NUMA_NO_NODE);
            assert!(!p.is_null());
            bitmap_free(p);
            let p = bitmap_zalloc_node(70, bindings::GFP_KERNEL, bindings::NUMA_NO_NODE);
            assert!(!p.is_null());
            assert_eq!(__bitmap_weight(p, 70), 0);
            bitmap_free(p);

            let mut map = [0usize; 3];
            for bit in [0usize, 1, 31, 32, 63, 64, 127, 129] {
                set_bit_raw(map.as_mut_ptr(), bit);
            }
            let mut arr = [0u32; 5];
            bitmap_to_arr32(arr.as_mut_ptr(), map.as_ptr(), 130);
            let mut back = [0usize; 3];
            bitmap_from_arr32(back.as_mut_ptr(), arr.as_ptr(), 130);
            assert!(__bitmap_equal(back.as_ptr(), map.as_ptr(), 130));

            let in_arr = [0xa5a5a5a5u32; 2];
            let mut out_map = [0usize; 2];
            bitmap_from_arr32(out_map.as_mut_ptr(), in_arr.as_ptr(), 35);
            assert_eq!(out_map[0] & !last_word_mask(35), 0);
            assert_eq!(out_map[0] & last_word_mask(35), 0xa5a5a5a5usize | (5usize << 32));

            let mut out_arr = [0xffff_ffffu32; 2];
            bitmap_to_arr32(out_arr.as_mut_ptr(), out_map.as_ptr(), 35);
            assert_eq!(out_arr[1] & !7u32, 0);
        }
    }
}
