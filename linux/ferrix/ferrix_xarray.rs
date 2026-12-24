// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the first stage of `lib/xarray.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_XARRAY`. This stage provides the
//! public load / find / erase / mark / order / delete-node helpers while the
//! low-level xas_* machinery remains in C for subsequent stages.

use core::ffi::c_void;

use kernel::{bindings, prelude::*};

const XAS_RESTART: *mut bindings::xa_node = 3usize as *mut bindings::xa_node;
const XA_ZERO_ENTRY: usize = (257usize << 2) | 2;
const XA_RETRY_ENTRY: usize = (256usize << 2) | 2;
const XA_CHUNK_SHIFT: u32 = 6;
const XA_CHUNK_SIZE: u32 = 1 << XA_CHUNK_SHIFT;
const XA_FLAGS_TRACK_FREE: bindings::gfp_t = 4;
const XA_FLAGS_ALLOC_WRAPPED: bindings::gfp_t = 16;
const XA_FLAGS_ACCOUNT: bindings::gfp_t = 32;
const __GFP_ACCOUNT_U32: bindings::gfp_t = 1 << 22;
const __GFP_DIRECT_RECLAIM_U32: bindings::gfp_t = 1 << 10;

unsafe extern "C" {
    fn rust_helper_ferrix_xarray_lock(xa: *mut bindings::xarray);
    fn rust_helper_ferrix_xarray_unlock(xa: *mut bindings::xarray);
    fn rust_helper_ferrix_xarray_lock_type(
        xa: *mut bindings::xarray,
        lock_type: c_uint,
    );
    fn rust_helper_ferrix_xarray_unlock_type(
        xa: *mut bindings::xarray,
        lock_type: c_uint,
    );
    fn rust_helper_ferrix_xarray_rcu_read_lock();
    fn rust_helper_ferrix_xarray_rcu_read_unlock();
    fn rust_helper_ferrix_xarray_init_flags(xa: *mut bindings::xarray, flags: bindings::gfp_t);
    fn rust_helper_ferrix_xarray_node_alloc(
        lru: *mut bindings::list_lru,
        gfp: bindings::gfp_t,
    ) -> *mut bindings::xa_node;
}

#[inline]
fn is_internal(entry: *const c_void) -> bool {
    ((entry as usize) & 3) == 2
}

#[inline]
fn is_zero(entry: *const c_void) -> bool {
    entry as usize == XA_ZERO_ENTRY
}

#[inline]
fn is_retry(entry: *const c_void) -> bool {
    entry as usize == XA_RETRY_ENTRY
}

#[inline]
fn is_sibling(entry: *const c_void) -> bool {
    is_internal(entry) && (entry as usize) < ((63usize << 2) | 2)
}

#[inline]
fn zero_to_null(entry: *mut c_void) -> *mut c_void {
    if entry as usize == XA_ZERO_ENTRY {
        core::ptr::null_mut()
    } else {
        entry
    }
}

#[inline]
fn xa_err(entry: *mut c_void) -> c_int {
    let val = entry as usize;
    let min_err = usize::MAX - (bindings::MAX_ERRNO as usize) + 1;
    let threshold = ((min_err << 2) | 2) as usize;
    if ((val & 3) == 2) && val >= threshold {
        ((val as isize) >> 2) as c_int
    } else {
        0
    }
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
fn xas_error(xas: &bindings::xa_state) -> c_int {
    xa_err(xas.xa_node as *mut c_void)
}

#[inline]
unsafe fn xas_result(xas: &mut bindings::xa_state, curr: *mut c_void) -> *mut c_void {
    if xas_error(xas) != 0 {
        xas.xa_node as *mut c_void
    } else {
        curr
    }
}

#[inline]
fn xas_retry(xas: &mut bindings::xa_state, entry: *mut c_void) -> bool {
    if is_zero(entry) {
        return true;
    }
    if !is_retry(entry) {
        return false;
    }
    xas.xa_node = XAS_RESTART;
    true
}

#[inline]
fn is_advanced(entry: *const c_void) -> bool {
    is_internal(entry) && (entry as usize) <= XA_RETRY_ENTRY
}

#[inline]
fn track_free(xa: *const bindings::xarray) -> bool {
    (unsafe { (*xa).xa_flags } & XA_FLAGS_TRACK_FREE) != 0
}

#[inline]
fn xa_error(err: c_int) -> *mut c_void {
    ((((err as isize) as usize) << 2) | 2) as *mut c_void
}

#[inline]
fn xas_set_err(xas: &mut bindings::xa_state, err: c_int) {
    xas.xa_node = xa_error(err) as *mut bindings::xa_node;
}

#[inline]
fn xas_invalid(xas: &bindings::xa_state) -> bool {
    ((xas.xa_node as usize) & 3) != 0
}

#[inline]
fn xas_sibling(xas: &bindings::xa_state) -> bool {
    let node = xas.xa_node;
    if node.is_null() {
        return false;
    }
    let shift = unsafe { (*node).shift } as u32;
    let mask = (XA_CHUNK_SIZE as usize)
        .wrapping_shl(shift)
        .wrapping_sub(1);
    (xas.xa_index & mask) > ((xas.xa_offset as usize).wrapping_shl(shift))
}

unsafe fn __xas_nomem(xas: &mut bindings::xa_state, mut gfp: bindings::gfp_t) -> bool {
    unsafe {
        if xas_error(xas) != -(bindings::ENOMEM as c_int) {
            bindings::xas_destroy(xas);
            return false;
        }
        if ((*xas.xa).xa_flags & XA_FLAGS_ACCOUNT) != 0 {
            gfp |= __GFP_ACCOUNT_U32;
        }
        let lock_type = (*xas.xa).xa_flags & 3;
        if (gfp & __GFP_DIRECT_RECLAIM_U32) != 0 {
            rust_helper_ferrix_xarray_unlock_type(xas.xa, lock_type);
            xas.xa_alloc = rust_helper_ferrix_xarray_node_alloc(xas.xa_lru, gfp);
            rust_helper_ferrix_xarray_lock_type(xas.xa, lock_type);
        } else {
            xas.xa_alloc = rust_helper_ferrix_xarray_node_alloc(xas.xa_lru, gfp);
        }
        if xas.xa_alloc.is_null() {
            return false;
        }
        (*xas.xa_alloc).parent = core::ptr::null_mut();
        xas.xa_node = XAS_RESTART;
        true
    }
}

unsafe fn __xa_cmpxchg_raw(
    xa: *mut bindings::xarray,
    index: c_ulong,
    old: *mut c_void,
    entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe {
        let mut xas = xas_init(xa, index);
        let mut curr;

        if is_advanced(entry) {
            return xa_error(-(bindings::EINVAL as c_int));
        }

        loop {
            curr = load_locked(&mut xas);
            if curr == old {
                bindings::xas_store(&mut xas, entry);
                if track_free(xa) && !entry.is_null() && curr.is_null() {
                    bindings::xas_clear_mark(&xas as *const bindings::xa_state, 0);
                }
            }
            if !__xas_nomem(&mut xas, gfp) {
                break;
            }
        }

        xas_result(&mut xas, curr)
    }
}

unsafe fn load_locked(xas: &mut bindings::xa_state) -> *mut c_void {
    unsafe { bindings::xas_load(xas) }
}

/// Load an entry from an XArray.
#[no_mangle]
pub extern "C" fn xa_load(xa: *mut bindings::xarray, index: c_ulong) -> *mut c_void {
    unsafe {
        let mut xas = xas_init(xa, index);
        let entry;

        rust_helper_ferrix_xarray_rcu_read_lock();
        loop {
            let raw = load_locked(&mut xas);
            let cur = zero_to_null(raw);
            if !xas_retry(&mut xas, cur) {
                entry = cur;
                break;
            }
        }
        rust_helper_ferrix_xarray_rcu_read_unlock();
        entry
    }
}

/// Erase an entry while holding the xa_lock.
#[no_mangle]
pub extern "C" fn __xa_erase(xa: *mut bindings::xarray, index: c_ulong) -> *mut c_void {
    unsafe {
        let mut xas = xas_init(xa, index);
        let curr = bindings::xas_store(&mut xas, core::ptr::null_mut());
        let ret = xas_result(&mut xas, zero_to_null(curr));
        ret
    }
}

/// Erase an entry from an XArray.
#[no_mangle]
pub extern "C" fn xa_erase(xa: *mut bindings::xarray, index: c_ulong) -> *mut c_void {
    unsafe {
        rust_helper_ferrix_xarray_lock(xa);
        let entry = __xa_erase(xa, index);
        rust_helper_ferrix_xarray_unlock(xa);
        entry
    }
}

/// Set a mark on an entry while holding the xa_lock.
#[no_mangle]
pub extern "C" fn __xa_set_mark(
    xa: *mut bindings::xarray,
    index: c_ulong,
    mark: bindings::xa_mark_t,
) {
    unsafe {
        let mut xas = xas_init(xa, index);
        let entry = load_locked(&mut xas);
        if !entry.is_null() {
            bindings::xas_set_mark(&xas as *const bindings::xa_state, mark);
        }
    }
}

/// Clear a mark on an entry while holding the xa_lock.
#[no_mangle]
pub extern "C" fn __xa_clear_mark(
    xa: *mut bindings::xarray,
    index: c_ulong,
    mark: bindings::xa_mark_t,
) {
    unsafe {
        let mut xas = xas_init(xa, index);
        let entry = load_locked(&mut xas);
        if !entry.is_null() {
            bindings::xas_clear_mark(&xas as *const bindings::xa_state, mark);
        }
    }
}

/// Set a mark on an entry.
#[no_mangle]
pub extern "C" fn xa_set_mark(
    xa: *mut bindings::xarray,
    index: c_ulong,
    mark: bindings::xa_mark_t,
) {
    unsafe {
        rust_helper_ferrix_xarray_lock(xa);
        __xa_set_mark(xa, index, mark);
        rust_helper_ferrix_xarray_unlock(xa);
    }
}

/// Clear a mark on an entry.
#[no_mangle]
pub extern "C" fn xa_clear_mark(
    xa: *mut bindings::xarray,
    index: c_ulong,
    mark: bindings::xa_mark_t,
) {
    unsafe {
        rust_helper_ferrix_xarray_lock(xa);
        __xa_clear_mark(xa, index, mark);
        rust_helper_ferrix_xarray_unlock(xa);
    }
}

/// Find the next entry matching a mark or XA_PRESENT filter.
#[no_mangle]
pub extern "C" fn xa_find(
    xa: *mut bindings::xarray,
    indexp: *mut c_ulong,
    max: c_ulong,
    filter: bindings::xa_mark_t,
) -> *mut c_void {
    unsafe {
        let mut xas = xas_init(xa, *indexp);
        let entry;

        rust_helper_ferrix_xarray_rcu_read_lock();
        loop {
            let cur = if filter < bindings::XA_MAX_MARKS {
                bindings::xas_find_marked(&mut xas, max, filter)
            } else {
                bindings::xas_find(&mut xas, max)
            };
            if !xas_retry(&mut xas, cur) {
                entry = cur;
                break;
            }
        }
        rust_helper_ferrix_xarray_rcu_read_unlock();

        if !entry.is_null() {
            *indexp = xas.xa_index;
        }
        entry
    }
}

/// Return the order of the entry represented by an xa_state.
#[no_mangle]
pub extern "C" fn xas_get_order(xas: *mut bindings::xa_state) -> c_int {
    unsafe {
        if (*xas).xa_node.is_null() {
            return 0;
        }

        let node = (*xas).xa_node;
        let mut order = 0u32;
        loop {
            let slot = (*xas).xa_offset as u32 + (1u32 << order);
            if slot >= XA_CHUNK_SIZE {
                break;
            }
            let entry = (*node).slots[slot as usize];
            if !is_sibling(entry) {
                break;
            }
            order += 1;
        }

        (order + (*node).shift as u32) as c_int
    }
}

/// Return the order of an entry at an index.
#[no_mangle]
pub extern "C" fn xa_get_order(xa: *mut bindings::xarray, index: c_ulong) -> c_int {
    unsafe {
        let mut xas = xas_init(xa, index);
        let mut order = 0;

        rust_helper_ferrix_xarray_rcu_read_lock();
        let entry = load_locked(&mut xas);
        if !entry.is_null() {
            order = xas_get_order(&mut xas);
        }
        rust_helper_ferrix_xarray_rcu_read_unlock();
        order
    }
}

/// Remove a node from the tree (workingset private interface).
#[no_mangle]
pub extern "C" fn xa_delete_node(
    node: *mut bindings::xa_node,
    update: bindings::xa_update_node_t,
) {
    unsafe {
        let mut xas: bindings::xa_state = core::mem::zeroed();
        xas.xa = (*node).array;
        xas.xa_index = ((*node).offset as usize) << ((*node).shift as u32 + XA_CHUNK_SHIFT);
        xas.xa_shift = ((*node).shift as u32 + XA_CHUNK_SHIFT) as u8;
        xas.xa_offset = (*node).offset;
        xas.xa_node = (*node).parent;
        xas.xa_update = update;
        bindings::xas_store(&mut xas, core::ptr::null_mut());
    }
}

/// Store an entry while holding the xa_lock.
#[no_mangle]
pub extern "C" fn __xa_store(
    xa: *mut bindings::xarray,
    index: c_ulong,
    mut entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe {
        let mut xas = xas_init(xa, index);
        let mut curr;

        if is_advanced(entry) {
            return xa_error(-(bindings::EINVAL as c_int));
        }
        if track_free(xa) && entry.is_null() {
            entry = XA_ZERO_ENTRY as *mut c_void;
        }

        loop {
            curr = bindings::xas_store(&mut xas, entry);
            if track_free(xa) {
                bindings::xas_clear_mark(&xas as *const bindings::xa_state, 0);
            }
            if !__xas_nomem(&mut xas, gfp) {
                break;
            }
        }

        xas_result(&mut xas, zero_to_null(curr))
    }
}

/// Store an entry in an XArray.
#[no_mangle]
pub extern "C" fn xa_store(
    xa: *mut bindings::xarray,
    index: c_ulong,
    entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe {
        rust_helper_ferrix_xarray_lock(xa);
        let curr = __xa_store(xa, index, entry, gfp);
        rust_helper_ferrix_xarray_unlock(xa);
        curr
    }
}

/// Conditionally replace an entry while holding the xa_lock.
#[no_mangle]
pub extern "C" fn __xa_cmpxchg(
    xa: *mut bindings::xarray,
    index: c_ulong,
    old: *mut c_void,
    entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe { zero_to_null(__xa_cmpxchg_raw(xa, index, old, entry, gfp)) }
}

/// Insert an entry if no entry is present (locked).
#[no_mangle]
pub extern "C" fn __xa_insert(
    xa: *mut bindings::xarray,
    index: c_ulong,
    mut entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        if entry.is_null() {
            entry = XA_ZERO_ENTRY as *mut c_void;
        }
        let curr = __xa_cmpxchg_raw(xa, index, core::ptr::null_mut(), entry, gfp);
        let errno = xa_err(curr);
        if errno != 0 {
            return errno;
        }
        if !curr.is_null() {
            -(bindings::EBUSY as c_int)
        } else {
            0
        }
    }
}

/// Find the next matching entry strictly after an index.
#[no_mangle]
pub extern "C" fn xa_find_after(
    xa: *mut bindings::xarray,
    indexp: *mut c_ulong,
    max: c_ulong,
    filter: bindings::xa_mark_t,
) -> *mut c_void {
    unsafe {
        let mut xas = xas_init(xa, (*indexp).wrapping_add(1));
        if xas.xa_index == 0 {
            return core::ptr::null_mut();
        }

        let mut entry;
        rust_helper_ferrix_xarray_rcu_read_lock();
        loop {
            let cur = if filter < bindings::XA_MAX_MARKS {
                bindings::xas_find_marked(&mut xas, max, filter)
            } else {
                bindings::xas_find(&mut xas, max)
            };
            entry = cur;
            if xas_invalid(&xas) {
                break;
            }
            if xas_sibling(&xas) {
                continue;
            }
            if !xas_retry(&mut xas, cur) {
                break;
            }
        }
        rust_helper_ferrix_xarray_rcu_read_unlock();

        if !entry.is_null() {
            *indexp = xas.xa_index;
        }
        entry
    }
}

/// Copy up to n matching entries from an XArray.
#[no_mangle]
pub extern "C" fn xa_extract(
    xa: *mut bindings::xarray,
    dst: *mut *mut c_void,
    start: c_ulong,
    max: c_ulong,
    n: c_uint,
    filter: bindings::xa_mark_t,
) -> c_uint {
    unsafe {
        if n == 0 {
            return 0;
        }

        let mut xas = xas_init(xa, start);
        let marked = filter < bindings::XA_MAX_MARKS;
        let mut i = 0u32;

        rust_helper_ferrix_xarray_rcu_read_lock();
        let mut entry = if marked {
            bindings::xas_find_marked(&mut xas, max, filter)
        } else {
            bindings::xas_find(&mut xas, max)
        };
        while !entry.is_null() && i < n {
            if !xas_retry(&mut xas, entry) {
                *dst.add(i as usize) = entry;
                i += 1;
                if i == n {
                    break;
                }
            }
            entry = if marked {
                bindings::xas_find_marked(&mut xas, max, filter)
            } else {
                bindings::xas_find(&mut xas, max)
            };
        }
        rust_helper_ferrix_xarray_rcu_read_unlock();

        i
    }
}

/// Allocate a free ID and store its entry (locked).
#[no_mangle]
pub extern "C" fn __xa_alloc(
    xa: *mut bindings::xarray,
    id: *mut u32,
    mut entry: *mut c_void,
    limit: bindings::xa_limit,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut xas = xas_init(xa, 0);

        if is_advanced(entry) {
            return -(bindings::EINVAL as c_int);
        }
        if !track_free(xa) {
            return -(bindings::EINVAL as c_int);
        }
        if entry.is_null() {
            entry = XA_ZERO_ENTRY as *mut c_void;
        }

        loop {
            xas.xa_index = limit.min as c_ulong;
            bindings::xas_find_marked(&mut xas, limit.max as c_ulong, 0);
            if xas.xa_node == XAS_RESTART {
                xas_set_err(&mut xas, -(bindings::EBUSY as c_int));
            } else {
                *id = xas.xa_index as u32;
            }
            bindings::xas_store(&mut xas, entry);
            bindings::xas_clear_mark(&xas as *const bindings::xa_state, 0);
            if !__xas_nomem(&mut xas, gfp) {
                break;
            }
        }

        xas_error(&xas)
    }
}

/// Cyclically allocate a free ID and store its entry (locked).
#[no_mangle]
pub extern "C" fn __xa_alloc_cyclic(
    xa: *mut bindings::xarray,
    id: *mut u32,
    entry: *mut c_void,
    mut limit: bindings::xa_limit,
    next: *mut u32,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let min = limit.min;
        if *next > limit.min {
            limit.min = *next;
        }
        let mut ret = __xa_alloc(xa, id, entry, limit, gfp);
        if (((*xa).xa_flags & XA_FLAGS_ALLOC_WRAPPED) != 0) && ret == 0 {
            (*xa).xa_flags &= !XA_FLAGS_ALLOC_WRAPPED;
            ret = 1;
        }

        if ret < 0 && limit.min > min {
            limit.min = min;
            ret = __xa_alloc(xa, id, entry, limit, gfp);
            if ret == 0 {
                ret = 1;
            }
        }

        if ret >= 0 {
            *next = (*id).wrapping_add(1);
            if *next == 0 {
                (*xa).xa_flags |= XA_FLAGS_ALLOC_WRAPPED;
            }
        }
        ret
    }
}

#[kunit_tests(ferrix_xarray)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    fn init_xa(xa: &mut bindings::xarray) {
        init_xa_flags(xa, 0);
    }

    fn init_xa_flags(xa: &mut bindings::xarray, flags: bindings::gfp_t) {
        unsafe {
            rust_helper_ferrix_xarray_init_flags(xa, flags);
        }
    }

    #[test]
    fn xarray_load_find_erase() {
        unsafe {
            let mut xa: bindings::xarray = core::mem::zeroed();
            init_xa(&mut xa);

            let p2 = 0x1000usize as *mut c_void;
            let p5 = 0x2000usize as *mut c_void;
            let p100 = 0x3000usize as *mut c_void;
            assert!(bindings::xa_store(&mut xa, 2, p2, bindings::GFP_KERNEL).is_null());
            assert!(bindings::xa_store(&mut xa, 5, p5, bindings::GFP_KERNEL).is_null());
            assert!(bindings::xa_store(&mut xa, 100, p100, bindings::GFP_KERNEL).is_null());

            assert_eq!(xa_load(&mut xa, 2), p2);
            assert_eq!(xa_load(&mut xa, 5), p5);
            assert_eq!(xa_load(&mut xa, 100), p100);
            assert!(xa_load(&mut xa, 3).is_null());

            let mut idx = 0;
            assert_eq!(
                xa_find(&mut xa, &mut idx, c_ulong::MAX, bindings::XA_PRESENT),
                p2
            );
            assert_eq!(idx, 2);
            idx = 3;
            assert_eq!(
                xa_find(&mut xa, &mut idx, c_ulong::MAX, bindings::XA_PRESENT),
                p5
            );
            assert_eq!(idx, 5);

            assert_eq!(xa_erase(&mut xa, 5), p5);
            assert!(xa_load(&mut xa, 5).is_null());
            assert!(xa_erase(&mut xa, 5).is_null());
            assert_eq!(xa_erase(&mut xa, 100), p100);
            bindings::xa_destroy(&mut xa);
        }
    }

    #[test]
    fn xarray_marks_and_order() {
        unsafe {
            let mut xa: bindings::xarray = core::mem::zeroed();
            init_xa(&mut xa);

            let p5 = 0x4000usize as *mut c_void;
            let p10 = 0x5000usize as *mut c_void;
            assert!(bindings::xa_store(&mut xa, 5, p5, bindings::GFP_KERNEL).is_null());
            assert!(bindings::xa_store(&mut xa, 10, p10, bindings::GFP_KERNEL).is_null());

            xa_set_mark(&mut xa, 5, 0);
            assert!(bindings::xa_get_mark(&mut xa, 5, 0));
            assert!(!bindings::xa_get_mark(&mut xa, 10, 0));

            let mut idx = 0;
            assert_eq!(
                xa_find(&mut xa, &mut idx, c_ulong::MAX, 0),
                p5
            );
            assert_eq!(idx, 5);
            xa_clear_mark(&mut xa, 5, 0);
            assert!(!bindings::xa_get_mark(&mut xa, 5, 0));

            assert_eq!(xa_get_order(&mut xa, 5), 0);
            assert_eq!(xa_get_order(&mut xa, 7), 0);

            assert!(bindings::xa_store_range(
                &mut xa,
                16,
                19,
                p5,
                bindings::GFP_KERNEL
            )
            .is_null());
            assert_eq!(xa_get_order(&mut xa, 16), 2);
            assert_eq!(xa_load(&mut xa, 18), p5);
            bindings::xa_destroy(&mut xa);
        }
    }

    #[test]
    fn xarray_store_cmpxchg_insert() {
        unsafe {
            let mut xa: bindings::xarray = core::mem::zeroed();
            init_xa(&mut xa);

            let p1 = 0x6000usize as *mut c_void;
            let p2 = 0x7000usize as *mut c_void;
            let p3 = 0x8000usize as *mut c_void;
            let p4 = 0x9000usize as *mut c_void;

            assert!(xa_store(&mut xa, 3, p1, bindings::GFP_KERNEL).is_null());
            assert_eq!(xa_store(&mut xa, 3, p2, bindings::GFP_KERNEL), p1);
            assert_eq!(xa_load(&mut xa, 3), p2);

            assert_eq!(
                __xa_cmpxchg(&mut xa, 3, p2, p3, bindings::GFP_KERNEL),
                p2
            );
            assert_eq!(xa_load(&mut xa, 3), p3);
            assert_eq!(
                __xa_cmpxchg(&mut xa, 3, p2, p4, bindings::GFP_KERNEL),
                p3
            );
            assert_eq!(xa_load(&mut xa, 3), p3);

            assert_eq!(__xa_insert(&mut xa, 4, p4, bindings::GFP_KERNEL), 0);
            assert_eq!(
                __xa_insert(&mut xa, 4, p1, bindings::GFP_KERNEL),
                -(bindings::EBUSY as c_int)
            );
            assert_eq!(xa_load(&mut xa, 4), p4);
            assert_eq!(xa_erase(&mut xa, 4), p4);
            bindings::xa_destroy(&mut xa);
        }
    }

    #[test]
    fn xarray_alloc_find_after_extract() {
        unsafe {
            let mut xa: bindings::xarray = core::mem::zeroed();
            init_xa_flags(&mut xa, bindings::XA_FLAGS_ALLOC);

            let p0 = 0xa000usize as *mut c_void;
            let p1 = 0xb000usize as *mut c_void;
            let p2 = 0xc000usize as *mut c_void;
            let p3 = 0xd000usize as *mut c_void;

            let limit = bindings::xa_limit { min: 0, max: 10 };
            let mut id = 99u32;
            assert_eq!(
                __xa_alloc(&mut xa, &mut id, p0, limit, bindings::GFP_KERNEL),
                0
            );
            assert_eq!(id, 0);
            assert_eq!(
                __xa_alloc(&mut xa, &mut id, p1, limit, bindings::GFP_KERNEL),
                0
            );
            assert_eq!(id, 1);
            assert_eq!(
                __xa_alloc(&mut xa, &mut id, p2, limit, bindings::GFP_KERNEL),
                0
            );
            assert_eq!(id, 2);

            let mut next = 11u32;
            assert_eq!(
                __xa_alloc_cyclic(
                    &mut xa,
                    &mut id,
                    p3,
                    limit,
                    &mut next,
                    bindings::GFP_KERNEL
                ),
                1
            );
            assert_eq!(id, 3);
            assert_eq!(next, 4);

            xa_set_mark(&mut xa, 0, 1);

            let mut idx = 0;
            assert_eq!(
                xa_find_after(
                    &mut xa,
                    &mut idx,
                    20,
                    bindings::XA_PRESENT
                ),
                p1
            );
            assert_eq!(idx, 1);

            let mut dst = [core::ptr::null_mut::<c_void>(); 8];
            let n = xa_extract(
                &mut xa,
                dst.as_mut_ptr(),
                0,
                10,
                8,
                bindings::XA_PRESENT,
            );
            assert_eq!(n, 4);
            assert_eq!(dst[0], p0);
            assert_eq!(dst[1], p1);
            assert_eq!(dst[2], p2);
            assert_eq!(dst[3], p3);

            let mut marked = [core::ptr::null_mut::<c_void>(); 8];
            let n = xa_extract(&mut xa, marked.as_mut_ptr(), 0, 10, 8, 1);
            assert_eq!(n, 1);
            assert_eq!(marked[0], p0);
            bindings::xa_destroy(&mut xa);
        }
    }
}
