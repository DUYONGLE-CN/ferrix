// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust BCD implementation (ferrix_bcd.rs).
 * Used only when CONFIG_FERRIX_RUST_BCD=y.
 */

#include <linux/export.h>

extern unsigned _bcd2bin(unsigned char val);
extern unsigned char _bin2bcd(unsigned val);

EXPORT_SYMBOL(_bcd2bin);
EXPORT_SYMBOL(_bin2bcd);
