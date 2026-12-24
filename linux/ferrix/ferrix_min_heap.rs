// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/min_heap.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_MIN_HEAP`. The exported `__min_heap_*`
//! entry points and callback ABI are preserved.

use core::ffi::c_void;

use kernel::{bindings, prelude::*};

/// Header shared by min-heap types (fields before the preallocated storage).
#[repr(C)]
pub struct MinHeapChar {
    /// Number of elements currently in the heap.
    pub nr: usize,
    /// Maximum number of elements the heap storage can hold.
    pub size: usize,
    /// Pointer to the first element in the backing array.
    pub data: *mut u8,
}

/// Comparison callback type used by min-heaps.
pub type LessFn =
    Option<unsafe extern "C" fn(*const c_void, *const c_void, *mut c_void) -> bool>;
/// Swap callback type used by min-heaps.
pub type SwapFn = Option<unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>;

/// Callback table matching `struct min_heap_callbacks`.
#[repr(C)]
pub struct MinHeapCallbacks {
    /// Returns whether the left-hand element is less than the right-hand one.
    pub less: LessFn,
    /// Optional swap implementation for custom element types.
    pub swp: SwapFn,
}

#[inline]
fn parent(mut i: usize, lsbit: usize, size: usize) -> usize {
    i = i.wrapping_sub(size);
    i = i.wrapping_sub(size & (i & lsbit).wrapping_neg());
    i / 2
}

#[inline]
unsafe fn call_less(
    func: *const MinHeapCallbacks,
    lhs: *const u8,
    rhs: *const u8,
    args: *mut c_void,
) -> bool {
    unsafe {
        match (*func).less {
            Some(less) => less(lhs as *const c_void, rhs as *const c_void, args),
            None => false,
        }
    }
}

unsafe fn swap_elements(
    lhs: *mut u8,
    rhs: *mut u8,
    elem_size: usize,
    swp: SwapFn,
    args: *mut c_void,
) {
    unsafe {
        if let Some(swp) = swp {
            swp(lhs as *mut c_void, rhs as *mut c_void, args);
        } else {
            let mut i = 0usize;
            while i < elem_size {
                core::ptr::swap(lhs.add(i), rhs.add(i));
                i += 1;
            }
        }
    }
}

unsafe fn do_sift_down(
    heap: *mut MinHeapChar,
    pos: usize,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    unsafe {
        let lsbit = elem_size & elem_size.wrapping_neg();
        let data = (*heap).data;
        let swp = (*func).swp;
        let a = pos.wrapping_mul(elem_size);
        let n = (*heap).nr.wrapping_mul(elem_size);
        let mut b = a;
        let mut c: usize;
        let mut d: usize;

        loop {
            c = b.wrapping_mul(2).wrapping_add(elem_size);
            d = c.wrapping_add(elem_size);
            if d >= n {
                break;
            }
            b = if call_less(func, data.add(c), data.add(d), args) {
                c
            } else {
                d
            };
        }
        if d == n {
            b = c;
        }

        while b != a && call_less(func, data.add(a), data.add(b), args) {
            b = parent(b, lsbit, elem_size);
        }

        let cpos = b;
        while b != a {
            b = parent(b, lsbit, elem_size);
            swap_elements(data.add(b), data.add(cpos), elem_size, swp, args);
        }
    }
}

unsafe fn do_sift_up(
    heap: *mut MinHeapChar,
    elem_size: usize,
    idx: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    unsafe {
        let lsbit = elem_size & elem_size.wrapping_neg();
        let data = (*heap).data;
        let swp = (*func).swp;
        let mut a = idx.wrapping_mul(elem_size);

        while a != 0 {
            let b = parent(a, lsbit, elem_size);
            if call_less(func, data.add(b), data.add(a), args) {
                break;
            }
            swap_elements(data.add(a), data.add(b), elem_size, swp, args);
            a = b;
        }
    }
}

/// Initialise a min-heap header.
#[no_mangle]
pub extern "C" fn __min_heap_init(heap: *mut MinHeapChar, data: *mut c_void, size: usize) {
    unsafe {
        (*heap).nr = 0;
        (*heap).size = size;
        if !data.is_null() {
            (*heap).data = data as *mut u8;
        } else {
            (*heap).data = (heap as *mut u8).add(core::mem::size_of::<MinHeapChar>());
        }
    }
}

/// Return a pointer to the minimum element, or NULL when empty.
#[no_mangle]
pub extern "C" fn __min_heap_peek(heap: *mut MinHeapChar) -> *mut c_void {
    unsafe {
        if (*heap).nr != 0 {
            (*heap).data as *mut c_void
        } else {
            core::ptr::null_mut()
        }
    }
}

/// Return whether the heap is at capacity.
#[no_mangle]
pub extern "C" fn __min_heap_full(heap: *mut MinHeapChar) -> bool {
    unsafe { (*heap).nr == (*heap).size }
}

/// Sift the element at `pos` down the heap.
#[no_mangle]
pub extern "C" fn __min_heap_sift_down(
    heap: *mut MinHeapChar,
    pos: usize,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    unsafe {
        do_sift_down(heap, pos, elem_size, func, args);
    }
}

/// Sift the element at `idx` up the heap.
#[no_mangle]
pub extern "C" fn __min_heap_sift_up(
    heap: *mut MinHeapChar,
    elem_size: usize,
    idx: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    unsafe {
        do_sift_up(heap, elem_size, idx, func, args);
    }
}

/// Heapify all elements in O(n).
#[no_mangle]
pub extern "C" fn __min_heapify_all(
    heap: *mut MinHeapChar,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    unsafe {
        let mut i = ((*heap).nr / 2) as isize - 1;
        while i >= 0 {
            do_sift_down(heap, i as usize, elem_size, func, args);
            i -= 1;
        }
    }
}

/// Remove the minimum element from the heap.
#[no_mangle]
pub extern "C" fn __min_heap_pop(
    heap: *mut MinHeapChar,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) -> bool {
    unsafe {
        if (*heap).nr == 0 {
            bindings::__warn_printk(c"Popping an empty heap\n".as_ptr().cast());
            return false;
        }
        (*heap).nr -= 1;
        let data = (*heap).data;
        let src = data.add((*heap).nr.wrapping_mul(elem_size));
        core::ptr::copy(src, data, elem_size);
        do_sift_down(heap, 0, elem_size, func, args);
        true
    }
}

/// Replace the minimum element and restore the heap property.
#[no_mangle]
pub extern "C" fn __min_heap_pop_push(
    heap: *mut MinHeapChar,
    element: *const c_void,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) {
    unsafe {
        let data = (*heap).data;
        core::ptr::copy(element as *const u8, data, elem_size);
        do_sift_down(heap, 0, elem_size, func, args);
    }
}

/// Push an element onto the heap.
#[no_mangle]
pub extern "C" fn __min_heap_push(
    heap: *mut MinHeapChar,
    element: *const c_void,
    elem_size: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) -> bool {
    unsafe {
        if (*heap).nr >= (*heap).size {
            bindings::__warn_printk(c"Pushing on a full heap\n".as_ptr().cast());
            return false;
        }
        let pos = (*heap).nr;
        let dst = (*heap).data.add(pos.wrapping_mul(elem_size));
        core::ptr::copy(element as *const u8, dst, elem_size);
        (*heap).nr += 1;
        do_sift_up(heap, elem_size, pos, func, args);
        true
    }
}

/// Delete the element at `idx` from the heap.
#[no_mangle]
pub extern "C" fn __min_heap_del(
    heap: *mut MinHeapChar,
    elem_size: usize,
    idx: usize,
    func: *const MinHeapCallbacks,
    args: *mut c_void,
) -> bool {
    unsafe {
        if (*heap).nr == 0 {
            bindings::__warn_printk(c"Popping an empty heap\n".as_ptr().cast());
            return false;
        }
        let swp = (*func).swp;
        let data = (*heap).data;
        (*heap).nr -= 1;
        if idx == (*heap).nr {
            return true;
        }
        swap_elements(
            data.add(idx.wrapping_mul(elem_size)),
            data.add((*heap).nr.wrapping_mul(elem_size)),
            elem_size,
            swp,
            args,
        );
        do_sift_up(heap, elem_size, idx, func, args);
        do_sift_down(heap, idx, elem_size, func, args);
        true
    }
}

#[kunit_tests(ferrix_min_heap)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    unsafe extern "C" fn less_u32(
        lhs: *const c_void,
        rhs: *const c_void,
        _args: *mut c_void,
    ) -> bool {
        unsafe { *(lhs as *const u32) < *(rhs as *const u32) }
    }

    unsafe extern "C" fn swap_u32(
        lhs: *mut c_void,
        rhs: *mut c_void,
        _args: *mut c_void,
    ) {
        unsafe {
            core::ptr::swap(lhs as *mut u32, rhs as *mut u32);
        }
    }

    #[test]
    fn min_heap_push_pop_order() {
        unsafe {
            let mut storage = [0u32; 16];
            let mut heap = MinHeapChar {
                nr: 0,
                size: 0,
                data: core::ptr::null_mut(),
            };
            let callbacks = MinHeapCallbacks {
                less: Some(less_u32),
                swp: None,
            };
            __min_heap_init(
                &mut heap,
                storage.as_mut_ptr() as *mut c_void,
                storage.len(),
            );
            assert_eq!(heap.nr, 0);
            assert_eq!(heap.size, 16);

            let values = [5u32, 3, 8, 1, 9, 2];
            for v in values {
                assert!(__min_heap_push(
                    &mut heap,
                    &v as *const u32 as *const c_void,
                    core::mem::size_of::<u32>(),
                    &callbacks,
                    core::ptr::null_mut(),
                ));
            }
            assert_eq!(heap.nr, 6);
            assert_eq!(*(__min_heap_peek(&mut heap) as *const u32), 1);

            let mut out = [0u32; 6];
            for i in 0..out.len() {
                out[i] = *(__min_heap_peek(&mut heap) as *const u32);
                assert!(__min_heap_pop(
                    &mut heap,
                    core::mem::size_of::<u32>(),
                    &callbacks,
                    core::ptr::null_mut(),
                ));
            }
            assert_eq!(out, [1, 2, 3, 5, 8, 9]);
            assert_eq!(heap.nr, 0);
            assert!(__min_heap_peek(&mut heap).is_null());
        }
    }

    #[test]
    fn min_heap_delete_pop_push_and_custom_swap() {
        unsafe {
            let mut storage = [0u32; 16];
            let mut heap = MinHeapChar {
                nr: 0,
                size: 0,
                data: core::ptr::null_mut(),
            };
            let callbacks = MinHeapCallbacks {
                less: Some(less_u32),
                swp: Some(swap_u32),
            };
            let es = core::mem::size_of::<u32>();
            __min_heap_init(
                &mut heap,
                storage.as_mut_ptr() as *mut c_void,
                storage.len(),
            );

            let values = [10u32, 20, 30, 40, 50];
            for v in values {
                assert!(__min_heap_push(
                    &mut heap,
                    &v as *const u32 as *const c_void,
                    es,
                    &callbacks,
                    core::ptr::null_mut(),
                ));
            }
            assert!(__min_heap_del(
                &mut heap,
                es,
                1,
                &callbacks,
                core::ptr::null_mut(),
            ));
            assert_eq!(heap.nr, 4);

            let mut out = [0u32; 4];
            for i in 0..out.len() {
                out[i] = *(__min_heap_peek(&mut heap) as *const u32);
                assert!(__min_heap_pop(
                    &mut heap,
                    es,
                    &callbacks,
                    core::ptr::null_mut(),
                ));
            }
            assert_eq!(out, [10, 30, 40, 50]);

            let a = 8u32;
            let b = 6u32;
            let c = 4u32;
            assert!(__min_heap_push(
                &mut heap,
                &a as *const u32 as *const c_void,
                es,
                &callbacks,
                core::ptr::null_mut(),
            ));
            assert!(__min_heap_push(
                &mut heap,
                &b as *const u32 as *const c_void,
                es,
                &callbacks,
                core::ptr::null_mut(),
            ));
            __min_heap_pop_push(
                &mut heap,
                &c as *const u32 as *const c_void,
                es,
                &callbacks,
                core::ptr::null_mut(),
            );
            assert_eq!(heap.nr, 2);
            assert_eq!(*(__min_heap_peek(&mut heap) as *const u32), 4);
        }
    }

    #[repr(C)]
    struct TestHeap {
        header: MinHeapChar,
        data: [u32; 8],
    }

    #[test]
    fn min_heap_preallocated_and_heapify() {
        unsafe {
            let mut test = TestHeap {
                header: MinHeapChar {
                    nr: 0,
                    size: 0,
                    data: core::ptr::null_mut(),
                },
                data: [0u32; 8],
            };
            let callbacks = MinHeapCallbacks {
                less: Some(less_u32),
                swp: None,
            };
            let es = core::mem::size_of::<u32>();
            __min_heap_init(&mut test.header, core::ptr::null_mut(), 8);
            assert_eq!(
                test.header.data,
                test.data.as_mut_ptr() as *mut u8
            );
            assert!(__min_heap_full(&mut test.header) == false);

            test.data[..5].copy_from_slice(&[7, 2, 9, 1, 5]);
            test.header.nr = 5;
            __min_heapify_all(
                &mut test.header,
                es,
                &callbacks,
                core::ptr::null_mut(),
            );
            assert_eq!(*(__min_heap_peek(&mut test.header) as *const u32), 1);

            let mut out = [0u32; 5];
            for i in 0..out.len() {
                out[i] = *(__min_heap_peek(&mut test.header) as *const u32);
                assert!(__min_heap_pop(
                    &mut test.header,
                    es,
                    &callbacks,
                    core::ptr::null_mut(),
                ));
            }
            assert_eq!(out, [1, 2, 5, 7, 9]);

            test.header.nr = 8;
            assert!(__min_heap_full(&mut test.header));
        }
    }
}
