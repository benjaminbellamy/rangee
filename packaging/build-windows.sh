#!/bin/sh
# Builds target/windows-app/rangee, a folder that runs on a Windows where
# nothing was installed. Runs in the UCRT64 terminal of MSYS2, with the
# packages .github/workflows/windows.yml lists.
set -eu
cd "$(dirname "$0")/.."

from=$MINGW_PREFIX
stage=target/windows-app/rangee
work=target/windows-work

cargo build --locked --release -p rangee

rm -rf "$stage"
mkdir -p "$stage/bin" "$stage/lib" "$stage/share" "$work"
cp target/release/rangee.exe "$stage/bin/"
windres --include-dir packaging/windows packaging/windows/rangee.rc -o $work/icon.o
gcc -O2 -s -municode -mwindows packaging/windows/launcher.c $work/icon.o \
    -o "$stage/rangee.exe"

# GLib runs these: one makes a second rangée open the window of the first,
# the others start the programs of the computer.
cp "$from/bin/gdbus.exe" "$from/bin/gspawn-win64-helper.exe" \
    "$from/bin/gspawn-win64-helper-console.exe" "$stage/bin/"

# What films, music and sounds need.
mkdir -p "$stage/lib/gstreamer-1.0"
for plugin in app audioconvert audiofx audioparsers audioresample autodetect \
    avi coreelements directsound id3demux id3tag isomp4 libav matroska mpg123 \
    ogg opengl opus playback typefindfunctions videoconvertscale \
    videofilter videoparsersbad volume vorbis wavparse; do
    cp "$from/lib/gstreamer-1.0/libgst$plugin.dll" "$stage/lib/gstreamer-1.0/"
done
mkdir -p "$stage/libexec/gstreamer-1.0"
cp "$from/libexec/gstreamer-1.0/gst-plugin-scanner.exe" "$stage/libexec/gstreamer-1.0/"
cp -r "$from/lib/gdk-pixbuf-2.0" "$stage/lib/"
find "$stage/lib" -name '*.a' -delete

# The libraries all of these ask for, and those that they ask for in turn.
find "$stage" -name '*.exe' -o -name '*.dll' | while read -r file; do
    ldd "$file"
done | sed -n "s|.*=> \($from/bin/.*\) (0x.*|\1|p" | sort -u > $work/libraries
while read -r library; do cp "$library" "$stage/bin/"; done < $work/libraries

mkdir -p "$stage/share/glib-2.0/schemas" "$stage/share/icons"
cp "$from/share/glib-2.0/schemas/gschemas.compiled" "$stage/share/glib-2.0/schemas/"
cp -r "$from/share/icons/Adwaita" "$from/share/icons/hicolor" "$stage/share/icons/"
cp -r "$from/share/gtksourceview-5" "$stage/share/"
install -D -m 644 rangee.svg \
    "$stage/share/icons/hicolor/scalable/apps/fr.benjaminbellamy.rangee.svg"
# The words of the libraries, in the languages of rangée.
for language in fr de es it nl; do
    for domain in glib20 gtk40 libadwaita gtksourceview-5; do
        words=share/locale/$language/LC_MESSAGES/$domain.mo
        if [ -f "$from/$words" ]; then install -D -m 644 "$from/$words" "$stage/$words"; fi
    done
done

# Every licence, of what is copied above and of what rangée is compiled from.
cp LICENSE "$stage/LICENSE.txt"
PYTHONUTF8=1 python3 packaging/third-party-licences.py "$stage/share/licenses/rust"
pacman -Qqo $(cat $work/libraries) "$from/bin/gdbus.exe" \
    "$from/lib/gstreamer-1.0/libgstlibav.dll" "$from/lib/gstreamer-1.0/libgstplayback.dll" \
    "$from/lib/gstreamer-1.0/libgstisomp4.dll" "$from/share/icons/Adwaita/index.theme" \
    | sort -u > $work/packages
{
    echo "The libraries beside rangée are those of MSYS2. Their sources and"
    echo "how each was built: https://packages.msys2.org"
    echo
    while read -r package; do
        pacman -Qi "$package" | sed -n 's/^\(Name\|Version\|Licenses\|URL\) *: /\1: /p'
        echo
    done < $work/packages
} > "$stage/share/licenses/LIBRARIES.txt"
while read -r package; do
    pacman -Qql "$package" | grep "^$from/share/licenses/.*[^/]$" || true
done < $work/packages | while read -r licence; do
    install -D -m 644 "$licence" "$stage/${licence#"$from"/}"
done

du -sh "$stage"
