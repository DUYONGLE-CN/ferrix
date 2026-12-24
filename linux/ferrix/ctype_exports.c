// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust ctype table (ferrix_ctype.rs).
 * Used only when CONFIG_FERRIX_RUST_CTYPE=y.
 */

#include <linux/export.h>
#include <linux/ctype.h>

EXPORT_SYMBOL(_ctype);
