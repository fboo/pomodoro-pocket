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
| `./scripts/dev.sh package [TARGET...]` | Writes the `.gzl` packages declared in `gizlet.toml` to `dist/`; no target builds the Gizlet OS package. |
| `./scripts/dev.sh shots` | Re-renders `store/s1..s5.png` at 1024×768 on a host with a display. |

## Gizlet rules

- `口袋番茄总需求文档 .txt` in the repository root is the running record of every
  requirement from v0.1.0 on. Bring it up to date in the same commit **before**
  any push to `main` or any `v<version>` tag, and keep it out of the packages:
  `scripts/package.sh` copies only the binary and the licences.

- `gizlet.toml` describes the app for the Store and devices, as the [format specification](https://github.com/gizlet/gizlet/blob/main/docs/gizlet-toml.md) defines. Keep `id`, the package targets, and the save layout compatible with released versions.
- Every push to `main` publishes the development release `<version>-dev.<run number>` through CI, to the Store's dev channel. The tag `v<version>` on a commit in `main` publishes the stable release; after it, open a pull request that raises `version`. Keep `version` plain, without a `-` or `+` suffix, and change it only after a stable release or for an agreed release.
- Design for the R36S's D-pad, A, and B on every screen, with keyboard equivalents on desktop. Lay out from the screen's actual size, never a fixed resolution: the same package runs on the R36S (640×480), the R36MAX2 (1024×768) and desktop windows of any size, so check at least 640×480, 1024×768 and a resized desktop window. Confirm and back follow the Launcher's A/B setting in `GIZLET_SWAP_AB`.
- Read the keyboard and controllers through rayui, which uses gizlet/device-input and applies the player's mapping everywhere. Do not add a key table of the app's own.
- Keep `src/timer.rs` and `src/settings.rs` free of window and file code, and take every sound from `src/chime.rs` rather than a shipped audio file — the end-of-phase chime and the key click alike.
- The settings sheet is the design's own layout: the bars stay put and the column between them is a `.scroll()` that keeps each focused row in sight. An end that has to come round to the other end does it through a phantom row (`round_row`) whose mark the tick turns into a focus, not by special-casing the keys. The reset pill and the footnotes under it are one focus stop. A number's two arrows stand at fixed places from the column's right edge, never beside the value's own width, and the paint writes where they landed (`self.arrows`) so a click can tell the left one from the row's rest.
- The `awake` power lease lives in `src/power.rs`: held through gizlet-power's `/run/gizlet/power.sock` while the countdown runs, let go when it stops. It must stay silent where the socket is missing, since the desktop window is the same code.
- Keep personal state under `GIZLET_SAVE_DIR` — the tally, the chosen lengths and the history live in `pomodoro-pocket.save` there; keep the `v2` format readable and the first format loading. Choose localized text from `GIZLET_LANG`; every string goes through `src/i18n.rs`.
- The handheld is the only target: `gizlet.toml` declares the Gizlet OS `lite` package alone, so the Store has no macOS download and no Play online, and the macOS and browser targets are gone from the tree — no `web/`, no Emscripten build, no `cfg(target_os = "emscripten")` paths. Do not bring one back without the player asking for it. The desktop window `./scripts/dev.sh run` opens is the same `src/` built for the developer's machine (it leaves out the `gizlet-os` feature, so keep handheld-only code behind it); it is for trying the app, not a package.
- `store/about.zh-CN.md` is the player's own text: they write it and its version log by hand. Every stable release carries their current copy, and no agent writes or edits its release notes (or anything else in it) for them. `store/s1..s5.png` come from `./scripts/dev.sh shots`.
- Ship only code and assets the project may redistribute. Record each third-party asset in `ASSETS.md` and keep the license notices of copied code.
- Keep `README.md` and this file current when commands, controls, structure, or rules change.

Started with [gizlet/skill](https://github.com/gizlet/skill) at f41f812c2a595bb29c8a15e58f8b48de0805a611. Use its migration guide to adopt newer conventions.
