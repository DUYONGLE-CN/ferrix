// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/idr.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_IDR` instead of the C implementation.
//! It keeps the IDR/IDA ABI and delegates XArray storage details to the
//! exported XArray/radix-tree helpers.

use kernel::{bindings, prelude::*};

const IDR_FREE: u32 = 0;
const XA_FREE_MARK: bindings::xa_mark_t = 0;
const ROOT_IS_IDR: bindings::gfp_t = 4;
const ROOT_TAG_SHIFT: u32 = 24;
const IDR_RT_MARKER: bindings::gfp_t = ROOT_IS_IDR | (1 << (ROOT_TAG_SHIFT + IDR_FREE));
const IDA_BITS: usize = core::mem::size_of::<bindings::ida_bitmap>() * 8;
const BITS_PER_XA_VALUE: usize = usize::BITS as usize - 1;
const XA_ERROR_TAG: usize = 2;
const XAS_RESTART: *mut bindings::xa_node = 3usize as *mut bindings::xa_node;
const XA_RETRY_ENTRY: usize = (256usize << 2) | 2;

unsafe extern "C" {
    fn rust_helper_ferrix_xa_lock_irqsave(xa: *mut bindings::xarray) -> c_ulong;
    fn rust_helper_ferrix_xa_unlock_irqrestore(
        xa: *mut bindings::xarray,
        flags: c_ulong,
    );
    fn rust_helper_ferrix_xa_init_flags(xa: *mut bindings::xarray, flags: bindings::gfp_t);
}

#[inline]
fn is_err_ptr<T>(ptr: *const T) -> bool {
    let threshold = usize::MAX - (bindings::MAX_ERRNO as usize) + 1;
    (ptr as usize) >= threshold
}

#[inline]
fn ptr_err<T>(ptr: *const T) -> c_int {
    (ptr as usize as isize) as c_int
}

#[inline]
fn err_ptr<T>(errno: u32) -> *mut T {
    ((-(errno as isize)) as usize) as *mut T
}

#[inline]
unsafe fn xa_lock_irqsave(xa: *mut bindings::xarray) -> c_ulong {
    unsafe { rust_helper_ferrix_xa_lock_irqsave(xa) }
}

#[inline]
unsafe fn xa_unlock_irqrestore(xa: *mut bindings::xarray, flags: c_ulong) {
    unsafe { rust_helper_ferrix_xa_unlock_irqrestore(xa, flags) }
}

#[inline]
unsafe fn xa_init_flags(xa: *mut bindings::xarray, flags: bindings::gfp_t) {
    unsafe { rust_helper_ferrix_xa_init_flags(xa, flags) }
}

#[inline]
fn xa_is_value(entry: *const c_void) -> bool {
    (entry as usize & 1) != 0
}

#[inline]
fn xa_to_value(entry: *const c_void) -> usize {
    (entry as usize) >> 1
}

#[inline]
fn xa_mk_value(v: usize) -> *mut c_void {
    (((v << 1) | 1) as usize) as *mut c_void
}

#[inline]
fn xa_is_internal(entry: *const c_void) -> bool {
    ((entry as usize) & 3) == XA_ERROR_TAG
}

#[inline]
fn xa_is_retry(entry: *const c_void) -> bool {
    entry as usize == XA_RETRY_ENTRY
}

#[inline]
fn xa_err(entry: *mut c_void) -> c_int {
    let val = entry as usize;
    let min_err = usize::MAX - (bindings::MAX_ERRNO as usize) + 1;
    let threshold = ((min_err << 2) | 2) as usize;
    if ((val & 3) == XA_ERROR_TAG) && val >= threshold {
        ((val as isize) >> 2) as c_int
    } else {
        0
    }
}

#[inline]
fn xas_error(xas: &bindings::xa_state) -> c_int {
    xa_err(xas.xa_node as *mut c_void)
}

#[inline]
unsafe fn xas_init(xa: *mut bindings::xarray, index: c_ulong) -> bindings::xa_state {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xas.xa = xa;
        xas.xa_index = index;
        xas.xa_shift = 0;
        xas.xa_sibs = 0;
        xas.xa_offset = 0;
        xas.xa_pad = 0;
        xas.xa_node = XAS_RESTART;
        xas.xa_alloc = core::ptr::null_mut();
        xas.xa_update = None;
        xas.xa_lru = core::ptr::null_mut();
        xas
    }
}

#[inline]
unsafe fn xas_set(xas: &mut bindings::xa_state, index: c_ulong) {
    xas.xa_index = index;
    xas.xa_node = XAS_RESTART;
}

#[inline]
unsafe fn find_next_zero_bit_word(addr: *const c_ulong, size: usize, start: usize) -> usize {
    unsafe {
        bindings::_find_next_zero_bit(addr, size as c_ulong, start as c_ulong) as usize
    }
}

#[inline]
unsafe fn find_next_set_bit_word(addr: *const c_ulong, size: usize, start: usize) -> usize {
    unsafe { bindings::_find_next_bit(addr, size as c_ulong, start as c_ulong) as usize }
}

#[inline]
unsafe fn test_bit_word(addr: *const c_ulong, bit: usize) -> bool {
    unsafe {
        let p = addr.add(bit / (usize::BITS as usize));
        ((*p) >> (bit % (usize::BITS as usize))) & 1 != 0
    }
}

#[inline]
unsafe fn set_bit_word(addr: *mut c_ulong, bit: usize) {
    unsafe {
        let p = addr.add(bit / (usize::BITS as usize));
        *p |= 1usize << (bit % (usize::BITS as usize));
    }
}

#[inline]
unsafe fn clear_bit_word(addr: *mut c_ulong, bit: usize) {
    unsafe {
        let p = addr.add(bit / (usize::BITS as usize));
        *p &= !(1usize << (bit % (usize::BITS as usize)));
    }
}

#[inline]
fn bitmap_empty_words(words: &[c_ulong]) -> bool {
    words.iter().all(|&w| w == 0)
}

#[inline]
fn bitmap_full_words(words: &[c_ulong]) -> bool {
    words.iter().all(|&w| w == c_ulong::MAX)
}

#[inline]
fn kzalloc_ida_bitmap(flags: bindings::gfp_t) -> *mut bindings::ida_bitmap {
    unsafe {
        bindings::__kmalloc_noprof(
            core::mem::size_of::<bindings::ida_bitmap>(),
            flags | bindings::__GFP_ZERO,
        ) as *mut bindings::ida_bitmap
    }
}

#[inline]
fn kfree_ptr(ptr: *const c_void) {
    unsafe { bindings::kfree(ptr) }
}

unsafe fn radix_tree_iter_init(
    iter: *mut bindings::radix_tree_iter,
    start: c_ulong,
) {
    unsafe {
        (*iter).index = 0;
        (*iter).next_index = start;
        (*iter).tags = 0;
        (*iter).node = core::ptr::null_mut();
    }
}

unsafe fn radix_tree_iter_retry(iter: *mut bindings::radix_tree_iter) -> *mut *mut c_void {
    unsafe {
        (*iter).next_index = (*iter).index;
        (*iter).tags = 0;
        core::ptr::null_mut()
    }
}

unsafe fn radix_tree_next_slot(
    mut slot: *mut *mut c_void,
    iter: *mut bindings::radix_tree_iter,
) -> *mut *mut c_void {
    unsafe {
        let mut count = (*iter).next_index.wrapping_sub((*iter).index) as isize;
        loop {
            count -= 1;
            if count <= 0 {
                return core::ptr::null_mut();
            }
            slot = slot.add(1);
            (*iter).index = (*iter).index.wrapping_add(1);
            if !(*slot).is_null() {
                return slot;
            }
        }
    }
}

/// Allocate an ID in the given range.
#[no_mangle]
pub extern "C" fn idr_alloc_u32(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    nextid: *mut u32,
    max: c_ulong,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let base = (*idr).idr_base;
        let mut id = *nextid;

        if ((*idr).idr_rt.xa_flags & ROOT_IS_IDR) == 0 {
            bindings::__warn_printk(c"idr_alloc called on non-IDR xarray\n".as_ptr().cast());
            (*idr).idr_rt.xa_flags |= IDR_RT_MARKER;
        }
        if max < base as c_ulong {
            return -(bindings::ENOSPC as c_int);
        }

        id = if id < base { 0 } else { id - base };

        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        radix_tree_iter_init(&mut iter, id as c_ulong);

        let slot = bindings::idr_get_free(
            &mut (*idr).idr_rt,
            &mut iter,
            gfp,
            max - base as c_ulong,
        );
        if is_err_ptr(slot) {
            return ptr_err(slot);
        }

        *nextid = (iter.index + base as c_ulong) as u32;
        bindings::radix_tree_iter_replace(&mut (*idr).idr_rt, &iter, slot, ptr);
        bindings::radix_tree_iter_tag_clear(&mut (*idr).idr_rt, &iter, IDR_FREE);

        0
    }
}

/// Allocate an ID in the range [start, end).
#[no_mangle]
pub extern "C" fn idr_alloc(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    start: c_int,
    end: c_int,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut id: u32 = start as u32;

        if start < 0 {
            bindings::__warn_printk(c"idr_alloc called with negative start\n".as_ptr().cast());
            return -(bindings::EINVAL as c_int);
        }

        let max = if end > 0 {
            (end - 1) as c_ulong
        } else {
            c_int::MAX as c_ulong
        };
        let ret = idr_alloc_u32(idr, ptr, &mut id, max, gfp);
        if ret != 0 {
            return ret;
        }
        id as c_int
    }
}

/// Cyclically allocate an ID in the range [start, end).
#[no_mangle]
pub extern "C" fn idr_alloc_cyclic(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    start: c_int,
    end: c_int,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut id = (*idr).idr_next;
        let max = if end > 0 { end - 1 } else { c_int::MAX };

        if (id as c_int) < start {
            id = start as u32;
        }

        let mut err = idr_alloc_u32(idr, ptr, &mut id, max as c_ulong, gfp);
        if err == -(bindings::ENOSPC as c_int) && id > start as u32 {
            id = start as u32;
            err = idr_alloc_u32(idr, ptr, &mut id, max as c_ulong, gfp);
        }
        if err != 0 {
            return err;
        }

        (*idr).idr_next = id.wrapping_add(1);
        id as c_int
    }
}

/// Remove an ID from an IDR.
#[no_mangle]
pub extern "C" fn idr_remove(idr: *mut bindings::idr, id: c_ulong) -> *mut c_void {
    unsafe {
        let index = id.wrapping_sub((*idr).idr_base as c_ulong);
        bindings::radix_tree_delete_item(&mut (*idr).idr_rt, index, core::ptr::null_mut())
    }
}

/// Look up a pointer associated with an ID.
#[no_mangle]
pub extern "C" fn idr_find(idr: *const bindings::idr, id: c_ulong) -> *mut c_void {
    unsafe {
        let index = id.wrapping_sub((*idr).idr_base as c_ulong);
        bindings::radix_tree_lookup(&(*idr).idr_rt, index)
    }
}

/// Iterate through every entry in an IDR.
#[no_mangle]
pub extern "C" fn idr_for_each(
    idr: *const bindings::idr,
    fn_: Option<unsafe extern "C" fn(c_int, *mut c_void, *mut c_void) -> c_int>,
    data: *mut c_void,
) -> c_int {
    unsafe {
        let f = match fn_ {
            Some(f) => f,
            None => return 0,
        };
        let base = (*idr).idr_base;
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        radix_tree_iter_init(&mut iter, 0);
        let mut slot = bindings::radix_tree_next_chunk(&(*idr).idr_rt, &mut iter, 0);

        while !slot.is_null() {
            let id = iter.index.wrapping_add(base as c_ulong);
            if id > c_int::MAX as c_ulong {
                bindings::__warn_printk(c"idr_for_each: id overflow\n".as_ptr().cast());
                break;
            }
            let ret = f(id as c_int, *slot, data);
            if ret != 0 {
                return ret;
            }

            slot = radix_tree_next_slot(slot, &mut iter);
            if slot.is_null() {
                slot = bindings::radix_tree_next_chunk(&(*idr).idr_rt, &mut iter, 0);
            }
        }

        0
    }
}

/// Find the next populated entry with an ID >= *nextid.
#[no_mangle]
pub extern "C" fn idr_get_next_ul(
    idr: *mut bindings::idr,
    nextid: *mut c_ulong,
) -> *mut c_void {
    unsafe {
        let root = &mut (*idr).idr_rt;
        let base = (*idr).idr_base as c_ulong;
        let mut id = *nextid;

        id = if id < base { 0 } else { id - base };

        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        radix_tree_iter_init(&mut iter, id);
        let mut slot = bindings::radix_tree_next_chunk(root, &mut iter, 0);
        let mut entry: *mut c_void = core::ptr::null_mut();

        while !slot.is_null() {
            entry = *slot;
            if !entry.is_null() {
                if !xa_is_internal(entry) {
                    break;
                }
                let head_addr = core::ptr::addr_of_mut!((*idr).idr_rt.xa_head);
                if slot != head_addr && !xa_is_retry(entry) {
                    break;
                }
                slot = radix_tree_iter_retry(&mut iter);
            }

            slot = radix_tree_next_slot(slot, &mut iter);
            if slot.is_null() {
                slot = bindings::radix_tree_next_chunk(root, &mut iter, 0);
            }
        }

        if slot.is_null() {
            return core::ptr::null_mut();
        }

        *nextid = iter.index.wrapping_add(base);
        entry
    }
}

/// Find the next populated entry with an int ID >= *nextid.
#[no_mangle]
pub extern "C" fn idr_get_next(
    idr: *mut bindings::idr,
    nextid: *mut c_int,
) -> *mut c_void {
    unsafe {
        let mut id: c_ulong = (*nextid as isize) as c_ulong;
        let entry = idr_get_next_ul(idr, &mut id);

        if id > c_int::MAX as c_ulong {
            bindings::__warn_printk(c"idr_get_next: id overflow\n".as_ptr().cast());
            return core::ptr::null_mut();
        }
        *nextid = id as c_int;
        entry
    }
}

/// Replace the pointer associated with an ID.
#[no_mangle]
pub extern "C" fn idr_replace(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    id: c_ulong,
) -> *mut c_void {
    unsafe {
        let id = id.wrapping_sub((*idr).idr_base as c_ulong);
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut slot: *mut *mut c_void = core::ptr::null_mut();

        let entry = bindings::__radix_tree_lookup(
            &(*idr).idr_rt,
            id,
            &mut node,
            &mut slot,
        );
        if slot.is_null() || bindings::radix_tree_tag_get(&(*idr).idr_rt, id, IDR_FREE) != 0 {
            return err_ptr(bindings::ENOENT);
        }

        bindings::__radix_tree_replace(&mut (*idr).idr_rt, node, slot, ptr);
        entry
    }
}

unsafe fn ida_finish_out(
    ida: *mut bindings::ida,
    xas: &mut bindings::xa_state,
    flags: c_ulong,
    gfp: bindings::gfp_t,
    alloc: *mut bindings::ida_bitmap,
    bitmap_entry: *mut c_void,
    min_index: c_ulong,
    bit: c_uint,
) -> Option<c_int> {
    unsafe {
        xa_unlock_irqrestore(&mut (*ida).xa, flags);
        if bindings::xas_nomem(xas, gfp) {
            xas_set(xas, min_index);
            return None;
        }
        if bitmap_entry != alloc as *mut c_void {
            kfree_ptr(alloc.cast());
        }
        let err = xas_error(xas);
        if err != 0 {
            return Some(err);
        }
        Some(
            xas.xa_index
                .wrapping_mul(IDA_BITS as c_ulong)
                .wrapping_add(bit as c_ulong) as c_int,
        )
    }
}

/// Allocate an unused ID between min and max, inclusive.
#[no_mangle]
pub extern "C" fn ida_alloc_range(
    ida: *mut bindings::ida,
    min: c_uint,
    mut max: c_uint,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        if (min as c_int) < 0 {
            return -(bindings::ENOSPC as c_int);
        }
        if (max as c_int) < 0 {
            max = c_int::MAX as c_uint;
        }

        let min_index = (min as usize / IDA_BITS) as c_ulong;
        let min_bit = min as usize % IDA_BITS;
        let mut bit = min_bit as c_uint;
        let mut alloc: *mut bindings::ida_bitmap = core::ptr::null_mut();
        let mut xas = xas_init(&mut (*ida).xa, min_index);

        'retry: loop {
            let flags = xa_lock_irqsave(&mut (*ida).xa);

            loop {
                let raw = bindings::xas_find_marked(
                    &mut xas,
                    (max as usize / IDA_BITS) as c_ulong,
                    XA_FREE_MARK,
                );
                if xas.xa_index > (min as usize / IDA_BITS) as c_ulong {
                    bit = 0;
                }
                let cur = xas
                    .xa_index
                    .wrapping_mul(IDA_BITS as c_ulong)
                    .wrapping_add(bit as c_ulong);
                if cur > max as c_ulong {
                    xa_unlock_irqrestore(&mut (*ida).xa, flags);
                    kfree_ptr(alloc.cast());
                    return -(bindings::ENOSPC as c_int);
                }

                let mut bitmap_entry: *mut c_void;

                if xa_is_value(raw) {
                    let mut tmp = xa_to_value(raw);

                    if (bit as usize) < BITS_PER_XA_VALUE {
                        bit = find_next_zero_bit_word(
                            &tmp as *const usize as *const c_ulong,
                            BITS_PER_XA_VALUE,
                            bit as usize,
                        ) as c_uint;
                        let pos = xas
                            .xa_index
                            .wrapping_mul(IDA_BITS as c_ulong)
                            .wrapping_add(bit as c_ulong);
                        if pos > max as c_ulong {
                            xa_unlock_irqrestore(&mut (*ida).xa, flags);
                            kfree_ptr(alloc.cast());
                            return -(bindings::ENOSPC as c_int);
                        }
                        if (bit as usize) < BITS_PER_XA_VALUE {
                            tmp |= 1usize << bit;
                            bindings::xas_store(&mut xas, xa_mk_value(tmp));
                            match ida_finish_out(
                                ida, &mut xas, flags, gfp, alloc, raw, min_index, bit,
                            ) {
                                Some(ret) => return ret,
                                None => {
                                    bit = min_bit as c_uint;
                                    continue 'retry;
                                }
                            }
                        }
                    }

                    let mut bp = alloc;
                    if bp.is_null() {
                        bp = kzalloc_ida_bitmap(bindings::GFP_NOWAIT);
                    }
                    if bp.is_null() {
                        xa_unlock_irqrestore(&mut (*ida).xa, flags);
                        alloc = kzalloc_ida_bitmap(gfp);
                        if alloc.is_null() {
                            return -(bindings::ENOMEM as c_int);
                        }
                        xas_set(&mut xas, min_index);
                        bit = min_bit as c_uint;
                        continue 'retry;
                    }
                    (*bp).bitmap[0] = tmp;
                    bindings::xas_store(&mut xas, bp.cast());
                    if xas_error(&xas) != 0 {
                        (*bp).bitmap[0] = 0;
                        match ida_finish_out(
                            ida,
                            &mut xas,
                            flags,
                            gfp,
                            alloc,
                            bp.cast(),
                            min_index,
                            bit,
                        ) {
                            Some(ret) => return ret,
                            None => {
                                bit = min_bit as c_uint;
                                continue 'retry;
                            }
                        }
                    }
                    bitmap_entry = bp.cast();
                } else {
                    bitmap_entry = raw;
                }

                if !bitmap_entry.is_null() {
                    let bp = bitmap_entry as *mut bindings::ida_bitmap;
                    let found = find_next_zero_bit_word(
                        (*bp).bitmap.as_ptr(),
                        IDA_BITS,
                        bit as usize,
                    );
                    bit = found as c_uint;
                    let pos = xas
                        .xa_index
                        .wrapping_mul(IDA_BITS as c_ulong)
                        .wrapping_add(bit as c_ulong);
                    if pos > max as c_ulong {
                        xa_unlock_irqrestore(&mut (*ida).xa, flags);
                        kfree_ptr(alloc.cast());
                        return -(bindings::ENOSPC as c_int);
                    }
                    if found == IDA_BITS {
                        continue;
                    }
                    set_bit_word((*bp).bitmap.as_mut_ptr(), found);
                    if bitmap_full_words(&(*bp).bitmap) {
                        bindings::xas_clear_mark(&xas, XA_FREE_MARK);
                    }
                } else {
                    if (bit as usize) < BITS_PER_XA_VALUE {
                        bitmap_entry = xa_mk_value(1usize << bit);
                    } else {
                        let mut bp = alloc;
                        if bp.is_null() {
                            bp = kzalloc_ida_bitmap(bindings::GFP_NOWAIT);
                        }
                        if bp.is_null() {
                            xa_unlock_irqrestore(&mut (*ida).xa, flags);
                            alloc = kzalloc_ida_bitmap(gfp);
                            if alloc.is_null() {
                                return -(bindings::ENOMEM as c_int);
                            }
                            xas_set(&mut xas, min_index);
                            bit = min_bit as c_uint;
                            continue 'retry;
                        }
                        set_bit_word((*bp).bitmap.as_mut_ptr(), bit as usize);
                        bitmap_entry = bp.cast();
                    }
                    bindings::xas_store(&mut xas, bitmap_entry);
                }

                match ida_finish_out(
                    ida, &mut xas, flags, gfp, alloc, bitmap_entry, min_index, bit,
                ) {
                    Some(ret) => return ret,
                    None => {
                        bit = min_bit as c_uint;
                        continue 'retry;
                    }
                }
            }
        }
    }
}

/// Find the lowest allocated ID in [min, max].
#[no_mangle]
pub extern "C" fn ida_find_first_range(
    ida: *mut bindings::ida,
    min: c_uint,
    mut max: c_uint,
) -> c_int {
    unsafe {
        if (min as c_int) < 0 {
            return -(bindings::EINVAL as c_int);
        }
        if (max as c_int) < 0 {
            max = c_int::MAX as c_uint;
        }

        let mut index: c_ulong = (min as usize / IDA_BITS) as c_ulong;
        let mut offset = (min as usize % IDA_BITS) as c_uint;
        let flags = xa_lock_irqsave(&mut (*ida).xa);

        let entry = bindings::xa_find(
            &mut (*ida).xa,
            &mut index,
            (max as usize / IDA_BITS) as c_ulong,
            bindings::XA_PRESENT,
        );
        if entry.is_null() {
            xa_unlock_irqrestore(&mut (*ida).xa, flags);
            return -(bindings::ENOENT as c_int);
        }

        if index > (min as usize / IDA_BITS) as c_ulong {
            offset = 0;
        }
        if index
            .wrapping_mul(IDA_BITS as c_ulong)
            .wrapping_add(offset as c_ulong)
            > max as c_ulong
        {
            xa_unlock_irqrestore(&mut (*ida).xa, flags);
            return -(bindings::ENOENT as c_int);
        }

        let tmp: c_ulong;
        let (addr, size): (*const c_ulong, usize) = if xa_is_value(entry) {
            tmp = xa_to_value(entry) as c_ulong;
            (&tmp as *const c_ulong, BITS_PER_XA_VALUE)
        } else {
            let bp = entry as *mut bindings::ida_bitmap;
            ((*bp).bitmap.as_ptr(), IDA_BITS)
        };

        let bit = find_next_set_bit_word(addr, size, offset as usize);
        xa_unlock_irqrestore(&mut (*ida).xa, flags);

        if bit == size
            || index
                .wrapping_mul(IDA_BITS as c_ulong)
                .wrapping_add(bit as c_ulong)
                > max as c_ulong
        {
            return -(bindings::ENOENT as c_int);
        }

        index
            .wrapping_mul(IDA_BITS as c_ulong)
            .wrapping_add(bit as c_ulong) as c_int
    }
}

/// Release an allocated ID.
#[no_mangle]
pub extern "C" fn ida_free(ida: *mut bindings::ida, id: c_uint) {
    unsafe {
        if (id as c_int) < 0 {
            return;
        }

        let mut xas = xas_init(&mut (*ida).xa, (id as usize / IDA_BITS) as c_ulong);
        let bit = id as usize % IDA_BITS;
        let flags = xa_lock_irqsave(&mut (*ida).xa);
        let raw = bindings::xas_load(&mut xas);

        if xa_is_value(raw) {
            let mut v = xa_to_value(raw);
            if bit >= BITS_PER_XA_VALUE || (v & (1usize << bit)) == 0 {
                xa_unlock_irqrestore(&mut (*ida).xa, flags);
                bindings::__warn_printk(
                    c"ida_free called for id=%d which is not allocated.\n".as_ptr().cast(),
                    id as c_int,
                );
                return;
            }
            v &= !(1usize << bit);
            if v == 0 {
                bindings::xas_store(&mut xas, core::ptr::null_mut());
            } else {
                bindings::xas_store(&mut xas, xa_mk_value(v));
            }
        } else {
            if raw.is_null() {
                xa_unlock_irqrestore(&mut (*ida).xa, flags);
                bindings::__warn_printk(
                    c"ida_free called for id=%d which is not allocated.\n".as_ptr().cast(),
                    id as c_int,
                );
                return;
            }
            let bp = raw as *mut bindings::ida_bitmap;
            if !test_bit_word((*bp).bitmap.as_ptr(), bit) {
                xa_unlock_irqrestore(&mut (*ida).xa, flags);
                bindings::__warn_printk(
                    c"ida_free called for id=%d which is not allocated.\n".as_ptr().cast(),
                    id as c_int,
                );
                return;
            }
            clear_bit_word((*bp).bitmap.as_mut_ptr(), bit);
            bindings::xas_set_mark(&xas as *const bindings::xa_state, XA_FREE_MARK);
            if bitmap_empty_words(&(*bp).bitmap) {
                kfree_ptr(bp.cast());
                bindings::xas_store(&mut xas, core::ptr::null_mut());
            }
        }

        xa_unlock_irqrestore(&mut (*ida).xa, flags);
    }
}

/// Free all IDs and resources held by an IDA.
#[no_mangle]
pub extern "C" fn ida_destroy(ida: *mut bindings::ida) {
    unsafe {
        let mut xas = xas_init(&mut (*ida).xa, 0);
        let flags = xa_lock_irqsave(&mut (*ida).xa);

        let mut entry = bindings::xas_find(&mut xas, c_ulong::MAX);
        while !entry.is_null() {
            if !xa_is_value(entry) {
                kfree_ptr(entry);
            }
            bindings::xas_store(&mut xas, core::ptr::null_mut());
            entry = bindings::xas_find(&mut xas, c_ulong::MAX);
        }

        xa_unlock_irqrestore(&mut (*ida).xa, flags);
    }
}

#[kunit_tests(ferrix_idr)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    fn init_idr(idr: &mut bindings::idr, base: u32) {
        unsafe {
            xa_init_flags(&mut idr.idr_rt, IDR_RT_MARKER);
            idr.idr_base = base;
            idr.idr_next = 0;
        }
    }

    fn init_ida(ida: &mut bindings::ida) {
        unsafe {
            xa_init_flags(&mut ida.xa, bindings::XA_FLAGS_ALLOC | 1);
        }
    }

    unsafe extern "C" fn count_cb(
        id: c_int,
        _p: *mut c_void,
        data: *mut c_void,
    ) -> c_int {
        unsafe {
            let acc = data as *mut (u64, u32, c_int);
            (*acc).0 += id as u64;
            (*acc).1 += 1;
            if (*acc).2 >= 0 && id >= (*acc).2 {
                return 123;
            }
            0
        }
    }

    #[test]
    fn idr_alloc_find_remove_replace() {
        unsafe {
            let mut idr: bindings::idr = core::mem::zeroed();
            init_idr(&mut idr, 10);

            let mut id: u32 = 10;
            let p0 = 0x1000usize as *mut c_void;
            assert_eq!(idr_alloc_u32(&mut idr, p0, &mut id, 11, bindings::GFP_KERNEL), 0);
            assert_eq!(id, 10);
            assert_eq!(idr_find(&idr, 10), p0);
            assert!(idr_find(&idr, 9).is_null());

            let mut id2 = 10u32;
            let p1 = 0x2000usize as *mut c_void;
            assert_eq!(idr_alloc_u32(&mut idr, p1, &mut id2, 11, bindings::GFP_KERNEL), 0);
            assert_eq!(id2, 11);
            assert_eq!(idr_find(&idr, 11), p1);

            let mut id3 = 10u32;
            let p2 = 0x3000usize as *mut c_void;
            assert_eq!(
                idr_alloc_u32(&mut idr, p2, &mut id3, 11, bindings::GFP_KERNEL),
                -(bindings::ENOSPC as c_int)
            );
            assert_eq!(id3, 10);

            let pnew = 0x4000usize as *mut c_void;
            assert_eq!(idr_replace(&mut idr, pnew, 10), p0);
            assert_eq!(idr_find(&idr, 10), pnew);

            let missing = idr_replace(&mut idr, pnew, 12);
            assert!(is_err_ptr(missing));
            assert_eq!(ptr_err(missing), -(bindings::ENOENT as c_int));

            assert_eq!(idr_remove(&mut idr, 10), pnew);
            assert!(idr_find(&idr, 10).is_null());
            assert!(idr_remove(&mut idr, 10).is_null());
            assert_eq!(idr_find(&idr, 11), p1);
            assert_eq!(idr_remove(&mut idr, 11), p1);

            assert_eq!(
                idr_alloc(&mut idr, p0, -1, 10, bindings::GFP_KERNEL),
                -(bindings::EINVAL as c_int)
            );
        }
    }

    #[test]
    fn idr_iteration_and_cyclic() {
        unsafe {
            let mut idr: bindings::idr = core::mem::zeroed();
            init_idr(&mut idr, 0);

            let p0 = 0x1000usize as *mut c_void;
            let p1 = 0x2000usize as *mut c_void;
            let p2 = 0x3000usize as *mut c_void;

            assert_eq!(idr_alloc(&mut idr, p0, 0, 3, bindings::GFP_KERNEL), 0);
            assert_eq!(idr_alloc(&mut idr, p1, 0, 3, bindings::GFP_KERNEL), 1);
            assert_eq!(idr_alloc(&mut idr, p2, 0, 3, bindings::GFP_KERNEL), 2);

            let mut acc = (0u64, 0u32, -1i32);
            assert_eq!(
                idr_for_each(&idr, Some(count_cb), &mut acc as *mut _ as *mut c_void),
                0
            );
            assert_eq!(acc.0, 3);
            assert_eq!(acc.1, 3);

            let mut acc_stop = (0u64, 0u32, 1i32);
            assert_eq!(
                idr_for_each(
                    &idr,
                    Some(count_cb),
                    &mut acc_stop as *mut _ as *mut c_void
                ),
                123
            );
            assert_eq!(acc_stop.1, 2);

            let mut next: c_ulong = 0;
            assert_eq!(idr_get_next_ul(&mut idr, &mut next), p0);
            assert_eq!(next, 0);
            next = 1;
            assert_eq!(idr_get_next_ul(&mut idr, &mut next), p1);
            assert_eq!(next, 1);
            next = 3;
            assert!(idr_get_next_ul(&mut idr, &mut next).is_null());

            let mut inext: c_int = 0;
            assert_eq!(idr_get_next(&mut idr, &mut inext), p0);
            assert_eq!(inext, 0);
            inext = 2;
            assert_eq!(idr_get_next(&mut idr, &mut inext), p2);
            assert_eq!(inext, 2);

            assert_eq!(
                idr_alloc_cyclic(&mut idr, p0, 0, 3, bindings::GFP_KERNEL),
                -(bindings::ENOSPC as c_int)
            );
            assert_eq!(idr_remove(&mut idr, 0), p0);
            assert_eq!(idr_alloc_cyclic(&mut idr, p0, 0, 3, bindings::GFP_KERNEL), 0);
            assert_eq!(idr_remove(&mut idr, 0), p0);
            assert_eq!(idr_remove(&mut idr, 1), p1);
            assert_eq!(idr_remove(&mut idr, 2), p2);
        }
    }

    #[test]
    fn ida_alloc_find_free_ranges() {
        unsafe {
            let mut ida: bindings::ida = core::mem::zeroed();
            init_ida(&mut ida);

            assert_eq!(
                ida_alloc_range(&mut ida, 0x8000_0000, 0xffff_ffff, bindings::GFP_KERNEL),
                -(bindings::ENOSPC as c_int)
            );
            assert_eq!(
                ida_find_first_range(&mut ida, 0x8000_0000, 0xffff_ffff),
                -(bindings::EINVAL as c_int)
            );

            let a = ida_alloc_range(&mut ida, 0, 15, bindings::GFP_KERNEL);
            assert_eq!(a, 0);
            let b = ida_alloc_range(&mut ida, 0, 15, bindings::GFP_KERNEL);
            assert_eq!(b, 1);
            let c = ida_alloc_range(&mut ida, 0, 15, bindings::GFP_KERNEL);
            assert_eq!(c, 2);
            assert_eq!(ida_find_first_range(&mut ida, 0, 15), 0);
            assert_eq!(ida_find_first_range(&mut ida, 1, 15), 1);
            assert_eq!(ida_find_first_range(&mut ida, 3, 15), -(bindings::ENOENT as c_int));

            ida_free(&mut ida, 1);
            assert_eq!(ida_alloc_range(&mut ida, 0, 15, bindings::GFP_KERNEL), 1);
            ida_free(&mut ida, 0);
            ida_free(&mut ida, 1);
            ida_free(&mut ida, 2);
            assert_eq!(ida_find_first_range(&mut ida, 0, 15), -(bindings::ENOENT as c_int));

            let many = ida_alloc_range(&mut ida, 0, u32::MAX, bindings::GFP_KERNEL);
            assert_eq!(many, 0);
            ida_free(&mut ida, 0);

            assert_eq!(
                ida_alloc_range(&mut ida, 10, 5, bindings::GFP_KERNEL),
                -(bindings::ENOSPC as c_int)
            );
            ida_destroy(&mut ida);
        }
    }

    #[test]
    fn ida_large_range_and_destroy() {
        unsafe {
            let mut ida: bindings::ida = core::mem::zeroed();
            init_ida(&mut ida);

            for i in 0..1100u32 {
                let id = ida_alloc_range(&mut ida, 0, 2000, bindings::GFP_KERNEL);
                assert_eq!(id, i as c_int);
            }

            assert_eq!(ida_find_first_range(&mut ida, 0, 2000), 0);
            assert_eq!(ida_find_first_range(&mut ida, 1099, 2000), 1099);
            assert_eq!(
                ida_find_first_range(&mut ida, 1100, 2000),
                -(bindings::ENOENT as c_int)
            );

            ida_free(&mut ida, 0);
            ida_free(&mut ida, 1023);
            ida_free(&mut ida, 1024);
            assert_eq!(ida_find_first_range(&mut ida, 0, 2000), 1);
            assert_eq!(ida_find_first_range(&mut ida, 1, 1098), 1);
            assert_eq!(
                ida_find_first_range(&mut ida, 1023, 1098),
                -(bindings::ENOENT as c_int)
            );
            assert_eq!(ida_find_first_range(&mut ida, 1025, 1098), 1025);
            assert_eq!(
                ida_alloc_range(&mut ida, 1000, 1024, bindings::GFP_KERNEL),
                1023
            );

            ida_destroy(&mut ida);
            assert_eq!(
                ida_find_first_range(&mut ida, 0, 2000),
                -(bindings::ENOENT as c_int)
            );
        }
    }
}
