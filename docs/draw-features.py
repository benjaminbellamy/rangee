#!/usr/bin/env python3
"""Draws the cloud of the features of rangée as an SVG file.

    docs/draw-features.py LANGUAGE

writes docs/LANGUAGE/features.svg, and for "en" the copy the website shows.
For a language other than "en", docs/LANGUAGE/diagrams.json gives each
feature its translation; with "texts" in place of a language, the English
ones are listed, one a line. The words are drawn as shapes, in the font of the
application: they look the same everywhere, and do not overlap. Needs Pango
and cairo, with their Python bindings.
"""
import html
import json
import math
import os
import pathlib
import sys
import tempfile

HERE = pathlib.Path(__file__).parent
FONTS = HERE.parent / "rangee" / "data" / "fonts"
# Pango is to find the fonts of the application, which are not installed.
settings = tempfile.NamedTemporaryFile("w", suffix=".conf")
settings.write(f"<fontconfig><dir>{FONTS.resolve()}</dir><cachedir>{tempfile.gettempdir()}</cachedir></fontconfig>")
settings.flush()
os.environ["FONTCONFIG_FILE"] = settings.name

import cairo  # noqa: E402
import gi  # noqa: E402

gi.require_version("Pango", "1.0")
gi.require_version("PangoCairo", "1.0")
from gi.repository import Pango, PangoCairo  # noqa: E402

language = sys.argv[1]
said = {} if language in ("en", "texts") else json.loads((HERE / language / "diagrams.json").read_text(encoding="utf-8"))
TITLE = "All that rangée does"

# Each colour, and what it becomes on a dark page.
DARK = {"#0073e5": "#62a0ea", "#c2410c": "#f0793a", "#7764d8": "#b0a4f5", "#308280": "#5fb8b5", "#4b8501": "#8fc74a", "#c88800": "#e5b040", "#1f2328": "#e8eaed"}
BLUE, ORANGE, PURPLE, TEAL, GREEN, YELLOW, INK = DARK
# The features by family, from the largest words to the smallest.
FEATURES = {
    # Its own name, in the middle.
    INK: (["rangée"], [], []),
    # Bringing photos in, and keeping them.
    BLUE: (["Import"], ["Verified copies", "Raw files", "Videos", "Albums"], ["Phones and cameras", "Memory cards", "Checksums", "Several libraries", "Health of disks", "Speed test"]),
    # Sorting and annotating.
    ORANGE: (["Sort"], ["Hearts", "Look-alikes", "Compare", "Two-step trash"], ["Colour labels", "Titles and captions", "Anamorphic lenses", "Wrong lens", "darktable", "XMP files", "Undo"]),
    # What is worked out.
    PURPLE: ([], ["Local AI", "Faces", "Quality", "Text in photos", "Ollama"], ["Smiles", "Open eyes", "Automatic rating", "Written captions", "Scripts in Lua", "AI assistant (MCP)"]),
    # Finding and looking.
    TEAL: (["Search"], ["Memories", "Map", "Slideshow", "Keywords"], ["Timeline", "People", "Places", "Filters", "Cameras and lenses", "Keyword cloud", "Full screen", "Mosaic"]),
    # Showing to others.
    GREEN: (["Share"], ["Web page", "Immich", "Pixelfed"], ["Licence", "Text on the photo", "Watermark", "Copy to the clipboard"]),
    # Losing nothing.
    YELLOW: (["Backup"], ["3-2-1 rule", "Encryption", "Synced copies"], ["Your S3", "SFTP, FTPS, FTP", "NAS", "Restore", "Real cost", "Messages"]),
}
SIZES = [("Montserrat Black", 58), ("Montserrat SemiBold", 28), ("Montserrat SemiBold", 17)]
GAP = 7

if language == "texts":
    print(TITLE, *(word for family in FEATURES.values() for size in family for word in size), sep="\n")
    sys.exit()

context = cairo.Context(cairo.RecordingSurface(cairo.CONTENT_ALPHA, None))


def shape(word, font, size):
    """The outline of a word, and the box it fills."""
    layout = PangoCairo.create_layout(context)
    description = Pango.FontDescription(font)
    description.set_absolute_size(size * Pango.SCALE)
    layout.set_font_description(description)
    layout.set_text(word, -1)
    context.new_path()
    PangoCairo.layout_path(context, layout)
    return context.copy_path(), context.path_extents()


def written(path, dx, dy):
    letters = {cairo.PATH_MOVE_TO: "M", cairo.PATH_LINE_TO: "L", cairo.PATH_CURVE_TO: "C", cairo.PATH_CLOSE_PATH: "Z"}
    return "".join(letters[kind] + " ".join(f"{value + (dy if at % 2 else dx):.1f}" for at, value in enumerate(points)) for kind, points in path)


words = [(word if language == "en" else said[word], colour, size)
         for size in range(3) for at in range(9) for colour, family in FEATURES.items() for word in family[size][at:at + 1]]
placed = []
drawn = []
for number, (word, colour, size) in enumerate(words):
    path, (left, top, right, bottom) = shape(word, *SIZES[size])
    wide, tall = right - left, bottom - top
    # Along a flat spiral, from the middle to the first free place.
    for step in range(60000):
        turn = step * 0.05 + number * 2.4
        away = step * 0.02
        x, y = away * 2.1 * math.cos(turn) - wide / 2, away * math.sin(turn) - tall / 2
        box = (x - GAP, y - GAP, x + wide + GAP, y + tall + GAP)
        if all(box[2] <= other[0] or other[2] <= box[0] or box[3] <= other[1] or other[3] <= box[1] for other in placed):
            break
    else:
        sys.exit(f"no room for {word}")
    placed.append((x, y, x + wide, y + tall))
    drawn.append((word, colour, path, x - left, y - top))

least = [min(box[side] for box in placed) for side in (0, 1)]
most = [max(box[side] for box in placed) for side in (2, 3)]
width, height = (math.ceil(most[side] - least[side] + 20) for side in (0, 1))
dark = "".join(f'[fill="{a}"] {{ fill: {b}; }}\n' for a, b in DARK.items())
title = html.escape(TITLE if language == "en" else said[TITLE])
svg = (f'<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">\n'
       f"  <title>{title}</title>\n  <style>\n@media (prefers-color-scheme: dark) {{\n{dark}}}\n  </style>\n")
for word, colour, path, dx, dy in drawn:
    svg += f'  <path fill="{colour}" d="{written(path, dx - least[0] + 10, dy - least[1] + 10)}"><title>{html.escape(word)}</title></path>\n'
svg += "</svg>\n"
(HERE / language / "features.svg").write_text(svg, encoding="utf-8")
if language == "en":
    # The website holds its own copy: nothing else of the project is served.
    (HERE.parent / "website" / "features.svg").write_text(svg, encoding="utf-8")
