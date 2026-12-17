# Pocket Tomato · 口袋番茄

A pomodoro timer for the Gizlet OS handheld, made for one person sitting down to
work: 25 minutes of focus, a 5-minute break, and a 15-minute long break after
every fourth session. One full-screen countdown, one button that starts and
pauses it, and today's finished sessions kept on the device.

Built for the **R36S** (640×480, D-pad, A, B) and laid out from the actual screen
size, so the same package fills the R36MAX2's 1024×768 and a resized desktop
window. The interface is [rayui](https://github.com/gizlet/rayui), Gizlet OS's
own component set, so colors, type and controls match the Launcher.

## What it does

- Focus 25:00 → short break 05:00, and after the fourth focus session a long
  break of 15:00, then a new set.
- **A** starts and pauses. When a phase ends the timer stops, says so on screen
  and waits: the next phase starts when you press **A**.
- **Skip** moves to the next phase without counting the one you left; **Reset**
  puts the current phase back to full and pauses.
- Today's finished focus sessions show under the countdown, as a tally and as
  four dots for the current set. They are saved in the profile's save folder and
  reset at the first start of a new local day.
- **B** asks before leaving, and pauses the countdown.

Not in this version: custom phase lengths, an alarm sound, history beyond today,
and a browser build (this one is packaged for the handheld only; see
[Distribution](#distribution)).

## Controls

| Button | Does |
| --- | --- |
| D-pad | Move between Start/Pause, Skip and Reset |
| A | Press the focused button (start, pause, skip, reset) |
| B | Ask to leave the timer |

On a desktop window the same actions are the arrow keys, Enter or Space, and
Escape or Backspace; a controller works too. rayui maps them through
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
| `./scripts/dev.sh test` | Runs the unit tests for the countdown and the saved tally; needs no window. |
| `./scripts/dev.sh package` | Builds the packages declared in `gizlet.toml` into `dist/`. The device target needs zig and `GIZLET_RAYLIB_LIB`; CI does it on `ubuntu-24.04-arm`. |
| `./scripts/dev.sh shots` | Re-renders the four `store/s*.png` screenshots at 1024×768 through rayui's scripted input, on a host with a display. |

`POMODORO_DEMO="focus,754,3,2,1,focus"` opens the app on a given moment — phase,
seconds left, today's tally, set position, running, the phase that just ended —
which is how the screenshots and the scripted checks reach a state without
waiting 25 minutes.

## Key files

| Path | Holds |
| --- | --- |
| `src/timer.rs` | The countdown and the 25/5/15 cycle, with its unit tests. No window, no files. |
| `src/store.rs` | Today's tally in `GIZLET_SAVE_DIR/pomodoro-pocket.save`, and the local date it belongs to. |
| `src/i18n.rs` | Every string, in English and Simplified Chinese, chosen by `GIZLET_LANG`. |
| `src/main.rs` | The screen: one countdown, the tally, three buttons, the confirm dialog. |
| `gizlet.toml` | The Store listing and the package list. |
| `scripts/dev.sh` | Run, build, test, package, screenshots. |
| `scripts/package.sh`, `scripts/pack.py`, `scripts/zig-cc` | The device build and the `.gzl` assembly, adapted from [gizlet/overeaten](https://github.com/gizlet/overeaten) (MIT). |

## Distribution

The Gizlet OS package (`aarch64-unknown-linux-gnu`, `tier = "lite"`) is what the
Store installs. Every push to `main` publishes the development release
`0.1.0-dev.<run>`; the tag `v0.1.0` on `main` publishes the stable release.

No browser package yet: this version ships the handheld build only, so the
Store's **Play online** stays off. The countdown is pure Rust with no device
dependency, so a `wasm32-unknown-emscripten` package can be added later without
touching the game logic.

## License

MIT — see [LICENSE](LICENSE). Third-party code and assets are listed in
[ASSETS.md](ASSETS.md).
