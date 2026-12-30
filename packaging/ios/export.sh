#!/bin/bash
# Signs the trial with the Apple account signed in to Xcode, for TestFlight:
#
#   packaging/ios/export.sh [--upload] APP OUT
#
# Nothing goes to Apple's store without --upload, and with it only to TestFlight.
set -euo pipefail

destination=export
if [ "$1" = --upload ]; then
    destination=upload
    shift
fi
app=$1
out=$2
. "$(dirname "$0")/../app-store/app.env"
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
archive="$work/prev.xcarchive"
mkdir -p "$archive/Products/Applications"
ditto "$app" "$archive/Products/Applications/prev.app"
app="$archive/Products/Applications/prev.app"
of() { /usr/libexec/PlistBuddy -c "Print :$1" "$app/Info.plist"; }

cat >"$work/entitlements.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>application-identifier</key><string>$TEAM.$BUNDLE</string>
    <key>com.apple.developer.team-identifier</key><string>$TEAM</string>
</dict>
</plist>
END
codesign --force --sign - "$app/Frameworks/pdfium.framework"
codesign --force --sign - --entitlements "$work/entitlements.plist" "$app"

cat >"$archive/Info.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>ArchiveVersion</key><integer>2</integer>
    <key>CreationDate</key><date>$(date -u +%Y-%m-%dT%H:%M:%SZ)</date>
    <key>Name</key><string>prev</string>
    <key>SchemeName</key><string>prev</string>
    <key>ApplicationProperties</key>
    <dict>
        <key>ApplicationPath</key><string>Applications/prev.app</string>
        <key>Architectures</key><array><string>arm64</string></array>
        <key>CFBundleIdentifier</key><string>$BUNDLE</string>
        <key>CFBundleShortVersionString</key><string>$(of CFBundleShortVersionString)</string>
        <key>CFBundleVersion</key><string>$(of CFBundleVersion)</string>
        <key>SigningIdentity</key><string></string>
        <key>Team</key><string>$TEAM</string>
    </dict>
</dict>
</plist>
END
cat >"$work/options.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>method</key><string>app-store-connect</string>
    <key>destination</key><string>$destination</string>
    <key>signingStyle</key><string>automatic</string>
    <key>teamID</key><string>$TEAM</string>
    <key>testFlightInternalTestingOnly</key><true/>
    <key>manageAppVersionAndBuildNumber</key><false/>
    <key>uploadSymbols</key><false/>
</dict>
</plist>
END
xcodebuild -exportArchive -archivePath "$archive" -exportPath "$out" \
    -exportOptionsPlist "$work/options.plist" -allowProvisioningUpdates

if [ "$destination" = export ]; then
    unzip -q "$out"/*.ipa -d "$work/inside"
    signed="$work/inside/Payload/prev.app"
    codesign --verify --strict --deep --verbose=2 "$signed"
    codesign -dvv "$signed" 2>&1 | grep -E '^(Authority|TeamIdentifier)'
    codesign -d --entitlements - "$signed"
    [ -f "$signed/embedded.mobileprovision" ]
fi
