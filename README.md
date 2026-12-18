# Bonekit

Pembuat karakter dan animasi vektor 2D untuk **Godot 4**. Gambar SVG dan satu file data dibangun dengan satu perintah menjadi satu file karakter, yang dikenali Godot sebagai scene yang siap dipakai di game, lengkap dengan tulang, animasi, dan skrip pengendali.

![Duel Kirana melawan Gupala](docs/duel.webp)

## Fitur

| Fitur | Keterangan |
|---|---|
| **Vektor sungguhan** | Gambar menjadi mesh poligon dengan garis luar otomatis, tetap tajam di ukuran berapa pun |
| **Gerakan bawaan** | Diam, jalan, lari, rem, lompat, serang, kena, kalah, dan bangun langsung berfungsi untuk tubuh dua kaki dan empat kaki |
| **Kaki menapak** | Langkah mengikuti jarak yang ditempuh, sehingga telapak tidak meluncur di lantai |
| **State berbasis kondisi** | Perpindahan gerak diatur keadaan fisik karakter, dengan aturan prioritas antar aksi |
| **Pertarungan** | Serangan berdiri, berlari, dan di udara, dengan area pukulan yang menyala otomatis |
| **Gerak sekunder** | Rambut, ekor, dan kain berayun sendiri mengikuti gerakan tubuh |
| **Wajah hidup** | Kedipan, lirikan, alis, dan mulut bisa dianimasikan |
| **Efek** | Tebasan, ledakan kecil saat pukulan kena, debu, dan bayangan |
| **Siap untuk game** | Dua belas fungsi dan sebelas sinyal untuk mengendalikan karakter dari skrip |
| **Klip sendiri** | Gerakan baru cukup ditambahkan di file data, tanpa mengubah kode |
| **Pesan kesalahan yang jelas** | Build menyebut file, baris, dan bagian yang salah, dan tidak menimpa hasil lama |

Daftar lengkap beserta cara kerja tiap fitur ada di **[docs/fitur.md](docs/fitur.md)**.

## Karakter contoh

| Oren | Kirana | Gupala | Raka |
|:---:|:---:|:---:|:---:|
| ![Oren berlari](docs/media/v2-oren-lari.png) | ![Kirana menyerang](docs/media/v2-kirana-serang.png) | ![Gupala menyerang](docs/media/uji-gupala-serang.png) | ![Raka menyerang sambil berlari](docs/media/uji-lelembut-keris.png) |
| Kucing, empat kaki | Petualang, dua kaki | Penjaga candi, dua kaki bertubuh besar | Pendekar dari game Lelembut, dua kaki |

Raka dibuat ulang dari tokoh utama game Lelembut, lalu diuji pada ukuran layar, kecepatan, dan lompatan game itu.

Video lengkap: [Kirana dan Oren](docs/media/karakter-demo-v2.mp4) · [Gupala dan duelnya](docs/media/uji-gupala.mp4) · [Raka di kondisi game](docs/media/uji-lelembut.mp4)

## Mulai cepat

Kebutuhan: **Godot 4.7** untuk menjalankan demo dan memakai karakternya, ditambah **Rust 1.88** atau lebih baru ([rustup.rs](https://rustup.rs)) untuk membangun karakter. Dikembangkan dan diuji dengan Godot 4.7.2 di macOS.

```sh
git clone https://github.com/mangerik/bonekit.git
cd bonekit

export GODOT=/opt/homebrew/bin/godot   # sesuaikan dengan lokasi Godot
"$GODOT" --headless --path godot --import  # sekali saja setelah clone
"$GODOT" --path godot                      # jalankan demo
```

| Tombol demo | Aksi |
|---|---|
| Panah kiri dan kanan | Jalan |
| Shift | Lari |
| Spasi | Lompat |
| X | Serang |
| C | Kena pukul |
| V | Kalah, lalu bangun |
| B | Melambai |
| Tab | Ganti karakter |
| Z (tahan) | Lihat wajah dari dekat |

## Membuat karakter baru

1. Buat folder karakter dari contoh terkecil:

   ```sh
   cargo run --release -- new characters/nama
   ```

2. Gambar ulang `characters/nama/drawing.svg`, lalu sesuaikan titik sendi di `characters/nama/character.toml`.
3. Bangun karakternya, lalu minta Godot mengimpornya:

   ```sh
   cargo run --release -- build characters/nama -o godot/characters
   "$GODOT" --headless --path godot --import
   ```

   Hasilnya ada di `godot/characters/nama.bonekit`.

   Selama menggambar, `cargo run --release -- watch characters/nama -o godot/characters` membangun ulang setiap kali filenya disimpan, dan Godot yang sedang terbuka ikut memuat hasilnya.

4. Lihat semua gerakannya:

   ```sh
   "$GODOT" --path godot -- --view=nama
   ```

Aturan gambar, isi file data, dan cara membuat serangan dijelaskan di **[CARA-PAKAI.md](CARA-PAKAI.md)**.

## Memakai karakter di game

1. Salin `godot/addons/bonekit/` ke `res://addons/bonekit/` di proyek Godot, lalu nyalakan addon **Bonekit** di Project > Project Settings > Plugins.
2. Salin file karakter yang dipakai, misalnya ke `res://characters/nama.bonekit`.
3. Taruh file itu di atas lantai yang punya collision, seperti scene lain.

 Contoh skrip pada node induk, dengan karakter sebagai anak bernama `Tokoh`:

```gdscript
extends Node2D

@onready var tokoh: VectorCharacter = $Tokoh


func _ready() -> void:
	tokoh.hit.connect(func(_sasaran: Node2D) -> void: tokoh.hit_stop())


func _physics_process(_dt: float) -> void:
	tokoh.move(Input.get_axis("ui_left", "ui_right"), Input.is_key_pressed(KEY_SHIFT))
	if Input.is_action_just_pressed("ui_accept"):
		tokoh.jump()
	if Input.is_key_pressed(KEY_X):
		tokoh.attack()
```

Daftar lengkap fungsi dan sinyal, serta contoh pemain melawan musuh, ada di [CARA-PAKAI.md](CARA-PAKAI.md#mengendalikan-dari-skrip-game).

## Dokumentasi

| Dokumen | Isi |
|---|---|
| [CARA-PAKAI.md](CARA-PAKAI.md) | Panduan lengkap membuat dan memakai karakter |
| [docs/fitur.md](docs/fitur.md) | Daftar semua fitur dan yang belum ada |
| [docs/format.md](docs/format.md) | Format file karakter dan data karakter |
| [docs/PRD.md](docs/PRD.md) | Tujuan produk dan arah versi Rust |
| [docs/plan.md](docs/plan.md) | Tahap pengembangan |

## Struktur folder

| Lokasi | Isi |
|---|---|
| `characters/` | Sumber setiap karakter: `drawing.svg` dan `character.toml` |
| `godot/` | Proyek Godot: demo, addon, dan karakter hasil build |
| `godot/addons/bonekit/` | Addon Godot yang mengimpor file karakter sebagai scene, beserta skrip dan shader karakternya. Disalin ke game |
| `godot/characters/` | Hasil build, satu file per karakter |
| `crates/` | Program pembuat karakter dalam Rust: `core` (pustaka dan gerak bawaan tiap jenis tubuh) dan `cli` (program `bonekit`) |
| `tools/to_toml.gd` | Pengubah data karakter lama (`character.cfg`) menjadi `character.toml` |
| `godot/demo/` | Scene demo. Latarnya dibuat dari `godot/demo/bg/` dengan `demo/build_bg.gd` di tag `prototype-v2` |
| `tests/` | Pemeriksaan otomatis |
| `tests/reference/` | Hasil prototipe sebagai pembanding, lihat [docs/acuan.md](docs/acuan.md) |
| `experiments/` | Percobaan sekali pakai, bukan bagian dari alat |
| `docs/` | Dokumentasi: daftar fitur, PRD, dan rencana pengembangan. Video dan gambar contoh ada di `docs/media/` |

## Pengujian

```sh
tests/check.sh
```

Perintah ini membangun dan memeriksa semua karakter di `characters/`, termasuk karakter baru. Hasil yang benar berakhir dengan `ALL OK`.

Angka kecepatan di browser dan di Mac, beserta cara mengukurnya, ada di [docs/pengukuran.md](docs/pengukuran.md).

## Pengembangan

Rencananya ada di [docs/plan.md](docs/plan.md). Program `bonekit` membaca `drawing.svg` dan `character.toml`, lalu menulis satu file karakter ([docs/format.md](docs/format.md)).

```sh
cargo run -- check characters/_template          # periksa satu folder karakter
cargo run -- build characters/_template -o /tmp/template.bonekit
cargo test                                       # uji program Rust
tests/check.sh                                   # perilaku semua karakter di Godot
tests/compare.sh                                 # bandingkan hasilnya dengan prototipe
```

Pembuat karakter yang lama, dalam GDScript, masih ada di tag `prototype-v2` dan menjadi asal data pembanding di `tests/reference/`.

Sebelum push, jalankan juga pemeriksaan yang dipakai CI:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Batasan saat ini

- Belum diuji di HP.
- Hanya mendukung tubuh dua kaki dan empat kaki.
- Belum ada stun, serangan beruntun (combo), dan tangkisan.
- Belum ada editor visual; karakter dibuat lewat SVG dan file data.

---

Proyek ini sebelumnya bernama Rive Alt.

Bonekit adalah proyek mandiri dan tidak berafiliasi dengan Rive.
