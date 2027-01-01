#!/usr/bin/env bash
# Downloads languages for text recognition (Tesseract's tessdata_fast at a
# pinned commit) into the given directory and verifies the checksums:
#
#   scripts/fetch-tessdata.sh DIRECTORY [--all]
#
# The languages the text recognition tests read, or with --all every one
# prev offers, which the Mac App Store's prev comes with.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
commit=87416418657359cb625c412a48b6e1d6d41c29bd
base="https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/$commit"
target=${1:?usage: fetch-tessdata.sh DIRECTORY [--all]}
list="$root/crates/prev-pdf/tests/scans/tessdata.sha256"

mkdir -p "$target"
if [ "${2:-}" = --all ]; then
    list=$(mktemp)
    trap 'rm -f "$list"' EXIT
    sed -n 's/^ *language("\([a-z_]*\)", .*"\([0-9a-f]\{64\}\)").*/\2  \1.traineddata/p' \
        "$root/crates/prev/src/recognition/languages.rs" >"$list"
    [ -s "$list" ] || { echo "fetch-tessdata.sh: no languages" >&2; exit 1; }
fi

cd "$target"
awk '{ print $2 }' "$list" | while read -r name; do
    [[ -f $name ]] || echo "$name"
done | xargs -P 6 -I '{}' curl -fsSL --retry 3 -o '{}' "$base/{}"
if [[ $(uname) == Darwin ]]; then
    shasum -a 256 --check "$list"
else
    sha256sum --check --quiet "$list"
fi
