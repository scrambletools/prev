#!/usr/bin/env bash
# Writes and signs DIR/update.json, which prev's updater reads, from the
# release's files in DIR, with scramble-ui's scripts/update-manifest.py:
#
#   packaging/update-manifest.sh SCRIPT DIR VERSION KEY
set -euo pipefail
usage="usage: update-manifest.sh SCRIPT DIR VERSION KEY"
script=${1:?$usage}
dir=${2:?$usage}
version=${3:?$usage}
key=${4:?$usage}
shopt -s nullglob

fail() { echo "update-manifest.sh: $*" >&2; exit 1; }

# The one file in DIR that matches a pattern.
one() {
    local matches=("$dir"/$1)
    [ ${#matches[@]} -eq 1 ] || fail "${#matches[@]} files match $1"
    basename "${matches[0]}"
}

# The processor as Rust names it, from a file's name for it.
rust_arch() {
    case $1 in
    amd64 | x64 | x86_64) echo x86_64 ;;
    arm64 | aarch64) echo aarch64 ;;
    riscv64) echo riscv64 ;;
    *) fail "no processor for $1" ;;
    esac
}

targets=()
for arch in x64 arm64; do
    rust=$(rust_arch "$arch")
    targets+=("windows-$rust-msi=$(one "prev-$version-$arch.msi")")
    targets+=("windows-$rust-zip=$(one "prev-$version-$arch-windows.zip")")
done
for arch in arm64 x86_64; do
    targets+=("macos-$(rust_arch "$arch")-dmg=$(one "prev-$version-$arch.dmg")")
done

# Adds a target for each Linux file of a kind: its glob, and what comes before and after the processor in its name.
linux() {
    local kind=$1 pattern=$2 before=$3 after=$4 found=0 path name arch
    for path in "$dir"/$pattern; do
        name=$(basename "$path")
        arch=${name#"$before"}
        arch=${arch%"$after"}
        targets+=("linux-$(rust_arch "$arch")-$kind=$name")
        found=$((found + 1))
    done
    [ "$found" -gt 0 ] || fail "no $kind for $version in $dir"
}
linux appimage "prev-$version-*.AppImage" "prev-$version-" .AppImage
linux tarball "prev-$version-*-linux.tar.gz" "prev-$version-" -linux.tar.gz
linux deb "prev_$version-1_*.deb" "prev_$version-1_" .deb
linux rpm "prev-$version-1.*.rpm" "prev-$version-1." .rpm

python3 "$script" write --app prev --version "$version" --tag "v$version" --key "$key" \
    "$dir" "${targets[@]}"
