#!/bin/bash
# Builds prev.app on macOS: the release binary, its icon, and an
# Info.plist that declares the files prev opens, so Finder offers it in
# Open With and hands it files through the app delegate. The app is
# signed ad hoc, which Apple Silicon needs to run it at all, unless
# given a Developer ID (docs/RELEASING.md).
#
#   packaging/macos/bundle.sh [--arch arm64|x86_64] [--dmg | --app-store] [--out DIR]
#
# The app is for Apple Silicon (arm64) or Intel Macs (x86_64), this
# Mac's kind by default; for the other kind it is cross-compiled, with
# the Rust target added (rustup target add x86_64-apple-darwin).
#
# PREV_PRODUCTION=1 makes a release build, as in CI; without it the app
# is the development build, with its own settings and data.
#
# PREV_SIGN_IDENTITY signs the app, the libraries it carries and the
# disk image with that identity, the hardened runtime and a secure
# timestamp, as notarization asks, from the keychain PREV_SIGN_KEYCHAIN
# when given, unlocked with PREV_SIGN_KEYCHAIN_PASSWORD.
# PREV_NOTARY_KEY, an App Store Connect API key's .p8 file, with
# PREV_NOTARY_KEY_ID and PREV_NOTARY_ISSUER, has the app and the disk
# image notarized and their tickets stapled to them.
#
# --app-store makes the Mac App Store's prev instead (docs/APP-STORE.md):
# for both kinds of Mac in one app unless --arch names one, in the App
# Sandbox, and with the languages of text recognition inside. Signed ad
# hoc it runs in the sandbox too, to try it. PREV_PROVISION_PROFILE, the
# provisioning profile, goes with an Apple Distribution identity in
# PREV_SIGN_IDENTITY, and PREV_INSTALLER_IDENTITY signs the package to
# upload. PREV_BUILD_NUMBER tells apart uploads of one version.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
out="$root/target/macos"
arch=
dmg=false
store=false
while [ $# -gt 0 ]; do
    case "$1" in
        --arch) arch=$2; shift ;;
        --dmg) dmg=true ;;
        --app-store) store=true ;;
        --out) out=$2; shift ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done
if [ -n "$arch" ]; then
    arches=("$arch")
elif $store; then
    arches=(arm64 x86_64)
else
    arches=("$(uname -m)")
fi
for arch in "${arches[@]}"; do
    case $arch in
        arm64 | x86_64) ;;
        *) echo "unknown architecture: $arch" >&2; exit 2 ;;
    esac
done

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
if [ -n "${PREV_PRODUCTION:-}" ]; then
    name=prev; id=run.prev
else
    name=prev-dev; id=run.prev.dev
fi

features=()
if $store; then
    features=(--features app-store)
fi

# prev and PDFium, for each kind of Mac.
parts=$(mktemp -d)
for arch in "${arches[@]}"; do
    case $arch in
        arm64) triple=aarch64-apple-darwin; pdfium=mac-arm64 ;;
        x86_64) triple=x86_64-apple-darwin; pdfium=mac-x64 ;;
    esac
    "$root/scripts/fetch-pdfium.sh" "$pdfium"
    cp "$root/pdfium/libpdfium.dylib" "$parts/pdfium-$arch"
    build=(cargo build --release --locked -p prev --manifest-path "$root/Cargo.toml" ${features[@]+"${features[@]}"})
    if [ "$arch" = "$(uname -m)" ]; then
        "${build[@]}"
        cp "$root/target/release/prev" "$parts/prev-$arch"
    else
        "${build[@]}" --target "$triple"
        cp "$root/target/$triple/release/prev" "$parts/prev-$arch"
    fi
done
# Copies the one of $1 there is, or both in one file, to $2.
together() {
    if [ ${#arches[@]} = 1 ]; then
        cp "$parts/$1-${arches[0]}" "$2"
    else
        lipo -create "$parts/$1-arm64" "$parts/$1-x86_64" -output "$2"
    fi
}

app="$out/$name.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Frameworks"
together prev "$app/Contents/MacOS/prev"
licenses="$app/Contents/Resources/licenses"
mkdir -p "$licenses"
together pdfium "$app/Contents/Frameworks/libpdfium.dylib"
cp "$root/pdfium/PDFIUM-LICENSES.txt" "$root/docs/THIRD-PARTY.md" "$licenses/"
python3 "$root/scripts/third-party.py" --texts "$licenses/CRATES.txt"
if $store; then
    "$root/scripts/fetch-tessdata.sh" "$root/target/tessdata" --interface
    cp -R "$root/target/tessdata" "$app/Contents/Resources/"
fi

# The icon: each size an .iconset asks for, from the PNGs the Linux
# packages use; 1024 is drawn from their SVG.
icons="$root/data/icons/hicolor"
iconset=$(mktemp -d)/prev.iconset
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
    cp "$icons/${size}x${size}/apps/run.prev.png" "$iconset/icon_${size}x${size}.png"
done
cp "$icons/32x32/apps/run.prev.png" "$iconset/icon_16x16@2x.png"
cp "$icons/64x64/apps/run.prev.png" "$iconset/icon_32x32@2x.png"
cp "$icons/256x256/apps/run.prev.png" "$iconset/icon_128x128@2x.png"
cp "$icons/512x512/apps/run.prev.png" "$iconset/icon_256x256@2x.png"
cp "$root/packaging/macos/icon-1024.png" "$iconset/icon_512x512@2x.png"
iconutil -c icns "$iconset" -o "$app/Contents/Resources/prev.icns"

build_number=${PREV_BUILD_NUMBER:-$version}
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$name</string>
    <key>CFBundleDisplayName</key><string>$name</string>
    <key>CFBundleIdentifier</key><string>$id</string>
    <key>CFBundleExecutable</key><string>prev</string>
    <key>CFBundleIconFile</key><string>prev</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$build_number</string>
    <key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSHumanReadableCopyright</key><string>© 2026 Scramble Tools LLC</string>
    <key>NSLocalNetworkUsageDescription</key><string>The print panel looks for printers on your network. The assistant asks a model server on it when you choose one.</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>PDF document</string>
            <key>CFBundleTypeRole</key><string>Editor</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>com.adobe.pdf</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>Image</string>
            <key>CFBundleTypeRole</key><string>Editor</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key>
            <array>
                <string>public.image</string>
                <string>public.camera-raw-image</string>
                <string>public.svg-image</string>
            </array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>Markdown document</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>net.daringfireball.markdown</string></array>
        </dict>
    </array>
    <key>UTImportedTypeDeclarations</key>
    <array>
        <dict>
            <key>UTTypeIdentifier</key><string>net.daringfireball.markdown</string>
            <key>UTTypeDescription</key><string>Markdown document</string>
            <key>UTTypeConformsTo</key><array><string>public.plain-text</string></array>
            <key>UTTypeTagSpecification</key>
            <dict>
                <key>public.filename-extension</key>
                <array><string>md</string><string>markdown</string></array>
            </dict>
        </dict>
    </array>
</dict>
</plist>
EOF
plutil -lint "$app/Contents/Info.plist" >/dev/null

# What the app may do, and who may run it, for the store.
entitlements=()
if $store; then
    allowed=$(mktemp)
    cp "$root/packaging/macos/app-store.entitlements" "$allowed"
    if [ -n "${PREV_PROVISION_PROFILE:-}" ]; then
        cp "$PREV_PROVISION_PROFILE" "$app/Contents/embedded.provisionprofile"
        profile=$(mktemp)
        security cms -D -i "$PREV_PROVISION_PROFILE" -o "$profile"
        team=$(/usr/libexec/PlistBuddy -c 'Print :TeamIdentifier:0' "$profile")
        /usr/libexec/PlistBuddy \
            -c "Add :com.apple.application-identifier string $team.$id" \
            -c "Add :com.apple.developer.team-identifier string $team" "$allowed"
    fi
    entitlements=(--entitlements "$allowed")
fi

# Extended attributes would break the signature's seal.
xattr -cr "$app"
identity=${PREV_SIGN_IDENTITY:--}
sign=(--force --sign "$identity")
if [ "$identity" != - ]; then
    sign+=(--options runtime --timestamp)
fi
if [ -n "${PREV_SIGN_KEYCHAIN:-}" ]; then
    security unlock-keychain -p "${PREV_SIGN_KEYCHAIN_PASSWORD:-}" "$PREV_SIGN_KEYCHAIN"
    sign+=(--keychain "$PREV_SIGN_KEYCHAIN")
fi
for library in "$app"/Contents/Frameworks/*.dylib; do
    [ -e "$library" ] || continue
    codesign "${sign[@]}" "$library"
done
codesign "${sign[@]}" ${entitlements[@]+"${entitlements[@]}"} "$app"
codesign --verify --strict --deep "$app"

# Submits $1 for notarization and staples the ticket to $2.
notarize() {
    local result status submission attempt staple
    result=$(xcrun notarytool submit "$1" "${notary[@]}" --wait --output-format json) || true
    status=$(plutil -extract status raw -o - - <<<"$result" 2>/dev/null || echo none)
    if [ "$status" != Accepted ]; then
        echo "notarization of $1: $status" >&2
        echo "$result" >&2
        submission=$(plutil -extract id raw -o - - <<<"$result" 2>/dev/null || true)
        if [ -n "$submission" ]; then
            xcrun notarytool log "$submission" "${notary[@]}" >&2 || true
        fi
        exit 1
    fi
    # The ticket can take a moment to reach Apple's servers after the
    # submission is accepted, so stapling is tried again before failing.
    for attempt in 1 2 3 4 5; do
        if staple=$(xcrun stapler staple "$2" 2>&1); then
            return
        fi
        if [ "$attempt" = 5 ]; then
            echo "$staple" >&2
            exit 1
        fi
        sleep 30
    done
}

if [ -n "${PREV_NOTARY_KEY:-}" ]; then
    notary=(--key "$PREV_NOTARY_KEY" --key-id "${PREV_NOTARY_KEY_ID:?}"
        --issuer "${PREV_NOTARY_ISSUER:?}")
    # The app on its own first, so its ticket goes with it out of the
    # disk image and it opens without asking Apple's servers.
    archive=$(mktemp -d)/prev.zip
    ditto -c -k --keepParent "$app" "$archive"
    notarize "$archive" "$app"
fi
echo "$app"

if $store && [ -n "${PREV_INSTALLER_IDENTITY:-}" ]; then
    package="$out/$name-$version-app-store.pkg"
    package_sign=(--sign "$PREV_INSTALLER_IDENTITY")
    if [ -n "${PREV_SIGN_KEYCHAIN:-}" ]; then
        package_sign+=(--keychain "$PREV_SIGN_KEYCHAIN")
    fi
    productbuild --component "$app" /Applications "${package_sign[@]}" "$package"
    pkgutil --check-signature "$package"
    echo "$package"
fi

if $dmg; then
    stage=$(mktemp -d)
    cp -R "$app" "$stage/"
    ln -s /Applications "$stage/Applications"
    image="$out/$name-$version-${arches[0]}.dmg"
    rm -f "$image"
    hdiutil create -volname "$name" -srcfolder "$stage" -ov -format UDZO "$image" >/dev/null
    if [ "$identity" != - ]; then
        image_sign=(--force --sign "$identity" --timestamp)
        if [ -n "${PREV_SIGN_KEYCHAIN:-}" ]; then
            image_sign+=(--keychain "$PREV_SIGN_KEYCHAIN")
        fi
        codesign "${image_sign[@]}" "$image"
    fi
    if [ -n "${PREV_NOTARY_KEY:-}" ]; then
        notarize "$image" "$image"
    fi
    echo "$image"
fi
