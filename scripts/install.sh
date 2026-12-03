#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_HOME="$HOME/Applications"
APP="$APP_HOME/LeanTab.app"
AGENT_HOME="$HOME/Library/LaunchAgents"
AGENT="$AGENT_HOME/dev.mng1.leantab.plist"
LOG="$HOME/Library/Logs/LeanTab.log"
LEGACY_LEANTAB_AGENT="$AGENT_HOME/dev.alessandro.leantab.plist"
LEGACY_AGENT="$AGENT_HOME/dev.alessandro.mactab.plist"

"$ROOT/scripts/package.sh"
mkdir -p "$APP_HOME" "$AGENT_HOME" "$(dirname "$LOG")"
rm -rf "$APP"
cp -R "$ROOT/dist/LeanTab.app" "$APP"

cat > "$AGENT" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>dev.mng1.leantab</string>
  <key>ProgramArguments</key>
  <array><string>$APP/Contents/MacOS/leantab</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><false/>
  <key>ProcessType</key><string>Interactive</string>
  <key>StandardOutPath</key><string>$LOG</string>
  <key>StandardErrorPath</key><string>$LOG</string>
</dict>
</plist>
PLIST

UID_VALUE="$(id -u)"
launchctl bootout "gui/$UID_VALUE/dev.mng1.leantab" 2>/dev/null || true
launchctl bootout "gui/$UID_VALUE/dev.alessandro.leantab" 2>/dev/null || true
launchctl bootout "gui/$UID_VALUE/dev.alessandro.mactab" 2>/dev/null || true
rm -f "$LEGACY_LEANTAB_AGENT" "$LEGACY_AGENT"
launchctl bootstrap "gui/$UID_VALUE" "$AGENT"
launchctl kickstart "gui/$UID_VALUE/dev.mng1.leantab"
sleep 1

if ! launchctl print "gui/$UID_VALUE/dev.mng1.leantab" | grep -q 'state = running'; then
  echo "LeanTab did not stay running. Check Accessibility and Input Monitoring permissions." >&2
  echo "If this is the first install after the signing fix, remove and re-add LeanTab in System Settings once." >&2
  echo "See $LOG for details." >&2
  exit 1
fi

echo "Installed $APP and enabled launch at login."
echo "LeanTab is running. Press Cmd+Tab to open the switcher."
