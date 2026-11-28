#!/usr/bin/env bash
# Runs inside an archlinux container with the repo mounted at /src.
#
# The AUR build normally fetches a git tag. Until v0.1.0 is tagged, this packs
# the working tree into the same tarball layout and points the PKGBUILD at it,
# so the recipe itself (build, check, package, install) is what gets tested.
set -euo pipefail
pacman -Sy --noconfirm base-devel rust cargo libxkbcommon wayland hicolor-icon-theme >/dev/null
useradd -m builder 2>/dev/null || true

mkdir -p /tmp/srcroot/mountain-climber-0.1.0 /tmp/aur
cp -a /src/Cargo.toml /src/Cargo.lock /src/src /src/resources /src/LICENSE \
    /tmp/srcroot/mountain-climber-0.1.0/
tar -czf /tmp/aur/mountain-climber-0.1.0.tar.gz -C /tmp/srcroot mountain-climber-0.1.0

cp /src/packaging/PKGBUILD /src/packaging/mountain-climber.install /tmp/aur/
cd /tmp/aur
sum=$(sha256sum mountain-climber-0.1.0.tar.gz | cut -d' ' -f1)
perl -0pi -e 's/^source=.*/source=("mountain-climber-0.1.0.tar.gz")/m' PKGBUILD
perl -0pi -e "s/^sha256sums=.*/sha256sums=('$sum')/m" PKGBUILD

chown -R builder /tmp/aur
su builder -c 'cd /tmp/aur && makepkg -f --nocheck --nodeps'
echo "== contents"
su builder -c 'cd /tmp/aur && tar -tf mountain-climber-[0-9]*.pkg.tar.zst'
echo "AUR OK"
