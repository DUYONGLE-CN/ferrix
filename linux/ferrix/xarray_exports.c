// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export/helper shim for the Rust XArray stage-1 implementation.
 * Used only when CONFIG_FERRIX_RUST_XARRAY=y.
 */

#include <linux/export.h>
#include <linux/rcupdate.h>
#include <linux/slab.h>
#include <linux/xarray.h>

extern struct kmem_cache *radix_tree_node_cachep;
extern void radix_tree_node_rcu_free(struct rcu_head *head);

void rust_helper_ferrix_xarray_lock(struct xarray *xa);
void rust_helper_ferrix_xarray_unlock(struct xarray *xa);
void rust_helper_ferrix_xarray_lock_type(struct xarray *xa, unsigned int lock_type);
void rust_helper_ferrix_xarray_unlock_type(struct xarray *xa, unsigned int lock_type);
void rust_helper_ferrix_xarray_rcu_read_lock(void);
void rust_helper_ferrix_xarray_rcu_read_unlock(void);
void rust_helper_ferrix_xarray_init_flags(struct xarray *xa, gfp_t flags);
void *rust_helper_ferrix_xarray_node_alloc(struct list_lru *lru, gfp_t gfp);
void rust_helper_ferrix_xarray_node_rcu_free(struct xa_node *node);
void rust_helper_ferrix_xarray_node_call_rcu(struct xa_node *node);
void rust_helper_ferrix_xarray_lock_irqsave(struct xarray *xa, unsigned long *flags);
void rust_helper_ferrix_xarray_unlock_irqrestore(struct xarray *xa, unsigned long flags);
void rust_helper_ferrix_xarray_warn_on(int condition);
void rust_helper_ferrix_xarray_warn_on_once(int condition);

void rust_helper_ferrix_xarray_lock(struct xarray *xa)
{
	xa_lock(xa);
}

void rust_helper_ferrix_xarray_unlock(struct xarray *xa)
{
	xa_unlock(xa);
}

void rust_helper_ferrix_xarray_lock_type(struct xarray *xa, unsigned int lock_type)
{
	if (lock_type == XA_LOCK_IRQ)
		xa_lock_irq(xa);
	else if (lock_type == XA_LOCK_BH)
		xa_lock_bh(xa);
	else
		xa_lock(xa);
}

void rust_helper_ferrix_xarray_unlock_type(struct xarray *xa, unsigned int lock_type)
{
	if (lock_type == XA_LOCK_IRQ)
		xa_unlock_irq(xa);
	else if (lock_type == XA_LOCK_BH)
		xa_unlock_bh(xa);
	else
		xa_unlock(xa);
}

void *rust_helper_ferrix_xarray_node_alloc(struct list_lru *lru, gfp_t gfp)
{
	return kmem_cache_alloc_lru(radix_tree_node_cachep, lru, gfp);
}

void rust_helper_ferrix_xarray_node_rcu_free(struct xa_node *node)
{
	radix_tree_node_rcu_free(&node->rcu_head);
}

void rust_helper_ferrix_xarray_node_call_rcu(struct xa_node *node)
{
	node->array = (struct xarray *)1UL;
	call_rcu(&node->rcu_head, radix_tree_node_rcu_free);
}

void rust_helper_ferrix_xarray_lock_irqsave(struct xarray *xa, unsigned long *flags)
{
	xa_lock_irqsave(xa, *flags);
}

void rust_helper_ferrix_xarray_unlock_irqrestore(struct xarray *xa, unsigned long flags)
{
	xa_unlock_irqrestore(xa, flags);
}

void rust_helper_ferrix_xarray_warn_on(int condition)
{
	WARN_ON(condition);
}

void rust_helper_ferrix_xarray_warn_on_once(int condition)
{
	WARN_ON_ONCE(condition);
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
EXPORT_SYMBOL(__xa_store);
EXPORT_SYMBOL(xa_store);
EXPORT_SYMBOL(__xa_cmpxchg);
EXPORT_SYMBOL(__xa_insert);
EXPORT_SYMBOL(__xa_alloc);
EXPORT_SYMBOL(__xa_alloc_cyclic);
EXPORT_SYMBOL(xa_find_after);
EXPORT_SYMBOL(xa_extract);
EXPORT_SYMBOL_GPL(xas_load);
EXPORT_SYMBOL_GPL(xas_get_mark);
EXPORT_SYMBOL_GPL(xas_set_mark);
EXPORT_SYMBOL_GPL(xas_clear_mark);
EXPORT_SYMBOL_GPL(xas_init_marks);
EXPORT_SYMBOL_GPL(xas_pause);
EXPORT_SYMBOL_GPL(__xas_prev);
EXPORT_SYMBOL_GPL(__xas_next);
EXPORT_SYMBOL(xa_get_mark);
EXPORT_SYMBOL_GPL(xas_find);
EXPORT_SYMBOL_GPL(xas_find_marked);
EXPORT_SYMBOL_GPL(xas_find_conflict);
EXPORT_SYMBOL_GPL(xas_destroy);
EXPORT_SYMBOL_GPL(xas_nomem);
EXPORT_SYMBOL_GPL(xas_create_range);
EXPORT_SYMBOL_GPL(xas_store);
EXPORT_SYMBOL_GPL(xas_split_alloc);
EXPORT_SYMBOL_GPL(xas_split);
EXPORT_SYMBOL_GPL(xas_try_split_min_order);
EXPORT_SYMBOL_GPL(xas_try_split);
EXPORT_SYMBOL(xa_store_range);
EXPORT_SYMBOL(xa_destroy);
