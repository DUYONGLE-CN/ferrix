// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust bsearch implementation.
 * Used only when CONFIG_FERRIX_RUST_BSEARCH=y.
 */

#include <linux/bsearch.h>
#include <linux/export.h>

EXPORT_SYMBOL(bsearch);
