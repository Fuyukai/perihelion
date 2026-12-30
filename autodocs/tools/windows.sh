#!/usr/bin/env bash
# Builds the game for 64-bit Windows, with a compiler from Nix.
#
# Usage: autodocs/tools/windows.sh [ARGUMENTS FOR CARGO]
set -euo pipefail

cd "$(dirname "$0")/../.."
packages=nixpkgs#pkgsCross.mingw-msvcrt-x86_64
threads=$(nix build --no-link --print-out-paths "$packages.windows.pthreads")

# Messages about mistakes name files, which should not tell where they were on this computer.
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-L native=$threads/lib \
    --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src= --remap-path-prefix=$PWD= \
    --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=rustup"
nix shell "$packages.stdenv.cc" "$packages.stdenv.cc.bintools" --command \
    cargo build --release --target x86_64-pc-windows-gnu --package perihelion "$@"

echo "target/x86_64-pc-windows-gnu/release/perihelion.exe"
