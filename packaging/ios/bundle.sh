#!/bin/bash
# Builds the iPhone and iPad trial on a Mac with Xcode, unsigned but for the simulator's sake:
#
#   packaging/ios/bundle.sh --simulator|--device [--out DIR]
#
# PREV_BUILD_NUMBER tells apart uploads of one version.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
out="$root/target/ios"
kind=
while [ $# -gt 0 ]; do
    case "$1" in
        --simulator | --device) kind=${1#--} ;;
        --out) out=$2; shift ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done
machine=arm64
[ "$kind" != simulator ] || machine=$(uname -m)
case $kind-$machine in
    simulator-x86_64) triple=x86_64-apple-ios; sdk=iphonesimulator; platform=iPhoneSimulator; pdfium=ios-simulator-x64 ;;
    simulator-arm64) triple=aarch64-apple-ios-sim; sdk=iphonesimulator; platform=iPhoneSimulator; pdfium=ios-simulator-arm64 ;;
    device-arm64) triple=aarch64-apple-ios; sdk=iphoneos; platform=iPhoneOS; pdfium=ios-device-arm64 ;;
    *) echo "usage: bundle.sh --simulator|--device [--out DIR]" >&2; exit 2 ;;
esac

# What PDFium's library needs.
export IPHONEOS_DEPLOYMENT_TARGET=17.0
"$root/scripts/fetch-pdfium.sh" "$pdfium"
cargo build --release --locked -p prev-mobile --target "$triple" --manifest-path "$root/Cargo.toml"

app="$out/prev.app"
rm -rf "$app"
mkdir -p "$app/Frameworks" "$app/licenses"
cp "$root/target/$triple/release/prev-mobile" "$app/prev"
cp -R "$root/pdfium/pdfium.framework" "$app/Frameworks/"
cp "$root/packaging/ios/PrivacyInfo.xcprivacy" "$app/"
cp "$root/pdfium/PDFIUM-LICENSES.txt" "$root/docs/THIRD-PARTY.md" "$app/licenses/"
python3 "$root/scripts/third-party.py" --texts "$app/licenses/CRATES.txt"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
icon="$work/Assets.xcassets/AppIcon.appiconset"
mkdir -p "$icon"
cp "$root/packaging/ios/icon-1024.png" "$icon/"
cat >"$icon/Contents.json" <<EOF
{"images": [{"filename": "icon-1024.png", "idiom": "universal", "platform": "ios", "size": "1024x1024"}],
 "info": {"author": "xcode", "version": 1}}
EOF
xcrun actool "$work/Assets.xcassets" --compile "$app" --platform "$sdk" \
    --minimum-deployment-target "$IPHONEOS_DEPLOYMENT_TARGET" --target-device iphone --target-device ipad \
    --app-icon AppIcon --output-partial-info-plist "$work/icon.plist" >/dev/null

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
sdk_version=$(xcrun --sdk "$sdk" --show-sdk-version)
sdk_build=$(xcrun --sdk "$sdk" --show-sdk-build-version)
xcode=$(xcodebuild -version | awk '/^Xcode/ { split($2, v, "."); printf "%02d%d%d", v[1], v[2], v[3] }')
xcode_build=$(xcodebuild -version | awk '/^Build/ { print $3 }')
cat >"$app/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>prev</string>
    <key>CFBundleDisplayName</key><string>prev</string>
    <key>CFBundleIdentifier</key><string>run.prev</string>
    <key>CFBundleExecutable</key><string>prev</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>${PREV_BUILD_NUMBER:-1}</string>
    <key>CFBundleSupportedPlatforms</key><array><string>$platform</string></array>
    <key>MinimumOSVersion</key><string>$IPHONEOS_DEPLOYMENT_TARGET</string>
    <key>DTPlatformName</key><string>$sdk</string>
    <key>DTPlatformVersion</key><string>$sdk_version</string>
    <key>DTPlatformBuild</key><string>$sdk_build</string>
    <key>DTSDKName</key><string>$sdk$sdk_version</string>
    <key>DTSDKBuild</key><string>$sdk_build</string>
    <key>DTXcode</key><string>$xcode</string>
    <key>DTXcodeBuild</key><string>$xcode_build</string>
    <key>DTCompiler</key><string>com.apple.compilers.llvm.clang.1_0</string>
    <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
    <key>UIRequiredDeviceCapabilities</key><array><string>$machine</string><string>metal</string></array>
    <key>UILaunchScreen</key><dict/>
    <key>UIApplicationSupportsIndirectInputEvents</key><true/>
    <key>UIApplicationSceneManifest</key>
    <dict>
        <key>UIApplicationSupportsMultipleScenes</key><false/>
        <key>UISceneConfigurations</key>
        <dict>
            <key>UIWindowSceneSessionRoleApplication</key>
            <array>
                <dict>
                    <key>UISceneConfigurationName</key><string>prev</string>
                    <key>UISceneDelegateClassName</key><string>ScrambleScene</string>
                </dict>
            </array>
        </dict>
    </dict>
    <key>LSRequiresIPhoneOS</key><true/>
    <key>ITSAppUsesNonExemptEncryption</key><false/>
    <key>LSSupportsOpeningDocumentsInPlace</key><true/>
    <key>UIFileSharingEnabled</key><true/>
    <key>NSLocalNetworkUsageDescription</key><string>The assistant asks a model server on your network when you choose one.</string>
    <key>NSPhotoLibraryAddUsageDescription</key><string>To save a picture you share to your photo library.</string>
    <key>CADisableMinimumFrameDurationOnPhone</key><true/>
    <key>UISupportedInterfaceOrientations</key>
    <array>
        <string>UIInterfaceOrientationPortrait</string>
        <string>UIInterfaceOrientationLandscapeLeft</string>
        <string>UIInterfaceOrientationLandscapeRight</string>
    </array>
    <key>UISupportedInterfaceOrientations~ipad</key>
    <array>
        <string>UIInterfaceOrientationPortrait</string>
        <string>UIInterfaceOrientationPortraitUpsideDown</string>
        <string>UIInterfaceOrientationLandscapeLeft</string>
        <string>UIInterfaceOrientationLandscapeRight</string>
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
                <array><string>md</string><string>markdown</string><string>mdown</string><string>mkd</string><string>mkdn</string></array>
                <key>public.mime-type</key><array><string>text/markdown</string></array>
            </dict>
        </dict>
    </array>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>PDF document</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>com.adobe.pdf</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>Image</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>public.image</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>Markdown document</string>
            <key>CFBundleTypeRole</key><string>Editor</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>net.daringfireball.markdown</string></array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key><string>Text file</string>
            <key>CFBundleTypeRole</key><string>Editor</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>public.text</string></array>
        </dict>
    </array>
</dict>
</plist>
EOF
/usr/libexec/PlistBuddy -c "Merge $work/icon.plist" "$app/Info.plist"
plutil -lint "$app/Info.plist" >/dev/null

xattr -cr "$app"
codesign --force --sign - "$app/Frameworks/pdfium.framework"
codesign --force --sign - "$app"
echo "$app"
