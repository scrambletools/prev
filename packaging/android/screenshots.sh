#!/bin/bash
# Takes Google Play's pictures of prev on a running emulator, at 1080 x 1920:
#
#   packaging/android/screenshots.sh APK RESULTS
set -euo pipefail

apk=$1
results=$2
documents="$(cd "$(dirname "$0")/../app-store/documents" && pwd)"
app=run.prev
width=1080
height=1920
density=420
mkdir -p "$results"

px() { echo $(($1 * density / 160)); }
tap() { adb shell input tap "$1" "$2"; sleep 4; }
bar() { tap $((width - $(px "$1"))) $((top + $(px 28))); }
shot() { adb exec-out screencap -p >"$results/$1.png"; }
demo() { adb shell am broadcast -a com.android.systemui.demo -e command "$@" >/dev/null; }
give() {
    local id
    adb shell am force-stop "$app"
    id=$(adb shell "content query --uri content://media/external/file --projection _id:_display_name" |
        sed -n "s/.*_id=\([0-9]*\), _display_name=$1\r*$/\1/p" | tail -1)
    adb shell am start -W -a android.intent.action.VIEW -t "$2" --grant-read-uri-permission \
        --grant-write-uri-permission --grant-persistable-uri-permission \
        -d "content://media/external/file/$id" -n "$app/run.prev.MainActivity" >/dev/null
    sleep 10
    top=$(adb shell dumpsys window | sed -n 's/.*statusBars.*frame=\[0,0\]\[[0-9]*,\([0-9]*\)\].*/\1/p' | sort -n | tail -1)
}

adb shell wm size "${width}x$height"
adb shell wm density "$density"
adb shell settings put global sysui_demo_allowed 1
sleep 5
demo enter
demo clock -e hhmm 1000
demo battery -e level 100 -e plugged false
demo network -e wifi show -e level 4 -e fully true
demo network -e mobile hide
demo notifications -e visible false

adb install -r "$apk"
adb shell pm clear "$app" >/dev/null
for file in "$documents"/*.pdf "$documents"/*.jpg "$documents"/*.md; do
    name=$(basename "$file")
    adb push "$file" "/sdcard/Download/${name// /-}" >/dev/null
done
adb shell content call --uri content://media --method scan_volume --arg external_primary >/dev/null

give Annual-report.pdf application/pdf
shot 1-pdf
bar 70
shot 2-markup
give Plot-application.pdf application/pdf
shot 3-form
give Evening-sail.jpg image/jpeg
shot 4-image
bar 70
shot 5-image-tools
give Planting-plan.md text/markdown
shot 6-markdown
bar 70
shot 7-markdown-editing

demo exit
adb shell wm size reset
adb shell wm density reset
