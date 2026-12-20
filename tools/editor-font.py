#!/usr/bin/env python3
"""Cuts the letter of the editor out of the variable font of Inter 4.1.

usage: tools/editor-font.py InterVariable.ttf editor/fonts/Inter.ttf

It needs fontTools (python3-fonttools on Debian). The editor uses three weights in one size, and egui cannot ask for
figures that are equally wide, so they take the place of the usual ones here. The licence allows a changed font, and
Inter has no reserved name."""

import sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

font = TTFont(sys.argv[1])

table = font["GSUB"].table
wide = {}
for record in table.FeatureList.FeatureRecord:
    if record.FeatureTag == "tnum":
        for index in record.Feature.LookupListIndex:
            for part in table.LookupList.Lookup[index].SubTable:
                wide.update(getattr(part, "ExtSubTable", part).mapping)
usual = font.getBestCmap()
figures = {ord(d): wide[usual[ord(d)]] for d in "0123456789"}
for cmap in font["cmap"].tables:
    cmap.cmap.update(figures)

options = subset.Options()
options.layout_features = ["calt", "ccmp", "kern", "locl", "mark", "mkmk"]
options.name_IDs = ["*"]
options.notdef_outline = True
options.hinting = False
subsetter = subset.Subsetter(options)
subsetter.populate(unicodes=font.getBestCmap())
subsetter.subset(font)
font = instancer.instantiateVariableFont(font, {"opsz": 14, "wght": (400, 400, 600)})
font.save(sys.argv[2])
