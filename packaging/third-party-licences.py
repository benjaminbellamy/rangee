#!/usr/bin/env python3
"""Gathers, in the folder given first, the licence of everything that is
compiled into rangée and is not rangée's own: each Rust package, with the
licence files it carries, the face models and the list of keywords. Arguments after the folder
are passed to cargo (the Flatpak build reads the packages from a copy).

The licences ask for this: MIT, BSD and Apache-2.0 all want their text and
their copyright notices to go along with the program."""

import json
import pathlib
import re
import shutil
import subprocess
import sys

CARRIED = re.compile(r"^(licen[sc]e|copying|copyright|notice|unlicense)", re.IGNORECASE)

destination = pathlib.Path(sys.argv[1])
host = re.search(
    r"^host: (.+)$", subprocess.check_output(["rustc", "-vV"], text=True), re.MULTILINE
).group(1)
metadata = json.loads(
    subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", host]
        + sys.argv[2:]
    )
)
packages = {package["id"]: package for package in metadata["packages"]}
nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
(program,) = [id for id, package in packages.items() if package["name"] == "rangee"]

# What the program is built from: not what only its tests need.
built_from = set()
waiting = [program]
while waiting:
    id = waiting.pop()
    if id in built_from:
        continue
    built_from.add(id)
    waiting += [
        dependency["pkg"]
        for dependency in nodes[id]["deps"]
        if any(kind["kind"] != "dev" for kind in dependency["dep_kinds"])
    ]

destination.mkdir(parents=True, exist_ok=True)
index = []
for package in sorted(
    (packages[id] for id in built_from), key=lambda package: package["name"]
):
    if package["source"] is None:
        continue  # rangée itself.
    name = f"{package['name']}-{package['version']}"
    if not package["license"] and not package["license_file"]:
        sys.exit(f"{name} states no licence")
    index.append(f"{name}: {package['license'] or 'see its licence file'}")
    folder = pathlib.Path(package["manifest_path"]).parent
    for file in sorted(folder.iterdir()):
        if file.is_file() and CARRIED.match(file.name):
            (destination / name).mkdir(exist_ok=True)
            shutil.copyfile(file, destination / name / file.name)

models = pathlib.Path(__file__).parent.parent / "rangee-core" / "models"
(destination / "face-models").mkdir(exist_ok=True)
for file in ("LICENSE", "README.md"):
    shutil.copyfile(models / file, destination / "face-models" / file)
index.append("face-models: Apache-2.0")

keywords = models.parent / "keywords"
(destination / "keywords").mkdir(exist_ok=True)
shutil.copyfile(keywords / "README.md", destination / "keywords" / "README.md")
shutil.copyfile(models / "LICENSE", destination / "keywords" / "LICENSE")
index.append("keywords: Apache-2.0 AND CC-BY-4.0 AND CC0-1.0")

(destination / "index.txt").write_text("\n".join(index) + "\n")
