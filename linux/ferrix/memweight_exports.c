// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust memweight implementation (ferrix_memweight.rs).
 * Used only when CONFIG_FERRIX_RUST_MEMWEIGHT=y.
 */

#include <linux/export.h>
#include <linux/types.h>

extern size_t memweight(const void *ptr, size_t bytes);

EXPORT_SYMBOL(memweight);
