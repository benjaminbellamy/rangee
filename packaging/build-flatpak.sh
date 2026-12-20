#!/bin/sh
# Builds target/flatpak/rangee.flatpak, a single file that
# "flatpak install" accepts. Needs cargo, flatpak-builder, the GNOME SDK and
# the Rust extension named in the manifest.
set -eu
cd "$(dirname "$0")/.."

work=target/flatpak
mkdir -p "$work"
# The build itself runs without the network: it takes the crates from this
# copy, which cargo completes from crates.io when a crate is missing.
cargo vendor "$work/vendor" > /dev/null

# By default the package repository refuses to write when under 3 % of the
# disk is free, which is tens of gigabytes on a large disk; the package is a
# few megabytes.
[ -d "$work/repo" ] || ostree init --mode=archive-z2 --repo="$work/repo"
ostree --repo="$work/repo" config set core.min-free-space-size 500MB

flatpak-builder --user --force-clean --disable-rofiles-fuse \
    --state-dir="$work/state" --repo="$work/repo" \
    "$work/build" packaging/fr.benjaminbellamy.rangee.yml
# The file says where the GNOME runtime it needs is found, so that
# "flatpak install" fetches it by itself on a computer that lacks it.
flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo \
    "$work/repo" "$work/rangee.flatpak" fr.benjaminbellamy.rangee
