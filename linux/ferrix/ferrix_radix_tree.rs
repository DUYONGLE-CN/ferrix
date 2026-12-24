// SPDX-License-Identifier: GPL-2.0-only
#![allow(unused_unsafe)]

//! Rust implementation of `lib/radix-tree.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_RADIX_TREE`. The legacy radix-tree API
//! is implemented on the shared XArray node layout and node cache.

use core::ffi::c_void;

use kernel::{bindings, prelude::*};

const XA_CHUNK_SHIFT: u32 = 6;
const XA_CHUNK_SIZE: usize = 64;
const XA_CHUNK_MASK: c_ulong = 63;
const IDR_INDEX_BITS: u32 = 31;
const IDR_MAX_PATH: u32 = (IDR_INDEX_BITS + XA_CHUNK_SHIFT - 1) / XA_CHUNK_SHIFT;
const RADIX_TREE_MAX_PATH: u32 = (64 + XA_CHUNK_SHIFT - 1) / XA_CHUNK_SHIFT;
const RADIX_TREE_PRELOAD_SIZE: u32 = RADIX_TREE_MAX_PATH * 2 - 1;
const IDR_PRELOAD_SIZE: u32 = IDR_MAX_PATH * 2 - 1;
const RADIX_TREE_MAP_SIZE: usize = XA_CHUNK_SIZE;
const RADIX_TREE_MAP_MASK: usize = XA_CHUNK_SIZE - 1;
const RADIX_TREE_RETRY: usize = (256usize << 2) | 2;
const XA_RETRY_PTR: *mut c_void = RADIX_TREE_RETRY as *mut c_void;
const IDR_FREE: c_uint = 0;
const ROOT_IS_IDR: bindings::gfp_t = 4;
const ROOT_TAG_SHIFT: u32 = bindings::___GFP_LAST_BIT as u32;
const __GFP_ACCOUNT_U32: bindings::gfp_t = 1 << 22;
const RADIX_TREE_MAX_TAGS: c_uint = bindings::XA_MAX_MARKS;
const RADIX_TREE_TAG_LONGS: usize = 1;
const RADIX_TREE_ITER_TAG_MASK: c_uint = 0x0f;
const RADIX_TREE_ITER_TAGGED: c_uint = 0x10;
const RADIX_TREE_ITER_CONTIG: c_uint = 0x20;

unsafe extern "C" {
    fn rust_helper_ferrix_radix_rcu_deref(p: *mut *mut c_void) -> *mut c_void;
    fn rust_helper_ferrix_radix_rcu_assign(p: *mut *mut c_void, v: *mut c_void);
    fn rust_helper_ferrix_radix_node_call_rcu(node: *mut bindings::xa_node);
    fn rust_helper_ferrix_radix_node_from_rcu(
        head: *mut bindings::callback_head,
    ) -> *mut bindings::xa_node;
    fn rust_helper_ferrix_radix_rcu_reset(node: *mut bindings::xa_node);
    fn rust_helper_ferrix_radix_ctor_reset(node: *mut bindings::xa_node);
    fn rust_helper_ferrix_radix_list_empty(node: *mut bindings::xa_node) -> c_int;
    fn rust_helper_ferrix_radix_slab_alloc(gfp: bindings::gfp_t) -> *mut c_void;
    fn rust_helper_ferrix_radix_slab_free(obj: *mut c_void);
    fn rust_helper_ferrix_radix_kmemleak_trace(ptr: *mut c_void);
    fn rust_helper_ferrix_radix_local_lock();
    fn rust_helper_ferrix_radix_local_unlock();
    fn rust_helper_ferrix_radix_this_cpu() -> *mut c_void;
    fn rust_helper_ferrix_radix_cpu_ptr(cpu: c_uint) -> *mut c_void;
    fn rust_helper_ferrix_radix_gfp_allow_blocking(gfp: bindings::gfp_t) -> c_int;
    fn rust_helper_ferrix_radix_in_interrupt() -> c_int;
    fn rust_helper_ferrix_radix_root_gfp_mask(
        root: *const bindings::xarray,
    ) -> bindings::gfp_t;
    fn rust_helper_ferrix_radix_cache_init(ctor: Option<unsafe extern "C" fn(*mut c_void)>);
    fn rust_helper_ferrix_radix_cpuhp_register(
        dead: Option<unsafe extern "C" fn(c_uint) -> c_int>,
    ) -> c_int;
    fn rust_helper_ferrix_radix_warn_on(condition: c_int);
    fn rust_helper_ferrix_radix_warn_on_once(condition: c_int);
    fn rust_helper_ferrix_radix_init_root(
        root: *mut bindings::xarray,
        flags: bindings::gfp_t,
    );
}

type Slot = *mut *mut c_void;

#[inline]
fn err_ptr(err: c_int) -> Slot {
    ((err as isize) as usize) as Slot
}

#[inline]
unsafe fn this_cpu_rtp() -> *mut bindings::radix_tree_preload {
    unsafe { rust_helper_ferrix_radix_this_cpu() as *mut bindings::radix_tree_preload }
}

#[inline]
unsafe fn cpu_rtp(cpu: c_uint) -> *mut bindings::radix_tree_preload {
    unsafe { rust_helper_ferrix_radix_cpu_ptr(cpu) as *mut bindings::radix_tree_preload }
}

#[inline]
fn radix_tree_is_internal_node(ptr: *mut c_void) -> bool {
    ((ptr as usize) & 3) == 2
}

#[inline]
fn xa_is_value(entry: *mut c_void) -> bool {
    ((entry as usize) & 1) != 0
}

#[inline]
fn xa_is_node(entry: *mut c_void) -> bool {
    radix_tree_is_internal_node(entry) && (entry as usize) > 4096
}

#[inline]
unsafe fn entry_to_node(ptr: *mut c_void) -> *mut bindings::xa_node {
    ((ptr as usize) & !2usize) as *mut bindings::xa_node
}

#[inline]
fn node_to_entry(ptr: *mut c_void) -> *mut c_void {
    ((ptr as usize) | 2usize) as *mut c_void
}

#[inline]
unsafe fn slot_ptr(node: *mut bindings::xa_node, offset: usize) -> Slot {
    unsafe { core::ptr::addr_of_mut!((*node).slots[offset]) }
}

#[inline]
unsafe fn rcu_deref_slot(slot: Slot) -> *mut c_void {
    unsafe { rust_helper_ferrix_radix_rcu_deref(slot) }
}

#[inline]
unsafe fn rcu_assign_slot(slot: Slot, entry: *mut c_void) {
    unsafe {
        rust_helper_ferrix_radix_rcu_assign(slot, entry);
    }
}

#[inline]
fn get_slot_offset(parent: *mut bindings::xa_node, slot: Slot) -> u32 {
    if parent.is_null() {
        return 0;
    }
    unsafe {
        (((slot as usize).wrapping_sub((*parent).slots.as_ptr() as usize))
            / core::mem::size_of::<*mut c_void>()) as u32
    }
}

unsafe fn radix_tree_descend(
    parent: *mut bindings::xa_node,
    nodep: *mut *mut bindings::xa_node,
    index: c_ulong,
) -> c_uint {
    unsafe {
        let offset = (((index >> ((*parent).shift as u32)) & XA_CHUNK_MASK) as usize)
            & RADIX_TREE_MAP_MASK;
        let entry = rcu_deref_slot(slot_ptr(parent, offset));
        *nodep = entry as *mut bindings::xa_node;
        offset as c_uint
    }
}

#[inline]
fn root_gfp_mask(root: *const bindings::xarray) -> bindings::gfp_t {
    unsafe { rust_helper_ferrix_radix_root_gfp_mask(root) }
}

#[inline]
unsafe fn tag_word(node: *mut bindings::xa_node, tag: c_uint) -> *mut c_ulong {
    unsafe { &mut (*node).__bindgen_anon_2.tags[tag as usize][0] as *mut c_ulong }
}

#[inline]
unsafe fn tag_set(node: *mut bindings::xa_node, tag: c_uint, offset: u32) {
    unsafe {
        *tag_word(node, tag) |= 1usize << offset;
    }
}

#[inline]
unsafe fn tag_clear(node: *mut bindings::xa_node, tag: c_uint, offset: u32) {
    unsafe {
        *tag_word(node, tag) &= !(1usize << offset);
    }
}

#[inline]
unsafe fn tag_get(node: *mut bindings::xa_node, tag: c_uint, offset: u32) -> bool {
    unsafe { ((*tag_word(node, tag) >> offset) & 1) != 0 }
}

#[inline]
fn root_tag_set(root: *mut bindings::xarray, tag: c_uint) {
    unsafe {
        (*root).xa_flags |= 1u32 << (tag + ROOT_TAG_SHIFT);
    }
}

#[inline]
fn root_tag_clear(root: *mut bindings::xarray, tag: c_uint) {
    unsafe {
        (*root).xa_flags &= !(1u32 << (tag + ROOT_TAG_SHIFT));
    }
}

#[inline]
fn root_tag_clear_all(root: *mut bindings::xarray) {
    unsafe {
        (*root).xa_flags &= (1u32 << ROOT_TAG_SHIFT) - 1;
    }
}

#[inline]
fn root_tag_get(root: *const bindings::xarray, tag: c_uint) -> c_int {
    unsafe {
        ((*root).xa_flags & (1u32 << (tag + ROOT_TAG_SHIFT))) as c_int
    }
}

#[inline]
fn is_idr(root: *const bindings::xarray) -> bool {
    unsafe { ((*root).xa_flags & ROOT_IS_IDR) != 0 }
}

#[inline]
unsafe fn any_tag_set(node: *mut bindings::xa_node, tag: c_uint) -> bool {
    unsafe { *tag_word(node, tag) != 0 }
}

#[inline]
unsafe fn all_tag_set(node: *mut bindings::xa_node, tag: c_uint) {
    unsafe {
        *tag_word(node, tag) = usize::MAX;
    }
}

unsafe fn radix_tree_find_next_bit(
    node: *mut bindings::xa_node,
    tag: c_uint,
    offset: c_ulong,
) -> c_ulong {
    unsafe {
        if offset < RADIX_TREE_MAP_SIZE as c_ulong {
            let word = *tag_word(node, tag);
            let masked = if offset == 0 {
                word
            } else {
                word & (usize::MAX << (offset.min(63) as u32))
            };
            if masked != 0 {
                return masked.trailing_zeros() as c_ulong;
            }
        }
        RADIX_TREE_MAP_SIZE as c_ulong
    }
}

#[inline]
fn iter_offset(iter: &bindings::radix_tree_iter) -> u32 {
    (iter.index & XA_CHUNK_MASK) as u32
}

#[inline]
fn shift_maxindex(shift: u32) -> c_ulong {
    (XA_CHUNK_SIZE as c_ulong)
        .wrapping_shl(shift)
        .wrapping_sub(1)
}

#[inline]
fn node_maxindex(node: *mut bindings::xa_node) -> c_ulong {
    unsafe { shift_maxindex((*node).shift as u32) }
}

fn next_index(index: c_ulong, node: *mut bindings::xa_node, offset: c_ulong) -> c_ulong {
    unsafe {
        (index & !node_maxindex(node))
            .wrapping_add(offset.wrapping_shl((*node).shift as u32))
    }
}

unsafe fn radix_tree_node_alloc(
    gfp_mask: bindings::gfp_t,
    parent: *mut bindings::xa_node,
    root: *mut bindings::xarray,
    shift: c_uint,
    offset: c_uint,
    count: c_uint,
    nr_values: c_uint,
) -> *mut bindings::xa_node {
    unsafe {
        let ret = if rust_helper_ferrix_radix_gfp_allow_blocking(gfp_mask) == 0
            && rust_helper_ferrix_radix_in_interrupt() == 0
        {
            let mut ret = rust_helper_ferrix_radix_slab_alloc(
                gfp_mask | bindings::__GFP_NOWARN,
            ) as *mut bindings::xa_node;
            if ret.is_null() {
                let rtp = this_cpu_rtp();
                if (*rtp).nr != 0 {
                    ret = (*rtp).nodes;
                    (*rtp).nodes = (*ret).parent;
                    (*rtp).nr -= 1;
                }
                rust_helper_ferrix_radix_kmemleak_trace(ret as *mut c_void);
            }
            ret
        } else {
            rust_helper_ferrix_radix_slab_alloc(gfp_mask)
                as *mut bindings::xa_node
        };

        if !ret.is_null() {
            (*ret).shift = shift as u8;
            (*ret).offset = offset as u8;
            (*ret).count = count as u8;
            (*ret).nr_values = nr_values as u8;
            (*ret).parent = parent;
            (*ret).array = root;
        }
        ret
    }
}

/// Free a radix-tree node after an RCU grace period.
#[no_mangle]
pub extern "C" fn radix_tree_node_rcu_free(head: *mut bindings::callback_head) {
    unsafe {
        let node = rust_helper_ferrix_radix_node_from_rcu(head);
        rust_helper_ferrix_radix_rcu_reset(node);
        rust_helper_ferrix_radix_slab_free(node as *mut c_void);
    }
}

unsafe fn radix_tree_node_free(node: *mut bindings::xa_node) {
    unsafe {
        rust_helper_ferrix_radix_node_call_rcu(node);
    }
}

unsafe fn __radix_tree_preload(
    gfp_mask: bindings::gfp_t,
    nr: c_uint,
) -> c_int {
    unsafe {
        let gfp_mask = gfp_mask & !__GFP_ACCOUNT_U32;
        let ret = -(bindings::ENOMEM as c_int);

        rust_helper_ferrix_radix_local_lock();
        let mut rtp = this_cpu_rtp();
        while (*rtp).nr < nr {
            rust_helper_ferrix_radix_local_unlock();
            let node = rust_helper_ferrix_radix_slab_alloc(gfp_mask)
                as *mut bindings::xa_node;
            if node.is_null() {
                return ret;
            }
            rust_helper_ferrix_radix_local_lock();
            rtp = this_cpu_rtp();
            if (*rtp).nr < nr {
                (*node).parent = (*rtp).nodes;
                (*rtp).nodes = node;
                (*rtp).nr += 1;
            } else {
                rust_helper_ferrix_radix_slab_free(node as *mut c_void);
            }
        }
        0
    }
}

/// Load this CPU's radix-tree node preload buffer.
#[no_mangle]
pub extern "C" fn radix_tree_preload(gfp_mask: bindings::gfp_t) -> c_int {
    unsafe {
        if rust_helper_ferrix_radix_gfp_allow_blocking(gfp_mask) == 0 {
            rust_helper_ferrix_radix_warn_on_once(1);
        }
        __radix_tree_preload(gfp_mask, RADIX_TREE_PRELOAD_SIZE)
    }
}

/// Maybe preload this CPU's radix-tree node buffer.
#[no_mangle]
pub extern "C" fn radix_tree_maybe_preload(gfp_mask: bindings::gfp_t) -> c_int {
    unsafe {
        if rust_helper_ferrix_radix_gfp_allow_blocking(gfp_mask) != 0 {
            return __radix_tree_preload(gfp_mask, RADIX_TREE_PRELOAD_SIZE);
        }
        rust_helper_ferrix_radix_local_lock();
        0
    }
}

unsafe fn radix_tree_load_root(
    root: *const bindings::xarray,
    nodep: *mut *mut bindings::xa_node,
    maxindex: *mut c_ulong,
) -> c_uint {
    unsafe {
        let slot = core::ptr::addr_of_mut!((*(root as *mut bindings::xarray)).xa_head);
        let node = rcu_deref_slot(slot);
        *nodep = node as *mut bindings::xa_node;

        if radix_tree_is_internal_node(node) {
            let node = entry_to_node(node);
            *maxindex = node_maxindex(node);
            return (*node).shift as c_uint + XA_CHUNK_SHIFT;
        }

        *maxindex = 0;
        0
    }
}

unsafe fn radix_tree_extend(
    root: *mut bindings::xarray,
    gfp: bindings::gfp_t,
    index: c_ulong,
    mut shift: c_uint,
) -> c_int {
    unsafe {
        let mut maxshift = shift;
        while index > shift_maxindex(maxshift) {
            maxshift += XA_CHUNK_SHIFT;
        }

        let mut entry = rcu_deref_slot(core::ptr::addr_of_mut!((*root).xa_head));
        if entry.is_null() && (!is_idr(root) || root_tag_get(root, IDR_FREE) == 0) {
            return (maxshift + XA_CHUNK_SHIFT) as c_int;
        }

        loop {
            let node = radix_tree_node_alloc(gfp, core::ptr::null_mut(), root, shift, 0, 1, 0);
            if node.is_null() {
                return -(bindings::ENOMEM as c_int);
            }

            if is_idr(root) {
                all_tag_set(node, IDR_FREE);
                if root_tag_get(root, IDR_FREE) == 0 {
                    tag_clear(node, IDR_FREE, 0);
                    root_tag_set(root, IDR_FREE);
                }
            } else {
                for tag in 0..RADIX_TREE_MAX_TAGS {
                    if root_tag_get(root, tag) != 0 {
                        tag_set(node, tag, 0);
                    }
                }
            }

            if radix_tree_is_internal_node(entry) {
                (*entry_to_node(entry)).parent = node;
            } else if xa_is_value(entry) {
                (*node).nr_values = 1;
            }
            (*node).slots[0] = entry;
            entry = node_to_entry(node as *mut c_void);
            rcu_assign_slot(core::ptr::addr_of_mut!((*root).xa_head), entry);
            shift += XA_CHUNK_SHIFT;
            if shift > maxshift {
                break;
            }
        }
        (maxshift + XA_CHUNK_SHIFT) as c_int
    }
}

unsafe fn radix_tree_shrink(root: *mut bindings::xarray) -> bool {
    unsafe {
        let mut shrunk = false;

        loop {
            let head = rcu_deref_slot(core::ptr::addr_of_mut!((*root).xa_head));
            if !radix_tree_is_internal_node(head) {
                break;
            }
            let node = entry_to_node(head);

            if (*node).count != 1 {
                break;
            }
            let child = rcu_deref_slot(slot_ptr(node, 0));
            if child.is_null() {
                break;
            }
            if (*node).shift == 0 && is_idr(root) {
                break;
            }
            if radix_tree_is_internal_node(child) {
                (*entry_to_node(child)).parent = core::ptr::null_mut();
            }

            (*root).xa_head = child;
            if is_idr(root) && !tag_get(node, IDR_FREE, 0) {
                root_tag_clear(root, IDR_FREE);
            }

            (*node).count = 0;
            if !radix_tree_is_internal_node(child) {
                (*node).slots[0] = XA_RETRY_PTR;
            }
            if rust_helper_ferrix_radix_list_empty(node) == 0 {
                rust_helper_ferrix_radix_warn_on_once(1);
            }
            radix_tree_node_free(node);
            shrunk = true;
        }
        shrunk
    }
}

unsafe fn delete_node(root: *mut bindings::xarray, node: *mut bindings::xa_node) -> bool {
    unsafe {
        let mut deleted = false;
        let mut node = node;

        loop {
            if (*node).count != 0 {
                let head = rcu_deref_slot(core::ptr::addr_of_mut!((*root).xa_head));
                if node_to_entry(node as *mut c_void) == head {
                    deleted |= radix_tree_shrink(root);
                }
                return deleted;
            }

            let parent = (*node).parent;
            if !parent.is_null() {
                (*parent).slots[(*node).offset as usize] = core::ptr::null_mut();
                (*parent).count -= 1;
            } else {
                if !is_idr(root) {
                    root_tag_clear_all(root);
                }
                (*root).xa_head = core::ptr::null_mut();
            }

            if rust_helper_ferrix_radix_list_empty(node) == 0 {
                rust_helper_ferrix_radix_warn_on_once(1);
            }
            radix_tree_node_free(node);
            deleted = true;

            node = parent;
            if node.is_null() {
                break;
            }
        }
        deleted
    }
}

unsafe fn __radix_tree_create(
    root: *mut bindings::xarray,
    index: c_ulong,
    nodep: *mut *mut bindings::xa_node,
    slotp: *mut Slot,
) -> c_int {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut child: *mut bindings::xa_node = core::ptr::null_mut();
        let mut slot: Slot = core::ptr::addr_of_mut!((*root).xa_head);
        let mut maxindex: c_ulong = 0;
        let mut offset: c_uint = 0;
        let max = index;
        let gfp = root_gfp_mask(root);
        let mut shift = radix_tree_load_root(root, &mut child, &mut maxindex);

        if max > maxindex {
            let error = radix_tree_extend(root, gfp, max, shift);
            if error < 0 {
                return error;
            }
            shift = error as c_uint;
            child = rcu_deref_slot(core::ptr::addr_of_mut!((*root).xa_head))
                as *mut bindings::xa_node;
        }

        while shift > 0 {
            shift -= XA_CHUNK_SHIFT;
            if child.is_null() {
                child = radix_tree_node_alloc(gfp, node, root, shift, offset, 0, 0);
                if child.is_null() {
                    return -(bindings::ENOMEM as c_int);
                }
                rcu_assign_slot(slot, node_to_entry(child as *mut c_void));
                if !node.is_null() {
                    (*node).count += 1;
                }
            } else if !radix_tree_is_internal_node(child as *mut c_void) {
                break;
            }

            node = entry_to_node(child as *mut c_void);
            offset = radix_tree_descend(node, &mut child, index);
            slot = slot_ptr(node, offset as usize);
        }

        if !nodep.is_null() {
            *nodep = node;
        }
        if !slotp.is_null() {
            *slotp = slot;
        }
        0
    }
}

unsafe fn radix_tree_free_nodes(root_node: *mut c_void) {
    unsafe {
        let top = entry_to_node(root_node);
        let mut child = top;
        let mut offset: usize = 0;

        loop {
            let entry = rcu_deref_slot(slot_ptr(child, offset));
            if xa_is_node(entry) && (*child).shift != 0 {
                child = entry_to_node(entry);
                offset = 0;
                continue;
            }
            offset += 1;
            while offset == RADIX_TREE_MAP_SIZE {
                let old = child;
                offset = (*child).offset as usize + 1;
                child = (*child).parent;
                if rust_helper_ferrix_radix_list_empty(old) == 0 {
                    rust_helper_ferrix_radix_warn_on_once(1);
                }
                radix_tree_node_free(old);
                if old == top {
                    return;
                }
            }
        }
    }
}

unsafe fn insert_entries(
    node: *mut bindings::xa_node,
    slot: Slot,
    item: *mut c_void,
) -> c_int {
    unsafe {
        if !(*slot).is_null() {
            return -(bindings::EEXIST as c_int);
        }
        rcu_assign_slot(slot, item);
        if !node.is_null() {
            (*node).count += 1;
            if xa_is_value(item) {
                (*node).nr_values += 1;
            }
        }
        1
    }
}

/// Insert an item at `index` in a radix tree.
#[no_mangle]
pub extern "C" fn radix_tree_insert(
    root: *mut bindings::xarray,
    index: c_ulong,
    item: *mut c_void,
) -> c_int {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut slot: Slot = core::ptr::null_mut();

        let error = __radix_tree_create(root, index, &mut node, &mut slot);
        if error != 0 {
            return error;
        }

        let error = insert_entries(node, slot, item);
        if error < 0 {
            return error;
        }
        0
    }
}

/// Look up an item and optionally return its containing node and slot.
#[no_mangle]
pub extern "C" fn __radix_tree_lookup(
    root: *const bindings::xarray,
    index: c_ulong,
    nodep: *mut *mut bindings::xa_node,
    slotp: *mut Slot,
) -> *mut c_void {
    unsafe {
        'restart: loop {
            let mut parent: *mut bindings::xa_node = core::ptr::null_mut();
            let mut slot: Slot =
                core::ptr::addr_of_mut!((*(root as *mut bindings::xarray)).xa_head);
            let mut node: *mut bindings::xa_node = core::ptr::null_mut();
            let mut maxindex: c_ulong = 0;

            radix_tree_load_root(root, &mut node, &mut maxindex);
            if index > maxindex {
                return core::ptr::null_mut();
            }

            while radix_tree_is_internal_node(node as *mut c_void) {
                parent = entry_to_node(node as *mut c_void);
                let offset = radix_tree_descend(parent, &mut node, index);
                slot = slot_ptr(parent, offset as usize);
                if node as usize == RADIX_TREE_RETRY {
                    continue 'restart;
                }
                if (*parent).shift == 0 {
                    break;
                }
            }

            if !nodep.is_null() {
                *nodep = parent;
            }
            if !slotp.is_null() {
                *slotp = slot;
            }
            return node as *mut c_void;
        }
    }
}

/// Look up the slot containing an item in a radix tree.
#[no_mangle]
pub extern "C" fn radix_tree_lookup_slot(
    root: *const bindings::xarray,
    index: c_ulong,
) -> Slot {
    unsafe {
        let mut slot: Slot = core::ptr::null_mut();
        if __radix_tree_lookup(root, index, core::ptr::null_mut(), &mut slot).is_null() {
            return core::ptr::null_mut();
        }
        slot
    }
}

/// Look up an item in a radix tree.
#[no_mangle]
pub extern "C" fn radix_tree_lookup(
    root: *const bindings::xarray,
    index: c_ulong,
) -> *mut c_void {
    unsafe {
        __radix_tree_lookup(
            root,
            index,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
        )
    }
}

unsafe fn replace_slot(
    slot: Slot,
    item: *mut c_void,
    node: *mut bindings::xa_node,
    count: c_int,
    values: c_int,
) {
    unsafe {
        if !node.is_null() && (count != 0 || values != 0) {
            (*node).count = ((*node).count as i32 + count) as u8;
            (*node).nr_values = ((*node).nr_values as i32 + values) as u8;
        }
        rcu_assign_slot(slot, item);
    }
}

unsafe fn node_tag_get(
    root: *const bindings::xarray,
    node: *mut bindings::xa_node,
    tag: c_uint,
    offset: c_uint,
) -> bool {
    unsafe {
        if !node.is_null() {
            tag_get(node, tag, offset)
        } else {
            root_tag_get(root, tag) != 0
        }
    }
}

unsafe fn calculate_count(
    root: *mut bindings::xarray,
    node: *mut bindings::xa_node,
    slot: Slot,
    item: *mut c_void,
    old: *mut c_void,
) -> c_int {
    unsafe {
        if is_idr(root) {
            let offset = get_slot_offset(node, slot);
            let free = node_tag_get(root, node, IDR_FREE, offset);
            if !free {
                return 0;
            }
            if old.is_null() {
                return 1;
            }
        }
        (!item.is_null() as c_int) - (!old.is_null() as c_int)
    }
}

/// Replace an item in a slot of a radix tree.
#[no_mangle]
pub extern "C" fn __radix_tree_replace(
    root: *mut bindings::xarray,
    node: *mut bindings::xa_node,
    slot: Slot,
    item: *mut c_void,
) {
    unsafe {
        let old = rcu_deref_slot(slot);
        let values = (xa_is_value(item) as c_int) - (xa_is_value(old) as c_int);
        let count = calculate_count(root, node, slot, item, old);

        if node.is_null()
            && slot != core::ptr::addr_of_mut!((*root).xa_head)
            && (count != 0 || values != 0)
        {
            rust_helper_ferrix_radix_warn_on_once(1);
        }
        replace_slot(slot, item, node, count, values);

        if node.is_null() {
            return;
        }
        delete_node(root, node);
    }
}

/// Replace an item in a radix-tree slot without node accounting.
#[no_mangle]
pub extern "C" fn radix_tree_replace_slot(
    root: *mut bindings::xarray,
    slot: Slot,
    item: *mut c_void,
) {
    unsafe {
        __radix_tree_replace(root, core::ptr::null_mut(), slot, item);
    }
}

/// Replace an item in a radix-tree slot using iterator state.
#[no_mangle]
pub extern "C" fn radix_tree_iter_replace(
    root: *mut bindings::xarray,
    iter: *const bindings::radix_tree_iter,
    slot: Slot,
    item: *mut c_void,
) {
    unsafe {
        __radix_tree_replace(root, (*iter).node, slot, item);
    }
}

unsafe fn node_tag_set(
    root: *mut bindings::xarray,
    mut node: *mut bindings::xa_node,
    tag: c_uint,
    mut offset: c_uint,
) {
    unsafe {
        while !node.is_null() {
            if tag_get(node, tag, offset) {
                return;
            }
            tag_set(node, tag, offset);
            offset = (*node).offset as c_uint;
            node = (*node).parent;
        }
        if root_tag_get(root, tag) == 0 {
            root_tag_set(root, tag);
        }
    }
}

/// Set a tag on an index in a radix tree.
#[no_mangle]
pub extern "C" fn radix_tree_tag_set(
    root: *mut bindings::xarray,
    index: c_ulong,
    tag: c_uint,
) -> *mut c_void {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut maxindex: c_ulong = 0;
        radix_tree_load_root(root, &mut node, &mut maxindex);

        while radix_tree_is_internal_node(node as *mut c_void) {
            let parent = entry_to_node(node as *mut c_void);
            let offset = radix_tree_descend(parent, &mut node, index);
            if !tag_get(parent, tag, offset) {
                tag_set(parent, tag, offset);
            }
        }

        if root_tag_get(root, tag) == 0 {
            root_tag_set(root, tag);
        }
        node as *mut c_void
    }
}

unsafe fn node_tag_clear(
    root: *mut bindings::xarray,
    mut node: *mut bindings::xa_node,
    tag: c_uint,
    mut offset: c_uint,
) {
    unsafe {
        while !node.is_null() {
            if !tag_get(node, tag, offset) {
                return;
            }
            tag_clear(node, tag, offset);
            if any_tag_set(node, tag) {
                return;
            }
            offset = (*node).offset as c_uint;
            node = (*node).parent;
        }
        if root_tag_get(root, tag) != 0 {
            root_tag_clear(root, tag);
        }
    }
}

/// Clear a tag on an index in a radix tree.
#[no_mangle]
pub extern "C" fn radix_tree_tag_clear(
    root: *mut bindings::xarray,
    index: c_ulong,
    tag: c_uint,
) -> *mut c_void {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut parent: *mut bindings::xa_node = core::ptr::null_mut();
        let mut maxindex: c_ulong = 0;
        let mut offset: c_uint = 0;

        radix_tree_load_root(root, &mut node, &mut maxindex);
        if index > maxindex {
            return core::ptr::null_mut();
        }

        while radix_tree_is_internal_node(node as *mut c_void) {
            parent = entry_to_node(node as *mut c_void);
            offset = radix_tree_descend(parent, &mut node, index);
        }

        if !node.is_null() {
            node_tag_clear(root, parent, tag, offset);
        }
        node as *mut c_void
    }
}

/// Clear a tag on the current iterator entry.
#[no_mangle]
pub extern "C" fn radix_tree_iter_tag_clear(
    root: *mut bindings::xarray,
    iter: *const bindings::radix_tree_iter,
    tag: c_uint,
) {
    unsafe {
        node_tag_clear(root, (*iter).node, tag, iter_offset(&*iter));
    }
}

/// Query a tag on an index in a radix tree.
#[no_mangle]
pub extern "C" fn radix_tree_tag_get(
    root: *const bindings::xarray,
    index: c_ulong,
    tag: c_uint,
) -> c_int {
    unsafe {
        if root_tag_get(root, tag) == 0 {
            return 0;
        }
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut maxindex: c_ulong = 0;
        radix_tree_load_root(root, &mut node, &mut maxindex);
        if index > maxindex {
            return 0;
        }

        while radix_tree_is_internal_node(node as *mut c_void) {
            let parent = entry_to_node(node as *mut c_void);
            let offset = radix_tree_descend(parent, &mut node, index);
            if !tag_get(parent, tag, offset) {
                return 0;
            }
            if node as usize == RADIX_TREE_RETRY {
                break;
            }
        }
        1
    }
}

unsafe fn set_iter_tags(
    iter: *mut bindings::radix_tree_iter,
    node: *mut bindings::xa_node,
    offset: c_uint,
    tag: c_uint,
) {
    unsafe {
        if node.is_null() {
            (*iter).tags = 1;
            return;
        }
        let tag_long = (offset as usize) / 64;
        let tag_bit = offset % 64;
        (*iter).tags = if tag_long < RADIX_TREE_TAG_LONGS {
            (*tag_word(node, tag)).wrapping_shr(tag_bit)
        } else {
            0
        };
    }
}

/// Resume iteration after releasing a lock.
#[no_mangle]
pub extern "C" fn radix_tree_iter_resume(
    _slot: Slot,
    iter: *mut bindings::radix_tree_iter,
) -> Slot {
    unsafe {
        let next = (*iter).index.wrapping_add(1);
        (*iter).index = next;
        (*iter).next_index = next;
        (*iter).tags = 0;
        core::ptr::null_mut()
    }
}

/// Find the next chunk of slots for iteration.
#[no_mangle]
pub extern "C" fn radix_tree_next_chunk(
    root: *const bindings::xarray,
    iter: *mut bindings::radix_tree_iter,
    flags: c_uint,
) -> Slot {
    unsafe {
        let tag = flags & RADIX_TREE_ITER_TAG_MASK;
        let mut index = (*iter).next_index;
        if index == 0 && (*iter).index != 0 {
            return core::ptr::null_mut();
        }
        if (flags & RADIX_TREE_ITER_TAGGED) != 0 && root_tag_get(root, tag) == 0 {
            return core::ptr::null_mut();
        }

        'restart: loop {
            let mut child: *mut bindings::xa_node = core::ptr::null_mut();
            let mut maxindex: c_ulong = 0;
            radix_tree_load_root(root, &mut child, &mut maxindex);
            if index > maxindex {
                return core::ptr::null_mut();
            }
            if child.is_null() {
                return core::ptr::null_mut();
            }

            if !radix_tree_is_internal_node(child as *mut c_void) {
                (*iter).index = index;
                (*iter).next_index = maxindex.wrapping_add(1);
                (*iter).tags = 1;
                (*iter).node = core::ptr::null_mut();
                return core::ptr::addr_of_mut!((*(root as *mut bindings::xarray)).xa_head);
            }

            let mut node: *mut bindings::xa_node;
            let mut offset: c_uint;

            loop {
                node = entry_to_node(child as *mut c_void);
                offset = radix_tree_descend(node, &mut child, index);

                let hole = if (flags & RADIX_TREE_ITER_TAGGED) != 0 {
                    !tag_get(node, tag, offset)
                } else {
                    child.is_null()
                };

                if hole {
                    if (flags & RADIX_TREE_ITER_CONTIG) != 0 {
                        return core::ptr::null_mut();
                    }
                    if (flags & RADIX_TREE_ITER_TAGGED) != 0 {
                        offset = radix_tree_find_next_bit(node, tag, offset as c_ulong + 1)
                            as c_uint;
                    } else {
                        loop {
                            offset += 1;
                            if offset as usize >= RADIX_TREE_MAP_SIZE {
                                break;
                            }
                            if !rcu_deref_slot(slot_ptr(node, offset as usize)).is_null() {
                                break;
                            }
                        }
                    }
                    index &= !node_maxindex(node);
                    index = index.wrapping_add((offset as c_ulong).wrapping_shl((*node).shift as u32));
                    if index == 0 {
                        return core::ptr::null_mut();
                    }
                    if offset as usize == RADIX_TREE_MAP_SIZE {
                        continue 'restart;
                    }
                    child = rcu_deref_slot(slot_ptr(node, offset as usize))
                        as *mut bindings::xa_node;
                }

                if child.is_null() {
                    continue 'restart;
                }
                if child as usize == RADIX_TREE_RETRY {
                    break;
                }
                if !((*node).shift != 0 && radix_tree_is_internal_node(child as *mut c_void)) {
                    break;
                }
            }

            (*iter).index = (index & !node_maxindex(node)) | (offset as c_ulong);
            (*iter).next_index = (index | node_maxindex(node)).wrapping_add(1);
            (*iter).node = node;
            if (flags & RADIX_TREE_ITER_TAGGED) != 0 {
                set_iter_tags(iter, node, offset, tag);
            }
            return slot_ptr(node, offset as usize);
        }
    }
}

#[inline]
unsafe fn iter_init(iter: *mut bindings::radix_tree_iter, start: c_ulong) -> Slot {
    unsafe {
        (*iter).index = 0;
        (*iter).next_index = start;
        core::ptr::null_mut()
    }
}

unsafe fn iter_retry(iter: *mut bindings::radix_tree_iter) -> Slot {
    unsafe {
        (*iter).next_index = (*iter).index;
        (*iter).tags = 0;
        core::ptr::null_mut()
    }
}

unsafe fn next_slot(
    mut slot: Slot,
    iter: *mut bindings::radix_tree_iter,
    flags: c_uint,
) -> Slot {
    unsafe {
        if (flags & RADIX_TREE_ITER_TAGGED) != 0 {
            (*iter).tags >>= 1;
            if (*iter).tags == 0 {
                return core::ptr::null_mut();
            }
            if ((*iter).tags & 1) != 0 {
                (*iter).index = (*iter).index.wrapping_add(1);
                return slot.add(1);
            }
            if (flags & RADIX_TREE_ITER_CONTIG) == 0 {
                let off = (*iter).tags.trailing_zeros() as usize;
                (*iter).tags >>= off;
                let step = off + 1;
                (*iter).index = (*iter).index.wrapping_add(step as c_ulong);
                return slot.add(step);
            }
            return core::ptr::null_mut();
        }

        let mut count = ((*iter).next_index as i64) - ((*iter).index as i64);
        loop {
            count -= 1;
            if count <= 0 {
                break;
            }
            slot = slot.add(1);
            (*iter).index = (*iter).index.wrapping_add(1);
            if !(*slot).is_null() {
                return slot;
            }
            if (flags & RADIX_TREE_ITER_CONTIG) != 0 {
                (*iter).next_index = 0;
                break;
            }
        }
        core::ptr::null_mut()
    }
}

/// Gang lookup of present entries.
#[no_mangle]
pub extern "C" fn radix_tree_gang_lookup(
    root: *const bindings::xarray,
    results: *mut *mut c_void,
    first_index: c_ulong,
    max_items: c_uint,
) -> c_uint {
    unsafe {
        if max_items == 0 {
            return 0;
        }
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let mut slot = iter_init(&mut iter, first_index);
        let mut ret: c_uint = 0;

        loop {
            if slot.is_null() {
                slot = radix_tree_next_chunk(root, &mut iter, 0);
                if slot.is_null() {
                    break;
                }
            }
            let entry = rcu_deref_slot(slot);
            if !entry.is_null() {
                if radix_tree_is_internal_node(entry) {
                    slot = iter_retry(&mut iter);
                    continue;
                }
                *results.add(ret as usize) = entry;
                ret += 1;
                if ret == max_items {
                    break;
                }
            }
            slot = next_slot(slot, &mut iter, 0);
        }
        ret
    }
}

/// Gang lookup of tagged entries.
#[no_mangle]
pub extern "C" fn radix_tree_gang_lookup_tag(
    root: *const bindings::xarray,
    results: *mut *mut c_void,
    first_index: c_ulong,
    max_items: c_uint,
    tag: c_uint,
) -> c_uint {
    unsafe {
        if max_items == 0 {
            return 0;
        }
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let mut slot = iter_init(&mut iter, first_index);
        let mut ret: c_uint = 0;
        let flags = RADIX_TREE_ITER_TAGGED | tag;

        loop {
            if slot.is_null() {
                slot = radix_tree_next_chunk(root, &mut iter, flags);
                if slot.is_null() {
                    break;
                }
            }
            let entry = rcu_deref_slot(slot);
            if !entry.is_null() {
                if radix_tree_is_internal_node(entry) {
                    slot = iter_retry(&mut iter);
                    continue;
                }
                *results.add(ret as usize) = entry;
                ret += 1;
                if ret == max_items {
                    break;
                }
            }
            slot = next_slot(slot, &mut iter, flags);
        }
        ret
    }
}

/// Gang lookup of tagged slots.
#[no_mangle]
pub extern "C" fn radix_tree_gang_lookup_tag_slot(
    root: *const bindings::xarray,
    results: *mut *mut *mut c_void,
    first_index: c_ulong,
    max_items: c_uint,
    tag: c_uint,
) -> c_uint {
    unsafe {
        if max_items == 0 {
            return 0;
        }
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let mut slot = iter_init(&mut iter, first_index);
        let mut ret: c_uint = 0;
        let flags = RADIX_TREE_ITER_TAGGED | tag;

        loop {
            if slot.is_null() {
                slot = radix_tree_next_chunk(root, &mut iter, flags);
                if slot.is_null() {
                    break;
                }
            }
            *results.add(ret as usize) = slot;
            ret += 1;
            if ret == max_items {
                break;
            }
            slot = next_slot(slot, &mut iter, flags);
        }
        ret
    }
}

unsafe fn __radix_tree_delete(
    root: *mut bindings::xarray,
    node: *mut bindings::xa_node,
    slot: Slot,
) -> bool {
    unsafe {
        let old = rcu_deref_slot(slot);
        let values = if xa_is_value(old) { -1 } else { 0 };
        let offset = get_slot_offset(node, slot);

        if is_idr(root) {
            node_tag_set(root, node, IDR_FREE, offset);
        } else {
            for tag in 0..RADIX_TREE_MAX_TAGS {
                node_tag_clear(root, node, tag, offset);
            }
        }
        replace_slot(slot, core::ptr::null_mut(), node, -1, values);
        !node.is_null() && delete_node(root, node)
    }
}

/// Delete the entry at the current iterator position.
#[no_mangle]
pub extern "C" fn radix_tree_iter_delete(
    root: *mut bindings::xarray,
    iter: *mut bindings::radix_tree_iter,
    slot: Slot,
) {
    unsafe {
        if __radix_tree_delete(root, (*iter).node, slot) {
            (*iter).index = (*iter).next_index;
        }
    }
}

/// Delete an item if it matches `item`.
#[no_mangle]
pub extern "C" fn radix_tree_delete_item(
    root: *mut bindings::xarray,
    index: c_ulong,
    item: *mut c_void,
) -> *mut c_void {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut slot: Slot = core::ptr::null_mut();
        let entry = __radix_tree_lookup(root, index, &mut node, &mut slot);
        if slot.is_null() {
            return core::ptr::null_mut();
        }
        if entry.is_null()
            && (!is_idr(root)
                || node_tag_get(root, node, IDR_FREE, get_slot_offset(node, slot)))
        {
            return core::ptr::null_mut();
        }
        if !item.is_null() && entry != item {
            return core::ptr::null_mut();
        }
        __radix_tree_delete(root, node, slot);
        entry
    }
}

/// Delete an entry at `index`.
#[no_mangle]
pub extern "C" fn radix_tree_delete(
    root: *mut bindings::xarray,
    index: c_ulong,
) -> *mut c_void {
    unsafe { radix_tree_delete_item(root, index, core::ptr::null_mut()) }
}

/// Query whether any entry in the tree has `tag`.
#[no_mangle]
pub extern "C" fn radix_tree_tagged(root: *const bindings::xarray, tag: c_uint) -> c_int {
    root_tag_get(root, tag)
}

/// Preload nodes for IDR allocation.
#[no_mangle]
pub extern "C" fn idr_preload(gfp_mask: bindings::gfp_t) {
    unsafe {
        if __radix_tree_preload(gfp_mask, IDR_PRELOAD_SIZE) != 0 {
            rust_helper_ferrix_radix_local_lock();
        }
    }
}

/// Find a free slot in an IDR tree.
#[no_mangle]
pub extern "C" fn idr_get_free(
    root: *mut bindings::xarray,
    iter: *mut bindings::radix_tree_iter,
    gfp: bindings::gfp_t,
    max: c_ulong,
) -> Slot {
    unsafe {
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut child: *mut bindings::xa_node = core::ptr::null_mut();
        let mut slot: Slot = core::ptr::addr_of_mut!((*root).xa_head);
        let mut maxindex: c_ulong = 0;
        let mut start = (*iter).next_index;
        let mut shift: c_uint;
        let mut offset: c_uint = 0;

        'grow: loop {
            shift = radix_tree_load_root(root, &mut child, &mut maxindex);
            if radix_tree_tagged(root, IDR_FREE) == 0 {
                let next = maxindex.wrapping_add(1);
                if start < next {
                    start = next;
                }
            }
            if start > max {
                return err_ptr(-(bindings::ENOSPC as c_int));
            }

            if start > maxindex {
                let error = radix_tree_extend(root, gfp, start, shift);
                if error < 0 {
                    return err_ptr(error);
                }
                shift = error as c_uint;
                child = rcu_deref_slot(core::ptr::addr_of_mut!((*root).xa_head))
                    as *mut bindings::xa_node;
            }
            if start == 0 && shift == 0 {
                shift = XA_CHUNK_SHIFT;
            }

            while shift != 0 {
                shift -= XA_CHUNK_SHIFT;
                if child.is_null() {
                    child = radix_tree_node_alloc(gfp, node, root, shift, offset, 0, 0);
                    if child.is_null() {
                        return err_ptr(-(bindings::ENOMEM as c_int));
                    }
                    all_tag_set(child, IDR_FREE);
                    rcu_assign_slot(slot, node_to_entry(child as *mut c_void));
                    if !node.is_null() {
                        (*node).count += 1;
                    }
                } else if !radix_tree_is_internal_node(child as *mut c_void) {
                    break;
                }

                node = entry_to_node(child as *mut c_void);
                offset = radix_tree_descend(node, &mut child, start);
                if !tag_get(node, IDR_FREE, offset) {
                    offset = radix_tree_find_next_bit(node, IDR_FREE, offset as c_ulong + 1)
                        as c_uint;
                    start = next_index(start, node, offset as c_ulong);
                    if start > max || start == 0 {
                        return err_ptr(-(bindings::ENOSPC as c_int));
                    }
                    while offset as usize == RADIX_TREE_MAP_SIZE {
                        offset = (*node).offset as c_uint + 1;
                        node = (*node).parent;
                        if node.is_null() {
                            continue 'grow;
                        }
                        shift = (*node).shift as c_uint;
                    }
                    child = rcu_deref_slot(slot_ptr(node, offset as usize))
                        as *mut bindings::xa_node;
                }
                slot = slot_ptr(node, offset as usize);
            }

            (*iter).index = start;
            if !node.is_null() {
                (*iter).next_index =
                    core::cmp::min(max, start | node_maxindex(node)).wrapping_add(1);
            } else {
                (*iter).next_index = 1;
            }
            (*iter).node = node;
            set_iter_tags(iter, node, offset, IDR_FREE);
            return slot;
        }
    }
}

/// Destroy an IDR's nodes.
#[no_mangle]
pub extern "C" fn idr_destroy(idr: *mut bindings::idr) {
    unsafe {
        let head = rcu_deref_slot(core::ptr::addr_of_mut!((*idr).idr_rt.xa_head));
        if radix_tree_is_internal_node(head) {
            radix_tree_free_nodes(head);
        }
        (*idr).idr_rt.xa_head = core::ptr::null_mut();
        root_tag_set(&mut (*idr).idr_rt, IDR_FREE);
    }
}

unsafe extern "C" fn radix_tree_node_ctor(arg: *mut c_void) {
    unsafe {
        rust_helper_ferrix_radix_ctor_reset(arg as *mut bindings::xa_node);
    }
}

unsafe extern "C" fn radix_tree_cpu_dead(cpu: c_uint) -> c_int {
    unsafe {
        let rtp = cpu_rtp(cpu);
        while (*rtp).nr != 0 {
            let node = (*rtp).nodes;
            (*rtp).nodes = (*node).parent;
            rust_helper_ferrix_radix_slab_free(node as *mut c_void);
            (*rtp).nr -= 1;
        }
        0
    }
}

/// Initialise the radix-tree node cache and CPU hotplug callback.
#[no_mangle]
pub extern "C" fn radix_tree_init() {
    unsafe {
        rust_helper_ferrix_radix_cache_init(Some(radix_tree_node_ctor));
        let ret = rust_helper_ferrix_radix_cpuhp_register(Some(radix_tree_cpu_dead));
        if ret < 0 {
            rust_helper_ferrix_radix_warn_on(1);
        }
    }
}

#[kunit_tests(ferrix_radix_tree)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    fn init_root(root: &mut bindings::xarray) {
        unsafe {
            rust_helper_ferrix_radix_init_root(root, bindings::GFP_KERNEL);
        }
    }

    #[test]
    fn radix_tree_insert_lookup_delete() {
        unsafe {
            let mut root: bindings::xarray = core::mem::zeroed();
            init_root(&mut root);

            let p0 = 0x1000usize as *mut c_void;
            let p64 = 0x2000usize as *mut c_void;
            let p4096 = 0x3000usize as *mut c_void;

            assert_eq!(radix_tree_insert(&mut root, 0, p0), 0);
            assert_eq!(radix_tree_insert(&mut root, 64, p64), 0);
            assert_eq!(radix_tree_insert(&mut root, 4096, p4096), 0);
            assert_eq!(
                radix_tree_insert(&mut root, 64, p0),
                -(bindings::EEXIST as c_int)
            );

            assert_eq!(radix_tree_lookup(&root, 0), p0);
            assert_eq!(radix_tree_lookup(&root, 64), p64);
            assert_eq!(radix_tree_lookup(&root, 4096), p4096);
            assert!(radix_tree_lookup(&root, 65).is_null());
            let slot = radix_tree_lookup_slot(&root, 64);
            assert!(!slot.is_null());
            assert_eq!(*slot, p64);

            assert_eq!(radix_tree_delete(&mut root, 64), p64);
            assert!(radix_tree_lookup(&root, 64).is_null());
            assert_eq!(radix_tree_delete(&mut root, 0), p0);
            assert_eq!(radix_tree_delete(&mut root, 4096), p4096);
            assert!(radix_tree_lookup(&root, 4096).is_null());
        }
    }

    #[test]
    fn radix_tree_tags_and_gang_lookup() {
        unsafe {
            let mut root: bindings::xarray = core::mem::zeroed();
            init_root(&mut root);

            let p0 = 0x4000usize as *mut c_void;
            let p3 = 0x5000usize as *mut c_void;
            let p70 = 0x6000usize as *mut c_void;
            let p4096 = 0x7000usize as *mut c_void;

            assert_eq!(radix_tree_insert(&mut root, 0, p0), 0);
            assert_eq!(radix_tree_insert(&mut root, 3, p3), 0);
            assert_eq!(radix_tree_insert(&mut root, 70, p70), 0);
            assert_eq!(radix_tree_insert(&mut root, 4096, p4096), 0);

            assert_eq!(radix_tree_tag_set(&mut root, 3, 1), p3);
            assert_eq!(radix_tree_tag_set(&mut root, 70, 1), p70);
            assert_ne!(radix_tree_tag_get(&root, 3, 1), 0);
            assert_ne!(radix_tree_tag_get(&root, 70, 1), 0);
            assert_eq!(radix_tree_tag_get(&root, 0, 1), 0);
            assert_ne!(radix_tree_tagged(&root, 1), 0);

            let mut results = [core::ptr::null_mut::<c_void>(); 8];
            let n = radix_tree_gang_lookup(
                &root,
                results.as_mut_ptr(),
                0,
                results.len() as c_uint,
            );
            assert_eq!(n, 4);
            assert_eq!(results[0], p0);
            assert_eq!(results[1], p3);
            assert_eq!(results[2], p70);
            assert_eq!(results[3], p4096);

            let mut tagged = [core::ptr::null_mut::<c_void>(); 8];
            let n = radix_tree_gang_lookup_tag(
                &root,
                tagged.as_mut_ptr(),
                0,
                8,
                1,
            );
            assert_eq!(n, 2);
            assert_eq!(tagged[0], p3);
            assert_eq!(tagged[1], p70);

            let mut slots = [core::ptr::null_mut::<*mut c_void>(); 8];
            let n = radix_tree_gang_lookup_tag_slot(
                &root,
                slots.as_mut_ptr(),
                0,
                8,
                1,
            );
            assert_eq!(n, 2);
            assert_eq!(*slots[0], p3);
            assert_eq!(*slots[1], p70);

            assert_eq!(radix_tree_tag_clear(&mut root, 3, 1), p3);
            assert_eq!(radix_tree_tag_get(&root, 3, 1), 0);
            assert_ne!(radix_tree_tagged(&root, 1), 0);
            assert_eq!(radix_tree_tag_clear(&mut root, 70, 1), p70);
            assert_eq!(radix_tree_tag_get(&root, 70, 1), 0);
            assert_eq!(radix_tree_tagged(&root, 1), 0);

            assert_eq!(radix_tree_delete(&mut root, 0), p0);
            assert_eq!(radix_tree_delete(&mut root, 3), p3);
            assert_eq!(radix_tree_delete(&mut root, 70), p70);
            assert_eq!(radix_tree_delete(&mut root, 4096), p4096);
        }
    }

    #[test]
    fn radix_tree_preload_roundtrip() {
        unsafe {
            assert_eq!(radix_tree_preload(bindings::GFP_KERNEL), 0);
            rust_helper_ferrix_radix_local_unlock();
            assert_eq!(radix_tree_maybe_preload(bindings::GFP_KERNEL), 0);
            rust_helper_ferrix_radix_local_unlock();
        }
    }
}
