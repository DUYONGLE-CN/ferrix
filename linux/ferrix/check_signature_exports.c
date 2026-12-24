// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust check_signature() implementation.
 * Used only when CONFIG_FERRIX_RUST_CHECK_SIGNATURE=y.
 */

#include <linux/export.h>
#include <linux/io.h>

unsigned char rust_helper_ferrix_check_signature_readb(const void *addr);

unsigned char rust_helper_ferrix_check_signature_readb(const void *addr)
{
	return readb((const volatile void __iomem *)addr);
}

EXPORT_SYMBOL(check_signature);
