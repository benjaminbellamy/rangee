#!/usr/bin/env python3
"""Collects the texts to translate from the source of the interface.

Prints a gettext template (.pot) with every text given to `tr` or
`ngettext`, as it is or by the name of a constant. The xgettext of gettext only reads Rust from version 0.24.

Usage: packaging/collect-texts.py > rangee/po/rangee.pot
"""

import pathlib
import re
import sys

SOURCES = pathlib.Path(__file__).resolve().parent.parent / "rangee" / "src"
CALL = re.compile(r"\b(tr|ngettext)\s*\(\s*")
CONSTANT = re.compile(r"[A-Z][A-Z0-9_]*\b")
ESCAPES = {"n": "\n", "t": "\t", '"': '"', "\\": "\\", "'": "'", "0": "\0"}


def literal(source, start):
    """The string literal at `start` and where it ends, or None."""
    if source[start] != '"':
        return None
    text, at = [], start + 1
    while source[at] != '"':
        if source[at] != "\\":
            text.append(source[at])
            at += 1
            continue
        following = source[at + 1]
        if following == "u":
            end = source.index("}", at)
            text.append(chr(int(source[at + 3 : end], 16)))
            at = end + 1
        elif following == "\n":
            # A backslash at the end of a line joins it to the next.
            at += 2
            while source[at].isspace():
                at += 1
        elif following in ESCAPES:
            text.append(ESCAPES[following])
            at += 2
        else:
            sys.exit(f"unknown escape \\{following}")
    return "".join(text), at + 1


def quoted(text):
    escaped = text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    return f'"{escaped}"'


def main():
    singular, plural = {}, {}
    for path in sorted(SOURCES.glob("*.rs")):
        source = path.read_text(encoding="utf-8")
        for call in CALL.finditer(source):
            first = literal(source, call.end())
            named = first is None and CONSTANT.match(source, call.end())
            if named:
                value = re.search(
                    rf'const {named.group()}: &str =\s*(?=")', source
                )
                first = value and literal(source, value.end())
            if not first:
                continue
            if call.group(1) == "tr":
                singular.setdefault(first[0])
                continue
            comma = re.compile(r"\s*,\s*").match(source, first[1])
            second = comma and literal(source, comma.end())
            if not second:
                sys.exit(f"{path.name}: ngettext without two texts: {first[0]!r}")
            plural.setdefault(first[0], second[0])
    print('msgid ""\nmsgstr ""\n"Content-Type: text/plain; charset=UTF-8\\n"\n')
    for text in singular:
        if text not in plural:
            print(f'msgid {quoted(text)}\nmsgstr ""\n')
    for text, many in plural.items():
        print(f"msgid {quoted(text)}\nmsgid_plural {quoted(many)}")
        print('msgstr[0] ""\nmsgstr[1] ""\n')


if __name__ == "__main__":
    main()
