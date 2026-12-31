#!/usr/bin/env bash
# Builds the game for 64-bit Windows, with a compiler from Nix.
#
# Usage: autodocs/tools/windows.sh
set -euo pipefail

cd "$(dirname "$0")/../.."
packages=nixpkgs#pkgsCross.mingw-msvcrt-x86_64
threads=$(nix build --no-link --print-out-paths "$packages.windows.pthreads")

export EXTRA_RUSTFLAGS="-L native=$threads/lib"
nix shell "$packages.stdenv.cc" "$packages.stdenv.cc.bintools" --command scripts/build.sh windows
