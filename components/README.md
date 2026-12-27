# Finished components

**English** · [Bahasa Indonesia](#komponen-yang-sudah-jadi)

Sixteen drawn things with a character for a web page: take one, put its line into your page, give it your colours. The [guide](../docs/guide.md#finished-ones-to-take) says how, and `tools/build-page.sh` builds the page that shows them all, `target/page/components/`.

```sh
bonekit new light --from egg
```

| Name | What it is | The real element inside |
|---|---|---|
| `egg` | A switch: an egg that rolls over and hatches | `<input type="checkbox" role="switch">` |
| `cat` | A switch: a cat that sleeps, and stretches to the other end | the same |
| `firefly` | A switch: a firefly that wakes up and lights its jar | the same |
| `grin` | A checkbox: a face that looks at the pointer, and grins once it is ticked | `<input type="checkbox">` |
| `like` | An icon that is on or off: a heart that wakes up and gets wings | the same |
| `caterpillar` | A slider: a caterpillar that grows on its way to a leaf | `<input type="range">` |
| `sunny` | A slider: a sun from night to noon | the same |
| `coffee` | Progress: a glass that is as full as the number says | `<progress>` |
| `laundry` | A loader: a washing machine | `<progress>` without a number |
| `pancake` | A loader: a pancake that is tossed | the same |
| `send` | An icon: a paper plane that flies a loop | `<button>` |
| `bell` | An icon: a bell that rings, and the bird on it | the same |
| `trash` | An icon: a bin in which somebody lives | the same |
| `menu` | An icon: a burger that turns into an X | `<button aria-expanded>` |
| `owl` | A button with words: an owl that wakes up when somebody comes | `<button>` |
| `mole` | A button with words: a mole that fetches a parcel | the same |

Each folder holds the drawing, `drawing.svg`, its movements, `character.toml`, its line of HTML, `use.html`, and the built file. `drawn.css` is the style sheet for all of them. After a change here, `BONEKIT_WRITE=1 cargo test -p bonekit-cli finished` builds them again and checks that each has at most 50 KB, and 15 KB with gzip; `tests/view.sh` uses them in three browsers.

**Licence:** they belong to the program and are under the [licence of the code](../README.md#licence), MIT OR Apache-2.0, at your option. Use, change and sell them, also in other colours. No credit in the page is needed. All of it is drawn for Bonekit.

## Komponen yang sudah jadi

Enam belas benda bergambar yang berwatak untuk halaman web: ambil satu, taruh barisnya di halaman Anda, dan beri warna Anda. [Panduannya](../docs/id/guide.md#yang-sudah-jadi-tinggal-ambil) menjelaskan caranya, dan `tools/build-page.sh` membangun halaman yang menampilkan semuanya, `target/page/components/`. Namanya ada di tabel di atas: tiga sakelar, satu kotak centang, dua slider, satu kemajuan yang sebenarnya, dua penanda muat, lima ikon, dan dua tombol dengan kata.

**Lisensi:** semuanya milik programnya dan memakai [lisensi kode](../README.id.md#lisensi), MIT OR Apache-2.0, sesuai pilihan Anda. Pakai, ubah, dan jual, juga dengan warna lain. Di halaman tidak perlu disebutkan asalnya. Semuanya digambar untuk Bonekit.
