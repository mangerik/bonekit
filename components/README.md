# Finished components

**English** · [Bahasa Indonesia](#komponen-yang-sudah-jadi)

Nineteen drawn things for a web page. At rest each is an ordinary switch, bell or bin; when somebody touches it, it is somebody for about a second. Take one, put its line into your page, give it your colours. The [guide](../docs/guide.md#finished-ones-to-take) says how, and `tools/build-page.sh` builds the page that shows them all, `target/page/components/`.

```sh
bonekit new light --from switch
```

| Name | What it is | The real element inside |
|---|---|---|
| `switch` | A switch: its knob gets legs and runs over | `<input type="checkbox" role="switch">` |
| `night` | A switch for a dark page: the sun rolls over and becomes the moon | the same |
| `checkbox` | A checkbox: two eyes that become the tick | `<input type="checkbox">` |
| `heart` | On or off: two who bump together and are a heart | the same |
| `star` | On or off: somebody who does a star jump | the same |
| `slider` | A slider: a long dog, whose ears swing | `<input type="range">` |
| `progress` | Progress: two eyes that watch the ring close | `<progress>` |
| `loader` | A loader: a line that walks like an inchworm, and ends as a tick | `<progress>` without a number |
| `dots` | A loader: three dots that play leapfrog, and end as a tick | the same |
| `menu` | A menu: three lines that are a mouth, whose jaws make the X | `<button aria-expanded>` |
| `search` | An icon: a magnifier that is an eye | `<button>` |
| `send` | An icon: a paper plane that flies a tick | the same |
| `bell` | An icon: a bell with somebody under it | the same |
| `bin` | An icon: a bin whose stripes are eyes | the same |
| `copy` | An icon: a sheet that looks over at the other one | the same |
| `download` | An icon: a tray that smiles | the same |
| `refresh` | An icon: an arrow that runs after its own tail | the same |
| `play` | Play and pause: two bars that dance | `<button aria-pressed>` |
| `button` | A button with words: somebody looks over its edge | `<button>` |

Each folder holds the drawing, `drawing.svg`, its movements, `character.toml`, its line of HTML, `use.html`, and the built file. `drawn.css` is the style sheet for all of them. After a change here, `BONEKIT_WRITE=1 cargo test -p bonekit-cli finished` builds them again and checks that each has at most 50 KB, and 15 KB with gzip; `tests/view.sh` uses them in three browsers.

**How they look** is one set of rules, which stands in the [guide](../docs/guide.md#a-drawn-switch-a-loader-an-icon): a few flat shapes without outlines or gradients, no face at rest, one idea made of the thing itself. Whatever joins them follows it. All colours stand out by at least 3 : 1 on a light and on a dark page:

| | Colour | `#FFFFFF` | `#F4F4F5` | `#17181B` | `#232529` |
|---|---|---|---|---|---|
| Ember | `#F04A1D` | 3.68 | 3.35 | 4.82 | 4.17 |
| Iris | `#635BFF` | 4.70 | 4.27 | 3.78 | 3.27 |
| Jade, for on and done | `#0B9D6C` | 3.47 | 3.16 | 5.12 | 4.42 |
| Rose | `#E8356D` | 4.07 | 3.70 | 4.36 | 3.77 |
| Stone, for off | `#858A94` | 3.47 | 3.15 | 5.12 | 4.43 |

`#17181B` and white lie only on top of them. Stone at 28 percent is the empty part of the slider and of the ring; what counts is filled.

**The sixteen of v0.1.0-alpha.8** left, and are still in that release. `bonekit new --from` with an old name says which one does the same job.

**Licence:** they belong to the program and are under the [licence of the code](../README.md#licence), MIT OR Apache-2.0, at your option. Use, change and sell them, also in other colours. No credit in the page is needed. All of it is drawn for Bonekit.

## Komponen yang sudah jadi

Sembilan belas benda bergambar untuk halaman web. Saat diam, masing-masing adalah sakelar, lonceng, atau tempat sampah biasa; begitu disentuh, ia menjadi seseorang selama sekitar satu detik. Ambil satu, taruh barisnya di halaman Anda, dan beri warna Anda. [Panduannya](../docs/id/guide.md#yang-sudah-jadi-tinggal-ambil) menjelaskan caranya, dan `tools/build-page.sh` membangun halaman yang menampilkan semuanya, `target/page/components/`. Namanya ada di tabel di atas. [Aturan tampilannya](../docs/id/guide.md#sakelar-penanda-muat-dan-ikon-bergambar) ada di panduan: beberapa bentuk polos tanpa garis tepi dan gradasi, tanpa wajah saat diam, satu gagasan yang dibuat dari bendanya sendiri.

**Enam belas benda dari v0.1.0-alpha.8** sudah tidak ada di sini, dan masih ada di rilis itu. `bonekit new --from` dengan nama lama mengatakan mana yang mengerjakan tugas yang sama.

**Lisensi:** semuanya milik programnya dan memakai [lisensi kode](../README.id.md#lisensi), MIT OR Apache-2.0, sesuai pilihan Anda. Pakai, ubah, dan jual, juga dengan warna lain. Di halaman tidak perlu disebutkan asalnya. Semuanya digambar untuk Bonekit.
