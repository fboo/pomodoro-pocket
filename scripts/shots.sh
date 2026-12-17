#!/usr/bin/env bash
# Renders the four Store screenshots at 1024x768 on a desktop with a display,
# through rayui's scripted input (RAYUI_SCRIPT). No handheld is needed; the
# window size is the screenshot's size.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p store

shot() {
    local demo=$1 out=$2
    POMODORO_DEMO="$demo" GIZLET_WINDOW=1024x768 GIZLET_LANG=zh-CN \
        RAYUI_SCRIPT="wait:${3:-45},shot:$out,quit" \
        cargo run --locked --release --quiet
}

# 1. A fresh set, paused at the start of the first focus session.
shot "focus,1500,0,0,0," store/s1.png
# 2. Focus running, three sessions already done today.
shot "focus,754,3,3,1," store/s2.png
# 3. A finished focus session: the next phase waits, the tally moved. The wait
#    lets the "just finished" toast fade before the shot.
shot "short,300,4,3,0,focus" store/s3.png 400
# 4. The long break after a full set.
shot "long,614,4,0,1," store/s4.png

ls -l store/s*.png
