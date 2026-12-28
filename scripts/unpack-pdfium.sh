#!/usr/bin/env bash
# Puts the library and the licenses from an unpacked archive of
# pdfium-binaries where prev's scripts look for them:
#
#   scripts/unpack-pdfium.sh UNPACKED TARGET
#
# scripts/fetch-pdfium.sh runs it, and packages that download PDFium
# themselves, as they build offline.
set -euo pipefail

from=${1:?usage: unpack-pdfium.sh UNPACKED TARGET}
target=${2:?usage: unpack-pdfium.sh UNPACKED TARGET}

mkdir -p "$target"
rm -f "$target"/libpdfium.* "$target/pdfium.dll" "$target/PDFIUM-LICENSES.txt"
for library in lib/libpdfium.so lib/libpdfium.dylib bin/pdfium.dll; do
    if [ -e "$from/$library" ]; then
        cp "$from/$library" "$target/"
    fi
done
# PDFium's license, and those of what is built into it.
{
    cat "$from/licenses/pdfium.txt"
    for license in "$from"/licenses/*; do
        case $license in
        */pdfium.txt) continue ;;
        esac
        name=$(basename "$license")
        printf '\n\n==== %s ====\n\n' "${name%.*}"
        cat "$license"
    done
} >"$target/PDFIUM-LICENSES.txt"
