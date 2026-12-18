# One drawing, saved by different programs

`original.svg` was written by hand. The others are the same drawing after a trip through a program, and each has to build with
`character.toml` as it is.

| File | Where it comes from |
|---|---|
| `inkscape.svg` | A real export: opened in Inkscape 1.4.4, changed there (layer, turned and scaled shapes, a clone, new colours) and saved as Inkscape SVG |
| `figma.svg` | A real export: pasted into a Figma design file and exported as SVG with the option *Include "id" attribute* |
| `affinity.svg` | **An imitation.** Written by hand in the form Affinity Designer exports: `DOCTYPE`, artboard with `matrix()`, `serif:id`, everything in `style`, gradients with `gradientTransform` |

`character.toml` is the smallest example with `line` for the outlines, because these programs cannot write `data-line`.
