![Tanda Bonekit, huruf K putih dengan batang tegak berbentuk tulang di kotak hitam, dengan namanya di sampingnya, dan di bawah keduanya "Vector characters for Godot 4 and the web". Di pemandangan cerah dengan gunung berapi dan pohon palem, ular Naga menjulurkan lidah, kucing Oren melompat, Raka mengayunkan loncengnya, dan Kirana menyerang dari udara ke arah raksasa batu Gupala, yang mengangkat gadanya sementara burung putih Jalak hinggap di mahkotanya](docs/cover.webp)

# Bonekit

[English](README.md) · **Bahasa Indonesia**

Karakter, maskot, dan UI yang bergerak, untuk web dan **Godot 4**. Gambar SVG dan satu file data dibangun dengan satu perintah menjadi satu file karakter, yang dikenali Godot sebagai scene yang siap dipakai di game, lengkap dengan tulang, animasi, dan skrip pengendali.

Bonekit gratis dan sumber terbuka: programnya, editornya, addon Godot, dan pemutar untuk halaman web. Tidak perlu akun. Ambil dari **[halaman rilis](https://github.com/mangerik/bonekit/releases)**, atau lihat karakternya bergerak di [bonekit.com](https://bonekit.com/id/).

Ikuti [@bonekithq](https://x.com/bonekithq) di X, atau tulis ke [erik@bonekit.com](mailto:erik@bonekit.com).

![Duel Kirana melawan Gupala](docs/duel.webp)

## Fitur

| Fitur | Keterangan |
|---|---|
| **Vektor sungguhan** | Gambar menjadi mesh poligon dengan garis luar otomatis, tetap tajam di ukuran berapa pun |
| **Gerakan bawaan** | Diam, jalan, lari, rem, lompat, serang, kena, kalah, dan bangun langsung berfungsi untuk tubuh dua kaki dan empat kaki, dan dalam pose umum untuk kerangka buatan sendiri |
| **Kaki menapak** | Langkah mengikuti jarak yang ditempuh, sehingga telapak tidak meluncur di lantai |
| **State berbasis kondisi** | Perpindahan gerak diatur keadaan fisik karakter, dengan aturan prioritas antar aksi |
| **Pertarungan** | Serangan berdiri, berlari, dan di udara, serangan beruntun, tangkis, dan pusing, dengan area pukulan yang menyala otomatis |
| **Gerak sekunder** | Rambut, ekor, dan kain berayun sendiri mengikuti gerakan tubuh |
| **Wajah hidup** | Kedipan, lirikan, alis, dan mulut bisa dianimasikan |
| **Efek** | Tebasan, ledakan kecil saat pukulan kena, debu, dan bayangan |
| **Siap untuk game** | Enam belas fungsi dan tiga belas sinyal untuk mengendalikan karakter dari skrip |
| **Klip sendiri** | Gerakan baru cukup ditambahkan di file data, tanpa mengubah kode |
| **Program gambar Anda sendiri** | Membaca SVG dari Inkscape, Figma, dan lainnya, tanpa menyunting filenya dengan tangan |
| **Editor** | Program tersendiri yang memutar semua gerakan tanpa Godot. Anda menggambar di kanvas kosong atau di dalam karakter, dan agent Anda membuat gambarnya bergerak. Sendi, pose, kunci, dan waktunya diatur dengan menyeret, dan file datanya tetap enak ditulis dengan tangan |
| **Film untuk diunggah** | *Film* di editor menyimpan gerakan, atau seseorang yang memakai sebuah tombol, sebagai film MP4: tegak, persegi, atau lebar |
| **Galeri** | Ambil karya orang lain dan jadikan milik Anda, atau bagikan karya Anda. Setiap karya dilihat seorang manusia dulu. [Cara kerjanya](docs/id/guide.md#galeri) |
| **Obrolan dengan agent Anda** | Di editor Anda mengatakan apa yang harus berubah, dan agent AI di komputer Anda sendiri mengerjakannya. Setiap perubahan ditampilkan dan bisa dibatalkan |
| **Bonekit AI, bila Anda mau** | Obrolan yang sama untuk orang yang tidak punya agent sendiri. Berbayar dan perlu akun. [Penjelasannya](#bonekit-ai) |
| **Perubahan langsung terlihat** | `bonekit watch` membangun setiap kali disimpan, dan Godot menampilkan karakter barunya sendiri |
| **Gambar tanpa Godot** | `bonekit look` melukis semua gerakan di satu lembar, atau satu klip saat demi saat, dalam kurang dari setengah detik |
| **Gerakan dari film** | `bonekit look jump.mp4` memotong film menjadi beberapa saat beserta detiknya, supaya agent bisa menirunya |
| **Pesan kesalahan yang jelas** | Build menyebut file, baris, dan apa yang benar, dan tidak menimpa hasil lama. Petunjuk menyebut hal yang tampak seperti kelalaian |

Daftar lengkap beserta cara kerja tiap fitur ada di **[docs/id/features.md](docs/id/features.md)**.

## Karakter contoh

| Oren | Kirana | Gupala | Raka |
|:---:|:---:|:---:|:---:|
| ![Oren berlari](docs/media/v2-oren-lari.png) | ![Kirana menyerang](docs/media/v2-kirana-serang.png) | ![Gupala menyerang](docs/media/uji-gupala-serang.png) | ![Raka menyerang sambil berlari](docs/media/uji-lelembut-keris.png) |
| Kucing, empat kaki | Petualang, dua kaki | Penjaga candi, dua kaki bertubuh besar | Pendekar dari game Lelembut, dua kaki |

Dua lagi berdiri di atas kerangka buatan sendiri:

| Jalak | Naga |
|:---:|:---:|
| ![Jalak terbang naik](docs/media/jalak.webp) | ![Naga menyemburkan api](docs/media/naga.webp) |
| Jalak bali, dua kaki pendek dan sayap | Ular bermahkota, tanpa kaki sama sekali |

Raka dibuat ulang dari tokoh utama game Lelembut, lalu diuji pada ukuran layar, kecepatan, dan lompatan game itu.

## Mulai cepat

Kebutuhan: **[Godot 4.7](https://godotengine.org/download)** atau lebih baru. Di bawah, perintahnya ditulis `godot`. Di Mac yang tidak punya perintah itu, pakai `/Applications/Godot.app/Contents/MacOS/Godot`.

**Untuk bekerja di jendela, ambil editornya.** Ia memutar karakter tanpa Godot, dan membangunnya ke dalam game Anda. Proyek game-nya juga memerlukan addon, lihat [langkah 3](#3-buat-karakter-sendiri-dan-lihat-di-game-anda).

| Komputer | File di [halaman rilis](https://github.com/mangerik/bonekit/releases) |
|---|---|
| Mac dengan Apple silicon | `bonekit-editor-macos-arm64.dmg` |
| Mac dengan Intel, alpha | `bonekit-editor-macos-intel.dmg` |
| Windows, alpha | `bonekit-editor-windows-x64-setup.exe` |
| Ubuntu dan Debian | `bonekit-editor-linux-x64.deb`. [Cara memasang dan mencopotnya](docs/id/guide.md#editor-di-linux) |
| Linux lain | `bonekit-editor-linux-x64.tar.gz`. [Cara memasang dan mencopotnya](docs/id/guide.md#editor-di-linux) |

**Untuk Windows dan Mac dengan Intel, ini masih alpha.** Filenya berjalan di mesin uji. Satu orang sudah membuka editornya di komputer sungguhan dengan Windows 10; di Mac sungguhan dengan Intel belum ada yang mencobanya. Jadi mungkin masih ada yang kurang mulus, dan [beri tahu kami apa yang rusak](https://github.com/mangerik/bonekit/issues). Pemasang Windows belum ditandatangani: Windows bisa menampilkan "Windows protected your PC"; pilih *More info*, lalu *Run anyway*.

Yang bisa dilakukan editornya ada di [panduan](docs/id/guide.md#editor). `SHA256SUMS` di samping file-file itu berisi checksum-nya.

**Untuk halaman web,** ambil juga `bonekit-web-player.zip`, yang ada di rilis mulai v0.1.0-alpha.8. Isinya pemutar yang siap dipakai dan halaman contoh. [Cara menaruh gambar di halaman](docs/id/guide.md#memasang-di-halaman-web).

**Untuk bekerja dengan perintah,** ikuti ketiga langkah ini. Semuanya dimulai dari folder yang sama, misalnya folder kosong.

### 1. Ambil programnya

Unduh file untuk komputer Anda dan addon Godot, `bonekit-godot-addon.zip`, dari **[halaman rilis](https://github.com/mangerik/bonekit/releases)**:

| Komputer | File |
|---|---|
| Mac dengan Apple silicon | `bonekit-macos-arm64.tar.gz` |
| Mac dengan Intel, alpha | `bonekit-macos-intel.tar.gz` |
| Windows, alpha | `bonekit-windows-x64.zip` |
| Linux | `bonekit-linux-x64.tar.gz` |

Atau dengan [GitHub CLI](https://cli.github.com), contohnya untuk Mac dengan Apple silicon:

```sh
gh release download v0.1.0-alpha.24 --repo mangerik/bonekit --pattern "bonekit-macos-arm64*" --pattern "*addon.zip"
```

Isinya satu program, `bonekit`, yang tidak membutuhkan apa pun lagi, dan lisensi dari yang ada di dalamnya. Buka ke folder `bin`, lalu beri tahu terminal ini tempatnya:

```sh
mkdir bin
tar -xzf bonekit-macos-arm64.tar.gz -C bin
export PATH="$PWD/bin:$PATH"
bonekit --version
```

Di Windows, dengan PowerShell: `Expand-Archive bonekit-windows-x64.zip bin`, lalu `$env:Path = "$PWD\bin;$env:Path"`. Supaya programnya ada di setiap terminal, pindahkan ke folder yang selalu ada di `PATH`.

Program untuk macOS sudah ditandatangani. Bila diunduh lewat browser, macOS bertanya kepada Apple saat program itu pertama dijalankan, dan butuh internet satu kali.

### 2. Bangun contoh dan mainkan

Contoh dan demonya ada di repo ini:

```sh
git clone https://github.com/mangerik/bonekit.git
cd bonekit
bonekit build characters/kirana -o godot/characters
godot --headless --path godot --import
godot --path godot
cd ..
```

Panah untuk jalan, Shift lari, spasi lompat, X serang, Tab ke karakter berikutnya. Tombol lainnya tertulis di layar; menutup jendelanya mengakhiri demo. Repo ini sudah berisi contoh yang jadi, sehingga build Anda baru mengubah sesuatu bila gambarnya diubah.

### 3. Buat karakter sendiri dan lihat di game Anda

Cara ini berlaku untuk proyek Godot mana pun. `mygame` adalah folder proyeknya, yaitu yang berisi `project.godot`.

1. Buka isi addon di proyek itu, sehingga ada folder `mygame/addons/bonekit/`:

   ```sh
   mkdir -p mygame
   unzip bonekit-godot-addon.zip -d mygame
   ```
2. Nyalakan addonnya. Tanpa itu, Godot melewati file `.bonekit` tanpa memberi tahu. Di proyek yang sudah ada: buka di Godot, lalu Project > Project Settings > Plugins > **Bonekit**. Untuk proyek baru, perintah ini membuat proyek kosong dengan addon yang sudah menyala:

   ```sh
   cat > mygame/project.godot <<'END'
   config_version=5

   [editor_plugins]

   enabled=PackedStringArray("res://addons/bonekit/plugin.cfg")
   END
   ```
3. Buat karakter dan bangun ke dalam proyek itu:

   ```sh
   bonekit new hero
   bonekit build hero -o mygame/characters
   ```

   Sekarang `hero/` berisi `drawing.svg` dan `character.toml`, dan hasilnya adalah `mygame/characters/hero.bonekit`. `AGENTS.md` yang pendek di sebelahnya ditujukan untuk [agent AI](#dengan-agent-ai).
4. Lihat hasilnya. Panah, Shift, spasi, dan X menggerakkannya:

   ```sh
   godot --headless --path mygame --import
   godot --path mygame res://addons/bonekit/preview.tscn
   ```

   Jalankan impor setelah addon ditambahkan, dan setelah membangun bila game-nya dijalankan tanpa editor yang terbuka. Pratinjau membaca file terbaru tanpa impor. Impor tidak pernah selesai bila `project.godot` tidak ada.
5. Biarkan Bonekit membangun setiap kali Anda menyimpan. Jalankan ini, buka pratinjau di terminal kedua, lalu ubah satu warna di `hero/drawing.svg`: pratinjau menampilkannya sekitar satu detik kemudian. Ctrl+C menghentikannya.

   ```sh
   bonekit watch hero -o mygame/characters
   ```
6. Lihat semua gerakannya tanpa menekan tombol, atau rekam sebagai video:

   ```sh
   godot --path mygame res://addons/bonekit/preview.tscn -- --show
   godot --path mygame --write-movie "$PWD/moves.avi" --fixed-fps 60 res://addons/bonekit/preview.tscn -- --show
   ```

   Untuk satu lembar gambar, Godot tidak diperlukan: `bonekit look hero -o hero.png`.
7. Pakai karakternya di scene Anda. `hero.bonekit` adalah scene seperti yang lain: seret ke atas lantai yang punya collision, lalu jalankan. Tombol panah berfungsi sampai skrip Anda mengambil alih.

Cara menggambar karakter, letak sendi, dan cara membuat serangan ada di **[panduan](docs/id/guide.md)**.

## Dengan agent AI

Agent bisa menggambar karakter dan membuat gerakannya. Semua yang perlu ia ketahui ada di dalam program, jadi ia tidak memerlukan salinan repo ini: cara kerjanya, aturan kedua file, dan gambar dari hasil buatannya. Cukup katakan sekali:

> Buat karakter game dengan program `bonekit`: seekor rubah bersyal. Jalankan `bonekit guide` lebih dulu dan ikuti isinya.

| Agent menjalankan | dan mendapat |
|---|---|
| `bonekit guide` | Cara membuat karakter yang bagus, langkah demi langkah. Rinciannya ada di `bonekit guide drawing` dan enam topik lain. Isinya berbahasa Inggris |
| `bonekit check hero` | Setiap kesalahan dengan file, baris, dan apa yang benar, serta petunjuk tentang kelalaian. Dengan `--json` sebagai satu objek |
| `bonekit move hero wave` | Gerakan siap pakai, dipaskan ke karakternya |
| `bonekit recolor hero red --clip angry` | Warna lain di satu klip, dan tidak di klip lain |
| `bonekit look hero -o hero.png` | Setiap gerakan sebagai gambar, dan isinya dengan kata-kata |
| `bonekit look hero --clip walk,run -o moves.png` | Sampai empat gerakan saat demi saat di satu lembar, dan petunjuk `check` yang masih tersisa |
| `bonekit look jump.mp4 -o film.png` | Beberapa saat dari film Anda beserta detiknya, untuk meniru gerakan |

Agent yang mengenal Model Context Protocol (MCP) juga bisa disambungkan, sehingga ia menemukan semua ini sendiri dan langsung melihat gambarnya. Di folder proyek Anda, dengan [programnya](#1-ambil-programnya) di `PATH`:

| Program | Yang dilakukan |
|---|---|
| Claude Code | `claude mcp add bonekit -- bonekit mcp` |
| opencode | `opencode mcp add bonekit -- bonekit mcp` |

Lalu katakan apa yang Anda mau: *Buat karakter baru, seekor rubah bersyal.* Agent mendapat delapan alat, `guide`, `new`, `check`, `look`, `move`, `recolor`, `text`, dan `build`. Alat itu hanya bekerja di folder ini, tidak memakai jaringan, dan tidak menjalankan program lain. `bonekit mcp --help` memuat bentuk yang dipakai banyak program lain.

[Editor](docs/id/guide.md#berbicara-dengan-agent-anda) punya obrolan yang mengurus semua ini sendiri dengan agent di komputer Anda.

Tanpa MCP, cara ini berlaku untuk setiap agent yang bisa menjalankan perintah. Di folder buatan `bonekit new`, agent menemukan panduannya sendiri, karena kebanyakan agent membaca `AGENTS.md` di dalamnya. Makin baik sebuah agent melihat dan menggambar, makin baik karakternya; hasil agent yang tidak bisa melihat gambar perlu Anda lihat sendiri. Teks yang sama ada di [skills/bonekit](skills/bonekit/SKILL.md), dalam bentuk yang dikenal agent sebagai skill.

## Bonekit AI

**Anda tidak harus memakainya.** Bonekit AI untuk orang yang tidak punya agent AI sendiri dan ingin satu yang sudah siap di obrolan editor. Layanan ini berbayar, dengan kredit, dan perlu akun. Bila Anda sudah membayar agent seperti Claude Code atau Codex, pakai itu saja: obrolannya bekerja dengan cara yang sama, tanpa akun di tempat kami.

- **Yang gratis tetap gratis.** Tidak ada fitur Bonekit yang dipindahkan ke balik pembayaran.
- **Ke mana kata-kata Anda pergi.** Dengan Bonekit AI, kata-kata Anda, gambar Anda, saat-saat yang dipotong dari film Anda, dan file karakternya melewati server kami menuju perusahaan yang menjalankan model AI-nya. Kami tidak menyimpannya. Yang kami simpan tertulis di [halaman privasi](https://bonekit.com/id/bonekit-ai/privacy/).
- **Yang terbuka.** `bonekit-ai`, program di komputer Anda yang berbicara dengan server kami, ada di repo ini di [crates/ai](crates/ai), dan [protokolnya](docs/id/ai-protocol.md) tertulis. Servernya sendiri tidak terbuka.

Harganya ada di [bonekit.com/pricing](https://bonekit.com/id/pricing/), dan cara kerjanya di [panduan](docs/id/guide.md#bonekit-ai).

## Mengendalikan dari skrip

Contoh skrip pada node induk, dengan karakter sebagai anak bernama `Hero`:

```gdscript
extends Node2D

@onready var hero: VectorCharacter = $Hero


func _ready() -> void:
	hero.hit.connect(func(_target: Node2D) -> void: hero.hit_stop())


func _physics_process(_dt: float) -> void:
	hero.move(Input.get_axis("ui_left", "ui_right"), Input.is_key_pressed(KEY_SHIFT))
	if Input.is_action_just_pressed("ui_accept"):
		hero.jump()
	if Input.is_key_pressed(KEY_X):
		hero.attack()
```

Daftar lengkap fungsi dan sinyal, serta contoh pemain melawan musuh, ada di [panduan](docs/id/guide.md#mengendalikan-dari-skrip-game).

## Dokumentasi

| Dokumen | Isi |
|---|---|
| [docs/id/guide.md](docs/id/guide.md) | Panduan lengkap membuat dan memakai karakter |
| [docs/id/features.md](docs/id/features.md) | Daftar semua fitur dan yang belum ada |
| [docs/format.md](docs/format.md) | Format file karakter dan data karakter |
| [docs/id/runtime-spec.md](docs/id/runtime-spec.md) | Perilaku karakter di dalam game, untuk runtime engine lain, beserta data ujinya |

## Mengembangkan Bonekit

| Folder | Isi |
|---|---|
| `characters/` | Sumber karakter contoh: `drawing.svg` dan `character.toml`. `_template` adalah yang disalin `bonekit new`, dan `_mascot`, `_switch`, serta `_loader` yang disalinnya dengan `--mascot`, `--switch`, dan `--loader` |
| `components/` | [Sakelar, slider, penanda muat, ikon, dan tombol yang sudah jadi](components/README.md#komponen-yang-sudah-jadi) untuk halaman web, yang disalin oleh `bonekit new --from` |
| `crates/` | Programnya dalam Rust: `core` (pustaka, dan gerak bawaan tiap jenis tubuh), `cli`, dan `play`, runtime tanpa engine: di dalam game ia melakukan apa yang dilakukan addon di Godot. `web` adalah pemutar untuk halaman web, dibangun oleh `tools/build-player.sh` dan dikemas seperti di rilis oleh `tools/pack-player.sh` |
| `crates/godot/` | `play` sebagai pustaka untuk Godot, bagi game yang ingin menghemat waktu. `tools/build-core.sh` membangunnya, dan [panduan](docs/id/guide.md#inti-rust-untuk-banyak-karakter-atau-perangkat-yang-lambat) menjelaskan kapan itu berguna. Workspace Cargo tersendiri |
| `crates/hints/` | Yang ditunjuk `bonekit check` di samping kesalahan. Editor mengatakan hal yang sama |
| `crates/moves/` | Gerakan siap pakai, dan cara memaskannya ke sebuah badan |
| `crates/words/` | Font untuk tulisan di dalam gambar, dan bentuk hurufnya. Editor memakai yang sama |
| `crates/ai/` | `bonekit-ai`, yang masuk ke Bonekit AI dan menjalankan agentnya. Editor menjalankannya, dan hanya untuk orang yang memilih Bonekit AI. Workspace Cargo tersendiri |
| `editor/` | Editor, juga dalam Rust. Punya workspace Cargo sendiri |
| `godot/` | Proyek Godot berisi addon, demo, dan karakter hasil build |
| `tests/` | Pemeriksaan otomatis, data acuan dari prototipe beserta batasnya ([tests/README.md](tests/README.md), bahasa Inggris), dan gambar uji |
| `site/` | Halaman demo. `tools/build-page.sh` menambahkan pemutar web dan karakternya, lalu menulis halaman itu ke `target/page/`, tanpa Godot. `site/godot/` adalah versinya di Godot, yang ditautkan dari halaman itu; `tools/build-godot-page.sh` membangunnya ke `target/page/godot/`. `tools/page-media.sh` merekam ulang poster versi itu serta film Jalak dan Naga. `node tools/cover.mjs` membuat ulang gambar di atas halaman ini dari halaman yang sudah dibangun |
| `skills/bonekit/` | Yang dicetak `bonekit guide`, dan gambar dari `bonekit look examples`. Keduanya tertanam di program |
| `tools/to_toml.gd` | Pengubah `character.cfg` lama menjadi `character.toml` |
| `docs/` | Dokumentasi, dengan gambar di `docs/media/` |

Membangun programnya membutuhkan [Rust](https://rustup.rs) 1.89 atau lebih baru:

```sh
cargo install --path crates/cli    # memasang bonekit buatan sendiri
cargo install --path editor        # memasang bonekit-editor buatan sendiri, butuh Rust 1.95. Obrolannya memakai bonekit di atas
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test
tests/check.sh                     # perilaku semua karakter di Godot, berakhir dengan ALL OK
tests/compare.sh                   # bandingkan karakternya dengan prototipe
tests/pictures.sh                  # bandingkan gambar bonekit look dan editor dengan gambar Godot
```

Skrip itu mencari Godot di `/opt/homebrew/bin/godot`; isi `GODOT` bila letaknya lain. Skripnya membutuhkan shell Unix.

Cara mengirim perubahan ada di [CONTRIBUTING.md](CONTRIBUTING.md) (bahasa Inggris). Kelemahan keamanan dilaporkan secara tertutup, lihat [SECURITY.md](SECURITY.md).

## Batasan saat ini

- Baru diuji di satu HP Android yang kencang. HP yang lebih lambat dan iPhone belum dicoba.
- Tulang dan bagian baru, gelombang, dan efek ditulis di file data, bukan di editor.

## Lisensi

Kode Bonekit berlisensi salah satu dari

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), atau
- lisensi MIT ([LICENSE-MIT](LICENSE-MIT)),

sesuai pilihan Anda. Ini mencakup programnya, termasuk editor dan `bonekit-ai`, addon Godot, dan karakter awal di `characters/_template`, `characters/_mascot`, `characters/_switch`, dan `characters/_loader`, serta komponen yang sudah jadi di `components/`, yang disalin oleh `bonekit new`.

Karakter contoh adalah gambar, bukan kode, dan tidak tercakup lisensi di atas:

- **Oren, Kirana, Gupala, Jalak, dan Naga** bebas dipakai dengan lisensi [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.id). Cantumkan "Bonekit example characters by mangerik".
- **Raka** hanya contoh dan semua haknya dilindungi, karena ia karakter pemain di game Lelembut. Anda boleh membangun dan mempelajarinya di dalam repo ini, tetapi tidak boleh memakainya di karya sendiri atau menyebarkannya.

[characters/LICENSE.md](characters/LICENSE.md#lisensi-karakter-contoh) menyebut file mana yang tercakup setiap aturan. Karakter buatan Anda sendiri tetap milik Anda.

**Nama dan logonya** tidak termasuk dalam lisensi ini. Anda boleh mengatakan bahwa sesuatu dibuat dengan Bonekit tanpa bertanya. Minta izin lebih dulu untuk memakainya pada versi yang diubah, pada layanan daring atau berbayar, atau di nama produk. Aturan lengkapnya ada di [TRADEMARK.md](TRADEMARK.md#nama-dan-logo-bonekit).

Programnya memuat pustaka buatan orang lain. [NOTICES.txt](NOTICES.txt) berisi lisensinya dan ada di setiap unduhan yang memuat program. Pemutar untuk halaman web punya [filenya sendiri](crates/web/NOTICES.txt).

Huruf di editor adalah [Inter](https://rsms.me/inter/), dipotong sampai yang diperlukan saja, dan di halaman demo [IBM Plex Sans](https://github.com/IBM/plex), keduanya dengan SIL Open Font License, lihat [editor/fonts/OFL.txt](editor/fonts/OFL.txt) dan [site/fonts/OFL.txt](site/fonts/OFL.txt). Ikon keduanya dari [Lucide](https://lucide.dev) dengan lisensi ISC, lihat [editor/fonts/LUCIDE.txt](editor/fonts/LUCIDE.txt). Tanda agent di editor dari [Lobe Icons](https://github.com/lobehub/lobe-icons) dengan lisensi MIT, lihat [editor/fonts/LOBE-ICONS.txt](editor/fonts/LOBE-ICONS.txt). Tanda-tanda itu tetap merek dagang pemiliknya.

Film dibaca oleh [rust_h264](https://github.com/roticv/rust_h264) dan [rust_h265](https://github.com/roticv/rust_h265), yang ada di dalam `bonekit`. Keduanya berlisensi MIT atau Apache License 2.0, sesuai pilihan Anda, sama seperti Bonekit.

**H.264 dan H.265 dipatenkan di beberapa negara**, apa pun lisensi kodenya. Lisensi bebas untuk sebuah program tidak memberi hak atas paten orang lain. Kami tidak tahu apakah program gratis kecil seperti ini harus membayar, atau apakah orang yang memasangnya di produk sendiri harus membayar. Ini bukan nasihat hukum. Bila Anda memasang Bonekit di sebuah produk, tanyakan kepada orang yang memahami bidangnya.

---

Bonekit adalah proyek mandiri dan tidak berafiliasi dengan Rive.
