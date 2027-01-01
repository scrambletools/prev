#!/bin/bash
# Builds the Android trial with an Android SDK, NDK r28 and Gradle, as a package to install by hand,
# or with --play the unsigned bundle of run.prev for Google Play:
#
#   packaging/android/bundle.sh --phone|--emulator|--play [--out DIR]
#
# ANDROID_HOME holds the SDK and ANDROID_NDK_HOME the NDK. KEYSTORE and KEYSTORE_PASSWORD sign it;
# without them it is signed with a key made for this build, which no later build can update.
# PREV_BUILD_NUMBER tells apart builds of one version.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/packaging/android"
out="$root/target/android"
kind=
while [ $# -gt 0 ]; do
    case "$1" in
        --phone | --emulator | --play) kind=${1#--} ;;
        --out) out=$2; shift ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done
case $kind in
    phone) abis=arm64-v8a ;;
    emulator) abis=x86_64 ;;
    play) abis="arm64-v8a x86_64" ;;
    *) echo "usage: bundle.sh --phone|--emulator|--play [--out DIR]" >&2; exit 2 ;;
esac

tools=$(printf '%s\n' "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
clang=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
kit=$(cargo metadata --format-version 1 --locked --manifest-path "$root/Cargo.toml" | python3 -c '
import json, os, sys
print(next(os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"] if p["name"] == "scramble-ui"))')

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
libraries="$here/app/src/main/jniLibs"
licenses="$here/app/src/main/assets/licenses"
rm -rf "$libraries" "$licenses"
mkdir -p "$out" "$licenses"

for abi in $abis; do
    case $abi in
        arm64-v8a) triple=aarch64-linux-android; pdfium=android-arm64 ;;
        x86_64) triple=x86_64-linux-android; pdfium=android-x64 ;;
    esac
    mkdir -p "$libraries/$abi"
    "$root/scripts/fetch-pdfium.sh" "$pdfium"
    # cmake, for the crates that build with it, finds the compiler on the path.
    PATH="$clang:$PATH" "$kit/android/cargo.sh" "$abi" rustc --release --locked -p prev-mobile --lib \
        --crate-type cdylib --manifest-path "$root/Cargo.toml"
    cp "$root/target/$triple/release/libprev_mobile.so" "$root/pdfium/libpdfium.so" "$libraries/$abi/"
    needed=$("$clang/llvm-readelf" -d "$libraries/$abi"/*.so)
    if grep -q 'libc++_shared' <<<"$needed"; then
        cp "$clang/../sysroot/usr/lib/$triple/libc++_shared.so" "$libraries/$abi/"
    fi
done

cp "$root/pdfium/PDFIUM-LICENSES.txt" "$root/docs/THIRD-PARTY.md" "$root/LICENSE" "$licenses/"
python3 "$root/scripts/third-party.py" --texts "$licenses/CRATES.txt"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
if [ "$kind" = play ]; then
    PREV_STORE=1 gradle --no-daemon --quiet --project-dir "$here" bundleRelease
    bundle="$out/prev-$version.aab"
    cp "$here/app/build/outputs/bundle/release/app-release.aab" "$bundle"
    echo "$bundle"
    exit
fi
gradle --no-daemon --quiet --project-dir "$here" assembleRelease

if [ -z "${KEYSTORE:-}" ]; then
    KEYSTORE="$work/trial.jks"
    KEYSTORE_PASSWORD=prev-trial
    keytool -genkeypair -keystore "$KEYSTORE" -storepass "$KEYSTORE_PASSWORD" -alias trial \
        -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=prev trial" 2>/dev/null
fi
export KEYSTORE_PASSWORD
apk="$out/prev-trial-$version-$abi.apk"
built="$here/app/build/outputs/apk/release/app-release-unsigned.apk"
"$tools/zipalign" -c -P 16 4 "$built"
"$tools/apksigner" sign --ks "$KEYSTORE" --ks-pass env:KEYSTORE_PASSWORD --out "$apk" "$built"
rm -f "$apk.idsig"
echo "$apk"
