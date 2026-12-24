// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust list_sort implementation (ferrix_list_sort.rs).
 * Used only when CONFIG_FERRIX_RUST_LIST_SORT=y.
 */

#include <linux/export.h>
#include <linux/list_sort.h>

EXPORT_SYMBOL(list_sort);
