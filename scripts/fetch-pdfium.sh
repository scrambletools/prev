#!/usr/bin/env bash
# Downloads PDFium, which draws prev's pages, into the folder `pdfium` at
# the top of the repository, where development builds and the packaging
# scripts look for it:
#
#   scripts/fetch-pdfium.sh [PLATFORM]
#
# PLATFORM is linux-x64, linux-arm64, mac-arm64, mac-x64, win-x64 or
# win-arm64, this computer's unless given. The library is the one
# https://github.com/bblanchon/pdfium-binaries builds from Google's source,
# at a pinned version whose checksum is verified. ALL=1 only downloads and
# checks every platform's.
set -euo pipefail

release=8230
sums="
c6574db9540041abed514ec5ab51a764a281b9c36bee764b81397ac39ead63a8 linux-x64
2aa7b6864f8640a3d529ccbb9658c57c43a95eb311e0e6eafcf663dd44ae5842 linux-arm64
ff40366e606f1e8fc60a1bc263794f386ec6ce0c891f714d87f2e7c38e324110 mac-arm64
2904d29403216a75542c0aa4e3a93854962f46d1ec5cbbc1dac4dd5a4c817a0d mac-x64
87e9e231c61305fb571cd18e2fa19f9d95a2f3604bd2214a82153da9bfaebdfa win-x64
30d2aa5c8f29a75bb3cb4c722c41231b4c81eb0712125f1fc36a19d08e6d5fe9 win-arm64
"

platform=${1:-}
if [ -z "$platform" ]; then
    case "$(uname -s)" in
    Linux) system=linux ;;
    Darwin) system=mac ;;
    MINGW* | MSYS* | CYGWIN*) system=win ;;
    *) echo "fetch-pdfium.sh: no PDFium for $(uname -s)" >&2; exit 1 ;;
    esac
    # Git for Windows is an x86 program on ARM too.
    case "${PROCESSOR_ARCHITEW6432:-${PROCESSOR_ARCHITECTURE:-$(uname -m)}}" in
    x86_64 | amd64 | AMD64) platform=$system-x64 ;;
    aarch64 | arm64 | ARM64) platform=$system-arm64 ;;
    *) echo "fetch-pdfium.sh: no PDFium for $(uname -m)" >&2; exit 1 ;;
    esac
fi

# Downloads the archive of platform $1 to $2 and checks it.
download() {
    local sum found
    sum=$(awk -v platform="$1" '$2 == platform { print $1 }' <<<"$sums")
    [ -n "$sum" ] || { echo "fetch-pdfium.sh: no PDFium for $1" >&2; exit 1; }
    curl -fsSL --retry 3 -o "$2" \
        "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/$release/pdfium-$1.tgz"
    if command -v sha256sum >/dev/null; then
        found=$(sha256sum <"$2")
    else
        found=$(shasum -a 256 <"$2")
    fi
    if [ "${found%% *}" != "$sum" ]; then
        echo "fetch-pdfium.sh: the PDFium for $1 has the wrong checksum" >&2
        exit 1
    fi
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
if [ -n "${ALL:-}" ]; then
    awk 'NF { print $2 }' <<<"$sums" | while read -r each; do
        download "$each" "$work/pdfium.tgz"
        echo "$each: the checksum is right"
    done
    exit
fi

root=$(cd "$(dirname "$0")/.." && pwd)
download "$platform" "$work/pdfium.tgz"
mkdir "$work/pdfium"
tar -xzf "$work/pdfium.tgz" -C "$work/pdfium"
"$root/scripts/unpack-pdfium.sh" "$work/pdfium" "$root/pdfium"
echo "PDFium $release for $platform is in $root/pdfium"
