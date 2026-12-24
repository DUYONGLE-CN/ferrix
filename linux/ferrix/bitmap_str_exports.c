// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust bitmap string helpers (ferrix_bitmap_str.rs).
 * Used only when CONFIG_FERRIX_RUST_BITMAP_STR=y.
 */

#include <linux/export.h>
#include <linux/bitmap.h>

EXPORT_SYMBOL(bitmap_parse_user);
EXPORT_SYMBOL(bitmap_print_bitmask_to_buf);
EXPORT_SYMBOL(bitmap_print_list_to_buf);
EXPORT_SYMBOL(bitmap_parselist);
EXPORT_SYMBOL(bitmap_parselist_user);
EXPORT_SYMBOL(bitmap_parse);
