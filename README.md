
# rangée

![rangée](rangee.svg)

> rangée \\ʁɑ̃.ʒe\\  
> French. Feminine singular past participle of *ranger* (arrange things in a specific order).  
> 1. Arranged in rows.  
> 2. Ordered.  
> 3. Characterized by temperance.

Copy, verify, find.

Rangée copies photos (JPEG, HEIF and raw) and videos from a memory card, a
folder, a phone or a camera to a working drive, checks every copy against
its original, and lets you browse what the drive holds.

It is at an early stage: version 0.1.0, developed and tested on Linux only.

## What it does

- Imports from a memory card, a folder, or a phone or camera plugged by
  USB, and verifies every copy by checksum.
- Shows what is left to import as one line per event: what was taken at
  one place, even past midnight.
- Files photos by date and album on a working drive, each folder standing
  alone with its own database and checksums.
- Browses by folder, album, date, place, keyword, person, camera and lens,
  with a map and a search field.
- Marks videos, plays them, and finds or hides them.
- Rates photos, groups those that look alike, finds faces and writes
  captions, all on this computer.
- Compares photos side by side, and throws away in two steps.
- Opens photos in darktable and other programs, and reads and writes XMP
  files.
- Publishes chosen photos to an Immich server.
- Verifies the drive and reports on its health.

The interface is in English, French, Spanish, German, Italian and Dutch.

## Documentation

[docs/en/rangee.md](docs/en/rangee.md) explains what Rangée is for, a
typical workflow, every feature, how photos are filed on the drive, what
goes over the network, and what works in which package.

It is also written in [German](docs/de/rangee.md),
[Spanish](docs/es/rangee.md), [French](docs/fr/rangee.md),
[Italian](docs/it/rangee.md) and [Dutch](docs/nl/rangee.md), and the
application shows the one of its language. `docs/draw-diagrams.py` draws
the diagrams of each language.

## Build and run

Requirements:

- Rust with Cargo, edition 2024.
- The development files of GTK 4 (4.22 or later), libadwaita (1.6 or
  later) and libshumate (`libshumate-dev` on Debian and Ubuntu).
- The development files of libgphoto2 (`libgphoto2-dev`), to import from
  phones and cameras by USB, and libclang with its own headers, which the
  build uses to read them (on Ubuntu, `libclang-common-21-dev` was missing).
- `msgfmt`, from gettext, which compiles the translations.
- The development files of libheif, 1.20 or later (`libheif-dev`), to read
  HEIF photos. With the plugin `libheif-plugin-jpegdec` installed, the small
  pictures of HEIF photos from a camera are made much faster.

```
cargo run --release -p rangee
```

Options, mostly useful for trying Rangée without touching a real drive:

```
rangee [--card FOLDER]... [--library FOLDER]... [--go PLACE]
```

- `--card FOLDER` treats a folder (which must contain `DCIM`) as a memory
  card.
- `--library FOLDER` treats a folder as a working drive.
- `--go PLACE` opens on a place, written as in the bookmarks file.

## Packages

Two scripts build packages from the source tree, under `target/`:

```
packaging/build-deb.sh        # target/deb/rangee_0.1.0_amd64.deb
packaging/build-flatpak.sh    # target/flatpak/rangee.flatpak
```

To install one:

```
sudo apt install ./target/deb/rangee_0.1.0_amd64.deb
flatpak install --user target/flatpak/rangee.flatpak
```

Both fetch by themselves what Rangée needs and the computer lacks: the
`.deb` names the system libraries it uses (GTK, libadwaita, the map library,
the HEIF library and its HEVC reader), and the Flatpak file says where the
GNOME runtime is found (Flathub). The face models and all the Rust code are
inside the program. The `.deb` is built against the libraries of the
computer that builds it, and installs on that system or a newer one.

The Flatpak build needs `flatpak-builder`, the GNOME 50 SDK and its Rust
extension. The first time, it downloads the crates, and the sources of the
map library (libshumate) and of protobuf-c, which the GNOME runtime lacks. What the Flatpak cannot
do is listed under "What works where".

## Tests

```
cargo test
```

The tests of the face finder need three portraits that are not in the
repository, because they show real people. Without them the tests of
`rangee-core` do not build. They go in `rangee-core/tests/faces/`, as JPEG
files 1920 pixels wide:

- `DSCF3792.jpg`: two faces, the larger one blurred by movement with the
  eyes down, the other one sharp and on the left.
- `DSCF3822.jpg`: one person alone, sharp, looking at the camera.
- `DSCF3851.jpg`: the same person on the left, smiling more, with another
  person.

The tests hold numbers measured on the original pictures (where the face
is, how wide), so other portraits need these numbers changed.

## Code

- `rangee-core`: scanning, copying, hashing, databases and verification. It
  does not depend on GTK.
- `rangee`: the GTK 4 and libadwaita application.

## Licence

Rangée is free software, licensed under the GNU General Public License,
version 3 or (at your option) any later version. See [LICENSE](LICENSE).

What is compiled into the program is under licences that allow it: the Rust
packages (MIT, Apache 2.0, BSD, ISC, Zlib, Unicode and the like; LGPL 2.1
for `gphoto2`, which that licence lets a GPL program hold) and the
face models (Apache 2.0). Apache 2.0 goes with version 3 of the GPL, not
with version 2. The system libraries it uses are under the LGPL (GTK,
libadwaita, libshumate, libheif, libde265, libgphoto2), BSD (protobuf-c) or in the
public domain (SQLite). The packages carry the licence texts of all that is
compiled in, gathered by `packaging/third-party-licences.py`: under
`/usr/share/doc/rangee/third-party` for the `.deb`, under
`share/licenses/rangee/third-party` in the Flatpak.
