#!/bin/bash
set -euo pipefail

APP_NAME="MemBar"
APP_BUNDLE="target/release/$APP_NAME.app"

# Build + create the .app bundle
./bundle.sh

if [[ ! -d "$APP_BUNDLE" ]]; then
  echo "error: expected app bundle at '$APP_BUNDLE'" >&2
  exit 1
fi

# Stage a drag-and-drop DMG layout: app + /Applications symlink
STAGING_DIR="target/release/dmg/$APP_NAME"
DMG_PATH="target/release/$APP_NAME.dmg"

rm -rf "$STAGING_DIR" "$DMG_PATH"
mkdir -p "$STAGING_DIR"

cp -R "$APP_BUNDLE" "$STAGING_DIR/"
ln -s /Applications "$STAGING_DIR/Applications"

if ! command -v hdiutil >/dev/null 2>&1; then
  echo "error: 'hdiutil' not found (this script must run on macOS)" >&2
  exit 1
fi

hdiutil create \
  -volname "$APP_NAME" \
  -srcfolder "$STAGING_DIR" \
  -ov \
  -format UDZO \
  "$DMG_PATH" >/dev/null

echo "✅ DMG created at: $DMG_PATH"
