#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP="$ROOT/dist/LeanTab.app"
CONTENTS="$APP/Contents"
VERSION="$(awk -F '"' '/^version = / { print $2; exit }' "$ROOT/Cargo.toml")"

cd "$ROOT"
cargo build --release
rm -rf "$APP" "$ROOT/dist/MacTab.app"
mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources"
cp "$ROOT/target/release/leantab" "$CONTENTS/MacOS/leantab"
cp "$ROOT/themes/default.toml" "$CONTENTS/Resources/default.toml"

cat > "$CONTENTS/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>LeanTab</string>
  <key>CFBundleDisplayName</key><string>LeanTab</string>
  <key>CFBundleExecutable</key><string>leantab</string>
  <key>CFBundleIdentifier</key><string>dev.mng1.leantab</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>NSAccessibilityUsageDescription</key><string>LeanTab needs Accessibility permission to replace Cmd-Tab.</string>
  <key>NSInputMonitoringUsageDescription</key><string>LeanTab needs Input Monitoring permission to detect Cmd-Tab.</string>
</dict>
</plist>
PLIST

if command -v codesign >/dev/null 2>&1; then
  if [[ -n "${LEANTAB_SIGNING_IDENTITY:-}" && "${LEANTAB_SIGNING_IDENTITY}" != "-" ]]; then
    # Developer ID and other certificate identities have stable requirements by default.
    codesign --force --deep --sign "$LEANTAB_SIGNING_IDENTITY" "$APP" >/dev/null
  else
    # A default ad-hoc signature is pinned to the binary's cdhash, so every rebuild
    # invalidates TCC grants. Keep the local development identity stable instead.
    codesign --force --deep --sign - --identifier dev.mng1.leantab \
      -r='designated => identifier "dev.mng1.leantab"' "$APP" >/dev/null
  fi
fi

echo "Built $APP"
echo "Open it with: open \"$APP\""
