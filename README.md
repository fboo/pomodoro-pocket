# Pocket Tomato · 口袋番茄

A pomodoro timer for the Gizlet OS handheld, made for one person sitting down to
work: 25 minutes of focus, a 5-minute break, and a 15-minute long break after
every fourth session — with lengths you can change, a chime when a phase ends,
and the last seven days on the device.

Built for the **R36S** (640×480, D-pad, A, B) and laid out from the actual screen
size, so the same package fills the R36MAX2's 1024×768 and a resized desktop
window. The interface is [rayui](https://github.com/gizlet/rayui), Gizlet OS's
own component set, so colors, type and controls match the Launcher.

## What it does

- Focus 25:00 → short break 05:00, and after the fourth focus session a long
  break of 15:00, then a new set.
- **A** starts and pauses. When a phase ends the timer stops, says so on screen,
  plays a short three-note chime and waits: the next phase starts when you press
  **A**.
- **Skip** moves to the next phase without counting the one you left; **Reset**
  puts the current phase back to full and pauses.
- Today's finished focus sessions show under the countdown, as a tally and as
  dots for the current set.
- **Day and night skins**: the face wears either the daytime tomato on cream or
  the night one on black. **X**, or the switch under the capsules, swaps them; the
  choice is saved with the rest.
- **设置 (Settings)** sets the focus length (5–60 min, steps of 5), the short
  break (1–20 min), the long break (5–45 min), how many focus sessions a set
  holds (2–8) and whether the chime plays. A change applies at once while the
  timer is idle, otherwise from the next phase. **恢复默认** returns to 25 / 5 /
  15 and 4 sessions.
- **统计 (Stats)** draws the last seven days as bars, today in the bright
  tomato, with this week's total and the best day.
- The tally, the lengths and a month of history are saved in the profile's save
  folder, and the tally starts again at zero on a new local day.
- **B** asks before leaving, and pauses the countdown.

It runs in **Gizlet for macOS** too, on Apple silicon and on Intel (through
Rosetta), and in a browser through the Store's **Play online**, from the same
source and the same save format. The browser page has no folder of its own, so
the save lives in the page's own storage; the page opens the audio at the start
and lets the first touch start it, and it starts in the reader's language.

## Controls

| Button | Does |
| --- | --- |
| D-pad up / down | Move between the rows, the capsules, the day/night switch and the two page links |
| D-pad left / right | Change the value of a focused setting |
| A | Press the focused button (start, pause, skip, reset, open a screen, swap the skin) |
| X | Swap the day and night skins, wherever the focus is |
| Y | Open the settings |
| B | Back to the timer, or ask to leave it |

On the settings page X resets the four lengths to the classic pomodoro and Y
finishes, back to the timer; both work wherever the focus is on that page.

On a desktop window the same actions are the arrow keys, Enter or Space,
Escape or Backspace, and the X and Y keys; a controller works too. rayui maps them through
[gizlet/device-input](https://github.com/gizlet/device-input), so the player's
own mapping and the Launcher's A/B swap apply.

## Setting up a development host

Needs Rust 1.88 or newer (`rustup` is enough), CMake, and — for the handheld
package only — `zig` plus Gizlet runtime 1's `libraylib.so`.

| Host | Setup |
| --- | --- |
| macOS | `curl https://sh.rustup.rs -sSf \| sh`, plus CMake from cmake.org or Homebrew (`brew install cmake`). The desktop build compiles raylib with `raylib-sys`. |
| Linux | The same, plus the X11 and GL development packages raylib needs: `libgl1-mesa-dev libx11-dev libxcursor-dev libxi-dev libxinerama-dev libxrandr-dev`. |
| Device package | `rustup target add aarch64-unknown-linux-gnu`, `zig`, and `GIZLET_RAYLIB_LIB` pointing at the folder with runtime 1's `libraylib.so` (`bazel build --config=r36s //runtime:raylib` in [gizlet/os](https://github.com/gizlet/os)). |

## Commands

Run these from the repository root.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Runs the desktop prototype in a window (`GIZLET_WINDOW=1024x768` for another size, `GIZLET_LANG=zh-CN` for Chinese). |
| `./scripts/dev.sh build` | Builds the desktop binary. |
| `./scripts/dev.sh test` | Runs the unit tests for the countdown, the lengths, the chime, the save file and the date math; needs no window. |
| `./scripts/dev.sh package` | Builds the packages declared in `gizlet.toml` into `dist/`. The device target needs zig and `GIZLET_RAYLIB_LIB`; CI does it on `ubuntu-24.04-arm`. |
| `./scripts/dev.sh web` | Builds the browser package into `dist/web` with Emscripten (`emsdk` on `PATH`). |
| `./scripts/dev.sh test-web` | Plays a round in a headless browser twice — on the page of its own and inside a sandboxed player frame — after `web`. Needs `npm ci --prefix web` once. |
| `./scripts/dev.sh shots` | Re-renders the five `store/s*.png` screenshots at 1024×768 through rayui's scripted input, on a host with a display. |
| `python3 scripts/bump.py 0.3.0` | Sets the version in `Cargo.toml` and `gizlet.toml` together. The screen reads it at build time and the Store reads `gizlet.toml`, so `build.rs` refuses to build when the two disagree. |

`POMODORO_DEMO="focus,754,3,2,1,focus"` opens the app on a given moment — phase,
seconds left, today's tally, set position, running, the phase that just ended —
and `POMODORO_SCREEN=lengths|week` opens straight on the settings or stats page.
That is how the screenshots and the scripted checks reach a state without waiting
25 minutes.

## Key files

| Path | Holds |
| --- | --- |
| `src/timer.rs` | The countdown and the focus/break cycle, driven by the chosen lengths, with its unit tests. No window, no files. |
| `src/settings.rs` | The lengths, the set size and the chime switch, their ranges and steps, with unit tests. |
| `src/store.rs` | The tally, the lengths and a month of history in `GIZLET_SAVE_DIR/pomodoro-pocket.save` (format `v2`, still reading the first format), plus the local date and weekday math. |
| `src/chime.rs` | The end-of-phase chime, synthesized into a raylib sound at the first play so no audio file ships with the app. |
| `src/i18n.rs` | Every string, in English and Simplified Chinese, chosen by `GIZLET_LANG` (in a browser, by the page's own language). |
| `src/main.rs` | The screens: the countdown, the settings page, the seven-day chart, the confirm dialog. |
| `gizlet.toml` | The Store listing and the package list. |
| `scripts/dev.sh` | Run, build, test, package, screenshots. |
| `scripts/package.sh`, `scripts/pack.py`, `scripts/zig-cc` | The device build and the `.gzl` assembly, adapted from [gizlet/overeaten](https://github.com/gizlet/overeaten) (MIT). |
| `scripts/web.sh` | The `wasm32-unknown-emscripten` build: raylib for the browser, gizlet/device-input's web glue, and the page's own files into `dist/web`. |
| `web/` | The page: the handheld case, the key labels, the save and language bridge to `gizlet-input`, and the two browser playtests. |

## Distribution

The Store installs the Gizlet OS package (`aarch64-unknown-linux-gnu`,
`tier = "lite"`) on the handheld and the two macOS packages
(`aarch64-apple-darwin` and `x86_64-apple-darwin`, `tier = "full"`) in Gizlet
for macOS, which asks for `full` first and falls back to Intel under Rosetta.
`./scripts/dev.sh package aarch64-apple-darwin x86_64-apple-darwin` builds both
on a Mac; CI does it on `macos-26`. The `wasm32-unknown-emscripten` package is
what the Store's **Play online** opens in the gizlet.io player; CI builds and
plays it on `ubuntu-24.04` with Emscripten 7.0.1 and a headless Chromium. Every
push to `main` publishes the development release `0.3.0-dev.<run>`; the tag
`v0.3.0` on `main` publishes the stable release.

## License

MIT — see [LICENSE](LICENSE). Third-party code and assets are listed in
[ASSETS.md](ASSETS.md).
