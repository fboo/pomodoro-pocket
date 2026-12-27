#!/usr/bin/env bash
# Renders the five Store screenshots at 1024x768 on a desktop with a display,
# through rayui's scripted input (RAYUI_SCRIPT). No handheld is needed; the
# window size is the screenshot's size.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p store

run() {
    GIZLET_WINDOW=1024x768 GIZLET_LANG=zh-CN "$@"
}

shot() {
    local out=$1 frames=$2
    shift 2
    run env "$@" RAYUI_SCRIPT="wait:$frames,shot:$out,quit" \
        cargo run --locked --release --quiet
}

# A save the shots are drawn from, so the lengths and the skin do not depend on
# whatever this machine happens to be playing with. `seed <dir> <night> [counts…]`
seed() {
    local dir=$1 night=$2
    shift 2
    python3 - "$dir" "$night" "$@" <<'PY'
import datetime, pathlib, sys
dir, night, counts = sys.argv[1], sys.argv[2], sys.argv[3:] or ["0"]
today = datetime.date.today()
lines = ["v2", f"day {today.isoformat()}", "today 3", "sets 0", "set 0", "focus 25",
         "short 5", "long 15", "rounds 4", "chime 1", f"night {night}"]
for index, sets in enumerate(counts):
    day = today - datetime.timedelta(days=len(counts) - 1 - index)
    lines.append(f"hist {day.isoformat()} {int(sets) * 4} {sets}")
path = pathlib.Path(dir)
path.mkdir(parents=True, exist_ok=True)
(path / "pomodoro-pocket.save").write_text("\n".join(lines) + "\n")
PY
}

# A save with this week's days up to today filled in, Sunday first: the week
# page counts Sunday to Saturday, so its columns do not all reach back the same
# seven days. `seed_week <dir> <night> [counts…]` gives the sets of the last
# days, the newest of them landing on today.
seed_week() {
    local dir=$1 night=$2
    shift 2
    python3 - "$dir" "$night" "$@" <<'PY'
import datetime, pathlib, sys
dir, night, counts = sys.argv[1], sys.argv[2], sys.argv[3:] or ["0"]
today = datetime.date.today()
sunday = today - datetime.timedelta(days=(today.weekday() + 1) % 7)
counts = [int(c) for c in counts][-((today - sunday).days + 1):]
first = today - datetime.timedelta(days=len(counts) - 1)
lines = ["v2", f"day {today.isoformat()}", f"today {counts[-1] * 4}",
         f"sets {counts[-1]}", "set 0", "focus 25", "short 5", "long 15",
         "rounds 4", "chime 1", f"night {night}"]
for index, sets in enumerate(counts):
    day = first + datetime.timedelta(days=index)
    lines.append(f"hist {day.isoformat()} {sets * 4} {sets}")
path = pathlib.Path(dir)
path.mkdir(parents=True, exist_ok=True)
(path / "pomodoro-pocket.save").write_text("\n".join(lines) + "\n")
PY
}

# 1. The first page as the player meets it: the fruit's back, a moment before it
#    turns round. No demo, so the greeting plays, and the shot comes while the
#    back is still held, before the page's own furniture comes in.
seed /tmp/pomodoro-shots 0
shot store/s1.png 20 GIZLET_SAVE_DIR=/tmp/pomodoro-shots
# 2. Focus running, three sessions already done today.
shot store/s2.png 45 POMODORO_DEMO="focus,754,3,3,1," GIZLET_SAVE_DIR=/tmp/pomodoro-shots
# 3. A finished focus session after dark: the next phase waits, the tally and
#    the short notice moved. The wait keeps the notice on screen.
seed /tmp/pomodoro-shots-night 1
shot store/s3.png 120 POMODORO_DEMO="short,300,4,3,0,focus" GIZLET_SAVE_DIR=/tmp/pomodoro-shots-night
# 4. The lengths and the switches the player chose. The sheet is taller than the
#    screen, so the walk goes down to the pill: that brings the four switches,
#    the pill, the notes and the mark into one frame.
walk="wait:400"
# A step every eighty frames: the sheet's own guard drops a step that comes too
# soon after the one before it, and eight steps are what stand between the first
# row and the pill.
for _ in 1 2 3 4 5 6 7 8; do walk="$walk,down,wait:80"; done
run env POMODORO_SCREEN=lengths GIZLET_SAVE_DIR=/tmp/pomodoro-shots \
    RAYUI_SCRIPT="$walk,wait:400,shot:store/s4.png,quit" \
    cargo run --locked --release --quiet
# 5. This week, Sunday to today.
seed_week /tmp/pomodoro-shots 0 0 0 6 8 6 5 7 7
shot store/s5.png 400 POMODORO_SCREEN=week GIZLET_SAVE_DIR=/tmp/pomodoro-shots

ls -l store/s*.png
