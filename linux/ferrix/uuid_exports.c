// SPDX-License-Identifier: GPL-2.0-only
/*
 * Export shim for the Rust UUID/GUID implementation.
 * Used only when CONFIG_FERRIX_RUST_UUID=y.
 */

#include <linux/export.h>
#include <linux/uuid.h>

EXPORT_SYMBOL(guid_null);
EXPORT_SYMBOL(uuid_null);
EXPORT_SYMBOL(generate_random_uuid);
EXPORT_SYMBOL(generate_random_guid);
EXPORT_SYMBOL_GPL(guid_gen);
EXPORT_SYMBOL_GPL(uuid_gen);
EXPORT_SYMBOL(uuid_is_valid);
EXPORT_SYMBOL(guid_parse);
EXPORT_SYMBOL(uuid_parse);
