// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export/helper shim for the Rust XArray stage-1 implementation.
 * Used only when CONFIG_FERRIX_RUST_XARRAY=y.
 */

#include <linux/export.h>
#include <linux/rcupdate.h>
#include <linux/xarray.h>

void rust_helper_ferrix_xarray_lock(struct xarray *xa);
void rust_helper_ferrix_xarray_unlock(struct xarray *xa);
void rust_helper_ferrix_xarray_rcu_read_lock(void);
void rust_helper_ferrix_xarray_rcu_read_unlock(void);
void rust_helper_ferrix_xarray_init_flags(struct xarray *xa, gfp_t flags);

void rust_helper_ferrix_xarray_lock(struct xarray *xa)
{
	xa_lock(xa);
}

void rust_helper_ferrix_xarray_unlock(struct xarray *xa)
{
	xa_unlock(xa);
}

void rust_helper_ferrix_xarray_rcu_read_lock(void)
{
	rcu_read_lock();
}

void rust_helper_ferrix_xarray_rcu_read_unlock(void)
{
	rcu_read_unlock();
}

void rust_helper_ferrix_xarray_init_flags(struct xarray *xa, gfp_t flags)
{
	xa_init_flags(xa, flags);
}

EXPORT_SYMBOL(xa_load);
EXPORT_SYMBOL(__xa_erase);
EXPORT_SYMBOL(xa_erase);
EXPORT_SYMBOL(__xa_set_mark);
EXPORT_SYMBOL(__xa_clear_mark);
EXPORT_SYMBOL(xa_set_mark);
EXPORT_SYMBOL(xa_clear_mark);
EXPORT_SYMBOL(xa_find);
EXPORT_SYMBOL_GPL(xas_get_order);
EXPORT_SYMBOL(xa_get_order);
EXPORT_SYMBOL_GPL(xa_delete_node);
