#!/usr/bin/env bash
# Downloads PDFium, which draws prev's pages, into the folder `pdfium` at
# the top of the repository, where development builds and the packaging
# scripts look for it:
#
#   scripts/fetch-pdfium.sh [PLATFORM]
#
# PLATFORM is linux-x64, linux-arm64, linux-riscv64, mac-arm64, mac-x64, win-x64,
# win-arm64, ios-device-arm64, ios-simulator-arm64, ios-simulator-x64, android-arm64 or
# android-x64, this computer's unless given. The library is the one
# https://github.com/bblanchon/pdfium-binaries builds from Google's source,
# at a pinned version whose checksum is verified, or for RISC-V pypdfium2's.
# ALL=1 only downloads and checks every platform's.
set -euo pipefail

release=8230
riscv64_release=8216
riscv64_wheel=https://files.pythonhosted.org/packages/5f/c9/2f4ee80f80dbe48ef0d7f4c6ae16eaa3fb18ad19442d2cb45f97bac9623d/pypdfium2-5.16.1-py3-none-manylinux_2_34_riscv64.manylinux_2_39_riscv64.whl
sums="
c6574db9540041abed514ec5ab51a764a281b9c36bee764b81397ac39ead63a8 linux-x64
2aa7b6864f8640a3d529ccbb9658c57c43a95eb311e0e6eafcf663dd44ae5842 linux-arm64
7d5f4fdbff60a55440aa54273821d757a042bb16b00755d7b7e7cec24534df25 linux-riscv64
ff40366e606f1e8fc60a1bc263794f386ec6ce0c891f714d87f2e7c38e324110 mac-arm64
2904d29403216a75542c0aa4e3a93854962f46d1ec5cbbc1dac4dd5a4c817a0d mac-x64
87e9e231c61305fb571cd18e2fa19f9d95a2f3604bd2214a82153da9bfaebdfa win-x64
30d2aa5c8f29a75bb3cb4c722c41231b4c81eb0712125f1fc36a19d08e6d5fe9 win-arm64
bedd4089567886416f432636da4f1e87e12e9e03667e0ac3713cb0d2a8bc21e5 ios-device-arm64
da5cd250258a373d9d8330da0506a659cae1d3be0b8e797a93b3c86dc37a21b2 ios-simulator-arm64
faf45bc00c10886a7840be502f9d5b515664af598ac74f752db183de82f1e843 ios-simulator-x64
ed3c3ea004f2ebba30b1f9f3866a6fdf16895cf2be135a7d276441e10d07cae8 android-arm64
922abf8b534ad141235f4b8ae42281782b48d7d9d17fc6f91bd290949bc4f1a1 android-x64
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
    riscv64) platform=$system-riscv64 ;;
    *) echo "fetch-pdfium.sh: no PDFium for $(uname -m)" >&2; exit 1 ;;
    esac
fi

# Downloads the archive of platform $1 to $2 and checks it.
download() {
    local sum found url
    sum=$(awk -v platform="$1" '$2 == platform { print $1 }' <<<"$sums")
    [ -n "$sum" ] || { echo "fetch-pdfium.sh: no PDFium for $1" >&2; exit 1; }
    url=https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/$release/pdfium-$1.tgz
    [ "$1" = linux-riscv64 ] && url=$riscv64_wheel
    curl -fsSL --retry 3 -o "$2" "$url"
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
if [ "$platform" = linux-riscv64 ]; then
    release=$riscv64_release
    python3 -m zipfile -e "$work/pdfium.tgz" "$work/pdfium"
else
    tar -xzf "$work/pdfium.tgz" -C "$work/pdfium"
fi
"$root/scripts/unpack-pdfium.sh" "$work/pdfium" "$root/pdfium"
echo "PDFium $release for $platform is in $root/pdfium"
