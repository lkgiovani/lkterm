#!/usr/bin/env bash
# Makes the packages for Linux from the programs that cargo built:
#
#   dist/lkterm-<version>-linux-x64.tar.gz   any distribution
#   dist/lkterm_<version>_amd64.deb          Debian, Ubuntu
#
# The package for Arch comes from the .tar.gz file. See PKGBUILD.
#
# Usage: cargo build --release --workspace && packaging/linux/build.sh
#
# The programs need the glibc of the machine that built them, or a newer
# one. So a release is built on an old Ubuntu. See package.yml.
#
# It needs curl and xz for the font, and dpkg-deb.
set -euo pipefail

cd "$(dirname "$0")/../.."

programs="${PROGRAMS:-target/release}"
# The first version in the file is the one of [workspace.package].
version=$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)

# lkterm is made for this font, and Debian has no package with it. Its
# license, the SIL Open Font License, lets another program bring it.
font_url=https://github.com/ryanoasis/nerd-fonts/releases/download/v3.5.1/FiraCode.tar.xz
font_sha256=68e3bd6164864b8b514605bc34e3a87ac401c8c48682fcce6478c70263340207

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p dist

# The files, as they go below /usr or ~/.local.
name="lkterm-$version-linux-x64"
tree="$work/$name"
install -Dm755 "$programs/lkterm" "$tree/bin/lkterm"
install -Dm755 "$programs/lk" "$tree/bin/lk"
install -Dm644 packaging/linux/lkterm.desktop "$tree/share/applications/lkterm.desktop"
install -Dm644 assets/icon.png "$tree/share/icons/hicolor/512x512/apps/lkterm.png"
install -Dm644 assets/icon.svg "$tree/share/icons/hicolor/scalable/apps/lkterm.svg"
install -Dm644 LICENSE "$tree/share/licenses/lkterm/LICENSE"
mkdir "$work/font"
curl --proto '=https' --fail --silent --show-error --location --output "$work/font.tar.xz" "$font_url"
echo "$font_sha256  $work/font.tar.xz" | sha256sum --check --quiet
tar -C "$work/font" -xf "$work/font.tar.xz"
for weight in Regular Bold; do
  install -Dm644 "$work/font/FiraCodeNerdFont-$weight.ttf" "$tree/share/fonts/lkterm/FiraCodeNerdFont-$weight.ttf"
done
install -Dm644 "$work/font/LICENSE" "$tree/share/licenses/lkterm/FiraCode-OFL"
tar -C "$work" --owner=0 --group=0 -czf "dist/$name.tar.gz" "$name"

# The .deb file.
root="$work/deb"
mkdir -p "$root/DEBIAN" "$root/usr"
cp -r "$tree/bin" "$tree/share" "$root/usr/"
# Debian has its own place for the license.
rm -r "$root/usr/share/licenses"
mkdir -p "$root/usr/share/doc/lkterm"
{
  echo "lkterm: https://github.com/lkgiovani/lkterm"
  echo
  cat LICENSE
  echo
  echo "FiraCode Nerd Font, in /usr/share/fonts/lkterm: https://github.com/ryanoasis/nerd-fonts"
  echo
  cat "$work/font/LICENSE"
} >"$root/usr/share/doc/lkterm/copyright"
chmod 644 "$root/usr/share/doc/lkterm/copyright"

# The newest glibc that the programs ask for.
glibc=$(grep -ahoE 'GLIBC_[0-9]+\.[0-9]+' "$programs/lkterm" "$programs/lk" | cut -d_ -f2 | sort -Vu | tail -n 1)
# lkterm opens the libraries of X11 and of Wayland while it runs, so no tool
# finds them in the program.
cat >"$root/DEBIAN/control" <<EOF
Package: lkterm
Version: $version
Architecture: amd64
Maintainer: lkgiovani <lkgiovani@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0
Recommends: xdg-utils
Section: x11
Priority: optional
Homepage: https://github.com/lkgiovani/lkterm
Description: terminal with tabs in a tree
 A tab opens child tabs, and the lk command lets a program control the
 other tabs of the window.
 .
 The package brings the font FiraCode Nerd Font.
EOF
dpkg-deb --root-owner-group -Zxz --build "$root" "dist/lkterm_${version}_amd64.deb" >/dev/null

ls -l dist
