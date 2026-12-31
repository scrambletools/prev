#!/bin/bash
# Builds the Android trial with an Android SDK and NDK, as a package to install by hand:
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
    phone) arch=aarch64; abi=arm64-v8a; pdfium=android-arm64 ;;
    emulator) arch=x86_64; abi=x86_64; pdfium=android-x64 ;;
    *) echo "usage: bundle.sh --phone|--emulator [--out DIR]" >&2; exit 2 ;;
esac

oldest=$(sed -n 's/.*minSdkVersion="\([0-9]*\)".*/\1/p' "$here/AndroidManifest.xml")
target=$(sed -n 's/.*targetSdkVersion="\([0-9]*\)".*/\1/p' "$here/AndroidManifest.xml")
platform="$ANDROID_HOME/platforms/android-$target/android.jar"
tools=$(printf '%s\n' "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
clang=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
triple=$arch-linux-android
export "CC_${arch}_linux_android=$clang/$triple$oldest-clang"
export "CXX_${arch}_linux_android=$clang/$triple$oldest-clang++"
export "AR_${arch}_linux_android=$clang/llvm-ar"
export "CARGO_TARGET_${arch^^}_LINUX_ANDROID_LINKER=$clang/$triple$oldest-clang"
# cmake, for the crates that build with it.
export PATH="$clang:$PATH"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/classes" "$work/apk/lib/$abi" "$work/apk/assets/licenses"

"$root/scripts/fetch-pdfium.sh" "$pdfium"
cargo rustc --release --locked -p prev-mobile --lib --crate-type cdylib --target "$triple" \
    --manifest-path "$root/Cargo.toml"
cp "$root/target/$triple/release/libprev_mobile.so" "$root/pdfium/libpdfium.so" "$work/apk/lib/$abi/"
needed=$("$clang/llvm-readelf" -d "$work/apk/lib/$abi"/*.so)
if grep -q 'libc++_shared' <<<"$needed"; then
    cp "$clang/../sysroot/usr/lib/$triple/libc++_shared.so" "$work/apk/lib/$abi/"
fi
"$clang/llvm-strip" "$work/apk/lib/$abi"/*.so

cp "$root/pdfium/PDFIUM-LICENSES.txt" "$root/docs/THIRD-PARTY.md" "$root/LICENSE" "$work/apk/assets/licenses/"
python3 "$root/scripts/third-party.py" --texts "$work/apk/assets/licenses/CRATES.txt"

javac -nowarn -source 17 -target 17 -classpath "$platform" -d "$work/classes" "$here/MainActivity.java"
"$tools/d8" --release --lib "$platform" --min-api "$oldest" --output "$work/apk" "$work"/classes/run/prev/*.class

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
"$tools/aapt2" compile --dir "$here/res" -o "$work/res.zip"
# A name of its own, so it sits beside the prev that Google Play will have.
"$tools/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" \
    --rename-manifest-package run.prev.trial --version-name "$version" \
    --version-code "${PREV_BUILD_NUMBER:-1}" -o "$work/prev.apk" "$work/res.zip"
(cd "$work/apk" && zip -qr "$work/prev.apk" classes.dex assets && zip -qr0 "$work/prev.apk" lib)

if [ -z "${KEYSTORE:-}" ]; then
    KEYSTORE="$work/trial.jks"
    KEYSTORE_PASSWORD=prev-trial
    keytool -genkeypair -keystore "$KEYSTORE" -storepass "$KEYSTORE_PASSWORD" -alias trial \
        -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=prev trial" 2>/dev/null
fi
export KEYSTORE_PASSWORD
apk="$out/prev-trial-$version-$abi.apk"
"$tools/zipalign" -f -P 16 4 "$work/prev.apk" "$work/aligned.apk"
"$tools/zipalign" -c -P 16 4 "$work/aligned.apk"
"$tools/apksigner" sign --ks "$KEYSTORE" --ks-pass env:KEYSTORE_PASSWORD --out "$apk" "$work/aligned.apk"
rm -f "$apk.idsig"
echo "$apk"
