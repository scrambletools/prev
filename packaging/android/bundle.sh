#!/bin/bash
# Builds the Android trial with an Android SDK, NDK r28 and Gradle, as a package to install by hand:
#
#   packaging/android/bundle.sh --phone|--emulator [--out DIR]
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
        --phone | --emulator) kind=${1#--} ;;
        --out) out=$2; shift ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done
case $kind in
    phone) triple=aarch64-linux-android; abi=arm64-v8a; pdfium=android-arm64 ;;
    emulator) triple=x86_64-linux-android; abi=x86_64; pdfium=android-x64 ;;
    *) echo "usage: bundle.sh --phone|--emulator [--out DIR]" >&2; exit 2 ;;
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
mkdir -p "$out" "$libraries/$abi" "$licenses"

"$root/scripts/fetch-pdfium.sh" "$pdfium"
# cmake, for the crates that build with it, finds the compiler on the path.
PATH="$clang:$PATH" "$kit/android/cargo.sh" "$abi" rustc --release --locked -p prev-mobile --lib \
    --crate-type cdylib --manifest-path "$root/Cargo.toml"
cp "$root/target/$triple/release/libprev_mobile.so" "$root/pdfium/libpdfium.so" "$libraries/$abi/"
needed=$("$clang/llvm-readelf" -d "$libraries/$abi"/*.so)
if grep -q 'libc++_shared' <<<"$needed"; then
    cp "$clang/../sysroot/usr/lib/$triple/libc++_shared.so" "$libraries/$abi/"
fi

cp "$root/pdfium/PDFIUM-LICENSES.txt" "$root/docs/THIRD-PARTY.md" "$root/LICENSE" "$licenses/"
python3 "$root/scripts/third-party.py" --texts "$licenses/CRATES.txt"
gradle --no-daemon --quiet --project-dir "$here" assembleRelease

if [ -z "${KEYSTORE:-}" ]; then
    KEYSTORE="$work/trial.jks"
    KEYSTORE_PASSWORD=prev-trial
    keytool -genkeypair -keystore "$KEYSTORE" -storepass "$KEYSTORE_PASSWORD" -alias trial \
        -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=prev trial" 2>/dev/null
fi
export KEYSTORE_PASSWORD
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
apk="$out/prev-trial-$version-$abi.apk"
built="$here/app/build/outputs/apk/release/app-release-unsigned.apk"
"$tools/zipalign" -c -P 16 4 "$built"
"$tools/apksigner" sign --ks "$KEYSTORE" --ks-pass env:KEYSTORE_PASSWORD --out "$apk" "$built"
rm -f "$apk.idsig"
echo "$apk"
