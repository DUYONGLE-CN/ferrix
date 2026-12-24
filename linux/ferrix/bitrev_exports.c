// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust bitrev table (ferrix_bitrev.rs).
 * Used only when CONFIG_FERRIX_RUST_BITREV=y.
 */

#include <linux/export.h>
#include <linux/bitrev.h>

EXPORT_SYMBOL_GPL(byte_rev_table);
