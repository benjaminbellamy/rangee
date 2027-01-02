#!/usr/bin/env python3
"""Writes the towns and the countries rangée names places with, without the
internet: rangee-core/places/towns.tsv.gz and countries.tsv. To be run by
hand, after packaging/world-map.py, when they have to be newer:

    packaging/towns.py <cities1000.zip> <detailed map>

cities1000.zip, the towns of more than 1,000 people, comes from
https://download.geonames.org/export/dump/, under CC BY 4.0. The names in
the languages of rangée are those of OpenStreetMap, read in the detailed map
of the world. Those of the countries it lacks come from the Unicode CLDR,
which node carries.

A line of towns: latitude and longitude in ten-thousandths of a degree,
population, code of the country, then the name in each language; an empty
one is the same as the first. Towns go from the south to the north."""

import collections
import gzip
import json
import math
import pathlib
import struct
import subprocess
import sys
import unicodedata
import zipfile

sys.dont_write_bytecode = True
import importlib

tiles = importlib.import_module("world-map")
LANGUAGES = tiles.LANGUAGES
OUT = pathlib.Path(__file__).parent.parent / "rangee-core/places"
# What GeoNames lists beside towns: their parts, and those that are no more.
NOT_TOWNS = {"PPLX", "PPLH", "PPLQ", "PPLW", "PPLG", "PPLCH"}
# A town of the map this near one of the list, with one of its names, is it.
SAME_KM = 20
# Their long names are those of a list, such as "Hong Kong SAR China".
SHORT = ["HK", "MM", "MO", "PS"]


def bare(name):
    parts = unicodedata.normalize("NFD", name.casefold())
    return "".join(letter for letter in parts if letter.isalnum())


def latin(name):
    return all("LATIN" in unicodedata.name(letter, "") for letter in name if letter.isalpha())


def km(one, other):
    north = (one[0] - other[0]) * 111.2
    east = (one[1] - other[1]) * 111.2 * math.cos(math.radians(one[0]))
    return math.hypot(north, east)


def named_on_the_map(world):
    """The towns of the map, each with its position and its names, and the
    names of the countries."""
    data = pathlib.Path(world).read_bytes()
    count = tiles.first(data[0] + 1)
    towns, countries, at = {}, {}, 0
    for level in range(data[0] + 1):
        for y in range(1 << level):
            for x in range(1 << level):
                start, length = struct.unpack_from("<II", data, 1 + 8 * at)
                at += 1
                start += 1 + 8 * count
                for said, place in places(gzip.decompress(data[start : start + length])):
                    side = 1 << level
                    longitude = (x + place[0]) / side * 360 - 180
                    latitude = math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * (y + place[1]) / side))))
                    if said.get("kind") == "locality":
                        # The closest level, which comes last, is the most exact.
                        towns[said["name"], round(latitude), round(longitude)] = ((latitude, longitude), said)
                    elif said.get("kind") == "country":
                        countries[bare(said.get("name:en", said["name"]))] = said
    return list(towns.values()), countries


def places(tile):
    """What is said of each place of a tile, and where in it, from 0 to 1."""
    for _, layer in tiles.fields(tile):
        parts = collections.defaultdict(list)
        for field, value in tiles.fields(layer):
            parts[field].append(value)
        if parts[1] != [b"places"]:
            continue
        keys = [key.decode() for key in parts[3]]
        values = [dict(tiles.fields(value)).get(1, b"") for value in parts[4]]
        values = [value.decode() if isinstance(value, bytes) else "" for value in values]
        for shape in parts[2]:
            shape = dict(tiles.fields(shape))
            pairs = tiles.numbers(shape.get(2, b""))
            _, x, y = tiles.numbers(shape[4])[:3]
            at = [(part >> 1 ^ -(part & 1)) / parts[5][0] for part in (x, y)]
            said = {keys[key]: values[value] for key, value in zip(pairs[::2], pairs[1::2])}
            if said.get("name"):
                yield said, at


def in_languages(said, otherwise):
    """The names the map gives, one for each language."""
    local = said["name"] if latin(said["name"]) else otherwise
    return [said.get(f"name:{language}") or local for language in LANGUAGES]


def line(start, names):
    return "\t".join([*start, names[0], *("" if name == names[0] else name for name in names[1:])])


def main():
    with zipfile.ZipFile(sys.argv[1]) as packed:
        rows = [row.split("\t") for row in packed.read("cities1000.txt").decode().splitlines()]
    rows = [row for row in rows if row[7] not in NOT_TOWNS]
    # Where a town has its parts beside it, under the same four divisions of
    # the country, only the largest is the town.
    largest = collections.Counter()
    for row in rows:
        if row[13]:
            largest[row[8], *row[10:14]] = max(largest[row[8], *row[10:14]], int(row[14]))
    rows = [row for row in rows if not row[13] or int(row[14]) == largest[row[8], *row[10:14]]]

    on_map, countries = named_on_the_map(sys.argv[2])
    near = collections.defaultdict(list)
    for position, said in on_map:
        near[round(position[0]), round(position[1])].append((position, said))
    written, translated = [], 0
    for row in rows:
        position = float(row[4]), float(row[5])
        known = {bare(name) for name in [row[1], row[2], *row[3].split(",")]}
        found = [
            (km(position, other), said)
            for south in (-1, 0, 1)
            for west in (-1, 0, 1)
            for other, said in near[round(position[0]) + south, round(position[1]) + west]
            if {bare(said["name"]), bare(said.get("name:en", said["name"]))} & known
        ]
        names = [row[1]] * len(LANGUAGES)
        if found:
            distance, said = min(found, key=lambda one: one[0])
            if distance < SAME_KM:
                names = in_languages(said, row[1])
                translated += 1
        start = [round(position[0] * 10000), round(position[1] * 10000), int(row[14]), row[8]]
        written.append((start, names))
    written.sort()
    OUT.mkdir(exist_ok=True)
    text = "".join(line(map(str, start), names) + "\n" for start, names in written)
    (OUT / "towns.tsv.gz").write_bytes(gzip.compress(text.encode(), 9, mtime=0))

    codes = sorted({row[8] for row in rows})
    asked = (
        "const [l, c, short] = JSON.parse(process.argv[1]); console.log(JSON.stringify(c.map("
        "code => l.map(one => new Intl.DisplayNames(one, {type: 'region', "
        "style: short.includes(code) ? 'short' : 'long'}).of(code)))))"
    )
    answer = subprocess.run(
        ["node", "-e", asked, json.dumps([LANGUAGES, codes, SHORT])], capture_output=True, text=True, check=True
    )
    lines = []
    for code, names in zip(codes, json.loads(answer.stdout)):
        said = countries.get(bare(names[0]))
        lines.append(line([code], in_languages(said, names[0]) if said else names))
        if not said:
            print("not on the map under this name:", names[0])
    (OUT / "countries.tsv").write_text("\n".join(lines) + "\n", encoding="utf-8")
    size = (OUT / "towns.tsv.gz").stat().st_size / 1e6
    print(f"{len(rows)} towns, {translated} named by the map, {len(codes)} countries, {size:.1f} MB")


main()
