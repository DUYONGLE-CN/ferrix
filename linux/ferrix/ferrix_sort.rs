// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/sort.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_SORT` instead of the C implementation.
//! It provides the same `sort`/`sort_r`/`sort_nonatomic`/`sort_r_nonatomic`
//! ABI and callback semantics.

use core::ffi::{c_int, c_void};

use kernel::{bindings, prelude::*};

type CmpR = bindings::cmp_r_func_t;
type SwapR = bindings::swap_r_func_t;

#[inline]
unsafe fn do_cmp(cmp: CmpR, a: *const c_void, b: *const c_void, priv_: *const c_void) -> c_int {
    unsafe {
        match cmp {
            Some(f) => f(a, b, priv_),
            None => 0,
        }
    }
}

#[inline]
unsafe fn do_swap(
    base: *mut u8,
    i: usize,
    j: usize,
    size: usize,
    swap: SwapR,
    priv_: *const c_void,
) {
    unsafe {
        let a = base.add(i * size) as *mut c_void;
        let b = base.add(j * size) as *mut c_void;
        match swap {
            Some(f) => f(a, b, size as c_int, priv_),
            None => core::ptr::swap_nonoverlapping(
                a.cast::<u8>(),
                b.cast::<u8>(),
                size,
            ),
        }
    }
}

unsafe fn sift_down(
    base: *mut u8,
    mut root: usize,
    end: usize,
    size: usize,
    cmp: CmpR,
    swap: SwapR,
    priv_: *const c_void,
) {
    unsafe {
        loop {
            let child = root * 2 + 1;
            if child >= end {
                break;
            }

            let mut largest = root;
            let child_ptr = base.add(child * size).cast_const().cast::<c_void>();
            let root_ptr = base.add(root * size).cast_const().cast::<c_void>();
            if do_cmp(cmp, child_ptr, root_ptr, priv_) > 0 {
                largest = child;
            }

            if child + 1 < end {
                let right_ptr = base
                    .add((child + 1) * size)
                    .cast_const()
                    .cast::<c_void>();
                let largest_ptr = base
                    .add(largest * size)
                    .cast_const()
                    .cast::<c_void>();
                if do_cmp(cmp, right_ptr, largest_ptr, priv_) > 0 {
                    largest = child + 1;
                }
            }

            if largest == root {
                break;
            }

            do_swap(base, root, largest, size, swap, priv_);
            root = largest;
        }
    }
}

unsafe fn sort_impl(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp: CmpR,
    swap: SwapR,
    priv_: *const c_void,
    may_schedule: bool,
) {
    unsafe {
        if base.is_null() || num < 2 || size == 0 {
            return;
        }

        let base = base.cast::<u8>();

        let mut start = num / 2;
        while start > 0 {
            start -= 1;
            sift_down(base, start, num, size, cmp, swap, priv_);
        }

        let mut end = num;
        while end > 1 {
            end -= 1;
            do_swap(base, 0, end, size, swap, priv_);
            sift_down(base, 0, end, size, cmp, swap, priv_);
            if may_schedule {
                bindings::cond_resched();
            }
        }
    }
}

#[repr(C)]
struct Wrapper {
    cmp: bindings::cmp_func_t,
    swap: bindings::swap_func_t,
}

unsafe extern "C" fn cmp_wrapper(
    a: *const c_void,
    b: *const c_void,
    priv_: *const c_void,
) -> c_int {
    unsafe {
        let w = &*(priv_ as *const Wrapper);
        match w.cmp {
            Some(f) => f(a, b),
            None => 0,
        }
    }
}

unsafe extern "C" fn swap_wrapper(
    a: *mut c_void,
    b: *mut c_void,
    size: c_int,
    priv_: *const c_void,
) {
    unsafe {
        let w = &*(priv_ as *const Wrapper);
        if let Some(f) = w.swap {
            f(a, b, size);
        }
    }
}

/// Sort an array with a private-data comparator (`lib/sort.c:sort_r`).
#[no_mangle]
pub extern "C" fn sort_r(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_r_func_t,
    swap_func: bindings::swap_r_func_t,
    priv_: *const c_void,
) {
    unsafe {
        sort_impl(base, num, size, cmp_func, swap_func, priv_, false);
    }
}

/// Sort an array with periodic rescheduling (`lib/sort.c:sort_r_nonatomic`).
#[no_mangle]
pub extern "C" fn sort_r_nonatomic(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_r_func_t,
    swap_func: bindings::swap_r_func_t,
    priv_: *const c_void,
) {
    unsafe {
        sort_impl(base, num, size, cmp_func, swap_func, priv_, true);
    }
}

/// Sort an array (`lib/sort.c:sort`).
#[no_mangle]
pub extern "C" fn sort(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_func_t,
    swap_func: bindings::swap_func_t,
) {
    let w = Wrapper {
        cmp: cmp_func,
        swap: swap_func,
    };
    let swap = if w.swap.is_some() {
        Some(swap_wrapper as unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            c_int,
            *const c_void,
        ))
    } else {
        None
    };

    unsafe {
        sort_impl(
            base,
            num,
            size,
            Some(cmp_wrapper
                as unsafe extern "C" fn(
                    *const c_void,
                    *const c_void,
                    *const c_void,
                ) -> c_int),
            swap,
            &w as *const Wrapper as *const c_void,
            false,
        );
    }
}

/// Sort an array with periodic rescheduling (`lib/sort.c:sort_nonatomic`).
#[no_mangle]
pub extern "C" fn sort_nonatomic(
    base: *mut c_void,
    num: usize,
    size: usize,
    cmp_func: bindings::cmp_func_t,
    swap_func: bindings::swap_func_t,
) {
    let w = Wrapper {
        cmp: cmp_func,
        swap: swap_func,
    };
    let swap = if w.swap.is_some() {
        Some(swap_wrapper as unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            c_int,
            *const c_void,
        ))
    } else {
        None
    };

    unsafe {
        sort_impl(
            base,
            num,
            size,
            Some(cmp_wrapper
                as unsafe extern "C" fn(
                    *const c_void,
                    *const c_void,
                    *const c_void,
                ) -> c_int),
            swap,
            &w as *const Wrapper as *const c_void,
            true,
        );
    }
}

#[kunit_tests(ferrix_sort)]
mod tests {
    use super::*;

    unsafe extern "C" fn cmp_i32(a: *const c_void, b: *const c_void) -> c_int {
        unsafe {
            let a = *(a as *const i32);
            let b = *(b as *const i32);
            (a > b) as c_int - (a < b) as c_int
        }
    }

    unsafe extern "C" fn cmp_r_i32(
        a: *const c_void,
        b: *const c_void,
        _priv: *const c_void,
    ) -> c_int {
        unsafe {
            let a = *(a as *const i32);
            let b = *(b as *const i32);
            (a > b) as c_int - (a < b) as c_int
        }
    }

    unsafe extern "C" fn cmp_u16(a: *const c_void, b: *const c_void) -> c_int {
        unsafe {
            let a = *(a as *const u16);
            let b = *(b as *const u16);
            (a > b) as c_int - (a < b) as c_int
        }
    }

    unsafe extern "C" fn cmp_u8(a: *const c_void, b: *const c_void) -> c_int {
        unsafe {
            let a = *(a as *const u8);
            let b = *(b as *const u8);
            (a > b) as c_int - (a < b) as c_int
        }
    }

    struct SwapCtx {
        swaps: usize,
    }

    unsafe extern "C" fn swap_plain(a: *mut c_void, b: *mut c_void, size: c_int) {
        unsafe {
            core::ptr::swap_nonoverlapping(
                a.cast::<u8>(),
                b.cast::<u8>(),
                size as usize,
            );
        }
    }

    unsafe extern "C" fn swap_r_ctx(
        a: *mut c_void,
        b: *mut c_void,
        size: c_int,
        priv_: *const c_void,
    ) {
        unsafe {
            let ctx = &mut *(priv_ as *mut SwapCtx);
            ctx.swaps += 1;
            core::ptr::swap_nonoverlapping(
                a.cast::<u8>(),
                b.cast::<u8>(),
                size as usize,
            );
        }
    }

    #[test]
    fn sort_basic_and_sizes() {
        let mut a: [i32; 8] = [5, -1, 9, 0, 3, 3, 7, -4];
        sort(
            a.as_mut_ptr().cast(),
            a.len(),
            core::mem::size_of::<i32>(),
            Some(cmp_i32),
            None,
        );
        assert_eq!(a, [-4, -1, 0, 3, 3, 5, 7, 9]);

        // Non-4-byte-aligned element size.
        let mut b: [u16; 5] = [500, 2, 65535, 17, 0];
        sort(
            b.as_mut_ptr().cast(),
            b.len(),
            core::mem::size_of::<u16>(),
            Some(cmp_u16),
            None,
        );
        assert_eq!(b, [0, 2, 17, 500, 65535]);

        // 1-byte element size.
        let mut c: [u8; 6] = [9, 1, 7, 3, 5, 2];
        sort(
            c.as_mut_ptr().cast(),
            c.len(),
            core::mem::size_of::<u8>(),
            Some(cmp_u8),
            None,
        );
        assert_eq!(c, [1, 2, 3, 5, 7, 9]);

        // Custom plain swap callback.
        let mut d: [i32; 4] = [4, 2, 3, 1];
        sort(
            d.as_mut_ptr().cast(),
            d.len(),
            core::mem::size_of::<i32>(),
            Some(cmp_i32),
            Some(swap_plain),
        );
        assert_eq!(d, [1, 2, 3, 4]);

        // Edge sizes must not dereference.
        sort(
            core::ptr::null_mut(),
            0,
            4,
            Some(cmp_i32),
            None,
        );
        let mut one = [7i32];
        sort(
            one.as_mut_ptr().cast(),
            one.len(),
            core::mem::size_of::<i32>(),
            Some(cmp_i32),
            None,
        );
        assert_eq!(one, [7]);
    }

    #[test]
    fn sort_r_custom_swap_and_priv() {
        let mut a: [i32; 16] = [
            15, 3, 9, 1, 12, 7, 0, 14, 5, 11, 2, 8, 13, 4, 10, 6,
        ];
        let mut ctx = SwapCtx { swaps: 0 };

        sort_r(
            a.as_mut_ptr().cast(),
            a.len(),
            core::mem::size_of::<i32>(),
            Some(cmp_r_i32),
            Some(swap_r_ctx),
            &mut ctx as *mut SwapCtx as *const c_void,
        );
        for i in 0..a.len() {
            assert_eq!(a[i], i as i32);
        }
        assert!(ctx.swaps > 0);
    }

    #[test]
    fn sort_nonatomic_variants() {
        let mut a: [i32; 6] = [6, 1, 5, 2, 4, 3];
        sort_nonatomic(
            a.as_mut_ptr().cast(),
            a.len(),
            core::mem::size_of::<i32>(),
            Some(cmp_i32),
            Some(swap_plain),
        );
        assert_eq!(a, [1, 2, 3, 4, 5, 6]);

        let mut b: [i32; 6] = [9, -2, 4, 0, 7, 1];
        sort_r_nonatomic(
            b.as_mut_ptr().cast(),
            b.len(),
            core::mem::size_of::<i32>(),
            Some(cmp_r_i32),
            None,
            core::ptr::null(),
        );
        assert_eq!(b, [-2, 0, 1, 4, 7, 9]);
    }
}
