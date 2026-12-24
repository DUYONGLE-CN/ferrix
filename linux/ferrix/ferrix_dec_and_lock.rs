// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/dec_and_lock.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_DEC_AND_LOCK` instead of the C
//! implementation. Atomic and lock primitives are delegated to small C
//! helpers to preserve the exact kernel atomics/lockdep semantics.

use kernel::{bindings, prelude::*};

unsafe extern "C" {
    fn rust_helper_ferrix_atomic_add_unless(v: *mut bindings::atomic_t, a: c_int, u: c_int) -> bool;
    fn rust_helper_ferrix_atomic_dec_and_test(v: *mut bindings::atomic_t) -> bool;
    fn rust_helper_ferrix_atomic_set(v: *mut bindings::atomic_t, i: c_int);
    fn rust_helper_ferrix_atomic_read(v: *const bindings::atomic_t) -> c_int;

    fn rust_helper_ferrix_spin_lock(lock: *mut bindings::spinlock_t);
    fn rust_helper_ferrix_spin_unlock(lock: *mut bindings::spinlock_t);
    fn rust_helper_ferrix_spin_lock_irqsave(lock: *mut bindings::spinlock_t) -> c_ulong;
    fn rust_helper_ferrix_spin_unlock_irqrestore(lock: *mut bindings::spinlock_t, flags: c_ulong);
    fn rust_helper_ferrix_spin_lock_init(lock: *mut bindings::spinlock_t);
    fn rust_helper_ferrix_spin_is_locked(lock: *const bindings::spinlock_t) -> bool;

    fn rust_helper_ferrix_raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    fn rust_helper_ferrix_raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    fn rust_helper_ferrix_raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn rust_helper_ferrix_raw_spin_unlock_irqrestore(
        lock: *mut bindings::raw_spinlock_t,
        flags: c_ulong,
    );
    fn rust_helper_ferrix_raw_spin_lock_init(lock: *mut bindings::raw_spinlock_t);
    fn rust_helper_ferrix_raw_spin_is_locked(lock: *const bindings::raw_spinlock_t) -> bool;
}

/// Decrement a reference count and return locked if it reached zero.
#[no_mangle]
pub extern "C" fn atomic_dec_and_lock(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::spinlock_t,
) -> c_int {
    unsafe {
        if rust_helper_ferrix_atomic_add_unless(atomic, -1, 1) {
            return 0;
        }

        rust_helper_ferrix_spin_lock(lock);
        if rust_helper_ferrix_atomic_dec_and_test(atomic) {
            return 1;
        }
        rust_helper_ferrix_spin_unlock(lock);
        0
    }
}

/// IRQ-safe variant of `atomic_dec_and_lock()`.
#[no_mangle]
pub extern "C" fn _atomic_dec_and_lock_irqsave(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::spinlock_t,
    flags: *mut c_ulong,
) -> c_int {
    unsafe {
        if rust_helper_ferrix_atomic_add_unless(atomic, -1, 1) {
            return 0;
        }

        *flags = rust_helper_ferrix_spin_lock_irqsave(lock);
        if rust_helper_ferrix_atomic_dec_and_test(atomic) {
            return 1;
        }
        rust_helper_ferrix_spin_unlock_irqrestore(lock, *flags);
        0
    }
}

/// Raw-spinlock variant of `atomic_dec_and_lock()`.
#[no_mangle]
pub extern "C" fn atomic_dec_and_raw_lock(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::raw_spinlock_t,
) -> c_int {
    unsafe {
        if rust_helper_ferrix_atomic_add_unless(atomic, -1, 1) {
            return 0;
        }

        rust_helper_ferrix_raw_spin_lock(lock);
        if rust_helper_ferrix_atomic_dec_and_test(atomic) {
            return 1;
        }
        rust_helper_ferrix_raw_spin_unlock(lock);
        0
    }
}

/// IRQ-safe raw-spinlock variant of `atomic_dec_and_lock()`.
#[no_mangle]
pub extern "C" fn _atomic_dec_and_raw_lock_irqsave(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::raw_spinlock_t,
    flags: *mut c_ulong,
) -> c_int {
    unsafe {
        if rust_helper_ferrix_atomic_add_unless(atomic, -1, 1) {
            return 0;
        }

        *flags = rust_helper_ferrix_raw_spin_lock_irqsave(lock);
        if rust_helper_ferrix_atomic_dec_and_test(atomic) {
            return 1;
        }
        rust_helper_ferrix_raw_spin_unlock_irqrestore(lock, *flags);
        0
    }
}

#[kunit_tests(ferrix_dec_and_lock)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    #[test]
    fn atomic_dec_and_lock_refcount() {
        unsafe {
            let mut atomic: bindings::atomic_t = core::mem::zeroed();
            let mut lock: bindings::spinlock_t = core::mem::zeroed();
            rust_helper_ferrix_spin_lock_init(&mut lock);

            rust_helper_ferrix_atomic_set(&mut atomic, 2);
            assert_eq!(atomic_dec_and_lock(&mut atomic, &mut lock), 0);
            assert_eq!(rust_helper_ferrix_atomic_read(&atomic), 1);
            assert!(!rust_helper_ferrix_spin_is_locked(&lock));
            assert_eq!(atomic_dec_and_lock(&mut atomic, &mut lock), 1);
            assert_eq!(rust_helper_ferrix_atomic_read(&atomic), 0);
            assert!(rust_helper_ferrix_spin_is_locked(&lock));
            rust_helper_ferrix_spin_unlock(&mut lock);
            assert!(!rust_helper_ferrix_spin_is_locked(&lock));

            let mut raw: bindings::raw_spinlock_t = core::mem::zeroed();
            rust_helper_ferrix_raw_spin_lock_init(&mut raw);
            rust_helper_ferrix_atomic_set(&mut atomic, 2);
            assert_eq!(atomic_dec_and_raw_lock(&mut atomic, &mut raw), 0);
            assert_eq!(rust_helper_ferrix_atomic_read(&atomic), 1);
            assert!(!rust_helper_ferrix_raw_spin_is_locked(&raw));
            assert_eq!(atomic_dec_and_raw_lock(&mut atomic, &mut raw), 1);
            assert!(rust_helper_ferrix_raw_spin_is_locked(&raw));
            rust_helper_ferrix_raw_spin_unlock(&mut raw);
            assert!(!rust_helper_ferrix_raw_spin_is_locked(&raw));
        }
    }

    #[test]
    fn atomic_dec_and_lock_irqsave() {
        unsafe {
            let mut atomic: bindings::atomic_t = core::mem::zeroed();
            let mut lock: bindings::spinlock_t = core::mem::zeroed();
            let mut raw: bindings::raw_spinlock_t = core::mem::zeroed();
            rust_helper_ferrix_spin_lock_init(&mut lock);
            rust_helper_ferrix_raw_spin_lock_init(&mut raw);

            rust_helper_ferrix_atomic_set(&mut atomic, 2);
            let mut flags: c_ulong = 0;
            assert_eq!(
                _atomic_dec_and_lock_irqsave(&mut atomic, &mut lock, &mut flags),
                0
            );
            assert!(!rust_helper_ferrix_spin_is_locked(&lock));
            assert_eq!(
                _atomic_dec_and_lock_irqsave(&mut atomic, &mut lock, &mut flags),
                1
            );
            assert!(rust_helper_ferrix_spin_is_locked(&lock));
            rust_helper_ferrix_spin_unlock_irqrestore(&mut lock, flags);
            assert!(!rust_helper_ferrix_spin_is_locked(&lock));

            rust_helper_ferrix_atomic_set(&mut atomic, 2);
            let mut rflags: c_ulong = 0;
            assert_eq!(
                _atomic_dec_and_raw_lock_irqsave(&mut atomic, &mut raw, &mut rflags),
                0
            );
            assert!(!rust_helper_ferrix_raw_spin_is_locked(&raw));
            assert_eq!(
                _atomic_dec_and_raw_lock_irqsave(&mut atomic, &mut raw, &mut rflags),
                1
            );
            assert!(rust_helper_ferrix_raw_spin_is_locked(&raw));
            rust_helper_ferrix_raw_spin_unlock_irqrestore(&mut raw, rflags);
            assert!(!rust_helper_ferrix_raw_spin_is_locked(&raw));
        }
    }
}
