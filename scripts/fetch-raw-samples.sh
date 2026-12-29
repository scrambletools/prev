#!/usr/bin/env bash
# Downloads camera RAW photos, one or two per make, into the given directory and
# verifies the checksums. They come from raw.pixls.us, where photographers
# put them in the public domain (CC0), through a collection on GitHub.
set -euo pipefail

base=https://github.com/tellodaniel/revelraw-sample-raw-files/releases/download/v1
list="$(cd "$(dirname "$0")/.." && pwd)/crates/prev-image/tests/data/raw-samples.sha256"
target=${1:?usage: fetch-raw-samples.sh <directory>}

mkdir -p "$target"
cd "$target"
while read -r _ name; do
    [[ -f $name ]] || curl -fsSL --retry 3 -o "$name" "$base/$name"
done < "$list"
shasum -a 256 *
shasum -a 256 --check "$list"
