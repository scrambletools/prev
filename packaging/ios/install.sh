#!/bin/bash
# Signs the trial with a development certificate and profile this Mac already has, and installs it:
#
#   packaging/ios/install.sh APP PROFILE [DEVICE]
set -euo pipefail

. "$(dirname "$0")/../app-store/app.env"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app="$work/prev.app"
ditto "$1" "$app"
cp "$2" "$app/embedded.mobileprovision"
security cms -D -i "$2" >"$work/profile.plist"

identity=$(python3 - "$work/profile.plist" <<'END'
import hashlib, plistlib, subprocess, sys
listed = subprocess.run(["security", "find-identity", "-v", "-p", "codesigning"], capture_output=True, text=True, check=True).stdout
with open(sys.argv[1], "rb") as file:
    certificates = plistlib.load(file)["DeveloperCertificates"]
usable = [h for h in (hashlib.sha1(c).hexdigest().upper() for c in certificates) if h in listed]
print(usable[0] if usable else sys.exit("no certificate in the profile is usable on this Mac"))
END
)
cat >"$work/entitlements.plist" <<END
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>application-identifier</key><string>$TEAM.$BUNDLE</string>
    <key>com.apple.developer.team-identifier</key><string>$TEAM</string>
    <key>get-task-allow</key><true/>
</dict>
</plist>
END
codesign --force --sign "$identity" "$app/Frameworks/pdfium.framework"
codesign --force --sign "$identity" --entitlements "$work/entitlements.plist" "$app"
codesign --verify --strict --deep "$app"
[ -z "${3:-}" ] || xcrun devicectl device install app --device "$3" "$app"
