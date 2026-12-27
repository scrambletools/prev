#!/usr/bin/env bash
# Downloads the languages the text recognition tests read (Tesseract's
# tessdata_fast at a pinned commit) into the given directory and verifies
# the checksums.
set -euo pipefail

commit=87416418657359cb625c412a48b6e1d6d41c29bd
base="https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/$commit"
list="$(cd "$(dirname "$0")/.." && pwd)/crates/prev-pdf/tests/scans/tessdata.sha256"
target=${1:?usage: fetch-tessdata.sh <directory>}

mkdir -p "$target"
cd "$target"
while read -r _ name; do
    [[ -f $name ]] || curl -fsSL --retry 3 -o "$name" "$base/$name"
done < "$list"
if [[ $(uname) == Darwin ]]; then
    shasum -a 256 --check "$list"
else
    sha256sum --check --quiet "$list"
fi
