// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust string helpers (ferrix_string_helpers.rs).
 * Used only when CONFIG_FERRIX_RUST_STRING_HELPERS=y.
 */

#include <linux/export.h>
#include <linux/string.h>
#include <linux/string_helpers.h>

EXPORT_SYMBOL(string_get_size);
EXPORT_SYMBOL(parse_int_array);
EXPORT_SYMBOL(parse_int_array_user);
EXPORT_SYMBOL(string_unescape);
EXPORT_SYMBOL(string_escape_mem);
EXPORT_SYMBOL_GPL(kstrdup_quotable);
EXPORT_SYMBOL_GPL(kstrdup_quotable_cmdline);
EXPORT_SYMBOL_GPL(kstrdup_quotable_file);
EXPORT_SYMBOL_GPL(kstrdup_and_replace);
EXPORT_SYMBOL_GPL(kasprintf_strarray);
EXPORT_SYMBOL_GPL(kfree_strarray);
EXPORT_SYMBOL_GPL(devm_kasprintf_strarray);
EXPORT_SYMBOL(skip_spaces);
EXPORT_SYMBOL(strim);
EXPORT_SYMBOL(sysfs_streq);
EXPORT_SYMBOL(match_string);
EXPORT_SYMBOL(__sysfs_match_string);
EXPORT_SYMBOL(strreplace);
EXPORT_SYMBOL(memcpy_and_pad);
