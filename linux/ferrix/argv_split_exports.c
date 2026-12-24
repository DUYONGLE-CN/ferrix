// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust argv_split implementation.
 * Used only when CONFIG_FERRIX_RUST_ARGV_SPLIT=y.
 */

#include <linux/export.h>
#include <linux/string.h>

EXPORT_SYMBOL(argv_free);
EXPORT_SYMBOL(argv_split);
