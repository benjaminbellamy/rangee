#!/usr/bin/env python3
"""Draws the graphs and the coloured tables of docs/models.md, in
docs/models, out of docs/models/results.json. They have no background, and
colours of their own on a dark page.
"""
import html
import pathlib
import sys

sys.dont_write_bytecode = True
from benchmark import BEST, CLOSE, DARK_GROUNDS, FAR, MODELS, grounds, head

OUT = pathlib.Path(__file__).parent / "models"
INK, SOFT, GRID = "#1f2328", "#57606a", "#d0d7de"
BLUE, ORANGE = "#257de0", "#f47230"
DARK = {
    INK: "#e8eaed", SOFT: "#a9b1ba", GRID: "#3d444d",
    BLUE: "#338ced", ORANGE: "#e76624",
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
    counted("Other captions in bad language", "captions_bad_language", 40),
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

# One small graph for each thing measured: their units differ.
picture = Picture("Looking at photos: speed, energy, quality")
for at, (what, better, unit, values) in enumerate([
    ("Minutes for 1,000 photos", "less is better", "", [model["seconds_per_photo"] * 1000 / 60 for model in MODELS]),
    ("Watt-hours for 1,000 photos, graphics card only", "less is better", "", [model["wh_per_1000_photos"] for model in MODELS]),
    ("Expected things found", "more is better", " %", [model["found_of_152"] / 1.52 for model in MODELS]),
    ("Captions with a mistake, in six languages", "less is better", " %", [(model["captions_wrong_english_of_40"] + model["captions_wrong_others_of_40"]) / 0.8 for model in MODELS]),
]):
    x, y = at % 2 * (WIDE / 2 + 15), 58 + at // 2 * 245
    picture.text(x, y, what, bold=True)
    picture.text(x, y + 17, better, size=12, color=SOFT)
    left = x + 150
    for row, (value, model) in enumerate(zip(values, MODELS)):
        long = value / max(values) * 205
        picture.text(left - 8, y + 42 + row * 23, model["name"], size=12, anchor="end")
        picture.bar(left, y + 28 + row * 23, long, 19, BLUE)
        picture.text(left + long + 8, y + 42 + row * 23, f"{value:.0f}{unit}", size=13)
    picture.line(left, y + 26, left, y + 212, SOFT)
picture.save("photos")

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
