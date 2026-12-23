#!/usr/bin/env bash
# Builds the driver against melonDS 1.1, whose save states are version 13.0.
# Usage: build.sh DIRECTORY    (leaves DIRECTORY/build/melon-script)
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1"
cd "$1"

if [ ! -d melonDS ]; then
    git clone -q --depth 1 --branch 1.1 https://github.com/melonDS-emu/melonDS.git
    git -C melonDS apply "$here/trace.patch"
fi

cp "$here/Trace.h" melonDS/src/
cat > CMakeLists.txt <<END
cmake_minimum_required(VERSION 3.16)
project(melon-script C CXX)
set(BUILD_QT_SDL OFF)
set(ENABLE_OGLRENDERER OFF CACHE BOOL "")
set(ENABLE_GDBSTUB OFF CACHE BOOL "")
set(ENABLE_JIT OFF CACHE BOOL "")
set(ENABLE_LTO_RELEASE OFF CACHE BOOL "")
set(BUILD_QT_SDL OFF CACHE BOOL "")
add_subdirectory(melonDS)
add_executable(melon-script $here/main.cpp)
target_compile_features(melon-script PRIVATE cxx_std_17)
target_link_libraries(melon-script PRIVATE core pthread)
END

cmake -S . -B build -DCMAKE_BUILD_TYPE=Release > /dev/null
cmake --build build --target melon-script -j "$(nproc)"
