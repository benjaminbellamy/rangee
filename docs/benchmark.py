"""What draw-models.py and draw-diagrams.py share: the results of the models
of Ollama that were tried, and the grounds of the cells of their tables.
"""
import json
import pathlib

MODELS = json.loads((pathlib.Path(__file__).parent / "models" / "results.json").read_text(encoding="utf-8"))
# The fewest mistakes or the smallest number of the row, close to it, far
# from it, and what each becomes on a dark page.
BEST, CLOSE, FAR = "#c9efd2", "#fdeeb5", "#fbd0cd"
DARK_GROUNDS = {BEST: "#1c4b2b", CLOSE: "#57480c", FAR: "#642826"}


def grounds(values, more_is_better=False, out_of=None):
    """The ground of each cell of a row. Close is within a tenth of what was
    asked, or one, for answers that were counted, and else nearer to the best
    than to the other end."""
    best = (max if more_is_better else min)(values)
    near = max(1, out_of / 10) if out_of else (max(values) - min(values)) / 2
    return [BEST if value == best else CLOSE if abs(value - best) <= near else FAR for value in values]


def head(name):
    """The name of a model on two lines."""
    name, _, size = name.partition(":")
    return [name, f":{size}"]
