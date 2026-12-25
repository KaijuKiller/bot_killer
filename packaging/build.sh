#!/usr/bin/env bash
# SPDX-License-Identifier: MIT OR Apache-2.0
# Builds release packages into dist/:
#   Linux:   portable .tar.gz (static musl binary + install.sh), .deb, Arch PKGBUILD (+ .pkg.tar.zst)
#   Windows: portable .zip and the NSIS installer (setup .exe, shipped inside a .zip)
# Every package ships LICENSE-MIT, LICENSE-APACHE and THIRD-PARTY-NOTICES.txt.
#
# Needs: rustup targets x86_64-unknown-linux-musl + x86_64-pc-windows-gnu,
#        musl-tools, gcc-mingw-w64-x86-64, nsis, dpkg-deb, zip, python3
#        (optional: makepkg from pacman-package-manager, run as a non-root user)
set -euo pipefail
cd "$(dirname "$0")/.."
V=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
REPO=$(grep -m1 '^repository' Cargo.toml | cut -d'"' -f2 || true)
OUT=dist; STAGE=target/pkg
rm -rf "$OUT" "$STAGE"; mkdir -p "$OUT" "$STAGE"

cargo build --release --locked --target x86_64-unknown-linux-musl
cargo build --release --locked --target x86_64-pc-windows-gnu
LBIN=target/x86_64-unknown-linux-musl/release/bot_killer
WBIN=target/x86_64-pc-windows-gnu/release/bot_killer.exe

# Regenerate the third-party notices from the locked dependency tree.
python3 packaging/third_party_notices.py THIRD-PARTY-NOTICES.txt
LEGAL=(LICENSE-MIT LICENSE-APACHE THIRD-PARTY-NOTICES.txt)

# ---- Linux portable
P="bot_killer-$V-linux-x86_64"
mkdir -p "$STAGE/$P"
cp "$LBIN" README.md CHANGELOG.md "${LEGAL[@]}" packaging/install.sh packaging/bot_killer.desktop packaging/icons/bot_killer.svg "$STAGE/$P/"
chmod +x "$STAGE/$P/bot_killer" "$STAGE/$P/install.sh"
tar -C "$STAGE" --owner=0 --group=0 -czf "$OUT/$P-portable.tar.gz" "$P"

# ---- Linux .deb
D="$STAGE/deb"
DOC="$D/usr/share/doc/bot-killer"
mkdir -p "$D/DEBIAN" "$D/usr/bin" "$D/usr/share/applications" "$D/usr/share/icons/hicolor/scalable/apps" "$DOC"
install -m 755 "$LBIN" "$D/usr/bin/bot_killer"
install -m 644 packaging/bot_killer.desktop "$D/usr/share/applications/"
install -m 644 packaging/icons/bot_killer.svg "$D/usr/share/icons/hicolor/scalable/apps/"
install -m 644 README.md CHANGELOG.md "${LEGAL[@]}" "$DOC/"
{
  echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
  echo "Upstream-Name: bot_killer"
  echo "Upstream-Contact: kaiju_killer"
  [ -n "$REPO" ] && echo "Source: $REPO"
  echo
  echo "Files: *"
  echo "Copyright: 2026 kaiju_killer"
  echo "License: MIT or Apache-2.0"
  echo "Comment: Third-party components statically linked into /usr/bin/bot_killer are"
  echo " listed with their licenses in /usr/share/doc/bot-killer/THIRD-PARTY-NOTICES.txt."
  echo
  echo "License: MIT"
  sed -e 's/^$/./' -e 's/^/ /' LICENSE-MIT
  echo
  echo "License: Apache-2.0"
  echo " On Debian systems the full text is in /usr/share/common-licenses/Apache-2.0"
  echo " and in /usr/share/doc/bot-killer/LICENSE-APACHE."
} > "$DOC/copyright"
cat > "$D/DEBIAN/control" <<CTL
Package: bot-killer
Version: $V
Section: utils
Priority: optional
Architecture: amd64
Maintainer: kaiju_killer
Installed-Size: $(du -sk "$D/usr" | cut -f1)
${REPO:+Homepage: $REPO
}Description: Terminal browser for local LLM models
 Lists Ollama, GGUF, GGML and safetensors models installed on this machine,
 shows their specs, and can optionally download models from Ollama or Hugging Face.
CTL
dpkg-deb --root-owner-group --build "$D" "$OUT/bot-killer_${V}_amd64.deb" >/dev/null

# ---- Windows portable
W="bot_killer-$V-windows-x86_64"
mkdir -p "$STAGE/$W"
cp "$WBIN" "$STAGE/$W/"
for f in README.md CHANGELOG.md "${LEGAL[@]}"; do
  name="${f%.md}"; name="${name%.txt}.txt"          # README.txt, LICENSE-MIT.txt, ...
  sed 's/$/\r/' "$f" > "$STAGE/$W/$name"
done
(cd "$STAGE" && zip -qrX "../../$OUT/$W-portable.zip" "$W")

# ---- Windows installer
# Shipped inside a zip: browsers and mail filters often block or flag a bare .exe download.
S="bot_killer-$V-windows-x86_64-setup"
makensis -V2 -DVERSION="$V" -DSRCDIR="$(pwd)/$STAGE/$W" -DOUTFILE="$(pwd)/$STAGE/$S.exe" packaging/installer.nsi
(cd "$STAGE" && zip -qX "../../$OUT/$S.zip" "$S.exe")

# ---- Arch Linux: PKGBUILD (+ .pkg.tar.zst when makepkg is available and we're not root)
SUM=$(sha256sum "$OUT/$P-portable.tar.gz" | cut -d' ' -f1)
sed -e "s/^pkgver=.*/pkgver=$V/" -e "s/^sha256sums=.*/sha256sums=('$SUM')/" \
    -e "s|^url=.*|url=\"${REPO}\"|" packaging/arch/PKGBUILD > "$OUT/PKGBUILD"
[ -z "$REPO" ] && sed -i '/^url=""/d' "$OUT/PKGBUILD"
if command -v makepkg >/dev/null && [ "$(id -u)" != 0 ]; then
  A="$STAGE/arch"; mkdir -p "$A"; cp "$OUT/PKGBUILD" "$OUT/$P-portable.tar.gz" "$A/"
  (cd "$A" && PACKAGER="kaiju_killer" PKGEXT=.pkg.tar.zst makepkg -f --nodeps >/dev/null) && cp "$A"/*.pkg.tar.zst "$OUT/"
fi

(cd "$OUT" && rm -f SHA256SUMS.txt && sha256sum * > SHA256SUMS.txt)
ls -lh "$OUT"
