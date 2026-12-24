// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust min-heap implementation.
 * Used only when CONFIG_FERRIX_RUST_MIN_HEAP=y.
 */

#include <linux/export.h>
#include <linux/min_heap.h>

EXPORT_SYMBOL(__min_heap_init);
EXPORT_SYMBOL(__min_heap_peek);
EXPORT_SYMBOL(__min_heap_full);
EXPORT_SYMBOL(__min_heap_sift_down);
EXPORT_SYMBOL(__min_heap_sift_up);
EXPORT_SYMBOL(__min_heapify_all);
EXPORT_SYMBOL(__min_heap_pop);
EXPORT_SYMBOL(__min_heap_pop_push);
EXPORT_SYMBOL(__min_heap_push);
EXPORT_SYMBOL(__min_heap_del);
