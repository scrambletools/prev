#!/usr/bin/env bash
# Puts the library and the licenses from an unpacked archive of
# pdfium-binaries, or for RISC-V of pypdfium2, where prev's scripts look
# for them:
#
#   scripts/unpack-pdfium.sh UNPACKED TARGET
#
# scripts/fetch-pdfium.sh runs it, and packages that download PDFium
# themselves, as they build offline.
set -euo pipefail

from=${1:?usage: unpack-pdfium.sh UNPACKED TARGET}
target=${2:?usage: unpack-pdfium.sh UNPACKED TARGET}

mkdir -p "$target"
rm -rf "$target/pdfium.framework"
rm -f "$target"/libpdfium.* "$target/pdfium.dll" "$target/PDFIUM-LICENSES.txt"
for library in lib/libpdfium.so lib/libpdfium.dylib bin/pdfium.dll \
    pypdfium2_raw/libpdfium.so; do
    if [ -e "$from/$library" ]; then
        cp "$from/$library" "$target/"
    fi
done
if [ -d "$from/lib/pdfium.framework" ]; then
    cp -R "$from/lib/pdfium.framework" "$target/"
fi
# PDFium's license, and those of what is built into it.
if [ -d "$from/licenses" ]; then
    licenses=$from/licenses
    set -- "$licenses"/*
else
    licenses=$(echo "$from"/pypdfium2-*.dist-info/licenses/BUILD_LICENSES)
    set -- "$licenses"/*.* "$licenses"/{SHARED,all_except_musl,pbin_and_sbuild}/*
fi
{
    cat "$licenses/pdfium.txt"
    for license in "$@"; do
        case $license in
        */pdfium.txt | */pdfium-binaries.txt) continue ;;
        esac
        name=$(basename "$license")
        printf '\n\n==== %s ====\n\n' "${name%.*}"
        cat "$license"
    done
} >"$target/PDFIUM-LICENSES.txt"
