// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export/helper shim for the Rust dec_and_lock implementation.
 * Used only when CONFIG_FERRIX_RUST_DEC_AND_LOCK=y.
 */

#include <linux/atomic.h>
#include <linux/export.h>
#include <linux/spinlock.h>

bool rust_helper_ferrix_atomic_add_unless(atomic_t *v, int a, int u);
bool rust_helper_ferrix_atomic_dec_and_test(atomic_t *v);
void rust_helper_ferrix_atomic_set(atomic_t *v, int i);
int rust_helper_ferrix_atomic_read(const atomic_t *v);

void rust_helper_ferrix_spin_lock(spinlock_t *lock);
void rust_helper_ferrix_spin_unlock(spinlock_t *lock);
unsigned long rust_helper_ferrix_spin_lock_irqsave(spinlock_t *lock);
void rust_helper_ferrix_spin_unlock_irqrestore(spinlock_t *lock, unsigned long flags);
void rust_helper_ferrix_spin_lock_init(spinlock_t *lock);
bool rust_helper_ferrix_spin_is_locked(const spinlock_t *lock);

void rust_helper_ferrix_raw_spin_lock(raw_spinlock_t *lock);
void rust_helper_ferrix_raw_spin_unlock(raw_spinlock_t *lock);
unsigned long rust_helper_ferrix_raw_spin_lock_irqsave(raw_spinlock_t *lock);
void rust_helper_ferrix_raw_spin_unlock_irqrestore(raw_spinlock_t *lock, unsigned long flags);
void rust_helper_ferrix_raw_spin_lock_init(raw_spinlock_t *lock);
bool rust_helper_ferrix_raw_spin_is_locked(const raw_spinlock_t *lock);

bool rust_helper_ferrix_atomic_add_unless(atomic_t *v, int a, int u)
{
	return atomic_add_unless(v, a, u);
}

bool rust_helper_ferrix_atomic_dec_and_test(atomic_t *v)
{
	return atomic_dec_and_test(v);
}

void rust_helper_ferrix_atomic_set(atomic_t *v, int i)
{
	atomic_set(v, i);
}

int rust_helper_ferrix_atomic_read(const atomic_t *v)
{
	return atomic_read(v);
}

void rust_helper_ferrix_spin_lock(spinlock_t *lock)
{
	spin_lock(lock);
}

void rust_helper_ferrix_spin_unlock(spinlock_t *lock)
{
	spin_unlock(lock);
}

unsigned long rust_helper_ferrix_spin_lock_irqsave(spinlock_t *lock)
{
	unsigned long flags;

	spin_lock_irqsave(lock, flags);
	return flags;
}

void rust_helper_ferrix_spin_unlock_irqrestore(spinlock_t *lock, unsigned long flags)
{
	spin_unlock_irqrestore(lock, flags);
}

void rust_helper_ferrix_spin_lock_init(spinlock_t *lock)
{
	spin_lock_init(lock);
}

bool rust_helper_ferrix_spin_is_locked(const spinlock_t *lock)
{
	return spin_is_locked((spinlock_t *)lock);
}

void rust_helper_ferrix_raw_spin_lock(raw_spinlock_t *lock)
{
	raw_spin_lock(lock);
}

void rust_helper_ferrix_raw_spin_unlock(raw_spinlock_t *lock)
{
	raw_spin_unlock(lock);
}

unsigned long rust_helper_ferrix_raw_spin_lock_irqsave(raw_spinlock_t *lock)
{
	unsigned long flags;

	raw_spin_lock_irqsave(lock, flags);
	return flags;
}

void rust_helper_ferrix_raw_spin_unlock_irqrestore(raw_spinlock_t *lock, unsigned long flags)
{
	raw_spin_unlock_irqrestore(lock, flags);
}

void rust_helper_ferrix_raw_spin_lock_init(raw_spinlock_t *lock)
{
	raw_spin_lock_init(lock);
}

bool rust_helper_ferrix_raw_spin_is_locked(const raw_spinlock_t *lock)
{
	return raw_spin_is_locked((raw_spinlock_t *)lock);
}

EXPORT_SYMBOL(atomic_dec_and_lock);
EXPORT_SYMBOL(_atomic_dec_and_lock_irqsave);
EXPORT_SYMBOL(atomic_dec_and_raw_lock);
EXPORT_SYMBOL(_atomic_dec_and_raw_lock_irqsave);
