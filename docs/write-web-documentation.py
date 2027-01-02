#!/usr/bin/env python3
"""Writes the documentation as web pages that look and work like the window of
the application (rangee/src/manual.rs), out of the same documents.

    python3 docs/write-web-documentation.py FOLDER

fills FOLDER, which is the `documentation` folder of the website: a folder per
language, its three pages and their pictures. Nothing on a page comes from
another website. To run each time the documents change. Needs msgfmt, of
gettext.
"""
import gettext
import html
import io
import json
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
# In the order of the application.
LANGUAGES = {"en": "English", "fr": "Français", "de": "Deutsch", "es": "Español", "it": "Italiano", "nl": "Nederlands"}
# Each document, its page, and why one would open it, as the application says.
PAGES = {
    "rangee.md": ("index.html", "When you want to know how to do something in rangée"),
    "lua-reference.md": ("lua-reference.html", "When you write a script: every word it can use, with an example"),
    "ai.md": ("ai.html", "When you want to install Ollama and its models, or let an AI assistant in"),
}


def translations(language):
    if language == "en":
        return lambda text: text
    source = ROOT / "rangee/po" / f"{language}.po"
    done = subprocess.run(["msgfmt", "-o", "-", source], check=True, capture_output=True)
    known = gettext.GNUTranslations(io.BytesIO(done.stdout))

    def tr(text):
        assert text in known._catalog, f"{language}: “{text}” is not translated"
        return known.gettext(text)
    return tr


def anchor(heading):
    """The name a link gives to a heading, as `anchor` of manual.rs."""
    return "".join("-" if one == " " else one for one in heading.lower() if one.isalnum() or one in " -")


def parse(document):
    """The blocks of a document, as `parse` of manual.rs."""
    blocks, code, goes_on = [], None, False
    for line in document.splitlines():
        text = line.lstrip()
        if code is not None:
            if text.startswith("```"):
                blocks.append(("code", code[0], "\n".join(code[1:])))
                code = None
            else:
                code.append(line)
            continue
        heading = re.fullmatch(r"(#+) (.*)", text)
        picture = re.fullmatch(r"!\[(.*?)\]\((.*)\)", text)
        item = re.fullmatch(r"(-|\d+\.) (.*)", text)
        if text.startswith("```"):
            code, goes_on = [text == "```lua"], False
        elif not text:
            goes_on = False
        elif heading:
            blocks.append(("heading", len(heading[1]), heading[2]))
            goes_on = False
        elif picture:
            blocks.append(("picture", picture[1], picture[2]))
            goes_on = False
        elif item:
            assert text == line, f"a list in a list: {line}"
            blocks.append(("item", item[1], item[2]))
            goes_on = True
        elif goes_on:
            kind, mark, before = blocks[-1]
            blocks[-1] = (kind, mark, f"{before} {text}")
        else:
            blocks.append(("paragraph", None, text))
            goes_on = True
    return blocks


def without_contents(blocks):
    """Without the list of contents, which the index stands for; its name."""
    starts = [at for at, block in enumerate(blocks) if block[0] == "heading" and block[1] > 1]
    return blocks[starts[0]][2], blocks[:starts[0]] + blocks[starts[1]:]



def address(target):
    """Where a link of the documents leads on the website."""
    file, sign, heading = target.partition("#")
    return PAGES[file][0] + sign + heading if file in PAGES else target


def inline(text):
    """Words of a document as HTML: bold, italic, code and links."""
    out, at, is_open = [], 0, []
    for piece in re.finditer(r"`([^`]+)`|\[([^\]]*)\]\(([^)]*)\)|\*+", text):
        if piece.start() < at:
            continue
        out.append(html.escape(text[at:piece.start()], quote=False))
        at = piece.end()
        if piece[1] is not None:
            out.append(f"<code>{html.escape(piece[1], quote=False)}</code>")
        elif piece[3] is not None:
            out.append(f'<a href="{html.escape(address(piece[3]))}">{inline(piece[2])}</a>')
        else:
            stars = len(piece[0])
            while stars:
                # What opened last closes first.
                if is_open and {"em": 1, "strong": 2}[is_open[-1]] <= stars:
                    tag = is_open.pop()
                    out.append(f"</{tag}>")
                else:
                    tag = "strong" if stars >= 2 and "strong" not in is_open else "em"
                    if tag == "em" and "*" not in text[at:]:
                        out.append("*" * stars)
                        break
                    is_open.append(tag)
                    out.append(f"<{tag}>")
                stars -= {"em": 1, "strong": 2}[tag]
    assert not is_open, f"not closed: {text}"
    return "".join(out) + html.escape(text[at:], quote=False)


def said(text):
    """The same words without their marks."""
    return html.unescape(re.sub(r"<[^>]*>", "", inline(text)))


# What the script editor colours, in this order: nothing inside a remark or a
# text is looked at again.
LUA = re.compile(
    r"(?P<remark>--[^\n]*)"
    r"|(?P<text>\"(?:\\.|[^\"\\\n])*\"|'(?:\\.|[^'\\\n])*')"
    r"|(?P<word>\b(?:and|break|do|else|elseif|end|for|function|goto|if|in|local|not|or|repeat|return|then|until|while)\b)"
    r"|(?P<value>\b(?:false|nil|true)\b)"
    r"|(?P<function>\b(?:(?:coroutine|io|math|os|string|table)\.\w+"
    r"|assert|error|getmetatable|ipairs|load|next|pairs|pcall|print|rawequal|rawget|rawlen|rawset|require|select|setmetatable|tonumber|tostring|type|xpcall)\b)")


def coloured(code):
    shown, at = [], 0
    for found in LUA.finditer(code):
        shown.append(html.escape(code[at:found.start()], quote=False))
        shown.append(f'<span class="{found.lastgroup}">{html.escape(found[0], quote=False)}</span>')
        at = found.end()
    return "".join(shown) + html.escape(code[at:], quote=False)


def size(picture):
    """How large a picture wants to be, so that the page keeps its room."""
    head = re.search(r"<svg[^>]*>", picture.read_text(encoding="utf-8"))[0]
    wide, high = (re.search(rf'\s{name}="([\d.]+)(?:px)?"', head) for name in ("width", "height"))
    if not (wide and high):
        box = re.search(r'viewBox="\S+ \S+ (\S+) (\S+)"', head)
        return round(float(box[1])), round(float(box[2]))
    return round(float(wide[1])), round(float(high[1]))


def laid_out(blocks, folder, shown):
    """The index and the text of a page; `shown` gets its pictures."""
    index, body, names, in_list = [], [], set(), None
    for kind, mark, text in blocks:
        listed = kind == "item" and ("ul" if mark == "-" else "ol")
        if in_list and listed != in_list:
            body.append(f"</{in_list}>")
        if listed and listed != in_list:
            body.append(f"<{listed}>")
        in_list = listed
        if kind == "heading":
            name = anchor(said(text))
            if not name or name in names:
                # Words of Lua such as `#` and `..` have no letter.
                name = f"part-{len(index)}"
            names.add(name)
            body.append(f'<h{mark} id="{name}">{inline(text)}</h{mark}>')
            index.append(f'<a href="#{name}" class="level{mark}">{inline(text)}</a>')
        elif kind == "paragraph":
            body.append(f"<p>{inline(text)}</p>")
        elif kind == "item":
            number = "" if mark == "-" else f' value="{mark[:-1]}"'
            body.append(f"<li{number}>{inline(text)}</li>")
        elif kind == "code":
            body.append(f'<pre tabindex="0"><code>{coloured(text) if mark else html.escape(text, quote=False)}</code></pre>')
        else:
            file = (folder / text).resolve()
            shown.add(file)
            wide, high = size(file)
            at = "../bowerbird.svg" if file.parent == ROOT else file.name
            body.append(f'<img src="{at}" alt="{html.escape(mark)}" width="{wide}" height="{high}">')
    if in_list:
        body.append(f"</{in_list}>")
    return "\n".join(index), "\n".join(body), names


STYLE = """:root {
  color-scheme: light dark;
  --page: light-dark(#fafafb, #222226); --bar: light-dark(#fff, #2e2e32);
  --text: light-dark(#323237, #fff); --dim: light-dark(#6a6a70, #a9a9b0);
  --line: light-dark(#dcdce0, #3d3d43); --button: light-dark(#ebebed, #434348);
  --pressed: light-dark(#d3d3d7, #5c5c63); --accent: light-dark(#a8255a, #ff9fc2);
}
* { box-sizing: border-box; }
html, body { height: 100%; margin: 0; }
body { display: grid; grid-template: auto minmax(0, 1fr) / var(--index, 290px) 1px minmax(0, 1fr); background: var(--page); color: var(--text); font: 15px/1.4 "Adwaita Sans", "Ubuntu Sans", Ubuntu, Cantarell, system-ui, sans-serif; }
a { color: var(--accent); }
:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
header { grid-column: 1 / -1; display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; gap: 6px 12px; min-height: 47px; padding: 6px; background: var(--bar); border-bottom: 1px solid var(--line); }
header div { display: flex; align-items: center; gap: 6px; }
header svg { flex: none; width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
header button, header select, header nav a, header input { height: 34px; border: 0; border-radius: 9px; background: var(--button); color: inherit; font: inherit; }
.field { position: relative; }
.field svg { position: absolute; left: 9px; }
.field input { width: 270px; padding: 0 8px 0 32px; }
header button { display: grid; place-items: center; width: 34px; padding: 0; background: none; cursor: pointer; }
header button:hover:enabled, header nav a:hover, header select:hover { background: var(--pressed); }
header button:disabled { opacity: .4; cursor: default; }
#told { color: var(--dim); white-space: nowrap; }
header nav { display: flex; }
header nav a { display: flex; align-items: center; padding: 0 14px; border-radius: 0; font-weight: 700; text-decoration: none; white-space: nowrap; }
header nav a:first-child { border-radius: 9px 0 0 9px; }
header nav a:last-child { border-radius: 0 9px 9px 0; }
header nav a + a { border-left: 1px solid var(--line); }
header nav [aria-current] { background: var(--pressed); }
.end { justify-content: flex-end; }
.end svg { stroke: none; fill: currentColor; }
.end select { padding: 0 8px; font-weight: 700; }
.end a { display: flex; margin-left: 6px; }
#open-index { display: none; }
#index, main { overflow: auto; overscroll-behavior: contain; }
#index { padding: 6px; }
#index a { display: block; padding: 5px 8px; border-radius: 6px; color: inherit; text-decoration: none; overflow-wrap: anywhere; }
#index a:hover { background: var(--button); }
#index a:not(.level1, .level2) { padding-left: 24px; color: var(--dim); }
#index a[hidden] { display: none; }
#divider { position: relative; background: var(--line); cursor: col-resize; touch-action: none; }
#divider::after { content: ""; position: absolute; inset: 0 -4px; }
main { outline: none; }
article { max-width: 860px; margin: 0 auto; padding: 18px; }
h1, h2, h3, h4 { margin: 22px 0 10px; line-height: 1.2; }
h1 { margin-top: 0; font-size: 27px; font-weight: 800; }
h2 { font-size: 20px; }
h3, h4 { font-size: 17px; }
p, ul, ol { margin: 0 0 10px; }
ul, ol { padding-left: 26px; }
li { margin-bottom: 10px; }
li::marker { color: inherit; }
code { font-family: "Adwaita Mono", "Ubuntu Sans Mono", "Ubuntu Mono", ui-monospace, monospace; overflow-wrap: anywhere; }
pre { margin: 0 0 10px; padding-left: 12px; overflow-x: auto; }
pre code { overflow-wrap: normal; }
img { display: block; max-width: 100%; height: auto; margin: 0 auto 10px; }
.remark { color: light-dark(#6a696e, #9a9a9a); }
.text { color: light-dark(#1a6f6f, #5bc8af); }
.word { color: light-dark(#b34000, #ffa348); }
.value { color: light-dark(#4e57ba, #a3adde); }
.function { color: light-dark(#1a66c2, #62a0ea); }
::highlight(found) { background: #ffd45a; color: #000; }
::highlight(here) { background: #ff8c2e; color: #000; }
@media (max-width: 1000px) {
  header { grid-template-columns: 1fr auto; }
  header nav { grid-area: 2 / 1 / 3 / -1; justify-self: center; }
}
@media (max-width: 700px) {
  body { grid-template-columns: minmax(0, 1fr); }
  #open-index { display: grid; }
  #index, #divider { display: none; }
  #index.open { display: block; }
  #index.open ~ main { display: none; }
  .field { flex: 1; }
  .field input { width: 100%; font-size: 16px; }
  header > div:first-child { grid-column: 1 / -1; }
  header nav { grid-area: auto; justify-self: start; }
  header nav a { padding: 0 9px; }
  #index a { padding-block: 10px; }
}
@media (max-width: 520px) {
  header nav { grid-column: 1 / -1; }
  .end { grid-column: 1 / -1; justify-content: flex-start; }
}
@media print {
  body { display: block; height: auto; }
  header, #index, #divider { display: none; }
  main { overflow: visible; }
}
"""

# The search is that of manual.rs: `plain`, `wanted` and `found_in` are the
# same, so that the same words find the same texts.
SCRIPT = r"""// The search of the documentation, in the browser: nothing typed is sent.
"use strict";
const field = document.getElementById("search");
const told = document.getElementById("told");
const steps = [document.getElementById("before"), document.getElementById("next")];
const text = document.querySelector("main");
const index = document.getElementById("index");
// How much of the page is left in view above a text found, in pixels.
const ABOVE_FOUND = 60;

const isLetter = (letter) => /[\p{Alphabetic}\p{N}]/u.test(letter);
// A letter or digit as a search sees it: small, without its accent.
const plain = (letter) => [...letter.normalize("NFKD")].filter(isLetter).flatMap((part) => [...part.toLowerCase()]);
const wanted = (search) => search.split(/[^\p{Alphabetic}\p{N}]+/u)
  .map((word) => [...word].flatMap(plain)).filter((word) => word.length > 0);

// The letters of a text, where each is, and whether a word starts there.
function lettersOf(said) {
  const letters = [];
  let inside = false, start = 0;
  for (const letter of said) {
    for (const part of plain(letter)) {
      letters.push({ part, start, end: start + letter.length, first: !inside });
      inside = true;
    }
    inside = isLetter(letter);
    start += letter.length;
  }
  return letters;
}

// Where these words are in a text; nothing unless it holds them all. The
// beginning of a word is enough.
function foundIn(letters, words) {
  const places = [];
  for (const word of words) {
    const before = places.length;
    for (let at = 0; at + word.length <= letters.length; at++) {
      if (!letters[at].first) continue;
      if (word.every((part, more) => letters[at + more].part === part && (more === 0 || !letters[at + more].first))) {
        places.push([letters[at].start, letters[at + word.length - 1].end]);
      }
    }
    if (places.length === before) return [];
  }
  return places;
}

// Each text a search looks in, and the lines of the index that lead to it.
const lines = [...index.querySelectorAll("a")];
const parts = [];
{
  let over = [], heading = 0;
  for (const shown of text.querySelectorAll("h1, h2, h3, h4, p, li, pre")) {
    if (/^H\d$/.test(shown.tagName)) {
      over = [...over.slice(0, Math.max(0, Number(shown.tagName[1]) - 2)), lines[heading++]];
    }
    parts.push({ shown, lines: over, letters: null });
  }
}

let hits = [], at = 0;

// The words found in a text, as ranges: they may go through bold or a link.
function ranges({ shown, places }) {
  const walker = document.createTreeWalker(shown, NodeFilter.SHOW_TEXT);
  const nodes = [];
  let start = 0;
  while (walker.nextNode()) {
    nodes.push([walker.currentNode, start]);
    start += walker.currentNode.length;
  }
  const point = (place, isEnd) => {
    const [node, from] = nodes.findLast(([, from]) => (isEnd ? from < place : from <= place));
    return [node, place - from];
  };
  return places.map(([from, to]) => {
    const range = new Range();
    range.setStart(...point(from, false));
    range.setEnd(...point(to, true));
    return range;
  });
}

function goTo(place, scrolls = true) {
  at = place;
  const searched = wanted(field.value).length > 0;
  told.textContent = hits.length > 0 ? `${at + 1} / ${hits.length}` : searched ? told.dataset.none : "";
  // An older browser marks nothing, and still goes to what is found.
  if (window.Highlight) {
    CSS.highlights.set("found", new Highlight(...hits.filter((_, other) => other !== at).flatMap(ranges)));
    CSS.highlights.set("here", new Highlight(...hits.slice(at, at + 1).flatMap(ranges)));
  }
  if (scrolls && hits.length > 0) {
    text.scrollTop += hits[at].shown.getBoundingClientRect().top - text.getBoundingClientRect().top - ABOVE_FOUND;
  }
}

function search(scrolls = true) {
  const words = wanted(field.value);
  hits = [];
  if (words.length > 0) {
    for (const part of parts) {
      part.letters ??= lettersOf(part.shown.textContent);
      const places = foundIn(part.letters, words);
      if (places.length > 0) hits.push({ ...part, places });
    }
  }
  const leading = new Set(hits.flatMap((hit) => hit.lines));
  for (const line of lines) line.hidden = words.length > 0 && !leading.has(line);
  for (const step of steps) step.disabled = hits.length < 2;
  goTo(0, scrolls);
}

// The first follows the last.
function step(by) {
  if (hits.length > 0) goTo((at + by + hits.length) % hits.length);
}

// The address keeps what is searched, and so do the other pages.
function withSearch(address) {
  const to = new URL(address, location.href);
  if (field.value.trim()) to.searchParams.set("q", field.value);
  else to.searchParams.delete("q");
  return to;
}

function searchNow() {
  clearTimeout(waiting);
  waiting = 0;
  const here = withSearch(location.href);
  here.hash = "";
  history.replaceState(null, "", here);
  index.classList.remove("open");
  search();
}

let waiting = 0;
field.addEventListener("input", () => {
  clearTimeout(waiting);
  waiting = setTimeout(searchNow, 150);
});
field.addEventListener("keydown", (event) => {
  if (event.isComposing) return;
  if (event.key === "Enter") {
    event.preventDefault();
    if (waiting) searchNow();
    else step(event.shiftKey ? -1 : 1);
  } else if (event.key === "Escape") {
    event.preventDefault();
    field.value = "";
    searchNow();
  }
});
steps[0].addEventListener("click", () => step(-1));
steps[1].addEventListener("click", () => step(1));
document.addEventListener("keydown", (event) => {
  // From the field, the search of the browser opens as usual.
  const asks = (event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "f";
  if (asks && document.activeElement !== field) {
    event.preventDefault();
    field.select();
  }
});
document.addEventListener("click", (event) => {
  const link = event.target.closest("a[href]");
  if (!link) return;
  const to = new URL(link.href);
  if (to.pathname === location.pathname) index.classList.remove("open");
  else if (to.origin === location.origin && link.closest("header nav, main")) link.href = withSearch(link.href);
});
document.getElementById("language").addEventListener("change", (event) => {
  location.assign(withSearch(event.target.value));
});
document.getElementById("open-index").addEventListener("click", () => index.classList.toggle("open"));

const divider = document.getElementById("divider");
const widen = (width) => {
  const kept = Math.round(Math.min(Math.max(width, 150), innerWidth / 2));
  document.body.style.setProperty("--index", `${kept}px`);
  divider.setAttribute("aria-valuenow", Math.round((100 * kept) / innerWidth));
};
divider.addEventListener("pointerdown", (event) => divider.setPointerCapture(event.pointerId));
divider.addEventListener("pointermove", (event) => {
  if (divider.hasPointerCapture(event.pointerId)) widen(event.clientX);
});
divider.addEventListener("keydown", (event) => {
  const by = { ArrowLeft: -20, ArrowRight: 20 }[event.key];
  if (by) widen(index.offsetWidth + by);
});

const asked = new URLSearchParams(location.search).get("q");
if (asked) {
  field.value = asked;
  search(!location.hash);
}
// The keys that scroll act on the text at once.
if (!location.hash) text.focus({ preventScroll: true });
"""


def icon(path):
    return f'<svg viewBox="0 0 16 16" aria-hidden="true"><path d="{path}"/></svg>'


def page(language, file, contents, index, body):
    tr = translations(language)

    def told(text):
        return html.escape(tr(text))
    names = (ROOT / "docs" / language / "titles.txt").read_text(encoding="utf-8").splitlines()
    here, title = PAGES[file][0], names[list(PAGES).index(file)]
    choices = "\n".join(
        f'<a href="{"./" if to == "index.html" else to}" title="{told(why)}"{" aria-current=\"page\"" if to == here else ""}>{html.escape(name)}</a>'
        for (to, why), name in zip(PAGES.values(), names, strict=True))
    place = "" if here == "index.html" else here
    languages = "\n".join(
        f'<option value="../{other}/{place}" lang="{other}"{" selected" if other == language else ""}>{called}</option>'
        for other, called in LANGUAGES.items())
    others = "\n".join(f'<link rel="alternate" hreflang="{other}" href="../{other}/{place}">' for other in LANGUAGES)
    # Its second sentence is about a choice the website does not have.
    another = html.escape(tr("For when you would rather read the documentation in another language. Automatic: that of rangée").split(". ")[0])
    translation = ROOT / "rangee/data/icons/scalable/actions/rangee-language-symbolic.svg"
    letters = "".join(re.findall(r"<path[^>]*/>", translation.read_text(encoding="utf-8"))).replace(' fill="#222222"', "")
    return f"""<!doctype html>
<html lang="{language}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(title)} · rangée</title>
<link rel="icon" href="../../rangee.svg" type="image/svg+xml">
{others}
<link rel="stylesheet" href="../documentation.css">
<script src="../documentation.js" defer></script>
</head>
<body>
<header>
<div>
<button id="open-index" type="button" title="{html.escape(contents)}" aria-label="{html.escape(contents)}">{icon("M2 4h12M2 8h12M2 12h12")}</button>
<div class="field" role="search">{icon("M11 6.5a4.5 4.5 0 1 1-9 0 4.5 4.5 0 0 1 9 0zM10 10l4 4")}<input id="search" type="search" autocomplete="off" spellcheck="false" placeholder="{told("Search the documentation")}" aria-label="{told("Search the documentation")}" title="{told("Finds the texts that hold all these words (Ctrl+F). Enter goes to the next one, Shift+Enter to the one before")}"></div>
<button id="before" type="button" disabled title="{told("The one before (Shift+Enter)")}" aria-label="{told("The one before (Shift+Enter)")}">{icon("M2 11l6-6 6 6")}</button>
<button id="next" type="button" disabled title="{told("The next one (Enter)")}" aria-label="{told("The next one (Enter)")}">{icon("M2 5l6 6 6-6")}</button>
<span id="told" role="status" data-none="{told("Not found")}"></span>
</div>
<nav aria-label="{told("Documentation")}">
{choices}
</nav>
<div class="end" title="{another}">
<svg viewBox="0 0 16 16" aria-hidden="true">{letters}</svg>
<select id="language" aria-label="{another}">
{languages}
</select>
<a href="../../" title="rangée"><img src="../../rangee.svg" alt="rangée" width="28" height="28" style="margin:0"></a>
</div>
</header>
<nav id="index" aria-label="{html.escape(contents)}">
{index}
</nav>
<div id="divider" role="separator" aria-orientation="vertical" aria-controls="index" aria-valuenow="25" tabindex="0"></div>
<main tabindex="-1"><article>
{body}
</article></main>
</body>
</html>
"""


def front():
    """The page that leads to the language of the browser."""
    links = "\n".join(f'<li><a href="{code}/" lang="{code}" hreflang="{code}">{name}</a></li>' for code, name in LANGUAGES.items())
    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Documentation · rangée</title>
<link rel="icon" href="../rangee.svg" type="image/svg+xml">
<script>
const written = {json.dumps(list(LANGUAGES))};
const asked = navigator.languages.map((language) => language.split("-")[0]);
location.replace((asked.find((language) => written.includes(language)) ?? "en") + "/" + location.search + location.hash);
</script>
</head>
<body>
<h1>Documentation</h1>
<ul>
{links}
</ul>
</body>
</html>
"""


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = pathlib.Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    (out / "index.html").write_text(front(), encoding="utf-8")
    (out / "documentation.css").write_text(STYLE, encoding="utf-8")
    (out / "documentation.js").write_text(SCRIPT, encoding="utf-8")
    shutil.copy(ROOT / "bowerbird.svg", out)
    for language in LANGUAGES:
        folder = ROOT / "docs" / language
        (out / language).mkdir(exist_ok=True)
        shown, names, written = set(), {}, {}
        for file, (to, _) in PAGES.items():
            contents, blocks = without_contents(parse((folder / file).read_text(encoding="utf-8")))
            index, body, names[to] = laid_out(blocks, folder, shown)
            written[to] = body
            (out / language / to).write_text(page(language, file, contents, index, body), encoding="utf-8")
        for picture in shown - {ROOT / "bowerbird.svg"}:
            shutil.copy(picture, out / language)
        for to, body in written.items():
            for target in re.findall(r'<a href="([^"]*)"', body):
                place, _, heading = html.unescape(target).partition("#")
                if "://" in place:
                    continue
                known = names[place or to]
                assert not heading or heading in known, f"{language}/{to}: {target} leads nowhere"


main()
