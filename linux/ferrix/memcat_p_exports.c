// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust __memcat_p() implementation.
 * Used only when CONFIG_FERRIX_RUST_MEMCAT_P=y.
 */

#include <linux/export.h>
#include <linux/string.h>

EXPORT_SYMBOL_GPL(__memcat_p);
