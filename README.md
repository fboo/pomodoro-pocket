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
  the night one on black. The switch under the capsules swaps them; the choice is
  saved with the rest.
- **D-pad left** adds a minute to the length of the phase on screen and
  **right** a second, both only while the clock is idle; hold either to keep
  going in steps, and the fruit leans ten degrees and the controller rumbles for
  half a second
  under each press. **X** zeroes the digits to 00:00. Any other phase length
  follows the settings.
- **设置 (Settings)** lays its rows out the way the design does: four numbers
  (focus 5–60 min in steps of 5, short break 1–20, long break 5–45, sessions per
  set 2–8) and the four switches — a chime when a phase ends, a buzz from the
  controller at the same moment, a click on any new press, and turning the dial
  over on breaks — all on to start with. Left and right change the number the
  focus stands on, or a click on the small arrow beside it; a click anywhere else
  on a number's row steps it up. The top bar and the hint bar stay put
  and the column between them scrolls when it outgrows the screen, the focus
  bringing each row into sight. **恢复默认** puts the numbers back to 25 / 5 / 15
  and 4 and turns all four switches on; a change applies at once while the timer
  is idle, otherwise from the next phase.
- **统计 (Stats)** draws the last seven days as bars, today in the bright
  tomato, with this week's total and the best day.
- **The handheld is held awake while a phase counts**: the app asks gizlet-power
  for the `awake` lease, so the screen neither dims nor sleeps on its own, and
  lets go when the timer pauses or a phase ends. The power key still sleeps the
  handheld, and a battery at 3 % ends the lease as the system's guard says.
- The tally, the lengths and a month of history are saved in the profile's save
  folder, and the tally starts again at zero on a new local day.
- **B** asks before leaving, and pauses the countdown.

The app is the handheld's alone: the Store ships the Gizlet OS package, and
there is no desktop download and no **Play online**. The desktop window the
commands below open is the same app built for the developer's machine, nothing
is published for it.

## Controls

| Button | Does |
| --- | --- |
| D-pad up / down | Move between the rows, the capsules, the day/night switch and the two page links |
| D-pad left / right | Change the value of a focused setting; on the timer, add a minute (left) or a second (right) to the length |
| Left stick left / right | Turn the fruit the way it is pushed: half a turn on a tap, on and on while it stays out, stopping square when it comes back |
| A | Press the focused button (start, pause, skip, reset, open a screen, swap the skin) |
| X | Zero the digits; on the settings page, restore the defaults |
| START | Open the settings, and finish with them |
| SELECT | Open the stats |
| Y | Nothing |
| B | Back to the timer, or ask to leave it |

On the settings page X resets the four lengths to the classic pomodoro (and both
switches to on) and START finishes, back to the timer; both work wherever the
focus is on that page. While a phase is counting, the arrow keys leave the digits
alone.

On a desktop window the same actions are the arrow keys, Enter or Space,
Escape or Backspace, and the X, O (SELECT) and P (START) keys; a controller works
too. rayui maps them through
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
| `./scripts/dev.sh shots` | Re-renders the five `store/s*.png` screenshots at 1024×768 through rayui's scripted input, on a host with a display. |
| `python3 scripts/hub-glass.py` | Bakes `assets/hub_glass_day.png` and `assets/hub_glass_night.png`, the blurred page the hub stands on; run it after the timer's page or its fruit changes. |
| `python3 scripts/bump.py 0.3.0` | Sets the version in `Cargo.toml` and `gizlet.toml` together. The screen reads it at build time and the Store reads `gizlet.toml`, so `build.rs` refuses to build when the two disagree. |

`POMODORO_DEMO="focus,754,3,2,1,focus"` opens the app on a given moment — phase,
seconds left, today's tally, set position, running, the phase that just ended —
and `POMODORO_SCREEN=lengths|week` opens straight on the settings or stats page.
That is how the screenshots and the scripted checks reach a state without waiting
25 minutes. `GIZLET_POWER_SOCKET` points the power lease at another socket, so a
development check can watch it on a desktop.

## Key files

| Path | Holds |
| --- | --- |
| `src/timer.rs` | The countdown and the focus/break cycle, driven by the chosen lengths, with its unit tests. No window, no files. |
| `src/settings.rs` | The lengths, the set size and the chime switch, their ranges and steps, with unit tests. |
| `src/store.rs` | The tally, the lengths and a month of history in `GIZLET_SAVE_DIR/pomodoro-pocket.save` (format `v2`, still reading the first format), plus the local date and weekday math. |
| `src/chime.rs` | The end-of-phase chime, synthesized into a raylib sound at the first play so no audio file ships with the app. |
| `src/i18n.rs` | Every string, in English and Simplified Chinese, chosen by `GIZLET_LANG`. |
| `src/power.rs` | The `awake` lease on gizlet-power's socket, held while the countdown runs and let go when it stops. Off the handheld the socket is not there and the lease stays quiet. |
| `src/main.rs` | The screens: the countdown, the settings page, the seven-day chart, the confirm dialog. |
| `gizlet.toml` | The Store listing and the package list. |
| `scripts/dev.sh` | Run, build, test, package, screenshots. |
| `scripts/package.sh`, `scripts/pack.py`, `scripts/zig-cc` | The device build and the `.gzl` assembly, adapted from [gizlet/overeaten](https://github.com/gizlet/overeaten) (MIT). |

## Distribution

The Store installs one package: the Gizlet OS build
(`aarch64-unknown-linux-gnu`, `tier = "lite"`) on the handheld. CI builds it and
publishes it on `ubuntu-24.04`.

The macOS packages and the browser page were dropped for good: `gizlet.toml`
declares the handheld target alone, the packaging scripts know no other, and the
browser build, its page and its playtests are gone from the tree. The desktop
window the dev commands open builds from the same `src/` for the developer to
try the app on a machine; it is not a package and is not published.

Every push to `main` publishes the development release `0.3.0-dev.<run>`; the tag
`v0.3.0` on `main` publishes the stable release.

## License

MIT — see [LICENSE](LICENSE). Third-party code and assets are listed in
[ASSETS.md](ASSETS.md).
