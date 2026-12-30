#!/bin/bash
# Puts the certificates and profile of docs/APP-STORE.md where export.sh finds them, on a GitHub runner.
set -euo pipefail

missing=()
for name in APP_STORE_P12 APP_STORE_P12_PASSWORD APP_STORE_PROFILE; do
    [ -n "${!name:-}" ] || missing+=("$name")
done
if [ ${#missing[@]} -gt 0 ]; then
    echo "::error::prev was not signed for the Mac App Store, as these secrets are missing: ${missing[*]} (docs/APP-STORE.md)"
    exit 1
fi

keychain=$RUNNER_TEMP/store.keychain-db
password=$(openssl rand -hex 24)
echo "::add-mask::$password"
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 7200 "$keychain"
security unlock-keychain -p "$password" "$keychain"
p12=$RUNNER_TEMP/store.p12
trap 'rm -f "$p12"' EXIT
printf '%s' "$APP_STORE_P12" | base64 --decode >"$p12"
security import "$p12" -k "$keychain" -f pkcs12 -P "$APP_STORE_P12_PASSWORD" \
    -T /usr/bin/codesign -T /usr/bin/productbuild -T /usr/bin/productsign
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
security list-keychains -d user -s "$keychain" $(security list-keychains -d user | tr -d '"')
found=$(security find-identity -v "$keychain")
echo "$found"
for kind in 'Apple Distribution|3rd Party Mac Developer Application' '3rd Party Mac Developer Installer|Mac Installer Distribution'; do
    grep -qE "$kind" <<<"$found" || {
        echo "::error::APP_STORE_P12 holds no valid certificate of the kind $kind"
        exit 1
    }
done
printf '%s' "$APP_STORE_PROFILE" | base64 --decode >"$RUNNER_TEMP/store.provisionprofile"
