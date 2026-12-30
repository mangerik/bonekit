#!/usr/bin/env python3
"""Fetches the eight fonts for words in a drawing and cuts them to what crates/words uses.

usage: tools/word-fonts.py

Writes crates/words/fonts/. It needs fontTools (python3-fonttools on Debian) and the network. All of them are under the
SIL Open Font License and none has a reserved name, so a changed one may keep its name. The licence texts are copied as
they are into crates/words/fonts/OFL.txt, each under the name of its font."""

import io
import logging
import pathlib
import urllib.parse
import urllib.request

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

# github.com/google/fonts as it was on 30 December 2026.
FROM = "https://raw.githubusercontent.com/google/fonts/d50d12f162efc7bde4ce60f64b03949c56c9f317/ofl/"
# Our name, the place there, and where the axes stand that nobody can choose. The weight stays free.
FONTS = [
    ("Inter", "inter/Inter[opsz,wght].ttf", {"opsz": 14}),
    ("Fredoka", "fredoka/Fredoka[wdth,wght].ttf", {"wdth": 100}),
    ("Nunito", "nunito/Nunito[wght].ttf", {}),
    ("Space Grotesk", "spacegrotesk/SpaceGrotesk[wght].ttf", {}),
    ("Fraunces", "fraunces/Fraunces[SOFT,WONK,opsz,wght].ttf", {"opsz": 36, "SOFT": 0, "WONK": 0}),
    ("Caveat", "caveat/Caveat[wght].ttf", {}),
    ("Bangers", "bangers/Bangers-Regular.ttf", {}),
    ("JetBrains Mono", "jetbrainsmono/JetBrainsMono[wght].ttf", {}),
]
OUT = pathlib.Path(__file__).parent.parent / "crates/words/fonts"


def fetch(path):
    with urllib.request.urlopen(FROM + urllib.parse.quote(path)) as answer:
        return answer.read()


logging.disable(logging.WARNING)
OUT.mkdir(parents=True, exist_ok=True)
licences = []
for name, path, axes in FONTS:
    # The time of the last change stays the one of the font, so that the same font gives the same file.
    font = TTFont(io.BytesIO(fetch(path)), recalcTimestamp=False)
    options = subset.Options()
    options.layout_features = ["calt", "ccmp", "kern", "liga", "locl", "mark", "mkmk", "rlig", "rvrn"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    options.hinting = False
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=font.getBestCmap())
    subsetter.subset(font)
    if axes:
        font = instancer.instantiateVariableFont(font, axes)
    file = OUT / f"{name.replace(' ', '')}.ttf"
    font.save(file)
    licence = fetch(path.split("/")[0] + "/OFL.txt").decode().replace("\r\n", "\n").strip()
    if "reserved font name" in licence.split("This Font Software")[0].lower():
        raise SystemExit(f"{name} has a reserved name, so it may not be cut")
    licences.append(f"{name}\n{'=' * len(name)}\n\n{licence}\n")
    print(name, file.stat().st_size)
about = """The fonts for words in a drawing, inside bonekit and bonekit-editor. Each is cut to what Bonekit uses. What is drawn
with them is not under their licence.
"""
(OUT / "OFL.txt").write_text("\n\n".join([about, *licences]))
