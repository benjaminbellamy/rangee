#!/usr/bin/env python3
"""Draws docs/<language>/lua-cheatsheet.pdf out of the Markdown beside it:
A4 pages in two columns, to print.

    python3 docs/draw-cheatsheet.py en

Needs Pango and Cairo for Python (python3-gi, python3-gi-cairo).
"""
import html
import pathlib
import re
import sys

import cairo
import gi

gi.require_version("Pango", "1.0")
gi.require_version("PangoCairo", "1.0")
from gi.repository import Pango, PangoCairo

WIDE, TALL, EDGE, GAP = 595.28, 841.89, 32, 18
COLUMN = (WIDE - 2 * EDGE - GAP) / 2
WORDS, CODE = "Ubuntu Sans", "Ubuntu Sans Mono"
INK, SOFT, ACCENT, NOTE = "#1f2328", "#57606a", "#c4123a", "#6b7280"
GROUND, RULE = "#f4f5f7", "#d8dce1"
KEYWORDS = r"and|break|do|else|elseif|end|false|for|function|if|in|local|nil|not|or|return|then|true|while"


def ink(context, color):
    context.set_source_rgb(*(int(color[at:at + 2], 16) / 255 for at in (1, 3, 5)))


def coloured(line):
    """A line of Lua, its notes, texts and own words apart."""
    parts = re.compile(rf"""(--.*$)|("[^"]*")|(\b(?:{KEYWORDS})\b)""")
    shown, at = "", 0
    for found in parts.finditer(line):
        shown += html.escape(line[at:found.start()])
        color = NOTE if found[1] else "#0b6b3a" if found[2] else ACCENT
        shown += f'<span foreground="{color}">{html.escape(found[0])}</span>'
        at = found.end()
    return shown + html.escape(line[at:])


def marked_up(text):
    """Words, with their `code`, **bold** and *italic*."""
    pieces = re.split(r"(`[^`]+`)", text)
    shown = ""
    for piece in pieces:
        if piece.startswith("`") and len(piece) > 1:
            shown += f'<span font_family="{CODE}" size="92%" foreground="#24435c">{html.escape(piece[1:-1])}</span>'
        else:
            bold = re.sub(r"\*\*(.+?)\*\*(?!\*)", r"<b>\1</b>", html.escape(piece))
            shown += re.sub(r"\*(.+?)\*", r"<i>\1</i>", bold)
    return shown


def blocks(text):
    """The parts of the Markdown: (kind, content)."""
    lines, at = text.splitlines(), 0
    while at < len(lines):
        line = lines[at]
        if line.startswith("```"):
            end = lines.index("```", at + 1)
            yield ("lua" if line == "```lua" else "code"), lines[at + 1:end]
            at = end + 1
        elif line.startswith("#"):
            level, title = line.split(" ", 1)
            yield f"h{len(level)}", title
            at += 1
        elif line.startswith("|"):
            end = at
            while end < len(lines) and lines[end].startswith("|"):
                end += 1
            rows = [[cell.strip() for cell in row.strip("|").split(" | ")] for row in lines[at:end]]
            yield "table", rows[2:]
            at = end
        elif line.strip():
            end = at + 1
            while end < len(lines) and lines[end].strip() and not re.match(r"- |#|\||```", lines[end]):
                end += 1
            words = " ".join(part.strip() for part in lines[at:end])
            yield ("item", words[2:]) if words.startswith("- ") else ("words", words)
            at = end
        else:
            at += 1


class Sheet:
    def __init__(self, path, title):
        self.surface = cairo.PDFSurface(str(path), WIDE, TALL)
        self.surface.set_metadata(cairo.PDFMetadata.TITLE, title)
        self.surface.set_metadata(cairo.PDFMetadata.CREATE_DATE, "")
        self.context = cairo.Context(self.surface)
        self.column, self.top, self.y = 0, EDGE, EDGE

    def layout(self, markup, wide, size, family=WORDS):
        layout = PangoCairo.create_layout(self.context)
        # Sizes are those of the paper.
        PangoCairo.context_set_resolution(layout.get_context(), 72)
        layout.set_font_description(Pango.FontDescription(f"{family} {size}"))
        layout.set_width(int(wide * Pango.SCALE))
        layout.set_wrap(Pango.WrapMode.WORD_CHAR)
        layout.set_markup(markup, -1)
        return layout, layout.get_pixel_extents()[1].height

    @property
    def x(self):
        return EDGE + self.column * (COLUMN + GAP)

    def room(self, tall):
        """Goes to the next column, or page, when this does not fit."""
        if self.y + tall <= TALL - EDGE:
            return
        if self.column == 0:
            self.column = 1
        else:
            self.surface.show_page()
            self.column, self.top = 0, EDGE
        self.y = self.top

    def show(self, layout, x, y, color=INK):
        ink(self.context, color)
        self.context.move_to(x, y)
        PangoCairo.show_layout(self.context, layout)

    def ground(self, x, y, wide, tall, color):
        ink(self.context, color)
        self.context.rectangle(x, y, wide, tall)
        self.context.fill()

    def takes(self, kind, content):
        """About how high a part is, for what introduces it to stay with it."""
        if kind == "table":
            return 15 * len(content)
        # Words often introduce something themselves.
        return 11 * len(content) + 12 if kind in ("lua", "code") else 90

    def title(self, words, about):
        layout, tall = self.layout(f"<b>{marked_up(words)}</b>", WIDE - 2 * EDGE, 22)
        self.show(layout, EDGE, EDGE - 4, ACCENT)
        lead, more = self.layout(marked_up(about), WIDE - 2 * EDGE, 10)
        self.show(lead, EDGE, EDGE + tall, SOFT)
        self.top = self.y = EDGE + tall + more + 8

    def draw(self, kind, content, follows):
        if kind == "h2":
            layout, tall = self.layout(f"<b>{marked_up(content)}</b>", COLUMN, 13)
            # A title is not left alone at the foot of a column.
            self.y += 7 if self.y > self.top else 0
            self.room(tall + 6 + follows)
            self.show(layout, self.x, self.y, ACCENT)
            self.ground(self.x, self.y + tall + 1, COLUMN, .8, ACCENT)
            self.y += tall + 5
        elif kind in ("words", "item"):
            aside = 8 if kind == "item" else 0
            layout, tall = self.layout(marked_up(content), COLUMN - aside, 9.2)
            self.room(tall + 3 + (follows if kind == "words" and content.endswith(":") else 0))
            if aside:
                self.ground(self.x + 1, self.y + 4.5, 2.6, 2.6, ACCENT)
            self.show(layout, self.x + aside, self.y)
            self.y += tall + 3
        elif kind in ("lua", "code"):
            shown = "\n".join(map(coloured if kind == "lua" else html.escape, content))
            layout, tall = self.layout(shown, COLUMN - 12, 8.4, CODE)
            self.room(tall + 8)
            self.ground(self.x, self.y, COLUMN, tall + 7, GROUND)
            self.show(layout, self.x + 6, self.y + 3.5)
            self.y += tall + 12
        elif kind == "table":
            first = COLUMN * .6
            rows = []
            for left, right in content:
                one, tall = self.layout(marked_up(left), first - 4, 8.8)
                two, more = self.layout(marked_up(right), COLUMN - first, 8.8)
                rows.append((one, two, max(tall, more)))
            for one, two, tall in rows:
                self.show(one, self.x, self.y)
                self.show(two, self.x + first, self.y)
                self.ground(self.x, self.y + tall + 1, COLUMN, .4, RULE)
                self.y += tall + 2.5
            self.y += 3


def main(language):
    source = pathlib.Path(__file__).parent / language / "lua-cheatsheet.md"
    parts = list(blocks(source.read_text(encoding="utf-8")))
    (_, title), (_, about), *rest = parts
    sheet = Sheet(source.with_suffix(".pdf"), title.replace("*", ""))
    sheet.title(title, about)
    for at, (kind, content) in enumerate(rest):
        after = rest[at + 1] if at + 1 < len(rest) else ("", "")
        follows = sheet.takes(*after)
        sheet.draw(kind, content, follows)
    sheet.surface.finish()


main(sys.argv[1])
