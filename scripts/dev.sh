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
    *)
        printf '%s\n' 'Usage: scripts/dev.sh {run|build|test|package [TARGET...]|shots} [arguments]' >&2
        exit 2
        ;;
esac
