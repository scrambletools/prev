#!/bin/bash
# Takes the App Store's iPhone and iPad pictures in simulators, in the given languages of i18n/:
#
#   packaging/ios/pictures.sh APP RESULTS LANGUAGE...
set -euo pipefail

app=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
mkdir -p "$2"
results=$(cd "$2" && pwd)
shift 2
cd "$(dirname "$0")/pictures"
documents=$(cd ../../app-store/documents && pwd)
files=/tmp/prev-pictures
xcodegen generate

device() {
    xcrun simctl list devices available --json | python3 -c '
import json, sys
found = [d for r, ds in json.load(sys.stdin)["devices"].items() if "iOS" in r for d in ds if d["name"] == sys.argv[1] or "iPad" in sys.argv[1] and d["name"].startswith(sys.argv[1])]
print(found[-1]["udid"])' "$1"
}

take() {
    local kind=$1 name=$2 crop=$3 id data settings language out
    shift 3
    id=$(device "$kind")
    mkdir -p "$files/$name"
    cp "$documents/Planting plan.md" "$documents/prepared/"*.pdf "$documents/prepared/$crop/Evening sail.jpg" "$files/$name/"
    xcrun simctl boot "$id" || true
    xcrun simctl bootstatus "$id" -b >/dev/null
    xcrun simctl status_bar "$id" override --time "2026-01-05T10:00:00.000+00:00" --dataNetwork wifi --wifiMode active \
        --wifiBars 3 --cellularMode active --cellularBars 4 --batteryState charged --batteryLevel 100 \
        || xcrun simctl status_bar "$id" override --time 10:00 --batteryState charged --batteryLevel 100
    xcrun simctl install "$id" "$app"
    data=$(xcrun simctl get_app_container "$id" run.prev data)
    xcrun simctl launch "$id" run.prev
    settings=
    for _ in $(seq 60); do
        sleep 5
        settings=$(find "$data" -name 'prev*.toml' | head -1)
        [ -z "$settings" ] || break
    done
    [ -n "$settings" ] || { echo "$name: prev wrote no settings" >&2; exit 1; }
    xcrun simctl terminate "$id" run.prev
    echo "$name keeps its settings in ${settings#"$data"}"
    for language in "$@"; do
        store=$language
        [ "$language" != en ] || store=en-US
        out=$files/$name/out-$language
        mkdir -p "$out" "$results/$store"
        TEST_RUNNER_PICTURES_FILES=$files/$name TEST_RUNNER_PICTURES_OUT=$out TEST_RUNNER_PICTURES_SETTINGS=$settings \
            TEST_RUNNER_PICTURES_LANGUAGE=$language \
            TEST_RUNNER_PICTURES_MIRRORED=$([[ $language == ar || $language == he || $language == fa ]] && echo 1 || echo 0) \
            xcodebuild test -project PrevPictures.xcodeproj -scheme Pictures -destination "id=$id" \
            -derivedDataPath "$files/$name/build" >"$results/$name-$language.log" 2>&1 || failed=1
        grep -E "Test Case.*(passed|failed)|error:" "$results/$name-$language.log" || true
        for picture in "$out"/*.png; do
            sips -s format jpeg -s formatOptions best "$picture" --out "$results/$store/$name-$(basename "$picture" .png).jpg" >/dev/null
        done
    done
    xcrun simctl shutdown "$id"
}

failed=0
take "iPhone 17 Pro Max" iphone-large phone "$@"
take "iPhone 17" iphone-medium phone "$@"
take "iPad Pro 13-inch" ipad tablet "$@"
sips -g pixelWidth -g pixelHeight "$results"/*/*.jpg
exit "$failed"
