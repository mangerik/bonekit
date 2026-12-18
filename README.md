# Bonekit

Pembuat karakter dan animasi vektor 2D untuk **Godot 4**. Gambar SVG dan satu file data dibangun dengan satu perintah menjadi scene Godot yang siap dipakai di game, lengkap dengan tulang, animasi, dan skrip pengendali.

![Duel Kirana melawan Gupala](docs/duel.webp)

## Fitur

- **Vektor sungguhan.** Gambar karakter diubah menjadi mesh poligon, jadi tetap tajam saat kamera zoom dekat.
- **Animasi bawaan.** Diam, jalan, lari, rem, lompat, serang, kena, kalah, dan bangun langsung berfungsi untuk tubuh dua kaki dan empat kaki.
- **Kaki menapak.** Langkah mengikuti jarak yang ditempuh, sehingga telapak tidak meluncur di lantai.
- **Gerak sekunder.** Rambut, ekor, dan kain berayun sendiri mengikuti gerakan tubuh.
- **Wajah hidup.** Kedipan, lirikan, alis, dan mulut bisa dianimasikan.
- **Siap untuk game.** Ada fungsi untuk bergerak dan bertarung, sinyal, serta area pukulan.
- **Klip sendiri.** Gerakan baru cukup ditambahkan di file data, tanpa mengubah kode.
- **Pesan kesalahan yang jelas.** Build menyebut bagian yang salah dan tidak menimpa scene lama.

## Karakter contoh

| Oren | Kirana | Gupala |
|:---:|:---:|:---:|
| ![Oren berlari](video/v2-oren-lari.png) | ![Kirana menyerang](video/v2-kirana-serang.png) | ![Gupala menyerang](video/uji-gupala-serang.png) |
| Kucing, empat kaki | Petualang, dua kaki | Penjaga candi, dua kaki bertubuh besar |

Video lengkap: [Kirana dan Oren](video/karakter-demo-v2.mp4) · [Gupala dan duelnya](video/uji-gupala.mp4)

## Mulai cepat

Kebutuhan: **Godot 4.7**. Dikembangkan dan diuji dengan Godot 4.7.2 di macOS.

```sh
git clone https://github.com/mangerik/bonekit.git
cd bonekit

export GODOT=/opt/homebrew/bin/godot   # sesuaikan dengan lokasi Godot
"$GODOT" --headless --path . --import  # sekali saja setelah clone
"$GODOT" --path .                      # jalankan demo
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

1. Salin contoh terkecil:

   ```sh
   cp -R sumber/_contoh sumber/nama
   ```

2. Gambar ulang `sumber/nama/drawing.svg`, lalu sesuaikan titik sendi di `sumber/nama/character.cfg`.
3. Bangun karakternya. Hasilnya ada di `karakter/nama/nama.scn`.

   ```sh
   ./buat.sh nama
   ```

4. Lihat semua gerakannya:

   ```sh
   "$GODOT" --path . -- --lihat=nama
   ```

Aturan gambar, isi file data, dan cara membuat serangan dijelaskan di **[CARA-PAKAI.md](CARA-PAKAI.md)**.

## Memakai karakter di game

Salin `karakter/runtime/` dan folder karakter yang dipakai ke `res://karakter/` di proyek Godot, lalu taruh scene karakternya di atas lantai yang punya collision. Contoh skrip pada node induk, dengan karakter sebagai anak bernama `Tokoh`:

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

## Struktur folder

| Lokasi | Isi |
|---|---|
| `sumber/` | Sumber setiap karakter: `drawing.svg` dan `character.cfg` |
| `karakter/` | Hasil build dan `runtime/`, yang disalin ke game |
| `alat/` | Kode pembuat karakter dan gerak bawaan tiap jenis tubuh |
| `demo/` | Scene demo |
| `uji/` | Pemeriksaan otomatis |
| `crates/` | Versi Rust, masih kerangka kosong: `core` (pustaka) dan `cli` (program) |
| `video/`, `docs/` | Video dan gambar contoh |

## Pengujian

```sh
uji/cek.sh
```

Perintah ini membangun dan memeriksa semua karakter di `sumber/`, termasuk karakter baru. Hasil yang benar berakhir dengan `ALL OK`.

## Pengembangan

Alat ini sedang ditulis ulang dalam Rust; rencananya ada di [docs/plan.md](docs/plan.md). Versi yang dipakai sekarang tetap versi Godot di atas. Bagian Rust membutuhkan **Rust 1.85** atau lebih baru.

```sh
cargo build    # bangun semuanya
cargo run      # jalankan programnya; sekarang baru mencetak versi
cargo test     # jalankan uji
```

Sebelum push, jalankan juga pemeriksaan yang dipakai CI:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
```

## Batasan saat ini

- Belum diuji di HP.
- Hanya mendukung tubuh dua kaki dan empat kaki.
- Belum ada serangan beruntun (combo) dan tangkisan.
- Belum ada editor visual; karakter dibuat lewat SVG dan file data.

---

Proyek ini sebelumnya bernama Rive Alt.

Bonekit adalah proyek mandiri dan tidak berafiliasi dengan Rive.
