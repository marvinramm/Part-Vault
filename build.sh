#!/bin/sh
# Builds the component, runs the unit tests and the package's cases on a real SolidCraft, and makes
# dist/part-vault-<version>.zip. Needs wasm-tools and solidcraft-cli (or SOLIDCRAFT_CLI).
set -eu
cd "$(dirname "$0")"
CLI="${SOLIDCRAFT_CLI:-solidcraft-cli}"
TARGET="${CARGO_TARGET_DIR:-target}"
VERSION=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' part-vault/plugin.json)
# The zip carries the licences of what is compiled in: stop when one is missing there.
cargo tree --target wasm32-unknown-unknown -e normal,no-proc-macro --prefix none -f '{p}' | sort -u | while read -r name version _; do
  [ "$name" = part-vault ] || grep -qx "$name ${version#v}" THIRD-PARTY-LICENSES.txt || { echo "THIRD-PARTY-LICENSES.txt lacks $name ${version#v}"; exit 1; }
done
cargo test --quiet
# No local paths in the component.
export RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$PWD=."
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new "$TARGET/wasm32-unknown-unknown/release/part_vault.wasm" -o part-vault/part-vault.wasm
"$CLI" plugin check part-vault
"$CLI" plugin test part-vault --require-cases
mkdir -p dist
ZIP="dist/part-vault-$VERSION.zip"
rm -f "$ZIP"
(cd part-vault && zip -q -X "../$ZIP" plugin.json part-vault.wasm)
zip -q -X "$ZIP" LICENSE.md COMMERCIAL.md THIRD-PARTY-LICENSES.txt
"$CLI" plugin check "$ZIP"
echo "$ZIP"
