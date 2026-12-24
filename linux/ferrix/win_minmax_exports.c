// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust windowed min/max tracker.
 * Used only when CONFIG_FERRIX_RUST_WIN_MINMAX=y.
 */

#include <linux/export.h>
#include <linux/win_minmax.h>

EXPORT_SYMBOL(minmax_running_max);
EXPORT_SYMBOL(minmax_running_min);
