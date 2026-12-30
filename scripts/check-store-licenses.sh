#!/usr/bin/env bash
# Fails if prev for the Mac App Store would contain other people's code
# under the GPL or LGPL alone, whose terms do not go with Apple's:
#
#   [PACKAGE=prev-mobile] scripts/check-store-licenses.sh TARGET...
set -euo pipefail

cd "$(dirname "$0")/.."
[ $# -gt 0 ] || { echo "usage: check-store-licenses.sh TARGET..." >&2; exit 2; }
crates=$(mktemp)
trap 'rm -f "$crates"' EXIT
for target in "$@"; do
    cargo tree --locked -p "${PACKAGE:-prev}" -e normal --target "$target" --prefix none -f '{p}: {l}' >"$crates"
    # prev's own crates are Scramble Tools' to license.
    if grep GPL "$crates" | grep -vE '^prev(-[a-z]+)? v' | grep -v ' OR '; then
        echo "check-store-licenses.sh: these cannot go in the Mac App Store ($target)" >&2
        exit 1
    fi
done
