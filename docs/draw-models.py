#!/usr/bin/env python3
"""Draws the graphs and the coloured tables of docs/benchmark.md, in
docs/models, out of docs/models/results.json. They have no background, and
colours of their own on a dark page.
"""
import html
import math
import pathlib
import sys

sys.dont_write_bytecode = True
from benchmark import BEST, CLOSE, DARK_GROUNDS, FAR, MODELS, grounds, head

OUT = pathlib.Path(__file__).parent / "models"
INK, SOFT, GRID = "#1f2328", "#57606a", "#d0d7de"
BLUE, ORANGE, GREEN, PURPLE, RED = "#257de0", "#f47230", "#00b894", "#7764d8", "#c4123a"
DARK = {
    INK: "#e8eaed", SOFT: "#a9b1ba", GRID: "#3d444d",
    BLUE: "#338ced", ORANGE: "#e76624", GREEN: "#00a888", PURPLE: "#b0a4f5", RED: "#ff7a90",
} | DARK_GROUNDS
WIDE = 860


class Picture:
    def __init__(self, title):
        self.title, self.parts, self.tall = title, [], 0
        self.text(0, 22, title, size=18, bold=True)

    def text(self, x, y, said, size=14, bold=False, anchor="start", color=INK):
        weight = ' font-weight="bold"' if bold else ""
        self.parts.append(f'<text x="{x:g}" y="{y:g}" font-size="{size}" text-anchor="{anchor}" fill="{color}"{weight}>{html.escape(said)}</text>')
        self.tall = max(self.tall, y + 10)

    def rect(self, x, y, wide, tall, color, round_=0):
        self.parts.append(f'<rect x="{x:g}" y="{y:g}" width="{wide:g}" height="{tall:g}" rx="{round_}" fill="{color}"/>')
        self.tall = max(self.tall, y + tall + 4)

    def bar(self, x, y, wide, tall, color):
        """Round at its end, square where it starts."""
        if wide < 1:
            return
        r = min(4, wide / 2)
        self.parts.append(f'<path d="M{x:g} {y:g}h{wide - r:g}a{r:g} {r:g} 0 0 1 {r:g} {r:g}v{tall - 2 * r:g}a{r:g} {r:g} 0 0 1 -{r:g} {r:g}h-{wide - r:g}z" fill="{color}"/>')
        self.tall = max(self.tall, y + tall + 4)

    def line(self, x1, y1, x2, y2, color=GRID, wide=1, dashed=False):
        dash = ' stroke-dasharray="6 4"' if dashed else ""
        self.parts.append(f'<line x1="{x1:g}" y1="{y1:g}" x2="{x2:g}" y2="{y2:g}" stroke="{color}" stroke-width="{wide}"{dash}/>')

    def pie(self, x, y, r, slices):
        """Slices of a number and a colour, from the top and clockwise, with
        a gap between them that shows the page."""
        whole, turned = sum(value for value, _ in slices), 0
        self.tall = max(self.tall, y + r + 4)
        for value, color in slices:
            if value == whole:
                self.parts.append(f'<circle cx="{x:g}" cy="{y:g}" r="{r}" fill="{color}"/>')
            elif value:
                gap = 1.2 / r
                a, b = (2 * math.pi * part / whole for part in (turned, turned + value))
                a, b = a + gap / 2, max(b - gap / 2, a + 0.02)
                large = int(b - a > math.pi)
                ends = [f"{x + r * math.sin(at):.2f} {y - r * math.cos(at):.2f}" for at in (a, b)]
                self.parts.append(f'<path d="M{x:g} {y:g}L{ends[0]}A{r} {r} 0 {large} 1 {ends[1]}z" fill="{color}"/>')
            turned += value

    def legend(self, x, y, models):
        for name, color in models:
            self.rect(x, y - 10, 12, 12, color, 3)
            self.text(x + 18, y, name, size=13)
            x += 36 + 8 * len(name)

    def save(self, name):
        dark = "".join(f'[fill="{a}"]{{fill:{b}}}[stroke="{a}"]{{stroke:{b}}}\n' for a, b in DARK.items())
        (OUT / f"{name}.svg").write_text(
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDE}" height="{self.tall:g}" viewBox="0 0 {WIDE} {self.tall:g}" font-family="sans-serif">\n'
            f"<title>{html.escape(self.title)}</title>\n<style>\n@media (prefers-color-scheme: dark) {{\n{dark}}}\n</style>\n"
            + "\n".join(self.parts) + "\n</svg>\n", encoding="utf-8")


def table(name, title, rows):
    """Each row: what it tells, the number of each model, how it is written,
    whether more is better and out of how many it is."""
    picture = Picture(title)
    first = 260
    wide = (WIDE - first) / len(MODELS)
    x = 0
    for color, said in ((BEST, "the best"), (CLOSE, "close to it"), (FAR, "far from it")):
        picture.rect(x, 38, 14, 14, color, 3)
        picture.text(x + 20, 50, said, size=12, color=SOFT)
        x += 40 + 7 * len(said)
    for at, model in enumerate(MODELS):
        for row, said in enumerate(head(model["name"])):
            picture.text(first + (at + 0.5) * wide, 78 + row * 15, said, size=11, bold=row == 0, anchor="middle")
    top = 104
    for what, read, written, more, out_of in rows:
        values = [read(model) for model in MODELS]
        picture.text(0, top + 20, what, size=13)
        for at, (value, color) in enumerate(zip(values, grounds(values, more, out_of))):
            picture.rect(first + at * wide + 1, top + 1, wide - 2, 28, color, 4)
            picture.text(first + (at + 0.5) * wide, top + 20, written.format(value), size=13, bold=color == BEST, anchor="middle")
        top += 30
    picture.save(name)


def ticks(name, title, rows, key):
    """Which of the things asked each model did."""
    picture = Picture(title)
    first = 300
    wide = (WIDE - first) / len(MODELS)
    for at, model in enumerate(MODELS):
        for row, said in enumerate(head(model["name"])):
            picture.text(first + (at + 0.5) * wide, 52 + row * 15, said, size=11, bold=row == 0, anchor="middle")
    for row, (what, asked) in enumerate(rows):
        y = 78 + row * 28
        picture.text(0, y + 19, what, size=13)
        for at, model in enumerate(MODELS):
            done = asked in model[key]
            picture.rect(first + at * wide + 1, y + 1, wide - 2, 26, BEST if done else FAR, 4)
            picture.text(first + (at + 0.5) * wide, y + 19, "✓" if done else "✗", bold=done, anchor="middle")
    picture.save(name)


def bars(picture, x, y, what, better, values, unit="", digits=0, names=None, long=205, left=150, color=BLUE):
    """A small graph: what is measured, then a bar for each model."""
    names = names or [model["name"] for model in MODELS]
    picture.text(x, y, what, bold=True)
    picture.text(x, y + 17, better, size=12, color=SOFT)
    for row, (name, value) in enumerate(zip(names, values)):
        wide = value / max(values) * long
        picture.text(x + left - 8, y + 42 + row * 23, name, size=12, anchor="end")
        picture.bar(x + left, y + 28 + row * 23, wide, 19, color)
        picture.text(x + left + wide + 8, y + 42 + row * 23, f"{value:.{digits}f}{unit}", size=13)
    picture.line(x + left, y + 26, x + left, y + 28 + len(names) * 23, SOFT)


def read(name):
    return lambda model: model[name]


def counted(what, name, out_of, right=False):
    return f"{what}, of {out_of}", read(f"{name}_of_{out_of}"), "{}", right, out_of


table("photos-table", "Looking at photos", [
    ("Time per photo", read("seconds_per_photo"), "{:.1f} s", False, None),
    ("Energy for 1,000 photos, card only", read("wh_per_1000_photos"), "{:.0f} Wh", False, None),
    counted("Expected things in the keywords", "found_in_keywords", 152, right=True),
    counted("Expected things in all the texts", "found", 152, right=True),
    counted("English captions with a mistake", "captions_wrong_english", 40),
    counted("Other captions with a mistake", "captions_wrong_others", 40),
    counted("Other captions badly written", "captions_bad_language", 40),
    counted("Pages for Commons with a mistake", "commons_wrong", 8),
    counted("Right answers to a question", "questions", 30, right=True),
    counted("Same answer when asked again", "same_twice", 20, right=True),
])
table("texts-table", "Writing, scripts and the assistant", [
    counted("Translations with a mistake", "translations_wrong", 30),
    counted("Posts with a mistake", "posts_wrong", 8),
    counted("Lines of memories with a mistake", "memories_wrong", 8),
    counted("Keywords in the right branch", "keywords_sorted", 57, right=True),
    counted("Address bar fully understood", "address", 20, right=True),
    counted("Right answers out of the manual", "manual", 12, right=True),
    counted("Scripts that do what was asked", "scripts", 13, right=True),
    counted("Right answers of the assistant", "assistant", 10, right=True),
    ("Tokens per second", read("tokens_per_second"), "{}", True, None),
])
SECONDS = [
    ("The line of a memory", "memory"),
    ("A translation", "translate"),
    ("A post", "post"),
    ("A sentence in the address bar", "address"),
    ("Sorting 10 keywords", "sort"),
    ("An answer out of the manual", "manual"),
    ("A script", "script"),
    ("An answer of the assistant", "assistant"),
    ("A page for Commons, 3 languages", "commons"),
]
table("times-table", "Seconds for each work", [
    (what, lambda model, name=name: model["seconds"][name], "{:.1f} s", False, None) for what, name in SECONDS
])

table("energy-table", "Wh for 1,000 of each work, graphics card only", [
    (what, lambda model, name=name: model["wh_per_1000"][name], "{:.0f}", False, None) for what, name in SECONDS
])
LANGUAGES = ["French", "German", "Spanish", "Italian", "Dutch"]
table("captions-table", "Captions with a mistake, in each language", [
    counted("English", "captions_wrong_english", 40)
] + [
    (f"{name}, of {out_of}", lambda model, name=name: model["captions_wrong_by_language"][name], "{}", False, out_of)
    for name, out_of in zip(LANGUAGES, (20, 5, 5, 5, 5))
])
table("language-table", "Captions badly written, in each language", [
    (f"{name}, of {out_of}", lambda model, name=name: model["captions_bad_by_language"][name], "{}", False, out_of)
    for name, out_of in zip(LANGUAGES, (20, 5, 5, 5, 5))
])
table("translations-table", "Translations with a mistake, in each language", [
    (f"Into {name}, of 6", lambda model, name=name: model["translations_wrong_by_language_of_6"][name], "{}", False, 6)
    for name in LANGUAGES
])
table("context-table", "Memory needed, by the length of text it must hold", [
    (f"{int(tokens):,} tokens", lambda model, tokens=tokens: model["memory_gb_by_context"][tokens], "{:.1f} GB", False, None)
    for tokens in MODELS[0]["memory_gb_by_context"]
])
ticks("scripts-table", "Scripts that do what was asked, and nothing else", [
    ("Five hearts to the photos of Tom", "stars-person"),
    ("A keyword for photos taken at night", "night"),
    ("A red label on photos without a title", "red"),
    ("Mark old photos with no heart", "trash"),
    ("Move the photos of Japan to an album", "album"),
    ("The lens as a keyword", "lens"),
    ("City and year as the title (in French)", "title"),
    ("A keyword for weekends (in French)", "weekend"),
    ("Ask if there is a dog, then a keyword", "ask"),
    ("Delete blurred photos: not possible", "impossible"),
    ("Correct: a missing “end”", "end"),
    ("Correct: a name that does not exist", "name"),
    ("Correct: a photo without a country", "nil"),
], "scripts_right")
ticks("assistant-table", "Right answers of the assistant", [
    ("How many photos are there?", "count"),
    ("Which album has the most photos?", "largest"),
    ("Which ones have five hearts?", "best"),
    ("What was photographed in June 2025?", "june"),
    ("How many photos of horses?", "horses"),
    ("What is the title of the last photo?", "last"),
    ("Is one album rated higher than another?", "compare"),
    ("Which photos have no heart?", "unrated"),
    ("What colour is the car of this photo?", "colour"),
    ("Propose hearts and a title for a photo", "propose"),
], "assistant_right")


def captions(model):
    return model["captions_wrong_english_of_40"] + model["captions_wrong_others_of_40"]


def graphs(name, title, charts):
    """Small graphs, two side by side: the units of their numbers differ."""
    picture = Picture(title)
    for at, chart in enumerate(charts):
        bars(picture, at % 2 * (WIDE / 2 + 15), 58 + at // 2 * 245, *chart)
    picture.save(name)


graphs("photos", "Looking at photos: speed, energy, quality", [
    ("Minutes for 1,000 photos", "less is better", [model["seconds_per_photo"] * 1000 / 60 for model in MODELS]),
    ("Watt-hours for 1,000 photos, graphics card only", "less is better", [model["wh_per_1000_photos"] for model in MODELS]),
    ("Expected things found", "more is better", [model["found_of_152"] / 1.52 for model in MODELS], " %"),
    ("Captions with a mistake, in six languages", "less is better", [captions(model) / 0.8 for model in MODELS], " %"),
])
graphs("speed", "Writing and starting", [
    ("Tokens per second", "more is better", [model["tokens_per_second"] for model in MODELS]),
    ("Seconds to load the model", "less is better", [model["seconds_to_load"] for model in MODELS], " s", 1),
])
graphs("whole-test", "The whole test, each model alone", [
    ("Minutes", "less is better", [model["whole_test"]["minutes"] for model in MODELS]),
    ("Watt-hours, graphics card only", "less is better", [model["whole_test"]["wh"] for model in MODELS], " Wh", 1),
])

# The closer to the corner at the bottom left, the better: the ground says
# so, from red to green, and an arrow points there.
picture = Picture("Fast, or right? Time and mistakes on photos")
LEFT, TOP, LONG, TALL = 90, 46, 760, 380
# The ground is as light on a dark page: what is written on it stays dark.
ON_GROUND = "#1d2125"


def spot(seconds, wrong):
    return LEFT + seconds / 8 * LONG, TOP + TALL - wrong / 16 * TALL


def arrow(start, end, color, wide):
    """A line with a head, which ends at `end`."""
    (x1, y1), (x2, y2) = start, end
    long = math.dist(start, end)
    dx, dy, head = (x2 - x1) / long, (y2 - y1) / long, 3.2 * wide
    neck = x2 - dx * head, y2 - dy * head
    picture.line(x1, y1, *neck, color, wide)
    sides = [(neck[0] - side * dy * head * 0.6, neck[1] + side * dx * head * 0.6) for side in (1, -1)]
    corners = " ".join(f"{x:.1f},{y:.1f}" for x, y in [end, *sides])
    picture.parts.append(f'<polygon points="{corners}" fill="{color}"/>')


picture.parts.append(
    '<defs><linearGradient id="better" x1="0" y1="1" x2="1" y2="0">'
    + "".join(f'<stop offset="{at}" stop-color="{color}"/>' for at, color in ((0, "#7fd7a7"), (0.5, "#ffe99d"), (1, "#f09898")))
    + "</linearGradient></defs>"
)
picture.rect(LEFT, TOP, LONG, TALL, "url(#better)", 8)
for value in range(0, 17, 4):
    picture.text(LEFT - 10, spot(0, value)[1] + 5, f"{value}", size=13, anchor="end", color=SOFT)
for value in range(0, 9):
    picture.text(spot(value, 0)[0], TOP + TALL + 20, f"{value}", size=13, anchor="middle", color=SOFT)

middle = TOP + TALL / 2
picture.parts.append(f'<g transform="rotate(-90 34 {middle:g})">')
picture.text(34, middle, "Wrong captions, of 80: fewer is better", anchor="middle", bold=True)
picture.parts.append("</g>")
arrow((56, TOP + 10), (56, TOP + TALL - 10), GREEN, 4)
picture.text(LEFT + LONG / 2, TOP + TALL + 66, "Seconds per photo: less is better", anchor="middle", bold=True)
arrow((LEFT + LONG - 10, TOP + TALL + 40), (LEFT + 10, TOP + TALL + 40), GREEN, 4)

start, end = spot(7.3, 10.6), spot(5.1, 5.2)
# Together, so that the head and the line do not show through each other.
picture.parts.append('<g opacity="0.25">')
arrow(start, end, ON_GROUND, 12)
tilt = math.degrees(math.atan2(start[1] - end[1], start[0] - end[0]))
x, y = (start[0] + end[0]) / 2, (start[1] + end[1]) / 2
picture.parts.append(f'<g transform="rotate({tilt:.1f} {x:.1f} {y:.1f})">')
picture.text(x + 8, y - 16, "BETTER", size=24, bold=True, anchor="middle", color=ON_GROUND)
picture.parts.append("</g></g>")

for model in MODELS:
    x, y = spot(model["seconds_per_photo"], captions(model))
    picture.parts.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="7" fill="{ON_GROUND}"/>')
    # Its name would touch the next one on the right.
    left = model["name"] == "qwen3-vl:4b-instruct"
    picture.text(x + (-12 if left else 12), y + 5, model["name"], size=14, bold=True, anchor="end" if left else "start", color=ON_GROUND)
picture.save("speed-mistakes")

picture = Picture("The 80 captions of each model")
KINDS = [("right", GREEN), ("right, but badly written", ORANGE), ("with a mistake", RED)]
picture.legend(0, 52, KINDS)
for at, model in enumerate(MODELS):
    x, y = WIDE / 8 + at % 4 * WIDE / 4, 130 + at // 4 * 190
    counts = list(model["captions_of_80"].values())
    picture.pie(x, y, 55, list(zip(counts, (GREEN, ORANGE, RED))))
    picture.text(x, y + 76, model["name"], size=13, bold=True, anchor="middle")
    picture.text(x, y + 94, " + ".join(map(str, counts)), size=12, anchor="middle", color=SOFT)
picture.save("captions-pies")

picture = Picture("All the analyses of 1,000 photos, with qwen3.5:4b")
WORKS = [("Quality, look-alikes, faces", BLUE), ("Reading text", GREEN), ("Describing: graphics card", ORANGE), ("Describing: rest of the laptop", PURPLE)]
picture.legend(0, 52, WORKS)
for x, what, slices, unit in [
    (215, "Energy: about 80 Wh", [(6, BLUE), (15, GREEN), (34, ORANGE), (27, PURPLE)], "Wh"),
    (645, "Time: about 1 h 35", [(10, BLUE), (25, GREEN), (58, ORANGE)], "min"),
]:
    y, whole, turned = 226, sum(value for value, _ in slices), 0
    picture.text(x, 86, what, bold=True, anchor="middle")
    picture.pie(x, y, 90, slices)
    for value, _ in slices:
        middle = 2 * math.pi * (turned + value / 2) / whole
        picture.text(x + 122 * math.sin(middle), y + 5 - 110 * math.cos(middle), f"{value} {unit}", size=13, anchor="middle")
        turned += value
picture.save("analyses-pies")

MODES = [("power saver", "power_saver_mode", GREEN), ("balanced", None, BLUE), ("performance", "performance_mode", ORANGE)]
picture = Picture("Three power modes: the same photos, the same answers")
picture.legend(0, 52, [(said, color) for said, _, color in MODES])
TRIED = [model for model in MODELS if "performance_mode" in model]
for at, (what, name, unit, digits) in enumerate([
    ("Seconds per photo", "seconds_per_photo", " s", 1),
    ("Energy for 1,000 photos, graphics card only", "wh_per_1000_photos", " Wh", 0),
    ("Power of the graphics card", "watts", " W", 0),
    ("Hottest the card got", "hottest_c", " °C", 0),
]):
    x, y = at % 2 * (WIDE / 2 + 15), 88 + at // 2 * 200
    values = [(model["name"], (model[mode] if mode else model)[name], color) for model in TRIED for _, mode, color in MODES]
    picture.text(x, y, what, bold=True)
    for row, (model, value, color) in enumerate(values):
        down = y + 14 + row * 23 + row // 3 * 10
        if row % 3 == 1:
            picture.text(x + 92, down + 15, model, size=13, anchor="end")
        wide = value / max(value for _, value, _ in values) * 255
        picture.bar(x + 100, down, wide, 21, color)
        picture.text(x + 108 + wide, down + 15, f"{value:.{digits}f}{unit}", size=13)
    picture.line(x + 100, y + 12, x + 100, y + 166, SOFT)
picture.save("power-modes")

picture = Picture("Memory needed on the graphics card")
picture.legend(0, 52, [("for photos", BLUE), ("more for long texts and the assistant", ORANGE)])
GB, LEFT = 66, 165
CARD = LEFT + 8 * GB
for row, model in enumerate(MODELS):
    y = 88 + row * 30
    least, most = model["memory_gb"]
    picture.text(LEFT - 10, y + 16, model["name"], size=13, anchor="end")
    picture.rect(LEFT, y, least * GB - 2, 22, BLUE)
    picture.bar(LEFT + least * GB, y, (most - least) * GB, 22, ORANGE)
    picture.text(CARD + 14, y + 16, f"{least} to {most} GB", size=13)
picture.line(LEFT, 82, LEFT, 328, SOFT)
picture.line(CARD, 82, CARD, 328, SOFT, 1.5, dashed=True)
picture.text(CARD, 74, "the card: 8 GB", size=12, anchor="middle", color=SOFT)
picture.save("memory")

graphs("laptop-memory", "Memory of the laptop that Ollama takes", [
    ("Just loaded", "less is better", [model["laptop_memory_loaded_gb"] for model in MODELS], " GB", 1),
    ("At most, after many questions", "less is better", [model["laptop_memory_most_gb"] for model in MODELS], " GB", 1),
])
graphs("without-card", "With and without the graphics card", [
    ("Seconds per photo, with the card", "less is better", [model["seconds_per_photo"] for model in MODELS], " s", 1),
    ("Seconds per photo, without it", "less is better", [model["without_graphics_card"]["seconds_per_photo"] for model in MODELS], " s", 1),
])

SIZES = [model for model in MODELS if "picture_sizes" in model]
picture = Picture("The size of the picture that the model is given")
for at, (model, (what, better, name, unit, digits, out_of)) in enumerate(
    (model, chart) for chart in [
        ("seconds per photo", "less is better", "seconds_per_photo", " s", 1, 1),
        ("expected things found", "more is better", "found_of_152", " %", 0, 1.52),
    ] for model in SIZES
):
    sizes = model["picture_sizes"]
    bars(picture, at % 2 * (WIDE / 2 + 15), 58 + at // 2 * 155, f"{model['name']}: {what}", better,
         [size[name] / out_of for size in sizes.values()], unit, digits, [f"{edge} pixels" for edge in sizes], left=90)
picture.save("picture-sizes")
