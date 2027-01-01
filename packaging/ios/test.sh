#!/bin/bash
# Tries the trial in an iPhone's and an iPad's simulator, and keeps pictures and logs:
#
#   packaging/ios/test.sh APP RESULTS
set -euo pipefail

app=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
mkdir -p "$2"
results=$(cd "$2" && pwd)
cd "$(dirname "$0")/tests"
# A simulated iPhone reads the Mac's own files.
files=/tmp/prev-trial
documents=$(cd ../../app-store/documents && pwd)
mkdir -p "$files"
cp "$documents/Planting plan.md" "$documents/Evening sail.jpg" "$files/"
{ printf 'English, 日本語, العربية, Ελληνικά, 😀\n\n'; cat "$documents/Planting plan.md"; } >"$files/Notes.txt"
printf '# Code\n\nSome `inline code`, and a block:\n\n```rust\nfn main() {\n    println!("Hello");\n}\n```\n\n日本語, العربية, Ελληνικά, 😀\n' >"$files/Code.md"
cat >"$files/Words.svg" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200">
<rect width="400" height="200" fill="#fff"/>
<text x="20" y="50" font-size="32" font-family="Arial">Arial</text>
<text x="20" y="100" font-size="32" font-family="Times New Roman">Times, 日本語</text>
<text x="20" y="150" font-size="32" font-family="monospace">monospace</text>
</svg>
SVG
sips -s format heic "$files/Evening sail.jpg" --out "$files/Evening sail.heic" >/dev/null
xcodegen generate

device() {
    xcrun simctl list devices available --json | python3 -c '
import json, sys
found = [d for r, ds in json.load(sys.stdin)["devices"].items() if "iOS" in r for d in ds if d["name"] == sys.argv[1] or sys.argv[1].endswith("*") and d["name"].startswith(sys.argv[1][:-1])]
print(found[-1]["udid"])' "$1"
}

failed=0
for kind in "iPhone 17" "iPad Pro*"; do
    { printf '# Edited\n\n'; cat "$documents/Planting plan.md"; } >"$files/Edited.md"
    id=$(device "$kind")
    name=$(tr -cd "[:alnum:]" <<<"$kind")
    xcrun simctl boot "$id" || true
    xcrun simctl bootstatus "$id" -b
    xcrun simctl install "$id" "$app"
    xcrun simctl spawn "$id" log stream --style compact --predicate 'process == "prev"' >"$results/$name.log" &
    log=$!
    xcodebuild test -project PrevTrial.xcodeproj -scheme TrialTests -destination "id=$id" \
        -resultBundlePath "$results/$name.xcresult" >"$results/$name-test.log" || failed=1
    grep -E "Test Case|error:|Executed" "$results/$name-test.log" || true
    kill "$log" || true
    xcrun xcresulttool export attachments --path "$results/$name.xcresult" --output-path "$results/$name" || true
    cp ~/Library/Logs/DiagnosticReports/prev-*.ips "$results/" 2>/dev/null || true
    xcrun simctl shutdown "$id"
done
rm -rf "$results"/*.xcresult
if [ -n "${PICTURES_IN_LOG:-}" ]; then
    grep -hE "printing|panicked|UIPrint" "$results"/*.log | cut -c1-300 | head -60 || true
    python3 - "$results" <<'PICTURES'
import base64, json, pathlib, subprocess, sys
for manifest in sorted(pathlib.Path(sys.argv[1]).glob("*/manifest.json")):
    for test in json.loads(manifest.read_text()):
        for picture in test["attachments"]:
            file = manifest.parent / picture["exportedFileName"]
            name = picture["suggestedHumanReadableName"].split("_")[0]
            small = pathlib.Path("/tmp/small.jpg")
            subprocess.run(["sips", "-Z", "560", "-s", "format", "jpeg", "-s", "formatOptions", "50", file, "--out", small], stdout=subprocess.DEVNULL)
            print("picture", manifest.parent.name, name, base64.b64encode(small.read_bytes()).decode())
PICTURES
fi
exit "$failed"
