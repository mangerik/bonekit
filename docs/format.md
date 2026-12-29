# Format file karakter Bonekit, versi 1 sampai 7

| | |
|---|---|
| Status | Dibekukan. Kelima karakter acuan ditulis dalam format ini dan setara dengan prototipe |
| Ditulis oleh | `bonekit build` (`crates/core/src/file.rs`) |
| Dibaca oleh | `godot/addons/bonekit/character_file.gd` untuk Godot 4, dan `crates/play`, runtime Rust tanpa engine, yang juga dipakai editor. Perilakunya ada di [runtime-spec.md](id/runtime-spec.md) |

Satu file `.bonekit` berisi satu karakter lengkap: tulang, mesh dengan bobot, warna, klip, kaki, dan rantai. Isinya tidak memuat apa pun yang khusus Godot, sehingga engine lain bisa membacanya dengan pengurai JSON dan pembaca angka biner biasa.

Dokumen ini punya dua bagian: [file karakter](#file-karakter), yaitu keluaran kompiler, dan [data karakter](#data-karakter-charactertoml), yaitu `character.toml` yang ditulis pengguna.

## File karakter

### Susunan

Semua angka biner memakai urutan little-endian.

| Byte | Isi |
|---|---|
| 0 sampai 7 | `BONEKIT` diikuti satu byte nol |
| 8 sampai 11 | Nomor versi format, u32. 1 untuk karakter game, 2 untuk [maskot](#maskot), 3 untuk maskot dengan [keadaan yang bertahan](#keadaan-yang-bertahan-states), 4 untuk maskot dengan [reaksi atau tanda](#reaksi-dan-tanda-on-dan-marks), 5 untuk maskot yang [mengikuti sebuah titik](#mengikuti-sebuah-titik-follow), 6 untuk maskot yang [mengikuti sebuah angka](#mengikuti-sebuah-angka-values), 7 untuk karakter apa pun yang [memudar](#yang-memudar-fades) |
| 12 sampai 15 | Panjang keterangan dalam byte, u32. Selalu kelipatan 4 |
| 16 dan seterusnya | Keterangan: satu objek JSON dalam UTF-8, ditambah spasi sampai panjangnya pas |
| Sesudah keterangan | Blok angka, sampai akhir file |

Angka yang jumlahnya banyak disimpan di blok angka. Keterangan menunjuknya dengan **irisan** `[awal, jumlah]`: `awal` adalah byte pertama dihitung dari awal blok angka dan selalu kelipatan 4, `jumlah` adalah banyaknya nilai (bukan byte). Jenis nilainya selalu sama untuk setiap nama dan tertulis di tabel di bawah.

### Aturan versi

- Pembaca harus menolak file dengan nomor versi yang tidak dikenalnya.
- Pembaca harus mengabaikan nama di JSON yang tidak dikenalnya. Nama baru yang aman diabaikan boleh ditambahkan tanpa menaikkan versi.
- Perubahan lain menaikkan nomor versi.

### Satuan dan arah

- Jarak memakai satuan gambar SVG. Sumbu x ke kanan, sumbu y **ke bawah**. Titik nol adalah titik di tanah tepat di bawah karakter (`origin` di data karakter).
- Karakter menghadap kanan.
- Sudut memakai derajat, positif searah jarum jam. Waktu memakai detik.
- `size` adalah ukuran karakter di dunia game. Semua jarak di file ditulis sebelum dikalikan `size`, kecuali `walk_speed`, `run_speed`, dan `jump_speed` yang sudah dalam satuan dunia per detik.

### Isi keterangan

| Nama | Isi |
|---|---|
| `name` | Nama karakter, dari nama foldernya |
| `kind` | `"mascot"` untuk [maskot](#maskot). Di file karakter game nama ini tidak ada |
| `size` | Ukuran di dunia game |
| `walk_speed`, `run_speed` | Kecepatan pada ukuran itu: `stride / (duty x cycle) x size` |
| `jump_speed`, `gravity` | Kekuatan lompat, dan pengali gravitasi |
| `collision` | Lebar dan tinggi kotak tabrakan yang berdiri di titik nol |
| `shadow` | `half`: setengah lebar dan setengah tinggi bayangan. `mesh`: bentuknya, dengan titik nol di titik nol karakter |
| `atlas` | Gambar kecil berisi semua warna, lihat di bawah |
| `bones` | Daftar tulang, induk selalu lebih dulu: `name`, `parent` (atau `null`), `position` terhadap induknya. Sudut semua tulang saat diam adalah 0 |
| `skins` | Daftar mesh yang mengikuti tulang, **dari belakang ke depan** |
| `pictures` | Daftar mesh yang bergerak sebagai satu benda, untuk wajah dan efek. Setiap mesh punya `name` |
| `face` | Wajah, hanya bila ada |
| `effects` | Daftar efek gambar, misalnya tebasan |
| `dust` | Gambar debu sebagai dokumen SVG utuh, hanya bila ada |
| `legs` | Daftar kaki. Boleh kosong: kerangka buatan sendiri tidak harus punya kaki, dan `gaits` lalu hanya menentukan kecepatan |
| `chains` | Daftar rantai yang berayun |
| `gaits` | `walk` dan `run`: `stride` (jarak telapak selama menapak), `cycle` (detik per siklus langkah), `duty` (bagian siklus saat satu kaki menapak), `loops` (siklus per putaran klip) |
| `channels` | Daftar hal yang bisa digerakkan klip |
| `lower` | Nama saluran yang tetap mengikuti langkah ketika klip sekali jalan dimainkan sambil bergerak |
| `facing_left` | Hanya bila ada: apa yang bertukar peran saat karakter menghadap kiri, di atas gambar yang dicerminkan. `bones`: pasangan tulang yang saling bertukar gerak (geseran dari keadaan diam, sudut, dan skala). `parts`: pasangan `[bagian, pengganti]`; pengganti digambar setiap kali bagian itu seharusnya tampil, dan `null` berarti bagian itu disembunyikan. Pembaca yang mengabaikannya hanya mencerminkan gambar, karena saluran `show` milik pengganti bernilai 0 saat diam |
| `clips` | Daftar klip |
| `states` | Daftar [keadaan yang bertahan](#keadaan-yang-bertahan-states), hanya bila ada, dan hanya di file maskot |
| `on`, `seen_again` | [Reaksi](#reaksi-dan-tanda-on-dan-marks), hanya bila ada, dan hanya di file maskot |
| `follow` | [Yang mengikuti sebuah titik](#mengikuti-sebuah-titik-follow), hanya bila ada, dan hanya di file maskot |
| `values` | [Yang mengikuti sebuah angka](#mengikuti-sebuah-angka-values), hanya bila ada, dan hanya di file maskot |
| `fades` | u8. [Yang memudar](#yang-memudar-fades), hanya bila ada |

### Maskot

Maskot hanya berdiri dan memainkan klip. Filenya bernomor versi 2, karena sebagian nama yang selalu ada di versi 1 tidak ditulis, dan pembaca versi 1 membutuhkannya. File karakter game tetap bernomor versi 1 dan tidak berubah satu byte pun. Di file maskot:

- `kind` berisi `"mascot"`.
- Tidak ada `jump_speed`, `gravity`, `walk_speed`, `run_speed`, `gaits`, `lower`, dan `dust`, dan kaki di `legs` tidak punya `walk` dan `run`.
- `collision` adalah lebar dan tinggi seluruh gambarnya. Tidak ada yang menabraknya; angka ini hanya memberi tahu ukurannya.
- `clips` berisi `idle` dan klip miliknya sendiri, yang semuanya punya `action` tanpa `active` dan `hit`.

Selebihnya sama dengan versi 1. Perilakunya ada di [runtime-spec.md](id/runtime-spec.md#maskot).

**Benda bergambar untuk halaman web**, `kind = "ui"` di `character.toml`, ditulis sebagai maskot, jadi pembaca maskot bisa memainkannya. Baru, dan masih bisa berubah. Yang berbeda:

- `box` berisi kiri, atas, lebar, dan tinggi kotak yang dipaskan ke elemen halaman, dihitung dari titik asal seperti semua letak. Hanya file ini yang punya `box`.
- Mesh `shadow` kosong. Titik asalnya di tengah sisi bawah kotak.
- Atlasnya hanya sebesar yang dibutuhkan warnanya: lebarnya di bawah 256 bila gradasinya mengizinkan, dan tingginya tidak harus pangkat dua.
- Sebuah tulang bisa disebut beberapa kali di `weights` sebuah skin, untuk rentang titik yang berbeda, dan beberapa rentang bisa menunjuk angka yang sama di blok data.

### Warna: `atlas`

`width`, `height`, dan `pixels` (irisan u8): RGBA, baris teratas lebih dulu, alpha tidak dikalikan ke warna (bukan premultiplied). Gambarnya dibaca dengan penghalusan linear, tanpa mipmap, dan dengan tepi yang diulang (clamp), karena koordinat gradasi boleh keluar dari 0 sampai 1.

### Mesh

| Nama | Jenis | Isi |
|---|---|---|
| `positions` | f32 | x dan y setiap titik. `jumlah` adalah dua kali banyaknya titik |
| `uvs` | f32 | Koordinat di `atlas`, 0 sampai 1 |
| `solid` | u8 | 1 di dalam bentuk, 0 di sisi luar tepi halus |
| `triangles` | u32 | Tiga nomor titik per segitiga. Digambar berurutan: yang belakangan menutupi yang lebih dulu. Arah putarnya tidak tentu |

**Tepi halus.** Setiap bentuk dikelilingi tepi selebar sekitar 2 satuan. `solid` turun dari 1 ke 0 melintasi tepi itu. Penggambar mengubahnya menjadi tepi selebar satu piksel layar di ukuran berapa pun: `alpha = clamp(1 - (1 - solid) / perubahan_solid_per_piksel, 0, 1)`. Contohnya `godot/addons/bonekit/runtime/vector.gdshader`.

Mesh di `skins` punya dua nama tambahan:

- `weights`: satu entri per tulang, berisi `bone`, `first`, dan `values` (irisan f32). `values` berlaku untuk titik nomor `first` dan seterusnya; bobot titik lainnya 0. Jumlah bobot setiap titik adalah 1.
- `parts`: bagian tubuh yang membentuk mesh ini, berurutan. Isinya `name`, `role` (`fill` untuk warna, `line` untuk garis luar, `contour` untuk garis tambahan di siluet seluruh badan), serta `points` dan `triangles` sebagai `[awal, jumlah]` di mesh ini. Penggambar tidak membutuhkannya; gunanya untuk editor dan uji banding.

Bagian yang bersebelahan di tumpukan digabung menjadi satu mesh, supaya jumlah pemanggilan gambar kecil. Bagian yang bisa ditampilkan dan disembunyikan selalu punya mesh sendiri.

### Wajah: `face`

Wajah mengikuti satu tulang dan digambar di antara mesh `skins`. Semua titik ditulis dari titik nol karakter. Mesh di `pictures` sudah berada di tempatnya di gambar; titik `at` atau `pivot` adalah titik yang dipegang saat mesh itu diputar, diubah ukurannya, atau dipindah.

| Nama | Isi |
|---|---|
| `bone` | Tulang yang diikuti |
| `below` | Banyaknya mesh `skins` yang berada di belakang wajah |
| `eye_travel` | Geseran iris terbesar saat melirik |
| `mouth_open`, `mouth_closed` | Nama di `parts` yang tampil saat `mouth` di atas 0 dan saat 0. Boleh tidak ada |
| `eyes` | Daftar mata |
| `parts` | Bagian wajah lain, dari belakang ke depan: `name` (juga nama mesh-nya di `pictures`), `at`, dan `depth` (geseran saat menoleh). Digambar di atas semua mata dan alis |

Isi satu mata: `name`, `at`, `width` (pengali lebar iris dan kelopak), `depth`, `brow_depth`, `turn` (perubahan lebar saat menoleh), `tilt` (putaran alis), `drop` (jarak turun kelopak sampai tertutup), dan nama mesh berikut, dari belakang ke depan:

| Mesh | Tempat |
|---|---|
| `mask` | Bentuk mata. Semua yang lain di mata ini hanya terlihat di dalamnya, kecuali alis |
| `white` | Di `at` |
| `iris` | Titik `iris_pivot` di gambar diletakkan di `iris_at` |
| `pupil`, `glint` | Menempel pada iris, dengan titik yang sama |
| `lid_low`, `lid` | Titik `lid_at` di gambar diletakkan di `x` milik `at` dan `y` milik `lid_at` |
| `brow` | Di `brow_at`, di luar `mask` |

### Efek: `effects`

`name`, `at` (titik putar), `frames` (nama mesh di `pictures`, ditampilkan bergantian; boleh berulang), `clips` (nama klip yang memunculkannya, atau `hit` untuk titik kena), `start` (detik dalam klip), `step` (lama tiap gambar), `turn` dan `grow` (putaran dan ukuran, dari awal ke akhir), serta `loop`.

### Kaki: `legs`

`name`, `bones` (paha, betis, telapak), `ball` (titik tumpu telapak saat berdiri), `bend` (arah tekuk lutut: -1 atau 1), dan dua kelompok angka langkah, `walk` dan `run`: `phase` (tempat di siklus, 0 sampai 1), `lift` (tinggi ayunan), `roll` (sudut saat tumit naik), `toe` (sudut jari saat mendarat), `heel` (jarak dari titik tumpu ke tumit).

### Rantai: `chains`

`name`, `bones`, `tip` (ujung tulang terakhir), `stiffness`, `damping`, `drag`, dan `limit` (tekukan terbanyak per tulang, dalam radian).

### Saluran: `channels`

| Nama | Isi |
|---|---|
| `name` | Nama yang dipakai di klip dan di `lower` |
| `kind` | `bone`, `leg`, `face`, `part`, atau `fade` |
| `target` | Nama tulang, kaki, nilai wajah, atau bagian |
| `property` | `rotation`, `position`, `scale`, `value` (nilai wajah), `show` (1 tampil, 0 sembunyi), atau `opacity` (0 tidak terlihat, 1 utuh) |
| `rest` | Nilai saat tidak ada klip yang menggerakkannya: satu angka, atau `[x, y]` untuk `position`, `scale`, dan `look` |

`position` adalah geseran dari tempat tulang atau telapak saat diam, bukan tempatnya sendiri. Saluran `leg` menggerakkan tujuan telapak; sudut paha dan betis dihitung runtime.

Saluran `part` hanya ada untuk bagian yang benar-benar ditampilkan atau disembunyikan, dan hanya dipakai klip sekali jalan. Namanya bisa berupa bagian di `skins`, bagian di `face.parts`, atau sebuah mata beserta alisnya.

Nilai wajah: `look` (-1 sampai 1, dua arah), `lid` (0 buka, 1 tutup), `lid_bend`, `brow`, `mouth`, dan `pupil`.

### Klip: `clips`

`name`, `length`, `loop`, `tracks`, dan untuk klip sekali jalan juga `action`.

- Klip tanpa `action` adalah gerak dasar: `idle walk run brake crouch rise top fall land`. Saluran yang tidak punya track di sana memakai nilai `rest`.
- Klip dengan `action` dimainkan di atas gerak dasar dan hanya mengubah saluran yang punya track. Isi `action`: `fade_in`, `fade_out`, `hold` (pose terakhir bertahan), `air` (dibuat untuk di udara), dan khusus serangan `active` (`[mulai, selesai]`), `hit` (`[x, y, lebar, tinggi]`), dan bila ditulis `combo` (`[mulai, selesai]`: kapan pukulan berikutnya boleh diminta; tanpa itu dari awal `active` sampai klip habis).
- `attack2`, `attack3`, dan seterusnya adalah pukulan yang menyambung `attack`. `block` bertahan di pose terakhirnya selama ditahan, dan `stun` berulang (`loop`) selama pusingnya. Di karakter lama nama-nama ini bisa dipakai klip sendiri; klip `attack2` tanpa `active` bukan pukulan. Hal yang sama berlaku untuk setiap klip sendiri yang namanya diawali `attack`: yang menentukan adalah `active`, bukan nama.

Isi satu track:

| Nama | Jenis | Isi |
|---|---|---|
| `channel` | | Nama saluran |
| `curve` | | `eased` atau `smooth` |
| `times` | f32 | Waktu setiap kunci, menaik |
| `values` | f32 | Satu atau dua angka per kunci, sesuai `rest` saluran itu |
| `easing` | f32 | Hanya untuk `eased`: satu angka per kunci, berlaku dari kunci itu ke kunci berikutnya |

Di klip sekali jalan, sebelum kunci pertama berlaku nilai kunci pertama, dan sesudah kunci terakhir nilai kunci terakhir. Di klip yang berulang (`loop`), nilainya berjalan terus dari kunci terakhir ke kunci pertama putaran berikutnya. Bila dua kunci berada di detik yang sama, hanya yang belakangan yang berlaku.

**`eased`.** Untuk `t` dari 0 sampai 1 di antara dua kunci, nilainya `a + (b - a) x ease(t, e)`:

| `e` | `ease(t, e)` |
|---|---|
| `e` > 1 | `t^e`: pelan lalu cepat |
| 0 < `e` ≤ 1 | `1 - (1 - t)^(1/e)`: cepat lalu pelan. 1 berarti lurus |
| `e` < 0 | pelan di kedua ujung: `0,5 x (2t)^(-e)` untuk `t` < 0,5, dan `1 - 0,5 x (2 - 2t)^(-e)` selebihnya |
| 0 | tetap di `a` |

**`smooth`.** Kunci berjarak sama dan cukup rapat. Nilainya mengalir lewat semua kunci dengan kurva Catmull-Rom.

### Keadaan yang bertahan: `states`

Baru, dan masih bisa berubah. Yang berlaku selama sesuatu benar, misalnya `hover` selama mouse ada di sana. Hanya file maskot dan benda bergambar yang boleh memilikinya. File yang punya `states` bernomor versi 3, karena pembaca lama yang mengabaikannya akan menampilkan sakelar yang menyala sebagai mati. File tanpa keadaan tidak punya nama ini, nomor versinya tetap, dan tidak berubah satu byte pun.

Isi tiap keadaan: `name`, `fade` (detik sampai terlihat utuh dan sampai hilang), `length`, `loop`, dan `tracks` seperti pada klip sekali jalan. Urutannya adalah urutan di `character.toml`: yang belakangan berada di atas. Perilakunya ada di [runtime-spec.md](id/runtime-spec.md#keadaan-yang-bertahan).

### Reaksi dan tanda: `on` dan `marks`

Baru, dan masih bisa berubah. Hanya file maskot dan benda bergambar yang boleh memilikinya.

- `on` di keterangan adalah daftar pasangan `[kejadian, klip]`. Kejadiannya `click`, `double_click`, `hold`, atau `seen`, dan klipnya nama klip sendiri di file itu. Beberapa pasangan dengan kejadian yang sama bergiliran menurut urutannya di daftar.
- `seen_again` bernilai `true` bila `seen` dijawab setiap kali. Tanpa nama ini, `seen` dijawab sekali.
- `marks` di sebuah klip sendiri adalah daftar `[detik, nama]`, urut menurut detiknya, dari 0 sampai `length`. Beberapa tanda boleh punya detik atau nama yang sama.

File yang punya salah satunya bernomor versi 4, juga bila ia punya `states`, karena pembaca lama yang mengabaikannya tidak akan menjawab klik dan tidak akan memberi tahu saat untuk sebuah suara. File tanpa keduanya tidak punya nama-nama ini, nomor versinya tetap, dan tidak berubah satu byte pun. Perilakunya ada di [runtime-spec.md](id/runtime-spec.md#reaksi).

### Mengikuti sebuah titik: `follow`

Baru, dan masih bisa berubah. Hanya file maskot dan benda bergambar yang boleh memilikinya:

```json
"follow": {
  "from": [0, -378], "reach": 756, "forget": 2.5,
  "moves": [
    { "channel": "look", "most": [1, 1], "delay": 0.12 },
    { "channel": "head", "most": [6, 0], "delay": 0.3 },
    { "channel": "head.pos", "most": [9.3, 8], "delay": 0.3 }
  ]
}
```

- `from` adalah titik di gambar tempat ia memandang, dan `reach` jarak dalam unit yang sejak itu ia tidak bergerak lebih jauh. Keduanya memakai titik nol yang sama dengan tulang.
- `forget` adalah detik tanpa gerakan sesudah sebuah pointer tidak menarik lagi. Runtime sendiri tidak memakainya.
- `moves` paling sedikit satu entri. `channel` adalah nama saluran di file itu: `look`, sudut sebuah tulang, atau `.pos`-nya. `most` adalah sejauh apa ia bergerak untuk titik di kanan dan untuk titik di bawah, dalam bagian dari pandangan penuh, derajat, atau unit. `delay` adalah berapa detik ia tertinggal, dari 0 sampai 3.

File yang memilikinya bernomor versi 5, juga bila ia punya `states`, `on`, atau `marks`, karena pembaca lama yang mengabaikannya akan membiarkan wajahnya menatap lurus. File tanpa `follow` tidak punya nama ini, nomor versinya tetap, dan tidak berubah satu byte pun. Perilakunya ada di [runtime-spec.md](id/runtime-spec.md#mengikuti-sebuah-titik).

### Mengikuti sebuah angka: `values`

Baru, dan masih bisa berubah. Angka dari 0 sampai 1 yang memilih saat di dalam sebuah klip. Hanya file maskot dan benda bergambar yang boleh memilikinya:

```json
"values": [
  { "name": "volume", "clip": "slide", "ease": 0.15 },
  { "name": "scroll", "clip": "drive", "ease": 0.15, "still": 0.5 }
]
```

- `clip` adalah nama klip miliknya sendiri di `clips`. 0 adalah detik 0, 1 adalah `length`-nya.
- `ease` adalah berapa detik angka yang melompat tertinggal, dari 0 sampai 3.
- `still`, hanya bila ada, adalah angka tempat ia diam dengan gerak minimal.
- Urutannya bermakna: yang belakangan menutupi yang sebelumnya.

File yang memilikinya bernomor versi 6, juga bila ia punya yang lain di atas, karena pembaca lama yang mengabaikannya akan menampilkan penggeser yang tidak pernah bergerak. File tanpa `values` tidak punya nama ini, nomor versinya tetap, dan tidak berubah satu byte pun. Perilakunya ada di [runtime-spec.md](id/runtime-spec.md#nilai).

### Yang memudar: `fades`

Saluran `fade` mengatur seberapa banyak sebuah tulang, bagian, bagian wajah, atau mata terlihat, dari 0 sampai 1. File yang memilikinya bernomor versi 7, untuk karakter game maupun maskot, karena pembaca lama yang mengabaikannya akan tetap menampilkan hantu yang sudah hilang. File tanpa saluran itu tidak punya nama ini, nomor versinya tetap, dan tidak berubah satu byte pun.

Urutan saluran `fade` di `channels` adalah dari yang terluar: yang membawa selalu sebelum yang dibawanya. `fades` adalah irisan u8 berisi sebuah tabel, baris demi baris. Setiap saluran `fade` punya satu kolom, dan di belakangnya ada satu kolom lagi. Barisnya berurutan:

| Baris | 1 berarti |
|---|---|
| bayangan | bayangannya memudar bersama saluran itu |
| setiap mesh di `skins` | mesh itu memudar bersama saluran itu |
| setiap mesh di `pictures` | hanya kolom terakhir yang dipakai |
| setiap mata di `face.eyes`, lalu setiap bagian di `face.parts` | ia memudar bersama saluran itu |
| setiap saluran `fade` | saat menghadap kiri, ia memakai nilai saluran di kolom itu dan sebaliknya |

Kolom terakhir bernilai 1 bila benda itu hanya satu bentuk, tanpa sesuatu di dalamnya yang menutupi yang lain, sehingga alpha saja sudah cukup. Cara melukisnya ada di [runtime-spec.md](id/runtime-spec.md#yang-terlihat-sebagian).

### Hasil yang tetap

Dua build dari sumber yang sama menghasilkan file yang identik byte demi byte. File tidak memuat tanggal, nomor versi program, atau lokasi folder. Hasilnya juga identik di macOS, Linux, dan Windows. Sinus, kosinus, eksponen, dan fungsi sejenis tidak diambil dari sistem operasi, yang boleh membulatkan digit terakhir dengan cara lain, tetapi dihitung oleh pustaka `libm` yang ikut di dalam program. `clippy.toml` menolak pemakaian fungsi bawaan untuk itu. Ketiga sistem membangun semua karakter demo dan membandingkannya dengan file yang sama di `godot/characters/`: Linux dan Windows di CI setiap kali program berubah, macOS sebelum rilis dan di komputer pengembang.

## Data karakter: `character.toml`

Isinya dijelaskan di [panduan](id/guide.md#isi-charactertoml). Versi lama alat ini memakai `character.cfg`; isinya sama, dan bedanya hanya penulisan:

| `character.cfg` | `character.toml` |
|---|---|
| `; komentar` | `# komentar` |
| `Vector2(x, y)` | `[x, y]` |
| `Rect2(x, y, lebar, tinggi)` | `[x, y, lebar, tinggi]` |
| `Color(r, g, b, a)` | `[r, g, b, a]`, keempatnya wajib |
| `{"bones": [...], "ball": Vector2(x, y)}` | `{ bones = [...], ball = [x, y] }` |
| `hips.pos=...` | `"hips.pos" = ...`. Nama yang memuat titik harus diberi tanda kutip |

File lama diubah sekali dengan perintah berikut. Komentar dan urutannya tetap.

```sh
godot --headless -s tools/to_toml.gd -- characters/nama
```

Pose bawaan jenis tubuh ada di `crates/core/src/body/*.toml` dengan penulisan yang sama, dan ikut tertanam di dalam program.

## Keputusan

| Keputusan | Alasan |
|---|---|
| Keterangan JSON ditambah blok angka biner, seperti glTF biner | JSON bisa dibaca di engine mana pun dan mudah diperiksa. Mesh dalam teks akan berkali lipat lebih besar dan lambat dibaca GDScript |
| Warna disimpan sebagai piksel, bukan sebagai daftar gradasi | Setiap pembaca cukup menempelkan gambar dan tidak perlu menggambar gradasi sendiri |
| Debu disimpan sebagai SVG, bukan piksel | Partikel membutuhkan gambar yang ukurannya ditentukan pembaca, dan SVG-nya hanya beberapa ratus byte. Gradasi dan `<use>` di dalamnya ditolak, karena definisinya tidak ikut |
| Lingkaran menjadi segi banyak dengan sedikitnya 12 sudut, dan sudut garis `miter` dibulatkan di atas batas 2 | Sama dengan prototipe. Standar SVG memakai batas 4; gambar yang ada dibuat dengan batas 2 |
| Nilai klip ditulis sebagai geseran dari keadaan diam | Pembaca bebas menyimpan tulang dengan caranya sendiri |
| Klip gerak dasar hanya memuat saluran yang bergerak | Godot membutuhkan semua saluran di setiap klip, tetapi itu urusan importer Godot |
| State machine tidak ada di file | Perpindahan gerak sama untuk semua karakter dan milik runtime |
| Nama dengan titik ditulis dalam tanda kutip di TOML | Tanpa tanda kutip, TOML menganggap `hips.pos` sebagai tabel `hips`, yang bertabrakan dengan saluran `hips` |
| File tidak dikompresi | File ini hanya dibaca saat impor dan tidak ikut ke game. Scene hasil impor justru lebih kecil daripada scene prototipe, jadi kompresi hanya menambah pekerjaan setiap pembaca |
| Hasil build diletakkan di folder sumbernya kecuali ada `-o` | Program ini tidak perlu tahu susunan proyek game |
