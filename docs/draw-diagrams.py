#!/usr/bin/env python3
"""Draws the diagrams of the documentation as SVG files.

    docs/draw-diagrams.py LANGUAGE

writes the six pictures in docs/LANGUAGE. For a language other than "en",
docs/LANGUAGE/diagrams.json gives each English text its translation; a text
it lacks is an error. The pictures have no background, and colours of their
own on a dark page. With "texts" in place of a language, the English texts
are listed, one a line.
"""
import html
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).parent
language = sys.argv[1]
out = HERE / language
said = None if language in ("en", "texts") else json.loads((out / "diagrams.json").read_text(encoding="utf-8"))
texts = []


def tr(text):
    texts.append(text)
    return text if said is None else said[text]


INK, LINE, FILL, SOFT, ACC = "#1f2328", "#57606a", "#f3f4f6", "#ffffff", "#c2410c"
# What each colour becomes on a dark page. Text that is white stays so: it is
# written on red. rangée reads this style too, whose media rule must keep its
# first and its last line to itself.
DARK = {INK: "#e8eaed", LINE: "#a9b1ba", FILL: "#35383d", ACC: "#f0793a", "#0073e5": "#62a0ea", "#308280": "#5fb8b5", "#4b8501": "#8fc74a", "#7764d8": "#b0a4f5", "#c88800": "#e5b040"}
STYLE = ("  <style>\n@media (prefers-color-scheme: dark) {\n"
         + "".join(f'[fill="{a}"] {{ fill: {b}; }}\n[stroke="{a}"] {{ stroke: {b}; }}\n' for a, b in DARK.items())
         + f'rect[fill="{SOFT}"] {{ fill: #1f2125; }}\n'
         + "}\n  </style>\n")
HEAD = ('<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" '
        'font-family="sans-serif" font-size="14">\n  <title>{t}</title>\n'
        '  <defs><marker id="tip" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">'
        '<path d="M0 0L10 5L0 10z" fill="%s"/></marker></defs>\n' % LINE)
class D:
    def __init__(s, w, h, t): s.w, s.h, s.t, s.b = w, h, tr(t), []
    def box(s, x, y, w, h, lines, dashed=False, strong=False, fill=FILL):
        s.b.append(f'  <rect x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="{fill}" stroke="{ACC if strong else LINE}" stroke-width="{2 if strong else 1.2}"{" stroke-dasharray=\"6 4\"" if dashed else ""}/>')
        s.text(x + w / 2, y + h / 2 - (len(lines) - 1) * 9 + 5, lines, bold_first=len(lines) > 1)
    def text(s, x, y, lines, bold_first=False, anchor="middle", small=False, color=INK):
        for i, l in enumerate(lines):
            l = tr(l)
            s.b.append(f'  <text x="{x}" y="{y + i * 18}" text-anchor="{anchor}" fill="{color}"{" font-weight=\"bold\"" if bold_first and i == 0 else ""}{" font-size=\"12\"" if small or (bold_first and i > 0) else ""}>{html.escape(l)}</text>')
    def arrow(s, x1, y1, x2, y2, dashed=False, label=None):
        s.b.append(f'  <line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{LINE}" stroke-width="1.5" marker-end="url(#tip)"{" stroke-dasharray=\"6 4\"" if dashed else ""}/>')
        if label: s.text((x1 + x2) / 2, (y1 + y2) / 2 - 6, [label], small=True, color=LINE)
    def save(s, name):
        if language != "texts":
            (out / f"{name}.svg").write_text(HEAD.format(w=s.w, h=s.h, t=html.escape(s.t)) + STYLE + "\n".join(s.b) + "\n</svg>\n", encoding="utf-8")

# 1. Typical workflow
d = D(860, 300, "A typical workflow")
steps = [["Import", "from a card,", "a folder or a phone"], ["Analyse", "quality, look-alikes,", "people, captions"], ["Sort", "fold, compare,", "throw away"], ["Annotate", "stars, labels,", "texts, names"]]
for i, s in enumerate(steps):
    d.box(30 + i * 210, 40, 170, 80, s)
    if i: d.arrow(30 + i * 210 - 40, 80, 30 + i * 210 - 3, 80)
steps2 = [["Share", "the chosen photos", "on Immich or Pixelfed"], ["Develop", "in darktable", "or another program"]]
for i, s in enumerate(steps2):
    d.box(240 + i * 210, 180, 170, 80, s)
d.arrow(745, 120, 745, 220); d.arrow(745, 220, 623, 220)
d.arrow(450, 220, 413, 220)
d.box(30, 180, 170, 80, ["Verify", "the drive,", "now and then"], dashed=True)
d.save("workflow")

# 2. What an import does to one file
d = D(860, 330, "What an import does to one file")
d.box(30, 40, 150, 70, ["Source", "card, folder, phone"])
d.box(250, 40, 150, 70, ["Copy", "to the working drive"])
d.box(470, 40, 150, 70, ["Read back", "from the drive"])
d.box(690, 40, 140, 70, ["Compare", "SHA-256 checksums"])
d.arrow(180, 75, 247, 75); d.arrow(400, 75, 467, 75); d.arrow(620, 75, 687, 75)
d.box(690, 170, 140, 70, ["Imported", "listed in the folder"], strong=True)
d.arrow(760, 110, 760, 167, label=None); d.text(772, 143, ["same"], anchor="start", small=True, color=LINE)
d.box(470, 170, 150, 70, ["Not imported", "the copy is refused"])
d.arrow(700, 110, 590, 167); d.text(610, 135, ["different"], anchor="end", small=True, color=LINE)
d.box(250, 170, 370 - 220 + 0, 70, ["Import stops", "after three in a row"], dashed=True)
d.arrow(467, 205, 403, 205, dashed=True)
d.box(30, 250, 590, 60, ["Deleted from the source", "only if you ticked the box, the copy was verified, and the original has not changed"], dashed=True)
d.arrow(690, 225, 623, 270, dashed=True)
d.save("import")

# 3. Layout of the drive
d = D(860, 400, "How the working drive is laid out")
d.box(30, 30, 800, 340, [], fill="none")
d.text(50, 56, ["Working drive"], bold_first=True, anchor="start")
d.box(50, 75, 250, 270, [])
d.text(70, 100, [".rangee/"], bold_first=True, anchor="start")
d.text(70, 126, ["index of all folders", "queue of albums to process", "what was taken from each phone"], anchor="start", small=True)
d.text(70, 210, ["Only a copy: rebuilt from", "the folders when they differ."], anchor="start", small=True, color=LINE)
d.box(330, 75, 480, 270, [])
d.text(350, 100, ["2026/2026-06 Concert Paris/"], bold_first=True, anchor="start")
d.box(350, 115, 200, 60, ["DSCF1234.JPG", "DSCF1234.xmp"], fill=SOFT)
d.box(350, 190, 200, 60, ["raw/", "DSCF1234.RAF"], fill=SOFT)
d.box(580, 115, 210, 210, [], fill=SOFT, strong=True)
d.text(600, 140, [".rangee/"], bold_first=True, anchor="start")
d.text(600, 166, ["database of this folder", "SHA256SUMS", "previews", "trash"], anchor="start", small=True)
d.text(600, 262, ["Each folder stands alone:", "it can be checked and read", "without the rest."], anchor="start", small=True, color=LINE)
d.arrow(580, 280, 303, 280, dashed=True, label="copied into the index")
d.save("drive")

# 4. Processing queue
d = D(860, 330, "The queue of albums to process")
d.box(30, 40, 225, 70, ["Import page", "three boxes"])
d.box(30, 140, 225, 70, ["Menu of an album", "Analyse"])
d.box(290, 70, 200, 110, [], strong=True)
d.text(390, 96, ["Queue"], bold_first=True)
d.text(390, 120, ["one line per album,", "kept on the drive,", "reordered or paused"], small=True)
d.arrow(255, 85, 287, 105); d.arrow(255, 165, 287, 145)
jobs = [["1. Quality and look-alikes", "stars, groups"], ["2. Find people", "faces, grouped by person"], ["3. Describe photos", "caption and keywords, by Ollama"]]
for i, j in enumerate(jobs):
    d.box(580, 30 + i * 90, 250, 65, j)
    d.arrow(490, 125, 577, 62 + i * 90)
d.text(30, 270, ["Nothing is worked out unless it was asked for.", "Describing needs quality and look-alikes: nearly identical photos share one description."], anchor="start", small=True, color=LINE)
d.save("queue")

# 5. Working drive, copies, sharing
d = D(860, 330, "The working drive, its copies and where photos are shared")
d.box(320, 120, 220, 90, ["Working drive", "every photo, verified,", "the one you work on"], strong=True)
d.box(30, 30, 200, 80, ["Card, folder,", "phone or camera"])
d.arrow(230, 85, 317, 140); d.text(285, 96, ["import"], anchor="start", small=True, color=LINE)
d.box(630, 30, 200, 80, ["Immich, Pixelfed", "the photos you chose"])
d.arrow(540, 140, 627, 85); d.text(575, 96, ["share"], anchor="end", small=True, color=LINE)
d.box(30, 220, 200, 80, ["Second drive or NAS", "readable copy,", "synced when you ask"])
d.arrow(317, 190, 233, 245)
d.box(630, 220, 200, 80, ["Online storage", "encrypted backup,", "the albums you choose"])
d.arrow(540, 190, 627, 245)
d.box(310, 250, 240, 60, ["Wikimedia Commons,", "album behind a link — planned"], dashed=True)
d.arrow(430, 210, 430, 247, dashed=True)
d.save("copies")

# 6. All of it at a glance, in the accent colours of GNOME
BLUE, TEAL, GREEN, RED, PURPLE, YELLOW = "#0073e5", "#308280", "#4b8501", "#da3450", "#7764d8", "#c88800"
d = D(1000, 640, "rangée, what it takes in, where it keeps and shares photos, and what it works with")
def group(x, y, w, color, title, boxes):
    d.text(x + w / 2, y - 16, [title], color=color)
    for i, (lines, dashed) in enumerate(boxes):
        d.b.append(f'  <rect x="{x}" y="{y + i * 75}" width="{w}" height="60" rx="10" fill="{color}" fill-opacity="{0.04 if dashed else 0.12}" stroke="{color}" stroke-width="1.5"{" stroke-dasharray=\"6 4\"" if dashed else ""}/>')
        d.text(x + w / 2, y + i * 75 + 30 - (len(lines) - 1) * 9 + 5, lines, bold_first=True)
def link(x1, y1, x2, y2, color, dashed=False):
    d.b.append(f'  <defs><marker id="tip{color[1:]}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M0 0L10 5L0 10z" fill="{color}"/></marker></defs>')
    d.b.append(f'  <line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{color}" stroke-width="1.5" marker-end="url(#tip{color[1:]})"{" stroke-dasharray=\"6 4\"" if dashed else ""}/>')
group(30, 50, 210, BLUE, "Where photos come from", [(["Memory card"], False), (["Phone or camera", "by USB"], False), (["Folder"], False)])
for y in (80, 155, 230):
    link(240, y, 297, y, BLUE)
d.b.append(f'  <rect x="300" y="50" width="400" height="210" rx="14" fill="{RED}"/>')
d.b.append(f'  <text x="500" y="118" text-anchor="middle" fill="#ffffff" font-weight="bold" font-size="22">{html.escape(tr("rangée"))}</text>')
d.text(500, 150, ["GTK 4 and libadwaita", "SQLite", "libheif, libgphoto2, GStreamer", "face models, inside the program"], small=True, color="#ffffff")
group(760, 50, 210, GREEN, "Where photos are kept", [(["Working drive", "external disk or internal SSD"], False), (["Second disk or NAS", "readable copy"], False), (["S3 storage", "encrypted backup"], False)])
link(700, 80, 757, 80, GREEN)
link(700, 155, 757, 155, GREEN)
link(700, 230, 757, 230, GREEN)
# Sharing is its own area: a place photos are shared on keeps no library.
group(30, 380, 300, YELLOW, "Where photos are shared", [(["Immich, Pixelfed", "the photos you chose"], False), (["Wikimedia Commons", "planned"], True), (["Album behind a link", "through S3 storage — planned"], True)])
link(315, 260, 315, 344, YELLOW)
group(350, 380, 300, PURPLE, "Services it asks", [(["OpenStreetMap", "map and names of places"], False), (["Ollama", "on this computer: captions"], False)])
link(500, 260, 500, 344, PURPLE)
group(670, 380, 300, TEAL, "Software it works with", [(["darktable, GIMP", "develop and edit"], False), (["Any XMP software", "reads your stars and keywords"], False), (["sha256sum, sqlite3, exiftool", "read a folder without rangée"], False)])
link(685, 260, 685, 344, TEAL)
d.text(865, 300, ["3-2-1"], color=GREEN)
d.b[-1] = d.b[-1].replace("<text ", '<text font-weight="bold" font-size="26" ')
d.text(500, 620, ["One photo software to import, sort, share, back up. Running on your laptop only."], small=True, color=LINE)
d.save("overview")

if language == "texts":
    print("\n".join(dict.fromkeys(texts)))
