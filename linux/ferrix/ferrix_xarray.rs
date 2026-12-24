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

unsafe extern "C" {
    fn rust_helper_ferrix_xarray_lock(xa: *mut bindings::xarray);
    fn rust_helper_ferrix_xarray_unlock(xa: *mut bindings::xarray);
    fn rust_helper_ferrix_xarray_rcu_read_lock();
    fn rust_helper_ferrix_xarray_rcu_read_unlock();
    fn rust_helper_ferrix_xarray_init_flags(xa: *mut bindings::xarray, flags: bindings::gfp_t);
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

#[kunit_tests(ferrix_xarray)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    fn init_xa(xa: &mut bindings::xarray) {
        unsafe {
            rust_helper_ferrix_xarray_init_flags(xa, 0);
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
}
