#!/usr/bin/env bash
set -euo pipefail

package_name="$1"
site=$(cargo xtask wasm site build --release)

archive=$(mktemp "${package_name}.zip.XXXXXX")
trap 'rm -f -- "$archive"' EXIT
(cd "$site" && zip -qr - .) > "$archive"
mv -- "$archive" "$package_name.zip"
