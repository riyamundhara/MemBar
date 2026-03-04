#!/bin/bash

# Build the release binary
cargo build --release

# Create the app bundle structure
APP_NAME="MemBar"
APP_DIR="target/release/$APP_NAME.app"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"
RESOURCES_DIR="$CONTENTS_DIR/Resources"

# Remove old bundle if it exists
rm -rf "$APP_DIR"

# Create directories
mkdir -p "$MACOS_DIR"
mkdir -p "$RESOURCES_DIR"

# Copy the binary
cp "target/release/membar" "$MACOS_DIR/"

# Copy Info.plist
cp "Info.plist" "$CONTENTS_DIR/"

# Create and copy the app icon (Finder / Dock) from ./logo.png if available.
if [[ -f "logo.png" ]] && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
  ICONSET_DIR="$(mktemp -d)"
  ICONSET="$ICONSET_DIR/MemBar.iconset"
  trap 'rm -rf "$ICONSET_DIR"' EXIT

  mkdir -p "$ICONSET"

  sips -z 16 16   "logo.png" --out "$ICONSET/icon_16x16.png" >/dev/null
  sips -z 32 32   "logo.png" --out "$ICONSET/icon_16x16@2x.png" >/dev/null
  sips -z 32 32   "logo.png" --out "$ICONSET/icon_32x32.png" >/dev/null
  sips -z 64 64   "logo.png" --out "$ICONSET/icon_32x32@2x.png" >/dev/null
  sips -z 128 128 "logo.png" --out "$ICONSET/icon_128x128.png" >/dev/null
  sips -z 256 256 "logo.png" --out "$ICONSET/icon_128x128@2x.png" >/dev/null
  sips -z 256 256 "logo.png" --out "$ICONSET/icon_256x256.png" >/dev/null
  sips -z 512 512 "logo.png" --out "$ICONSET/icon_256x256@2x.png" >/dev/null
  sips -z 512 512 "logo.png" --out "$ICONSET/icon_512x512.png" >/dev/null
  sips -z 1024 1024 "logo.png" --out "$ICONSET/icon_512x512@2x.png" >/dev/null

  iconutil -c icns "$ICONSET" -o "$RESOURCES_DIR/MemBar.icns"
fi

echo "✅ App bundle created at: $APP_DIR"
echo "To run: open '$APP_DIR'"
