#!/bin/sh
# Installs Wispr Blow:  curl -fsSL <address of this file> | sh
#
# A download made by curl is not marked as "from the internet", so macOS does
# not show its unidentified-developer warning. The app is the one published at
# the address below, checked against its published checksum.
set -eu

BASE="${WISPRBLOW_URL:-https://github.com/vinayskanse/homebrew-tap/releases/download/wispr-blow-v0.1.1}"
DEST="${WISPRBLOW_DEST:-/Applications}"

[ "$(uname -s)" = Darwin ] || { echo "Wispr Blow is for Mac." >&2; exit 1; }
[ "$(uname -m)" = arm64 ] || { echo "Wispr Blow needs a Mac with Apple silicon (M1 or newer)." >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

echo "Downloading Wispr Blow..."
curl -fL --progress-bar "$BASE/WisprBlow.zip" -o "$work/WisprBlow.zip"
curl -fsSL "$BASE/WisprBlow.zip.sha256" -o "$work/WisprBlow.zip.sha256"
(cd "$work" && shasum -a 256 -c WisprBlow.zip.sha256 >/dev/null) || { echo "The download is damaged. Try again." >&2; exit 1; }

# Close an older copy first.
pkill -f "$DEST/Wispr Blow.app/Contents/MacOS/app" 2>/dev/null || true

ditto -x -k "$work/WisprBlow.zip" "$work/out"
rm -rf "$DEST/Wispr Blow.app"
ditto "$work/out/Wispr Blow.app" "$DEST/Wispr Blow.app"
# Belt and braces, in case something marked the files.
xattr -dr com.apple.quarantine "$DEST/Wispr Blow.app" 2>/dev/null || true

echo "Installed in $DEST."
[ "${WISPRBLOW_NO_OPEN:-}" = 1 ] || open "$DEST/Wispr Blow.app"
