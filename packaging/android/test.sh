#!/bin/bash
# Tries the trial on a running Android emulator, and keeps pictures and its log:
#
#   packaging/android/test.sh APK RESULTS
set -euo pipefail

apk=$1
results=$2
documents="$(cd "$(dirname "$0")/../app-store/documents" && pwd)"
app=${APP:-run.prev.trial}
wait=${WAIT:-3}
mkdir -p "$results"
failed=0

density=$(adb shell wm density | awk '{ print $NF }')
size=$(adb shell wm size | awk '{ print $NF }')
width=${size%x*}
height=${size#*x}
top=
# Android tells of the status bar only once it has drawn it, and grows it past a camera later.
bars() { adb shell dumpsys window | sed -n 's/.*statusBars.*frame=\[0,0\]\[[0-9]*,\([0-9]*\)\].*/\1/p' | sort -n | tail -1; }
for _ in $(seq 30); do
    before=$top
    top=$(bars)
    [ "${top:-0}" -gt 0 ] && [ "$top" = "$before" ] && break
    sleep 4
done
[ "${top:-0}" -gt 0 ] || { echo "Android shows no status bar" >&2; exit 1; }

foot=$(adb shell dumpsys window | sed -n "s/.*navigationBars.*frame=\[0,\([0-9]*\)\]\[$width,$height\].*/\1/p" | head -1)
foot=${foot:-$height}

px() { echo $(($1 * density / 160)); }
tap() { adb shell input tap "$1" "$2"; sleep "$wait"; }
bar() { tap $((width - $(px "$1"))) $((top + $(px 28))); }
shot() { adb exec-out screencap -p >"$results/$1.png"; }
pixels() { adb exec-out screencap | tail -c +$((width * top * 4 + 65)) | md5sum; }
# Runs a step and says whether the screen, without its status bar, is another one after it.
changes() {
    local before after what=$1
    before=$(pixels)
    "${@:2}"
    for _ in 1 2 3 4 5; do
        sleep "$wait"
        after=$(pixels)
        [ "$before" != "$after" ] && { echo "$what: ok"; return; }
    done
    echo "$what: the screen did not change" >&2
    failed=1
}
# Runs a step and waits for the screen of another app or part of Android.
shows() {
    local what=$1 name=$2
    "${@:3}"
    for _ in $(seq 10); do
        sleep "$wait"
        adb shell dumpsys activity activities | grep -i "ResumedActivity.*$name" >/dev/null && { echo "$what: ok"; return; }
    done
    echo "$what: $name did not open" >&2
    failed=1
}
menu() { tap $((width - $(px 110))) $((top + $(px "$1"))); }
left() { tap "$(px "$1")" $((top + $(px 28))); }
alive() { adb shell pidof "$app" >/dev/null || {
    echo "prev is not running after $1" >&2
    sleep 5
    grep -iE "(ActivityManager|ActivityTaskManager|lowmemorykiller|libc|DEBUG).*$app|lmkd|FATAL|panicked" "$results/log.txt" | cut -c1-240 | tail -40 >&2
    exit 1
}; }
launch() { adb shell am start -W -n "$app/run.prev.MainActivity" >/dev/null; sleep "$wait"; measure; }
# The bar may grow once more after the start, and every tap on the toolbar counts from it.
measure() {
    local now
    now=$(bars)
    [ "${now:-0}" -le 0 ] || [ "$now" = "$top" ] || { echo "status bar: $now now"; top=$now; }
}
stop() { adb shell am force-stop "$app"; sleep 1; }
# Taps what a screen reader finds under a name.
press() {
    local place
    adb shell uiautomator dump /sdcard/screen.xml >/dev/null 2>&1 || true
    place=$(adb shell cat /sdcard/screen.xml | python3 -c '
import re, sys
for node in re.findall("<node[^>]*>", sys.stdin.read()):
    if any(f"{key}=\"{sys.argv[1]}\"" in node for key in ("text", "content-desc")):
        x1, y1, x2, y2 = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", node).groups())
        print((x1 + x2) // 2, (y1 + y2) // 2)
        break' "$1")
    [ -n "$place" ] || { echo "no $1 to tap" >&2; failed=1; return 0; }
    # shellcheck disable=SC2086
    tap $place
}
sample() { tap $((width / 2)) $((height / 2 + $(px 182))); sleep "$wait"; }

# Hands prev a file as another app would: the system's own list of files holds it.
give() {
    local id
    id=$(adb shell "content query --uri content://media/external/file --projection _id:_display_name" |
        sed -n "s/.*_id=\([0-9]*\), _display_name=$1\r*$/\1/p" | tail -1)
    [ -n "$id" ] || { echo "Android does not list $1" >&2; exit 1; }
    adb shell am start -W -a android.intent.action.VIEW -t "$2" --grant-read-uri-permission ${3:-} \
        -d "content://media/external/file/$id" -n "$app/run.prev.MainActivity" >/dev/null
    sleep "$wait"
    sleep "$wait"
    measure
}

echo "status bar: $top of $height, at $density dpi"
adb install -r "$apk"
adb shell pm clear "$app" >/dev/null
adb logcat -c
adb logcat >"$results/log.txt" &
log=$!
trap 'kill $log 2>/dev/null || true' EXIT
made=$(mktemp -d)
cp "$documents/Planting plan.md" "$documents/Evening sail.jpg" "$documents/Annual report.pdf" "$made/"
cp "$documents/../../../crates/prev-image/tests/data/turned.heic" "$made/Turned.heic"
{ printf 'English, 日本語, العربية, Ελληνικά, 😀\n\n'; cat "$documents/Planting plan.md"; } >"$made/Notes.txt"
printf '# Code\n\nSome `inline code`, and a block:\n\n```rust\nfn main() {\n    println!("Hello");\n}\n```\n\n日本語, العربية, Ελληνικά, 😀\n' >"$made/Code.md"
cat >"$made/Words.svg" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200">
<rect width="400" height="200" fill="#fff"/>
<text x="20" y="50" font-size="32" font-family="Arial">Arial</text>
<text x="20" y="100" font-size="32" font-family="Times New Roman">Times, 日本語</text>
<text x="20" y="150" font-size="32" font-family="monospace">monospace</text>
</svg>
SVG
for file in "$made"/*; do
    file=${file##*/}
    adb push "$made/$file" "/sdcard/Download/${file// /-}" >/dev/null
    adb shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE \
        -d "file:///sdcard/Download/${file// /-}" >/dev/null
done

adb shell content call --uri content://media --method scan_volume --arg external_primary >/dev/null

stop
launch
shot 01-start
changes "opening the sample" sample
measure
shot 02-opened
changes "scrolling" adb shell input swipe $((width / 2)) $((height * 3 / 4)) $((width / 2)) $((height / 4)) 120
shot 03-flung
twice="input tap $((width / 2)) $((height / 2))"
changes "zooming" adb shell "$twice & sleep 0.15; $twice; wait"
shot 04-closer
alive "reading"

adb shell input keyevent HOME
sleep "$wait"
launch
shot 05-back-again
alive "coming back"
changes "scrolling after coming back" \
    adb shell input swipe $((width / 2)) $((height * 3 / 4)) $((width / 2)) $((height / 2)) 300

adb shell settings put system accelerometer_rotation 0
changes "turning" adb shell settings put system user_rotation 1
shot 06-landscape
adb shell settings put system user_rotation 0
sleep "$wait"

measure
changes "the markup tools" bar 70
shot 06-markup
adb shell input keyevent BACK
sleep "$wait"
bar 26
changes "the settings over a document" menu 124
shot 06-settings
left 28
sleep "$wait"
changes "the menu" bar 26
shot 06-menu
side=$((width - $(px 110)))
adb shell input swipe "$side" $((height * 3 / 4)) "$side" $((height / 4)) 300
sleep 1
shows "printing" printspooler press "Print…"
shot 06-printing
adb shell input keyevent BACK
sleep "$wait"
alive "printing"

changes "search and its keyboard" bar 120
shot 07-keyboard
changes "typing" adb shell input text the
shot 08-found

stop
launch
sample
measure
bar 70
changes "the text tool" tap $((width * 74 / 100)) $((height * 944 / 1000))
changes "a new text box" tap $((width * 55 / 100)) $((height * 68 / 100))
changes "typing in the box" adb shell input text "Typed%sas%sit%swill%slook"
shot 08-text-typed
changes "finishing the box" left 28
shot 08-text-finished
changes "the tools for a tapped box" tap $((width * 66 / 100)) $((height * 337 / 1000))
shot 08-text-tapped
alive "typing in a box"
alive "searching"
adb shell input keyevent BACK
sleep 1
adb shell input keyevent BACK
sleep 1
adb shell input keyevent BACK
sleep "$wait"
shot 09-start-again

changes "dark mode" adb shell cmd uimode night yes
shot 10-dark
adb shell cmd uimode night no >/dev/null

changes "the picker" tap $((width / 2)) $((height / 2 + $(px 54)))
shot 11-picker
stop

launch
changes "the settings" bar 30
shot 11-settings
stop

launch
changes "the choice for an image" tap $((width / 2)) $((height / 2 + $(px 118)))
shot 11-choice
stop

launch
changes "opening an image" give Evening-sail.jpg image/jpeg
shot 12-image
bar 26
shot 12-image-menu
shows "sharing" "chooser\|resolver" menu 240
shot 12-sharing
adb shell input keyevent BACK
sleep "$wait"
alive "sharing"
changes "turning the image" tap "$(px 82)" $((foot - $(px 28)))
shot 12-turned
give Planting-plan.md text/markdown
shot 12-asked
changes "discarding the turned image" tap "$(px 82)" $((top + $(px 66)))
shot 12-next
stop
launch
changes "opening Markdown" give Planting-plan.md text/markdown
shot 13-markdown
stop
launch
changes "opening Markdown to edit" give Planting-plan.md text/markdown \
    "--grant-write-uri-permission --grant-persistable-uri-permission"
changes "the editor" bar 70
shot 14-editing
changes "typing in the editor" adb shell input text Typed
sleep 4
shot 15-typed
start=$(adb shell head -c 7 /sdcard/Download/Planting-plan.md)
if [ "$start" = "# Typed" ]; then echo "saving: ok"; else echo "saving: the file starts with $start" >&2; failed=1; fi
changes "reading again" left 30
shot 16-read-again
stop
launch
shot 17-recent
changes "opening a recent file" tap $((width / 2)) $((top + $(px 276)))
shot 18-recent-opened
alive "opening files"

stop
launch
give Annual-report.pdf application/pdf "--grant-write-uri-permission --grant-persistable-uri-permission"
word=$((top + $(px 56) + (width - $(px 30)) * 306 / 1000))
changes "selecting text" adb shell input swipe $((width / 3)) "$word" $((width / 3)) "$word" 1200
shot 19-selected
changes "highlighting" tap "$(px 82)" $((foot - $(px 28)))
shot 20-highlighted
left 28
sleep "$wait"
bar 26
menu 754
shot 21-export
press PNG
press "Export…"
sleep 10
shot 22-exported
pictures=$(adb shell ls /sdcard/Download/prev | grep -c "png" || true)
if [ "$pictures" = 5 ]; then echo "exporting pages: ok"; else echo "exporting pages: $pictures pictures in Downloads" >&2; failed=1; fi

for file in "Turned.heic image/heic" "Words.svg image/svg+xml" "Notes.txt text/plain" "Code.md text/markdown"; do
    stop
    launch
    # shellcheck disable=SC2086
    changes "opening ${file% *}" give $file
    shot "23-${file%%.*}"
done
stop

adb shell pm clear "$app" >/dev/null
launch
tap $((width / 2)) $((height / 2 + $(px 118)))
shows "the photos" "photopicker\|photos" press Photos
shot 24-photos
alive "choosing a photo"
sed -n 's/.* \(name: ".*"\|backend: [A-Z].*\),\r*$/drawn with \1/p' "$results/log.txt" | sort -u
grep -E "FATAL EXCEPTION|panicked at|Fatal signal|ANR in $app" "$results/log.txt" && failed=1
if [ -n "${PICTURES_IN_LOG:-}" ]; then
    pids=$(sed -n "s/.*Start proc \([0-9]*\):${app//./\\.}.*/\1/p" "$results/log.txt" | paste -sd '|')
    grep -E "^[^ ]+ +[^ ]+ +($pids) +[0-9]+ ([WEF] |I Rust)|PrintSpooler|PrintManager|PrintActivity|START u0" "$results/log.txt" | cut -c1-260 | tail -250 || true
    grep "prev: " "$results/log.txt" | cut -c1-200 || true
    echo "pictures, in base64:"
    2>/dev/null montage "$results"/*.png -resize 300x -geometry +4+4 -tile 9x -quality 70 jpg:- | base64 -w 4000
fi
exit $failed
