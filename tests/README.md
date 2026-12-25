# The reference data and its limits

How to run the checks is in [CONTRIBUTING.md](../CONTRIBUTING.md#check-a-change). This page says what the files in `tests/reference/` hold, and how far a character may be from them.

## tests/reference/

What the prototype, the tag `prototype-v2`, made of five characters. `tests/reference.sh` makes it again and fails when it differs. It needs the tag: `git fetch origin tag prototype-v2`. Places are in the units of the drawing, from the `origin` of the character, with y pointing down. Angles are in degrees.

| File | Content |
|---|---|
| `rig.txt` | The bones with parent and place, every setting, one on each line, and the clips with length, whether they loop, and the number of their channels |
| `mesh.txt` | For each part, and for each mesh after neighbours are merged: points, triangles, bounds, area, and what each bone moves of it, as an area and its middle |
| `colors.txt` | Each fill from back to front: area, mean colour with alpha, and how far the colours spread, from 0 to 255 |
| `pose.txt` | The bones, feet and face at moments of each clip, the last one at its end. Clips that play once lie over the start of `idle`. Chains, which depend on what was before, are not in it |
| `pictures.webp` | Four poses of each clip. Nothing makes them again by itself, because they depend on the graphics card |

`tests/reference.sh` wants words and whole numbers to be the same. Other numbers may differ by 0.002, or by 0.00001 of their value if that is more.

## The compiler against the reference

`tests/compare.sh` holds what `bonekit build` makes against it. Clips that are newer than the prototype are left out.

| Data | Limit |
|---|---|
| Names of bones, parents, clips and settings | The same |
| Length of a clip, settings that are numbers, scale of a bone, values of the face | 0.002 |
| Angle of a bone | 0.05 degrees |
| Place of a bone or a foot | 0.05 units |
| Bounds of a part | 0.5 units |
| Areas | 1 percent |
| Middle of a weight | 1 unit |
| Colour of a fill and its spread | 1.5 of 255. Number and order are the same |
| Points and triangles | More than 25 percent above is pointed out, and passes |

## Pictures

A pixel counts as different when the other picture has no pixel within one pixel of it whose red, green and blue are all at most 48 of 255 away. Both directions are looked at.

| Compared | One picture | All pictures of a character |
|---|---|---|
| Compiler and prototype, `tests/compare.sh --pictures` | 0.1 percent | 0.01 percent |
| `bonekit look` and the editor with Godot, `tests/pictures.sh` | 0.1 percent | 0.02 percent. For `bonekit look` also a PSNR of at least 45 dB |
| The player for web pages with Godot, `tests/player.sh` | 0.1 percent | 0.02 percent |

A very small part can be gone without a picture showing it. The numbers in `mesh.txt` and `colors.txt` find that. Each comparison also has to refuse a character that was damaged on purpose, so that nobody can widen a limit without a test failing.

## The runtimes against each other

`tests/play/` holds single clips as Godot plays them, and `tests/runtime/` whole scenes of a game. The limit is 0.02 degrees or units, see [the specification](../docs/runtime-spec.md).
