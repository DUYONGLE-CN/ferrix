// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust software hweight helpers.
 * Used only when CONFIG_FERRIX_RUST_HWEIGHT=y.
 */

#include <linux/bitops.h>
#include <linux/export.h>

EXPORT_SYMBOL(__sw_hweight32);
EXPORT_SYMBOL(__sw_hweight16);
EXPORT_SYMBOL(__sw_hweight8);
EXPORT_SYMBOL(__sw_hweight64);
