// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export/helper shim for the Rust radix-tree implementation.
 * Used only when CONFIG_FERRIX_RUST_RADIX_TREE=y.
 */

#include <linux/cpuhotplug.h>
#include <linux/export.h>
#include <linux/idr.h>
#include <linux/kmemleak.h>
#include <linux/local_lock.h>
#include <linux/percpu.h>
#include <linux/preempt.h>
#include <linux/radix-tree.h>
#include <linux/rcupdate.h>
#include <linux/slab.h>
#include <linux/xarray.h>

struct kmem_cache *radix_tree_node_cachep;

DEFINE_PER_CPU(struct radix_tree_preload, radix_tree_preloads) = {
	.lock = INIT_LOCAL_LOCK(lock),
};
EXPORT_PER_CPU_SYMBOL_GPL(radix_tree_preloads);

extern void radix_tree_node_rcu_free(struct rcu_head *head);

void *rust_helper_ferrix_radix_rcu_deref(void **p);
void rust_helper_ferrix_radix_rcu_assign(void **p, void *v);
void rust_helper_ferrix_radix_node_call_rcu(struct xa_node *node);
struct xa_node *rust_helper_ferrix_radix_node_from_rcu(struct rcu_head *head);
void rust_helper_ferrix_radix_rcu_reset(struct xa_node *node);
void rust_helper_ferrix_radix_ctor_reset(struct xa_node *node);
int rust_helper_ferrix_radix_list_empty(struct xa_node *node);
void *rust_helper_ferrix_radix_slab_alloc(gfp_t gfp);
void rust_helper_ferrix_radix_slab_free(void *obj);
void rust_helper_ferrix_radix_kmemleak_trace(void *ptr);
void rust_helper_ferrix_radix_local_lock(void);
void rust_helper_ferrix_radix_local_unlock(void);
struct radix_tree_preload *rust_helper_ferrix_radix_this_cpu(void);
struct radix_tree_preload *rust_helper_ferrix_radix_cpu_ptr(unsigned int cpu);
int rust_helper_ferrix_radix_gfp_allow_blocking(gfp_t gfp);
int rust_helper_ferrix_radix_in_interrupt(void);
gfp_t rust_helper_ferrix_radix_root_gfp_mask(const struct xarray *root);
void rust_helper_ferrix_radix_cache_init(void (*ctor)(void *));
int rust_helper_ferrix_radix_cpuhp_register(int (*dead)(unsigned int));
void rust_helper_ferrix_radix_warn_on(int condition);
void rust_helper_ferrix_radix_warn_on_once(int condition);
void rust_helper_ferrix_radix_init_root(struct xarray *root, gfp_t flags);

void *rust_helper_ferrix_radix_rcu_deref(void **p)
{
	return rcu_dereference_raw(*p);
}

void rust_helper_ferrix_radix_rcu_assign(void **p, void *v)
{
	rcu_assign_pointer(*p, v);
}

void rust_helper_ferrix_radix_node_call_rcu(struct xa_node *node)
{
	call_rcu(&node->rcu_head, radix_tree_node_rcu_free);
}

struct xa_node *rust_helper_ferrix_radix_node_from_rcu(struct rcu_head *head)
{
	return container_of(head, struct xa_node, rcu_head);
}

void rust_helper_ferrix_radix_rcu_reset(struct xa_node *node)
{
	memset(node->slots, 0, sizeof(node->slots));
	memset(node->tags, 0, sizeof(node->tags));
	INIT_LIST_HEAD(&node->private_list);
}

void rust_helper_ferrix_radix_ctor_reset(struct xa_node *node)
{
	memset(node, 0, sizeof(*node));
	INIT_LIST_HEAD(&node->private_list);
}

int rust_helper_ferrix_radix_list_empty(struct xa_node *node)
{
	return list_empty(&node->private_list);
}

void *rust_helper_ferrix_radix_slab_alloc(gfp_t gfp)
{
	return kmem_cache_alloc(radix_tree_node_cachep, gfp);
}

void rust_helper_ferrix_radix_slab_free(void *obj)
{
	kmem_cache_free(radix_tree_node_cachep, obj);
}

void rust_helper_ferrix_radix_kmemleak_trace(void *ptr)
{
	kmemleak_update_trace(ptr);
}

void rust_helper_ferrix_radix_local_lock(void)
{
	local_lock(&radix_tree_preloads.lock);
}

void rust_helper_ferrix_radix_local_unlock(void)
{
	local_unlock(&radix_tree_preloads.lock);
}

struct radix_tree_preload *rust_helper_ferrix_radix_this_cpu(void)
{
	return this_cpu_ptr(&radix_tree_preloads);
}

struct radix_tree_preload *rust_helper_ferrix_radix_cpu_ptr(unsigned int cpu)
{
	return per_cpu_ptr(&radix_tree_preloads, cpu);
}

int rust_helper_ferrix_radix_gfp_allow_blocking(gfp_t gfp)
{
	return gfpflags_allow_blocking(gfp);
}

int rust_helper_ferrix_radix_in_interrupt(void)
{
	return in_interrupt();
}

gfp_t rust_helper_ferrix_radix_root_gfp_mask(const struct xarray *root)
{
	return root->xa_flags & (__GFP_BITS_MASK & ~GFP_ZONEMASK);
}

void rust_helper_ferrix_radix_cache_init(void (*ctor)(void *))
{
	radix_tree_node_cachep = kmem_cache_create("radix_tree_node",
			sizeof(struct xa_node), 0,
			SLAB_PANIC | SLAB_RECLAIM_ACCOUNT, ctor);
}

int rust_helper_ferrix_radix_cpuhp_register(int (*dead)(unsigned int))
{
	return cpuhp_setup_state_nocalls(CPUHP_RADIX_DEAD, "lib/radix:dead",
					 NULL, dead);
}

void rust_helper_ferrix_radix_warn_on(int condition)
{
	WARN_ON(condition);
}

void rust_helper_ferrix_radix_warn_on_once(int condition)
{
	WARN_ON_ONCE(condition);
}

void rust_helper_ferrix_radix_init_root(struct xarray *root, gfp_t flags)
{
	xa_init_flags(root, flags);
}

EXPORT_SYMBOL(radix_tree_preload);
EXPORT_SYMBOL(radix_tree_maybe_preload);
EXPORT_SYMBOL(radix_tree_insert);
EXPORT_SYMBOL(radix_tree_lookup_slot);
EXPORT_SYMBOL(radix_tree_lookup);
EXPORT_SYMBOL(radix_tree_replace_slot);
EXPORT_SYMBOL(radix_tree_tag_set);
EXPORT_SYMBOL(radix_tree_tag_clear);
EXPORT_SYMBOL(radix_tree_tag_get);
EXPORT_SYMBOL(radix_tree_iter_resume);
EXPORT_SYMBOL(radix_tree_next_chunk);
EXPORT_SYMBOL(radix_tree_gang_lookup);
EXPORT_SYMBOL(radix_tree_gang_lookup_tag);
EXPORT_SYMBOL(radix_tree_gang_lookup_tag_slot);
EXPORT_SYMBOL(radix_tree_iter_delete);
EXPORT_SYMBOL(radix_tree_delete_item);
EXPORT_SYMBOL(radix_tree_delete);
EXPORT_SYMBOL(radix_tree_tagged);
EXPORT_SYMBOL(idr_preload);
EXPORT_SYMBOL(idr_destroy);
