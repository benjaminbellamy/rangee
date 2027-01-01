#!/usr/bin/env python3
"""Writes the reference of the Lua scripts, out of the tree of the script
editor (rangee/src/script_tree.rs) and its translations (rangee/po).

    python3 docs/write-lua-reference.py

writes docs/<language>/lua-reference.md, which the application shows too, and
the same as pages of the website. To run each time the tree or its
translations change. Needs msgfmt, of gettext.
"""
import gettext
import html
import io
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
LANGUAGES = {"en": "English", "de": "Deutsch", "es": "Español", "fr": "Français", "it": "Italiano", "nl": "Nederlands"}
# Its title, its contents, its introduction and the way back to the manual.
SAID = {
    "en": ("Lua reference", "Contents", "All that a script can use in *rangée*, each with an example. How to write a script and run it is told in [the documentation](rangee.md#scripts).", "What follows `-->` in an example is what it prints."),
    "de": ("Lua-Referenz", "Inhalt", "Alles, was ein Skript in *rangée* verwenden kann, jeweils mit einem Beispiel. Wie man ein Skript schreibt und ausführt, steht in [der Dokumentation](rangee.md#skripte).", "Was in einem Beispiel auf `-->` folgt, ist das, was es ausgibt."),
    "es": ("Referencia de Lua", "Índice", "Todo lo que un script puede usar en *rangée*, cada cosa con un ejemplo. Cómo escribir un script y ejecutarlo se explica en [la documentación](rangee.md#scripts).", "Lo que sigue a `-->` en un ejemplo es lo que muestra."),
    "fr": ("Référence Lua", "Sommaire", "Tout ce qu’un script peut utiliser dans *rangée*, avec chaque fois un exemple. Comment écrire un script et le lancer est expliqué dans [la documentation](rangee.md#scripts).", "Ce qui suit `-->` dans un exemple est ce qu’il affiche."),
    "it": ("Riferimento Lua", "Indice", "Tutto ciò che uno script può usare in *rangée*, ogni volta con un esempio. Come scrivere uno script ed eseguirlo è spiegato nella [documentazione](rangee.md#script).", "Ciò che segue `-->` in un esempio è quello che mostra."),
    "nl": ("Lua-naslag", "Inhoud", "Alles wat een script in *rangée* kan gebruiken, telkens met een voorbeeld. Hoe u een script schrijft en uitvoert, staat in [de documentatie](rangee.md#scripts).", "Wat in een voorbeeld op `-->` volgt, is wat het toont."),
}
# What the picture at the top of every document is, for who cannot see it.
MASCOT = {
    "en": "The mascot of rangée",
    "fr": "La mascotte de rangée",
    "de": "Das Maskottchen von rangée",
    "es": "La mascota de rangée",
    "it": "La mascotte di rangée",
    "nl": "De mascotte van rangée",
}
TEXT = r'"((?:[^"\\]|\\.)*)"'
PIECE = re.compile(
    rf"word\(\s*{TEXT},\s*{TEXT},\s*tr\(\s*{TEXT},?\s*\),\s*{TEXT},?\s*\)"
    rf"|(group\(|title:)\s*tr\(\s*{TEXT},?\s*\)", re.S)


def plain(literal):
    return re.sub(r"\\(.)", lambda found: {"n": "\n", "t": "\t"}.get(found[1], found[1]), literal, flags=re.S)


def groups():
    """The groups of words: the titles they are under, then their words."""
    source = (ROOT / "rangee/src/script_tree.rs").read_text(encoding="utf-8").split("pub fn tree()")[1].split("\n}\n")[0]
    over, found, depth = None, [], None
    for piece in PIECE.finditer(source):
        name, _, about, example, kind, title = piece.groups()
        if name is not None:
            found[-1][1].append((plain(name), plain(about), plain(example)))
        elif kind == "title:":
            over, depth = plain(title), len(source[:piece.start()].rsplit("\n", 1)[1])
        else:
            here = len(source[:piece.start()].rsplit("\n", 1)[1])
            # One that stands beside the last, not in it.
            inside = depth is not None and here > depth
            found.append(([over, plain(title)] if inside else [plain(title)], []))
    assert sum(len(words) for _, words in found) == len(re.findall(r"\bword\(", source)), "a word of the tree was not read"
    return found


def translated(language):
    if language == "en":
        return lambda text: text
    said = subprocess.run(["msgfmt", "-o", "-", ROOT / f"rangee/po/{language}.po"], check=True, capture_output=True).stdout
    catalogue = gettext.GNUTranslations(io.BytesIO(said))

    def tr(text):
        assert text in catalogue._catalog, f"{language} lacks: {text}"
        # Plain spaces, as in the manuals: links name headings by them.
        return catalogue.gettext(text).replace("\u00a0", " ")
    return tr


def anchor(heading):
    """The name a link gives to a heading."""
    return "".join("-" if one == " " else one for one in heading.lower() if one.isalnum() or one in " -_")


def markdown(language, tree):
    tr = translated(language)
    title, contents, about, prints = SAID[language]
    parts = [(" › ".join(map(tr, titles)), words) for titles, words in tree]
    lines = [f"# {title}", "", about, "", prints, "", f"![{MASCOT[language]}](../../bowerbird.svg)", "", f"## {contents}", ""]
    lines += [f"- [{name}](#{anchor(name)})" for name, _ in parts]
    for name, words in parts:
        lines += ["", f"## {name}"]
        for word, told, example in words:
            lines += ["", f"### `{word}`", "", tr(told) + ".", "", "```lua", example, "```"]
    return "\n".join(lines) + "\n"


def inline(text):
    """Words of the Markdown as HTML; the manual itself is read on GitHub."""
    shown = html.escape(text, quote=False)
    shown = re.sub(r"`([^`]+)`", r"<code>\1</code>", shown)
    shown = re.sub(r"\*([^*]+)\*", r"<em>\1</em>", shown)
    return re.sub(r"\[([^\]]+)\]\(([^)]+)\)", r'<a href="\2">\1</a>', shown)


STYLE = """:root { color-scheme: light dark; --page: light-dark(#fff, #1d0a12); --text: light-dark(#2b0b18, #fbeaf0); --link: light-dark(#a8255a, #ff9fc2); --code: light-dark(#fdf0f5, #321320); }
* { box-sizing: border-box; }
html { scroll-padding-top: 16px; }
body { margin: 0; background: var(--page); color: var(--text); font: 17px/1.6 system-ui, sans-serif; }
header, main { padding-inline: max(6vw, 20px); }
header { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 14px; padding-block: 20px; font-size: 24px; font-weight: 700; }
header img { width: 44px; height: 44px; }
header a { color: inherit; text-decoration: none; }
header nav { display: flex; flex-wrap: wrap; gap: 4px 16px; margin-left: auto; font-size: 16px; font-weight: 400; }
header nav a { color: var(--link); text-decoration: underline; }
header [aria-current] { color: var(--text); font-weight: 700; text-decoration: none; }
main { max-width: 1000px; padding-bottom: 64px; }
h1 { margin: 24px 0 16px; font-size: clamp(30px, 5vw, 44px); line-height: 1.1; }
h2 { margin: 52px 0 8px; font-size: 26px; line-height: 1.2; }
h3 { margin: 30px 0 4px; font-size: 18px; }
p { max-width: 65ch; margin: 0 0 10px; }
li { margin-bottom: 4px; }
code { font-family: ui-monospace, monospace; overflow-wrap: anywhere; }
pre { margin: 0; padding: 12px 16px; border-radius: 8px; background: var(--code); overflow-x: auto; font-size: 15px; line-height: 1.5; }
pre .remark { color: light-dark(#6b5560, #b79aa8); }
pre .text { color: light-dark(#0b6b3a, #8fe0a8); }
pre .word { color: light-dark(#a8255a, #ff9fc2); font-weight: 600; }
pre .number { color: light-dark(#6a35b0, #cdb0ff); }
a { color: var(--link); }
a:focus-visible { outline: 3px solid var(--link); outline-offset: 3px; }"""


# In this order: nothing inside a remark or a text is looked at again.
LUA = re.compile(
    r"(?P<remark>--[^\n]*)"
    r"|(?P<text>\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])*')"
    r"|(?P<word>\b(?:and|break|do|else|elseif|end|false|for|function|goto|if|in|local|nil|not|or|repeat|return|then|true|until|while)\b)"
    r"|(?P<number>\b\d+(?:\.\d+)?\b)")


def coloured(code):
    """Lua with its words in colours, as HTML."""
    shown, at = [], 0
    for found in LUA.finditer(code):
        shown.append(html.escape(code[at:found.start()], quote=False))
        shown.append(f'<span class="{found.lastgroup}">{html.escape(found[0], quote=False)}</span>')
        at = found.end()
    return "".join(shown) + html.escape(code[at:], quote=False)


def page(name, language, text):
    """The Markdown of the reference as a page of the website, alone."""
    title = SAID[language][0]
    manual = f"https://github.com/benjaminbellamy/rangee/blob/main/docs/{language}/rangee.md"
    # With code left out, a blank line ends each part.
    body, at, lines = [], 0, text.replace("](rangee.md", f"]({manual}").split("\n")
    while at < len(lines):
        line = lines[at]
        if line == "```lua":
            end = lines.index("```", at)
            body.append("<pre tabindex=\"0\"><code>" + coloured("\n".join(lines[at + 1:end])) + "</code></pre>")
            at = end
        elif line.startswith("#"):
            marks, heading = line.split(" ", 1)
            level = len(marks)
            named = f' id="{html.escape(anchor(heading))}"' if level == 2 else ""
            body.append(f"<h{level}{named}>{inline(heading)}</h{level}>")
        elif line.startswith("!["):
            body.append(f'<p><img src="bowerbird.svg" width="150" alt="{html.escape(MASCOT[language])}"></p>')
        elif line.startswith("- "):
            end = at
            while lines[end].startswith("- "):
                end += 1
            body.append("<ul>\n" + "\n".join(f"<li>{inline(item[2:])}</li>" for item in lines[at:end]) + "\n</ul>")
            at = end - 1
        elif line:
            body.append(f"<p>{inline(line)}</p>")
        at += 1
    others = "\n".join(
        f'<a href="{name(other)}" lang="{other}" hreflang="{other}"{" aria-current=\"page\"" if other == language else ""}>{called}</a>'
        for other, called in LANGUAGES.items())
    return f"""<!doctype html>
<html lang="{language}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · rangée</title>
<link rel="icon" href="rangee.svg" type="image/svg+xml">
<style>
{STYLE}
</style>
</head>
<body>
<header><a href="./"><img src="rangee.svg" alt=""></a><a href="./">rangée</a>
<nav>
{others}
</nav></header>
<main>
{chr(10).join(body)}
</main>
</body>
</html>
"""


def main():
    tree = groups()

    def name(language):
        return "lua-reference.html" if language == "en" else f"lua-reference.{language}.html"
    for language in LANGUAGES:
        text = markdown(language, tree)
        (ROOT / "docs" / language / "lua-reference.md").write_text(text, encoding="utf-8")
        (ROOT / "website" / name(language)).write_text(page(name, language, text), encoding="utf-8")


main()
