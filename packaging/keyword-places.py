#!/usr/bin/env python3
"""Writes rangee-core/keywords/places.tsv: where each word of
open-images.tsv stands in the tree of keywords, so that rangée sorts them
without asking a model. To be run by hand when that list or the groups of
the tree change:

    packaging/keyword-places.py <folder> <model>

A model of Ollama, on this computer, sorts the words that `folder` does not
hold the place of yet; keyword-place-corrections.txt then has the last
word."""

import json
import pathlib
import re
import sys
import urllib.request

HERE = pathlib.Path(__file__).parent
KEYWORDS = HERE.parent / "rangee-core/keywords"
TREE = HERE.parent / "rangee-core/src/keyword_tree.rs"
CORRECTIONS = HERE / "keyword-place-corrections.txt"
OLLAMA = "http://localhost:11434/api/generate"
# Asked about more, a model puts most of them where it began.
AT_ONCE = 10


def groups():
    """The groups of the tree, "Object/Food", each with its examples."""
    source = TREE.read_text(encoding="utf-8")
    source = source[source.index("pub fn first_groups") : source.index("fn last_group")]
    found = {}
    for branch, held in re.findall(r"Branch::(\w+) => &\[(.*?)\],?\n", source, re.S):
        for group, examples in re.findall(r'\(\s*"([^"]*)",\s*"([^"]*)",?\s*\)', held):
            found[f"{branch}/{group}".rstrip("/")] = examples
    return found


def asked(model, words, choices):
    told = "".join(f"{choice}: {examples}\n" for choice, examples in choices.items())
    question = {
        "model": model,
        "stream": False,
        "prompt": f"Categories:\n{told}\nGive the category of each of these words, "
        f"as JSON: {', '.join(words)}",
        "options": {"temperature": 0, "num_ctx": 2048, "num_predict": 600},
        "format": {
            "type": "object",
            "properties": {word: {"type": "string", "enum": list(choices)} for word in words},
            "required": words,
        },
    }
    request = urllib.request.Request(OLLAMA, json.dumps(question).encode())
    with urllib.request.urlopen(request, timeout=300) as answer:
        return json.loads(json.load(answer)["response"])


def corrections(words, choices):
    """Lines of `Object/Food: bread, cake`."""
    corrected = {}
    for line in CORRECTIONS.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        place, _, moved = line.partition(": ")
        for word in moved.split(", "):
            if place not in choices or word not in words or word in corrected:
                raise SystemExit(f"cannot correct {word!r} to {place!r}")
            corrected[word] = place
    return corrected


def main():
    folder, model = pathlib.Path(sys.argv[1]), sys.argv[2]
    lines = (KEYWORDS / "open-images.tsv").read_text(encoding="utf-8").splitlines()
    words = [line.split("\t")[0] for line in lines if not line.startswith("#")]
    choices = groups()
    kept = folder / "places.json"
    places = json.loads(kept.read_text(encoding="utf-8")) if kept.exists() else {}
    missing = [word for word in words if places.get(word) not in choices]
    for start in range(0, len(missing), AT_ONCE):
        places |= asked(model, missing[start : start + AT_ONCE], choices)
        kept.write_text(json.dumps(places, ensure_ascii=False), encoding="utf-8")
        print(f"{start + AT_ONCE} / {len(missing)}", flush=True)
    places |= corrections(set(words), choices)
    text = "# Made by packaging/keyword-places.py; do not edit by hand.\n"
    text += "".join(f"{word}\t{places[word]}\n" for word in words)
    (KEYWORDS / "places.tsv").write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
