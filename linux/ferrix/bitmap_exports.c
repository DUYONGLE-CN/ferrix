// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust bitmap helpers (ferrix_bitmap.rs).
 * Used only when CONFIG_FERRIX_RUST_BITMAP=y.
 */

#include <linux/export.h>
#include <linux/bitmap.h>

EXPORT_SYMBOL(__bitmap_equal);
EXPORT_SYMBOL(__bitmap_or_equal);
EXPORT_SYMBOL(__bitmap_complement);
EXPORT_SYMBOL(__bitmap_shift_right);
EXPORT_SYMBOL(__bitmap_shift_left);
EXPORT_SYMBOL(bitmap_cut);
EXPORT_SYMBOL(__bitmap_and);
EXPORT_SYMBOL(__bitmap_or);
EXPORT_SYMBOL(__bitmap_xor);
EXPORT_SYMBOL(__bitmap_andnot);
EXPORT_SYMBOL(__bitmap_replace);
EXPORT_SYMBOL(__bitmap_intersects);
EXPORT_SYMBOL(__bitmap_intersects_and);
EXPORT_SYMBOL(__bitmap_subset);
EXPORT_SYMBOL(__bitmap_weight);
EXPORT_SYMBOL(__bitmap_weight_and);
EXPORT_SYMBOL(__bitmap_weight_andnot);
EXPORT_SYMBOL(__bitmap_weighted_or);
EXPORT_SYMBOL(__bitmap_weighted_xor);
EXPORT_SYMBOL(__bitmap_set);
EXPORT_SYMBOL(__bitmap_clear);
EXPORT_SYMBOL(bitmap_find_next_zero_area_off);
EXPORT_SYMBOL(bitmap_remap);
EXPORT_SYMBOL(bitmap_bitremap);
EXPORT_SYMBOL(bitmap_alloc);
EXPORT_SYMBOL(bitmap_zalloc);
EXPORT_SYMBOL(bitmap_alloc_node);
EXPORT_SYMBOL(bitmap_zalloc_node);
EXPORT_SYMBOL(bitmap_free);
EXPORT_SYMBOL_GPL(devm_bitmap_alloc);
EXPORT_SYMBOL_GPL(devm_bitmap_zalloc);

#if BITS_PER_LONG == 64
EXPORT_SYMBOL(bitmap_from_arr32);
EXPORT_SYMBOL(bitmap_to_arr32);
#else
EXPORT_SYMBOL(bitmap_from_arr64);
EXPORT_SYMBOL(bitmap_to_arr64);
#endif
