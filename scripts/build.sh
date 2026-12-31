#!/usr/bin/env bash
# Builds the program for others to use, with the game for browsers in it.
#
# Usage: scripts/build.sh linux|windows
#
# Linux needs uvx, and either target/alsa or apt-get to fill it.
# Windows needs the compiler x86_64-w64-mingw32-gcc.
set -euo pipefail

cd "$(dirname "$0")/.."

# Messages about mistakes name files, which should not tell where they were on this computer.
flags="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}/registry/src= --remap-path-prefix=$PWD= \
    --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=rustup ${EXTRA_RUSTFLAGS:-}"
options=(--release --locked --package perihelion --features browser)

# Debian's ALSA in a directory of its own. Next to it would be the C library of this system, which is too new.
fetch_alsa() {
    if [ -d target/alsa ]; then
        return
    fi

    local packages
    packages=$(mktemp -d)
    (cd "$packages" && apt-get download libasound2-dev libasound2t64)
    for package in "$packages"/*.deb; do
        dpkg-deb --extract "$package" "$packages/alsa"
    done
    mkdir -p target
    mv "$packages/alsa" target/alsa
    rm -r "$packages"
}

case "${1:-}" in
linux)
    fetch_alsa
    export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR="$PWD/target/alsa"
    export PKG_CONFIG_LIBDIR="$PWD/target/alsa/usr/lib/x86_64-linux-gnu/pkgconfig"

    # ALSA itself wants a newer C library than the program does. The player's own ALSA fits theirs.
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="$flags -C link-arg=-Wl,--allow-shlib-undefined"

    # Zig links for the C library of 2020, so that older systems can run the program.
    uvx --from cargo-zigbuild==0.25.1 --with ziglang==0.17.1 \
        cargo-zigbuild zigbuild "${options[@]}" --target x86_64-unknown-linux-gnu.2.31
    echo "target/x86_64-unknown-linux-gnu/release/perihelion"
    ;;
windows)
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="$flags"
    cargo build "${options[@]}" --target x86_64-pc-windows-gnu
    echo "target/x86_64-pc-windows-gnu/release/perihelion.exe"
    ;;
*)
    echo "usage: $0 linux|windows" >&2
    exit 2
    ;;
esac
