// The search of the documentation, in the browser: nothing typed is sent.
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
