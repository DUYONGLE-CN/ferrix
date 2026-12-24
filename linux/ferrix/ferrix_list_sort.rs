// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/list_sort.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_LIST_SORT` instead of the C
//! implementation. It preserves the stable merge-sort algorithm and ABI.

use core::ffi::{c_int, c_void};

use kernel::{bindings, prelude::*};

type ListHead = bindings::list_head;
type ListCmp = Option<
    unsafe extern "C" fn(*mut c_void, *const ListHead, *const ListHead) -> c_int,
>;

#[inline]
unsafe fn do_cmp(
    priv_: *mut c_void,
    cmp: ListCmp,
    a: *mut ListHead,
    b: *mut ListHead,
) -> c_int {
    unsafe {
        match cmp {
            Some(f) => f(priv_, a as *const ListHead, b as *const ListHead),
            None => 0,
        }
    }
}

#[inline]
unsafe fn merge(
    priv_: *mut c_void,
    cmp: ListCmp,
    mut a: *mut ListHead,
    mut b: *mut ListHead,
) -> *mut ListHead {
    unsafe {
        let mut head: *mut ListHead = core::ptr::null_mut();
        let mut tail: *mut *mut ListHead = &mut head;

        loop {
            if do_cmp(priv_, cmp, a, b) <= 0 {
                *tail = a;
                tail = &mut (*a).next;
                a = (*a).next;
                if a.is_null() {
                    *tail = b;
                    break;
                }
            } else {
                *tail = b;
                tail = &mut (*b).next;
                b = (*b).next;
                if b.is_null() {
                    *tail = a;
                    break;
                }
            }
        }
        head
    }
}

#[inline]
unsafe fn merge_final(
    priv_: *mut c_void,
    cmp: ListCmp,
    head: *mut ListHead,
    mut a: *mut ListHead,
    mut b: *mut ListHead,
) {
    unsafe {
        let mut tail = head;

        loop {
            if do_cmp(priv_, cmp, a, b) <= 0 {
                (*tail).next = a;
                (*a).prev = tail;
                tail = a;
                a = (*a).next;
                if a.is_null() {
                    break;
                }
            } else {
                (*tail).next = b;
                (*b).prev = tail;
                tail = b;
                b = (*b).next;
                if b.is_null() {
                    b = a;
                    break;
                }
            }
        }

        (*tail).next = b;
        while !b.is_null() {
            (*b).prev = tail;
            tail = b;
            b = (*b).next;
        }

        (*tail).next = head;
        (*head).prev = tail;
    }
}

/// Sort a circular doubly-linked list (`lib/list_sort.c:list_sort`).
#[no_mangle]
pub extern "C" fn list_sort(
    priv_: *mut c_void,
    head: *mut ListHead,
    cmp: ListCmp,
) {
    unsafe {
        if head.is_null() {
            return;
        }

        let mut list = (*head).next;
        let mut pending: *mut ListHead = core::ptr::null_mut();
        let mut count: usize = 0;

        if list == (*head).prev {
            return;
        }

        (*(*head).prev).next = core::ptr::null_mut();

        loop {
            let mut bits = count;
            let mut tail: *mut *mut ListHead = &mut pending;

            while bits & 1 != 0 {
                tail = &mut (**tail).prev;
                bits >>= 1;
            }

            if bits != 0 {
                let a = *tail;
                let b = (*a).prev;

                let merged = merge(priv_, cmp, b, a);
                (*merged).prev = (*b).prev;
                *tail = merged;
            }

            (*list).prev = pending;
            pending = list;
            list = (*list).next;
            (*pending).next = core::ptr::null_mut();
            count += 1;

            if list.is_null() {
                break;
            }
        }

        list = pending;
        pending = (*pending).prev;

        loop {
            let next = (*pending).prev;
            if next.is_null() {
                break;
            }
            list = merge(priv_, cmp, pending, list);
            pending = next;
        }

        merge_final(priv_, cmp, head, pending, list);
    }
}

#[kunit_tests(ferrix_list_sort)]
mod tests {
    use super::*;

    #[repr(C)]
    struct TestNode {
        list: ListHead,
        key: u32,
        seq: u32,
    }

    unsafe extern "C" fn cmp_key(
        _priv: *mut c_void,
        a: *const ListHead,
        b: *const ListHead,
    ) -> c_int {
        unsafe {
            let a = &*(a as *const TestNode);
            let b = &*(b as *const TestNode);
            (a.key > b.key) as c_int - (a.key < b.key) as c_int
        }
    }

    unsafe fn init_head(head: *mut ListHead) {
        unsafe {
            (*head).next = head;
            (*head).prev = head;
        }
    }

    unsafe fn append(head: *mut ListHead, node: *mut ListHead) {
        unsafe {
            let prev = (*head).prev;
            (*node).next = head;
            (*node).prev = prev;
            (*prev).next = node;
            (*head).prev = node;
        }
    }

    unsafe fn verify_list(
        head: *mut ListHead,
        count: usize,
        keys_sorted: bool,
        stable: bool,
    ) {
        unsafe {
            let mut prev = head;
            let mut node = (*head).next;
            let mut seen = 0usize;
            let mut last_key = 0u32;
            let mut last_seq = 0u32;
            let mut have_last = false;

            while node != head {
                assert!(seen < count + 1);
                let item = &*(node as *const TestNode);
                assert!((*node).prev == prev);
                assert!((*prev).next == node);

                if have_last {
                    assert!(item.key >= last_key);
                    if stable && item.key == last_key {
                        assert!(item.seq > last_seq);
                    }
                }
                if keys_sorted {
                    if have_last {
                        assert!(item.key >= last_key);
                    }
                }
                last_key = item.key;
                last_seq = item.seq;
                have_last = true;
                prev = node;
                node = (*node).next;
                seen += 1;
            }

            assert_eq!(seen, count);
            assert!((*head).prev == prev);
        }
    }

    fn make_nodes(count: usize) -> Option<KVec<TestNode>> {
        let mut nodes = match KVec::<TestNode>::with_capacity(count, GFP_KERNEL) {
            Ok(v) => v,
            Err(_) => return None,
        };
        for _ in 0..count {
            if nodes
                .push(unsafe { core::mem::zeroed() }, GFP_KERNEL)
                .is_err()
            {
                return None;
            }
        }
        Some(nodes)
    }

    #[test]
    fn list_sort_stability_and_links() {
        let n = 64usize;
        let mut nodes = match make_nodes(n) {
            Some(v) => v,
            None => {
                assert!(false);
                return;
            }
        };
        let base = nodes.as_mut_ptr();
        let mut head = unsafe { core::mem::zeroed::<ListHead>() };
        let head_ptr = &mut head as *mut ListHead;
        unsafe { init_head(head_ptr) };

        let mut state = 0x9e37_79b9u32;
        for i in 0..n {
            unsafe {
                let node = &mut *base.add(i);
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                node.key = state % 7;
                node.seq = i as u32;
                append(head_ptr, &mut node.list);
            }
        }

        list_sort(core::ptr::null_mut(), head_ptr, Some(cmp_key));
        unsafe { verify_list(head_ptr, n, true, true) };
    }

    #[test]
    fn list_sort_empty_and_single() {
        let mut head = unsafe { core::mem::zeroed::<ListHead>() };
        let head_ptr = &mut head as *mut ListHead;
        unsafe { init_head(head_ptr) };
        list_sort(core::ptr::null_mut(), head_ptr, Some(cmp_key));
        assert!(head.next == head_ptr && head.prev == head_ptr);

        let mut node = unsafe { core::mem::zeroed::<TestNode>() };
        unsafe {
            node.key = 42;
            node.seq = 0;
            append(head_ptr, &mut node.list);
        }
        list_sort(core::ptr::null_mut(), head_ptr, Some(cmp_key));
        assert!(head.next == &mut node.list as *mut ListHead);
        assert!(head.prev == &mut node.list as *mut ListHead);
        assert!(node.list.next == head_ptr && node.list.prev == head_ptr);
    }

    #[test]
    fn list_sort_random_stress() {
        let n = 512usize;
        let mut nodes = match make_nodes(n) {
            Some(v) => v,
            None => {
                assert!(false);
                return;
            }
        };
        let base = nodes.as_mut_ptr();
        let mut head = unsafe { core::mem::zeroed::<ListHead>() };
        let head_ptr = &mut head as *mut ListHead;
        unsafe { init_head(head_ptr) };

        let mut state = 0x1234_5678u32;
        for i in 0..n {
            unsafe {
                let node = &mut *base.add(i);
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                node.key = state % 251;
                node.seq = i as u32;
                append(head_ptr, &mut node.list);
            }
        }

        list_sort(core::ptr::null_mut(), head_ptr, Some(cmp_key));
        unsafe { verify_list(head_ptr, n, true, true) };
    }
}
