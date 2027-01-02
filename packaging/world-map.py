#!/usr/bin/env python3
"""Writes the maps of the world rangée draws without the internet. To be run
by hand when they have to be newer:

    packaging/world-map.py <address of a build of Protomaps> <folder> 5 rangee/data/world.map
    packaging/world-map.py <address of a build of Protomaps> <folder> 7 <file>

The first map, rough, comes with the program. The second, detailed, is
downloaded by those who want it: never put it in git. What is printed then
goes in `map.json`, beside the file on the server.

The builds are listed on https://maps.protomaps.com/builds/. Their data is
that of OpenStreetMap, under the ODbL. What is downloaded is kept in
`folder`. Only what rangée draws is kept of it: no building, no shop, and
the names in the languages of rangée only.

A map: one byte, the closest level; then for each tile, from level 0 and
row by row, where it begins and how long it is, as two numbers of 32 bits,
little-endian; then the tiles, as Mapbox Vector Tiles packed by gzip. Tiles
that are the same, such as the open sea, are there once."""

import gzip
import hashlib
import json
import pathlib
import struct
import sys
import urllib.request

LANGUAGES = ("en", "fr", "de", "es", "it", "nl")
NAMES = {"name"} | {f"name:{language}" for language in LANGUAGES}
# What rangée draws: the layers, and what it must know of their shapes.
LAYERS = {
    "earth": set(),
    "landcover": {"kind"},
    "water": {"kind"} | NAMES,
    "roads": {"kind"},
    "boundaries": {"kind"},
    "places": {"kind", "population_rank"} | NAMES,
}


def number(data, at):
    """The number of variable length at `at`, and where the next thing is."""
    value = shift = 0
    while True:
        byte = data[at]
        at += 1
        value |= (byte & 127) << shift
        shift += 7
        if byte < 128:
            return value, at


def numbers(data):
    at, all_of_them = 0, []
    while at < len(data):
        value, at = number(data, at)
        all_of_them.append(value)
    return all_of_them


def written(value):
    out = bytearray()
    while value > 127:
        out.append(value & 127 | 128)
        value >>= 7
    out.append(value)
    return bytes(out)


def fields(data):
    """The fields of a message of Protocol Buffers; tiles only have numbers
    and blocks where we look."""
    at = 0
    while at < len(data):
        key, at = number(data, at)
        if key & 7 == 0:
            value, at = number(data, at)
        elif key & 7 == 2:
            length, at = number(data, at)
            value = data[at : at + length]
            at += length
        else:
            raise ValueError(f"unexpected field {key}")
        yield key >> 3, value


def block(field, data):
    return written(field << 3 | 2) + written(len(data)) + data


def plain(field, value):
    return written(field << 3) + written(value)


def trimmed(tile):
    """The tile with only what rangée draws."""
    out = b""
    for _, layer in fields(tile):
        name, shapes, keys, values, rest = None, [], [], [], b""
        for field, value in fields(layer):
            if field == 1:
                name = value.decode()
            elif field == 2:
                shapes.append(value)
            elif field == 3:
                keys.append(value.decode())
            elif field == 4:
                values.append(value)
            else:
                rest += plain(field, value)
        if name not in LAYERS:
            continue
        kept_keys, kept_values, kept_shapes = {}, {}, b""
        for shape in shapes:
            tags, drawn = b"", b""
            for field, value in fields(shape):
                if field == 2:
                    pairs = numbers(value)
                    for key, said in zip(pairs[::2], pairs[1::2]):
                        if keys[key] in LAYERS[name]:
                            tags += written(kept_keys.setdefault(keys[key], len(kept_keys)))
                            tags += written(kept_values.setdefault(values[said], len(kept_values)))
                elif field == 3:
                    drawn += plain(3, value)
                elif field == 4:
                    drawn += block(4, value)
            kept_shapes += block(2, (block(2, tags) if tags else b"") + drawn)
        out += block(
            3,
            block(1, name.encode())
            + kept_shapes
            + b"".join(block(3, key.encode()) for key in kept_keys)
            + b"".join(block(4, value) for value in kept_values)
            + rest,
        )
    return out


def first(level):
    """How many tiles the levels before this one have."""
    return (4**level - 1) // 3


def index(tile):
    """Where our file holds a tile, from its number in the build, which
    follows a Hilbert curve."""
    level = 0
    while first(level + 1) <= tile:
        level += 1
    left, x, y, side = tile - first(level), 0, 0, 1
    while side < 1 << level:
        right = left // 2 & 1
        down = (left ^ right) & 1
        if not down:
            if right:
                x, y = side - 1 - x, side - 1 - y
            x, y = y, x
        x += side * right
        y += side * down
        left //= 4
        side *= 2
    return first(level) + (y << level) + x


class Build:
    """A build of Protomaps, in the PMTiles format, version 3."""

    def __init__(self, address, folder, closest):
        self.address, self.folder, self.closest = address, pathlib.Path(folder), closest
        header = self.read(0, 127)
        if header[:8] != b"PMTiles\x03" or header[97:100] != b"\x02\x02\x01":
            sys.exit("not vector tiles packed by gzip, in PMTiles 3")
        root, length, _, _, self.leaves, _, self.data, _ = struct.unpack("<8Q", header[8:72])
        self.entries = list(self.tiles(root, length))

    def read(self, start, length):
        kept = self.folder / f"{pathlib.PurePath(self.address).stem}-{start}-{length}"
        if not kept.exists():
            request = urllib.request.Request(
                self.address,
                headers={
                    "Range": f"bytes={start}-{start + length - 1}",
                    # The stock name of the library is refused.
                    "User-Agent": "world-map.py",
                },
            )
            with urllib.request.urlopen(request) as answer:
                data = answer.read()
            if len(data) != length:
                sys.exit(f"{len(data)} bytes came instead of {length}")
            kept.write_bytes(data)
        return kept.read_bytes()

    def tiles(self, start, length):
        """Number, how many in a row, offset and length of the tiles of a
        directory, up to the closest level."""
        data = gzip.decompress(self.read(start, length))
        count, at = number(data, 0)
        columns = []
        for _ in range(4):
            column = []
            for _ in range(count):
                value, at = number(data, at)
                column.append(value)
            columns.append(column)
        tile = offset = 0
        for step, (gap, row, size, place) in enumerate(zip(*columns)):
            tile += gap
            offset = offset + columns[2][step - 1] if place == 0 and step else place - 1
            if tile >= first(self.closest + 1):
                return
            if row == 0:
                yield from self.tiles(self.leaves + offset, size)
            else:
                yield tile, row, offset, size


def main():
    address, folder, closest, to = sys.argv[1:]
    closest, to = int(closest), pathlib.Path(to)
    build = Build(address, folder, closest)
    # The build holds its tiles from the widest level to the closest.
    data = build.read(build.data, max(offset + size for _, _, offset, size in build.entries))
    places = [(0, 0)] * first(closest + 1)
    tiles, same = bytearray(), {}
    for tile, row, offset, size in build.entries:
        packed = gzip.compress(trimmed(gzip.decompress(data[offset : offset + size])), 9, mtime=0)
        if packed not in same:
            same[packed] = (len(tiles), len(packed))
            tiles += packed
        for one in range(tile, min(tile + row, len(places))):
            places[index(one)] = same[packed]
    table = b"".join(struct.pack("<II", *place) for place in places)
    world = bytes([closest]) + table + tiles
    to.write_bytes(world)
    told = {"file": to.name, "size": len(world), "sha256": hashlib.sha256(world).hexdigest()}
    print(json.dumps(told))


if __name__ == "__main__":
    main()
