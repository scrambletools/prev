#!/bin/bash
# Signs an app for the Mac App Store and makes the package to upload,
# with certificates and a provisioning profile that Apple keeps and Xcode
# asks for as it needs them. With --upload it then sends the app to App
# Store Connect, which does not submit it for review; without, it uploads
# nothing.
#
#   packaging/app-store/export.sh [--upload] APP ENTITLEMENTS OUT
#
# It signs with the Apple account signed in to Xcode, in the Mac's desktop
# session. Where there is none, API_KEY is an App Store Connect API key with
# the role Admin, the text of its .p8 file or that in base64, with
# API_KEY_ID and API_ISSUER.
set -euo pipefail

upload=false
if [ "$1" = --upload ]; then
    upload=true
    shift
fi
app=$1
entitlements=$2
out=$3
. "$(dirname "$0")/app.env"
team=$TEAM
work=$(mktemp -d)
account=()
if [ -n "${API_KEY:-}" ]; then
    key="$work/key.p8"
    trap 'rm -f "$key"' EXIT
    case $API_KEY in
        *'PRIVATE KEY'*) printf '%s\n' "$API_KEY" >"$key" ;;
        *) printf '%s' "$API_KEY" | base64 --decode >"$key" ;;
    esac
    account=(-authenticationKeyPath "$key" -authenticationKeyID "$API_KEY_ID"
        -authenticationKeyIssuerID "$API_ISSUER")
fi
name=$(basename "$app" .app)

# An archive as Xcode makes it, around the app.
archive="$work/$name.xcarchive"
mkdir -p "$archive/Products/Applications" "$out"
ditto "$app" "$archive/Products/Applications/$name.app"
app="$archive/Products/Applications/$name.app"
plist="$app/Contents/Info.plist"
of() { /usr/libexec/PlistBuddy -c "Print :$1" "$plist"; }
id=$(of CFBundleIdentifier)

# Xcode signs again with what the app is signed for already.
allowed="$work/allowed.entitlements"
cp "$entitlements" "$allowed"
/usr/libexec/PlistBuddy \
    -c "Add :com.apple.application-identifier string $team.$id" \
    -c "Add :com.apple.developer.team-identifier string $team" "$allowed"
codesign --force --sign - --options runtime --entitlements "$allowed" "$app"

cat >"$archive/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>ArchiveVersion</key><integer>2</integer>
    <key>CreationDate</key><date>$(date -u +%Y-%m-%dT%H:%M:%SZ)</date>
    <key>Name</key><string>$name</string>
    <key>SchemeName</key><string>$name</string>
    <key>ApplicationProperties</key>
    <dict>
        <key>ApplicationPath</key><string>Applications/$name.app</string>
        <key>Architectures</key><array><string>arm64</string><string>x86_64</string></array>
        <key>CFBundleIdentifier</key><string>$id</string>
        <key>CFBundleShortVersionString</key><string>$(of CFBundleShortVersionString)</string>
        <key>CFBundleVersion</key><string>$(of CFBundleVersion)</string>
        <key>SigningIdentity</key><string></string>
        <key>Team</key><string>$team</string>
    </dict>
</dict>
</plist>
EOF
cat >"$work/options.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>method</key><string>app-store-connect</string>
    <key>destination</key><string>export</string>
    <key>signingStyle</key><string>automatic</string>
    <key>teamID</key><string>$team</string>
    <key>manageAppVersionAndBuildNumber</key><false/>
    <key>uploadSymbols</key><false/>
</dict>
</plist>
EOF

# Exports the archive by the options in $1, to $2.
export_archive() {
    xcodebuild -exportArchive -archivePath "$archive" -exportPath "$2" \
        -exportOptionsPlist "$1" -allowProvisioningUpdates \
        ${account[@]+"${account[@]}"} 2>&1 | tee "$work/log" && return
    # What Apple answered is in the logs Xcode leaves.
    local logs
    logs=$(sed -n 's/.*Created bundle at path "\(.*\)".*/\1/p' "$work/log" | head -1)
    [ -z "$logs" ] || grep -rhiE 'error|forbidden|permission|role' "$logs" | cut -c1-400 | sort -u | head -40
    exit 1
}
export_archive "$work/options.plist" "$work/export"
package=$(ls "$work"/export/*.pkg)

# What is inside is the app, signed for the store and still sandboxed.
pkgutil --check-signature "$package"
pkgutil --expand-full "$package" "$work/inside"
signed=$(find "$work/inside" -maxdepth 4 -name "$name.app" | head -1)
codesign --verify --strict --deep --verbose=2 "$signed"
codesign -dvv "$signed" 2>&1 | grep -E '^(Authority|TeamIdentifier)'
[ -f "$signed/Contents/embedded.provisionprofile" ]
codesign -d --entitlements - --xml "$signed" 2>/dev/null >"$work/signed.plist"
plutil -p "$work/signed.plist"
for key in $(plutil -convert json -o - "$allowed" | python3 -c 'import json, sys; print(*json.load(sys.stdin))'); do
    /usr/libexec/PlistBuddy -c "Print :$key" "$work/signed.plist" >/dev/null || {
        echo "the signed app has lost $key" >&2
        exit 1
    }
done
cp "$package" "$out/"
echo "$out/$(basename "$package")"

if $upload; then
    cp "$work/options.plist" "$work/upload.plist"
    /usr/libexec/PlistBuddy -c 'Set :destination upload' "$work/upload.plist"
    export_archive "$work/upload.plist" "$work/upload"
    echo "uploaded $name $(of CFBundleShortVersionString) ($(of CFBundleVersion))"
fi
