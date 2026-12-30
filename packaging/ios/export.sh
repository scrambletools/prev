#!/bin/bash
# Signs the trial with the store profile PROFILE, for TestFlight, and uploads nothing:
#
#   PROFILE=FILE packaging/ios/export.sh APP OUT
set -euo pipefail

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

security cms -D -i "$PROFILE" >"$work/profile.plist"
for key in Name Platform ExpirationDate Entitlements; do
    echo "$key: $(/usr/libexec/PlistBuddy -c "Print :$key" "$work/profile.plist")"
done
uuid=$(/usr/libexec/PlistBuddy -c 'Print :UUID' "$work/profile.plist")
for folder in "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles" "$HOME/Library/MobileDevice/Provisioning Profiles"; do
    mkdir -p "$folder"
    cp "$PROFILE" "$folder/$uuid.mobileprovision"
done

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
    <key>destination</key><string>export</string>
    <key>signingStyle</key><string>manual</string>
    <key>signingCertificate</key><string>Apple Distribution</string>
    <key>provisioningProfiles</key><dict><key>$BUNDLE</key><string>$uuid</string></dict>
    <key>teamID</key><string>$TEAM</string>
    <key>testFlightInternalTestingOnly</key><true/>
    <key>manageAppVersionAndBuildNumber</key><false/>
    <key>uploadSymbols</key><false/>
</dict>
</plist>
END
xcodebuild -exportArchive -archivePath "$archive" -exportPath "$work/export" -exportOptionsPlist "$work/options.plist"

unzip -q "$work"/export/*.ipa -d "$work/inside"
signed="$work/inside/Payload/prev.app"
codesign --verify --strict --deep --verbose=2 "$signed"
codesign -dvv "$signed" 2>&1 | grep -E '^(Authority|TeamIdentifier)'
codesign -d --entitlements - "$signed"
[ -f "$signed/embedded.mobileprovision" ]
for key in TFInternalTestingOnly ITSAppUsesNonExemptEncryption; do
    value=$(/usr/libexec/PlistBuddy -c "Print :$key" "$signed/Info.plist")
    echo "$key: $value"
done
cp "$work"/export/*.ipa "$out/"
