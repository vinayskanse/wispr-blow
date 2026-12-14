#!/bin/sh
# Builds the app and packs it for download: release/WisprBlow.zip and its checksum,
# and for updates a signed archive and release/latest.json.
set -e
cd "$(dirname "$0")/.."
key="${WISPRBLOW_UPDATE_KEY:-$HOME/.tauri/wispr-blow-update.key}"
[ -f "$key" ] || { echo "No update signing key at $key." >&2; exit 1; }
bun install --silent
[ -d src-tauri/llama ] || python3 scripts/bundle-llama.py
# The update archive is asked for here only, so that building without the key still works.
TAURI_SIGNING_PRIVATE_KEY="$(cat "$key")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}" \
  bun run tauri build --bundles app --config '{"bundle":{"createUpdaterArtifacts":true}}'
app="src-tauri/target/release/bundle/macos/Wispr Blow.app"
mkdir -p release
rm -f release/WisprBlow.zip release/*.app.tar.gz release/*.app.tar.gz.sig release/latest.json
# ditto keeps the signature intact, which zip does not.
ditto -c -k --keepParent "$app" release/WisprBlow.zip
(cd release && shasum -a 256 WisprBlow.zip > WisprBlow.zip.sha256)
version=$(python3 -c 'import json; print(json.load(open("src-tauri/tauri.conf.json"))["version"])')
archive="WisprBlow-$version.app.tar.gz"
cp "$app.tar.gz" "release/$archive"
cp "$app.tar.gz.sig" "release/$archive.sig"
python3 scripts/latest-json.py "release/$archive.sig" "$archive"
echo "Done:"; ls -lh release
