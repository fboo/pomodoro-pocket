#!/usr/bin/env bash
# The repository's one entry point: what to run, regardless of stack details.
set -euo pipefail
cd "$(dirname "$0")/.."

command=${1:-run}
if (($#)); then shift; fi

case "$command" in
    run) exec cargo run --locked -- "$@" ;;
    build) exec cargo build --locked -- "$@" ;;
    test) exec cargo test --locked "$@" ;;
    package)
        if (($# == 0)); then set -- aarch64-unknown-linux-gnu; fi
        for target in "$@"; do
            ./scripts/package.sh "dist/$target" "$target"
        done
        ;;
    shots)
        # Store screenshots at 1024x768, driven by rayui's scripted input.
        exec bash scripts/shots.sh "$@"
        ;;
    web) exec bash scripts/web.sh ;;
    test-web)
        # gizlet-input as Cargo.lock pins it: the page loads it from /sdk/input/.
        if [[ -z ${GIZLET_INPUT_SDK:-} ]]; then
            manifest=$(cargo metadata --locked --format-version=1 --filter-platform wasm32-unknown-emscripten | "${PYTHON:-python3}" -c \
                'import json, sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "gizlet-device-input"))')
            export GIZLET_INPUT_SDK="$(dirname "$manifest")/web/src"
        fi
        node web/playtest.mjs "$@"
        exec node web/playtest-hosted.mjs ;;
    *)
        printf '%s\n' 'Usage: scripts/dev.sh {run|build|test|package [TARGET...]|shots|web|test-web} [arguments]' >&2
        exit 2
        ;;
esac
