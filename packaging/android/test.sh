#!/bin/bash
# Tries the trial on a running Android emulator, and keeps pictures and its log:
#
#   packaging/android/test.sh APK RESULTS
set -euo pipefail

apk=$1
results=$2
documents="$(cd "$(dirname "$0")/../app-store/documents" && pwd)"
app=run.prev.trial
wait=${WAIT:-3}
mkdir -p "$results"

density=$(adb shell wm density | awk '{ print $NF }')
size=$(adb shell wm size | awk '{ print $NF }')
width=${size%x*}
height=${size#*x}
top=$(adb shell dumpsys window | sed -n 's/.*statusBars.*frame=\[0,0\]\[[0-9]*,\([0-9]*\)\].*/\1/p' | head -1)

px() { echo $(($1 * density / 160)); }
tap() { adb shell input tap "$1" "$2"; sleep "$wait"; }
bar() { tap $((width - $(px "$1"))) $((${top:-0} + $(px 28))); }
shot() { adb exec-out screencap -p >"$results/$1.png"; }
alive() { adb shell pidof "$app" >/dev/null || { echo "prev is not running after $1" >&2; exit 1; }; }
launch() { adb shell am start -W -n "$app/run.prev.MainActivity" >/dev/null; sleep "$wait"; }
stop() { adb shell am force-stop "$app"; sleep 1; }
sample() { tap $((width / 2)) $((height / 2 + $(px 182))); sleep "$wait"; }

# Hands prev a file as another app would: the system's own list of files holds it.
give() {
    local id
    stop
    id=$(adb shell "content query --uri content://media/external/file --projection _id:_display_name" |
        sed -n "s/.*_id=\([0-9]*\), _display_name=$1\r*$/\1/p" | tail -1)
    [ -n "$id" ] || { echo "Android does not list $1" >&2; exit 1; }
    adb shell am start -W -a android.intent.action.VIEW -t "$2" --grant-read-uri-permission \
        -d "content://media/external/file/$id" -n "$app/run.prev.MainActivity" >/dev/null
    sleep "$wait"
    sleep "$wait"
}

adb install -r "$apk"
adb logcat -c
adb logcat >"$results/log.txt" &
log=$!
trap 'kill $log 2>/dev/null || true' EXIT
for file in "Planting plan.md" "Evening sail.jpg"; do
    adb push "$documents/$file" "/sdcard/Download/${file// /-}" >/dev/null
    adb shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE \
        -d "file:///sdcard/Download/${file// /-}" >/dev/null
done

stop
launch
shot 01-start
sample
shot 02-opened
adb shell input swipe $((width / 2)) $((height * 3 / 4)) $((width / 2)) $((height / 4)) 120
sleep "$wait"
shot 03-flung
adb shell "input tap $((width / 2)) $((height / 2)) & input tap $((width / 2)) $((height / 2)); wait"
sleep "$wait"
shot 04-closer
alive "reading"

adb shell input keyevent HOME
sleep "$wait"
launch
shot 05-back-again
alive "coming back"

adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 1
sleep "$wait"
shot 06-landscape
adb shell settings put system user_rotation 0
sleep "$wait"

bar 78
shot 07-keyboard
adb shell input text the
sleep "$wait"
shot 08-found
alive "searching"
adb shell input keyevent BACK
sleep 1
adb shell input keyevent BACK
sleep 1
adb shell input keyevent BACK
sleep "$wait"
shot 09-start-again

adb shell cmd uimode night yes >/dev/null
sleep "$wait"
shot 10-dark
adb shell cmd uimode night no >/dev/null

tap $((width / 2)) $((height / 2 + $(px 54)))
sleep "$wait"
shot 11-picker
stop

give Evening-sail.jpg image/jpeg
shot 12-image
give Planting-plan.md text/markdown
shot 13-markdown
alive "opening files"
! grep -E "FATAL EXCEPTION|panicked at|Fatal signal" "$results/log.txt" | grep -v grep
