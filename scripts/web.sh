#!/usr/bin/env bash
# scripts/web.sh [OUT]: builds the timer for the browser with emscripten into
# OUT (dist/web by default): index.html, pomodoro-pocket.js, pomodoro-pocket.wasm
# and the page's own files.
#
# Needs emscripten (emcc on PATH, 7.0.1 as CI uses) and the Rust target
# wasm32-unknown-emscripten. The page runs single-threaded, so any static host
# can serve it.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$root/dist/web}
target=wasm32-unknown-emscripten

command -v emcc >/dev/null || { echo "emcc is not on PATH; install emscripten 7.0.1" >&2; exit 1; }
# raylib-sys builds raylib with these; Rust links with emcc, which reads them too.
# bindgen reads raylib.h for wasm: give it emscripten's headers, not the host's.
sysroot=$(em-config CACHE)/sysroot
export BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten="--sysroot=$sysroot -isystem $sysroot/include"
export EMCC_CFLAGS="-O3 -sUSE_GLFW=3 -sGL_ENABLE_GET_PROC_ADDRESS=1 -sALLOW_MEMORY_GROWTH=1 -sSTACK_SIZE=1048576"

cd "$root"
# The controls come from gizlet-input on the page, through gizlet-device-input's emscripten library;
# the save goes back to the page through web/saves.js.
input=$(cargo metadata --locked --format-version=1 --filter-platform "$target" | "${PYTHON:-python3}" -c \
  'import json, sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "gizlet-device-input"))')
cargo rustc --release --locked --target "$target" --bin pomodoro-pocket -- \
  -C link-arg=--js-library -C "link-arg=$(dirname "$input")/web/src/emscripten.js" \
  -C link-arg=--js-library -C "link-arg=$root/web/saves.js"

mkdir -p "$out"
# emcc writes the module as pomodoro_pocket.wasm, the name its own loader asks for.
cp "target/$target/release/pomodoro-pocket.js" "target/$target/release/pomodoro_pocket.wasm" "$out/"
cp web/player.js web/handheld.js web/handheld.css "$out/"
# The page loads gizlet-input from /sdk/input/ on the host serving it (gizlet.io
# and its player), or from GIZLET_INPUT_URL on a site without /sdk/.
sed "s|\"/sdk/input/1.js\"|\"${GIZLET_INPUT_URL:-/sdk/input/1.js}\"|" web/index.html > "$out/index.html"
echo "Built $out"
