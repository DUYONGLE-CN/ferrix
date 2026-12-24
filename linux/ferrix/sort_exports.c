// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust sort implementation (ferrix_sort.rs).
 * Used only when CONFIG_FERRIX_RUST_SORT=y.
 */

#include <linux/export.h>
#include <linux/sort.h>

EXPORT_SYMBOL(sort_r);
EXPORT_SYMBOL(sort_r_nonatomic);
EXPORT_SYMBOL(sort);
EXPORT_SYMBOL(sort_nonatomic);
