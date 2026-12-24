// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust rbtree implementation (ferrix_rbtree.rs).
 * Used only when CONFIG_FERRIX_RUST_RBTREE=y.
 */

#include <linux/export.h>
#include <linux/rbtree.h>
#include <linux/rbtree_augmented.h>

EXPORT_SYMBOL(__rb_erase_color);
EXPORT_SYMBOL(rb_insert_color);
EXPORT_SYMBOL(rb_erase);
EXPORT_SYMBOL_GPL(rb_erase_linked);
EXPORT_SYMBOL(__rb_insert_augmented);
EXPORT_SYMBOL(rb_next);
EXPORT_SYMBOL(rb_prev);
EXPORT_SYMBOL(rb_replace_node);
EXPORT_SYMBOL(rb_replace_node_rcu);
EXPORT_SYMBOL(rb_next_postorder);
EXPORT_SYMBOL(rb_first_postorder);
