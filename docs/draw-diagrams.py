#!/usr/bin/env python3
"""Draws the diagrams of the documentation as SVG files.

    docs/draw-diagrams.py LANGUAGE

writes the pictures in docs/LANGUAGE, and for "en" the one the website
shows. For a language other than "en",
docs/LANGUAGE/diagrams.json gives each English text its translation; a text
it lacks is an error. The pictures have no background, and colours of their
own on a dark page. With "texts" in place of a language, the English texts
are listed, one a line.
"""
import html
import json
import pathlib
import sys

sys.dont_write_bytecode = True
from benchmark import BEST, CLOSE, DARK_GROUNDS, FAR, MODELS, grounds, head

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
def style(dark):
    return ("  <style>\n@media (prefers-color-scheme: dark) {\n"
            + "".join(f'[fill="{a}"] {{ fill: {b}; }}\n[stroke="{a}"] {{ stroke: {b}; }}\n' for a, b in dark.items())
            + f'rect[fill="{SOFT}"] {{ fill: #1f2125; }}\n'
            + "}\n  </style>\n")
STYLE = style(DARK)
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
steps = [["Import", "from a card,", "a folder or a phone"], ["Analyse", "quality, look-alikes,", "people, captions"], ["Sort", "fold, compare,", "throw away"], ["Annotate", "hearts, labels,", "texts, names"]]
for i, s in enumerate(steps):
    d.box(30 + i * 210, 40, 170, 80, s)
    if i: d.arrow(30 + i * 210 - 40, 80, 30 + i * 210 - 3, 80)
steps2 = [["Share", "on Immich, Pixelfed", "or a web page"], ["Develop", "in darktable", "or another program"]]
for i, s in enumerate(steps2):
    d.box(240 + i * 210, 180, 170, 80, s)
d.b.append(f'  <path d="M745 120V220H623" fill="none" stroke="{LINE}" stroke-width="1.5" marker-end="url(#tip)"/>')
d.arrow(450, 220, 413, 220)
d.box(30, 180, 170, 80, ["Verify", "the library,", "now and then"], dashed=True)
d.save("workflow")

# 2. What an import does to one file
d = D(860, 330, "What an import does to one file")
d.box(30, 40, 150, 70, ["Source", "card, folder, phone"])
d.box(235, 40, 180, 70, ["Copy", "to the import library"])
d.box(470, 40, 150, 70, ["Read back", "from the library"])
d.box(690, 40, 140, 70, ["Compare", "SHA-256 checksums"])
d.arrow(180, 75, 232, 75); d.arrow(415, 75, 467, 75); d.arrow(620, 75, 687, 75)
d.box(690, 170, 140, 70, ["Imported", "listed in the folder"], strong=True)
d.arrow(760, 110, 760, 167, label=None); d.text(772, 143, ["same"], anchor="start", small=True, color=LINE)
d.box(470, 170, 150, 70, ["Not imported", "the copy is refused"])
d.arrow(700, 110, 590, 167); d.text(610, 135, ["different"], anchor="end", small=True, color=LINE)
d.box(250, 170, 370 - 220 + 0, 70, ["Import stops", "after three in a row"], dashed=True)
d.arrow(467, 205, 403, 205, dashed=True)
d.box(30, 250, 590, 60, ["Deleted from the source", "only if you chose Move, the copy was verified, and the original has not changed"], dashed=True)
d.arrow(690, 225, 623, 270, dashed=True)
d.save("import")

# 3. Layout of the drive
d = D(860, 400, "How a library is laid out")
d.box(30, 30, 800, 340, [], fill="none")
d.text(50, 56, ["Library"], bold_first=True, anchor="start")
d.box(50, 75, 250, 270, [])
d.text(70, 100, [".rangee/"], bold_first=True, anchor="start")
d.text(70, 126, ["index of all folders", "queue of albums to process", "what was taken from each phone", "what your other libraries hold"], anchor="start", small=True)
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
d = D(860, 400, "The queue of albums to process")
d.box(30, 40, 225, 70, ["Import page", "four boxes"])
d.box(30, 140, 225, 70, ["Menu of an album", "Analyse"])
d.box(290, 70, 200, 110, [], strong=True)
d.text(390, 96, ["Queue"], bold_first=True)
d.text(390, 120, ["one line per album,", "kept in the library,", "reordered or paused"], small=True)
d.arrow(255, 85, 287, 105); d.arrow(255, 165, 287, 145)
jobs = [["1. Quality and look-alikes", "sparkles, groups"], ["2. Find people", "faces, grouped by person"], ["3. Read text", "signs, menus, posters"], ["4. Describe photos", "caption and keywords, by Ollama"]]
for i, j in enumerate(jobs):
    d.box(580, 20 + i * 82, 250, 65, j)
    d.arrow(490, 125, 577, 52 + i * 82)
d.text(30, 360, ["Nothing is worked out unless it was asked for.", "Describing needs quality and look-alikes: nearly identical photos share one description."], anchor="start", small=True, color=LINE)
d.save("queue")

# 5. Drives, copies, sharing
d = D(860, 330, "Your libraries, their copies and where photos are shared")
d.box(320, 120, 220, 90, ["Open libraries", "every photo, verified,", "one receives your imports"], strong=True)
d.box(30, 30, 200, 80, ["Card, folder,", "phone or camera"])
d.arrow(230, 85, 317, 140); d.text(285, 96, ["import"], anchor="start", small=True, color=LINE)
d.box(630, 30, 200, 80, ["Immich, Pixelfed,", "or an album as a web page", "the photos you chose"])
d.arrow(540, 140, 627, 85); d.text(575, 96, ["share"], anchor="end", small=True, color=LINE)
d.box(30, 220, 200, 80, ["Second disk or NAS", "readable copy,", "synced when you ask"])
d.arrow(317, 190, 233, 245)
d.box(630, 220, 200, 80, ["Online storage", "encrypted backup,", "the albums you choose"])
d.arrow(540, 190, 627, 245)
d.box(310, 250, 240, 60, ["Wikimedia Commons", "planned"], dashed=True)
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
d.text(500, 150, ["GTK 4 and libadwaita", "SQLite", "libheif, libgphoto2, GStreamer", "small AI models, inside the program"], small=True, color="#ffffff")
group(760, 50, 210, GREEN, "Where photos are kept", [(["Your libraries", "external disk or internal SSD"], False), (["Second disk or NAS", "readable copy"], False), (["Your S3 or FTP storage", "encrypted backup"], False)])
link(700, 80, 757, 80, GREEN)
link(700, 155, 757, 155, GREEN)
link(700, 230, 757, 230, GREEN)
# Sharing is its own area: a place photos are shared on keeps no library.
group(30, 380, 300, YELLOW, "Where photos are shared", [(["Immich, Pixelfed", "the photos you chose"], False), (["Album as a web page", "your S3 or FTP storage"], False), (["Wikimedia Commons", "planned"], True)])
link(315, 260, 315, 344, YELLOW)
group(350, 380, 300, PURPLE, "Services it asks", [(["OpenStreetMap", "only if you turn it on"], False), (["Ollama", "on your computer: captions"], False)])
link(500, 260, 500, 344, PURPLE)
group(670, 380, 300, TEAL, "Software it works with", [(["darktable, GIMP", "develop and edit"], False), (["Any XMP software", "reads your hearts and keywords"], False), (["sha256sum, sqlite3, exiftool", "read a folder without rangée"], False)])
link(685, 260, 685, 344, TEAL)
d.text(865, 300, ["3-2-1"], color=GREEN)
d.b[-1] = d.b[-1].replace("<text ", '<text font-weight="bold" font-size="26" ')
d.text(500, 620, ["Your own photo software to import, sort, share, back up. Running on your computer only."], small=True, color=LINE)
d.save("overview")

# 7. What a script can do, and how
d = D(1000, 560, "What a script can do in rangée, and how")
steps = [["You start it", "on the photos you select,", "or after each import"], ["The script runs", "once for each photo,", "which it calls “image”"], ["You see the list", "of what would change:", "nothing is written yet"], ["You agree", "the photos change,", "and you can undo it"]]
for i, s in enumerate(steps):
    d.box(20 + i * 247, 30, 219, 86, s, strong=i == 1)
    if i: d.arrow(20 + i * 247 - 28, 73, 20 + i * 247 - 3, 73)
d.arrow(376, 116, 376, 147)
d.b.append(f'  <rect x="20" y="150" width="960" height="390" rx="14" fill="none" stroke="{ACC}" stroke-width="2"/>')
d.text(40, 178, ["What is written in a script, in the Lua language"], anchor="start", color=ACC)
d.b[-1] = d.b[-1].replace("<text ", '<text font-weight="bold" ')
def panels(y, h, columns):
    for i, (color, title, lines, dashed) in enumerate(columns):
        x = 40 + i * 233
        d.b.append(f'  <rect x="{x}" y="{y}" width="221" height="{h}" rx="10" fill="{color}" fill-opacity="{0.04 if dashed else 0.12}" stroke="{color}" stroke-width="1.5"{" stroke-dasharray=\"6 4\"" if dashed else ""}/>')
        d.text(x + 16, y + 26, [title], anchor="start", color=color)
        d.b[-1] = d.b[-1].replace("<text ", '<text font-weight="bold" ')
        d.text(x + 16, y + 54, lines, anchor="start", small=True)
CAN = [
    (BLUE, "It can read", ["file name and date", "camera and lens", "place, city, country", "album and people", "hearts and label", "title and caption", "keywords"], False),
    (GREEN, "It can change", ["your hearts", "the label", "the title", "the caption", "the keywords", "the album", "the mark for the trash"], False),
    (PURPLE, "If you allow it", ["ask the LLM about a photo,", "run another program,", "which gets a copy", "of the photo,", "never the photo itself"], True),
    (LINE, "Never by itself", ["delete a photo", "change the file of a photo", "read your other files", "use the network"], False),
]
panels(196, 196, CAN)
# The same words in every language: this is Lua.
CODE = ["if image.rating == 5 then", "    image.green = true", "    image:move_to(\"Best photos\")", "end"]
d.b.append(f'  <rect x="40" y="408" width="454" height="114" rx="8" fill="{FILL}" stroke="{LINE}" stroke-width="1.2"/>')
for i, code in enumerate(CODE):
    d.b.append(f'  <text x="60" y="{438 + i * 22}" xml:space="preserve" font-family="monospace" fill="{INK}">{html.escape(code)}</text>')
d.text(518, 447, ["For example:", "the photos you gave five hearts get the green label,", "and move to the album “Best photos”."], anchor="start", bold_first=True)
d.save("scripts")

# 8. What rangée does with AI, and what each choice of the settings lets it do
def wrapped(text, width):
    """The words of a text on lines of at most that many letters."""
    lines = [""]
    for word in text.split():
        if lines[-1] and len(lines[-1]) + 1 + len(word) > width:
            lines.append("")
        lines[-1] = f"{lines[-1]} {word}".strip()
    return lines
def lines_at(x, y, lines, anchor="middle", bold=False, size=14, color=INK):
    for i, line in enumerate(lines):
        d.b.append(f'  <text x="{x}" y="{y + i * (size + 4)}" text-anchor="{anchor}" fill="{color}" font-size="{size}"{" font-weight=\"bold\"" if bold else ""}>{html.escape(line)}</text>')
# Less red than the accent, which looks pink once light.
STRAWBERRY = "#c4123a"
STYLE = style(DARK | {STRAWBERRY: "#ff7a90"})
OPTIONS = ["Disable all AI", "Disable LLM", "Enable LLM, but not to write texts", "Enable LLM for everything"]
# The more AI, the darker: the ground of each option and its letters, the same
# in the dark theme.
SHADES = [("#ffdde3", "#4a0614"), ("#ff9aab", "#4a0614"), ("#d9173f", "#fffefd"), ("#7d0a22", "#fffefd")]
# Each kind of work: its colour, its name, what it is, then its features with
# the first of the options that lets them work.
KINDS = [
    (GREEN, "Without AI", "calculated by rangée", [("Sharpness, light, automatic rating", 0), ("Look-alikes", 0)]),
    (BLUE, "AI inside rangée", "small models, nothing to install", [("Find faces, group people", 1), ("See smiles and open eyes", 1), ("Read the text on photos", 1)]),
    (PURPLE, "LLM in Ollama", "a program you install, on your computer", [("Find the keywords of a photo", 2), ("Sort your keywords", 2), ("Understand the address bar", 2), ("Write, correct and explain scripts", 2), ("Give your scripts a short answer", 2), ("Write captions and titles", 3), ("Write and translate posts", 3), ("Fill in the fields of Wikimedia Commons", 3), ("Write the lines of the memories", 3), ("Write the captions of mosaics", 3), ("Write texts for your scripts", 3)]),
    (LINE, "Your AI assistant", "a program of yours, off at first", [("Search your photos for it", 1), ("Propose changes, if you agree", 1)]),
]
ROW, LEFT, WIDE = 34, 540, 112
TITLE = "What AI does in rangée, depending on your choice"
d = D(1000, 976, TITLE)
lines_at(500, 32, [tr(TITLE)], bold=True, size=20)
RIGHT = LEFT + 4 * WIDE
# What each side of the table is: without that, nobody can read it.
for x, wide, color, what in [
    (20, LEFT - 32, INK, "What rangée can do"),
    (LEFT, RIGHT - LEFT, STRAWBERRY, "Your choice, in the application settings"),
]:
    d.b.append(f'  <rect x="{x}" y="50" width="{wide}" height="32" rx="8" fill="{color}" fill-opacity="0.15"/>')
    lines_at(x + wide / 2, 71, [tr(what)], bold=True, size=15, color=color)
for at, (option, (ground, letters)) in enumerate(zip(OPTIONS, SHADES)):
    x = LEFT + at * WIDE
    d.b.append(f'  <rect x="{x + 3}" y="108" width="{WIDE - 6}" height="100" rx="8" fill="{ground}"/>')
    link(x + WIDE / 2, 84, x + WIDE / 2, 106, STRAWBERRY)
    said_here = wrapped(tr(option), 14)
    lines_at(x + WIDE / 2, 163 - (len(said_here) - 1) * 8.5, said_here, bold=True, size=13, color=letters)
# What rangée can do is the table itself.
link(20 + (LEFT - 32) / 2, 84, 20 + (LEFT - 32) / 2, 216, INK)
top = 220
for color, name, about, features in KINDS:
    tall = len(features) * ROW + 12
    d.b.append(f'  <rect x="20" y="{top}" width="{LEFT + 4 * WIDE - 20}" height="{tall}" rx="10" fill="{color}" fill-opacity="0.12" stroke="{color}" stroke-width="1.5"/>')
    about = wrapped(tr(about), 26)
    middle = top + tall / 2 + 5 - len(about) * 8
    lines_at(36, middle, [tr(name)], anchor="start", bold=True, size=15, color=color)
    lines_at(36, middle + 18, about, anchor="start", size=12)
    for row, (feature, first) in enumerate(features):
        y = top + 6 + row * ROW + ROW / 2
        lines_at(240, y + 5, [tr(feature)], anchor="start")
        for at in range(len(OPTIONS)):
            x = LEFT + at * WIDE + WIDE / 2
            if at >= first:
                d.b.append(f'  <path d="M{x - 8} {y}l6 6l11 -13" fill="none" stroke="{color}" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"/>')
            else:
                d.b.append(f'  <line x1="{x - 6}" y1="{y}" x2="{x + 6}" y2="{y}" stroke="{LINE}" stroke-width="1.5"/>')
    top += tall + 12
lines_at(500, top + 16, [tr("You want no AI? One click in the settings, on the first choice.")], bold=True)
lines_at(500, top + 38, [tr("All of it runs on your computer, except perhaps your AI assistant.")], size=12, color=LINE)
d.save("ai")
if language == "en":
    # The website holds its own copy: nothing else of the project is served.
    (HERE.parent / "website" / "ai.svg").write_text((out / "ai.svg").read_text(encoding="utf-8"), encoding="utf-8")

# 9. What an AI assistant sees of the photos, and what it can ask for
d = D(1000, 514, "How your AI assistant works with rangée, over MCP")
for i, s in enumerate([["You", "ask in your own words", "and read the answer"], ["Your AI assistant", "understands you,", "and asks rangée"], ["rangée", "searches, and shows it", "only what you allow"], ["Your photos", "in your import library,", "their files never change"]]):
    d.box(20 + i * 257, 30, 189, 86, s, strong=i == 2)
    if i:
        d.arrow(20 + i * 257 - 65, 73, 20 + i * 257 - 3, 73, label="MCP" if i == 2 else None)
        at = -2 if i == 2 else -1
        d.b[at] = d.b[at].replace("marker-end", 'marker-start="url(#tip)" marker-end')
d.text(371.5, 138, ["often on the computers of a company"], small=True, color=ACC)
d.text(757, 138, ["always on your computer"], small=True, color=GREEN)
d.b.append(f'  <rect x="20" y="160" width="960" height="220" rx="14" fill="none" stroke="{ACC}" stroke-width="2"/>')
d.text(40, 188, ["MCP is disabled by default: you enable it, and choose what it may do"], anchor="start", color=ACC)
d.b[-1] = d.b[-1].replace("<text ", '<text font-weight="bold" ')
panels(204, 158, [
    (BLUE, "Once you let it look", ["albums and dates", "hearts and labels", "titles and captions", "keywords", "cameras and lenses"], False),
    (PURPLE, "Each one if you allow it", ["who is on the photos", "where they were taken", "the text read on them", "the photos, in small copies"], True),
    (GREEN, "It proposes, you agree", ["hearts and labels", "titles and captions", "keywords", "another album", "a mark for the trash"], True),
    (LINE, "Never", ["delete a photo", "move one to the trash", "change the file of a photo", "write without your yes"], False),
])
for x, words in [(20, ["“Show me my best photos of last summer.”", "The assistant asks rangée for the photos of those months", "with the most hearts, and tells you which they are."]), (506, ["“Give a title to these photos.”", "rangée shows you the list of the titles.", "They are written only once you agree."])]:
    d.b.append(f'  <rect x="{x}" y="400" width="474" height="94" rx="8" fill="{FILL}" stroke="{LINE}" stroke-width="1.2"/>')
    d.text(x + 20, 433, words, anchor="start", bold_first=True)
d.save("mcp")

# 10. What S3 storage is, and what its invoice counts
d = D(1000, 480, "How your S3 storage works, and what is invoiced")
d.box(30, 60, 210, 100, ["Your computer", "encrypts the photos,", "then sends them"])
d.box(395, 60, 210, 100, ["Your container", "your files, at the company", "you rent the room from"], strong=True)
d.box(760, 60, 210, 100, ["Your visitors", "open an album you share", "as a web page"])
link(240, 90, 391, 90, GREEN)
d.text(317, 80, ["Upload"], color=GREEN)
link(395, 135, 244, 135, YELLOW)
d.text(317, 158, ["Download"], color=YELLOW)
link(605, 110, 756, 110, YELLOW)
d.text(681, 100, ["Download"], color=YELLOW)
d.text(500, 215, ["What the invoice adds up"], bold_first=False)
d.b[-1] = d.b[-1].replace("<text ", '<text font-weight="bold" ')
COUNTED = [
    (ACC, "Storage", ["what you keep,", "for as long as", "you keep it"], "always"),
    (GREEN, "Upload", ["what you send", "to the container", "(“ingress”)"], "most often free"),
    (YELLOW, "Download", ["all that leaves", "the container", "(“egress”)"], "free or not"),
    (YELLOW, "Requests", ["each file sent,", "read", "or listed"], "free or not"),
    (PURPLE, "Cold storage", ["a price to read,", "and a number of days", "paid at least"], "if you choose it"),
]
for i, (color, title, lines, when) in enumerate(COUNTED):
    x = 30 + i * 191
    d.b.append(f'  <rect x="{x}" y="240" width="176" height="150" rx="10" fill="{color}" fill-opacity="0.12" stroke="{color}" stroke-width="1.5"/>')
    d.text(x + 88, 268, [title], color=color)
    d.b[-1] = d.b[-1].replace("<text ", '<text font-weight="bold" ')
    d.text(x + 88, 296, lines, small=True)
    d.text(x + 88, 372, [when], color=color)
d.text(500, 430, ["Each company has its own prices.", "At OVH, with the Standard kind, only the storage is paid."], small=True, color=LINE)
d.save("s3")

# 11. Every place that holds photos, with albums as examples
d = D(1000, 716, "Where your albums are: libraries, copies, backups and shared photos")
d.b.append(f'  <rect x="20" y="20" width="960" height="60" rx="14" fill="{RED}"/>')
d.b.append(f'  <text x="500" y="45" text-anchor="middle" fill="#ffffff" font-weight="bold" font-size="20">{html.escape(tr("rangée"))}</text>')
d.text(500, 67, ["on your computer: it knows what each place holds, even when a library is not connected"], small=True, color="#ffffff")
def chip(x, y, name, color, part=False):
    """An album, or only some photos of one. Gives where the next one goes."""
    wide = len(tr(name)) * 7.6 + 20
    d.b.append(f'  <rect x="{x}" y="{y}" width="{wide:.0f}" height="24" rx="12" fill="{SOFT}" stroke="{color}" stroke-width="1.5"{" stroke-dasharray=\"4 3\"" if part else ""}/>')
    d.text(round(x + wide / 2), y + 17, [name], small=True)
    return round(x + wide + 8)
def places(x, y, w, color, title, about, rows, dashed=False, part=False):
    h = 66 + len(rows) * 50
    d.b.append(f'  <rect x="{x}" y="{y}" width="{w}" height="{h}" rx="12" fill="{color}" fill-opacity="{0.04 if dashed else 0.12}" stroke="{color}" stroke-width="1.5"{" stroke-dasharray=\"6 4\"" if dashed else ""}/>')
    d.text(x + 16, y + 26, [title], anchor="start", color=color)
    d.b[-1] = d.b[-1].replace("<text ", '<text font-weight="bold" font-size="16" ')
    d.text(x + 16, y + 46, [about], anchor="start", small=True)
    for i, (name, albums) in enumerate(rows):
        top = y + 60 + i * 50
        d.b.append(f'  <rect x="{x + 12}" y="{top}" width="{w - 24}" height="42" rx="8" fill="{color}" fill-opacity="0.12"/>')
        d.text(x + 26, top + 26, [name], anchor="start")
        at = x + 180
        for album in albums:
            at = chip(at, top + 9, album, color, part)
places(20, 104, 400, BLUE, "Your libraries", "You see and change the albums of the libraries you open.", [("Laptop", ["Rome"]), ("External hard disk", ["Christmas", "Garden"]), ("NAS", ["Family"])])
places(20, 350, 400, LINE, "Old libraries", "Full, in a drawer: a search tells which one has the album.", [("External hard disk", ["Childhood"])], dashed=True)
places(560, 104, 420, GREEN, "Copies", "Whole albums, that any program can read.", [("NAS", ["Christmas", "Garden"]), ("External hard disk", ["Rome"])])
places(560, 290, 420, PURPLE, "Backups", "Whole albums, encrypted: you restore them.", [("Your S3", ["Christmas", "Garden"]), ("FTP", ["Rome", "Family"])])
places(560, 476, 420, YELLOW, "Shared", "Any photos you choose, for others to see.", [("Web page on your S3", ["Christmas"]), ("Web page on FTP", ["Rome"]), ("Immich, Pixelfed", ["Garden"])], part=True)
for y, to, color in [(180, 180, GREEN), (240, 366, PURPLE), (300, 560, YELLOW)]:
    link(420, y, 556, to, color)
for y, color, label in [(170, GREEN, "Sync"), (262, PURPLE, "Back up"), (394, YELLOW, "Share")]:
    d.text(554, y, [label], anchor="end", color=color)
d.save("places")

# 12. What a model of Ollama must be able to do, and which ones do it
TITLE = "Which model of Ollama for which work"
def written(number, unit=""):
    """A number as the language writes it, with its unit."""
    number = f"{number}".replace(".", "." if language in ("en", "texts") else ",")
    return f"{number} {'Go' if language == 'fr' and unit == 'GB' else unit}".strip()
SIZES = {model["name"]: model["download_gb"] for model in MODELS}
WORKS = [
    (BLUE, "Looking at photos", "keywords, captions, titles, scripts", "Vision", "It answers without thinking first.", ["qwen3.5:4b", "qwen3-vl:4b-instruct", "qwen3.5:9b"]),
    (GREEN, "Writing", "posts, translations, address bar", "No special ability", "It writes your languages well, and answers without thinking first.", ["ministral-3:8b", "gemma4:e4b-it-qat", "qwen3.5:4b"]),
    (PURPLE, "Scripts", "write, correct and explain them", "No special ability", "It knows Lua, and has room for 8,000 tokens.", ["bonsai-2:9b", "qwen3.5:4b", "qwen3-vl:4b-instruct"]),
    (YELLOW, "Your AI assistant", "questions about your photos, over MCP", "Tools", "Vision too, for it to see the photos. It has room for 32,000 tokens.", ["mimo-v2.6:9b", "qwen3.5:4b", "ministral-3:8b"]),
]
COLUMNS = [(36, "Work"), (322, "What the model must have"), (656, "Fewest mistakes first")]
d = D(1000, 562, TITLE)
lines_at(500, 32, [tr(TITLE)], bold=True, size=20)
for x, name in COLUMNS:
    lines_at(x, 70, [tr(name)], anchor="start", bold=True, size=15)
for row, (color, work, what, ability, more, tried) in enumerate(WORKS):
    top = 84 + row * 106
    d.b.append(f'  <rect x="20" y="{top}" width="960" height="96" rx="10" fill="{color}" fill-opacity="0.12" stroke="{color}" stroke-width="1.5"/>')
    lines_at(COLUMNS[0][0], top + 28, [tr(work)], anchor="start", bold=True, size=15, color=color)
    lines_at(COLUMNS[0][0], top + 48, wrapped(tr(what), 38), anchor="start", size=12)
    lines_at(COLUMNS[1][0], top + 28, [tr(ability)], anchor="start", bold=True)
    lines_at(COLUMNS[1][0], top + 48, wrapped(tr(more), 42), anchor="start", size=12)
    for at, model in enumerate(tried):
        d.b.append(f'  <text x="{COLUMNS[2][0]}" y="{top + 28 + at * 24}" fill="{INK}">{at + 1}. <tspan{" font-weight=\"bold\"" if at == 0 else ""}>{model}</tspan><tspan fill="{LINE}" font-size="12" dx="8">{written(SIZES[model], "GB")}</tspan></text>')
lines_at(500, 526, [tr("The size is that of the download. Differences of one or two mistakes mean little.")], size=12)
lines_at(500, 546, [tr("With 8 GB on the card, qwen3.5:4b for everything is a good start: one model to load, and it is fast.")], size=12)
d.save("models")

# 13. What the models can do, out of the pages of their makers
STYLE = style(DARK | DARK_GROUNDS)
FIRST, WIDE = 250, 92
def names_of_models(title, legend):
    global d
    d = D(FIRST + len(MODELS) * WIDE + 10, 0, title)
    lines_at(d.w / 2, 26, [tr(title)], bold=True, size=20)
    for at, model in enumerate(MODELS):
        for row, line in enumerate(head(model["name"])):
            lines_at(FIRST + (at + 0.5) * WIDE, legend + row * 16, [line], bold=row == 0, size=12)
    return legend + 28
def memory_of(model):
    return " – ".join(written(gb) for gb in model["memory_gb"])
top = names_of_models("What the models can do", 62)
YES_NO = {True: "✓", False: "–"}
LANGUAGES = {"201": "201", "140": "140", "dozens": "dozens", "16": "16", None: "not said"}
for row, (what, cell) in enumerate([
    ("Maker", lambda model: model["maker"]),
    ("Size of the download", lambda model: written(model["download_gb"], "GB")),
    ("Memory it needs, in GB", memory_of),
    ("Sees pictures", lambda model: "✓"),
    ("Uses tools", lambda model: "✓"),
    ("Can think before it answers", lambda model: YES_NO[model["thinks"]]),
    ("Hears sounds", lambda model: YES_NO[model["hears"]]),
    ("Languages, says its maker", lambda model: tr(LANGUAGES[model["languages"]])),
    ("Licence", lambda model: model["licence"]),
]):
    y = top + row * 32
    if row % 2 == 0:
        d.b.append(f'  <rect x="0" y="{y}" width="{d.w}" height="32" rx="6" fill="{FILL}"/>')
    lines_at(12, y + 21, [tr(what)], anchor="start")
    for at, model in enumerate(MODELS):
        lines_at(FIRST + (at + 0.5) * WIDE, y + 21, [cell(model)], size=13)
d.h = top + 9 * 32 + 8
d.save("abilities")

# 14. What they did when tried
top = names_of_models("How the models did", 92)
x = 12
for color, what in [(BEST, "the best"), (CLOSE, "close to it"), (FAR, "far from it")]:
    d.b.append(f'  <rect x="{x}" y="45" width="14" height="14" rx="3" fill="{color}"/>')
    lines_at(x + 20, 57, [tr(what)], anchor="start", size=12, color=LINE)
    x += 48 + 7 * len(tr(what))
def captions(model):
    return model["captions_wrong_english_of_40"] + model["captions_wrong_others_of_40"]
ROWS = [
    ("Seconds per photo", lambda model: round(model["seconds_per_photo"], 1), False, None),
    ("Wh for 1,000 photos", lambda model: round(model["wh_per_1000_photos"]), False, None),
    ("Things found, of 152", lambda model: model["found_of_152"], True, 152),
    ("Wrong captions, of 80", captions, False, 80),
    ("Badly written captions, of 40", lambda model: model["captions_bad_language_of_40"], False, 40),
    ("Wrong translations, of 30", lambda model: model["translations_wrong_of_30"], False, 30),
    ("Address bar understood, of 20", lambda model: model["address_of_20"], True, 20),
    ("Right scripts, of 13", lambda model: model["scripts_of_13"], True, 13),
    ("Right answers, assistant, of 10", lambda model: model["assistant_of_10"], True, 10),
    ("Memory it needs, in GB", lambda model: model["memory_gb"][1], False, None),
]
for row, (what, read, more, out_of) in enumerate(ROWS):
    y = top + row * 32
    lines_at(12, y + 21, [tr(what)], anchor="start")
    values = [read(model) for model in MODELS]
    for at, (value, color) in enumerate(zip(values, grounds(values, more, out_of))):
        d.b.append(f'  <rect x="{FIRST + at * WIDE + 1}" y="{y + 1}" width="{WIDE - 2}" height="30" rx="4" fill="{color}"/>')
        lines_at(FIRST + (at + 0.5) * WIDE, y + 21, [written(value)], bold=color == BEST)
d.h = top + len(ROWS) * 32 + 8
d.save("results")

if language == "texts":
    print("\n".join(dict.fromkeys(texts)))
