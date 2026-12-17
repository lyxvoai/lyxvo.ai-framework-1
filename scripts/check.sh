#!/usr/bin/env bash
# Lyxvo.ai: Rust fullstack framework
# Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
# https://lyxvo.ai
# SPDX-License-Identifier: MIT OR Apache-2.0
#
# Project rules enforced in CI:
#   1. Every Rust source file and manifest carries the Lyxvo.ai header
#      with the PT LYXVO DIGITAL TEKNOLOGI copyright.
#   2. Every crate is named lyxvo-ai or lyxvo-ai-*.
#   3. No third-party crates: Lyxvo.ai depends on the Rust standard
#      library only.

set -euo pipefail
cd "$(dirname "$0")/.."

fail=0

while IFS= read -r file; do
    head=$(head -n 5 "$file")
    if ! grep -q "Lyxvo.ai" <<<"$head" \
        || ! grep -q "Copyright (c) [0-9]\{4\} PT LYXVO DIGITAL TEKNOLOGI" <<<"$head" \
        || ! grep -q "SPDX-License-Identifier: MIT OR Apache-2.0" <<<"$head"; then
        echo "[Lyxvo.ai] missing header: $file"
        fail=1
    fi
done < <(git ls-files --cached --others --exclude-standard '*.rs' '*Cargo.toml' '*.sh')

while IFS= read -r line; do
    [ -z "$line" ] && continue
    name=${line%% *}
    case "$name" in
        lyxvo-ai | lyxvo-ai-*) ;;
        *)
            echo "[Lyxvo.ai] crate not allowed (std only, lyxvo-ai naming): $line"
            fail=1
            ;;
    esac
done < <(cargo tree --workspace --edges normal,build,dev --prefix none --format '{p}' | sort -u)

if [ "$fail" -ne 0 ]; then
    exit 1
fi
echo "[Lyxvo.ai] project rules OK"
