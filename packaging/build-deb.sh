#!/bin/sh
# Builds target/deb/rangee_<version>_<architecture>.deb from a release build.
# Needs cargo, python3, dpkg-deb and dpkg-shlibdeps.
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
architecture=$(dpkg --print-architecture)
work=target/deb
stage=$work/rangee_${version}_${architecture}

cargo build --release -p rangee

install -D -m 755 target/release/rangee "$stage/usr/bin/rangee"
install -D -m 644 rangee/data/fr.benjaminbellamy.rangee.desktop \
    "$stage/usr/share/applications/fr.benjaminbellamy.rangee.desktop"
install -D -m 644 rangee.svg \
    "$stage/usr/share/icons/hicolor/scalable/apps/fr.benjaminbellamy.rangee.svg"
install -D -m 644 rangee/data/fr.benjaminbellamy.rangee.metainfo.xml \
    "$stage/usr/share/metainfo/fr.benjaminbellamy.rangee.metainfo.xml"
install -D -m 644 LICENSE "$stage/usr/share/doc/rangee/copyright"
python3 packaging/third-party-licences.py "$stage/usr/share/doc/rangee/third-party"

# dpkg-shlibdeps reads the libraries the program links to and names the
# packages that provide them; it insists on a debian/control file being there.
mkdir -p "$work/debian"
: > "$work/debian/control"
depends=$(cd "$work" && dpkg-shlibdeps -O "rangee_${version}_${architecture}/usr/bin/rangee" \
    | sed -n 's/^shlibs:Depends=//p')

# The library that reads HEIF photos only suggests the part of it that
# reads those cameras and phones make (HEVC): without it none can be shown.
mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: rangee
Version: $version
Architecture: $architecture
Maintainer: Benjamin Bellamy <benjamin@castopod.org>
Depends: $depends, libheif-plugin-libde265
Recommends: gstreamer1.0-plugins-good, gstreamer1.0-libav
Section: graphics
Priority: optional
Installed-Size: $(du -sk --exclude=DEBIAN "$stage" | cut -f1)
Homepage: https://github.com/benjaminbellamy/rangee
Description: Import, sort, share and back up your photos, on your laptop only
 Rangée copies photos (JPEG and raw) from a memory card, or from any folder,
 to a working drive, checks every copy against its original, and lets you
 browse what the drive holds.
CONTROL

dpkg-deb --build --root-owner-group "$stage" "$work/rangee_${version}_${architecture}.deb"
