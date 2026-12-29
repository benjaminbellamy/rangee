#!/usr/bin/env python3
"""Draws the graphs and the coloured tables of docs/models.md, in
docs/models, out of the numbers below. They have no background, and colours
of their own on a dark page.
"""
import html
import pathlib

OUT = pathlib.Path(__file__).parent / "models"
INK, SOFT, GRID = "#1f2328", "#57606a", "#d0d7de"
BIG, SMALL, SEER = "#257de0", "#f47230", "#00b894"
# The grounds of the cells: the best of the row, close to it, far from it.
BEST, CLOSE, FAR = "#c9efd2", "#fdeeb5", "#fbd0cd"
DARK = {
    INK: "#e8eaed", SOFT: "#a9b1ba", GRID: "#3d444d",
    BIG: "#338ced", SMALL: "#e76624", SEER: "#00a888",
    BEST: "#1c4b2b", CLOSE: "#57480c", FAR: "#642826",
}
MODELS = [("qwen3.5:9b", BIG), ("qwen3.5:4b", SMALL), ("qwen3-vl:4b-instruct", SEER)]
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


def level(value, best, more_is_better):
    """How a cell is coloured: up to half as much again as the best is close."""
    if value == best:
        return BEST
    if min(value, best) <= 0:
        return FAR
    return CLOSE if (best / value if more_is_better else value / best) <= 1.51 else FAR


def table(name, title, heads, rows):
    """Each row: what it tells, whether more is better, then for each column
    a number and how it is written."""
    picture = Picture(title)
    first = 300
    wide = (WIDE - first) / len(heads)
    x = 0
    for color, said in ((BEST, "the best"), (CLOSE, "close to it"), (FAR, "far from it")):
        picture.rect(x, 38, 14, 14, color, 3)
        picture.text(x + 20, 50, said, size=12, color=SOFT)
        x += 40 + 7 * len(said)
    for at, lines in enumerate(heads):
        for row, said in enumerate(lines):
            picture.text(first + (at + 0.5) * wide, 78 + row * 17, said, size=13, bold=row == 0, anchor="middle")
    top = 78 + (max(map(len, heads)) - 1) * 17 + 12
    for what, more, cells in rows:
        best = (max if more else min)(value for value, _ in cells)
        picture.text(0, top + 21, what)
        for at, (value, said) in enumerate(cells):
            color = level(value, best, more)
            picture.rect(first + at * wide + 1, top + 1, wide - 2, 30, color, 4)
            picture.text(first + (at + 0.5) * wide, top + 21, said, bold=color == BEST, anchor="middle")
        top += 32
    picture.save(name)


table("summary", "The three choices", [
    ("A", "qwen3.5:9b", "for both"),
    ("B", "qwen3.5:4b", "for both"),
    ("C", "qwen3-vl:4b-instruct", "and qwen3.5:4b"),
], [
    ("1,000 photos", False, [(45, "45 min"), (37, "37 min"), (30, "30 min")]),
    ("Energy for 1,000 photos", False, [(38, "38 Wh"), (30, "30 Wh"), (26, "26 Wh")]),
    ("Expected things found", True, [(51, "51 of 66"), (51, "51 of 66"), (55, "55 of 66")]),
    ("Keywords plainly wrong", False, [(0, "0 of 89"), (0, "0 of 87"), (5, "5 of 113")]),
    ("Captions with a plain mistake", False, [(1, "1 of 24"), (1, "1 of 24"), (5, "5 of 24")]),
    ("Writing, in tokens per second", True, [(40, "40"), (63, "63"), (26, "26")]),
    ("Memory needed on the card", False, [(6.3, "6.3 GB"), (3.9, "3.9 GB"), (8.1, "8.1 GB")]),
])
table("photos-table", "Looking at photos", [(name,) for name, _ in MODELS], [
    ("Time per photo", False, [(2.7, "2.7 s"), (2.2, "2.2 s"), (1.8, "1.8 s")]),
    ("Energy per photo, card only", False, [(135, "135 J"), (108, "108 J"), (94, "94 J")]),
    ("Expected things found", True, [(51, "51 of 66"), (51, "51 of 66"), (55, "55 of 66")]),
    ("Keywords plainly wrong", False, [(0, "0 of 89"), (0, "0 of 87"), (5, "5 of 113")]),
    ("Captions with a plain mistake", False, [(1, "1 of 24"), (1, "1 of 24"), (5, "5 of 24")]),
    ("Same answer when asked again", True, [(12, "12 of 12"), (12, "12 of 12"), (8, "8 of 12")]),
    ("Answers that failed or were cut", False, [(0, "0 of 36")] * 3),
])
TEXTS = [
    ("The line of a memory", 1.0, 0.6),
    ("A post", 1.1, 0.7),
    ("A translation", 1.3, 0.8),
    ("A sentence in the address bar", 2.4, 1.8),
    ("Sorting 10 keywords", 3.1, 2.0),
    ("A page for Commons, 3 languages", 12, 6),
]
table("texts-table", "Writing texts", [(name,) for name, _ in MODELS[:2]], [
    (what, False, [(big, f"{big:g} s"), (small, f"{small:g} s")]) for what, big, small in TEXTS
] + [
    ("Keywords in the right branch", True, [(39, "39 of 40"), (40, "40 of 40")]),
    ("Address bar fully understood", True, [(5, "5 of 8"), (7, "7 of 8")]),
    ("Answers that failed or were cut", False, [(0, "0 of 34")] * 2),
])

# One small graph for each thing measured: their units differ.
picture = Picture("Looking at photos: speed, energy, quality")
picture.legend(0, 52, MODELS)
for at, (what, better, unit, values) in enumerate([
    ("Minutes for 1,000 photos", "less is better", "", (45, 37, 30)),
    ("Watt-hours for 1,000 photos", "less is better", "", (38, 30, 26)),
    ("Expected things found", "more is better", " %", (77, 77, 83)),
    ("Captions with a mistake", "less is better", " %", (4, 4, 21)),
]):
    x, y = at % 2 * (WIDE / 2 + 15), 90 + at // 2 * 145
    picture.text(x, y, what, bold=True)
    picture.text(x, y + 17, better, size=12, color=SOFT)
    full = 100 if unit else max(values)
    for row, (value, (_, color)) in enumerate(zip(values, MODELS)):
        long = value / full * 350
        picture.bar(x, y + 28 + row * 24, long, 20, color)
        picture.text(x + long + 8, y + 43 + row * 24, f"{value}{unit}", size=13)
    picture.line(x, y + 26, x, y + 98, SOFT)
picture.save("photos")

picture = Picture("Writing texts: seconds for each, less is better")
picture.legend(0, 52, MODELS[:2])
y = 76
for what, *seconds in TEXTS:
    picture.text(245, y + 25, what, anchor="end")
    for row, (value, (_, color)) in enumerate(zip(seconds, MODELS)):
        long = value / 12 * 550
        picture.bar(260, y + row * 20, long, 18, color)
        picture.text(268 + long, y + 14 + row * 20, f"{value:g}", size=13)
    y += 52
picture.line(260, 72, 260, y - 10, SOFT)
picture.save("texts")

picture = Picture("Memory needed on the graphics card")
picture.legend(0, 52, MODELS)
GB = 62
CARD = 280 + 8 * GB
for row, (what, needs) in enumerate([
    ("A: qwen3.5:9b for both", [(6.3, BIG)]),
    ("B: qwen3.5:4b for both", [(3.9, SMALL)]),
    ("C: two models", [(4.2, SEER), (3.9, SMALL)]),
]):
    y, x = 100 + row * 38, 280
    picture.text(265, y + 17, what, anchor="end")
    for value, color in needs[:-1]:
        picture.rect(x, y, value * GB - 2, 24, color)
        x += value * GB
    picture.bar(x, y, needs[-1][0] * GB, 24, needs[-1][1])
    picture.text(x + needs[-1][0] * GB + 12, y + 17, f"{sum(value for value, _ in needs):.1f} GB", size=13)
picture.line(280, 94, 280, 206, SOFT)
picture.line(CARD, 94, CARD, 206, SOFT, 1.5, dashed=True)
picture.text(CARD, 86, "the card: 8 GB", size=12, anchor="middle", color=SOFT)
picture.save("memory")
