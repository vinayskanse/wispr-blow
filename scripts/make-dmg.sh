#!/bin/sh
# Packs the app into release/WisprBlow.dmg (drag the app onto Applications).
# Usage: scripts/make-dmg.sh [path to Wispr Blow.app]   (default: the freshly built one)
set -e
cd "$(dirname "$0")/.."
app="${1:-src-tauri/target/release/bundle/macos/Wispr Blow.app}"
[ -d "$app" ] || { echo "No app at $app. Build first: bun run tauri build --bundles app" >&2; exit 1; }
stage="$(mktemp -d)"
mkdir -p release
ditto "$app" "$stage/Wispr Blow.app"
ln -s /Applications "$stage/Applications"
# The install guide as one file: its picture is written into the page.
perl -MMIME::Base64 -pe 's{src="(installation_assets/[^"]+\.png)"}{
  open my $f, "<:raw", $1 or die "missing $1\n"; local $/;
  q(src="data:image/png;base64,) . encode_base64(<$f>, "") . q(")}ge' \
  installation.html > "$stage/How to install.html"
mkdir "$stage/.background"
cp scripts/dmg-background.tiff "$stage/.background/background.tiff"
# A writable image first, so that Finder can be told where the icons and the picture go.
rm -f release/WisprBlow.dmg
hdiutil create -quiet -volname "Wispr Blow" -srcfolder "$stage" -fs HFS+ -ov -format UDRW "$stage.rw.dmg"
hdiutil attach -quiet -noautoopen "$stage.rw.dmg"
osascript <<'END'
tell application "Finder"
  tell disk "Wispr Blow"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set bounds of container window to {200, 100, 860, 648}
    set opts to icon view options of container window
    set arrangement of opts to not arranged
    set icon size of opts to 112
    set text size of opts to 13
    set background picture of opts to file ".background:background.tiff"
    set position of item "Wispr Blow.app" of container window to {170, 190}
    set position of item "Applications" of container window to {490, 190}
    set position of item "How to install.html" of container window to {330, 370}
    update without registering applications
    delay 2
    close
  end tell
end tell
END
sync
hdiutil detach -quiet "/Volumes/Wispr Blow"
hdiutil convert -quiet "$stage.rw.dmg" -format UDZO -o release/WisprBlow.dmg
rm -rf "$stage" "$stage.rw.dmg"
(cd release && shasum -a 256 WisprBlow.dmg > WisprBlow.dmg.sha256)
ls -lh release
