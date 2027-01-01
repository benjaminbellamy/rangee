#!/usr/bin/env python3
"""Writes rangee-core/keywords/open-images.tsv, the words a described photo
may get, with their translations. To be run by hand when the list is to be
made again; the first argument is a folder where the downloads are kept.

Every source has a stated licence:
- the word list of the Open Images repository, Apache-2.0;
- the annotations of Open Images V5, CC BY 4.0, of which only the
  identifiers and how often each is seen are used. The longer list of class
  names on the site of Open Images states no licence: it is not used;
- the names and translations of Wikidata, CC0."""

import collections
import csv
import io
import json
import pathlib
import re
import sys
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor

WORDS = "https://raw.githubusercontent.com/openimages/dataset/main/dict.csv"
ANNOTATIONS = "https://storage.googleapis.com/openimages/v5/{}-annotations-{}-imagelabels.csv"
WIKIDATA = "https://query.wikidata.org/sparql"
LANGUAGES = ["fr", "de", "es", "it", "nl"]
AGENT = {"User-Agent": "keyword-list-builder/1.0"}
OUTPUT = pathlib.Path(__file__).parent.parent / "rangee-core/keywords/open-images.tsv"
CORRECTIONS = pathlib.Path(__file__).parent / "keyword-corrections.txt"

# What a thing is, on Wikidata, when it is a make, a model or a made-up
# person: a model that describes a photo guesses these more than it sees them.
LEFT_OUT = re.compile(
    r"\b(brand|trademark|manufacturer|business|company|enterprise|character|fictional"
    r"|concept car|synonym|film|video game|television series|musical group|human being)\b"
    r"|\b(car|automobile|truck|motorcycle|aircraft|device|product|phone|computer|camera"
    r"|locomotive|bus|tractor|rifle|firearm|weapon) (model|series|family|model series)\b"
)
# The Latin names of families and orders.
LATIN = re.compile(r"(aceae|idae|inae|iformes|oidea|ales)$")
# Other names that mean something else in the description of a photo.
MISLEADING = {
    "action", "cabinet", "climber", "hanging", "object", "ramp", "setting", "shot", "side", "stand",
    "stick",
}


def fetched(url, data=None, accept="*/*"):
    failure = None
    for attempt in range(5):
        time.sleep(4 * attempt)
        try:
            request = urllib.request.Request(url, data, AGENT | {"Accept": accept})
            with urllib.request.urlopen(request, timeout=90) as answer:
                return answer.read().decode()
        except OSError as error:
            failure = error
    raise SystemExit(f"{url}: {failure}")


def kept(folder, name, make):
    """What `make` gives, read from the folder when it was made before."""
    path = folder / name
    if not path.exists():
        path.write_text(json.dumps(make(), ensure_ascii=False), encoding="utf-8")
    return json.loads(path.read_text(encoding="utf-8"))


def seen_in(part):
    """How often each identifier is seen, each time by its confidence."""
    count = collections.Counter()
    for row in csv.DictReader(io.StringIO(fetched(ANNOTATIONS.format(*part)))):
        count[row["LabelName"]] += float(row["Confidence"])
    return count


def asked(query, identifiers, size):
    """The rows Wikidata answers for the identifiers, `size` at a time."""

    def ask(start):
        values = " ".join(json.dumps(i) for i in identifiers[start : start + size])
        data = urllib.parse.urlencode({"query": query.replace("VALUES_HERE", values)})
        answer = fetched(WIKIDATA, data.encode(), "application/sparql-results+json")
        return [
            {key: value["value"] for key, value in row.items()}
            for row in json.loads(answer)["results"]["bindings"]
        ]

    with ThreadPoolExecutor(4) as pool:
        parts = pool.map(ask, range(0, len(identifiers), size))
        return [row for part in parts for row in part]


NAMES = """SELECT ?m ?kind ?name (LANG(?name) AS ?language) WHERE {
  VALUES ?m { VALUES_HERE } ?i wdt:P646 ?m .
  { ?i rdfs:label ?name FILTER(LANG(?name) IN ("en","fr","de","es","it","nl")) BIND("label" AS ?kind) }
  UNION { ?i skos:altLabel ?name FILTER(LANG(?name) = "en") BIND("other" AS ?kind) } }"""
KINDS = """SELECT ?m ?kind ?latin WHERE {
  VALUES ?m { VALUES_HERE } ?i wdt:P646 ?m .
  OPTIONAL { ?i wdt:P31/rdfs:label ?kind FILTER(LANG(?kind) = "en") }
  OPTIONAL { ?i wdt:P225 ?latin } }"""


def is_latin(name, latin):
    return name in latin and (" " in name or LATIN.search(name) is not None)


def corrections():
    """The translations put right by hand, and the words to leave out, which
    have none."""
    corrected = {}
    for line in CORRECTIONS.read_text(encoding="utf-8").splitlines():
        if line.startswith("#"):
            continue
        name, *translated = [part.strip() for part in line.split("|")]
        if len(translated) not in (0, len(LANGUAGES)) or name in corrected:
            raise SystemExit(f"{CORRECTIONS.name}: {line}")
        corrected[name] = translated
    return corrected


def main():
    folder = pathlib.Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)

    listed = dict(kept(folder, "words.json", lambda: list(csv.reader(io.StringIO(fetched(WORDS))))))
    parts = [(s, k) for s in ("validation", "test") for k in ("human", "machine")]

    def count_all():
        with ThreadPoolExecutor(4) as pool:
            return sum(pool.map(seen_in, parts), collections.Counter())

    seen = collections.Counter(kept(folder, "seen.json", count_all))
    identifiers = sorted(set(listed) | set(seen))
    names = kept(folder, "names.json", lambda: asked(NAMES, identifiers, 100))
    kinds = kept(folder, "kinds.json", lambda: asked(KINDS, identifiers, 250))

    # An identifier can be on two entries of Wikidata: the names are sorted
    # so that the same one is taken each time the list is made.
    labels = collections.defaultdict(dict)
    others = collections.defaultdict(set)
    for row in sorted(names, key=lambda row: (row["m"], row["name"])):
        if row["kind"] == "label":
            labels[row["m"]].setdefault(row["language"], row["name"])
        if row["language"] == "en":
            others[row["m"]].add(row["name"].lower())
    left_out, latin = set(), collections.defaultdict(set)
    for row in kinds:
        if LEFT_OUT.search(row.get("kind", "")):
            left_out.add(row["m"])
        if "latin" in row:
            latin[row["m"]].add(row["latin"].lower())

    # Two things can have one name, as the organ of a church and of a body:
    # the one seen in more photos has it.
    chosen = {}
    dropped = collections.Counter()
    for i in sorted(identifiers, key=lambda i: (-seen[i], i)):
        name = (listed.get(i) or labels[i].get("en", "")).lower()
        if not name:
            dropped["without a name"] += 1
        elif i in left_out:
            dropped["makes, models, made-up people"] += 1
        elif is_latin(name, latin[i]):
            dropped["Latin names"] += 1
        # Keywords are typed and shown with commas between them.
        elif "," in name:
            dropped["with a comma"] += 1
        elif name in chosen:
            dropped["name already taken"] += 1
        else:
            chosen[name] = i

    corrected = corrections()
    if unknown := corrected.keys() - chosen.keys():
        raise SystemExit(f"corrected but not in the list: {sorted(unknown)}")
    unwanted = {name for name, translated in corrected.items() if not translated}
    for name in unwanted:
        del chosen[name]

    # Another name that two words share would be a guess, and one that is
    # only a part of the name says less than it ("object" for "astronomical
    # object").
    shared = collections.Counter(o for i in chosen.values() for o in others[i])
    lines = []
    # In the order they were chosen, the ones seen in most photos first: of
    # the words that share a translation, rangée takes the first.
    for name, i in chosen.items():
        translated = [labels[i].get(language, "") for language in LANGUAGES]
        # Where most languages have only the Latin name ("Mustela"), English is
        # clearer. In one or two it can be the true word, as "rosa" is.
        same = [t for t in translated if t.lower() in latin[i]]
        only_latin = name not in latin[i] and len(same) >= 3
        translated = [
            "" if is_latin(t.lower(), latin[i]) or (only_latin and t in same) else t
            for t in translated
        ]
        # "Aile (anatomie)": the brackets are the encyclopedia's.
        translated = [re.sub(r" \([^)]*\)$", "", t) for t in translated]
        translated = ["" if "," in t else t for t in (t.strip(" ,") for t in translated)]
        translated = corrected.get(name, translated)
        also = sorted(
            o
            for o in others[i]
            if o not in chosen
            and o not in unwanted
            and shared[o] == 1
            and o not in MISLEADING
            and o not in name.split()
            and not is_latin(o, latin[i])
            and re.fullmatch(r"[\w .,'’&/()+-]*[^\W\d_][\w .,'’&/()+-]*", o)
        )
        lines.append("\t".join([name, *translated, "|".join(also)]))
    OUTPUT.parent.mkdir(exist_ok=True)
    OUTPUT.write_text(
        "# Made by packaging/keyword-list.py; do not edit by hand.\n"
        "# Words: Open Images, https://github.com/openimages/dataset, Apache-2.0,\n"
        "# and the annotations of Open Images V5 by Google LLC, CC BY 4.0\n"
        "# (https://creativecommons.org/licenses/by/4.0/), of which only the\n"
        "# identifiers were used. Translations and other names: Wikidata, CC0.\n"
        "# en\t" + "\t".join(LANGUAGES) + "\tother English names\n" + "\n".join(lines) + "\n",
        encoding="utf-8",
    )
    print(len(lines), "words;", dict(dropped))
    for n, language in enumerate(LANGUAGES, 1):
        print(language, sum(bool(line.split("\t")[n]) for line in lines))


if __name__ == "__main__":
    main()
