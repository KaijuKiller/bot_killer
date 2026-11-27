#!/usr/bin/env sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# Installs bot_killer for the current user (no root needed).
# Usage: ./install.sh            -> ~/.local/bin
#        sudo ./install.sh --system -> /usr/local/bin
#        ./install.sh --uninstall
set -e
DIR="$(cd "$(dirname "$0")" && pwd)"
if [ "$1" = "--system" ] || [ "$2" = "--system" ]; then
  BIN=/usr/local/bin; APPS=/usr/local/share/applications; DOCS=/usr/local/share/doc/bot_killer
else
  BIN="$HOME/.local/bin"; APPS="$HOME/.local/share/applications"; DOCS="$HOME/.local/share/doc/bot_killer"
fi
if [ "$1" = "--uninstall" ]; then
  rm -f "$BIN/bot_killer" "$APPS/bot_killer.desktop"
  rm -rf "${DOCS:?}"
  echo "bot_killer removed from $BIN (config in ~/.config/bot_killer kept)"
  exit 0
fi
mkdir -p "$BIN" "$APPS"
install -m 755 "$DIR/bot_killer" "$BIN/bot_killer"
install -m 644 "$DIR/bot_killer.desktop" "$APPS/bot_killer.desktop"
mkdir -p "$DOCS"
for f in README.md CHANGELOG.md LICENSE-MIT LICENSE-APACHE THIRD-PARTY-NOTICES.txt; do
  if [ -f "$DIR/$f" ]; then install -m 644 "$DIR/$f" "$DOCS/$f"; fi
done
echo "Installed bot_killer to $BIN/bot_killer"
case ":$PATH:" in *":$BIN:"*) ;; *) echo "Note: $BIN is not on your PATH. Add:  export PATH=\"$BIN:\$PATH\"";; esac
