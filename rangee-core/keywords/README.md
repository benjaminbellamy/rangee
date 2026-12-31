# The words a described photo may get

`open-images.tsv` is made by `packaging/keyword-list.py` from:

- the word list of [Open Images](https://github.com/openimages/dataset),
  by Google, under the Apache License 2.0 (its text is in
  `rangee-core/models/LICENSE`, and beside this file in the packages);
- the annotations of
  [Open Images V5](https://storage.googleapis.com/openimages/web/index.html),
  by Google LLC, under
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/): only which
  words are seen, and how often;
- the translations and other names of [Wikidata](https://www.wikidata.org),
  under [CC0](https://creativecommons.org/publicdomain/zero/1.0/).

Changed by *rangée*: makes, models, made-up people, Latin names and names with
commas are left out, and the translations of
`packaging/keyword-corrections.txt` replace those of Wikidata.

`places.tsv` gives each of these words its place in the tree of keywords. It
is made by `packaging/keyword-places.py`: a model running on the computer
sorts them, and `packaging/keyword-place-corrections.txt` has the last word.
