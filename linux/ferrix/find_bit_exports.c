// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust bit-search implementation (ferrix_find_bit.rs).
 * Used only when CONFIG_FERRIX_RUST_FIND_BIT=y.
 */

#include <linux/export.h>
#include <linux/bitmap.h>

EXPORT_SYMBOL(_find_first_bit);
EXPORT_SYMBOL(_find_first_and_bit);
EXPORT_SYMBOL(_find_first_andnot_bit);
EXPORT_SYMBOL(_find_first_and_and_bit);
EXPORT_SYMBOL(_find_first_zero_bit);
EXPORT_SYMBOL(_find_next_bit);
EXPORT_SYMBOL(__find_nth_bit);
EXPORT_SYMBOL(__find_nth_and_bit);
EXPORT_SYMBOL(__find_nth_and_andnot_bit);
EXPORT_SYMBOL(_find_next_and_bit);
EXPORT_SYMBOL(_find_next_andnot_bit);
EXPORT_SYMBOL(_find_next_or_bit);
EXPORT_SYMBOL(_find_next_zero_bit);
EXPORT_SYMBOL(_find_last_bit);
EXPORT_SYMBOL(find_next_clump8);
EXPORT_SYMBOL(find_random_bit);

#ifdef __BIG_ENDIAN
EXPORT_SYMBOL(_find_first_zero_bit_le);
EXPORT_SYMBOL(_find_next_zero_bit_le);
EXPORT_SYMBOL(_find_next_bit_le);
#endif
