# Pocket Tomato

A pomodoro timer for Gizlet OS handhelds: 25 minutes of focus, a 5-minute
break, a 15-minute long break every fourth session, lengths the player can
change, a chime at the end of a phase, and a month of history saved on the
device. Setup, controls, and key files are in [README.md](README.md).

## Commands

Run these from the repository root. `./scripts/dev.sh test` must pass before
each commit. Also run `./scripts/dev.sh package` after changing the build,
packaging, assets, or `gizlet.toml`.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the desktop prototype with keyboard and controller input. |
| `./scripts/dev.sh build` | Builds the desktop binary with `Cargo.lock`. |
| `./scripts/dev.sh test` | Runs the unit tests for the countdown, the lengths, the chime, the save file, the day rollover and the saved tally. |
| `./scripts/dev.sh package [TARGET...]` | Writes the `.gzl` packages declared in `gizlet.toml` to `dist/`; no target builds the Gizlet OS package, `aarch64-apple-darwin x86_64-apple-darwin` build the macOS ones on a Mac. |
| `./scripts/dev.sh shots` | Re-renders `store/s1..s5.png` at 1024×768 on a host with a display. |
| `./scripts/dev.sh web` | Builds the browser package into `dist/web`; needs `emsdk` on `PATH`. |
| `./scripts/dev.sh test-web` | Plays a round in a headless browser twice, on the page of its own and in a sandboxed player frame; needs `npm ci --prefix web` once. |

## Gizlet rules

- `口袋番茄总需求文档 .txt` in the repository root is the running record of every
  requirement from v0.1.0 on. Bring it up to date in the same commit **before**
  any push to `main` or any `v<version>` tag, and keep it out of the packages:
  `scripts/package.sh` copies only the binary and the licences.

- `gizlet.toml` describes the app for the Store and devices, as the [format specification](https://github.com/gizlet/gizlet/blob/main/docs/gizlet-toml.md) defines. Keep `id`, the package targets, and the save layout compatible with released versions.
- Every push to `main` publishes the development release `<version>-dev.<run number>` through CI, to the Store's dev channel. The tag `v<version>` on a commit in `main` publishes the stable release; after it, open a pull request that raises `version`. Keep `version` plain, without a `-` or `+` suffix, and change it only after a stable release or for an agreed release.
- Design for the R36S's D-pad, A, and B on every screen, with keyboard equivalents on desktop. Lay out from the screen's actual size, never a fixed resolution: the same package runs on the R36S (640×480), the R36MAX2 (1024×768) and desktop windows of any size, so check at least 640×480, 1024×768 and a resized desktop window. Confirm and back follow the Launcher's A/B setting in `GIZLET_SWAP_AB`.
- Read the keyboard and controllers through rayui, which uses gizlet/device-input and applies the player's mapping everywhere. Do not add a key table of the app's own.
- Keep `src/timer.rs` and `src/settings.rs` free of window and file code, and take every end-of-phase sound from `src/chime.rs` rather than a shipped audio file.
- Keep personal state under `GIZLET_SAVE_DIR` — the tally, the chosen lengths and the history live in `pomodoro-pocket.save` there; keep the `v2` format readable and the first format loading. Choose localized text from `GIZLET_LANG`; every string goes through `src/i18n.rs`.
- Only the handheld package is published: `gizlet.toml` declares the Gizlet OS `lite` target alone, so the Store has no macOS download and no Play online. The macOS and `wasm32-unknown-emscripten` builds still work locally (`./scripts/dev.sh package aarch64-apple-darwin x86_64-apple-darwin`, `./scripts/dev.sh web`), and their code stays — desktop builds leave out the `gizlet-os` feature, so keep handheld-only code behind it; in the browser keep `src/timer.rs` free of platform code, take every save through `web/saves.js` and the page's `gizlet-input` storage, and prefer `cfg(target_os = "emscripten")` over weakening the desktop path. Shipping either again means adding its `[[packages]]` entry and its CI job back.
- Ship only code and assets the project may redistribute. Record each third-party asset in `ASSETS.md` and keep the license notices of copied code.
- Keep `README.md` and this file current when commands, controls, structure, or rules change.

Started with [gizlet/skill](https://github.com/gizlet/skill) at f41f812c2a595bb29c8a15e58f8b48de0805a611. Use its migration guide to adopt newer conventions.
