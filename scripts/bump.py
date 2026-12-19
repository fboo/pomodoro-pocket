#!/usr/bin/env python3
"""Sets the version in `Cargo.toml` and `gizlet.toml` together.

    python3 scripts/bump.py 0.2.2

The screen prints `CARGO_PKG_VERSION` and the Store reads `gizlet.toml`, and
`build.rs` refuses to build when the two disagree, so both files move here in
one step. `cargo` then brings `Cargo.lock` along on the next build.
"""

import pathlib
import re
import sys

FILES = ("Cargo.toml", "gizlet.toml")
NUMBER = re.compile(r"\d+\.\d+\.\d+")


def main() -> int:
    if len(sys.argv) != 2 or not NUMBER.fullmatch(sys.argv[1]):
        print("usage: scripts/bump.py X.Y.Z", file=sys.stderr)
        return 2
    version = sys.argv[1]
    root = pathlib.Path(__file__).resolve().parent.parent
    for name in FILES:
        path = root / name
        text, count = re.subn(r'(?m)^version = "[^"]*"$', f'version = "{version}"', path.read_text(), count=1)
        if count != 1:
            print(f"{name}: no top-level version line to set", file=sys.stderr)
            return 1
        path.write_text(text)
        print(f"{name}: {version}")
    print("next: cargo build (updates Cargo.lock), then ./scripts/dev.sh test")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
