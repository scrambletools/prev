#!/bin/bash
# Tries the desktop interface on a running emulator of a computer with Android, and keeps pictures and its log:
#
#   packaging/android/desktop-test.sh APK RESULTS
set -euo pipefail

apk=$1
results=$2
documents="$(cd "$(dirname "$0")/../app-store/documents" && pwd)"
app=${APP:-run.prev.trial}
wait=${WAIT:-3}
mkdir -p "$results"
failed=0
# The person's own user is not the first one here, and has files of its own.
user=$(adb shell am get-current-user | tr -d '\r')
downloads=/data/media/$user/Download

root() { adb shell "su 0 sh -c '$1'"; }
shot() { adb exec-out screencap -p >"$results/$1.png"; }
ok() { echo "$1: ok"; }
bad() {
    echo "$1" >&2
    shot "failed-$(tr -c 'a-z0-9' - <<<"${1,,}" | cut -c1-40)"
    failed=1
}
look() {
    adb shell uiautomator dump /sdcard/screen.xml >/dev/null 2>&1 || true
    adb shell cat /sdcard/screen.xml 2>/dev/null || true
}
# The middle of what a screen reader finds under a name, or nothing.
place() {
    look | python3 -c '
import re, sys
for node in re.findall("<node[^>]*>", sys.stdin.read()):
    names = re.findall(" (?:text|content-desc)=\"([^\"]*)\"", node)
    if any(re.fullmatch(sys.argv[1], name) for name in names):
        x1, y1, x2, y2 = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", node).groups())
        print((x1 + x2) // 2, (y1 + y2) // 2)
        break' "$1"
}
# Waits for something with the name.
finds() {
    for _ in 1 2 3 4 5 6; do
        [ -n "$(place "$2")" ] && { ok "$1"; return; }
        sleep "$wait"
    done
    bad "$1: no $2"
    look | grep -oE ' (text|content-desc)="[^"]+"' | sort -u | head -60 | tr '\n' ' ' >&2
    echo >&2
}
lacks() {
    for _ in 1 2 3; do
        [ -z "$(place "$2")" ] && { ok "$1"; return; }
        sleep "$wait"
    done
    bad "$1: $2 is still there"
}
click() {
    local at
    at=$(place "$1")
    [ -n "$at" ] || { bad "no $1 to click"; return 0; }
    # shellcheck disable=SC2086
    adb shell input mouse tap $at
    sleep "$wait"
}
keys() { adb shell input keycombination "$@"; sleep "$wait"; }
key() { adb shell input keyevent "$@"; sleep "$wait"; }
runs() { adb shell pidof "$app$1" >/dev/null; }
# Waits until the process of a window runs, or no longer does.
window() {
    local now
    for _ in $(seq 1 15); do
        if runs "$1"; then now=open; else now=closed; fi
        [ "$now" = "$2" ] && { ok "$3"; return; }
        sleep "$wait"
    done
    bad "$3: the window$1 is not $2"
}
launch() { adb shell am start --user "$user" -W -n "$app/run.prev.MainActivity" >/dev/null; sleep "$wait"; }
stop() { adb shell am force-stop "$app"; sleep 1; }
give() {
    local id
    id=$(adb shell "content query --user $user --uri content://media/external/file --projection _id:_display_name" |
        sed -n "s/.*_id=\([0-9]*\), _display_name=$1\r*$/\1/p" | tail -1)
    [ -n "$id" ] || { echo "Android does not list $1" >&2; exit 1; }
    # Only a shell of that user may hand on its files.
    adb shell "su ${user}02000 am start --user $user -W -a android.intent.action.VIEW -t $2 \
        --grant-read-uri-permission --grant-write-uri-permission --grant-persistable-uri-permission \
        -d content://media/external/file/$id -n $app/run.prev.MainActivity" 2>&1 | grep -iE "error|exception|denied|su:" | head -5 || true
    sleep "$wait"
    sleep "$wait"
}
# Left, top, right and bottom of the window in front, with its title bar.
frame() {
    look | grep -oE "package=\"$app\"[^>]*bounds=\"[^\"]*\"" | head -1 | sed 's/.*bounds=//' | tr -c '0-9\n' ' '
}
head_of() { root "head -c $1 $downloads/$2"; }
ctrl=113 shift=59

adb shell pm list features | grep -E 'type.pc|freeform|touchscreen' || true
adb shell wm size
adb shell wm density
adb install -r "$apk"
adb shell pm clear "$app" >/dev/null
adb logcat -c
adb logcat >"$results/log.txt" &
log=$!
trap 'kill $log 2>/dev/null || true' EXIT
for file in "Planting plan.md" "Evening sail.jpg" "Annual report.pdf"; do
    adb push "$documents/$file" "/data/local/tmp/${file// /-}" >/dev/null
    root "mkdir -p $downloads && cp /data/local/tmp/${file// /-} $downloads/ && chown -R media_rw:media_rw $downloads && chmod 664 $downloads/${file// /-}"
done
adb shell content call --user "$user" --uri content://media --method scan_volume --arg external_primary >/dev/null

launch
sleep 5
finds "the desktop's start page" "Settings.*"
shot 01-start
keys $ctrl 55
finds "the settings by their shortcut" "Appearance"
shot 02-settings
key 111
lacks "Escape closes the settings" "Appearance"

give Annual-report.pdf application/pdf
finds "a PDF" "Annual-report.pdf|.*Inspector.*"
shot 03-pdf
keys $ctrl 48
finds "a new tab" "New Tab"
shot 04-tabs
finds "the recent file in it" "Annual-report.pdf"
keys $ctrl 51
window "" open "closing the tab keeps the window"

give Planting-plan.md text/markdown
window :window1 open "a second window"
finds "the Markdown in it" ".*Edit source.*|.*[Ss]ource.*"
shot 05-second-window
click ".*Edit source.*|.*[Ss]ource.*"
shot 06-source
adb shell log -t prev-test typing
# Until the keyboard app has started, keys go past it, and letters can get lost after that.
sleep 20
for word in Typed Again; do
    adb shell input text $word
    sleep 5
done
for _ in $(seq 1 15); do
    head_of 2000 Planting-plan.md | grep -q TypedAgain && break
    sleep 2
done
adb shell log -t prev-test typed
shot 07-typed
start=$(head_of 2000 Planting-plan.md | tr -d '\r')
if grep -q TypedAgain <<<"$start"; then ok saving; else bad "saving: the file starts with ${start:0:60}"; fi
keys $ctrl 51
window :window1 closed "closing the second window"
window "" open "the first window stays"
shot 08-first-window

key 141
# Android explains it once, over the window.
for _ in 1 2 3 4 5; do
    [ -n "$(place "Got it")" ] && { click "Got it"; break; }
    sleep "$wait"
done
finds "the window in full screen" ".*Inspector.*"
shot 09-full-screen
key 141
shot 10-window-again

give Evening-sail.jpg image/jpeg
window :window1 open "an image in a window"
finds "the image in it" ".*Crop.*"
shot 11-image
keys $ctrl 51
window :window1 closed "closing the image"

keys $ctrl 45
window "" closed "quitting"
launch
sleep 3
finds "recent files" "Evening-sail.jpg"
shot 12-recent
click "Annual-report.pdf"
finds "a recent file opened" ".*Inspector.*"
shot 13-recent-opened

keys $ctrl 48
click "Evening-sail.jpg"
finds "an image in a tab" ".*Crop.*"
keys $ctrl 73
shot 14-split
click "Tab options"
click "Move Tab to New Window"
window :window1 open "moving a tab to a window of its own"
shot 14-moved
read -r _ up right _ <<<"$(frame)"
echo "the window's corner: ${right:-?} ${up:-?}"
adb shell input mouse tap $((${right:-0} - 70)) $((${up:-0} + 46))
window :window1 closed "the title bar's button to close"
shot 14-closed

stop
launch
beside() {
    local task
    task=$(adb shell am stack list | tr -d '\r' | grep -oE "taskId=[0-9]+: [^ ]*$1[^ ]*" | head -1 | sed 's/taskId=\([0-9]*\).*/\1/')
    adb shell am task resize "${task:-0}" "$2" 200 "$3" 1900 || true
    sleep "$wait"
}
beside "$app" 100 1700
read -r x1 y1 x2 y2 <<<"$(frame)"
adb shell am start --user "$user" -W -a android.intent.action.VIEW -t vnd.android.document/root \
    -d content://com.android.providers.downloads.documents/root/downloads >/dev/null || true
sleep "$wait"
beside documentsui 1800 3600
shot 14-files
read -r x y <<<"$(place "Evening-sail.jpg")"
echo "from ${x:-?} ${y:-?} to the window at ${x1:-?} ${y1:-?} ${x2:-?} ${y2:-?}"
if [ -n "${y:-}" ] && [ -n "${y2:-}" ]; then
    # The Files app drags only with a button pressed, which `input mouse` does not say.
    adb shell log -t prev-test dragging
    python3 - "$x" "$y" $(((x1 + x2) / 2)) $(((y1 + y2) / 2)) "$results/14-dragged.png" <<'PYTHON' || true
import json, struct, subprocess, sys, tempfile, time

x, y, to_x, to_y = map(int, sys.argv[1:5])
SETS = {"UI_SET_EVBIT": ["EV_KEY", "EV_REL"], "UI_SET_KEYBIT": ["BTN_LEFT", "BTN_RIGHT"], "UI_SET_RELBIT": ["REL_X", "REL_Y"]}

# Android reads all that the mouse does before it starts.
class Mouse:
    def __init__(self):
        self.said = []
        self.say(command="register", name="Mouse", vid=0x18d1, pid=0x1234, bus="usb",
                 configuration=[{"type": kind, "data": codes} for kind, codes in SETS.items()])
        self.wait(5000)

    def corner(self):
        for _ in range(3):
            self.by(-4000, -4000)
            self.wait(200)

    def say(self, **what):
        self.said.append(json.dumps({"id": 1, **what}))

    def wait(self, time):
        self.say(command="delay", duration=time)

    def inject(self, *events):
        self.say(command="inject", events=[*events, "EV_SYN", "SYN_REPORT", 0])

    def by(self, x, y):
        self.inject("EV_REL", "REL_X", x, "EV_REL", "REL_Y", y)

    def button(self, down):
        self.inject("EV_KEY", "BTN_LEFT", down)
        self.wait(500)

    def move(self, x, y):
        strokes = -(-max(abs(x), abs(y)) // 150)
        steps = strokes * 15
        done = (0, 0)
        for step in range(1, steps + 1):
            now = (round(x * step / steps), round(y * step / steps))
            self.by(now[0] - done[0], now[1] - done[1])
            done = now
            self.wait(20 if step % 15 else 500)
        self.wait(1000)

    def start(self):
        lines = tempfile.TemporaryFile("w+")
        lines.write("\n".join(self.said))
        lines.seek(0)
        return subprocess.Popen(["adb", "shell", "uinput", "-"], stdin=lines)

def screen():
    data = subprocess.run(["adb", "exec-out", "screencap"], capture_output=True, check=True).stdout
    width, height = struct.unpack("<II", data[:8])
    return width, data[len(data) - width * height * 4:]

mouse = Mouse()
mouse.corner()
mouse.wait(10000)
mouse.move(150, 150)
mouse.wait(12000)
runs = mouse.start()
time.sleep(11)
width, before = screen()
time.sleep(10)
_, after = screen()
runs.wait()
changed = []
for row in range(80, 1000):
    start = row * width * 4
    if before[start:start + 2000] != after[start:start + 2000]:
        changed += [(column, row) for column in range(500)
                    if before[start + column * 4:start + column * 4 + 4] != after[start + column * 4:start + column * 4 + 4]]
if not changed:
    sys.exit("the pointer is not seen")
left, top = min(place[0] for place in changed), min(place[1] for place in changed)
print("the pointer came to", left, top)

# The longest run of one color in it, which finds it again.
def pixels(data, column, row, count):
    start = (row * width + column) * 4
    return data[start:start + count * 4]

best = (0, 0, 0)
for column, row in changed:
    color = pixels(after, column, row, 1)
    count = 1
    while pixels(after, column + count, row, 1) == color and count < 60:
        count += 1
    if count < 60:
        best = max(best, (count, column, row))
count, column, row = best
lines = [(line, pixels(after, column - 2, row + line, count + 4)) for line in (-3, 0, 3)]
print("its longest line is", count, "at", column - left, row - top)

def pointer():
    _, now = screen()
    at = now.find(lines[1][1])
    while at >= 0:
        here, there = at // 4 % width, at // 4 // width
        if at % 4 == 0 and all(pixels(now, here, there + line, count + 4) == said for line, said in lines):
            return here + 2 - (column - left), there - (row - top)
        at = now.find(lines[1][1], at + 4)
    return None

def steer(mouse_at, goal):
    for _ in range(8):
        far = (goal[0] - mouse_at[0], goal[1] - mouse_at[1])
        print("the pointer is at", *mouse_at, "and goes to", *goal)
        if max(map(abs, far)) < 30:
            return
        mouse = Mouse()
        mouse.move(round(far[0] / 2.2), round(far[1] / 2.2))
        mouse.start().wait()
        time.sleep(2)
        mouse_at = pointer()
        if mouse_at is None:
            sys.exit("the pointer is not found again")
    sys.exit("the pointer does not get there")

steer(pointer() or (left, top), (x, y))
mouse = Mouse()
mouse.button(1)
mouse.button(0)
mouse.wait(2000)
mouse.button(1)
mouse.move(round((to_x - x) / 2.4), round((to_y - y) / 2.4))
mouse.wait(8000)
mouse.button(0)
mouse.wait(4000)
length = sum(json.loads(line).get("duration", 0) for line in mouse.said) / 1000
runs = mouse.start()
time.sleep(length - 7)
with open(sys.argv[5], "wb") as picture:
    subprocess.run(["adb", "exec-out", "screencap", "-p"], stdout=picture, check=True)
runs.wait()
PYTHON
    sleep "$wait"
    adb shell log -t prev-test dragged
    shot 14-dropped
    adb shell am start --user "$user" -n "$app/run.prev.MainActivity" >/dev/null
    finds "a file dragged in from another app" ".*Crop.*"
fi

stop
launch
keys $ctrl 43
finds "the system's dialog for files" "Evening-sail.jpg"
shot 14-dialog
read -r x y <<<"$(place "Evening-sail.jpg")"
# A mouse would only select it, as two commands are too slow for a double click.
adb shell input tap "${x:-0}" "${y:-0}"
sleep "$wait"
shot 15-chosen
finds "a file chosen in it" ".*Rotate.*|.*Crop.*|.*Inspector.*"

sed -n 's/.* \(name: ".*"\|backend: [A-Z].*\),\r*$/drawn with \1/p' "$results/log.txt" | sort -u
grep -E "FATAL EXCEPTION|panicked at|Fatal signal|ANR in $app|a call to Java" "$results/log.txt" && failed=1
if [ -n "${PICTURES_IN_LOG:-}" ]; then
    for part in typing/typed dragging/dragged; do
        sed -n "/prev-test: ${part%/*}/,/prev-test: ${part#*/}/p" "$results/log.txt" | grep -iE "input|ime[^a-z]|drag|drop|keyboard|: prev|prev-test|latin" |
            grep -v "RustStd\|	at " | cut -c1-230 | head -150
    done || true
    grep -E "RustStd|AndroidRuntime|prev *:|ActivityManager.*$app|START u0" "$results/log.txt" | cut -c1-260 | tail -60 || true
    echo "pictures, in base64:"
    2>/dev/null montage -label '%t' "$results"/*.png -resize 900x -geometry +4+4 -tile 3x -quality 70 jpg:- | base64 -w 4000
fi
exit $failed
