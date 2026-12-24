// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export/helper shim for the Rust IDR/IDA implementation (ferrix_idr.rs).
 * Used only when CONFIG_FERRIX_RUST_IDR=y.
 */

#include <linux/export.h>
#include <linux/idr.h>
#include <linux/xarray.h>

unsigned long rust_helper_ferrix_xa_lock_irqsave(struct xarray *xa);
void rust_helper_ferrix_xa_unlock_irqrestore(struct xarray *xa, unsigned long flags);
void rust_helper_ferrix_xa_init_flags(struct xarray *xa, gfp_t flags);

unsigned long rust_helper_ferrix_xa_lock_irqsave(struct xarray *xa)
{
	unsigned long flags;

	xa_lock_irqsave(xa, flags);
	return flags;
}

void rust_helper_ferrix_xa_unlock_irqrestore(struct xarray *xa, unsigned long flags)
{
	xa_unlock_irqrestore(xa, flags);
}

void rust_helper_ferrix_xa_init_flags(struct xarray *xa, gfp_t flags)
{
	xa_init_flags(xa, flags);
}

EXPORT_SYMBOL_GPL(idr_alloc_u32);
EXPORT_SYMBOL_GPL(idr_alloc);
EXPORT_SYMBOL(idr_alloc_cyclic);
EXPORT_SYMBOL_GPL(idr_remove);
EXPORT_SYMBOL_GPL(idr_find);
EXPORT_SYMBOL(idr_for_each);
EXPORT_SYMBOL(idr_get_next_ul);
EXPORT_SYMBOL(idr_get_next);
EXPORT_SYMBOL(idr_replace);
EXPORT_SYMBOL(ida_alloc_range);
EXPORT_SYMBOL(ida_find_first_range);
EXPORT_SYMBOL(ida_free);
EXPORT_SYMBOL(ida_destroy);
