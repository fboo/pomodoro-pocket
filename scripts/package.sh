#!/bin/sh
# scripts/package.sh [OUT] [TARGET]: builds the app for TARGET (Gizlet OS's
# aarch64 by default, or a desktop target) and assembles the app folder
# (dist/<target> by default) and its .gzl.
#
# The Gizlet OS build needs zig, the Rust target aarch64-unknown-linux-gnu and
# Gizlet runtime 1's libraylib.so: set GIZLET_RAYLIB_LIB to the folder holding
# it. gizlet/os builds it with `bazel build --config=r36s //runtime:raylib`.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$root/dist/app}
target=${2:-aarch64-unknown-linux-gnu}
python=${PYTHON:-python3}
cd "$root"
version=$("$python" -c 'import tomllib; print(tomllib.load(open("gizlet.toml", "rb"))["version"])')
export GIZLET_APP_VERSION="$version"

if [ "$target" = wasm32-unknown-emscripten ]; then
    # The browser package is the built page, not an executable.
    ./scripts/web.sh "$root/dist/web"
    rm -rf "$out"
    mkdir -p "$out/licenses"
    cp -R "$root/dist/web/." "$out/"
    cp LICENSE "$out/licenses/pomodoro-pocket-MIT.txt"
    cp fonts/SpaceGrotesk-OFL.txt "$out/licenses/SpaceGrotesk-OFL.txt"
    "$python" scripts/pack.py "$out" "$target"
    exit 0
fi

if [ "$target" = aarch64-unknown-linux-gnu ]; then
    : "${GIZLET_RAYLIB_LIB:?set GIZLET_RAYLIB_LIB to the folder holding runtime 1 libraylib.so from gizlet/os bazel build --config=r36s //runtime:raylib}"
    [ -f "$GIZLET_RAYLIB_LIB/libraylib.so" ] || { echo "no libraylib.so in $GIZLET_RAYLIB_LIB" >&2; exit 1; }
    command -v zig >/dev/null || { echo "zig is missing: install it, or build the device package in CI" >&2; exit 1; }

    # bindgen reads raylib.h for the device: give it zig's glibc headers.
    zig_lib=$(zig env | sed -n -e 's/.*\.lib_dir = "\(.*\)".*/\1/p' -e 's/.*"lib_dir": *"\([^"]*\)".*/\1/p')
    inc=$zig_lib/libc/include
    [ -d "$inc/generic-glibc" ] || { echo "zig's glibc headers are missing under $inc" >&2; exit 1; }
    export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc"
    export CC_aarch64_unknown_linux_gnu="$root/scripts/zig-cc"
    export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem $inc/aarch64-linux-gnu -isystem $inc/generic-glibc -isystem $inc/any-linux-any"

    cargo build --release --locked --target "$target" --features gizlet-os
else
    cargo build --release --locked --target "$target"
fi

rm -rf "$out"
mkdir -p "$out/bin" "$out/licenses"
binary=pomodoro-pocket
[ "$target" != x86_64-pc-windows-msvc ] || binary=pomodoro-pocket.exe
cp "target/$target/release/$binary" "$out/bin/$binary"
cp LICENSE "$out/licenses/pomodoro-pocket-MIT.txt"
# The countdown is set in Space Grotesk, embedded in the program.
cp fonts/SpaceGrotesk-OFL.txt "$out/licenses/SpaceGrotesk-OFL.txt"
"$python" scripts/pack.py "$out" "$target"
