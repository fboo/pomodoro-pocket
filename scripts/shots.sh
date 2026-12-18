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

# A week of history the stats screen can draw, ending today.
seed_week() {
    python3 - "$1" <<'PY'
import datetime, pathlib, sys
today = datetime.date.today()
counts = [0, 2, 1, 4, 3, 5, 3]
lines = ["v2", f"day {today.isoformat()}", "today 3", "focus 25", "short 5",
         "long 15", "rounds 4", "chime 1"]
for index, count in enumerate(counts):
    day = today - datetime.timedelta(days=len(counts) - 1 - index)
    lines.append(f"hist {day.isoformat()} {count}")
path = pathlib.Path(sys.argv[1])
path.mkdir(parents=True, exist_ok=True)
(path / "pomodoro-pocket.save").write_text("\n".join(lines) + "\n")
PY
}

# 1. A fresh set, paused at the start of the first focus session.
shot store/s1.png 45 POMODORO_DEMO="focus,1500,0,0,0,"
# 2. Focus running, three sessions already done today.
shot store/s2.png 45 POMODORO_DEMO="focus,754,3,3,1,"
# 3. A finished focus session: the next phase waits, the tally and the short
#    notice moved. The wait keeps the notice on screen.
shot store/s3.png 120 POMODORO_DEMO="short,300,4,3,0,focus"
# 4. The lengths the player chose.
shot store/s4.png 400 POMODORO_SCREEN=lengths GIZLET_SAVE_DIR=/tmp/pomodoro-shots
# 5. The last seven days.
seed_week /tmp/pomodoro-shots-week
shot store/s5.png 400 POMODORO_SCREEN=week GIZLET_SAVE_DIR=/tmp/pomodoro-shots-week

ls -l store/s*.png
