#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-2.0-only
# Build the static FERRIX v0.1 userspace ABI smoke binaries.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="${1:-$ROOT/build/v0.1/abi-test}"
CC_X86_64="${CC_X86_64:-gcc}"
CC_AARCH64="${CC_AARCH64:-aarch64-linux-gnu-gcc}"

mkdir -p "$OUT"

"$CC_X86_64" -static -Os -Wall -Wextra -Werror \
    -o "$OUT/ferrix-abi-smoke-x86_64" "$ROOT/tests/ferrix-abi-smoke.c"

"$CC_AARCH64" -static -Os -Wall -Wextra -Werror \
    -o "$OUT/ferrix-abi-smoke-aarch64" "$ROOT/tests/ferrix-abi-smoke.c"

ls -l "$OUT/ferrix-abi-smoke-x86_64" "$OUT/ferrix-abi-smoke-aarch64"
