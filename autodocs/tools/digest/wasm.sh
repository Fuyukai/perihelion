#!/usr/bin/env bash
# Tells whether the game behaves the same in WebAssembly as it does natively.
#
# Usage: wasm.sh ROM SAVE
# Needs Node.js, and the Rust target wasm32-wasip1.
set -euo pipefail

rom=$(realpath "$1") save=$(realpath "$2")
cd "$(dirname "$0")"
cp ../../../Cargo.lock .

export CARGO_TARGET_DIR=$PWD/target/new
cargo build --quiet --release --bin digest
cargo build --quiet --release --bin digest --target wasm32-wasip1

place=$(mktemp -d)
trap 'rm -r "$place"' EXIT
target/new/release/digest "$rom" "$save" > "$place/native"
node --no-warnings wasm.mjs "$rom" "$save" > "$place/wasm"

# Times differ from run to run, and are only printed.
cat "$place/wasm"
diff <(cut -d , -f 1 "$place/native") <(cut -d , -f 1 "$place/wasm") && echo "No differences."
