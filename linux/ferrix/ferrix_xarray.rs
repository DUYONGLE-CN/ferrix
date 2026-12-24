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
const XA_FLAGS_ZERO_BUSY: bindings::gfp_t = 8;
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
    fn rust_helper_ferrix_xarray_node_rcu_free(node: *mut bindings::xa_node);
    fn rust_helper_ferrix_xarray_node_call_rcu(node: *mut bindings::xa_node);
    fn rust_helper_ferrix_xarray_lock_irqsave(
        xa: *mut bindings::xarray,
        flags: *mut c_ulong,
    );
    fn rust_helper_ferrix_xarray_unlock_irqrestore(
        xa: *mut bindings::xarray,
        flags: c_ulong,
    );
    fn rust_helper_ferrix_xarray_warn_on(condition: c_int);
    fn rust_helper_ferrix_xarray_warn_on_once(condition: c_int);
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

const XAS_BOUNDS: *mut bindings::xa_node = 1usize as *mut bindings::xa_node;
const XA_RETRY_PTR: *mut c_void = XA_RETRY_ENTRY as *mut c_void;
const XA_CHUNK_MASK: u32 = XA_CHUNK_SIZE - 1;

#[inline]
fn xa_is_value(entry: *const c_void) -> bool {
    ((entry as usize) & 1) != 0
}

#[inline]
fn xa_is_node(entry: *const c_void) -> bool {
    is_internal(entry) && (entry as usize) > 4096
}

#[inline]
unsafe fn xa_to_node(entry: *const c_void) -> *mut bindings::xa_node {
    ((entry as usize).wrapping_sub(2)) as *mut bindings::xa_node
}

#[inline]
fn xa_to_sibling(entry: *const c_void) -> usize {
    (entry as usize) >> 2
}

#[inline]
fn xa_marked(xa: *const bindings::xarray, mark: bindings::xa_mark_t) -> bool {
    let bit = 1u32 << (24 + mark);
    (unsafe { (*xa).xa_flags } & bit) != 0
}

#[inline]
fn xa_mark_set(xa: *mut bindings::xarray, mark: bindings::xa_mark_t) {
    unsafe {
        let bit = 1u32 << (24 + mark);
        if ((*xa).xa_flags & bit) == 0 {
            (*xa).xa_flags |= bit;
        }
    }
}

#[inline]
fn xa_mark_clear(xa: *mut bindings::xarray, mark: bindings::xa_mark_t) {
    unsafe {
        let bit = 1u32 << (24 + mark);
        if ((*xa).xa_flags & bit) != 0 {
            (*xa).xa_flags &= !bit;
        }
    }
}

#[inline]
unsafe fn xa_head(xa: *mut bindings::xarray) -> *mut c_void {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*xa).xa_head)) }
}

#[inline]
unsafe fn node_marks_ptr(node: *mut bindings::xa_node, mark: bindings::xa_mark_t) -> *mut c_ulong {
    unsafe { (*node).__bindgen_anon_2.marks[mark as usize].as_mut_ptr() }
}

#[inline]
unsafe fn node_get_mark(
    node: *mut bindings::xa_node,
    offset: u32,
    mark: bindings::xa_mark_t,
) -> bool {
    unsafe {
        let p = node_marks_ptr(node, mark);
        ((*p.add((offset / 64) as usize)) >> (offset % 64)) & 1 != 0
    }
}

#[inline]
unsafe fn node_set_mark(
    node: *mut bindings::xa_node,
    offset: u32,
    mark: bindings::xa_mark_t,
) -> bool {
    unsafe {
        let p = node_marks_ptr(node, mark).add((offset / 64) as usize);
        let bit = 1usize << (offset % 64);
        let old = ((*p) & bit) != 0;
        *p |= bit;
        old
    }
}

#[inline]
unsafe fn node_clear_mark(
    node: *mut bindings::xa_node,
    offset: u32,
    mark: bindings::xa_mark_t,
) -> bool {
    unsafe {
        let p = node_marks_ptr(node, mark).add((offset / 64) as usize);
        let bit = 1usize << (offset % 64);
        let old = ((*p) & bit) != 0;
        *p &= !bit;
        old
    }
}

#[inline]
unsafe fn node_any_mark(node: *mut bindings::xa_node, mark: bindings::xa_mark_t) -> bool {
    unsafe {
        let p = node_marks_ptr(node, mark);
        *p != 0
    }
}

#[inline]
unsafe fn node_mark_all(node: *mut bindings::xa_node, mark: bindings::xa_mark_t) {
    unsafe {
        let p = node_marks_ptr(node, mark);
        *p = usize::MAX;
    }
}

#[inline]
fn xas_valid(xas: &bindings::xa_state) -> bool {
    !xas_invalid(xas)
}

#[inline]
fn xas_not_node(node: *mut bindings::xa_node) -> bool {
    ((node as usize) & 3) != 0 || node.is_null()
}

#[inline]
fn xas_frozen(node: *mut bindings::xa_node) -> bool {
    ((node as usize) & 2) != 0
}

#[inline]
fn set_bounds(xas: &mut bindings::xa_state) -> *mut c_void {
    xas.xa_node = XAS_BOUNDS;
    core::ptr::null_mut()
}

#[inline]
fn get_offset(index: c_ulong, node: *mut bindings::xa_node) -> u32 {
    ((index >> (unsafe { (*node).shift } as u32)) & XA_CHUNK_MASK as c_ulong) as u32
}

#[inline]
fn xas_set_offset(xas: &mut bindings::xa_state) {
    xas.xa_offset = get_offset(xas.xa_index, xas.xa_node) as u8;
}

#[inline]
fn xas_move_index(xas: &mut bindings::xa_state, offset: c_ulong) {
    let shift = unsafe { (*xas.xa_node).shift } as u32;
    xas.xa_index &= !((XA_CHUNK_MASK as c_ulong).wrapping_shl(shift));
    xas.xa_index = xas.xa_index.wrapping_add(offset.wrapping_shl(shift));
}

#[inline]
fn xas_next_offset(xas: &mut bindings::xa_state) {
    xas.xa_offset = xas.xa_offset.wrapping_add(1);
    let off = xas.xa_offset as c_ulong;
    xas_move_index(xas, off);
}

#[inline]
fn xas_top(node: *mut bindings::xa_node) -> bool {
    (node as usize) <= (XAS_RESTART as usize)
}

#[inline]
fn max_index(entry: *mut c_void) -> c_ulong {
    if !xa_is_node(entry) {
        return 0;
    }
    let node = unsafe { xa_to_node(entry) };
    let shift = unsafe { (*node).shift } as u32;
    (XA_CHUNK_SIZE as c_ulong)
        .wrapping_shl(shift)
        .wrapping_sub(1)
}

#[inline]
unsafe fn xas_find_chunk(
    xas: *mut bindings::xa_state,
    advance: bool,
    mark: bindings::xa_mark_t,
) -> u32 {
    unsafe {
        let node = (*xas).xa_node;
        let addr = node_marks_ptr(node, mark);
        let mut offset = (*xas).xa_offset as u32;
        if advance {
            offset = offset.wrapping_add(1);
        }
        if offset < XA_CHUNK_SIZE {
            let data = *addr & usize::MAX.wrapping_shl(offset);
            if data != 0 {
                return data.trailing_zeros();
            }
        }
        XA_CHUNK_SIZE
    }
}

unsafe fn xas_reload(xas: &mut bindings::xa_state) -> *mut c_void {
    unsafe {
        let node = xas.xa_node;
        if node.is_null() {
            return xa_head(xas.xa);
        }
        let mut offset = ((xas.xa_index >> ((*node).shift as u32)) & XA_CHUNK_MASK as c_ulong) as u32;
        let mut entry = (*node).slots[offset as usize];
        if is_sibling(entry) {
            offset = xa_to_sibling(entry) as u32;
            entry = (*node).slots[offset as usize];
        }
        entry
    }
}

unsafe fn xas_descend(xas: &mut bindings::xa_state, node: *mut bindings::xa_node) -> *mut c_void {
    unsafe {
        let mut offset = get_offset(xas.xa_index, node);
        let mut entry = (*node).slots[offset as usize];
        xas.xa_node = node;
        while is_sibling(entry) {
            offset = xa_to_sibling(entry) as u32;
            entry = (*node).slots[offset as usize];
            if (*node).shift != 0 && xa_is_node(entry) {
                entry = XA_RETRY_PTR;
            }
        }
        xas.xa_offset = offset as u8;
        entry
    }
}

unsafe fn xas_start(xas: &mut bindings::xa_state) -> *mut c_void {
    unsafe {
        if xas_valid(xas) {
            return xas_reload(xas);
        }
        if xas_error(xas) != 0 {
            return core::ptr::null_mut();
        }

        let entry = xa_head(xas.xa);
        if !xa_is_node(entry) {
            if xas.xa_index != 0 {
                return set_bounds(xas);
            }
        } else {
            let node = xa_to_node(entry);
            if (xas.xa_index >> ((*node).shift as u32)) > XA_CHUNK_MASK as c_ulong {
                return set_bounds(xas);
            }
        }

        xas.xa_node = core::ptr::null_mut();
        entry
    }
}

/// Load an entry using an xa_state cursor (advanced API).
#[no_mangle]
pub extern "C" fn xas_load(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        let mut entry = xas_start(&mut *xas);
        while xa_is_node(entry) {
            let node = xa_to_node(entry);
            if (*xas).xa_shift > (*node).shift {
                break;
            }
            entry = xas_descend(&mut *xas, node);
            if (*node).shift == 0 {
                break;
            }
        }
        entry
    }
}

/// Return the state of a mark on the current xa_state position.
#[no_mangle]
pub extern "C" fn xas_get_mark(
    xas: *const bindings::xa_state,
    mark: bindings::xa_mark_t,
) -> bool {
    unsafe {
        let x = &*xas;
        if xas_invalid(x) {
            return false;
        }
        if x.xa_node.is_null() {
            return xa_marked(x.xa, mark);
        }
        node_get_mark(x.xa_node, x.xa_offset as u32, mark)
    }
}

/// Set a mark on the current entry and propagate it to parents.
#[no_mangle]
pub extern "C" fn xas_set_mark(
    xas: *const bindings::xa_state,
    mark: bindings::xa_mark_t,
) {
    unsafe {
        let x = &*xas;
        if xas_invalid(x) {
            return;
        }
        let mut node = x.xa_node;
        let mut offset = x.xa_offset as u32;
        while !node.is_null() {
            if node_set_mark(node, offset, mark) {
                return;
            }
            offset = (*node).offset as u32;
            node = (*node).parent;
        }
        if !xa_marked(x.xa, mark) {
            xa_mark_set(x.xa, mark);
        }
    }
}

/// Clear a mark on the current entry and propagate clearing to parents.
#[no_mangle]
pub extern "C" fn xas_clear_mark(
    xas: *const bindings::xa_state,
    mark: bindings::xa_mark_t,
) {
    unsafe {
        let x = &*xas;
        if xas_invalid(x) {
            return;
        }
        let mut node = x.xa_node;
        let mut offset = x.xa_offset as u32;
        while !node.is_null() {
            if !node_clear_mark(node, offset, mark) {
                return;
            }
            if node_any_mark(node, mark) {
                return;
            }
            offset = (*node).offset as u32;
            node = (*node).parent;
        }
        if xa_marked(x.xa, mark) {
            xa_mark_clear(x.xa, mark);
        }
    }
}

/// Initialise all marks at the current xa_state position.
#[no_mangle]
pub extern "C" fn xas_init_marks(xas: *const bindings::xa_state) {
    unsafe {
        let mark_max = bindings::XA_MAX_MARKS - 1;
        for mark in 0..=mark_max {
            if track_free((*xas).xa) && mark == 0 {
                xas_set_mark(xas, mark);
            } else {
                xas_clear_mark(xas, mark);
            }
        }
    }
}

/// Query whether a mark is set at an index.
#[no_mangle]
pub extern "C" fn xa_get_mark(
    xa: *mut bindings::xarray,
    index: c_ulong,
    mark: bindings::xa_mark_t,
) -> bool {
    unsafe {
        let mut xas = xas_init(xa, index);
        let mut found = false;

        rust_helper_ferrix_xarray_rcu_read_lock();
        let mut entry = xas_start(&mut xas);
        while xas_get_mark(&xas as *const bindings::xa_state, mark) {
            if !xa_is_node(entry) {
                found = true;
                break;
            }
            entry = xas_descend(&mut xas, xa_to_node(entry));
        }
        rust_helper_ferrix_xarray_rcu_read_unlock();
        found
    }
}

/// Pause a forward walk before dropping the lock.
#[no_mangle]
pub extern "C" fn xas_pause(xas: *mut bindings::xa_state) {
    unsafe {
        let x = &mut *xas;
        if xas_invalid(x) {
            return;
        }
        let node = x.xa_node;
        x.xa_node = XAS_RESTART;
        if !node.is_null() {
            let mut offset = x.xa_offset as usize;
            loop {
                offset += 1;
                if offset >= XA_CHUNK_SIZE as usize {
                    break;
                }
                let entry = (*node).slots[offset];
                if !is_sibling(entry) {
                    break;
                }
            }
            let shift = (*node).shift as u32;
            x.xa_index &= usize::MAX.wrapping_shl(shift);
            let delta = (offset.wrapping_sub(x.xa_offset as usize)).wrapping_shl(shift);
            x.xa_index = x.xa_index.wrapping_add(delta);
            if x.xa_index == 0 {
                x.xa_node = XAS_BOUNDS;
            }
        } else {
            x.xa_index = x.xa_index.wrapping_add(1);
        }
    }
}

/// Find the previous entry in the XArray.
#[no_mangle]
pub extern "C" fn __xas_prev(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        let x = &mut *xas;
        if !xas_frozen(x.xa_node) {
            x.xa_index = x.xa_index.wrapping_sub(1);
        }
        if x.xa_node.is_null() {
            return set_bounds(x);
        }
        if xas_not_node(x.xa_node) {
            return xas_load(xas);
        }
        if x.xa_offset as u32 != get_offset(x.xa_index, x.xa_node) {
            x.xa_offset = x.xa_offset.wrapping_sub(1);
        }
        while x.xa_offset == 255 {
            x.xa_offset = (*x.xa_node).offset.wrapping_sub(1);
            x.xa_node = (*x.xa_node).parent;
            if x.xa_node.is_null() {
                return set_bounds(x);
            }
        }
        loop {
            let entry = (*x.xa_node).slots[x.xa_offset as usize];
            if !xa_is_node(entry) {
                return entry;
            }
            x.xa_node = xa_to_node(entry);
            xas_set_offset(x);
        }
    }
}

/// Find the next entry in the XArray.
#[no_mangle]
pub extern "C" fn __xas_next(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        let x = &mut *xas;
        if !xas_frozen(x.xa_node) {
            x.xa_index = x.xa_index.wrapping_add(1);
        }
        if x.xa_node.is_null() {
            return set_bounds(x);
        }
        if xas_not_node(x.xa_node) {
            return xas_load(xas);
        }
        if x.xa_offset as u32 != get_offset(x.xa_index, x.xa_node) {
            x.xa_offset = x.xa_offset.wrapping_add(1);
        }
        while x.xa_offset as u32 == XA_CHUNK_SIZE {
            x.xa_offset = (*x.xa_node).offset.wrapping_add(1);
            x.xa_node = (*x.xa_node).parent;
            if x.xa_node.is_null() {
                return set_bounds(x);
            }
        }
        loop {
            let entry = (*x.xa_node).slots[x.xa_offset as usize];
            if !xa_is_node(entry) {
                return entry;
            }
            x.xa_node = xa_to_node(entry);
            xas_set_offset(x);
        }
    }
}

/// Find the next present entry in an XArray.
#[no_mangle]
pub extern "C" fn xas_find(xas: *mut bindings::xa_state, max: c_ulong) -> *mut c_void {
    unsafe {
        let x = &mut *xas;

        if xas_error(x) != 0 || x.xa_node == XAS_BOUNDS {
            return core::ptr::null_mut();
        }
        if x.xa_index > max {
            return set_bounds(x);
        }

        if x.xa_node.is_null() {
            x.xa_index = 1;
            return set_bounds(x);
        } else if x.xa_node == XAS_RESTART {
            let entry = xas_load(xas);
            if !entry.is_null() || xas_not_node(x.xa_node) {
                return entry;
            }
        } else if x.xa_offset as u32 != get_offset(x.xa_index, x.xa_node) {
            if (*x.xa_node).shift == 0 {
                x.xa_offset = (((x.xa_index.wrapping_sub(1)) & XA_CHUNK_MASK as c_ulong) + 1) as u8;
            } else {
                x.xa_offset = get_offset(x.xa_index, x.xa_node) as u8;
            }
        }

        xas_next_offset(x);

        while !x.xa_node.is_null() && x.xa_index <= max {
            if x.xa_offset as u32 == XA_CHUNK_SIZE {
                x.xa_offset = (*x.xa_node).offset.wrapping_add(1);
                x.xa_node = (*x.xa_node).parent;
                continue;
            }

            let entry = (*x.xa_node).slots[x.xa_offset as usize];
            if xa_is_node(entry) {
                x.xa_node = xa_to_node(entry);
                x.xa_offset = 0;
                continue;
            }
            if !entry.is_null() && !is_sibling(entry) {
                return entry;
            }

            xas_next_offset(x);
        }

        if x.xa_node.is_null() {
            x.xa_node = XAS_BOUNDS;
        }
        core::ptr::null_mut()
    }
}

/// Find the next marked entry in an XArray.
#[no_mangle]
pub extern "C" fn xas_find_marked(
    xas: *mut bindings::xa_state,
    max: c_ulong,
    mark: bindings::xa_mark_t,
) -> *mut c_void {
    unsafe {
        let x = &mut *xas;
        let mut advance = true;
        let mut entry;

        if xas_error(x) != 0 {
            return core::ptr::null_mut();
        }
        if x.xa_index > max {
            x.xa_node = XAS_RESTART;
            return core::ptr::null_mut();
        }

        if x.xa_node.is_null() {
            x.xa_index = 1;
            if x.xa_index > max {
                x.xa_node = XAS_RESTART;
                return core::ptr::null_mut();
            }
            return set_bounds(x);
        } else if xas_top(x.xa_node) {
            advance = false;
            entry = xa_head(x.xa);
            x.xa_node = core::ptr::null_mut();
            if x.xa_index > max_index(entry) {
                if x.xa_index > max {
                    x.xa_node = XAS_RESTART;
                    return core::ptr::null_mut();
                }
                return set_bounds(x);
            }
            if !xa_is_node(entry) {
                if xa_marked(x.xa, mark) {
                    return entry;
                }
                x.xa_index = 1;
                if x.xa_index > max {
                    x.xa_node = XAS_RESTART;
                    return core::ptr::null_mut();
                }
                return set_bounds(x);
            }
            x.xa_node = xa_to_node(entry);
            x.xa_offset = (x.xa_index >> ((*x.xa_node).shift as u32)) as u8;
        }

        while x.xa_index <= max {
            if x.xa_offset as u32 == XA_CHUNK_SIZE {
                x.xa_offset = (*x.xa_node).offset.wrapping_add(1);
                x.xa_node = (*x.xa_node).parent;
                if x.xa_node.is_null() {
                    break;
                }
                advance = false;
                continue;
            }

            if !advance {
                entry = (*x.xa_node).slots[x.xa_offset as usize];
                if is_sibling(entry) {
                    x.xa_offset = xa_to_sibling(entry) as u8;
                    let off = x.xa_offset as c_ulong;
                    xas_move_index(x, off);
                }
            }

            let offset = xas_find_chunk(xas, advance, mark);
            if offset > x.xa_offset as u32 {
                advance = false;
                xas_move_index(x, offset as c_ulong);
                if x.xa_index.wrapping_sub(1) >= max {
                    x.xa_node = XAS_RESTART;
                    return core::ptr::null_mut();
                }
                x.xa_offset = offset as u8;
                if offset == XA_CHUNK_SIZE {
                    continue;
                }
            }

            entry = (*x.xa_node).slots[x.xa_offset as usize];
            if entry.is_null() && !(track_free(x.xa) && mark == 0) {
                continue;
            }
            if is_sibling(entry) {
                continue;
            }
            if !xa_is_node(entry) {
                return entry;
            }
            x.xa_node = xa_to_node(entry);
            xas_set_offset(x);
        }

        if x.xa_index > max {
            x.xa_node = XAS_RESTART;
            return core::ptr::null_mut();
        }
        set_bounds(x)
    }
}

/// Find the next present entry in the range described by an xa_state.
#[no_mangle]
pub extern "C" fn xas_find_conflict(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        let x = &mut *xas;

        if xas_error(x) != 0 {
            return core::ptr::null_mut();
        }
        if x.xa_node.is_null() {
            return core::ptr::null_mut();
        }

        if xas_top(x.xa_node) {
            let mut curr = xas_start(x);
            if curr.is_null() {
                return core::ptr::null_mut();
            }
            while xa_is_node(curr) {
                let node = xa_to_node(curr);
                curr = xas_descend(x, node);
            }
            if !curr.is_null() {
                return curr;
            }
        }

        if (*x.xa_node).shift > x.xa_shift {
            return core::ptr::null_mut();
        }

        loop {
            if (*x.xa_node).shift == x.xa_shift {
                if (x.xa_offset & x.xa_sibs) == x.xa_sibs {
                    break;
                }
            } else if x.xa_offset as u32 == XA_CHUNK_MASK {
                x.xa_offset = (*x.xa_node).offset;
                x.xa_node = (*x.xa_node).parent;
                if x.xa_node.is_null() {
                    break;
                }
                continue;
            }

            x.xa_offset = x.xa_offset.wrapping_add(1);
            let mut curr = (*x.xa_node).slots[x.xa_offset as usize];
            if is_sibling(curr) {
                continue;
            }
            while xa_is_node(curr) {
                x.xa_node = xa_to_node(curr);
                x.xa_offset = 0;
                curr = (*x.xa_node).slots[0];
            }
            if !curr.is_null() {
                return curr;
            }
        }

        x.xa_offset = x.xa_offset.wrapping_sub(x.xa_sibs);
        core::ptr::null_mut()
    }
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

#[inline]
fn xa_zero_busy(xa: *const bindings::xarray) -> bool {
    (unsafe { (*xa).xa_flags } & XA_FLAGS_ZERO_BUSY) != 0
}

#[inline]
unsafe fn xa_to_sibling_ptr(offset: usize) -> *mut c_void {
    (((offset << 2) | 2) as usize) as *mut c_void
}

#[inline]
fn xa_mk_node(node: *mut bindings::xa_node) -> *mut c_void {
    ((node as usize) | 2) as *mut c_void
}

#[inline]
fn xas_is_node(xas: &bindings::xa_state) -> bool {
    xas_valid(xas) && !xas.xa_node.is_null()
}

#[inline]
fn xas_size(xas: &bindings::xa_state) -> usize {
    (xas.xa_sibs as usize + 1).wrapping_shl(xas.xa_shift as u32)
}

#[inline]
fn xas_max(xas: &bindings::xa_state) -> c_ulong {
    let mut max = xas.xa_index;
    if xas.xa_shift != 0 || xas.xa_sibs != 0 {
        let mask = xas_size(xas).wrapping_sub(1) as c_ulong;
        max |= mask;
        if mask == max {
            max = max.wrapping_add(1);
        }
    }
    max
}

#[inline]
unsafe fn xa_node_free(node: *mut bindings::xa_node) {
    unsafe {
        rust_helper_ferrix_xarray_node_call_rcu(node);
    }
}

#[inline]
unsafe fn xas_update(xas: *mut bindings::xa_state, node: *mut bindings::xa_node) {
    unsafe {
        if let Some(update) = (*xas).xa_update {
            update(node);
        }
    }
}

unsafe fn xas_squash_marks(xas: *mut bindings::xa_state) {
    unsafe {
        let x = &*xas;
        let node = x.xa_node;
        let start = x.xa_offset as usize + 1;
        let limit = start + x.xa_sibs as usize;
        let mark_max = bindings::XA_MAX_MARKS - 1;
        for mark in 0..=mark_max {
            let p = node_marks_ptr(node, mark);
            let word = *p;
            let mut any = false;
            for i in start..limit {
                if i < 64 && ((word >> i) & 1) != 0 {
                    any = true;
                    break;
                }
            }
            if any {
                *p |= 1usize << (x.xa_offset as usize);
                let mut mask = 0usize;
                for i in start..start + x.xa_sibs as usize {
                    if i < 64 {
                        mask |= 1usize << i;
                    }
                }
                *p &= !mask;
            }
        }
    }
}

unsafe fn xas_alloc(xas: *mut bindings::xa_state, shift: u32) -> *mut bindings::xa_node {
    unsafe {
        let x = &mut *xas;
        let parent = x.xa_node;
        let mut node = x.xa_alloc;

        if xas_invalid(x) {
            return core::ptr::null_mut();
        }

        if !node.is_null() {
            x.xa_alloc = core::ptr::null_mut();
        } else {
            let mut gfp = bindings::GFP_NOWAIT;
            if ((*x.xa).xa_flags & XA_FLAGS_ACCOUNT) != 0 {
                gfp |= __GFP_ACCOUNT_U32;
            }
            node = rust_helper_ferrix_xarray_node_alloc(x.xa_lru, gfp);
            if node.is_null() {
                xas_set_err(x, -(bindings::ENOMEM as c_int));
                return core::ptr::null_mut();
            }
        }

        if !parent.is_null() {
            (*node).offset = x.xa_offset;
            (*parent).count = (*parent).count.wrapping_add(1);
            xas_update(xas, parent);
        }
        (*node).shift = shift as u8;
        (*node).count = 0;
        (*node).nr_values = 0;
        (*node).parent = x.xa_node;
        (*node).array = x.xa;
        node
    }
}

unsafe fn xas_shrink(xas: *mut bindings::xa_state) {
    unsafe {
        let x = &mut *xas;
        let xa = x.xa;
        let mut node = x.xa_node;

        loop {
            if (*node).count != 1 {
                break;
            }
            let mut entry = (*node).slots[0];
            if entry.is_null() {
                break;
            }
            if !xa_is_node(entry) && (*node).shift != 0 {
                break;
            }
            if xa_zero_busy(xa) {
                entry = zero_to_null(entry);
            }
            x.xa_node = XAS_BOUNDS;

            (*xa).xa_head = entry;
            if track_free(xa) && !node_get_mark(node, 0, 0) {
                xa_mark_clear(xa, 0);
            }

            (*node).count = 0;
            (*node).nr_values = 0;
            if !xa_is_node(entry) {
                (*node).slots[0] = XA_RETRY_PTR;
            }
            xas_update(xas, node);
            if xa_is_node(entry) {
                (*xa_to_node(entry)).parent = core::ptr::null_mut();
            }
            xa_node_free(node);
            if !xa_is_node(entry) {
                break;
            }
            node = xa_to_node(entry);
        }
    }
}

unsafe fn xas_delete_node(xas: *mut bindings::xa_state) {
    unsafe {
        let x = &mut *xas;
        let mut node = x.xa_node;

        loop {
            if (*node).count != 0 {
                break;
            }
            let parent = (*node).parent;
            x.xa_node = parent;
            x.xa_offset = (*node).offset;
            xa_node_free(node);
            if parent.is_null() {
                (*x.xa).xa_head = core::ptr::null_mut();
                x.xa_node = XAS_BOUNDS;
                return;
            }
            (*parent).slots[x.xa_offset as usize] = core::ptr::null_mut();
            (*parent).count = (*parent).count.wrapping_sub(1);
            node = parent;
            xas_update(xas, node);
        }

        if (*node).parent.is_null() {
            xas_shrink(xas);
        }
    }
}

unsafe fn xas_free_nodes(xas: *mut bindings::xa_state, top: *mut bindings::xa_node) {
    unsafe {
        let mut node = top;
        let mut offset = 0usize;

        loop {
            let entry = (*node).slots[offset];
            if (*node).shift != 0 && xa_is_node(entry) {
                node = xa_to_node(entry);
                offset = 0;
                continue;
            }
            if !entry.is_null() {
                (*node).slots[offset] = XA_RETRY_PTR;
            }
            offset += 1;
            while offset == XA_CHUNK_SIZE as usize {
                let parent = (*node).parent;
                offset = (*node).offset as usize + 1;
                (*node).count = 0;
                (*node).nr_values = 0;
                xas_update(xas, node);
                xa_node_free(node);
                if node == top {
                    return;
                }
                node = parent;
            }
        }
    }
}

unsafe fn xas_expand(xas: *mut bindings::xa_state, mut head: *mut c_void) -> c_int {
    unsafe {
        let x = &mut *xas;
        let xa = x.xa;
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut shift: u32 = 0;
        let max = xas_max(x);

        if head.is_null() {
            if max == 0 {
                return 0;
            }
            while (max >> shift) >= XA_CHUNK_SIZE as c_ulong {
                shift += XA_CHUNK_SHIFT;
            }
            return (shift + XA_CHUNK_SHIFT) as c_int;
        } else if xa_is_node(head) {
            node = xa_to_node(head);
            shift = (*node).shift as u32 + XA_CHUNK_SHIFT;
        }
        x.xa_node = core::ptr::null_mut();

        while max > max_index(head) {
            let mut mark = 0u32;

            node = xas_alloc(xas, shift);
            if node.is_null() {
                return -(bindings::ENOMEM as c_int);
            }

            (*node).count = 1;
            if xa_is_value(head) {
                (*node).nr_values = 1;
            }
            (*node).slots[0] = head;

            loop {
                if track_free(xa) && mark == 0 {
                    node_mark_all(node, 0);
                    if !xa_marked(xa, 0) {
                        node_clear_mark(node, 0, 0);
                        xa_mark_set(xa, 0);
                    }
                } else if xa_marked(xa, mark) {
                    node_set_mark(node, 0, mark);
                }
                if mark == bindings::XA_MAX_MARKS - 1 {
                    break;
                }
                mark += 1;
            }

            if xa_is_node(head) {
                (*xa_to_node(head)).offset = 0;
                (*xa_to_node(head)).parent = node;
            }
            head = xa_mk_node(node);
            (*xa).xa_head = head;
            xas_update(xas, node);

            shift += XA_CHUNK_SHIFT;
        }

        x.xa_node = node;
        shift as c_int
    }
}

unsafe fn xas_create(xas: *mut bindings::xa_state, allow_root: bool) -> *mut c_void {
    unsafe {
        let x = &mut *xas;
        let xa = x.xa;
        let mut entry;
        let mut slot: *mut *mut c_void;
        let mut node = x.xa_node;
        let mut shift: i32;
        let order = x.xa_shift as u32;

        if xas_top(node) {
            entry = (*xa).xa_head;
            x.xa_node = core::ptr::null_mut();
            if entry.is_null() && xa_zero_busy(xa) {
                entry = XA_ZERO_ENTRY as *mut c_void;
            }
            shift = xas_expand(xas, entry);
            if shift < 0 {
                return core::ptr::null_mut();
            }
            if shift == 0 && !allow_root {
                shift = XA_CHUNK_SHIFT as i32;
            }
            entry = (*xa).xa_head;
            slot = core::ptr::addr_of_mut!((*xa).xa_head);
        } else if xas_error(x) != 0 {
            return core::ptr::null_mut();
        } else if !node.is_null() {
            let offset = x.xa_offset as usize;
            shift = (*node).shift as i32;
            entry = (*node).slots[offset];
            slot = (*node).slots.as_mut_ptr().add(offset);
        } else {
            shift = 0;
            entry = (*xa).xa_head;
            slot = core::ptr::addr_of_mut!((*xa).xa_head);
        }

        while shift as u32 > order {
            shift -= XA_CHUNK_SHIFT as i32;
            if entry.is_null() {
                node = xas_alloc(xas, shift as u32);
                if node.is_null() {
                    break;
                }
                if track_free(xa) {
                    node_mark_all(node, 0);
                }
                *slot = xa_mk_node(node);
            } else if xa_is_node(entry) {
                node = xa_to_node(entry);
            } else {
                break;
            }
            entry = xas_descend(x, node);
            slot = (*node).slots.as_mut_ptr().add(x.xa_offset as usize);
        }

        entry
    }
}

/// Create all slots needed for the range described by an xa_state.
#[no_mangle]
pub extern "C" fn xas_create_range(xas: *mut bindings::xa_state) {
    unsafe {
        let x = &mut *xas;
        let index = x.xa_index;
        let shift = x.xa_shift;
        let sibs = x.xa_sibs;

        x.xa_index |= ((sibs as c_ulong + 1).wrapping_shl(shift as u32)).wrapping_sub(1);
        if xas_is_node(x) && (*x.xa_node).shift == x.xa_shift {
            x.xa_offset |= sibs;
        }
        x.xa_shift = 0;
        x.xa_sibs = 0;

        loop {
            xas_create(xas, true);
            if xas_error(x) != 0 {
                x.xa_shift = shift;
                x.xa_sibs = sibs;
                x.xa_index = index;
                return;
            }
            if x.xa_index <= (index | XA_CHUNK_MASK as c_ulong) {
                break;
            }
            x.xa_index -= XA_CHUNK_SIZE as c_ulong;

            loop {
                let node = x.xa_node;
                if (*node).shift >= shift {
                    break;
                }
                x.xa_node = (*node).parent;
                x.xa_offset = (*node).offset.wrapping_sub(1);
                if (*node).offset != 0 {
                    break;
                }
            }
        }

        x.xa_index = index;
        if !x.xa_node.is_null() {
            xas_set_offset(x);
        }
    }
}

unsafe fn update_node(
    xas: *mut bindings::xa_state,
    node: *mut bindings::xa_node,
    count: i32,
    values: i32,
) {
    unsafe {
        if node.is_null() || (count == 0 && values == 0) {
            return;
        }
        (*node).count = ((*node).count as i32 + count) as u8;
        (*node).nr_values = ((*node).nr_values as i32 + values) as u8;
        xas_update(xas, node);
        if count < 0 {
            xas_delete_node(xas);
        }
    }
}

/// Store an entry in the XArray using an xa_state cursor.
#[no_mangle]
pub extern "C" fn xas_store(xas: *mut bindings::xa_state, mut entry: *mut c_void) -> *mut c_void {
    unsafe {
        let x = &mut *xas;
        let xa = x.xa;
        let mut slot: *mut *mut c_void = core::ptr::addr_of_mut!((*xa).xa_head);
        let mut count: i32 = 0;
        let mut values: i32 = 0;
        let mut first;
        let mut next;
        let value = xa_is_value(entry);

        if !entry.is_null() {
            let allow_root = !xa_is_node(entry) && !is_zero(entry);
            next = xas_create(xas, allow_root);
            first = next;
        } else {
            next = xas_load(xas);
            first = next;
        }

        if xas_invalid(x) {
            return first;
        }
        let node = x.xa_node;
        if !node.is_null() && x.xa_shift < (*node).shift {
            x.xa_sibs = 0;
        }
        if first == entry && x.xa_sibs == 0 {
            return first;
        }

        next = first;
        let mut offset = x.xa_offset as u32;
        let max = offset + x.xa_sibs as u32;
        if !node.is_null() {
            slot = (*node).slots.as_mut_ptr().add(offset as usize);
            if x.xa_sibs != 0 {
                xas_squash_marks(xas);
            }
        }
        if entry.is_null() {
            xas_init_marks(xas as *const bindings::xa_state);
        }

        loop {
            *slot = entry;
            if xa_is_node(next) && (node.is_null() || (*node).shift != 0) {
                xas_free_nodes(xas, xa_to_node(next));
            }
            if node.is_null() {
                break;
            }
            count += (next.is_null() as i32) - (entry.is_null() as i32);
            values += (!xa_is_value(first)) as i32 - (!value) as i32;
            if !entry.is_null() {
                if offset == max {
                    break;
                }
                if !is_sibling(entry) {
                    entry = xa_to_sibling_ptr(x.xa_offset as usize);
                }
            } else {
                if offset == XA_CHUNK_MASK {
                    break;
                }
            }
            offset += 1;
            next = (*node).slots[offset as usize];
            if !is_sibling(next) {
                if entry.is_null() && offset > max {
                    break;
                }
                first = next;
            }
            slot = slot.add(1);
        }

        update_node(xas, node, count, values);
        first
    }
}

/// Free any preallocated nodes held by an xa_state.
#[no_mangle]
pub extern "C" fn xas_destroy(xas: *mut bindings::xa_state) {
    unsafe {
        let x = &mut *xas;
        let mut node = x.xa_alloc;
        while !node.is_null() {
            let next = (*node).parent;
            rust_helper_ferrix_xarray_node_rcu_free(node);
            x.xa_alloc = next;
            node = next;
        }
    }
}

/// Allocate memory for a future store operation after dropping the lock.
#[no_mangle]
pub extern "C" fn xas_nomem(xas: *mut bindings::xa_state, mut gfp: bindings::gfp_t) -> bool {
    unsafe {
        let x = &mut *xas;
        if xas_error(x) != -(bindings::ENOMEM as c_int) {
            xas_destroy(xas);
            return false;
        }
        if ((*x.xa).xa_flags & XA_FLAGS_ACCOUNT) != 0 {
            gfp |= __GFP_ACCOUNT_U32;
        }
        x.xa_alloc = rust_helper_ferrix_xarray_node_alloc(x.xa_lru, gfp);
        if x.xa_alloc.is_null() {
            return false;
        }
        (*x.xa_alloc).parent = core::ptr::null_mut();
        x.xa_node = XAS_RESTART;
        true
    }
}

#[inline]
fn xas_set(xas: &mut bindings::xa_state, index: c_ulong) {
    xas.xa_index = index;
    xas.xa_node = XAS_RESTART;
}

fn xas_set_order(xas: &mut bindings::xa_state, index: c_ulong, order: c_uint) {
    if order < u32::BITS {
        xas.xa_index = (index >> order) << order;
    } else {
        xas.xa_index = 0;
    }
    xas.xa_shift = (order - (order % XA_CHUNK_SHIFT)) as u8;
    xas.xa_sibs = ((1u32 << (order % XA_CHUNK_SHIFT)) - 1) as u8;
    xas.xa_node = XAS_RESTART;
}

fn xas_set_range(xas: &mut bindings::xa_state, mut first: c_ulong, last: c_ulong) {
    let mut shift: u32 = 0;
    let mut sibs = last.wrapping_sub(first);
    let mut offset: u32 = XA_CHUNK_MASK;
    xas_set(xas, first);

    while (first & XA_CHUNK_MASK as c_ulong) == 0 {
        if sibs < XA_CHUNK_MASK as c_ulong {
            break;
        }
        if sibs == XA_CHUNK_MASK as c_ulong && offset < XA_CHUNK_MASK {
            break;
        }
        shift += XA_CHUNK_SHIFT;
        if offset == XA_CHUNK_MASK {
            offset = (sibs & XA_CHUNK_MASK as c_ulong) as u32;
        }
        sibs >>= XA_CHUNK_SHIFT;
        first >>= XA_CHUNK_SHIFT;
    }

    offset = (first & XA_CHUNK_MASK as c_ulong) as u32;
    if offset as c_ulong + sibs > XA_CHUNK_MASK as c_ulong {
        sibs = XA_CHUNK_MASK as c_ulong - offset as c_ulong;
    }
    if first
        .wrapping_add(sibs)
        .wrapping_add(1)
        .wrapping_shl(shift)
        .wrapping_sub(1)
        > last
    {
        sibs = sibs.wrapping_sub(1);
    }
    xas.xa_shift = shift as u8;
    xas.xa_sibs = sibs as u8;
}

unsafe fn node_get_marks(node: *mut bindings::xa_node, offset: u32) -> u32 {
    unsafe {
        let mut marks = 0u32;
        let mark_max = bindings::XA_MAX_MARKS - 1;
        for mark in 0..=mark_max {
            if node_get_mark(node, offset, mark) {
                marks |= 1u32 << mark;
            }
        }
        marks
    }
}

unsafe fn node_mark_slots(node: *mut bindings::xa_node, sibs: u32, mark: bindings::xa_mark_t) {
    unsafe {
        if sibs == 0 {
            node_mark_all(node, mark);
        } else {
            let step = sibs as usize + 1;
            let mut i = 0usize;
            while i < XA_CHUNK_SIZE as usize {
                node_set_mark(node, i as u32, mark);
                i += step;
            }
        }
    }
}

unsafe fn node_set_marks(
    node: *mut bindings::xa_node,
    offset: u32,
    child: *mut bindings::xa_node,
    sibs: u32,
    marks: u32,
) {
    unsafe {
        let mark_max = bindings::XA_MAX_MARKS - 1;
        for mark in 0..=mark_max {
            if (marks & (1u32 << mark)) != 0 {
                node_set_mark(node, offset, mark);
                if !child.is_null() {
                    node_mark_slots(child, sibs, mark);
                }
            }
        }
    }
}

unsafe fn init_node_for_split(
    xas: &bindings::xa_state,
    node: *mut bindings::xa_node,
    entry: *mut c_void,
) {
    unsafe {
        if node.is_null() {
            return;
        }
        (*node).array = xas.xa;
        let mask = xas.xa_sibs as usize;
        let mut sibling: *mut c_void = core::ptr::null_mut();
        for i in 0..XA_CHUNK_SIZE as usize {
            if (i & mask) == 0 {
                (*node).slots[i] = entry;
                sibling = xa_to_sibling_ptr(i);
            } else {
                (*node).slots[i] = sibling;
            }
        }
    }
}

/// Allocate nodes needed to split an entry of `order` to the order in `xas`.
#[no_mangle]
pub extern "C" fn xas_split_alloc(
    xas: *mut bindings::xa_state,
    entry: *mut c_void,
    order: c_uint,
    mut gfp: bindings::gfp_t,
) {
    unsafe {
        let x = &mut *xas;
        let mut sibs = (1u32 << (order % XA_CHUNK_SHIFT)) - 1;
        let too_large = (x.xa_shift as u32) + 2 * XA_CHUNK_SHIFT <= order;
        rust_helper_ferrix_xarray_warn_on(too_large as c_int);
        if too_large {
            xas_destroy(xas);
            xas_set_err(x, -(bindings::ENOMEM as c_int));
            return;
        }
        if (x.xa_shift as u32) + XA_CHUNK_SHIFT > order {
            return;
        }
        if ((*x.xa).xa_flags & XA_FLAGS_ACCOUNT) != 0 {
            gfp |= __GFP_ACCOUNT_U32;
        }

        loop {
            let node = rust_helper_ferrix_xarray_node_alloc(x.xa_lru, gfp);
            if node.is_null() {
                xas_destroy(xas);
                xas_set_err(x, -(bindings::ENOMEM as c_int));
                return;
            }
            init_node_for_split(x, node, entry);
            (*node).parent = x.xa_alloc;
            x.xa_alloc = node;
            if sibs == 0 {
                break;
            }
            sibs -= 1;
        }
    }
}

/// Split a multi-index entry into entries of the order stored in `xas`.
#[no_mangle]
pub extern "C" fn xas_split(xas: *mut bindings::xa_state, entry: *mut c_void, order: c_uint) {
    unsafe {
        let sibs = (1u32 << (order % XA_CHUNK_SHIFT)) - 1;
        let curr = xas_load(xas);
        let x = &mut *xas;
        let node = x.xa_node;
        if xas_top(node) {
            return;
        }
        let marks = node_get_marks(node, x.xa_offset as u32);
        let mut offset = x.xa_offset as u32 + sibs;
        let mut values: i32 = 0;

        loop {
            if (x.xa_shift as u32) < ((*node).shift as u32) {
                let child = x.xa_alloc;
                x.xa_alloc = (*child).parent;
                (*child).shift = (*node).shift.wrapping_sub(XA_CHUNK_SHIFT as u8);
                (*child).offset = offset as u8;
                (*child).count = XA_CHUNK_SIZE as u8;
                (*child).nr_values = if xa_is_value(entry) {
                    XA_CHUNK_SIZE as u8
                } else {
                    0
                };
                (*child).parent = node;
                node_set_marks(node, offset, child, x.xa_sibs as u32, marks);
                (*node).slots[offset as usize] = xa_mk_node(child);
                if xa_is_value(curr) {
                    values -= 1;
                }
                xas_update(xas, child);
            } else {
                let canon = offset - x.xa_sibs as u32;
                node_set_marks(node, canon, core::ptr::null_mut(), 0, marks);
                (*node).slots[canon as usize] = entry;
                while offset > canon {
                    (*node).slots[offset as usize] = xa_to_sibling_ptr(canon as usize);
                    offset -= 1;
                }
                values += ((xa_is_value(entry) as i32) - (xa_is_value(curr) as i32))
                    * (x.xa_sibs as i32 + 1);
            }
            let old_offset = offset;
            offset = offset.wrapping_sub(1);
            if old_offset <= x.xa_offset as u32 {
                break;
            }
        }

        (*node).nr_values = ((*node).nr_values as i32 + values) as u8;
        xas_update(xas, node);
    }
}

/// Minimal split order supported by `xas_try_split` for an entry order.
#[no_mangle]
pub extern "C" fn xas_try_split_min_order(order: c_uint) -> c_uint {
    if order % XA_CHUNK_SHIFT == 0 {
        if order == 0 {
            0
        } else {
            order - 1
        }
    } else {
        order - (order % XA_CHUNK_SHIFT)
    }
}

/// Try to split a multi-index entry, allocating at most one new node.
#[no_mangle]
pub extern "C" fn xas_try_split(xas: *mut bindings::xa_state, entry: *mut c_void, order: c_uint) {
    unsafe {
        let sibs = (1u32 << (order % XA_CHUNK_SHIFT)) - 1;
        let curr = xas_load(xas);
        let x = &mut *xas;
        let node = x.xa_node;
        if xas_top(node) {
            return;
        }
        let mut gfp = bindings::GFP_NOWAIT;
        if ((*x.xa).xa_flags & XA_FLAGS_ACCOUNT) != 0 {
            gfp |= __GFP_ACCOUNT_U32;
        }
        let marks = node_get_marks(node, x.xa_offset as u32);
        let mut offset = x.xa_offset as u32 + sibs;

        if (x.xa_shift as u32) < ((*node).shift as u32) {
            let mut child = x.xa_alloc;
            let expected_sibs = (1u32 << (order.wrapping_sub(1) % XA_CHUNK_SHIFT)) - 1;
            if sibs != 0 || x.xa_sibs as u32 != expected_sibs {
                xas_destroy(xas);
                xas_set_err(x, -(bindings::EINVAL as c_int));
                return;
            }
            if child.is_null() {
                child = rust_helper_ferrix_xarray_node_alloc(x.xa_lru, gfp);
                if child.is_null() {
                    xas_destroy(xas);
                    xas_set_err(x, -(bindings::ENOMEM as c_int));
                    return;
                }
                (*child).parent = x.xa_alloc;
            }
            init_node_for_split(x, child, entry);
            x.xa_alloc = (*child).parent;
            (*child).shift = (*node).shift.wrapping_sub(XA_CHUNK_SHIFT as u8);
            (*child).offset = offset as u8;
            (*child).count = XA_CHUNK_SIZE as u8;
            (*child).nr_values = if xa_is_value(entry) {
                XA_CHUNK_SIZE as u8
            } else {
                0
            };
            (*child).parent = node;
            node_set_marks(node, offset, child, x.xa_sibs as u32, marks);
            (*node).slots[offset as usize] = xa_mk_node(child);
            let mut values: i32 = 0;
            if xa_is_value(curr) {
                values -= 1;
            }
            xas_update(xas, child);
            (*node).nr_values = ((*node).nr_values as i32 + values) as u8;
        } else {
            let mut values: i32 = 0;
            loop {
                let canon = offset - x.xa_sibs as u32;
                node_set_marks(node, canon, core::ptr::null_mut(), 0, marks);
                (*node).slots[canon as usize] = entry;
                while offset > canon {
                    (*node).slots[offset as usize] = xa_to_sibling_ptr(canon as usize);
                    offset -= 1;
                }
                values += ((xa_is_value(entry) as i32) - (xa_is_value(curr) as i32))
                    * (x.xa_sibs as i32 + 1);
                let old_offset = offset;
                offset = offset.wrapping_sub(1);
                if old_offset <= x.xa_offset as u32 {
                    break;
                }
            }
            (*node).nr_values = ((*node).nr_values as i32 + values) as u8;
        }
        xas_update(xas, node);
    }
}

/// Store an entry across a range of indices.
#[no_mangle]
pub extern "C" fn xa_store_range(
    xa: *mut bindings::xarray,
    mut first: c_ulong,
    last: c_ulong,
    entry: *mut c_void,
    gfp: bindings::gfp_t,
) -> *mut c_void {
    unsafe {
        if is_internal(entry) {
            rust_helper_ferrix_xarray_warn_on_once(1);
            return xa_error(-(bindings::EINVAL as c_int));
        }
        if last < first {
            return xa_error(-(bindings::EINVAL as c_int));
        }

        let mut xas = xas_init(xa, 0);
        loop {
            rust_helper_ferrix_xarray_lock(xa);
            let mut failed = false;
            if !entry.is_null() {
                let mut order: u32 = u32::BITS;
                let last_plus_one = last.wrapping_add(1);
                if last_plus_one != 0 {
                    order = last_plus_one.trailing_zeros();
                }
                xas_set_order(&mut xas, last, order);
                xas_create(&mut xas, true);
                if xas_error(&xas) != 0 {
                    failed = true;
                }
            }
            if !failed {
                loop {
                    xas_set_range(&mut xas, first, last);
                    xas_store(&mut xas, entry);
                    if xas_error(&xas) != 0 {
                        break;
                    }
                    first = first.wrapping_add(xas_size(&xas) as c_ulong);
                    if first > last {
                        break;
                    }
                }
            }
            rust_helper_ferrix_xarray_unlock(xa);
            if !xas_nomem(&mut xas, gfp) {
                break;
            }
        }

        xas_result(&mut xas, core::ptr::null_mut())
    }
}

/// Destroy an XArray, freeing all nodes held in its tree.
#[no_mangle]
pub extern "C" fn xa_destroy(xa: *mut bindings::xarray) {
    unsafe {
        let mut xas = xas_init(xa, 0);
        xas.xa_node = core::ptr::null_mut();
        let mut flags: c_ulong = 0;
        rust_helper_ferrix_xarray_lock_irqsave(xa, &mut flags);
        let entry = xa_head(xa);
        (*xa).xa_head = core::ptr::null_mut();
        xas_init_marks(&xas as *const bindings::xa_state);
        if xa_zero_busy(xa) {
            xa_mark_clear(xa, 0);
        }
        if xa_is_node(entry) {
            xas_free_nodes(&mut xas, xa_to_node(entry));
        }
        rust_helper_ferrix_xarray_unlock_irqrestore(xa, flags);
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

    fn store_order(
        xa: &mut bindings::xarray,
        index: c_ulong,
        order: c_uint,
        entry: *mut c_void,
        gfp: bindings::gfp_t,
    ) -> *mut c_void {
        unsafe {
            let mut xas = xas_init(xa, 0);
            xas_set_order(&mut xas, index, order);
            loop {
                rust_helper_ferrix_xarray_lock(xa);
                let curr = xas_store(&mut xas, entry);
                rust_helper_ferrix_xarray_unlock(xa);
                if !xas_nomem(&mut xas, gfp) {
                    return curr;
                }
            }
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

    #[test]
    fn xarray_xas_load_marks_pause() {
        unsafe {
            let mut xa: bindings::xarray = core::mem::zeroed();
            init_xa(&mut xa);

            let p5 = 0xe000usize as *mut c_void;
            assert!(bindings::xa_store(&mut xa, 5, p5, bindings::GFP_KERNEL).is_null());

            let mut xas = xas_init(&mut xa, 5);
            assert_eq!(xas_load(&mut xas), p5);
            assert_eq!(xas_load(&mut xas), p5);
            assert!(!xas_get_mark(&xas, 0));

            xas_set_mark(&xas as *const bindings::xa_state, 0);
            assert!(xas_get_mark(&xas, 0));
            assert!(xa_get_mark(&mut xa, 5, 0));
            assert!(!xa_get_mark(&mut xa, 6, 0));

            xas_clear_mark(&xas as *const bindings::xa_state, 0);
            assert!(!xas_get_mark(&xas, 0));
            assert!(!xa_get_mark(&mut xa, 5, 0));

            xas_set_mark(&xas as *const bindings::xa_state, 0);
            xas_init_marks(&xas as *const bindings::xa_state);
            assert!(!xas_get_mark(&xas, 0));

            xas_pause(&mut xas);
            assert_eq!(xas.xa_node, XAS_RESTART);
            bindings::xa_destroy(&mut xa);
        }
    }

    #[test]
    fn xarray_create_range_and_nomem() {
        unsafe {
            let mut xa: bindings::xarray = core::mem::zeroed();
            init_xa(&mut xa);

            let p0 = 0xf000usize as *mut c_void;
            let mut xas = xas_init(&mut xa, 0);
            xas.xa_shift = 6;
            xas.xa_sibs = 1;
            xas_create_range(&mut xas);
            assert_eq!(xas_error(&xas), 0);
            assert_eq!(xas.xa_index, 0);
            assert_eq!(xas.xa_shift, 0);
            assert_eq!(xas.xa_sibs, 0);
            assert!(!xas.xa_node.is_null());
            assert_eq!((*xas.xa_node).shift, 0);
            assert_eq!(xas.xa_offset, 0);
            assert!(xas_store(&mut xas, p0).is_null());
            assert_eq!(xa_load(&mut xa, 0), p0);
            assert!(xa_load(&mut xa, 127).is_null());

            let mut bad = xas_init(&mut xa, 0);
            bad.xa_sibs = 3;
            xas_set_err(&mut bad, -(bindings::EBUSY as c_int));
            xas_create_range(&mut bad);
            assert_eq!(xas_error(&bad), -(bindings::EBUSY as c_int));
            assert_eq!(bad.xa_sibs, 3);
            assert_eq!(bad.xa_shift, 0);

            let mut nomem = xas_init(&mut xa, 0);
            xas_set_err(&mut nomem, -(bindings::ENOMEM as c_int));
            assert!(xas_nomem(&mut nomem, bindings::GFP_KERNEL));
            assert_eq!(nomem.xa_node, XAS_RESTART);
            assert!(!nomem.xa_alloc.is_null());
            xas_destroy(&mut nomem);
            assert!(nomem.xa_alloc.is_null());

            xas_set_err(&mut nomem, -(bindings::ENOMEM as c_int));
            assert!(xas_nomem(&mut nomem, bindings::GFP_KERNEL));
            assert!(!xas_nomem(&mut nomem, bindings::GFP_KERNEL));
            assert!(nomem.xa_alloc.is_null());

            bindings::xa_destroy(&mut xa);
        }
    }

    #[test]
    fn xarray_split_and_try_split() {
        unsafe {
            let mut xa: bindings::xarray = core::mem::zeroed();
            init_xa(&mut xa);

            let p = 0x10000usize as *mut c_void;
            assert!(store_order(&mut xa, 0, 7, p, bindings::GFP_KERNEL).is_null());
            assert_eq!(xa_get_order(&mut xa, 0), 7);
            assert_eq!(xa_load(&mut xa, 64), p);
            assert_eq!(xa_load(&mut xa, 127), p);

            let mut split = xas_init(&mut xa, 0);
            xas_set_order(&mut split, 0, 2);
            xas_split_alloc(&mut split, p, 7, bindings::GFP_KERNEL);
            assert_eq!(xas_error(&split), 0);
            assert!(!split.xa_alloc.is_null());
            rust_helper_ferrix_xarray_lock(&mut xa);
            xas_split(&mut split, p, 7);
            rust_helper_ferrix_xarray_unlock(&mut xa);
            assert_eq!(xas_error(&split), 0);
            assert!(split.xa_alloc.is_null());
            assert_eq!(xa_get_order(&mut xa, 0), 2);
            assert_eq!(xa_load(&mut xa, 0), p);
            assert_eq!(xa_load(&mut xa, 3), p);
            assert_eq!(xa_load(&mut xa, 127), p);
            bindings::xa_destroy(&mut xa);

            let mut xa2: bindings::xarray = core::mem::zeroed();
            init_xa(&mut xa2);
            let p2 = 0x11000usize as *mut c_void;
            assert!(store_order(&mut xa2, 0, 6, p2, bindings::GFP_KERNEL).is_null());
            assert_eq!(xa_get_order(&mut xa2, 0), 6);

            let mut try_split = xas_init(&mut xa2, 0);
            xas_set_order(&mut try_split, 0, 5);
            assert_eq!(xas_try_split_min_order(0), 0);
            assert_eq!(xas_try_split_min_order(6), 5);
            assert_eq!(xas_try_split_min_order(7), 6);
            rust_helper_ferrix_xarray_lock(&mut xa2);
            xas_try_split(&mut try_split, p2, 6);
            rust_helper_ferrix_xarray_unlock(&mut xa2);
            assert_eq!(xas_error(&try_split), 0);
            assert!(try_split.xa_alloc.is_null());
            assert_eq!(xa_get_order(&mut xa2, 0), 5);
            assert_eq!(xa_load(&mut xa2, 0), p2);
            assert_eq!(xa_load(&mut xa2, 31), p2);
            assert_eq!(xa_load(&mut xa2, 63), p2);
            bindings::xa_destroy(&mut xa2);
        }
    }
}
