# Panduan Bonekit

[English](../guide.md) · **Bahasa Indonesia**

Satu folder karakter (gambar SVG + data) dibangun dengan satu perintah menjadi satu file karakter, yang dikenali Godot sebagai scene siap pakai di game: tulang, animasi diam, jalan, lari, rem, lompat, serang, kena, kalah, bangun, plus skrip pengendali dan area pukulan. Semua gambar menjadi mesh poligon, jadi tetap tajam di zoom berapa pun.

Contoh lengkap untuk ditiru: `characters/kirana` (dua kaki), `characters/gupala` (dua kaki, badan besar, gada yang selalu dipegang), `characters/raka` (dua kaki, tampil kecil di game potret, kuda-kuda lebar), `characters/oren` (empat kaki), serta dengan [kerangka sendiri](#kerangka-sendiri) `characters/jalak` (burung) dan `characters/naga` (tanpa kaki). Contoh terkecil yang tetap bisa semua gerakan: `characters/_template`.

Cara memasang program dan addonnya ada di [README](../../README.id.md#mulai-cepat). Seperti di sana, `hero` adalah folder karakter Anda dan `mygame` folder proyek Godot Anda yang sudah berisi addon. Untuk mencoba perintahnya dengan contoh di repo ini, pakai `characters/kirana` sebagai `hero` dan `godot` sebagai `mygame`.

## Langkah membuat karakter baru

Ini langkah untuk karakter game. Karakter yang hanya berdiri dan memainkan klip, misalnya di halaman web, adalah [maskot](#maskot), dan sakelar atau penanda muat bergambar adalah [benda tersendiri](#sakelar-penanda-muat-dan-ikon-bergambar).

1. Buat folder: `bonekit new hero` (dua kaki, tanpa wajah). Untuk wajah, senjata, efek, dan rantai lengkap, salin `characters/kirana`. Untuk empat kaki, salin `characters/oren`. Nama folder = nama karakter: huruf, angka, `_`, dan `-`, tanpa spasi.
2. Gambar ulang `drawing.svg`. Tokoh menghadap **kanan**, pandangan tiga perempat.
3. Isi `character.toml`: titik sendi di `[bones]`, telapak di `[legs]`, urutan tumpuk di `[parts]`, wajah bila ada.
4. Bangun: `bonekit build hero -o mygame/characters` (lihat "Program `bonekit`"), lalu `godot --headless --path mygame --import`. Hasil: `mygame/characters/hero.bonekit`.
5. Bila ada `error:`, baca file, nomor baris, dan nama bagiannya, betulkan, ulangi. Beberapa kesalahan bisa tampil sekaligus, dan file lama tidak disentuh selama masih ada kesalahan. `bonekit check hero` juga memberi [petunjuk](#kesalahan-dan-petunjuk).
6. Lihat semua gerakannya sebagai gambar (lihat "Memeriksa"), lalu ubah pose. Semua gerakan sudah jalan dari pose bawaan jenis tubuh; pose sendiri membuatnya punya gaya.
7. Serangan adalah yang paling perlu dibuat khusus: senjata, pose, dan efek tebasan (lihat "Serangan").

## Maskot

Maskot berdiri atau melayang di suatu tempat dan memainkan klip. Ia diam sambil bernapas, dan punya klip yang Anda berikan. Ia tidak berjalan, melompat, atau bertarung, dan tidak punya badan untuk fisika. Gunanya untuk halaman web, aplikasi, menu game, atau merek. Cara membuatnya:

```sh
bonekit new pip --mascot
```

Hasilnya seekor lobak kecil dengan wajah, daun yang berayun, dan empat gerakan: wave, cheer, nod, dan talk. Gerakan itu milik lobaknya, yang punya dua lengan. **Karakter lain mendapat klip lain**, menurut apa yang dimilikinya dan siapa dia: yang tanpa lengan tidak melambai, dan yang melayang tidak berdiri. Hapus yang tidak cocok, lihat [Gerakan yang cocok](#gerakan-yang-cocok). Bila ada gambar maskotnya, mulailah dengan [gambar itu](#mengikuti-gambar) dan bukan dengan lobaknya. Satu baris di `character.toml` menjadikannya maskot. Tanpa baris itu, karakternya adalah karakter game:

```toml
[character]
kind = "mascot"
origin = [240, 700]
shadow = [110, 13]
```

Gambar, sendi, bagian, wajah, rantai, dan efek sama dengan karakter lain. Yang berbeda:

| | Di maskot |
|---|---|
| `body` | Boleh tidak ditulis. Kerangkanya lalu [buatan sendiri](#kerangka-sendiri): `root`, sebuah batang tubuh di atasnya, dan apa pun yang Anda mau |
| `collision`, `jump_speed`, `gravity`, `dust` | Tidak ada |
| `[legs]` | Hanya bila telapaknya harus tetap di tempat selagi badan menekuk: `bones`, `ball`, dan `bend`, tanpa angka langkah. Tanpa kaki, gambar sepatunya sebagai bagian di `root` |
| Klip | `[idle]`, dan klip sendiri sebagai `[clip.nama]`, yang bisa dipanggil [`[on]`](#reaksi-di-dalam-file). `[walk]`, `[land]`, `[attack]`, dan semua klip game lainnya ditolak |
| Arah pandang | Boleh melihat ke orang yang melihatnya, dan dengan satu baris [`[follow]`](#mengikuti-pointer) ia memandang mouse. Karakter game menghadap ke kanan |

**Klipnya.** Napas, lirikan, dan kedipan sudah ada di `[idle]`; tulis di sana apa lagi yang ia lakukan selagi menunggu. Setiap gerakan lain adalah [klip sendiri](#klip-buatan-sendiri). Yang dibutuhkan klip yang bagus:

- Mulai dan berakhir di pose saat maskot berdiri, sehingga ia keluar dari diamnya dan kembali tanpa sentakan. `fade_in` dan `fade_out` melembutkan sisanya.
- Wajah mengerjakan separuhnya: alis, kelopak, `lid_bend = 1.0` untuk mata yang tertawa, dan mulut. Lengan saja tampak seperti rambu.
- Ada yang memimpin dan ada yang mengikuti: kepala dulu, lalu lengan, lalu yang menggantung.
- Ia meninggalkan tanah dengan `"root.pos"`. Bayangannya tetap di bawah.
- Untuk berbicara, buka dan tutup `mouth` beberapa kali dalam satu atau dua detik. Mainkan lagi klipnya setiap kali selesai, selama ia berbicara.

`bonekit look pip -o pip.png` memperlihatkan diamnya dan setiap klip satu kali.

**Di halaman web.** Bangun maskotnya dengan `bonekit build pip -o site`, dan letakkan kedua file [pemutar](#memasang-di-halaman-web) di sampingnya, `bonekit.js` dan `bonekit.wasm`. Keduanya ada di `bonekit-web-player.zip` di [halaman rilis](https://github.com/mangerik/bonekit/releases), mulai v0.1.0-alpha.8. Halaman ini menampilkannya, dan setiap tombol memainkan satu klip:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <style>canvas { display: block; width: 100%; height: 70vh; }</style>
   <canvas id="mascot"></canvas>
   <button>wave</button> <button>cheer</button> <button>nod</button> <button>talk</button>
   <script type="module">
   	import { Stage } from './bonekit.js';
   
   	const canvas = document.querySelector('#mascot');
   	const stage = await Stage.on(canvas);
   	const pip = await stage.add('pip.bonekit');
   	stage.onframe = () => { stage.view = { x: 0, y: -360, zoom: canvas.clientHeight / 900 }; };
   
   	for (const button of document.querySelectorAll('button')) button.onclick = () => pip.play(button.textContent);
   	pip.addEventListener('clip_finished', (e) => console.log(`${e.detail} is over`));
   </script>
   ```

`play("wave")` menjawab apakah klipnya dimainkan. Klip yang dimainkan saat klip lain berjalan menggantikannya. Sesudah selesai, maskot berdiri diam lagi dan mengirim `clip_finished`. `ownClips` memuat nama-namanya. `faceTowards(-1)`, `place(x, y)`, `size`, dan `stage.reducedMotion` bekerja seperti pada setiap karakter. Semua yang khusus game, misalnya `move()`, tidak melakukan apa-apa.

`clip_completed` dan `clip_cut` menyebut mana dari keduanya yang terjadi.

**Dua tampilan bisa dipilih.** Kaya, seperti karakter game, dengan garis tepi, cahaya, dan bayangan: `bonekit guide` menjelaskan caranya. Atau polos, seperti [benda bergambar di halaman web](#sakelar-penanda-muat-dan-ikon-bergambar), beberapa bentuk tanpa garis tepi. Pilih yang cocok dengan halaman atau mereknya, dan pertahankan di seluruh maskotnya. Untuk yang polos, petunjuk `flat` dari `bonekit check` tidak berlaku.

**Di Godot** ia node yang sama dengan setiap karakter, `VectorCharacter`: `pip.play(&"wave")`, sinyal `clip_finished`, dan `own_clips()`. Ia berdiri di tempat Anda meletakkannya, tidak jatuh dan tidak menabrak apa pun, dan ikut bergerak bila node-nya Anda pindahkan.

**Di [editor](#editor)** daftar di kiri menampilkan apa yang dimiliki maskot: *Standing*, berisi gerak diamnya, dan *Clips*, berisi klip miliknya sendiri. Semua yang khusus game tidak ada: bergerak selagi klip berjalan, area pukulan, dan kotak yang menyentuh dinding. Kolom di layar awal menanyakan apakah ia untuk game, maskot, atau komponen UI.

Di halaman web, maskot bisa menjawab hover, tekan, fokus, dan klik tanpa skrip, lihat [Di dalam tombol atau tautan](#di-dalam-tombol-atau-tautan). Lebih baik lagi bila filenya sendiri yang mengatakannya: [`[on]`](#reaksi-di-dalam-file) menyebut klip yang menjawab klik, klik dua kali, tekan lama, dan saat ia mulai terlihat, dan dengan [`[follow]`](#mengikuti-pointer) mata, kepala, dan badannya mengejar pointer. [`[value.scroll]`](#mengikuti-sebuah-angka) menggerakkannya maju saat halaman digulir. Yang harus bertahan, seperti sedang mendengarkan atau sibuk, adalah sebuah [keadaan](#keadaan-yang-bertahan) yang diaktifkan halamannya: `pip.set('listening', true)`.

## Yang sudah jadi, tinggal ambil

**Baru, dan masih bisa berubah.** Sembilan belas benda bergambar untuk halaman web, sudah jadi: ambil satu, taruh barisnya di halaman Anda, dan ganti warnanya bila mau. Saat diam, masing-masing adalah sakelar, lonceng, atau tempat sampah biasa. Begitu disentuh, ia menjadi seseorang selama sekitar satu detik. Semuanya ada di [`components/`](../../components/README.md), dan halaman demo menampilkannya, masing-masing dengan barisnya.

| `--from` | Apa itu |
|---|---|
| `switch`, `night` | Sakelar: kenopnya berkaki lalu berlari ke ujung lain; matahari menggelinding dan menjadi bulan |
| `checkbox` | Dua mata memandang Anda lalu menjadi tanda centang |
| `heart`, `star` | Ikon yang nyala atau mati: dua yang saling menempel dan menjadi hati; bintang yang melompat bintang |
| `slider` | Seekor anjing panjang yang telinganya berayun |
| `progress` | Dua mata mengikuti cincin sampai tertutup |
| `loader`, `dots` | Penanda muat: garis yang berjalan seperti ulat jengkal; tiga titik yang main lompat kodok |
| `menu`, `search`, `send`, `bell`, `bin`, `copy`, `download`, `refresh`, `play` | Ikon: tiga garis yang ternyata mulut, kaca pembesar yang ternyata mata, pesawat yang menerbangkan tanda centang, lonceng dengan seseorang di bawahnya, tempat sampah yang garisnya adalah mata, lembar yang mengintip lembar lain, baki yang tersenyum, panah yang mengejar ekornya sendiri, dua batang yang menari |
| `button` | Tombol dengan kata, dan seseorang yang mengintip dari tepinya |

Enam belas benda dari v0.1.0-alpha.8, di antaranya `egg` dan `owl`, sudah tidak ada. `--from egg` mengatakan mana yang mengerjakan tugas yang sama. Yang sudah Anda ambil tetap milik Anda dan tetap bekerja.

**Di [editor](#komponen-ui-di-editor)** semuanya ada di layar awal: tekan satu, coba, lalu satu tombol memasangnya di halaman web yang langsung bekerja. **Di terminal** begini caranya:

```sh
bonekit new light --from switch  # folder Anda sendiri, berisi gambar, barisnya, dan lembar gayanya
bonekit build light -o site      # membuat site/light.bonekit
cp light/drawn.css site/
```

`bonekit.js` dan `bonekit.wasm`, yaitu [pemutarnya](#memasang-di-halaman-web), juga harus ada di `site/`. Keduanya ada di `bonekit-web-player.zip` di [halaman rilis](https://github.com/mangerik/bonekit/releases), mulai v0.1.0-alpha.8. Lalu inilah seluruh halamannya:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <link rel="stylesheet" href="drawn.css">
   <script type="module" src="bonekit.js"></script>

   <label class="drawn"><input type="checkbox" role="switch" name="light"><bonekit-view src="light.bonekit" onerror="this.remove()"></bonekit-view> Show tips</label>
   ```

Baris terakhir adalah baris komponennya, dan ada di `light/use.html`. Ganti kata, `name`, dan `id`-nya dengan milik Anda; `for` pada `slider` dan `progress` harus sama dengan `id`-nya. Baris lainnya cukup sekali di satu halaman, berapa pun komponennya.

**Di dalamnya ada kontrol yang asli:** kotak centang, slider, `<progress>`, atau tombol, tak terlihat di atas gambarnya. Jadi keyboard, formulir yang dikirim atau dikosongkan, dan pembaca layar bekerja seperti biasa, dan skrip Anda membaca `checked` dan `value` serta mendengar `change`. Bila gambarnya tidak bisa datang, yang asli yang terlihat. Halaman yang Content-Security-Policy-nya melarang `onerror` di HTML memerlukan `addEventListener('error', …)` untuk itu.

| | Yang dilakukan halaman |
|---|---|
| `switch`, `night`, `checkbox`, `heart`, `star` | Tidak ada. Baca `checked`; `checked` di HTML membuatnya mulai dalam keadaan nyala |
| `slider` | Tidak ada. Skrip yang mengubah `value` mengirim `input` sesudahnya |
| `progress` | Mengisi `value` pada `<progress>` |
| `loader`, `dots` | Setelah selesai memuat: `view.set('done', true)`, yang menjadikannya tanda centang. Sekitar satu detik kemudian seluruh labelnya dihapus |
| `menu` | Barisnya mengganti `aria-expanded` dan keadaan `open`; skrip Anda menampilkan menunya |
| `play` | Barisnya mengganti `aria-pressed`; skrip Anda memutar dan menjeda |
| `copy`, `download`, `send` | Skrip Anda mengerjakannya pada `click`. Yang ingin menunggu saatnya di gambar mendengarkan `clip_mark` |
| `refresh`, `button` | `aria-busy="true"` pada tombol membuatnya terus bergerak sampai Anda menghapusnya |
| Semuanya | `disabled` pada kontrol atau tombolnya |

**Ukurannya** satu baris CSS, `.drawn { --drawn-high: 64px }`, dan untuk slider `--drawn-wide`. Tanpa itu tingginya 40 px, sakelar 32, dan slider selebar 280. `--button` adalah warna `button`. Di bawah 44 px jari sering meleset, jadi lembar gayanya menjaga ruang sedikitnya sebesar itu. Semuanya digambar untuk sampai sekitar dua kali ukurannya di halaman, pada layar yang tajam.

**Warna lain.** Setiap warna tertulis sekali di `<style>` di awal `drawing.svg`, dengan nama benda yang diwarnainya, misalnya `.on` atau `.knob`. Ganti, bangun lagi, lalu lihat: `bonekit look light -o light.png`. Atau katakan kepada agent yang bisa menjalankan perintah:

> Beri sakelar di `light/` warna halaman kita: biru tua waktu menyala. Jalankan `bonekit guide take` dulu.

Satu file cukup untuk halaman terang dan gelap: setiap warna ini menonjol sedikitnya 3 : 1 di atas `#FFFFFF`, `#F4F4F5`, `#17181B`, dan `#232529`. [Tabel di bawah](#sakelar-penanda-muat-dan-ikon-bergambar) memuatnya. Lihat warna Anda di kedua latar.

**Gerak atau gambar lain** adalah perubahan pada kedua file yang sama, seperti kata [bagian berikutnya](#sakelar-penanda-muat-dan-ikon-bergambar). Lisensi semuanya sama dengan programnya, MIT OR Apache-2.0: pakai, ubah, dan jual; di halaman tidak perlu disebutkan asalnya.

## Sakelar, penanda muat, dan ikon bergambar

**Baru, dan masih bisa berubah.** `kind = "ui"` adalah untuk benda bergambar di halaman web: sakelar, penanda muat, ikon yang beraksi. Ia diam sampai ada yang terjadi. Tidak ada yang bernapas, tidak ada tanah dan bayangan, dan filenya kecil.

**Tombol polos dibuat dengan CSS**, bukan dengan Bonekit: tombol yang berganti warna, sedikit membesar, atau menggeser ikon. Bonekit adalah untuk karakter di dalam tombol, sakelar bergambar, penanda muat, ikon yang beraksi, dan maskot.

```sh
bonekit new light --switch      # kenop yang berguling lalu mekar sebagai bunga
bonekit new loading --loader    # tunas yang disiram sampai berbunga
```

Ikon juga dimulai dari salah satunya. Gambar benda Anda sendiri di atasnya: keduanya milik kami, dan `bonekit check` mengatakannya selama path-nya masih ada. Hanya ini yang perlu dikatakan file seperti itu tentang bagian-bagiannya:

```toml
[character]
kind = "ui"
box = [0, 0, 240, 128]

[parts]
track = {}
knob = { at = [64, 64] }
face = { on = "knob" }
```

| | |
|---|---|
| `box` | Kiri, atas, lebar, dan tinggi di dalam gambar: yang memenuhi elemen di halaman. Klip boleh melewatinya |
| `pixels` | Hanya untuk yang ditampilkan besar: berapa piksel paling banyak yang didapat sisi panjangnya di layar. Tanpa itu 400, yaitu 200 piksel CSS di layar yang tajam. Bila tampil lebih besar, bentuk bulat menjadi bersudut; angka yang lebih tinggi menjaganya tetap bulat dan membuat filenya lebih besar |
| `at` | Titik tempat sebuah bagian berputar dan membesar. Tanpa itu, sebuah bagian tidak bergerak sendiri. Lalu `knob = 20` memutarnya, `"knob.pos"` menggesernya, dan `"knob.scale"` membesarkan atau mengecilkannya, lihat [Klip gerak](#klip-gerak) |
| `on` | Bagian yang diikutinya |

`[bones]` hanya perlu untuk bagian yang menekuk, dan bekerja seperti pada [kerangka sendiri](#kerangka-sendiri); `root` sudah ada, di tengah kotaknya. `body`, `origin`, `shadow`, `collision`, `[legs]`, `[facing_left]`, dan `dust` tidak ada. Wajah, `[chains]`, dan [klip buatan sendiri](#klip-buatan-sendiri) sama seperti pada setiap karakter, tetapi tidak ada yang berkedip atau melirik kecuali Anda menulisnya.

**Tampilannya: benda biasa saat diam, seseorang saat menjawab, lalu benda biasa lagi.** Saat diam, tidak boleh terlihat bahwa ia bisa lebih dari itu. Aturan ini untuk `kind = "ui"`; karakter game dan maskot punya aturannya sendiri.

| | |
|---|---|
| Bentuk | Lingkaran, pil, persegi bersudut bulat, sisi lurus dengan sudut bulat. Dua sampai lima saat diam; bila satu bisa dibuang, buang |
| Garis tepi | Tidak ada: tanpa `data-line`, dan tanpa garis berwarna lain di sekeliling bentuk |
| Warna | Satu warna polos untuk setiap benda. Warna kedua hanya untuk seseorang yang keluar darinya, atau untuk "selesai". Tanpa gradasi, kilap, rona pipi, atau bayangan |
| Ukuran | 120 x 120 dengan 12 kosong di setiap sisi, sakelar 216 x 112. Garis setebal 11 bila berdiri sendiri, 13 sampai 18 bila ia seluruh gambarnya |
| Saat diam | Ia pantas menjadi ikon sebuah produk, tanpa wajah |
| Wajah | Hanya di dalam jawabannya: dua mata putih bulat dengan pupil gelap, di atas putih hanya pupilnya. Mata putih terletak seluruhnya di atas salah satu warna ini: bagian yang keluar dari bentuknya hilang di halaman putih. Tanpa mulut, kecuali mulutnya melakukan sesuatu |
| Gagasan | Satu, dibuat dari yang sudah ada di situ: garis tempat sampah adalah matanya, dua mata kotak centang menjadi centangnya, baki unduhan adalah senyum. Bila seseorang membawa ikonnya sendiri, pertahankan bentuk, garis, dan warnanya, dan cari gagasannya di dalam potongannya |
| Waktu | Arti sebuah klik terlihat dalam 0,2 detik, dan semuanya selesai dalam sekitar satu detik. Tekan 0,06, datang 0,12 sampai 0,18 dengan easing 0.5 sampai 105 hingga 125 persen, lalu dua kali mereda 0,14 dengan -1.8 |

Warna yang cukup untuk halaman terang dan gelap: `#F04A1D` jingga, `#635BFF` ungu, `#0B9D6C` hijau untuk nyala dan selesai, `#E8356D` merah muda, `#858A94` abu-abu untuk mati. `#17181B` dan putih hanya di atas warna itu. Bila orangnya menyebut warna atau gaya lain, itulah yang berlaku.

Lihat dalam ukuran di halamannya: `bonekit look light --size 200 -o light.png`. `bonekit look examples -o examples.png` menampilkan yang sudah jadi di bawah karakternya. Yang belum ada berskala `[0, 0]` di `[idle]`. Atau `[rest]` menyembunyikannya dengan `"eyes.show" = 0`, dan sebuah klip atau keadaan menampilkannya dengan 1; di `[idle]` tidak ada `show`. Yang harus muncul atau hilang perlahan memakai `"eyes.opacity"`, dari 0 sampai 1, dan itu juga boleh di `[idle]`.

**Garis yang memanjang dan ujungnya tetap bulat** adalah sebuah titik pada dua tulang, karena skala akan memipihkan ujungnya. Gambar titiknya dengan kedua belahannya sedikit terpisah, taruh kedua sendinya berjarak 0,6 di sekitar tengahnya, lalu biarkan tulang kedua menariknya:

```toml
# <path id="line" d="M29.8 54 H30.2 A6 6 0 0 1 30.2 66 H29.8 A6 6 0 0 1 29.8 54Z"/>
[parts]
line = { bones = ["from", "to"], tip = [30.6, 60], blend = 0.2 }

[bones]
from = ["root", [29.4, 60]]
to = ["from", [30, 60]]

[clip.draw]
length = 0.4
from = 45                                             # ke arah mana
"to.pos" = [[0.0, [0, 0]], [0.2, [50, 0], 0.5]]       # seberapa panjang
```

**File kecil.** Templatnya sekitar 28 KB, 8 KB dengan gzip. Yang memakan tempat adalah titik, warna, dan kunci. Bila tampil lebih besar dari 100 px, isi `pixels` dengan empat kali ukurannya di halaman.

**Diam berarti diam.** Selama tidak ada yang bergerak di dalamnya, pemutar tidak meminta satu frame pun. File yang `[idle]`-nya bergerak, seperti penanda muat, digambar selama ia terlihat.

**Penanda muat** berputar di `[idle]`, yang akhirnya harus bertemu awalnya. Saat halaman sudah mendapat yang ditunggunya, `view.play('done')` mengakhirinya. Dengan [gerak minimal](#gerak-minimal) `[idle]` diam pada saat pertamanya, jadi katakan juga "Memuat" dengan kata-kata.

**Yang mengikuti** angka, seperti penggeser, cincin yang terisi, atau adegan yang bergulir, atau mengikuti pointer, punya barisnya sendiri di dalam file: [Mengikuti pointer](#mengikuti-pointer) dan [Mengikuti angka](#mengikuti-sebuah-angka), `bonekit guide follow`.

**Isinya menentukan kontrol apa jadinya,** di [editor](#komponen-ui-di-editor) dan di baris yang ditulis editor untuk halaman Anda. Mulailah dari baris yang cocok, dan jangan sertakan keadaan milik yang lain:

| Kontrol | Yang ada di dalam file |
|---|---|
| Sakelar, kotak centang, ikon menyala atau mati | `[state.on]`, dengan `hover` dan `press` |
| Penggeser | Sebuah `[value.nama]`, dengan `hover` dan `press`. Kotaknya lebar, 320 x 64 |
| Kemajuan | Sebuah `[value.nama]`, tanpa `hover` dan `press` |
| Tombol dengan ikon | `hover`, `press`, atau `click` di `[on]`, dan tanpa `on`. Semuanya digambar, tanpa kata-kata |
| Tombol dengan kata-kata | Sama, dengan `box = [0, 0, 120, 72]`: gambar hanya seseorang yang muncul dari balik tepi atasnya, di y = 72. Halaman yang menggambar tombol dan kata-katanya. Di editor, kata-katanya diketik di kiri bawah panggung; sebelum itu yang dipakai adalah namanya |
| Tombol yang tetap tertekan, seperti putar dan jeda | `hover` dan `press`, dan satu keadaan dengan nama sendiri, misalnya `playing` |
| Penanda muat | Tidak satu pun, dan tanpa `click`, karena tidak ada yang menekan penanda muat. Ia berputar di `[idle]`, dan `[state.done]`, yang dinyalakan halamannya, mengakhirinya |

**Sakelar, menyala dan mati,** adalah satu file: `[state.on]` adalah tampilannya selama ia menyala, lihat [Keadaan yang bertahan](#keadaan-yang-bertahan). Templatnya sudah punya, dan berguling ke sana dan kembali dengan sendirinya. Bangun di samping [pemutarnya](#memasang-di-halaman-web), kedua file di `bonekit-web-player.zip`: `bonekit build light -o site`. Sakelarnya sebuah `<button>`, jadi ia bisa dipakai dengan keyboard dan menyebut keadaannya, dan halamannya hanya perlu mengubah `aria-checked`:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <script type="module" src="bonekit.js"></script>
   <style>
   	#light { padding: 0; border: 0; background: none; }
   	#light bonekit-view { width: 90px; height: 48px; }
   </style>
   <button id="light" role="switch" aria-checked="false" aria-label="Light"><bonekit-view src="light.bonekit"></bonekit-view></button>
   <script>
   	const light = document.querySelector('#light');
   	light.onclick = () => light.setAttribute('aria-checked', light.getAttribute('aria-checked') !== 'true');
   </script>
   ```

### Keadaan yang bertahan

**Baru, dan masih bisa berubah.** Klip main sekali lalu selesai. Keadaan bertahan selama sesuatu benar: mouse masih di sana, sakelarnya menyala, maskotnya mendengarkan. Ia untuk `kind = "ui"` dan untuk maskot, bukan untuk karakter game. Isinya sama seperti isi klip: nilai yang dipertahankan, kunci, atau gelombang.

```toml
[state.on]
fade = 0.42
"knob.pos" = [112, 0]
"awake.show" = 1

[state.hover]
"knob.scale" = [1.09, 1.09]

[state.listening]
fade = 0.3
length = 1.6
head = { base = 6, sin = [[3, 1]] }
```

| | |
|---|---|
| `fade` | Berapa detik sampai ia terlihat utuh, dan sampai ia hilang. Tanpa itu 0,15, dan 0 berarti seketika. Keadaan yang berakhir di tengah jalan kembali dari tempatnya saat itu |
| `length` | Lama kunci atau gelombangnya dalam detik, tanpa itu 1,0. Nilai yang dipertahankan tidak membutuhkannya |
| `loop = false` | Berjalan sekali dan tetap di akhirnya. Tanpa itu ia mulai lagi terus-menerus, jadi akhirnya harus bertemu awalnya |

**Beberapa sekaligus.** Setiap keadaan yang aktif terlihat. Bila dua di antaranya menggerakkan hal yang sama, misalnya `"knob.scale"`, yang ditulis belakangan di file yang menang; klip berada di atas semuanya, dan sesudahnya semuanya terlihat lagi. Jadi tulis `[state.press]` sesudah `[state.hover]`: orang yang menekan dengan mouse juga sedang berada di atasnya.

**Yang diaktifkan tombol dengan sendirinya.** `<bonekit-view>` di dalam tombol, tautan, atau `<label>` sebuah kotak centang mengikutinya, juga bila halaman mengubahnya belakangan:

| Keadaan | Aktif selama |
|---|---|
| `hover` | mouse atau pena ada di atasnya. Tidak pernah oleh jari |
| `focus` | browser menampilkan fokusnya, `:focus-visible` |
| `press` | mouse, jari, atau tombol spasi menahannya |
| `on` | ia punya `aria-checked="true"`, `aria-pressed="true"`, atau adalah kotak yang dicentang |
| `busy` | ia punya `aria-busy="true"` |
| `disabled` | ia `disabled` atau `aria-disabled="true"`. Saat itu `hover` dan `press` tidak aktif |

**Nama lain milik Anda,** dan halamannya yang mengatakan kapan itu benar: `view.set('listening', true)`, lalu `view.set('listening', false)`. Itu boleh dikatakan sebelum filenya ada. Jawabannya tidak bila filenya tidak punya keadaan itu. Sama halnya untuk [karakter di panggung](#memasang-di-halaman-web), `pip.set('listening', true)`, dan di Godot, `pip.set("listening", true)` atau `pip.set_state(&"listening", true)`. Pada keduanya tidak ada yang aktif sendiri, `hover` pun tidak. Skrip yang mengubah `checkbox.checked` tidak memberi tahu siapa pun; biarkan ia mengirim `change` sesudahnya.

**`[state.hover]` atau `[clip.hover]`?** Keadaan untuk yang harus terlihat selama mouse masih di sana, dan terlihat lagi sesudah ditekan. Klip untuk gerakan saat ia datang, seperti anggukan, yang sesudahnya kembali seperti semula. Satu file boleh punya keduanya, dan file yang hanya punya klipnya tetap seperti dulu.

**Dengan [gerak minimal](#gerak-minimal)** keadaan tetap terlihat, tetapi ia langsung ada dan diam. **Ia tidak memakan apa pun** selama hanya mempertahankan sesuatu: pemutar meminta frame dalam perjalanan ke sana dan kembali, dan selama kunci atau gelombangnya berjalan.

**Melihatnya.** Lembar dari `bonekit look light` memuat setiap keadaan sekali, dan `bonekit look light --clip state.on -o on.png` menampilkan bagaimana ia datang, bertahan, dan pergi. `bonekit check` memberi petunjuk tentang keadaan yang kosong, yang selalu tertutup keadaan lain, dan nama seperti `hovered` yang tidak diaktifkan tombol mana pun. File dengan keadaan membutuhkan pemutar dan addon dari versi Bonekit yang sama atau lebih baru; yang lebih lama mengatakan bahwa ia tidak bisa membacanya.

### Reaksi di dalam file

**Baru, dan masih bisa berubah.** `[on]` menyebut klip mana yang menjawab perbuatan orang. Ia untuk maskot dan untuk `kind = "ui"`, bukan untuk karakter game. Halamannya tidak membutuhkan skrip atau atribut untuk itu:

```toml
[on]
click = ["cheer", "nod"]      # yang satu kali ini, yang lain kali berikutnya, dan seterusnya
double_click = "wave"
hold = "talk"
seen = "wave"                 # atau { clip = "wave", again = true }
```

| | Dijawab di halaman web saat |
|---|---|
| `click` | ia diklik, atau Enter atau spasi ditekan pada tombol di sekelilingnya. Ini `click` milik halaman sendiri |
| `double_click` | ia diklik dua kali dengan cepat. Kedua kliknya datang lebih dulu dan dijawab juga, jadi klip ini menggantikan klip mereka |
| `hold` | ia ditekan setengah detik tanpa bergeser lebih dari 10 px |
| `seen` | paling sedikit separuhnya terlihat: sekali, atau dengan `again = true` setiap kali ia kembali sesudah sama sekali tidak terlihat |

Isinya satu klip, atau daftar yang bergiliran, selalu dalam urutan yang sama. Klipnya [buatan sendiri](#klip-buatan-sendiri), `[clip.nama]`. Klip itu main di atas [keadaan](#keadaan-yang-bertahan), yang sesudahnya terlihat lagi. Tombol yang tidak aktif (disabled) tidak menjawab apa pun. Dengan [gerak minimal](#gerak-minimal) sebuah reaksi tampil setenang klip lainnya.

**Mana yang menang.** Atribut seperti `click="cheer"` di elemennya, untuk satu tempat ini di halaman; `click=""` tidak menjawab apa pun di sana. Lalu `[on]`. Lalu klip yang namanya memang `click`. Pakailah `[on]` untuk file baru: gambarnya membawa jawabannya sendiri, dan nama klipnya tetap menyebut apa yang diperlihatkannya. Hover, press, release, dan focus tetap memakai [nama dan atribut](#di-dalam-tombol-atau-tautan).

**Setiap klik, tombol keyboard, dan guliran tetap sampai ke halaman, dengan satu pengecualian:** klik tepat sesudah tekan lama yang dijawab `[on]` tidak sampai ke halaman, karena kalau sampai, tekan lama pada tautan akan membukanya. Tekanan yang bergeser, atau jari yang mulai di elemennya lalu menggulir halaman, bukan klik dan bukan tekan lama.

**Tekan lama butuh jalan lain.** Tidak ada yang bisa melakukannya dengan keyboard, dan sedikit yang menemukannya. Yang hanya ditunjukkan `hold` sebaiknya hiasan, atau punya tombol sendiri: `button.onclick = () => view.react('hold')`. Jari yang diam di atas tautan juga membuka menu ponselnya, jadi pakailah tombol untuk `hold`, dengan `-webkit-touch-callout: none; user-select: none` di CSS-nya. `touch-action: manipulation` mencegah ketuk dua kali memperbesar halaman.

**Tanda.** Klip bisa memberi nama pada saat-saat tertentu, untuk suara atau untuk apa pun yang dilakukan halaman tepat saat itu:

```toml
[clip.cheer]
length = 1.6
marks = [[0.48, "jump"], [0.74, "land"]]
```

**Kabar.** Untuk setiap klip buatan sendiri, elemennya mengirim kabar, dan di Godot karakternya:

| Web | Godot | Kapan |
|---|---|---|
| `clip_mark`, `e.detail` berisi `{ mark, clip }` | `clip_mark(tanda, klip)` | klip melewati sebuah tanda |
| `clip_completed`, `e.detail` berisi klipnya | `clip_completed(nama)` | klip main sampai akhir |
| `clip_cut`, sama | `clip_cut(nama)` | ada yang menggantikannya sebelum akhir |

`view.addEventListener('clip_mark', (e) => play(e.detail.mark))`. Dengan gerak minimal kabarnya tetap datang. Saat tidak terlihat, klip berhenti di tempat dan kabarnya ikut menunggu. `clip_finished` milik karakter tetap datang sesudah keduanya, baik klipnya selesai maupun terpotong.

**Di Godot, dan di panggung,** tidak ada yang mengeklik dengan sendirinya: game Anda yang mengatakan `pip.react(&"click")`, dan halaman dengan `Stage` mengatakan `pip.react('click')`. Jawabannya tidak bila filenya tidak punya.

**Memeriksanya.** `bonekit check` menemukan klip yang tidak ada, reaksi tanpa klip, dan tanda di luar klipnya. `bonekit look` menyebut dengan kata-kata apa yang dijawab dan di mana tandanya. File dengan `[on]` atau tanda membutuhkan pemutar dan addon dari versi Bonekit yang sama atau lebih baru; yang lebih lama mengatakan bahwa ia tidak bisa membacanya. Editor menyimpan keduanya dan memainkan klipnya, tetapi reaksinya belum bisa dicoba di sana.

### Mengikuti pointer

**Baru, dan masih bisa berubah.** Dengan `[follow]` sebuah maskot memandang mouse, dan benda bergambar condong ke arahnya. Untuk maskot yang punya wajah, satu baris ini cukup:

```toml
[follow]
```

Matanya bergerak lebih dulu, lalu kepalanya miring dan ikut, dan terakhir badannya sedikit condong. Bila pointer diam 2,5 detik atau meninggalkan halaman, ia memandang ke depan lagi. Ubah yang tidak cocok untuknya:

```toml
[follow]
eyes = 0.8                              # 1 sejauh yang bisa dipandang matanya
head = { most = 9, delay = 0.25 }       # derajat, dan berapa detik ia tertinggal
"head.pos" = [8, 5]                     # sejauh apa ia bergeser, ke samping dan ke atas atau bawah
body = 0                                # tetap di tempatnya
reach = 900                             # mulai dari sini ia tidak bergerak lebih jauh, dalam unit gambar
forget = 4                              # detik tanpa gerakan sampai ia memandang ke depan lagi
```

| | Bila tidak ditulis |
|---|---|
| `eyes` | 1, tertinggal 0,12 detik. 1 adalah seluruh [`eye_travel`](#isi-charactertoml)-nya |
| Tulang wajah | 6 derajat, tertinggal 0,3 detik, dan `.pos`-nya sedikit di atas 1 persen tinggi badan |
| Batang tubuh, tulang pertama di `root` | 2,5 derajat, tertinggal 0,55 detik |
| `reach` | Dua kali tinggi mata di atas tanah |
| `forget` | 2,5 |

**Satu angka** untuk putaran berlaku bagi titik di samping: bagiannya condong ke sana. `[a, b]` menambahkan `b` derajat untuk titik di bawah, dan menguranginya untuk titik di atas. Untuk `eyes` dan `.pos`, satu angka berlaku di kedua arah. Angka di bawah 0 condong menjauh.

**Benda bergambar** tidak punya wajah, jadi ia menyebut apa yang mengikuti: bagian atau tulang mana pun yang punya titik sendiri. Bunga ini menekuk ke arah mouse, tangkainya lebih lambat daripada bunganya:

```toml
[follow]
stem = { most = 8, delay = 0.4 }
flower = { most = 12, delay = 0.2 }
"flower.pos" = [6, 4]
```

**Ia tetap berjalan di bawah semua yang lain.** Klip atau keadaan yang memutar kepala memutarnya dari tempatnya saat itu, dan sesudahnya ia masih memandang Anda. Hanya mata yang tidak bisa melakukan dua hal: klip atau keadaan yang menggerakkan `look` memegangnya selama ia tampil. Yang bergantung pada kepala, seperti rambut dan daun di `[chains]`, ikut berayun.

**Di halaman web** `<bonekit-view>` melakukannya sendiri: mengejar mouse atau pena di mana pun di halaman, dan jari selama ia menyentuh. Klik dan guliran tidak pernah tertahan karenanya. `follow="off"` di elemennya mematikannya di sana. Tombol yang dinonaktifkan tidak memandang, dan dengan [gerak minimal](#gerak-minimal) tidak ada yang memandang. Bila semuanya sudah sampai dan pointer diam, benda bergambar tidak meminta frame.

**Titik lain selain pointer.** Halaman mengatakan `view.lookAt(x, y)`, dengan x dan y seperti `clientX` dan `clientY`, misalnya ke kolom yang sedang diisi, dan `view.lookAhead()` mengakhirinya. Di `Stage` dan di Godot tidak ada yang memandang pointer dengan sendirinya; di sana titiknya adalah titik di dunia:

```gdscript
func _process(_delta):
	$Pip.look_to(get_global_mouse_position())
```

`$Pip.look_ahead()` mengakhirinya. `look_to()` dan `lookAt()` juga bekerja untuk karakter game yang punya mata, tanpa `[follow]` dan tanpa membangunnya lagi: matanya mengejar titik itu dan kepalanya mengangguk. Bila filenya diimpor oleh addon yang lebih lama, pilih sekali di Godot dan tekan *Reimport*, karena tanpa itu `look_to()` menjawab `false`. `[follow]` sendiri hanya untuk maskot dan `kind = "ui"`.

**Memeriksanya.** `bonekit look pip --clip follow -o follow.png` menampilkannya di delapan arah. `bonekit check` menemukan bagian yang tidak ada atau tidak punya titik sendiri, mata yang tidak bisa bergerak, dan yang bergerak lebih jauh dari sendinya. File dengan `[follow]` membutuhkan pemutar dan addon dari versi Bonekit yang sama atau lebih baru; yang lebih lama mengatakan bahwa ia tidak bisa membacanya.

**Jangan jadikan ini petunjuk.** Orang yang memakai jari atau keyboard hampir tidak melihatnya, jadi ini hiasan.

### Mengikuti sebuah angka

**Baru, dan masih bisa berubah.** `[value.name]` menggerakkan klip dengan angka 0 sampai 1: penggeser yang ditarik, kemajuan yang terisi, adegan yang maju saat halaman digulir. Ini untuk `kind = "ui"` dan untuk maskot:

```toml
[value.scroll]
clip = "drive"       # saat pertamanya 0, saat terakhirnya 1
```

| | |
|---|---|
| `clip` | Salah satu [klip buatan sendiri](#klip-buatan-sendiri). Panjangnya tidak penting |
| `ease` | Berapa detik angka yang melompat sampai hampir tiba, 0.15 bila tidak ditulis. Angka yang terus datang, seperti di bawah jari, langsung diikuti. 0 tidak pernah menghaluskan |
| `still` | Angka tempat ia diam saat [gerak dikurangi](#gerak-minimal), berapa pun yang diberikan |

**Penggeser atau penanda kemajuan** tetap yang asli, dan `for` menyebut namanya: gambar menampilkan angkanya. Jadi keyboard, pembaca layar, dan formulir tetap bekerja. Ini seluruh isi `volume/character.toml`. Angka 1 di belakang kunci terakhir membuatnya berjalan rata, seperti angkanya:

```toml
[character]
kind = "ui"
box = [0, 0, 240, 48]

[parts]
track = {}
fill = { at = [24, 24] }
knob = { at = [24, 24] }

[clip.slide]
length = 1.0
"knob.pos" = [[0.0, [0, 0]], [1.0, [192, 0], 1.0]]
"fill.scale" = [[0.0, [0, 1]], [1.0, [1, 1], 1.0]]

[value.volume]
clip = "slide"

[state.focus]
"knob.scale" = [1.12, 1.12]

[state.press]
"knob.scale" = [1.2, 1.2]
```

Dan `volume/drawing.svg`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 48">
  <g id="track"><path d="M24 16 H216 C227 16 227 32 216 32 H24 C13 32 13 16 24 16 Z" fill="#C9D6DB"/><path d="M24 16 C13 16 13 32 24 32 Z" fill="#E4572E"/></g>
  <g id="fill"><path d="M24 16 H216 V32 H24 Z" fill="#E4572E"/></g>
  <g id="knob"><circle cx="24" cy="24" r="18" fill="#E4572E"/><circle cx="24" cy="24" r="8" fill="#FFFFFF"/></g>
</svg>
```

Bangun di samping [pemutarnya](#memasang-di-halaman-web). Penggesernya terletak di atas gambarnya dan tidak terlihat. Pegangannya selebar yang digambar, di sini 48 piksel, sehingga jari memegang apa yang dilihatnya:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <script type="module" src="bonekit.js"></script>
   <style>
   	.slider { position: relative; display: inline-block; }
   	.slider bonekit-view { width: 240px; height: 48px; }
   	.slider input { position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; opacity: 0; appearance: none; }
   	.slider input::-webkit-slider-thumb { appearance: none; width: 48px; height: 48px; }
   	.slider input::-moz-range-thumb { width: 48px; height: 48px; border: 0; }
   </style>
   <span class="slider"><bonekit-view for="volume" src="volume.bonekit"></bonekit-view><input id="volume" type="range" value="40" aria-label="Volume"></span>

   <progress id="loaded" max="100" value="40" aria-label="Loaded"></progress>
   <bonekit-view for="loaded" src="volume.bonekit"></bonekit-view>
   ```

Angkanya masuk ke nilai pertama di file yang tidak bernama `scroll`. [Keadaan](#keadaan-yang-bertahan) `focus`, `press`, `hover`, dan `disabled` juga mengikuti penggesernya. Skrip yang mengubah `volume.value` tidak memberi tahu siapa pun, jadi kirimlah `input` sesudahnya; `<progress>` diketahui dengan sendirinya. Klik pada gambar yang mengikuti `<progress>` memutar jawaban `click` di filenya, karena tidak ada orang yang mengeklik bilahnya. Gambar di samping penggeser atau tombol hanya menjawab saat penggeser atau tombol itu diklik; agar gambarnya sendiri menjawab, tulis `view.onclick = () => view.react('click')`. Tanpa penggeser, atribut memberi angkanya, `value="0.4"`, atau skrip, untuk setiap nilai di file: `view.setValue('volume', 0.4)`, juga sebelum filenya ada, dan `view.getValue('volume')`.

**Bersama guliran** bergerak setiap nilai yang bernama `scroll`, tanpa kata apa pun di halaman:

```html
<bonekit-view src="hill.bonekit" label="A train drives over a hill"></bonekit-view>
```

Nilainya 0 saat tepi atas elemen masuk dari bawah jendela, 0.5 saat ia di tengah, dan 1 saat tepi bawahnya keluar di atas. Di awal dan di akhir halaman, tempat guliran tidak cukup jauh, jalannya lebih pendek, sehingga setiap adegan mulai di 0 dan berakhir di 1. Di dalam kotak yang bergulir, kotak itu yang dihitung. Letakkan yang penting di antara 0.25 dan 0.75. Pemutar tidak pernah menahan guliran, dan jari yang mulai di atas gambar tetap menggulir halaman.

Saat gerak dikurangi, penggeser dan penanda kemajuan tetap menampilkan angkanya, seketika. `scroll` tidak bergerak: ia diam di 0.5, atau di angka yang disebut `still`. Pilih saat yang paling banyak bercerita.

**Di bawah yang lain.** Yang digerakkan klipnya menjadi milik nilai itu, dan `idle` tidak menggerakkannya. Keadaan atau klip yang diputar berada di atasnya selama berlangsung, jadi biarkan masing-masing menggerakkan bagiannya sendiri; `bonekit check` mengatakan di mana mereka bertemu. [Tanda](#reaksi-di-dalam-file) di klipnya dikirim setiap kali angkanya naik melewatinya.

**Di Godot, dan di sebuah panggung,** permainan yang memberi angkanya: `$Bar.set_value(&"volume", 0.4)`, dan `bar.setValue('volume', 0.4)` untuk sebuah `Stage`.

**Melihatnya.** `bonekit look volume --clip value.volume --moments 5 -o volume.png` menampilkan lima angka berdampingan. Saat angkanya diam dan gambarnya sudah tiba, tidak ada yang digambar. Pemutar atau addon yang lebih lama mengatakan bahwa ia tidak bisa membaca file dengan nilai.

**Yang belum bisa**

- Ia untuk halaman web. Godot juga memainkannya, tetapi tombol milik Godot tidak mengenalnya: skrip Anda yang mengatakan `set("hover", true)` dan `react(&"click")`. Di [editor](#komponen-ui-di-editor), keadaan, reaksi, dan gerak mengikutinya dicoba dengan mouse; keadaannya sendiri ditulis di `character.toml`.

## Mengikuti gambar

Orang yang memberi gambar sebuah karakter ingin mendapat karakter itu kembali. Gambarnya lalu menentukan semua yang terlihat: perbandingan ukuran, pose, sisi yang terlihat, warna, garis, dan seberapa banyak rinciannya. Gambar itu didahulukan dari gaya di panduan ini. Tidak ada yang ditambahkan bila tidak ada di gambar: tidak ada lengan, tangan, atau kaki, tidak ada motif, anting kedua, atau mata yang lebih besar. Bila kata-katanya meminta sesuatu yang lain dari isi gambar, kata-katanya yang berlaku.

**Mulai sebagai gambar itu.** Menggambar ulang dengan tangan selalu bergeser dari gambar aslinya. Karena itu maskot bisa dimulai sebagai gambarnya sendiri, dijiplak menjadi bidang-bidang warna:

```sh
bonekit new pip --mascot --picture queen.png
```

Hasilnya `drawing.svg` dengan seluruh gambar di satu bagian, `figure`, sebuah `character.toml` dengan dua tulang dan tanpa klip, dan gambarnya disimpan sebagai `picture.png` di sampingnya. Ini berlaku untuk tokoh dengan warna rata di atas latar polos atau tembus pandang, seperti stiker, logo, atau kartun. Foto, lukisan, dan latar yang tidak polos ditolak; lihat [Menggambar dengan tangan](#menggambar-dengan-tangan). Yang dibaca adalah PNG.

**Sandingkan keduanya** setiap kali gambarnya berubah. Perintah ini menaruh gambar asli dan hasilnya berdampingan, besar, dan menyebut di berapa dari 100 tempat keduanya tampak sama:

```sh
bonekit look pip --picture -o both.png
bonekit look pip --picture --joints -o both.png    # dengan penggaris dalam satuan gambar
```

Tepat sesudah `bonekit new` angkanya sekitar 90. Hasilnya ditampilkan dengan wajah dari `[idle]`. Pemotongan tidak boleh menurunkannya lebih dari beberapa angka: bila turun jauh, ada potongan yang hilang. Lalu sebutkan sendiri apa yang berbeda, dari kepala ke bawah, dan perbaiki. Angka itu tidak melihat wajah yang raut mukanya lain; Anda melihatnya.

### Memotongnya menjadi bagian

Sebutkan dulu apa yang bisa bergerak sendiri pada karakter ini, baru beri nama bagiannya. Biasanya: kepala dengan semua yang ada di atasnya, yang menggantung atau terbang (helai rambut, tepi gaun, lengan baju, telinga, ekor, anting), dan sisanya sebagai batang tubuh. Tiga sampai delapan bagian sudah cukup. Yang berayun sebagai satu benda tidak perlu dipotong: satu bagian menekuk di sepanjang beberapa tulang.

Sebuah bagian adalah gambar yang sama, dilihat lewat jendela. Garis-garisnya tidak disalin dan tidak perlu dibaca:

```svg
<clipPath id="lock_c"><path d="M480 250 L700 180 L700 420 L470 400 Z"/></clipPath>
<g id="lock"><g clip-path="url(#lock_c)"><use href="#picture"/></g></g>
```

Bidang utuh juga bisa masuk ke sebuah bagian, `<use href="#t17"/>`, menurut daftar di awal file.

- **Setiap tempat pada tokohnya ada di satu jendela**, dan dua jendela hanya bertumpuk di sendinya, 10 sampai 20 satuan, di sisi bagian yang digambar lebih dulu. Gambar jendelanya longgar di atas latar, dan teliti hanya di tempat ia memotong tokohnya.
- **Potong di tempat yang tidak terlihat**: sepanjang garis gelap, atau lewat satu warna rata. Jendela bagian yang terletak di atas mengikuti sisi luar garis gelapnya sendiri, supaya garisnya ikut bergerak.
- **Yang tersingkap oleh bagian yang bergerak** tidak boleh berupa lubang, dan tidak boleh berupa benda yang sama untuk kedua kalinya. Keluarkan bagian yang bergerak dari jendela bagian di bawahnya, dan taruh bidang rata dengan warna yang semestinya di bawah potongan itu, sebelum `<use>`: `<path d="..." fill="#1A0B0F"/>`.
- **Sendi** terletak di tempat bagian itu melekat: helai rambut di kepala, lengan baju di bahu, kepala di leher. Tulang sehelai rambut mengikuti garis tengahnya seperti yang tergambar; untuk ini ia tidak perlu lurus. Tekukan 5 sampai 15 derajat per tulang terlihat wajar. Helai yang tergambar melengkung tidak bisa ditekuk jauh.
- Celah tempat latar terlihat, seperti di antara lengan dan badan, menjadi bidang berwarna latar bila seluruhnya ada di dalam tokohnya. Hilangkan: hapus barisnya dari kelompok `picture`.
- Keluarkan `figure` dari `[parts]` dan dari gambarnya bila setiap tempat sudah punya bagian.

### Wajahnya

Orang mengenali karakter dari wajahnya, jadi di sinilah ketelitian paling dibutuhkan. Untuk berkedip dan berbicara, mata dan mulut harus menjadi bagian sendiri, lihat `[eyes]` dan `[face_parts]` di [isi character.toml](#isi-charactertoml).

- **Tutup** setiap mata di gambar dengan bidang rata berwarna kulit, di bagian kepala, sesudah `<use>`. Biarkan yang termasuk bulu mata, alis, atau rambut di atasnya.
- **Ambil matanya dari gambar**, bukan dari bayangan Anda tentang mata. Bidangnya sendiri di daftar pada awal file adalah gambar yang terbaik: `<g id="eye_near"><use href="#t31"/></g>`. Bila bidang jiplakannya bergerigi, gambar satu garis di sepanjangnya: sudut, kemiringan, lebar, dan tinggi yang sama. Mata yang runcing atau miring tidak boleh menjadi bulat.
- **Warnanya tetap.** Mata gelap dengan bagian tengah merah punya bidang gelap sebagai `eye`, yang ditulis pertama dan menjadi topengnya, bidang merah sebagai `iris`, dan `pupil`, `glint`, dan `brow` sekecil atau setenang di gambar, bila perlu sampai bidang dengan `opacity="0"`. Kelopaknya berwarna kulit.
- **Mulut** yang terlihat di gambar adalah `mouth` bila terbuka dan `smile` bila tertutup, di atas tambalan dengan cara yang sama. `[idle]` membuatnya tetap terlihat: `mouth = 1.0` untuk mulut yang terbuka.

Lalu lihat wajahnya besar di samping gambarnya, dengan `--size 1000`. Bila terlihat seperti orang lain, kembali ke wajah jiplakan dan biarkan ia berakting tanpa kelopak: kepala, rambut, dan badan juga bisa menghidupkan maskot.

### Gerakan yang cocok

Tidak ada daftar klip yang dimiliki semua maskot. [`bonekit move pip`](#gerakan-siap-pakai) menyebut gerakan siap pakai mana yang bisa dilakukan badan ini, sebagai awal. Pilih tiga sampai lima menurut apa yang dimiliki karakter ini dan siapa dia, dan beri nama sehingga pembuat halamannya tahu kapan memainkannya:

| Yang dimilikinya | Yang cocok |
|---|---|
| lengan dan tangan yang terlihat | melambai, menunjuk, bertepuk, bersorak dengan lengan ke atas |
| tanpa lengan, atau lengan yang tidak terlihat jelas | menyapa dengan membungkuk atau memiringkan kepala, melompat kecil, berayun, berputar dengan `"root.scale"`, mengangguk, menggeleng. Jangan pernah melambai dengan lengan karangan |
| lengan baju, sayap, telinga, atau ekor | melakukan yang biasanya dilakukan lengan: terangkat, mengepak, membentang, sejauh yang tergambar |
| tanpa kaki, atau melayang | `[idle]` menahannya di udara: `"body.pos" = { base = [0, -30], sin = [[[0, 10], 2, 0.0]] }`. Ia naik, turun, meluncur, dan menukik, dan tidak pernah memipih di tanah |
| mulut yang terbuka | berbicara, tertawa |
| rambut panjang, jubah, rok | mengikuti setiap gerakan sedikit terlambat, sebagai `[chains]`, dan berkibar di `[idle]` bila ada angin di gambarnya |

### Menggambar dengan tangan

Bila gambarnya tidak bisa dijiplak, mulai dengan `bonekit new pip --mascot`, taruh gambarnya di folder itu sebagai `picture.png`, dan baca tempat-tempatnya sebelum menggambar: tinggi kepala dibandingkan seluruhnya, tempat yang terlebar, letak dagu, pinggang, dan tepi gaun, kemiringan badan, letak dan ukuran mata. Gambar siluetnya saja, bandingkan dengan `--picture`, dan lanjutkan hanya bila garis luarnya benar. Lalu warna, lalu garis, lalu rincian, dan bandingkan sesudah masing-masing. Dari foto atau sketsa kasar, pertahankan perbandingan ukuran, warna, dan ciri yang membuatnya dikenali.

Di akhir, katakan kepada orangnya apa yang masih berbeda dari gambarnya.

## Menghidupkan sebuah gambar

Di mana memotong, apa yang digambar di bawah potongan, angka, dan satu contoh utuh: `bonekit guide cut`.

Seseorang sudah membuat gambar, di `drawing.svg`, dan meminta dengan kata-katanya sendiri supaya gambar itu berjalan, melambai, berkedip, atau bergerak. Belum ada `character.toml`. Gambarnya adalah karya orang itu dan tetap seperti adanya; yang Anda tambahkan adalah yang menggerakkannya. Gaya, jumlah, dan kelima lapisan di panduan ini tidak berlaku, jadi abaikan petunjuk `flat`.

**Tentukan ia apa**, menurut yang digambar dan yang diminta:

| Ia adalah | `kind` di `[character]` | Gerakan |
|---|---|---|
| sosok berkaki yang berjalan, melompat, atau bertarung | tidak ada, karakter game | `[idle]` dan `[walk]` ditulis untuknya, yang lain sudah tersedia |
| sosok atau benda yang berdiri di tempatnya dan menyampaikan sesuatu | `"mascot"` | `[idle]`, dan dua sampai empat klip seperti `[clip.wave]`, `[clip.hop]` |
| sakelar, penanda muat, ikon, atau tombol halaman web | `"ui"` | jawabannya, di `[on]` dan `[clip.nama]` |

`bonekit guide cut` memuat `character.toml` utuh dari kedua jenis sebagai awal; untuk benda halaman web baca `bonekit guide ui`. Buka `bonekit guide data` dan `bonekit guide movement`, yang panjang, hanya untuk nama yang tidak ada di sana. Jangan memanggil `bonekit new`: tulis sendiri `character.toml`.

**Pertahankan gambarnya.** Setiap bentuk, lengkungan, dan warna tetap, dengan id-nya dan urutannya. Ubah `drawing.svg` hanya dengan suntingan kecil, jangan pernah menulis ulang seluruh file, dan hanya untuk ini:

- **Kelompokkan yang bergerak bersama** ke dalam `<g id="...">` dengan nama yang jelas seperti `body`, `head`, `leg_near`. Satu bagian di `[parts]` adalah satu kelompok seperti itu, atau satu bentuk dengan id. Setiap bentuk harus termasuk dalam sebuah bagian: yang tidak termasuk tidak terlihat saat bendanya bergerak.
- **Potong bentuk yang harus menjadi lebih dari satu bagian**, misalnya badan dengan kaki dalam satu path. Potong kakinya tinggi di dalam badan, dua atau tiga kali lebar kaki di atas tempat ia keluar, dan biarkan kedua potongan saling menutupi di sana, supaya tidak ada undakan di pinggul dalam pose apa pun. Tepi barunya ada di dalam potongan yang lain, dengan warna yang sama; tepi yang terlihat tetap memakai titik-titiknya sendiri.
- **Yang tersingkap oleh bagian yang bergerak** ditutup di bawahnya, dengan warna yang semestinya.
- **Beri kaki atau lengan yang jauh sedikit lebih gelap** bila keduanya sewarna, `tint = [0.88, 0.88, 0.92, 1]` di barisnya di `[parts]`, hanya bila keduanya tidak bisa dibedakan saat bersilangan.
- **Karakter game menghadap ke kanan di dalam file.** Bila gambarnya menghadap ke kiri, masukkan semuanya ke satu kelompok dengan `transform="matrix(-1 0 0 1 <lebar> 0)"`, dan lebarnya adalah lebar `viewBox`. Editor tetap menampilkannya menghadap ke kiri, jadi jangan katakan kepada orangnya bahwa ia menghadap atau berjalan ke arah lain. Maskot dan komponen tetap seperti digambar.

**Pilih apa yang menekuk.**

- Tekuk kaki hanya di tempat tepinya mulus, jangan pernah di lekuk di atas telapak atau cakar, dan biarkan telapaknya kaku. Kaki pendek tidak butuh lutut yang terlihat: `lift` sekitar sepersepuluh dari kaki yang terlihat, dan `roll` paling banyak 6, kalau tidak lututnya mendorong benjolan keluar dari garis luar di bawah pinggul. Tulis juga `run_roll = 12` di setiap baris `[legs]`: angka yang biasa dibuat untuk telapak yang bisa menekuk, dan saat berlari ujung telapak yang kaku masuk ke tanah.
- Benda kecil yang kaku, seperti jambul, topi, paruh, atau bingkisan, berputar pada satu tulang atau ikut dengan yang membawanya. Ia tidak pernah menekuk, dan bukan rantai. Hanya yang panjang dan lembut yang menjadi rantai: ekor, telinga panjang, syal.
- **Yang digambar di atas sebuah bentuk ikut bentuk itu.** Bila kepala dan badan satu potong, mata, mulut, dan perutnya dibawa tulang yang membawa potongan itu. Di tulang sendiri, semuanya bergeser melewati tepinya saat berlari atau memukul, walaupun jalannya terlihat benar.
- Tangan yang memegang sesuatu tetap memegangnya. Bila bendanya dipegang di depan badan, lengannya ikut bersamanya.
- Yang termasuk tanah tetap di sana: bayangan, atau cahaya yang dijatuhkan lampu. Saat lampunya bergerak, cahayanya sedikit berputar bersama lampunya dan tidak pernah turun ke bawah tanah.
- Garis-garis terbuka yang saling bersilangan tetap utuh. Kelompokkan menurut apa yang digambarkannya, lalu gerakkan kelompoknya.

**Gerakan yang diminta didahulukan**, dan paling banyak diperhatikan. Untuk lambaian, anggukan, sorakan, dan sejenisnya, mulailah dengan [`bonekit move`](#gerakan-siap-pakai), lalu ubah yang ditulisnya sampai cocok dengan gambar ini. Lalu `[idle]` yang tenang, saat ia bernapas dan berdiri seperti digambar: di awalnya tidak seorang pun boleh melihat perbedaan dengan gambarnya. Saat berjalan, telapak yang di tanah diam di atasnya, langkahnya sepanjang yang dimungkinkan kakinya, dan badannya naik turun sedikit, sekali setiap langkah.

**Lihat, dengan urutan ini**, memakai `bonekit look`:

1. `--joints`: setiap sendi ada di dalam yang digerakkannya, dan gambarnya masih gambar itu.
2. gerakan yang diminta, dengan `--moments 8`: telapak yang bergeser atau tenggelam, undakan atau celah di pinggul, jambul yang terlipat, tepi potongan yang terlihat, dua kaki yang melebur menjadi satu, cahaya di bawah tanah. Perbaiki yang Anda lihat dan lihat lagi.
3. `check`, sampai tidak ada kesalahan. Petunjuk tentang gaya gambar bukan alasan untuk mengubahnya.

Dua atau tiga putaran sudah cukup. Di akhir, katakan dalam satu atau dua kalimat sekarang ia apa dan apa yang dilakukannya, dan jangan menyebut apa pun yang belum Anda lihat.

## Isi folder

```
bonekit/
  characters/<nama>/      yang Anda tulis: drawing.svg + character.toml
  godot/                  proyek Godot: demo dan hasil build
    characters/           HASIL, satu file <nama>.bonekit per tokoh, disalin ke game
    addons/bonekit/       addon yang membaca file .bonekit, beserta runtime/ (skrip dan shader). Disalin ke game
    demo/                 scene contoh
  crates/                 kode program bonekit; crates/core/src/body/*.toml = gerak bawaan per jenis tubuh
  tools/to_toml.gd        pengubah character.cfg lama menjadi character.toml, hanya untuk folder lama
  tests/check.sh          pemeriksaan otomatis
```

### Program `bonekit`

```sh
bonekit new hero                                            # folder baru dari contoh terkecil
bonekit new pip --mascot                                    # sama, untuk maskot
bonekit new light --switch                                  # sakelar bergambar untuk halaman web, atau --loader
bonekit check hero                                          # hanya mencari kesalahan dan kelalaian
bonekit build hero -o mygame/characters                     # menulis mygame/characters/hero.bonekit
bonekit build hero villain -o mygame/characters             # beberapa sekaligus
bonekit watch hero -o mygame/characters                     # membangun ulang setiap kali gambar atau data disimpan
bonekit look hero -o hero.png                               # semua gerakan dalam satu gambar, tanpa Godot
bonekit text hero "Beli" --id label --at 120,56 --size 24   # tulisan di dalam gambar, lihat Tulisan di dalam gambar
bonekit move hero wave                            # gerakan siap pakai, lihat Gerakan siap pakai
bonekit guide                                               # cara membuat karakter yang bagus, untuk agent dan orang
bonekit mcp                                                 # menyambungkan agent, lihat Dengan agent AI
```

Isi `-o` adalah folder, atau nama file yang berakhiran `.bonekit`. Tanpa `-o`, hasilnya ditulis ke folder sumbernya. Nama karakter diambil dari nama folder sumber. Godot harus mengimpor file karakter sesudah berubah. Editor yang terbuka melakukannya sendiri dalam sekitar satu detik. Tanpa editor, jalankan `godot --headless --path mygame --import`, karena game yang dijalankan dari terminal memakai hasil impor terakhir.

### Kesalahan dan petunjuk

**Kesalahan** menghentikan build. Masing-masing ditampilkan dengan file, baris, dan apa yang benar, semuanya sekaligus:

```
error: hero/character.toml:44: [walk] hesd: no such bone, chain, leg, part or face value; there is "head"
```

**Petunjuk** (`hint`) tidak menghentikan apa pun. `bonekit check` menampilkannya bila sesuatu bisa dibangun tetapi tampak seperti kelalaian:

- ada yang masuk jauh ke dalam tanah di sebuah klip, atau tidak ada yang bergerak di klip buatan sendiri;
- sebuah bagian muncul dan hilang lewat opacity di satu klip, tetapi tidak ada yang menyembunyikannya di klip lain, misalnya salinan merah dari badannya. Akibatnya ia terlihat di semua klip. Tulis `"body_red.opacity" = 0` di `[rest]`;
- klip yang bukan serangan berisi `active`, `hit`, atau `combo`. Di sana ketiganya tidak berpengaruh. Tulis klipnya sebagai [serangan](#serangan), atau hapus ketiganya. `bonekit build` juga menampilkan petunjuk ini;
- sebuah bagian terlepas dari tubuh di sebuah klip, padahal di gambar keduanya bersentuhan, misalnya kepala yang lepas dari lehernya. Ada satu petunjuk untuk setiap sendi, tentang klip dan detik dengan celah terbesar. Lihat klip itu lalu kecilkan gerakannya, atau buat bagian-bagiannya lebih bertumpuk. Bila sebuah bagian memang harus terbang lepas, [tulis `loose = true`](#isi-charactertoml);
- bagian digambar melintang terhadap tulangnya, sendi terletak jauh dari yang diputarnya, atau rantai terletak di samping gambarnya;
- bagian-bagian besar hanya berupa satu bentuk polos;
- path di gambar sama dengan milik karakter contoh atau templat;
- [tulisan](#tulisan-di-dalam-gambar) mengatakan hal lain dari yang ditunjukkan hurufnya, karena seseorang hanya mengubah atributnya;
- [benda bergambar](#sakelar-penanda-muat-dan-ikon-bergambar) melewati `box`-nya selagi tidak ada yang main, jadi tidak pas dengan elemennya.

Petunjuk bisa keliru. Anda lebih tahu apa yang dimaksud.

Program lain membaca isi yang sama dengan `--json`, untuk `check` dan `build`. Yang dicetak satu objek, juga untuk beberapa folder. `line` bernilai `null` bila yang dimaksud seluruh file, dan `build` menambahkan `built`, yaitu file yang ditulisnya:

```json
{
  "ok": false,
  "problems": [{ "file": "hero/character.toml", "line": 44, "text": "[walk] hesd: no such bone, chain, leg, part or face value; there is \"head\"" }],
  "hints": []
}
```

Setiap petunjuk juga menyebut tentang apa isinya, supaya program tidak perlu membacanya dari teks:

```json
{ "file": "hero/character.toml", "line": 52, "text": "[clip.lift]: what hangs on head (head) comes off …", "code": "comes-off", "clip": "lift", "part": ["head"] }
```

`clip` bernilai `null` bila tidak ada klip yang dimaksud. `part` berupa daftar, karena ada petunjuk tentang beberapa bagian, dan kosong bila tidak ada bagian yang dimaksud. `code` di tabel ini tidak akan berganti nama; yang baru bisa bertambah:

| Kode | Yang ditunjuk |
|---|---|
| `sinks-into-ground` | Ada yang masuk jauh ke dalam tanah di sebuah klip |
| `nothing-moves` | Tidak ada yang bergerak di klip buatan sendiri |
| `seen-everywhere` | Sebuah bagian muncul dan hilang di satu klip, dan terlihat di semua klip lain |
| `comes-off` | Sebuah bagian terlepas dari tubuh di sebuah klip |
| `still-smiles` | Mulutnya tersenyum sepanjang klip yang namanya marah, sedih, atau sakit |
| `lid-too-short` | Kelopak matanya menyisakan bagian mata yang terbuka saat mata itu tertutup |
| `never-hits` | Klip yang bukan serangan menyebut kapan atau di mana ia mengenai sasaran |
| `across-bones` | Sebuah bagian digambar melintang terhadap tulangnya |
| `beside-bones` | Tulang sebuah bagian terletak di samping gambarnya |
| `joint-outside` | Sebuah sendi terletak jauh dari yang diputarnya |
| `flat` | Bagian-bagian besar hanya berupa satu bentuk polos. Tepat untuk karakter game; maskot boleh sengaja polos |
| `outline` | Benda bergambar untuk halaman web, `kind = "ui"`, punya garis tepi, yang [membuatnya tampak kuno](#sakelar-penanda-muat-dan-ikon-bergambar) |
| `gradient` | Benda bergambar untuk halaman web punya gradasi |
| `many-colours` | Benda bergambar untuk halaman web punya lebih dari delapan warna |
| `copied-drawing` | Path sama dengan milik karakter contoh atau templat |
| `past-box` | Benda bergambar melewati kotaknya selagi tidak ada yang main |
| `empty-state` | Tidak ada isi di sebuah [keadaan](#keadaan-yang-bertahan) |
| `unknown-state` | Nama sebuah keadaan mirip dengan yang diaktifkan tombol, tetapi bukan itu |
| `covered-state` | `[state.press]` hanya menggerakkan yang juga digerakkan `[state.hover]` sesudahnya, jadi mouse tidak pernah menampilkannya |
| `same-ends` | Sebuah [nilai](#mengikuti-sebuah-angka) menggerakkan klip yang berakhir seperti awalnya, misalnya yang berulang, jadi 0 dan 1 adalah gambar yang sama |
| `covered-value` | Sebuah keadaan atau nilai sesudahnya menggerakkan semua yang digerakkan sebuah nilai, jadi angkanya tidak terlihat selama itu |
| `unknown-value` | Nama sebuah nilai mirip dengan `scroll`, tetapi bukan itu |

Kesalahan tidak punya kode.

`drawn` menyebut berapa banyak yang digambar di setiap karakter yang bisa dibangun: `folder`, `shapes` (bentuk) dan `colours` (warna) dari seluruh gambar, dan hal yang sama untuk setiap part di `[parts]` di dalam `parts`, menurut `name`. Bentuk adalah elemen yang menggambar, memotong, atau mengulang sesuatu, misalnya `<path>`, `<circle>`, dan `<use>`. Warna adalah nilai `fill`, `stroke`, dan `stop-color` yang berbeda. Sebuah part dihitung bersama semua yang dirujuknya, misalnya gradasi, jadi yang dipakai dua part terhitung di keduanya.

Kode keluarnya 0 bila semuanya baik, juga bila ada petunjuk, 1 untuk kesalahan di karakter, dan 2 bila perintahnya sendiri salah.

### Melihat perubahan langsung

1. Jalankan `bonekit watch hero -o mygame/characters` di satu terminal. Kesalahan dilaporkan tanpa menghentikannya, dan hasil terakhir yang benar tetap dipakai. Ctrl+C menghentikannya.
2. Di terminal lain, buka pratinjau: `godot --path mygame res://addons/bonekit/preview.tscn`. Panah, Shift, spasi, dan X menggerakkan tokoh, G menangkis, T pusing, C kena, V jatuh dan bangun, B klip sendiri, M menyalakan [gerak minimal](#gerak-minimal), Tab tokoh berikutnya. Tokohnya dibaca ulang sekitar satu detik sesudah filenya berubah.

Pratinjau ini bagian dari addon, jadi bisa dipakai di proyek game mana pun. Untuk satu file saja, di dalam proyek atau tidak: tambahkan `-- /lokasi/hero.bonekit`. Editor Godot yang sedang terbuka juga mengimpor sendiri file yang berubah, tanpa perlu diklik dulu. File yang baru pertama kali dibuat baru dilihat editor saat jendelanya dibuka.

### Melihat hasilnya

`bonekit look` melukis karakter seperti di dalam game: rambut berayun, kaki berpijak, tebasan muncul. Ia tidak memerlukan Godot, jendela, atau kartu grafis, dan selesai dalam paling lama setengah detik. Gambarnya dijaga sama dengan gambar Godot oleh pemeriksaan otomatis.

```sh
bonekit look hero -o hero.png                                              # seperti digambar, dan setiap klip sekali
bonekit look hero --clip attack --moments 12 -o attack.png                 # satu klip dari awal sampai akhir
bonekit look hero --clip walk,run,attack -o clips.png                      # beberapa klip, masing-masing satu baris
bonekit look hero --clip walk --moments 1 --size 900 --joints -o walk.png  # besar, dengan nama setiap sendi
```

![Kirana, setiap klip sekali, dan serangannya saat demi saat](../media/agent-look.png)

| | |
|---|---|
| `--clip` | Klip yang ditampilkan, saat demi saat, atau sampai empat klip yang dipisahkan koma. Setiap klip lalu mendapat barisnya sendiri. `state.on` adalah sebuah [keadaan](#keadaan-yang-bertahan), dan `follow` menampilkan yang [mengikuti pointer](#mengikuti-pointer), sampai delapan arah. Tanpa ini, setiap klip menampilkan saat yang paling jelas, misalnya ketika pukulan mengenai, dan setiap keadaan tampilannya saat bertahan. `value.volume` menampilkan sebuah [nilai](#mengikuti-sebuah-angka) di angka 0 sampai 1, berdampingan |
| `--moments` | Banyaknya saat dari klip itu, 8 bila tidak ditulis dan paling banyak 50. Dengan 1, yang tampil adalah saat yang paling jelas. Untuk beberapa klip masing-masing 5, atau kurang. Untuk `walk` dan `run`, yang tampil adalah satu putaran langkah |
| `--size` | Piksel setiap saat, 320 bila tidak ditulis, dari 100 sampai 1000 |
| `--joints` | Titik bernama di setiap sendi, dan penggaris dalam satuan `drawing.svg` |
| `--left` | Karakter menghadap kiri |

Nama klip dan detiknya tertulis di atas setiap saat, dan semua saat dari satu klip memakai skala yang sama. Di bawah saat-saat dari satu klip ada satu baris berisi wajahnya dalam ukuran besar, bila karakter itu punya wajah yang tampak kecil di sana. Garis tipis adalah tanah. Lembar berisi beberapa klip paling besar 1.600 piksel di setiap sisi, karena kebanyakan agent melihat gambar yang lebih besar dalam keadaan diperkecil. Yang tidak muat ditolak, dan pesannya menyebut yang muat.

Isi gambarnya juga disebut dengan kata-kata: apakah karakter berdiri di tanah atau menembusnya, kaki mana yang terangkat dan seberapa tinggi, bagian mana yang tersembunyi, seberapa banyak yang terlihat dari yang memudar, dan efek mana yang tampil. Dengan `--joints` ditambah letak setiap sendi dalam satuan `drawing.svg`, yang membantu menempatkan tebasan atau area pukulan. Tanpa `-o`, yang keluar hanya kata-katanya. Di akhirnya ada [petunjuk](#kesalahan-dan-petunjuk) dari `bonekit check`. Bersama gambar sebuah klip, yang terakhir adalah beberapa pertanyaan, untuk dijawab agent dari yang ia lihat sebelum melanjutkan. `bonekit look --help` menyebut semuanya.

### Melihat film

Beri `bonekit look` sebuah film `.mp4` atau `.mov` sebagai ganti folder, dan ia melukis beberapa saat dari film itu beserta detiknya. Agent bisa melihat lembar itu, dan melihat klip Anda dalam bentuk yang sama. Cara membuat gerakan darinya: [Gerakan dari film](#gerakan-dari-film).

```sh
bonekit look jump.mp4 --moments 16 -o film.png                          # seluruh film
bonekit look jump.mp4 --from 0.3 --to 0.7 --moments 12 -o middle.png    # bagian yang penting, lebih rapat
```

| | |
|---|---|
| `--from`, `--to` | Detik di film. Tanpa keduanya yang tampil seluruh film, yang panjangnya boleh 10 detik. Dari film yang lebih panjang, sebut bagian paling lama 10 detik |
| `--moments` | Banyaknya saat, 8 bila tidak ditulis dan paling banyak 50 |
| `--size` | Piksel sisi terpanjang setiap saat, 320 bila tidak ditulis, dari 100 sampai 1000 |

- Yang terbaca H.264 dan H.265, buatan hampir semua HP dan kamera, sampai 4K. Posisi HP saat merekam dan potongan yang dibuat di HP ikut diperhitungkan.
- WebM, GIF, AV1, VP9, dan ProRes tidak terbaca, begitu juga film yang disimpan perekam dalam banyak potongan kecil. Pesannya mengatakan itu; ekspor sekali lagi sebagai MP4 biasa. Warna film HDR tampak pucat, dan itu pun disebut bila filmnya mencatatnya.
- Filmnya tetap di komputer Anda. `bonekit` membacanya sendiri tanpa menjalankan program lain. Yang dilihat agent adalah lembarnya, dan lembar itu dikirim ke pembuat agent.
- Yang paling cocok adalah film dari samping, dengan satu tokoh, seluruh badan terlihat, kamera diam, dan satu gerakan.

### Tulisan di dalam gambar

`bonekit text` menaruh kata ke dalam `drawing.svg`, dan mengubah kata yang pernah ditulisnya:

```sh
bonekit text button "Beli sekarang" --id label --at 120,56 --align center --size 24 --font Fredoka --weight 600 --fill "#FFFFFF"
bonekit text button "Habis" --id label                 # kata lain di tempat yang sama
bonekit text button --id label --size 20               # kata yang sama, lebih kecil
```

Setiap huruf menjadi satu bentuk sendiri, jadi halaman, game, dan setiap program gambar menampilkan kata itu seperti yang Anda lihat, tanpa fontnya. Grup di sekelilingnya mengingat dalam atribut `data-` apa isinya dan bagaimana bentuknya. Selain itu ia grup biasa: taruh di dalam bagian, putar, warnai, gerakkan. Saat ditulis ulang, semua itu tetap, juga apa yang dimiliki satu huruf sendiri, misalnya warna lain, selama huruf itu masih ada.

| | |
|---|---|
| `--id` | Namanya. Dengan nama tulisan yang sudah ada, tulisan itu diubah, dan yang tidak Anda sebut tetap seperti semula |
| `--at` | `x,y` dalam satuan gambar: garis tempat huruf baris pertama berdiri, dan titik menurut `--align`. Wajib untuk tulisan baru |
| `--size` | Ukuran font, dalam satuan gambar. Tinggi huruf besar sekitar 0,7 darinya. Wajib untuk tulisan baru |
| `--align` | `left`, `center`, atau `right`: bagian mana dari tiap baris yang berada di x |
| `--font` | `Inter`, `Fredoka`, `Nunito`, `Space Grotesk`, `Fraunces`, `Caveat`, `Bangers`, atau `JetBrains Mono`. Semuanya ada di dalam program |
| `--weight` | 400 biasa, 700 tebal. Yang terdekat yang dimiliki font itu dipakai |
| `--spacing` | Jarak tambahan antarhuruf, atau lebih rapat |
| `--fill` | Warnanya |
| `--into` | Grup tempat tulisan baru ditaruh. Di karakter atau komponen, ini harus sebuah bagian, kalau tidak tulisannya tidak ikut dibangun |
| `--anew` | Menulis juga bila sesuatu yang diubah dengan tangan akan hilang |

- `\n` di dalam kata memulai baris baru. Baris tidak terpotong sendiri.
- Jawabannya menyebut letak tulisan itu, misalnya `x 75.2 to 164.6, y 38.5 to 56.3`, jadi terlihat apakah muat.
- Bila seseorang sudah menggeser titik sebuah huruf, atau huruf dengan tampilan sendiri akan hilang, tidak ada yang ditulis, dan itu dikatakan. `--anew` tetap menulis.
- Font-font itu punya huruf hampir semua bahasa yang memakai huruf Latin, dan sebagian punya huruf Kiril dan Yunani. Huruf Arab, Tionghoa, Jepang, dan emoji tidak ada; tidak ada yang ditulis, dan huruf yang kurang disebutkan.
- Kata yang digambar sebagai path, dengan tangan atau oleh agent, adalah bentuk dan tetap bentuk.
- Font-font itu memakai [SIL Open Font License](https://openfontlicense.org). Yang Anda gambar dengannya milik Anda, dan lisensi itu tidak menjangkaunya.

### Dengan agent AI

Minta agent menjalankan `bonekit guide` lebih dulu dan mengikutinya. Ia mendapat cara kerja, sembilan resep, satu untuk tiap jenis permintaan, dan dua belas topik untuk dicari: `drawing`, `data`, `movement`, `game`, `mascot`, `button`, `take`, `ui`, `follow`, `picture`, dan `alive`, yaitu bagian dari panduan ini dalam bahasa Inggris, serta `example`, kedua file milik Jalak. `bonekit look examples -o examples.png` menulis gambar lima karakter jadi, dan benda jadi untuk halaman web di bawahnya, supaya ia melihat hasil yang diharapkan.

`bonekit new` menaruh `AGENTS.md` di folder baru. Kebanyakan agent membaca file bernama itu dengan sendirinya, dan beberapa barisnya mengarahkan mereka ke panduan. Di folder maskot tertulis juga bahwa ia maskot. Build tidak membacanya; hapus saja bila tidak perlu.

**Menyambungkannya.** Agent yang mengenal Model Context Protocol bisa diberi delapan alat sebagai gantinya: `guide`, `new`, `check`, `look`, `move`, `recolor`, `text`, dan `build`. Isinya sama dengan perintah bernama itu, dan `look` langsung menyerahkan gambarnya. [README](../../README.id.md#dengan-agent-ai) memuat apa yang ditulis untuk Claude Code dan opencode, dan `bonekit mcp --help` memuat bentuk yang dipakai banyak program lain.

- Alat itu bekerja di satu folder saja: folder tempat server dijalankan, atau yang Anda sebut, `bonekit mcp /lokasi/proyek`. Path dan tautan yang mengarah ke luar ditolak. Seluruh folder home juga ditolak.
- Bila folder itu sendiri adalah folder sebuah karakter, seperti di obrolan editor, hanya ada karakter itu: `new` ditolak, begitu juga alat lainnya untuk karakter lain.
- Alat itu tidak memakai jaringan dan tidak menjalankan program lain. Yang dibaca `drawing.svg`, `character.toml`, dan film yang ada di folder itu, dan yang ditulis hanya folder karakter baru, file `.bonekit`, dengan `text` tulisan di dalam `drawing.svg`, dengan `move` sebuah klip di `character.toml`, dan dengan `recolor` warna untuk satu klip di keduanya.
- Kedua file itu ditulis agent dengan alatnya sendiri. Agent yang tidak bisa menulis file membutuhkan program lain di sekelilingnya.

Sementara itu Anda bisa mengerjakan karakter yang sama. [Editor](#editor) menampilkan setiap perubahan dari agent dalam sekejap, menandainya, dan menyalin yang Anda tunjuk sebagai satu baris untuk agent, lihat [Bekerja dengan agent lain](#bekerja-dengan-agent-lain).

## Editor

Program tersendiri yang memutar karakter tanpa Godot, dan tempat Anda menata sendi, pose, dan waktunya dengan menyeret.

![Editor dengan Kirana](../media/editor.webp)

Ia ada di [halaman rilis](https://github.com/mangerik/bonekit/releases): `.dmg` untuk Mac, satu untuk Apple silicon dan satu untuk Intel, tempat Anda menyeret editornya ke Applications, pemasang untuk Windows, dan `.deb` serta `.tar.gz` untuk Linux, lihat [Editor di Linux](#editor-di-linux). File untuk Mac dengan Intel dan untuk Windows masih alpha: berjalan di mesin uji. Satu orang sudah membuka editornya di komputer sungguhan dengan Windows 10; di Mac sungguhan dengan Intel belum ada yang mencobanya. Untuk membangunnya sendiri dibutuhkan Rust 1.95 atau lebih baru: `cargo install --path editor`, dan `cargo install --path crates/cli` untuk alat yang didapat agent di dalamnya. Lalu buka folder karakter:

```sh
bonekit-editor hero
```

Saat pertama dibuka tanpa nama, atau dengan folder yang berisi beberapa karakter, ia mulai dengan layar awal: kanvas kosong, dan gambar-gambar karakternya. Tekan satu untuk membukanya. Sesudah itu ia membuka lagi yang terakhir terbuka. Yang paling pertama tampil sebelum semua itu adalah [sambutan](#sambutan).

![Karakter di sebuah folder](../media/editor-start.webp)

**Blank canvas**, yang pertama di layar itu, langsung membuka gambar kosong tanpa bertanya. Tombol N melakukan hal yang sama. [Menggambar di editor](#menggambar-di-editor) menjelaskan apa yang bisa dilakukan di sana. *Open a drawing* di bawahnya menerima SVG, atau PNG berwarna rata yang lalu dijiplak menjadi bidang-bidang. Yang Anda kerjakan adalah salinannya, dan file yang Anda pilih tetap seperti semula.

**Kolom di sebelahnya** membuat yang baru dari kata-kata bila ada agent di komputer Anda: katakan apa atau siapa dia, pilih untuk game, sebagai [maskot](#maskot), atau [komponen UI](#sakelar-penanda-muat-dan-ikon-bergambar), seperti sakelar atau penanda muat, beri nama, tekan *Make it*, lalu lihat. Tanpa agent, di situ ada tombol ke [pengaturan](#pengaturan), tempat Anda menghubungkannya. [Berbicara dengan agent Anda](#berbicara-dengan-agent-anda) menjelaskan apa itu agent.

**Galeri** di bawahnya berisi karya yang bisa diambil dan dijadikan milik sendiri, dari kami dan dari orang lain. [Cara kerjanya, dan cara membagikan milik Anda](#galeri).

**Selama dibuat** panggungnya kosong, hanya ada satu garis biru, dan daftar serta garis waktunya juga kosong. Setiap bagian dan setiap gerakan muncul di sana begitu agent Anda menulisnya, dan setelah agent selesai Anda melihat semuanya. Kalau agent berhenti atau tidak bisa melanjutkan sebelum ada yang digambar, panggung mengatakannya dan menawarkan *Try again*, yang mengirim kata-kata yang sama sekali lagi. Jendelanya boleh ditutup di tengah jalan: yang sudah digambar ada lagi saat dibuka, dengan *Try again*, yang mengirim kata-kata dan gambar Anda sekali lagi, dan *Keep it as it is*. Yang Anda simpan tetap seperti itu, juga bila belum bisa bergerak: tekan jumlah kesalahan di atas untuk membaca apa yang kurang, atau minta agent Anda melanjutkannya di chat.

Yang terakhir dibuka ada di depan. Karakter berjalan selama penunjuk ada di atasnya. Di kiri ada folder yang pernah Anda pakai, dan di bawahnya agent Anda serta pengaturan. Karakter baru dan perubahannya muncul sendiri, juga yang sedang dibuat agent. Gambar rumah di kiri deretan tab membawa Anda kembali. Folder karakter, boleh beberapa, sebuah gambar, atau file `.bonekit` juga bisa dijatuhkan ke jendelanya.

**Saat pertama dibuka.** Sistem bisa bertanya satu kali:

- macOS berkata bahwa aplikasinya berasal dari internet. Tekan *Open*.
- Windows bisa menampilkan "Windows protected your PC", karena pemasangnya belum ditandatangani. Tekan *More info*, lalu *Run anyway*.
- Linux tidak bertanya.

| Yang terlihat | Artinya |
|---|---|
| Deretan tab | Layar awal dan setiap karakter yang terbuka. [Selengkapnya](#beberapa-karakter-sekaligus) |
| Di atas | Karakter dan foldernya, dengan daftar untuk membuka yang lain. Modenya: *Draw*, *Watch*, *Joints*, dan *Pose*. Kata `bonekit check` dan apakah sudah disimpan: berapa kesalahannya, atau petunjuk, yang bisa ditekan untuk dibaca. Lalu yang terjadi pada filenya: menyimpan, baris untuk agent, game |
| Di kiri | Saat menggambar, [lapisan-lapisannya](#menggambar-di-editor). Selain itu semua klip, dengan gambar kecil karakter Anda di dalamnya. Gambarnya mengikuti setiap perubahan. Tekan sebuah klip untuk memutarnya; panjangnya tampil di samping penunjuk. Kelompoknya terlipat bila judulnya ditekan. Di bawahnya ada tulang-tulangnya, masing-masing di bawah tulang tempat ia bergantung. Titik biru menandai yang diubah program lain |
| Di tengah | Karakter seperti digambar Godot, lengkap dengan rambut yang berayun, langkah, kedip, dan tebasan. Tulang yang hanya membawa efek, misalnya api, berupa titik kecil tanpa garis. Bilah di kirinya memuat alat untuk yang sedang Anda kerjakan: menghadap kiri dan klip sekali jalan sambil berjalan saat menonton, anggota badan, wajah, dan kunci saat mengatur pose. Letak penunjuk di `drawing.svg` ditulis di kanan bawah, dan tombol yang membantu di kiri bawah |
| Bilah di kanan atasnya | Saklar untuk tulang, area yang dikenai serangan, dan kisi dalam satuan `drawing.svg`. Tanda mata, *Shown on the stage*, memuat sisanya: kotak yang menyentuh dinding, tanah, pose dari kunci sebelumnya, penggaris, langit dengan rumput sebagai ganti lembar polos, [penunjuk milik agent Anda](#berbicara-dengan-agent-anda), dan gambar-gambar kecil klip di kiri. Area yang sedang mengenai sasaran terisi warna |
| Di bawah semuanya | Garis waktu klip itu, dengan nama-namanya di bawah kolom kiri. Setiap baris adalah satu saluran dengan nilainya, dalam kelompok yang bisa dilipat: badan, setiap lengan, kaki, rambut dan kain, wajah, dan yang ditampilkan. Gambar-gambar sebuah efek ada di bawahnya. Belah ketupat berisi adalah kunci dari `character.toml` Anda, yang kosong bawaan jenis tubuh. Gelombang hanya punya garis, tanpa kunci. Merah adalah waktu saat serangan mengenai sasaran. Saat menggambar ia tidak tampil |
| Di kanan | Satu kolom dengan dua halaman. *Design* memuat angka dan warna dari yang sedang Anda pegang, *Chat* percakapan dengan [agent Anda](#berbicara-dengan-agent-anda). Kolom untuk menulis pesan tetap ada di bawah keduanya. Tombol terakhir di bilah atas menyembunyikan kolom ini dan memunculkannya lagi |

| Mouse dan tombol | |
|---|---|
| `1`, `2`, `3`, `4` | Draw, Watch, Joints, Pose. Pada gambar untuk halaman web, *Try* adalah 2, dan yang sesudahnya bergeser satu |
| Spasi | Memutar dan menjeda |
| Panah kiri dan kanan | Mundur atau maju satu frame |
| Panah atas dan bawah | Klip sebelum atau sesudahnya |
| Menyeret di deretan detik | Pindah ke saat itu |
| Roda mouse, `+` dan `-` | Memperbesar dan memperkecil. Menyeret di samping karakter menggeser pandangan, `0` atau klik dua kali menampilkan seluruh karakter lagi |
| B, L, M, S | Tulang, dan saat menonton menghadap kiri, klip sekali jalan sambil berjalan, gerak lambat |
| Menyeret garis di atas garis waktu | Memberi ruang lebih untuk gerakan atau untuk karakter |

Editor terus mengamati filenya. Simpan gambar atau `character.toml` di program lain, dan panggungnya berubah sesaat kemudian; tidak ada yang perlu dibuka ulang. Jumlah kesalahannya ada di atas, dengan titik merah, dan masing-masing ditampilkan beserta barisnya di panggung. Hasil terakhir yang benar tetap terlihat.

### Menambah gerakan

*Add a movement* ada di atas daftar klip di kiri, dan di atas daftar lapisan selama yang terbuka hanya gambar. Tombol ini membuka dinding tempat karakter Anda sendiri memainkan setiap [gerakan siap pakai](#gerakan-siap-pakai) yang bisa ia lakukan. Tidak perlu agent maupun baris perintah.

- **Tekan satu**, dan karakter Anda memilikinya: dindingnya hilang, dan gerakannya bermain di panggung. Itu satu langkah, jadi Ctrl+Z menghapusnya lagi.
- **Lengan yang mana, sebesar apa, dan secepat apa** ada di *Design* di kanan. Pilihan ini ada selama belum ada kunci gerakan itu yang diubah. Putar satu anggota badan di *Pose*, maka pilihannya hilang dan perubahan Anda tetap.
- **Karakter game** melihat dulu apa yang sudah dimilikinya: berjalan, berlari, melompat, memukul, terluka, jatuh, dan bangun. Tekan salah satunya untuk melihatnya.
- **Yang hanya gambar**, buatan sendiri atau dari program lain, bergerak sejak tekanan pertama. Ia mendapat `character.toml` di mana semuanya ikut dengan badannya. Di `drawing.svg`, bentuk tanpa nama dimasukkan ke grup atau diberi nama; rupanya tetap sama.
- **Show me the arm** muncul kalau tidak ada lengan yang dikenal. Tekan lengannya di gambar, dan lengan kedua kalau ada. Kalau tangan atau lengan bajunya bentuk tersendiri, tekan juga. Titiknya adalah tempat lengan berputar: tempat itu dicarikan, dan Anda menariknya kalau letaknya salah. Lalu *Done*, dan gerakan yang butuh lengan ikut bisa. Lengan harus berupa bentuk sendiri: yang digambar menyatu dengan badan tidak bisa berputar.
- **Show me the face** muncul kalau letak wajahnya belum diketahui. Tekan satu mata, lalu mata yang lain: yang digambar di dalam mata, dan alis di atasnya, ikut terbawa. Lalu tekan mulutnya, atau tempat mulut seharusnya kalau belum digambar; *It has no mouth* mencarikan tempat itu. Karakternya tetap terlihat seperti semula, dan kalau itu tidak bisa, tidak ada yang diubah dan editor mengatakannya. Sesudah *Done* karakter bisa marah, tertawa, bersin, dan pusing, masing-masing dengan mulut yang dibutuhkannya. Mata dan mulut harus berupa bentuk sendiri. *It has no face* untuk lonceng atau cangkir: ia mendapat pusing, yang bisa dikatakan bintangnya saja.

Yang tidak cocok disebut di bawahnya beserta alasannya. Di komputer tanpa kartu grafis, atau dengan [gerakan yang dikurangi](#pengaturan), hanya kartu yang Anda tunjuk yang bermain. Tab berpindah dari kartu ke kartu, dan Enter mengambil satu.

### Menggambar di editor

Tekan *Blank canvas* di layar awal, atau **Draw**, tombol 1, saat sebuah karakter, maskot, atau komponen terbuka. Yang Anda gambar adalah `drawing.svg`, SVG biasa yang juga bisa dibuka program gambar lain.

![Sebuah bentuk yang sedang dipegang di kanvas, titik-titiknya, dan angkanya di kanan](../media/editor-draw.webp)

| Ambil | lalu |
|---|---|
| *Rectangle* (R), *Ellipse* (O), *Line* (L), atau *Polygon* (G), di kiri kanvas | Tarik, dan bentuknya jadi. Shift membuat sisinya sama, atau garisnya lurus |
| *Pen* (P) | Klik membuat sudut, tarikan membuat titik dengan lengkungan. Klik pada titik pertama menutup bentuknya, Enter atau Escape mengakhiri garisnya tetap terbuka. Urungkan mengambil kembali satu titik setiap kali |
| *Pencil* (N) | Menggambarlah seperti di kertas. Goresannya menjadi garis yang tenang dengan sedikit titik, dan masih bisa Anda ubah |
| *Points* (A), atau klik dua kali pada sebuah bentuk | Titik-titiknya tampak. Tarik satu, atau beberapa sekaligus dengan Shift atau bingkai. Tekan garisnya untuk menambah titik, Delete menghapusnya. Dua titik kecil di sampingnya membengkokkan lengkungan, dengan Alt masing-masing sendiri. Klik dua kali mengubah titik yang halus menjadi sudut, atau sebaliknya |
| *Text* (T) | Satu tekanan meletakkan tulisan di sana, dan Anda mengetiknya di kanvas. Enter memulai baris baru, Escape atau tekanan di sampingnya mengakhirinya. Tekan tulisan yang sudah ada, atau klik dua kali dengan *Select*, untuk menulisnya lagi. Isinya paling banyak 2000 huruf; bila teks yang ditempel lebih panjang, editor memberi tahu bahwa sisanya tidak ikut |
| *Select* (V), dan sebuah bentuk | Bentuk itu berpindah. Titik-titik di sekelilingnya mengubah ukurannya, dan Shift menjaga perbandingannya. Titik bulat di atasnya memutarnya. Garis punya satu titik di setiap ujungnya |
| Shift dan klik, atau bingkai yang ditarik mengelilingi beberapa bentuk | Semuanya berpindah bersama. Ctrl+G, di Mac Cmd+G, menjadikannya satu kelompok, dan dengan Shift kelompok itu dibuka lagi |
| Klik dua kali pada sebuah kelompok | Anda masuk ke kelompok itu, dan mengambil satu bentuk di dalamnya. Escape membawa Anda keluar lagi |
| Tombol panah | Satu satuan, dengan Shift sepuluh |

Di kanan, *Design* memuat hal yang sama sebagai angka: letak, ukuran, putaran, seberapa bulat sudut sebuah persegi, dan opacity sebuah bentuk atau kelompok. Di bawahnya ada isi dan garis tepi, dengan warna yang sudah ada di gambar sebagai titik-titik, bidang untuk memilih yang lain, dan baris untuk kodenya, misalnya `#0B9D6C`. Warna yang tertulis sekali di `<style>` di bagian atas file tetap punya namanya: ubah warna itu, dan semua yang memakainya ikut berubah, atau tekan *Change it only here*.

- **Sudut bulat** juga bisa ditarik: saat sebuah persegi dipilih dan penunjuk ada di atasnya, muncul pegangan bulat kecil di sebelah dalam setiap sudut. Keempatnya berubah bersama, atau hanya sudut yang Anda tarik sambil menahan Alt. Kalau Alt menggeser seluruh jendela, seperti di beberapa desktop Linux, pakai tombol di samping angkanya: tombol itu memberi setiap sudut angkanya sendiri, mulai dari kiri atas searah jarum jam. Persegi yang sudutnya berbeda-beda ditulis sebagai path dan tetap bisa diubah dengan cara yang sama, juga yang ditulis sebagai path oleh Figma, Illustrator, atau Inkscape.
- **Kelompok yang diberi opacity** memudar sebagai satu benda: yang tertutup bentuk di atasnya tetap tertutup. Hanya di sebuah karakter bagian-bagiannya saling tembus, karena masing-masing bergerak sendiri; panelnya mengatakannya.
- **Gradient** sebagai ganti satu warna: tekan *Straight* atau *Round* di samping *Fill* atau *Stroke*. Kedua ujungnya ditarik di panggung, dengan Shift dalam langkah 45 derajat. Tekan bilahnya untuk menambah warna, yang lalu bisa digeser atau dihapus dengan Delete. Gradient dari Figma, Illustrator, dan Inkscape diubah dengan cara yang sama. Bila dua bentuk memakai gradient yang sama, hanya yang sedang Anda pegang yang berubah.
- **Garis** punya ujung datar, bulat, atau persegi, dan sudut lancip, bulat, atau terpotong, di bawah lebarnya. *Dashes* memotongnya menjadi garis putus-putus: angka pertama panjang potongannya, angka kedua panjang jaraknya. Dengan ujung bulat dan panjang 0 hasilnya titik-titik.
- **Beberapa bentuk sekaligus** berbagi angka dan warna, dan bila nilainya berbeda tertulis *Mixed*: yang Anda ketik lalu berlaku untuk semuanya. *Arrange* meratakannya ke satu sisi atau ke tengah, dan mulai tiga bentuk ia juga menyamakan jaraknya.
- **Satu bentuk dari beberapa.** *Join* menjadikan semuanya satu, *Subtract* memotongkan bentuk yang lain dari bentuk yang paling belakang, dan *Intersect* menyisakan hanya bagian yang ditutupi semuanya. Lengkung tetap lengkung, jadi bentuk baru punya sedikit titik dan bisa diubah di titik-titik itu. Setelah *Join* dan *Intersect* ia memakai nama dan warna bentuk yang paling depan, setelah *Subtract* memakai yang paling belakang. Bagian yang digerakkan karakter sendiri-sendiri tidak digabung, dan editor mengatakannya. Kalau bentuknya begitu banyak sampai akan terlalu lama, editor mengatakannya dan tidak mengubah apa pun: ambil lebih sedikit sekaligus.

**Tulisan** adalah satu benda di daftar lapisan, dan namanya adalah isinya. *Design* memuat isinya, fontnya, masing-masing nama dalam hurufnya sendiri, ukuran, tebal, dan jarak hurufnya, serta ke sisi mana ia rata. Delapan font ada di dalam editor: Inter, Fredoka, Nunito, Space Grotesk, Fraunces, Caveat, Bangers, dan JetBrains Mono. Setiap huruf adalah bentuk di dalam file, jadi halaman web, game, dan program gambar lain menampilkan tulisannya tanpa font itu, lihat [Tulisan di dalam gambar](#tulisan-di-dalam-gambar).

- **Tulisan selalu bisa ditulis lagi**, juga setelah dipindahkan, diputar, dimasukkan ke bagian yang bergerak, atau diberi warna, gradient, garis tepi, atau garis putus-putus. Semua itu tetap ada, begitu juga sendi dan gerakannya.
- **Satu huruf dengan tampilan sendiri**, misalnya warna lain, tetap memilikinya saat Anda mengetik di sekitarnya. Bila huruf itu hilang, editor bertanya sebelum tampilannya ikut hilang. Editor juga bertanya bila titik sebuah huruf pernah dipindahkan, karena menulis lagi berarti menggambar semua huruf dari awal.
- **Join, Subtract, dan Intersect** menjadikan tulisan satu bentuk, dan *Make plain shapes* menjadikannya kelompok bentuk biasa. Sesudah itu tulisannya tidak bisa diketik lagi, jadi ketiga yang pertama bertanya dulu. Undo mengembalikan tulisannya.
- **Font yang tidak ada**, karena orang lain menulis dengan font itu, tidak mengubah apa pun: tulisannya tampak seperti sebelumnya. Untuk menulisnya lagi, pilih font lain.
- **Huruf yang tidak dimiliki sebuah font** dilewati, dan editor menyebutkan yang mana. Tidak satu pun dari kedelapan font itu punya huruf Arab, Cina, Jepang, atau emoji.
- **Tulisan yang digambar sebagai bentuk**, oleh agent lama atau program lain, tetap bentuk.

**Lapisan-lapisannya** ada di kiri, masing-masing dengan gambar kecil. Yang paling atas ada di depan. Tarik sebuah lapisan ke tempat lain atau ke dalam kelompok, tekan mata untuk menyembunyikannya, atau gembok supaya klik di kanvas tidak mengambilnya. Klik dua kali untuk mengganti namanya. Menyalin, menempel, menggandakan, menghapus, serta memindahkan ke depan dan ke belakang memakai tombol yang biasa; semuanya ada di *Settings > Shortcuts*. Semua bisa diurungkan.

**Minta satu bagian kepada agent Anda.** Pilih satu bagian atau beberapa, tekan tombol bergambar percikan di sebelahnya, atau Ctrl+K, di Mac Cmd+K, lalu tulis apa yang harus berubah, misalnya *buat ekornya lebih lebat*. Bidang pesan di kanan melakukan hal yang sama. Garis biru mengelilingi bagian yang sedang dikerjakan agent, dan Anda terus menggambar di tempat lain; hanya bagian itu yang tidak bisa diubah sampai agent selesai. Jawabannya muncul di tempat yang sama, sebelum dan sesudah berdampingan:

- **Keep** menutupnya. **Take back** hanya mengeluarkan jawaban itu, juga nanti, dan yang Anda gambar sesudahnya tetap ada. **Ask again** membuka bidangnya lagi dengan kata-kata Anda, dan jawaban pertama hilang saat Anda mengirimnya. Tahan *Before* untuk melihatnya di kanvas.
- **Anda melihatnya digambar.** Setiap kali agent menulis sesuatu, penunjuknya menyusuri garis bentuk yang baru atau berubah, lalu warnanya datang, paling lama tiga detik. Satu tekan di kanvas langsung menampilkan semuanya, dan tidak ada yang masuk ke gambar Anda sebelum agent selesai. *Agent at work* di bawah tanda mata mematikannya, lihat [Melihatnya bekerja](#berbicara-dengan-agent-anda).
- **Tangan Anda didahulukan.** Yang Anda ubah sementara itu tetap ada, juga bila agent menulis ulang seluruh file. Bila ia mengubah sesuatu yang tidak Anda minta, jawabannya mengatakannya. Jawaban yang merusak gambar tidak dipakai.
- **Tanpa memilih apa pun** Anda meminta sesuatu yang baru, misalnya *gambar sebuah topi*, atau perubahan untuk seluruh gambar.
- **Undo** mengembalikan seluruh jawaban dalam satu langkah.

![Ekor baru dari agent di samping yang lama, sementara sebuah telinga sedang dipegang](../media/editor-ask.webp)

**Buat ia bergerak.** Tekan *Make it move* di bawah gambar yang belum bergerak, lalu katakan bagaimana, misalnya *buat dia berjalan*. Kata-kata yang sama di bidang pesan juga bisa, dalam bahasa apa pun, dan Anda tidak perlu menyebutkan gambar itu apa. Agent Anda memegang seluruh gambar selama sekitar dua menit dan menyebutkan apa yang sedang dikerjakannya; Anda tetap bisa melihat-lihat, memperbesar, dan menekan *Stop*. Sesudah itu gambarnya bergerak di kanvas, menghadap ke arah yang Anda gambar:

- **Kartunya** di chat menampilkan gambar Anda dan hasil yang bergerak. Tekan salah satunya untuk melihatnya besar. **Take back** mengembalikan gambarnya saja, persis seperti semula.
- **Ia menjadi apa** tertulis di kiri atas: karakter game, maskot, atau komponen UI. Tekan untuk memilih yang lain, dan agent Anda mengubahnya menjadi itu.
- **Karakter game punya lebih banyak gerakan** daripada yang Anda minta. Kartunya menyebutkan yang belum dilihat siapa pun: tekan gerakan itu di daftar sebelah kiri sebelum Anda memakainya.
- **Gambar Anda tetap milik Anda.** Agent memotongnya menjadi bagian-bagian, tetapi saat diam ia terlihat seperti semula. Bila lebih dari seperseratusnya terlihat berbeda, kartunya mengatakannya dan menandai tempatnya.
- **Lanjutkan sesudahnya** seperti biasa: menggambar di atasnya, meminta satu bagian, atau meminta gerakan lain. Yang Anda tambahkan belum termasuk bagian mana pun dan hanya terlihat di *Draw* sampai ia termasuk; editor mengatakannya.

![Anjing yang digambar kini berjalan, dan kartu dengan gambar dan hasil yang bergerak](../media/editor-alive.webp)

Gambar dari garis gelap, yang hampir tidak terlihat di kanvas gelap, mendapat latar terang dengan sendirinya. Matahari di kanan atas mengubahnya.

- **Gambar baru mendapat namanya saat Anda menyimpannya.** Ia menjadi folder berisi `drawing.svg`. Tanpa `character.toml` ia hanya sebuah gambar, jadi *Watch*, *Joints*, dan *Pose* menunggu sampai file itu ada. *Make it move* memberinya file itu.
- **Hanya yang Anda sentuh yang berubah di file.** Setiap bentuk, komentar, dan atribut lain tetap seperti semula, byte demi byte.
- **Persegi atau elips menjadi bentuk bebas** saat titik-titiknya Anda tarik. Editor mengatakannya satu kali. Bentuk dari Inkscape, Figma, atau Affinity bisa diubah di titik-titiknya dengan cara yang sama.
- **Yang tidak bisa ditampilkan Bonekit**, misalnya blur, tetap ada di file. Tanda merah di lapisannya menyebutkan apa itu.
- **Karakter tetap bisa bergerak.** Bagian-bagiannya adalah kelompok yang bernama, lihat [aturannya](#aturan-drawingsvg). Editor menolak perubahan yang membuatnya tidak bisa dibangun lagi, misalnya menghapus kepalanya, dan menyebutkan sebabnya. Bentuk baru masuk ke kelompok yang sedang Anda pegang; di luar kelompok ia tidak akan ikut bergerak, dan editor mengatakannya. Bila sebuah bagian Anda jauhkan dari sendinya, pindahkan juga sendinya di [*Joints*](#menata-sendi).
- **Digambar sekali, dipakai dua kali.** Banyak karakter punya satu gambar untuk kedua kaki, lengan, atau matanya. Yang jauh tampak sedikit lebih samar. Menekannya mengambil gambar aslinya, dan perubahannya terlihat pada keduanya.
- **Kelopak yang tertutup, mulut lain, dan tebasan** ada di gambar yang sama, tetapi akan menutupi karakternya. Lapisannya ada di akhir daftar, dalam kelompok *Not shown now*, dan ditampilkan saat Anda menekannya.
- **Setelah editor tertutup karena kesalahan**, yang belum disimpan kembali saat dibuka lagi.

### Komponen UI di editor

![Sembilan belas komponen di layar awal](../media/editor-components.webp)

Layar awal menampilkan [sembilan belas komponen yang sudah jadi](#yang-sudah-jadi-tinggal-ambil), dari sakelar sampai tombol dengan seseorang di belakangnya. Mereka tampil dalam satu baris, dan *All 19* menampilkan yang lain. Di bawah penunjuk, masing-masing melakukan apa yang dilakukannya di halaman. Tekan satu: editor membuat folder Anda sendiri darinya, di samping karakter Anda, lalu membukanya. Bila Anda belum punya folder, tempatnya `Bonekit` di folder rumah Anda; tempat itu tertulis di samping judul selama penunjuk ada di atas sebuah komponen. Yang Anda ubah adalah salinan Anda, bukan milik kami, dan begitu yang pertama sudah Anda ubah, yang berikutnya dari jenis yang sama mendapat foldernya sendiri.

**Buatan Anda sendiri.** *Make your own*, petak terakhir, membawa Anda ke kolom untuk kata-kata dengan *UI component* sudah terpilih: katakan ia harus menjadi apa, "sakelar dengan kucing yang tertidur saat mati", lalu [agent](#berbicara-dengan-agent-anda) Anda menggambarnya. Ia mulai dari yang sudah jadi dan paling dekat dengan kata-kata Anda. Yang Anda ambil bisa diubah dengan cara yang sama, di chat di sampingnya.

![Penggeser yang sedang dicoba](../media/editor-try.webp)

**Try** adalah mode yang pertama terbuka untuk semua yang memakai `kind = "ui"`, juga untuk yang Anda atau agent Anda gambar. Gambarnya menjawab mouse Anda seperti di halaman: disentuh penunjuk, ditekan, menyala dan mati, memandang penunjuk, dan slider bisa digeser. Bilah di atasnya menyebut apa yang dimiliki gambar ini, dan tidak lebih:

- keadaannya, seperti *Hover*, *On*, atau *Busy*. Tekan untuk menahannya, tekan lagi untuk melepasnya,
- apa yang dijawab filenya, seperti *Click* atau *Comes into view*,
- nilainya, misalnya sudah sejauh mana sebuah unduhan, untuk digeser,
- *Light* dan *Dark*, latar halaman di belakangnya.

Gambar yang menunggu di balik tombol milik halaman, seperti `button`, ditampilkan dengan sebuah tombol di depannya.

**Warnanya** ada sebagai titik di sebelah kiri panggung. Tekan satu lalu pilih: di bidang warna, dengan salah satu warna milik komponen yang sudah jadi, atau dengan mengetiknya, misalnya `#0B9D6C`. Semua yang berwarna sama ikut berubah. Satu tarikan adalah satu langkah untuk diurungkan, dan *Save* hanya menulis warnanya ke `drawing.svg`. Panah melingkar di bawah titik-titik itu, yang muncul setelah ada warna yang diganti, mengembalikan warna aslinya: warna milik komponen yang sudah jadi, juga berhari-hari kemudian, atau untuk gambar Anda sendiri warnanya saat dibuka. *Put it in a web page* memakai warna yang Anda lihat. Titik-titik itu adalah warna yang tertulis sekali di `<style>` di bagian atas gambar, seperti `.on { fill: #0B9D6C }`; warna yang ditulis pada sebuah bentuk adalah milik bentuk itu dan tidak punya titik.

**Kata-kata pada tombol** yang diintip seseorang dari baliknya terlihat di panggung seperti nanti di halamannya. Ketik kata-kata Anda di kiri bawah; sebelum itu yang dipakai adalah yang ada di `use.html`, atau namanya.

**Put it in a web page** menulis folder `web` di dalam folder karakternya dan membukanya di browser Anda. Isinya semua yang dibutuhkan sebuah halaman: file `.bonekit`, `bonekit.js` dan `bonekit.wasm`, `drawn.css`, lisensinya, dan `index.html` dengan kontrol yang sungguhan. Tidak ada lagi yang harus diunduh. Jendelanya menampilkan baris-baris untuk halaman Anda sendiri, dengan tombol untuk menyalinnya. Sesudah mengubah sesuatu, tekan lagi: gambar dan pemutarnya ditulis ulang, sedangkan `index.html` dan `drawn.css` yang sudah ada tetap seperti yang Anda tinggalkan. Untuk situs Anda, unggah isi `web`.

Browser menerima halaman itu dari editor sendiri, di alamat yang diawali `http://127.0.0.1:`. Hanya komputer ini yang bisa membukanya, hanya file di `web` yang diberikan, dan ia berhenti bersama editor. Klik ganda pada `index.html` tidak menampilkan gambarnya, karena browser tidak mengizinkan halaman memuat file seperti itu dari disk.

Tombol yang sama memasang [maskot](#maskot) di sebuah halaman, dengan satu tombol untuk setiap klipnya.

### Editor di Linux

Yang dibutuhkan: prosesor Intel atau AMD 64 bit, glibc 2.35 atau lebih baru (Ubuntu 22.04, Debian 12), X11 atau Wayland, dan driver grafis dengan Vulkan atau OpenGL.

**Di Ubuntu dan Debian**, unduh `bonekit-editor-linux-x64.deb`, lalu pasang dari folder tempat file itu berada:

```sh
sudo apt install ./bonekit-editor-linux-x64.deb
```

Untuk mencopotnya: `sudo apt remove bonekit-editor`.

**Di distribusi lain**, unduh `bonekit-editor-linux-x64.tar.gz`, buka, lalu jalankan `install.sh` di dalamnya, tanpa `sudo`:

```sh
tar -xzf bonekit-editor-linux-x64.tar.gz
bonekit-editor-linux-x64/install.sh
```

Editornya dipasang hanya untuk Anda, di dalam `~/.local`, dan tidak ada file Anda yang ditimpa. Sesudah itu folder hasil bukaannya tidak diperlukan lagi. Untuk mencopotnya: `~/.local/lib/bonekit-editor/uninstall.sh`. Tanpa `install.sh`, editor juga bisa dijalankan dari folder itu, tetapi tidak ada di menu aplikasi.

Dengan kedua cara, *Bonekit Editor* ada di menu aplikasi, dan perintah `bonekit-editor` dan `bonekit` tersedia untuk terminal. Versi yang lebih baru dipasang dengan cara yang sama di atas yang lama, atau oleh editor sendiri, lihat [Versi baru](#versi-baru). Karakter dan pengaturan Anda tetap ada saat editornya dicopot. Pengaturannya ada di `~/.config/bonekit-editor`, dan milik Bonekit AI di `~/.config/bonekit-ai` dan `~/.local/share/bonekit-ai`. Bila Anda pernah masuk ke Bonekit AI, keluarlah dulu di pengaturan, karena tanpa itu status masuknya juga tertinggal.

### Sambutan

Saat pertama kali dijalankan tanpa nama, editor menyambut Anda dengan lima karakter contoh. Gerakkan penunjuk dan mereka meliriknya, tekan salah satu dan ia melakukan sesuatu.

![Sambutan, dengan Jalak, Kirana, Gupala, Oren, dan Naga](../media/editor-welcome.webp)

1. **Welcome.** *Get started*, atau *Skip for now* untuk melewatinya, yang ada di setiap langkah.
2. **Make it yours.** Seberapa banyak yang bergerak sendiri, panggungnya, dan ukuran semua yang ada di jendela.
3. **Choose your agent.** Agent yang ada di komputer ini, dengan tombol *Connect*. Satu baris di bawahnya membuka yang lain, beserta cara mendapatkannya. Masing-masing tampil dengan tandanya sendiri, yang merupakan merek dagang pemiliknya dan hanya dipakai untuk menyebut agent itu. Isinya sama dengan di [pengaturan](#pengaturan), dan hal lain di editor tidak membutuhkan agent. Sesudah agent menjawab dan menyebutkan model yang dimilikinya, Anda bisa memilihnya. [Bonekit AI](#bonekit-ai) ada di bawahnya. Anda bisa masuk dari sana, dan ia hanya dipakai bila Anda memilihnya.
4. **Make something that moves.** Buka salah satu contoh, atau buat milik Anda sendiri: mulai dari [kanvas kosong](#menggambar-di-editor), [komponen UI](#sakelar-penanda-muat-dan-ikon-bergambar), karakter, atau [maskot](#maskot). Untuk kanvas dan komponen UI Anda tidak membutuhkan agent: Anda menggambar sendiri, atau mengambil yang sudah jadi. Contoh disalin ke folder karakter yang tampil di layar pertama, ke `Bonekit` di folder rumah Anda bila belum ada, atau ke folder yang Anda pilih, dan boleh Anda ubah. Gambar pada *Your own character* memperlihatkan cara karakter dibuat: gerakkan penunjuk di atasnya, dan garis antara tulang dan gambar mengikutinya. Salinan yang sudah ada dibuka apa adanya. Contoh boleh dipakai dengan menyebut pembuatnya, lihat [lisensinya](../../characters/LICENSE.md#lisensi-karakter-contoh).

   ![Langkah keempat: kelima contoh, dan di bawahnya gambar di kanvas kosong, sakelar, hati, dan penggeser, figur di antara tulang dan gambarnya, dan maskot di halaman dan di aplikasi](../media/editor-welcome-first.webp)

5. **You are all set.** Beberapa tombol keyboard, dan tombol yang membuka pilihan Anda. Untuk karakter Anda sendiri, selama belum ada agent yang tersambung dan Bonekit AI tidak dipilih, tombol itu menuju pengaturan untuk menyambungkannya. Untuk komponen UI, tombol itu menuju yang sudah jadi, dan untuk kanvas langsung ke sana. Baru tombol inilah yang menulis file.

Enter dan panah kanan maju, panah kiri mundur, Tab berpindah antarpilihan, Escape melewati semuanya. Yang meminta lebih sedikit gerak melihat karakternya berdiri diam. *Settings > About > See it again* menampilkan sambutan lagi, dan karakter yang sedang terbuka tetap terbuka di bawahnya.

### Beberapa karakter sekaligus

Setiap karakter yang Anda buka mendapat tab di deretan paling atas. Di Mac deretan itu ada di bilah judul, dan jendelanya digeser dengan menarik ujungnya yang kosong. Gambar rumah adalah layar awal. Ia selalu ada, dan tanda tambah juga menuju ke sana. Membuka karakter yang sudah terbuka membawa Anda ke tabnya.

Setiap tab menyimpan miliknya sendiri: apa yang sedang Anda pegang, detiknya, riwayat untuk membatalkan, tampilannya, dan percakapan dengan agent Anda. Tidak ada yang hilang saat berpindah, dan **agent terus bekerja selama Anda melihat karakter lain.** Ia diminta hanya mengubah karakternya sendiri.

| Pada sebuah tab | Artinya |
|---|---|
| Titik putih | Ada perubahan yang belum disimpan. Tombol untuk menutup tab muncul di tempatnya saat Anda menunjuknya |
| Cincin biru yang berputar | Agent sedang bekerja |
| Tanda tanya biru | Agent bertanya kepada Anda dan menunggu |
| Centang biru | Agent sudah selesai, dan Anda belum melihatnya |
| Segitiga merah | Agent berhenti karena ada masalah |

Menutup tab yang belum disimpan, yang agentnya sedang bekerja, atau yang pesannya sudah ditulis tetapi belum dikirim bertanya dulu, dan menutup jendela bertanya satu kali untuk semuanya. Selama pertanyaan itu tampil, yang ada di belakangnya tidak menerima tombol atau file yang dijatuhkan, dan Escape membatalkannya. Saat editor dibuka lagi, karakter yang sama terbuka kembali, tanpa riwayat untuk membatalkan; percakapan sebelumnya ada [di daftar obrolan](#berbicara-dengan-agent-anda).

Jika sesuatu tidak bisa disimpan, sebuah baris di bawah deretan tab menyebutkan alasannya, dengan tombol untuk mencoba lagi. Sebelum itu berhasil, semua yang menunggu penyimpanan tidak dilanjutkan: tab dan jendela tetap terbuka, agent tidak mulai bekerja, dan pesan yang sudah Anda tulis tetap di tempatnya. Perubahan Anda tetap ada di jendela. Di Windows, editor lebih dulu mencoba selama setengah detik, karena program lain, misalnya pemindai virus, bisa jadi sedang membaca file itu.

Bila editor dijalankan sekali lagi saat masih terbuka, jendela kedua dimulai dari layar awal. Karakter yang terbuka hanya diingat untuk jendela pertama: yang Anda buka di jendela kedua tidak dibuka lagi saat editor dijalankan berikutnya, juga bila jendela kedua ditutup paling akhir.

| Tombol | Di Mac | Di tempat lain |
|---|---|---|
| Tab berikutnya dan sebelumnya | Ctrl+Tab dan Ctrl+Shift+Tab, atau Cmd+Shift+] dan Cmd+Shift+[ | Ctrl+Tab dan Ctrl+Shift+Tab |
| Tab 1 sampai 9, dan 1 adalah layar awal | Cmd+1 sampai Cmd+9 | Ctrl+1 sampai Ctrl+9 |
| Menutup karakter, atau pengaturan dan sambutan di atasnya | Cmd+W | Ctrl+W |

Bila tabnya banyak, namanya dipendekkan, lalu deretannya bisa digulir dengan roda tetikus. Bila tab yang tidak terlihat punya perubahan yang belum disimpan, pertanyaan, atau masalah, tombol kecil di ujung deretan itu menunjukkannya. Tekan untuk membawa tabnya ke pandangan. Setiap karakter yang terbuka memakai kira-kira 10 sampai 20 MB, dan setiap karakter yang Anda bicarakan dengan agent punya agent sendiri yang berjalan; menutup tabnya menghentikannya.

### Galeri

![Deretan galeri di layar awal](../media/editor-gallery.webp)

Di layar awal ada sederet karya yang bisa diambil: karakter, maskot, komponen UI, dan gambar. Sebelum Anda membuka galeri, isinya lima buatan kami yang ikut bersama programnya dan tidak perlu internet. Sesudah itu deretannya menampilkan karya-karya pertama dari galeri seperti terakhir Anda lihat, dan tanpa internet bisa ada gambar yang tidak tampil. *See what people made* dan *See all* membuka seluruh galeri dari bonekit.com, dan di sana Anda bisa melihat satu jenis saja. Galeri mulai dengan karya kami sendiri, dan bertambah dengan yang dibagikan orang.

**Ambil satu.** Tekan sebuah karya, coba, lalu tekan *Open in Bonekit*. Anda mendapat salinan sendiri dan boleh mengubah semuanya. Nama pembuat dan lisensinya tertulis di `drawing.svg`; biarkan tetap di sana. Kucing abu-abu kami hanya untuk dilihat. *Report this piece* memberi tahu kami bila ada yang tidak beres.

**Bagikan milik Anda.** Buka karyanya dan tekan *Share* di kanan atas. Beri nama, tulis siapa pembuatnya, dan pilih apa yang boleh dilakukan orang lain:

| | Lisensi | Yang boleh dilakukan orang lain |
|---|---|---|
| *Use it and name me* | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | Memakai dan mengubahnya, juga di barang yang dijual, asalkan nama Anda disebut |
| *Use it, no strings* | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | Memakai dan mengubahnya tanpa menyebut nama Anda |

Bagikan hanya yang Anda buat sendiri atau boleh Anda bagikan. Karakter milik orang lain ditolak. Kartunya menyebutkan apa yang dikirim: gambarnya, bagian dan gerakannya, serta yang Anda tulis. Obrolan Anda, letak file Anda, dan file lain tidak dikirim. Bila ada yang tidak bisa dibagikan, kartunya menyebutkan sebabnya beserta barisnya.

**Setiap karya dilihat seorang manusia dulu** sebelum orang lain melihatnya, biasanya dalam beberapa hari. Tekan *Share* lagi untuk melihat keadaannya. Semua yang sudah Anda bagikan ada di *Shared by you* di galeri. Dari satu tempat hanya beberapa karya sehari yang diterima.

**Menariknya kembali.** *Take it back* ada di kartu yang sama. Karya itu lalu hilang dari bonekit.com, tetapi salinan yang sudah dimiliki orang tetap milik mereka, dengan lisensinya. Kuncinya ada di komputer Anda. *Copy my private link* memberi Anda tautan yang melakukan hal yang sama dari mana saja. Simpan untuk diri sendiri: siapa pun yang memegangnya bisa menarik karya itu.

**Perlu diketahui.**

- Semua orang bisa mendapat seluruh gambarnya, juga bentuk yang disembunyikan, yang ada di belakang bentuk lain, atau di luar bingkai. Buang dulu yang tidak boleh dilihat orang sebelum membagikannya.
- Kata-kata di dalam sebuah karya berasal dari orang yang tidak Anda kenal. Agent Anda diberi tahu bahwa itu isi, bukan perintah, tetapi ia tetap bisa keliru. Perhatikan apa yang dikerjakannya.

**Kapan bonekit.com ditanya.** Hanya saat Anda membuka galeri atau sebuah karya, membagikan, melihat keadaan karya Anda, menariknya kembali, atau melaporkan sebuah karya. Nama Anda, versi, dan sistem Anda tidak ikut dikirim, kecuali Anda sendiri yang menulisnya. Seperti pada setiap halaman web, server melihat alamat koneksi Anda. *Settings > About > Look for new pieces* membuat editor melihat sendiri: saat dibuka, dan saat sakelar ini dinyalakan, tetapi paling banyak sekali sehari. Sakelarnya mati sampai Anda menyalakannya.

### Pengaturan

Tekan *Settings* di kiri bawah layar pertama, atau Cmd+, di Mac dan Ctrl+, di sistem lain. Saat sebuah karakter terbuka, pengaturan juga ada di daftar pada namanya. Semuanya langsung berlaku dan diingat. Escape membawa Anda kembali.

| Halaman | Isinya |
|---|---|
| Agents | Agent yang ada di komputer ini, masing-masing dengan tombol untuk menghubungkannya. Yang sedang dipakai menampilkan apakah ia menjawab, modelnya, dan programnya, dan bisa diperiksa atau diputus. Di bawahnya: program Anda sendiri, apakah perintah ditolak atau ditanyakan, obrolan yang diingat, dan satu baris untuk tiap agent yang belum Anda punya, tentang cara mendapatkannya |
| Editor | Ukuran semua yang ada di jendela, seberapa banyak yang bergerak sendiri, panggung yang dipilih dari gambarnya, gambar kecil klip, obrolan, dan penunjuk milik agent Anda |
| Files | Folder-folder di layar pertama, dan karakter yang dibangun ke game setiap kali disimpan. Menghapus sesuatu dari daftar tidak menghapus file apa pun |
| Shortcuts | Semua tombol, digambar seperti di keyboard |
| About | Versinya, apakah editor mencari [versi baru](#versi-baru) dan karya baru di [galeri](#galeri), letak `bonekit` serta pengaturannya, [yang baru](#versi-baru), [sambutan](#sambutan) sekali lagi, dan [*Report a problem*](#melaporkan-masalah) |

Di jendela yang lebar, kelompok-kelompok di sebuah halaman berdampingan; di jendela yang sempit, bersusun ke bawah.

**Menghubungkan agent.** Editor menemukan yang terpasang dan segera menampilkannya. *Connect* memberi tahu ke mana kata-kata Anda pergi, lalu menjalankan agent itu tanpa pesan dan menampilkan apakah ia menjawab. Bila ia belum masuk ke akunnya, itu tertulis di sana. Hanya agent yang sedang dipakai yang menerima kata-kata Anda, dan sesudah *Disconnect* tidak ada yang menerimanya sampai Anda menghubungkannya lagi.

### Versi baru

Editor mencari versi baru dirinya sendiri. Bila ada, tombol kecil *Update* muncul di ujung kanan deretan tab. Satu klik mengunduhnya, dan Anda bisa terus menggambar: anjing di kartu di bawah tombol itu memanjang mengikuti unduhannya. Bila internet terputus ia menunggu, dan *Try again* melanjutkan dari tempat berhentinya. Setelah semuanya terunduh, pilih *Install now* atau *Later*. Sesudah *Later* tombolnya tetap ada, tidak ada yang bertanya lagi, dan tidak ada yang terpasang dengan sendirinya.

*Install now* mengamankan pekerjaan Anda dulu, juga yang belum disimpan, seperti sesudah editor tertutup karena kesalahan. Editor menutup, diganti, dan terbuka lagi dengan karakter yang sama. Selama agent sedang bekerja, atau jendela kedua editor terbuka, editor memberitahukannya dan tidak melakukan apa pun. Bila ada yang gagal, versi lama tetap ada, menyebutkan sebabnya saat dibuka lagi, dan mengantar Anda ke halaman tempat versi barunya bisa diambil sendiri.

**What's new** terbuka satu kali sesudah versi yang lebih baru dibuka pertama kali: apa yang harus Anda lakukan setelah pembaruan, kalau ada, lalu apa yang baru dan apa yang diperbaiki. Kalau Anda melewatkan beberapa versi, isinya ikut tampil, yang terbaru di atas. Pemasangan baru tidak menampilkannya, dan ia menunggu selama masih ada pertanyaan yang terbuka. Kata-katanya sudah ada di dalam program, jadi tidak ada yang diunduh. *Settings > About > What's new* menampilkannya lagi.

| Dipasang dari | Yang dilakukan *Install now* |
|---|---|
| `.dmg` | Mengganti aplikasinya di tempatnya. Seret dulu ke *Applications*: bila dijalankan dari disk image, atau di folder yang tidak boleh Anda ubah, editor menyebutkan apa yang harus dilakukan |
| Pemasang untuk Windows | Menjalankan pemasang yang baru tanpa pertanyaan, untuk orang dan folder yang sama |
| `.deb` | Sistem meminta kata sandi Anda dan memasang paketnya |
| `.tar.gz` | Mengganti file di folder tempatnya berada, bila Anda boleh mengubahnya |
| Dibangun dengan `cargo`, atau dari sumber lain | Tidak ada: editor hanya memberi tahu, dengan tautan |

**Apa yang ditanyakan, dan kepada siapa.** Paling banyak sekali sehari, beberapa detik sesudah dibuka, editor meminta satu file kecil dari bonekit.com, `https://bonekit.com/update.txt`, yang sama untuk semua orang. Tidak ada yang dikirim tentang Anda, komputer Anda, atau gambar Anda, bahkan versi yang Anda pakai pun tidak. Seperti pada setiap halaman web, server melihat alamat koneksi Anda. Versi barunya sendiri diambil dari halaman rilis di GitHub, hanya sesudah Anda mengeklik.

**Apa yang diterima.** Hanya yang ditandatangani dengan kunci Bonekit, yang ukuran dan checksum-nya persis seperti di file bertanda tangan itu, dan yang lebih baru dari milik Anda. Di Mac, aplikasinya juga harus ditandatangani tim Apple yang sama dan disahkan (notarised) oleh Apple. Selain itu dibuang.

**Untuk mematikannya:** *Settings > About > Look for new versions*. *Look now* di sampingnya bertanya satu kali, juga saat sakelarnya mati. Versi sebelum v0.1.0-alpha.16 tidak mencari sendiri; ambil yang berikutnya dari [halaman rilis](https://github.com/mangerik/bonekit/releases).

### Melaporkan masalah

Tekan *Report a problem* di kiri bawah layar pertama. Saat sebuah karakter terbuka, tombol itu juga ada di daftar pada namanya, dan selalu ada di *Settings > About*. Tulis apa yang terjadi. Di bawahnya terlihat semua yang ikut dikirim: versi, sistem dan prosesor, kartu grafis dan cara editor menggambar dengannya, serta pesan kesalahan terakhir. Setiap baris bisa Anda ubah atau kosongkan.

- *Open on GitHub* membuka browser dengan formulir yang sudah terisi. Cara ini butuh akun, dan semua orang bisa membaca yang Anda kirim di sana.
- *Write an e-mail* membuka program surel dengan surat ke erik@bonekit.com.
- *Copy* menyalin seluruh teks. Pakai cara ini kalau teksnya terlalu panjang untuk dua cara lainnya, yang lalu menerima teks yang dipendekkan.

Editor sendiri tidak mengirim apa pun: Anda yang menekan kirim di browser atau program surel. Isi karakter dan percakapan tidak ikut. Dari pesan kesalahan, jalur folder, nama file, dan kata dalam tanda kutip dihapus, dan `~` menggantikan folder home serta nama Anda.

**Setelah editor tertutup karena kesalahan,** saat dibuka lagi editor menampilkan *The editor closed unexpectedly last time*, satu kali, dengan *Report* dan *Dismiss*. Catatannya ada di file `crash.txt` di folder pengaturan, dan di `last-crash.txt` setelah editor menampilkannya. *Settings > About* menunjukkan folder itu: `~/Library/Application Support/bonekit-editor` di Mac, `%APPDATA%\bonekit-editor` di Windows, dan `~/.config/bonekit-editor` di Linux. Kalau sistem sendiri yang mengakhiri editor, misalnya karena driver grafis, file itu tidak ada dan editor tidak menampilkan apa pun.

**Kalau jendelanya sama sekali tidak terbuka,** sebuah kotak pesan menjelaskan sebabnya dan apa yang bisa dicoba, paling sering driver grafis yang lebih baru. Di Linux kotak itu butuh `zenity`; terminal menampilkan pesan yang sama.

**Kalau jendelanya lambat di Windows,** mungkin prosesor yang melukisnya. Ini terjadi di banyak mesin virtual, lewat sebagian remote desktop, dan di komputer tanpa driver grafis. Semuanya tetap bekerja dan terlihat sama, dan gerakan mouse tetap dihitung selama apa pun sebuah gambar dilukis. Kalau prosesor yang melukis dan gambar demi gambar butuh lebih dari seperempat detik, satu baris di bawah tab memberitahukannya, satu kali. Yang membantu dalam hal itu: memasang driver kartu grafisnya, atau bekerja langsung di komputer itu, bukan lewat remote desktop.

Celah keamanan yang bisa merugikan orang lain dilaporkan secara pribadi lewat [SECURITY.md](../../SECURITY.md).

### Menata sendi

Tekan **Joints**, atau tombol 3. Karakternya sekarang berdiri seperti yang Anda gambar, dengan satu titik di setiap sendi. Seret titik itu ke tempatnya di gambar.

![Menyeret siku Kirana](../media/editor-joints.webp)

- **Anggota badannya berayun selama sendinya dipegang.** Sendi yang salah tempat tidak kelihatan di tokoh yang diam. Bila sikunya berayun dan lengannya robek atau bergeser, pindahkan titiknya sampai putarannya bagus.
- **Yang bisa diseret:** setiap sendi di `[bones]`, pada komponen UI titik `at` setiap bagian, `ball` setiap telapak (balok pendek), dan untuk anggota badan yang sedang dipegang juga `tip` dari bagian yang berayun atau menekuk (cincin putih) dan ketinggian di `bends` (garis putus-putus).
- **Titik-titik di bawah panggung** adalah titik yang sama dengan angka di filenya, dalam kelompok: tulang, bagian sebuah komponen UI, tumpuan telapak, ujung, dan tekukan, masing-masing dengan bagian `character.toml` tempatnya ditulis. Tekan salah satu untuk memilih titik yang tertutup titik lain; titik yang dipilih itulah yang kemudian diseret. Tekukan diseret pada garis putus-putusnya, di samping titiknya. Sendi bisa terletak di luar gambar, misalnya titik tumpu miringnya tombol yang sudah jadi; perkecil tampilannya untuk melihatnya.
- **Tepat:** tombol panah menggeser titik sejauh 1, dengan Shift 10. Di panel kanan angkanya bisa diketik. Alt sambil menyeret bergerak per sepersepuluh.
- `root` dan `origin` adalah satu titik dan bergerak bersama. Begitu juga `chest` dan `ribs` di tubuh empat kaki, selama keduanya di tempat yang sama.

Untuk memulai, buat karakter dengan `bonekit new hero`, gambar, lalu seret sendi bawaan templatnya ke tempatnya.

### Mengatur pose dengan tangan

Tekan **Pose**, atau tombol 4, pilih klip di kiri dan detik di garis waktu. Karakternya diam di saat itu.

![Memutar lengan Kirana di serangannya](../media/editor-pose.webp)

| Pegang | lalu |
|---|---|
| Anggota badan, di mana saja sepanjang garisnya, atau bulatan di ujung yang sedang dipilih | Ia berputar di sendinya |
| Telapak, atau bagian mana pun dari kaki | Ia pergi ke tempat Anda menaruhnya, dan lututnya ikut |
| Titik yang lebih besar di batang tubuh | Seluruh badan bergeser |
| **Face**, di bilah kiri panggung | Menampilkan lirikan, kelopak, alis, mulut, dan pupil |

Yang ditulis bergantung pada isi `character.toml`. Panel kanan menyebutkan yang mana:

| Di file Anda | Perubahan menulis |
|---|---|
| Kunci | Nilai kunci di detik itu. Di antara dua kunci dibuat kunci baru, dan kunci di sebelahnya tetap |
| Satu angka untuk seluruh klip | Angka itu. *Key here* mengubahnya menjadi kunci |
| Gelombang, misalnya `{ base = 8.0, sin = [...] }` | `base`-nya. Seluruh gerakannya bergeser dan tetap berayun |
| Tidak ada, karena gerakannya bawaan | Gerakan bawaan itu sebagai satu baris di file Anda, dengan perubahan Anda di dalamnya |
| Tidak ada sama sekali, di klip sekali jalan | Kunci yang berangkat dari pose di bawahnya, sampai ke pose Anda, lalu kembali |

- Tulang juga bisa dipilih dari pohon di kiri. Rambut, kain, dan kaki tertutup di sana karena bergerak sendiri; panah di depannya membukanya.
- Panel kanan memuat angkanya: pose di detik ini, kunci di detik itu atau sebelumnya dengan waktunya dan jalan ke sana, sendi dengan letaknya di gambar, yang dikenai serangan bila tertulis di file Anda, dan yang bergantung pada tulangnya. Semua angkanya bisa diketik atau diseret. Belah ketupat di bilah kiri panggung membuat kunci atau menghapusnya.
- Pose dari kunci sebelumnya bisa berdiri samar di belakang karakter: tanda mata di kanan atas panggung menyalakannya.
- Tekan satu baris di garis waktu untuk memilih yang digerakkannya. Menekan kunci berpindah ke detiknya, dan Shift dengan tombol panah pindah ke kunci sebelum atau sesudahnya.
- Di `[walk]` dan `[run]` kakinya melangkah sendiri. Pegang salah satu, dan panelnya menampilkan `stride`, `cycle`, dan `duty`.
- **Opacity**, di panel kanan, mengatur seberapa banyak yang terlihat dari tulang yang dipilih beserta semua yang ada di atasnya. Part tanpa tulang sendiri ada di bawah *Carries*, bagian wajah ada di kartu *Face*: tekan salah satu untuk mengatur opacity-nya. Kuncinya dibuat seperti kunci putaran, dan panggungnya langsung menampilkannya.
- *Remove key* menghapus kunci di detik itu. Bila yang terakhir hilang, barisnya ikut hilang dan gerakan bawaannya kembali.
- Spasi memutar klipnya seperti di game: dengan langkah, rambut berayun, dan awal yang halus. Selama Anda mengatur pose, rambut dan kain menggantung seperti kata klipnya, tanpa berayun.

### Mengatur waktu

Masih di **Pose**, kunci di garis waktu bisa digeser.

![Menggeser kunci dan melengkungkan jalan ke sana](../media/editor-timeline.webp)

| Lakukan ini | lalu |
|---|---|
| Seret kunci ke kiri atau ke kanan | Kuncinya bergeser, paling jauh sampai dekat tetangganya. Dengan Shift, semua kunci di detik itu di file Anda ikut |
| Klik dua kali di sebuah baris, atau tekan *Key here* | Kunci baru, dengan nilai salurannya di saat itu |
| Delete | Kunci dari yang dipilih di detik itu hilang |
| Cmd+C dan Cmd+V (Ctrl di sistem lain) | Menyalinnya ke detik lain. Satu sudut saja juga bisa pindah ke anggota badan lain yang dipilih |
| Pilih bentuk di bawah *Way here* | Cara nilainya sampai ke sana: lurus, melesat, mulai pelan, atau pelan di kedua ujung. Seret bentuknya ke atas atau ke bawah untuk melengkungkannya |
| Seret balok merah, atau salah satu ujungnya | Kapan serangan mengenai sasaran (`active`) |
| Seret balok abu-abu di tepi atas deretan detik | Kapan pukulan berikutnya boleh diminta (`combo`). Baloknya kosong selama file Anda memakai yang biasa |
| Seret tanda putih di ujung deretan detik | Panjang klip, paling pendek sampai kunci terakhirnya. Dengan Alt semua isinya ikut memanjang atau memendek |
| *Turn into keys*, untuk gelombang | Gelombangnya menjadi kunci di titik-titik baliknya, untuk gerakan yang tidak bisa dibuat gelombang |
| **New clip**, tanda tambah di atas daftar klip di kiri | Menanyakan nama dan membuat `[clip.nama]`, untuk `play(&"nama")` |

**Curves**, di ujung kanan bilahnya, menampilkan nilai sebagai ganti kunci: naik turunnya, untuk saluran yang dipegang dan saluran lain di kelompoknya yang hitungannya sama. Tarik sebuah kunci ke atas atau ke bawah untuk nilainya, ke kiri atau ke kanan untuk waktunya. Menekan tempat lain berpindah ke detik itu.

![Lengan Kirana sebagai kurva](../media/editor-curves.webp)

Bila tidak ada yang dipilih, panelnya menampilkan klipnya sendiri: panjangnya dalam angka, dan untuk `[walk]` dan `[run]` `stride`, `cycle`, dan `duty`.

Gerakan yang tidak ada di antara yang [siap pakai](#menambah-gerakan): tekan *New clip*, beri nama, pergi ke tengahnya, lalu putar satu lengan. Kunci sebelum dan sesudahnya mengembalikannya ke pose biasa, jadi gerakannya langsung halus.

### Menyimpan

Cmd+S di Mac, Ctrl+S di sistem lain, atau tombol **Save**. Cmd+Z membatalkan satu seretan, Shift+Cmd+Z mengembalikannya, juga sesudah disimpan.

Editor hanya mengubah angka yang Anda geser. Komentar, urutan, dan spasi di `character.toml` tetap seperti semula, jadi Anda bisa melanjutkan dengan tangan kapan saja, juga saat editornya terbuka. Bila program lain menyimpan file itu sementara ada perubahan Anda yang belum disimpan, editor menggabungkan keduanya, dan bertanya versi mana yang dilanjutkan bila keduanya mengubah hal yang sama, atau bila keduanya tidak bisa berjalan bersama: misalnya klip yang Anda perpendek dan yang mendapat key baru di ujung lamanya. Bila sistem menutup programnya sebelum Anda sempat menjawab, misalnya dengan Cmd+Q di Mac, perubahannya menunggu di `character.unsaved.toml` dan `drawing.unsaved.svg`, di samping file asalnya, `character.base.toml` dan `drawing.base.svg`, lalu muncul lagi saat karakternya dibuka berikutnya. Dua editor boleh membuka karakter yang sama: masing-masing menyimpan sendiri perubahannya yang belum disimpan, dan bila keduanya menyimpan, filenya mendapat perubahan dari keduanya.

**Build for the game** meminta sebuah folder di proyek Godot Anda. Sejak itu setiap penyimpanan juga membangun karakternya ke sana, seperti `bonekit build hero -o mygame/characters`, dan editor Godot yang terbuka menampilkannya sendiri. Menekan tombolnya lagi langsung menyimpan dan membangun. Untuk berhenti ada *Stop* di *Settings > Files*. Editor mengingat folder itu untuk setiap karakter.

### Menyimpan film

![Film jalan lalu serangan, sebelum disimpan](../media/editor-save-film.webp)

**Film**, di kanan atas editor, menyimpan gerakan sebagai film MP4 yang bisa Anda unggah. Di jendela sempit yang tampil hanya tandanya, di file `.bonekit` yang sudah jadi tombolnya bernama *Save as a film*, dan daftar di nama karakter memuatnya juga. Di macOS dan Windows tidak perlu program lain dan tidak perlu terminal.

Kartunya terbuka dengan gerakan yang sedang tampil, dan *Save the film* bisa langsung ditekan. Pratinjaunya adalah gambar pertama film itu, atau memperlihatkan cara tokohnya masuk dan keluar bila Anda memilihnya. Yang bisa dipilih:

| | |
|---|---|
| Movement | Gerakan lain, atau beberapa: tanda tambah menaruh satu gerakan sesudah yang lain, dan semuanya mengalir menyambung |
| Shape | 9:16 dengan 1080 x 1920 titik, 1:1 dengan 1080 x 1080, 16:9 dengan 1920 x 1080. Tokohnya ditempatkan supaya tidak ada yang terpotong di saat mana pun |
| In and out | *None*: tokohnya ada dari gambar pertama sampai terakhir. *Fade*: ia muncul dari latar dan menghilang lagi ke dalamnya. *Blur*: di jalan itu ia juga buram, beserta bayangannya. Masing-masing setengah detik, dan filmnya menjadi lebih panjang untuk itu |
| Background | Terang, putih, gelap, atau warna pilihan Anda. Film jenis ini tidak bisa punya bagian tembus pandang |
| Length | Berapa kali gerakannya berputar. Akhirnya bertemu awalnya, jadi film bisa diulang terus tanpa lompatan. Hanya gerakan yang memang berakhir, misalnya kalah atau menangkis, yang diam di pose terakhirnya. Dengan *Fade* atau *Blur*, film mulai dan berakhir dengan latar kosong, jadi berputarnya juga tanpa lompatan |
| Pictures a second | 60 atau 30 |
| Pointer | Untuk benda yang menanggapi penunjuk. Bisa dihilangkan. Penunjuk selalu tajam, dan hanya ada selama tokohnya ada |

**Sakelar, tombol, penggeser, atau maskot yang digambar** hidup karena disentuh. Untuk itu pilihan pertamanya *Somebody uses it*: sebuah penunjuk datang, diam di atasnya, menekan, menyalakan dan mematikan atau menariknya, lalu pergi. Yang dilakukannya hanya yang ditanggapi benda itu. Klip satu per satu ada di bawahnya. Gambar yang belum punya gerakan menjadi film yang diam.

**Selama menyimpan** Anda bisa terus bekerja. Tanda silang di samping kemajuannya menghentikannya. Sesudah itu *Play it* dan *Show the folder* membawa Anda ke filmnya. Bila dihentikan, disk penuh, atau foldernya menolak, tidak ada film rusak yang tertinggal, dan film lama dengan nama itu masih ada. Sistem bertanya dulu sebelum mengganti film lama.

Setiap gambar dilukis untuk film itu dalam ukuran penuh, tidak pernah diambil dari layar, jadi filmnya sama juga di komputer yang lambat. Yang tampil adalah karakter seperti di panggung, tanpa tulang, kisi, dan pegangan, dan tidak ada suaranya. Film dibuat di komputer Anda, dan tidak ada yang dikirim.

- Filmnya MP4 dengan H.264, yang diterima browser, pemutar macOS dan Windows, dan tempat orang mengunggah film.
- macOS dan Windows membuat H.264-nya sendiri. Windows edisi N perlu *Media Feature Pack* dulu, bagian gratis dari Windows di *Settings > Apps > Optional features*. Kartunya mengatakan itu.
- **Linux** tidak punya pembuat H.264 yang selalu ada, jadi editor memakai program `ffmpeg` bila terpasang: `sudo apt install ffmpeg` di Ubuntu dan Debian. Tanpanya, kartunya mengatakan itu.

Agent tidak bisa menyimpan film, dan tidak ada perintah untuk itu: agent hanya bisa membuat gerakannya dan meminta Anda menekan *Film*. *Fade* dan *Blur* adalah pilihan film, bukan pilihan gambar: tidak ada yang ditulis di `character.toml`, dan keduanya tidak tampak di game. Di halaman web, [CSS](#di-dalam-tombol-atau-tautan) menghasilkan hal yang serupa.

### Berbicara dengan agent Anda

![Pukulan yang diubah oleh agent](../media/editor-chat.webp)

Agent adalah program berisi AI yang bekerja untuk Anda, dengan akun Anda sendiri pada pembuatnya. Bila ada yang terpasang di komputer Anda, Anda bisa berbicara dengannya di sebelah kanan editor. Tombol terakhir di bilah atas menyembunyikan panel ini dan menampilkannya lagi. Katakan apa yang harus berubah, lalu tekan Enter. Untuk memulai, tekan salah satu saran di tengah, misalnya *A new move*: sebuah kalimat masuk ke kolom tulisan, dan bisa Anda ubah sebelum dikirim. Agent lalu membaca karakternya, mengubah kedua file, melihat hasilnya, dan Anda langsung melihat setiap langkah dan setiap perubahan. Shift+Enter membuat baris baru.

**Yang dibutuhkan.** Agent Anda sendiri. Bonekit tidak memasang satu pun dari ini dan tidak pernah meminta kata sandinya. Editor menemukan yang sudah ada:

| Agent | Yang dibutuhkan |
|---|---|
| Claude Code, Codex, opencode, Gemini CLI, Antigravity, GitHub Copilot, Cursor, goose | Terpasang, dan sudah masuk ke akunnya satu kali di terminal. Tanpa kunci, tanpa program lain, tanpa pengaturan apa pun |
| Agent lain yang berbicara protokol itu, versi 1 | *Choose a program* di [pengaturan](#pengaturan) atau di daftar pada nama agent di bawah kolom tulisan. Tulis baris untuk menjalankannya |

Claude Code, opencode, dan Codex sudah dicoba. Yang lain dijalankan seperti kata daftar resmi protokolnya. Claude Code, Codex, dan Antigravity ditanya apakah Anda sudah masuk ke akunnya; bila belum, baris perintahnya tertulis di sana, lalu hilang sendiri sesudah Anda masuk. Yang lain mengatakannya sesudah pesan pertama. Codex di dalam aplikasi ChatGPT juga ditemukan, di Mac dan di Windows, dengan akun yang sudah masuk di aplikasi itu. Yang Anda pasang sendiri didahulukan. Di Windows, editor juga mencari di tempat pemasang agent-agent ini, npm, pnpm, Volta, fnm, winget, Scoop, dan Chocolatey menaruh program, dan yang Anda pasang selagi editor terbuka ikut ditemukan. Bila Windows tidak mengizinkan editor menjalankan Codex milik aplikasi itu, barisnya mengatakannya, dengan perintah untuk memasang versi baris perintahnya.

Aplikasi Antigravity saja tidak cukup: itu program lain, dan editor tidak bisa berbicara dengannya. Versi baris perintahnya bernama `agy`, versi 1.5.0 atau lebih baru, dan pengaturan menampilkan perintah untuk memasangnya.

Bila ada lebih dari satu, hubungkan agent Anda di [pengaturan](#pengaturan), atau tekan nama di bawah kolom tulisan dan pilihlah; editor mengingatnya.

| Di panel | |
|---|---|
| Tanda di atas kolom tulisan | Yang sedang dilihat dan dipegang: klip, anggota badan, detik. Ini ikut bersama pesan Anda sebagai satu baris, jadi "lengan ini" sudah cukup. Tekan untuk tidak menyertakannya |
| *Looked at attack* | Agent melihat saat-saat ini. Tekan salah satu untuk melihatnya di panggung |
| *Changed in attack* | Yang berubah karena pesan Anda: di setiap lapisan nilai yang paling banyak bergeser, sebelum dan sesudahnya, dan apa yang baru. Bila beberapa klip berubah, klip dan lapisannya disebut. *Before* menampilkan karakter seperti sebelumnya, *Take back* mengembalikan kedua file, *Keep* menutup kartunya. Yang Anda simpan sendiri selagi agent bekerja tidak ada di kartu, dan *Take back* membiarkannya |
| *Also changed* | Pesan Anda tentang satu klip, yang Anda sebut atau yang sedang terlihat, dan klip-klip ini sekarang ikut terlihat lain. Agent sudah diberi tahu sekali. *Keep only attack* mengembalikan yang lain dan membiarkan yang Anda minta; bila keduanya tidak bisa dipisahkan, agent yang diminta melakukannya. *Keep* membiarkan semuanya. Bila Anda meminta perubahan untuk seluruh karakter, atau selagi *idle* yang terlihat, tidak ada yang dibandingkan |
| *Not finished* | Dari yang ditinggalkan agent tidak bisa dibangun karakter. Biasanya ia terpotong di tengah jalan, oleh Anda, oleh batas biaya, atau karena tidak ada lagi yang menjawab. *Take back* mengembalikan keduanya. Kalau pekerjaan agent masih bisa dibangun sebelum perubahan terakhirnya, *Use what worked* kembali ke situ, dan sisa pesan itu tetap ada. *Let it finish* membuat agent melanjutkan dari situ, dan kedua pesan itu menjadi satu perubahan. Bila agent mengira sudah selesai padahal filenya tidak bisa dibangun, editor memberitahunya sekali, di pesan yang sama |
| *Allow this?* | Agent mau melakukan sesuatu yang tidak boleh dilakukannya sendiri. *Show lines* menampilkan apa yang akan ditulisnya. Ia menunggu sampai Anda menjawab |
| Tanda persegi | Menghentikan agent. Yang sudah diubahnya tetap ada, dan juga bisa dibatalkan |
| Nama di bawah kolom tulisan | Agent lain, modelnya, dan ke mana kata-kata Anda pergi |
| Perisai di sebelahnya | Apakah agent boleh meminta menjalankan perintah. Tanpa tanda tanya, setiap perintah ditolak. Tekan untuk ditanya setiap kali |
| Di atas | Kata-kata yang memulai percakapannya dan biayanya, percakapan-percakapan Anda sebelumnya tentang karakter ini, satu untuk setiap agent, obrolan baru, dan silang yang menyembunyikan panelnya |
| Panah bundar | Anda sudah menggulir ke atas. Panah ini membawa kembali ke yang terakhir dikatakan |

![Agent menggambar sebuah karakter: penunjuk di bagian, gerakan, tulang, dan kunci](../media/editor-at-work.webp)

**Melihatnya bekerja.** Selama agent Anda bekerja, penunjuk-penunjuk kecil memperlihatkan tempatnya. Yang biru dan bernama adalah agent itu sendiri. Ia menunggu di samping karakter dan menyebut yang sedang dikerjakannya, misalnya *thinks* atau *writes drawing.svg*. Begitu ia menulis sesuatu, muncul penunjuk lain, masing-masing dengan warna lembut dan nama yang sedang dikerjakannya: bagian di panggung, gerakan atau tulang di daftar, baris di garis waktu. Bagian yang baru atau berubah digambar di sana, garis luarnya dulu lalu warnanya, kunci dipasang satu per satu, dan pose yang berubah bergerak ke tempat barunya. Di *Draw* sama saja di kanvasnya, dan bentuk yang banyak sekaligus datang per kelompok.

- Hanya yang benar-benar ditulis atau dilihat agent yang ditampilkan. Bagian-bagiannya digambar sesudah filenya ditulis, paling lama tiga detik, karena editor tidak melihatnya lebih awal.
- File langsung berlaku. Tekan apa pun di panggung, di daftar, di garis waktu, atau di antara angkanya, dan keadaan yang sebenarnya langsung tampil.
- Tanda biru yang tertinggal menunjukkan apa yang berubah. Warna penunjuknya tidak punya arti.
- *Agent at work* di bawah tanda mata di kanan atas panggung mematikannya, dan editor mengingat itu. Bila sistem Anda diatur untuk lebih sedikit gerakan, ia mati sampai Anda menyalakannya. Di Linux, editor hanya menemukan pengaturan itu bila tertulis di `settings.ini` milik GTK.

**Gambar.** Jatuhkan ke jendelanya, tempelkan, atau tekan gambar kecil di bawah kolom tulisan. "Saya mau membuat karakter ini" dengan sebuah sketsa juga bisa di layar awal. Satu pesan bisa membawa sampai empat gambar. Yang dibaca PNG, JPEG, dan WebP; simpan dulu foto HEIC sebagai JPEG.

- Gambarnya dikecilkan sampai paling besar 1.568 px dan ditulis ulang, jadi tidak ada yang ikut dari kamera, misalnya lokasinya. Tekan gambarnya untuk melihat persis apa yang didapat agent. Gambarnya tidak ditaruh di folder karakter.
- Hasilnya adalah karakter baru menurut gambar itu, dengan gaya Bonekit. Warna, proporsi, dan ciri-cirinya dipertahankan, goresan pena Anda tidak. Yang tidak jelas di gambar ditebak.
- Ini tidak mengubah gambar jadi menjadi karakter. Untuk itu dibutuhkan SVG dengan bagian bernama, lihat [Aturan drawing.svg](#aturan-drawingsvg).
- Karakter milik orang lain tetap milik orang itu, juga bila agent menggambarnya ulang.

**Film.** Jatuhkan film `.mp4` atau `.mov`, atau tekan gambar film di sebelahnya, lalu tulis misalnya "Saya mau rubah saya bergerak seperti ini, beri nama twirl". Filmnya tampil sebagai pita.

![Film dengan bagian yang ikut dikirim](../media/editor-film.webp)

- Tarik kedua pegangan oranye ke awal dan akhir gerakannya, paling jauh sepuluh detik. Di antaranya, seluruh bagian itu bisa digeser.
- *See what goes out* menampilkan apa yang didapat agent: 16 saat di satu lembar, masing-masing dengan detiknya, dipotong oleh [`bonekit look`](#melihat-film). Filmnya sendiri tetap di komputer Anda. Selama obrolan berlangsung, agent bisa meminta `bonekit` menampilkan saat lain dari film yang sama.
- Ini ditiru dengan melihat: urutan pose, waktunya, bobotnya. Bukan salinan persis, dan jari, wajah, serta yang tertutup badan hilang. [Yang paling cocok](#melihat-film) adalah film dari samping dengan satu tokoh dan kamera diam.
- Hasilnya menjadi gerakan sendiri, kecuali Anda menyebut gerakan milik game, misalnya lompatan. Lihat [Gerakan dari film](#gerakan-dari-film).

Perubahan Anda yang belum disimpan ikut tersimpan saat Anda mengirim, karena agent membaca filenya dan bukan jendelanya. Undo juga membatalkan perubahan dari agent, satu langkah untuk gambarnya dan satu untuk `character.toml`; *Take back* mengembalikan keduanya sekaligus.

Anda bisa terus mengubah dan menyimpan sendiri selagi agent bekerja. Bila agent lalu menulis file dari salinan lama, yang sudah Anda simpan tetap ada: editor mengembalikannya ke file, dan chat menyebut namanya. Yang berlaku adalah yang terakhir Anda simpan, juga bila sesuatu sudah Anda hapus lagi. Gerakan yang namanya juga dipakai agent mendapat nomor, misalnya `nod_2`. Bila Anda dan agent mengubah hal yang sama, atau dua hal yang tidak bisa berjalan bersama, editor bertanya: *Keep mine* untuk tetap memakai punya Anda, atau *Take the agent's* untuk memakai yang dari agent. Pertanyaannya menyebut apa yang dimaksud, dan semua perubahan lain dari Anda maupun agent tetap ada, apa pun jawabannya. Bila editor ditutup sebelum Anda menjawab, saat dibuka lagi yang tampil adalah punya Anda, belum disimpan, dan file berisi versi yang lain.

Bila karakter yang sama terbuka di jendela kedua editor, yang Anda simpan di sana menunggu selama agent bekerja di jendela pertama. Baris di atas mengatakannya, dan perubahannya tersimpan sendiri begitu agent selesai dan pertanyaan di jendela pertama, bila ada, sudah Anda jawab. Perubahan itu digabung dengan hasil kerja agent, dan bila keduanya mengubah hal yang sama, jendela kedua bertanya. Sampai saat itu agent di jendela kedua tidak menerima pesan, dan *Build for the game* juga menunggu. Bila jendela itu Anda tutup, perubahannya muncul lagi saat karakternya dibuka berikutnya. Kedua jendela memerlukan versi editor ini, jadi tutup jendela yang sudah terbuka sebelum pembaruan. Ini tidak berlaku untuk agent yang Anda jalankan sendiri di terminal: tidak ada jendela yang tahu bahwa ia sedang bekerja, jadi periksa dulu apa yang diubahnya sebelum Anda melanjutkan.

Yang Anda simpan di antara dua pesan bisa hilang karena pesan berikutnya, sebab mungkin memang itu yang Anda minta. Chat lalu menyebut apa yang hilang, dan Undo mengembalikannya.

**Dalam bahasa Anda.** Tulislah dengan bahasa apa pun, dan agent menjawab dalam bahasa Anda. Yang tidak ada di huruf editor, misalnya emoji, huruf Jepang, atau Hindi, diambil dari font sistem Anda; bila sistem juga tidak punya, tampil sebuah kotak. Di Linux ini membutuhkan fontconfig, yang ada di hampir setiap desktop; tanpa itu editor tetap bekerja dan menampilkan kotak. Bahasa Arab dan Ibrani hanya bisa dibaca kata demi kata: hurufnya benar, tetapi kata-kata dalam satu kalimat berurutan dari kiri ke kanan, jadi terbalik.

**Yang boleh dilakukan agent.** Bila ia bertanya, editor menjawab untuk Anda:

| Agent ingin | Editor |
|---|---|
| Memakai alat Bonekit, membaca di folder karakter, atau mengubah `drawing.svg` atau `character.toml` | Mengizinkan |
| Mengubah sesuatu di luar folder, atau menjalankan perintah | Menolak, dan mengatakannya. Lewat perisai di bawah kolom tulisan, Anda bisa memilih untuk ditanya setiap kali ada perintah |
| Memulai karakter lain, atau menulis file karakter di folder yang lebih dalam | Menolak, dan mengatakannya. Agent diminta hanya mengerjakan karakter yang sedang terbuka |
| Yang lain | Bertanya kepada Anda |

Bila di folder karakter yang terbuka tetap ada karakter lain, atau yang baru muncul di sebelahnya, obrolan dan baris di kanan atas menyebut foldernya. Karakter baru dimulai di layar awal.

Tidak semua agent bertanya sebelum melakukan sesuatu. Claude Code, opencode, dan Codex dijalankan sedemikian rupa sehingga mereka bertanya sebelum mengubah sesuatu dan tidak punya shell kecuali Anda mengizinkan perintah; tentang agent lain editor tidak mengetahuinya. Codex tetap tidak mendapat shell, karena ia tidak akan bertanya tentang setiap perintah, dan obrolannya mengatakan itu. Server MCP dari pengaturan Claude Code, Codex, dan opencode milik Anda tidak ikut ke obrolan ini, karena sebagian membaca file apa pun atau menjalankan program tanpa bertanya; pengaturan Anda tidak diubah, dan di tempat lain server itu tetap berjalan seperti biasa. Untuk itu Codex dan opencode sebelum versi 2 ditanya lebih dulu server apa saja yang ada. Tanpa jawaban tidak ada yang dijalankan: obrolannya mengatakan itu, pesan Anda tetap ada, dan *Try again* bertanya sekali lagi. Di komputer yang lambat, pertama kali itu bisa lama, sampai dua menit. Adaptor `codex-acp` sebelum versi 1.0, misalnya `@zed-industries/codex-acp` yang sudah ditinggalkan pembuatnya, tidak mengenal pertanyaan itu dan tidak dijalankan; pasanglah Codex itu sendiri sebagai gantinya. Ada satu pengecualian: bila kebijakan (`policies`) di pengaturan opencode Anda mengizinkan sebuah server, atau opencode sebelum versi 2 tidak menyebut namanya dalam jawabannya, server itu ikut, dan opencode bertanya setiap kali sebelum memakainya. Pada agent lain, anggaplah server Anda ikut. Bila perubahan dari Codex tidak berhasil, langkahnya mengatakan sebabnya. Ia berjalan di komputer Anda dengan hak Anda, persis seperti di terminal. Aturan ini bukan pagar. Pengaturan agent yang ada di folder karakter diabaikan untuk Claude Code, opencode, dan Codex; untuk agent lain, periksalah dulu folder yang Anda dapat dari orang lain sebelum menjalankan agent di dalamnya.

**Ke mana kata-kata Anda pergi.** Dengan agent Anda sendiri, ke pembuatnya: kata-kata Anda, gambar Anda, saat-saat yang dipotong dari film Anda, dan file karakter ini. Bonekit sendiri tidak mengirim apa pun dan tidak menerima apa pun darinya. Dengan Bonekit AI, [jalannya lain](#bonekit-ai). Biaya sebuah pesan ditampilkan bila agent menyebutnya; sesudah melanjutkan obrolan lama, yang pertama kali tampil adalah jumlah seluruhnya. 

**Di hari lain.** Saat karakter dibuka lagi, *Go on with the earlier conversation* membawa kembali yang pernah dikatakan, dan agent masih mengetahuinya. Tanda jam di atas panel memuat juga percakapan dengan agent Anda yang lain. Yang menyimpan obrolannya adalah agent, beserta gambar Anda; editor hanya mengingat obrolan mana milik karakter mana. Film tidak disimpan. Pesan baru tanpa menekannya memulai obrolan baru. Bila agent tidak bisa melanjutkan, karena Anda belum masuk ke akunnya atau sambungannya putus, obrolannya tetap tersimpan: *Try again* melanjutkannya nanti. Obrolan itu baru dilupakan bila agent menjawab bahwa ia tidak menyimpannya lagi. Bila agent mengatakan bahwa percakapan sudah panjang, dan setengah jam tidak ada yang berkata apa-apa di dalamnya, pesan Anda berikutnya memulai percakapan baru, karena kalau tidak, agent mengirim semuanya lagi dengan harga penuh. Agent mendapat ringkasan pendek: kata-kata terbaru Anda utuh dan yang lebih lama dipendekkan, apa yang sedang terlihat dan bahwa ada gambar atau film yang ikut, serta kata-kata terakhir dari setiap jawaban. Agent yang tidak mengatakan seberapa panjang percakapannya, seperti Claude Code atau Codex, selalu melanjutkan yang lama. Kedua file dibacanya seperti keadaannya sekarang. Obrolan memberi tahu hal itu, dan sesudahnya *Go on with the earlier conversation* membawa kembali percakapan yang baru.

**Model.** Sebagian agent menawarkan beberapa. Tekan nama di bawah kolom tulisan, lalu *Model*. Editor mengingat pilihan Anda untuk setiap agent. Untuk mengubah gerakan, model yang lebih kecil sering kali cukup.

### Bonekit AI

Agent untuk orang yang tidak punya agent sendiri. Dibayar dengan kredit dan perlu akun. Bila Anda punya agent, Anda tidak memerlukan ini: semua yang di atas bekerja dengan cara yang sama dengan agent Anda, gratis.

1. Tekan nama di bawah kolom tulisan dan pilih *Bonekit AI*, atau tekan *Use Bonekit AI* bila belum ada agent. Lalu masuk. Browser Anda membuka halaman yang meminta alamat email dan menampilkan sebuah kode; kodenya harus sama dengan yang ditampilkan editor.
2. Pilih model. Baris di bawah kolom tulisan menyebut kira-kira berapa biaya pesan Anda, dan paling banyak berapa. Kredit bebas sebanyak itu dibutuhkan untuk memulai.
3. Kirim pesannya. Pertama kali, editor mengunduh agentnya, lebih dari 100 MB. Tidak ada yang perlu dipasang.

- **Yang Anda bayar** adalah yang terpakai, tidak pernah lebih dari jumlah terbanyak yang ditampilkan. Run yang Anda hentikan, atau yang gagal, dibayar sebanyak yang sudah terpakai.
- **Yang boleh dilakukannya.** Ia bekerja di folder karakter ini, dengan alat Bonekit serta file `drawing.svg` dan `character.toml`. Ia tidak punya shell dan tidak membuka halaman web. Di macOS sistemnya juga menahannya; di Linux dan Windows hanya agent dan editornya.
- **Ke mana kata-kata Anda pergi.** Kata-kata Anda, gambar Anda, saat-saat yang dipotong dari film Anda, dan file karakternya melewati server Bonekit menuju perusahaan yang menjalankan modelnya. Server tidak menyimpannya. Yang disimpan adalah keterangan tentang setiap run, misalnya kapan, modelnya, ukurannya, dan biayanya. [Halaman privasi](https://bonekit.com/id/bonekit-ai/privacy/) menyebut semuanya, beserta perusahaannya.
- **Akun Anda,** kredit, biaya run yang lalu, dan tombol keluar ada di *Settings*, *Bonekit AI*. *Buy credits* di sana membuka halaman akun Anda di browser, begitu juga tombol yang sama di tempat kredit Anda tidak cukup. Kredit yang Anda beli muncul sendiri di editor. Harganya ada di [bonekit.com/pricing](https://bonekit.com/id/pricing/).

### Bekerja dengan agent lain

![Yang diubah program lain, ditandai biru](../media/editor-agent.webp)

Anda juga bisa bekerja dengan agent yang berjalan di tempat lain, di terminal atau di aplikasi.

**Tunjuk sesuatu.** Tekan **Copy for agent**, atau Shift+Cmd+C di Mac dan Ctrl+Shift+C di sistem lain. Satu baris tentang yang sedang dilihat dan dipegang masuk ke papan klip. Tempelkan di obrolan agent mana pun, lalu katakan apa yang Anda mau:

```
hero, [attack] at 0.22 s, bone an_l: -62 degrees, character.toml line 214
```

Di **Pose**, baris itu menyebut klip, detik, dan anggota badan atau wajah yang Anda pilih, beserta nilainya. Di **Joints** disebut titik yang dipilih dan letaknya di gambar, di **Watch** klip dan detiknya. Disebut juga bila sesuatu hanya bawaan, dan bila perubahan Anda belum disimpan, karena agent membaca filenya dan bukan jendelanya.

**Lihat hasilnya.** Yang diubah program lain ditandai biru: cincin di bagian dan titik, bulatan di baris garis waktu dan di klip sebelah kiri. Sebuah kartu di obrolan menyebut semuanya. Tandanya tetap ada selama Anda berpindah klip dan mode, dan hilang begitu Anda menekan sesuatu di panggung, di garis waktu, atau di antara angkanya. Beberapa perubahan berturut-turut dihitung satu.

Perubahan dari luar adalah satu langkah yang bisa dibatalkan. Editor tidak menyimpan perubahan Anda dengan sendirinya, jadi simpanlah sebelum meminta agent di luar editor melanjutkan.

### Yang tetap di file teks

Menambah tulang dan bagian, titik-titik mata, angka-angka gelombang, `.show`, efek, dan semua yang lain masih ditulis di `character.toml`. Tulis di penyunting teks mana pun, lalu simpan: panggungnya langsung menampilkannya.

## Aturan drawing.svg

- Agent menulis gambarnya bagian demi bagian sejak awal: pertama siluet semua part, disimpan, lalu rincian dua atau tiga part setiap kali. Yang merencanakan atau menulis semuanya dalam satu jawaban mencapai batas jawaban itu, dan gambarnya terputus dan hilang.
- Setiap grup atau bentuk yang id-nya disebut di `[parts]` adalah satu **part**. Letaknya bebas: boleh di dalam layer, artboard, atau frame, dan ukuran serta geseran di sekelilingnya ikut dihitung. Id harus unik di seluruh file, termasuk id gradient dan clipPath. Nama yang tampil di Inkscape dan Affinity juga dikenali sebagai id. Urutan di file tidak berarti; urutan tumpuk diatur di `[parts]`.
- Garis luar: beri `data-line="7"` (tebal) pada `<g>` itu, dan beri **tepat satu** path siluet dengan id berakhiran `_s` (misalnya `lengan_s`). Garis luar dibuat otomatis dari siluet. Part tanpa `data-line` tidak punya garis luar. Program yang tidak bisa menulis `data-line` memakai `line = 7` di `[parts]`.
- Lengan dan kaki digambar **lurus ke bawah**. Ekor, kuncir, pita digambar **lurus**. Tulang yang membengkokkannya. Senjata di tangan digambar lurus ke bawah dari telapak tangan, searah lengan.
- Kaki dan lengan jauh tidak perlu digambar: pakai gambar dekat dengan `shift` dan `tint`.
- Bayangan dan motif dipotong dengan siluet: `<clipPath id="x_c"><use href="#x_s"/></clipPath>` lalu `<g clip-path="url(#x_c)">`. clipPath boleh di dalam part-nya.
- **Yang akan diteruskan orang dengan tangan** di [Draw](#menggambar-di-editor) ditulis dengan cara biasa: sudut bulat sebagai `rx` pada `<rect>` dan sebagai path hanya bila sudutnya berbeda-beda, garis putus-putus sebagai `stroke-dasharray` dengan dua panjang, gradient sebagai `<linearGradient>` atau `<radialGradient>` tersendiri untuk setiap bentuk, opacity pada bentuk atau grupnya.
- Didukung: `path` (semua perintah, juga yang memotong dirinya sendiri), `circle`, `ellipse`, `rect` termasuk sudut bulat, `polygon`, `polyline`, `line`, `use`, `g`, semua `transform` termasuk `matrix()`, `fill`, `fill-rule`, `stroke`, `stroke-linecap/linejoin/miterlimit`, `stroke-dasharray` dan `stroke-dashoffset`, opacity, `clipPath`, `linearGradient` dan `radialGradient` termasuk `gradientTransform` dan gradient yang menunjuk gradient lain. Semuanya boleh ditulis sebagai atribut, di `style="..."`, atau di `<style>` (pemilih tag, kelas, dan id). Warna: `#RRGGBB`, `rgb()`, atau nama warna.
- **Tulisan** dibuat dengan [`bonekit text`](#tulisan-di-dalam-gambar), atau dengan alat `text`, dan diubah dengannya juga: jangan menggambar huruf sendiri sebagai path, dan jangan mengubah atribut `data-` pada grup tulisan dengan tangan. `<text>` bergantung pada font di tiap komputer dan ditolak.
- Tidak didukung (build menolak dan menyebut barisnya): `<text>`, gambar bitmap, filter, mask, marker, mode campur, gradient berulang, dan titik fokus gradient. Ubah teks dan efek menjadi path dulu.
- Ditolak juga dengan nomor barisnya, karena tidak ada yang bisa dibuat darinya: angka yang begitu besar sampai sebuah bentuk terletak lebih dari satu miliar satuan jauhnya, `<use>` yang menampilkan dirinya sendiri, grup yang bertumpuk lebih dari 128 lapis, dan salinan dari salinan yang jumlahnya lebih dari 100.000 elemen.
- Yang disembunyikan (`display: none`) tidak digambar. Kecuali part itu sendiri atau layernya: part yang disembunyikan selagi menggambar tetap dibangun.
- Part debu (`dust`) dipakai sebagai gambar kecil. `data-box="x y lebar tinggi"` padanya menetapkan bingkai gambar itu; tanpa itu, seperti pada gambar dari Figma dan Affinity, bingkainya adalah luas yang ditutupi part tersebut. Part ini tidak boleh memakai gradient, clipPath, `<use>`, atau kelas.

### Dari program gambar

| Program | Cara menyimpan |
|---|---|
| Inkscape | Simpan sebagai *Inkscape SVG*. Nama layer atau objek di panel Layers and Objects adalah nama part-nya. *Plain SVG* hanya menyimpan id, yang diatur di Object Properties |
| Figma | Beri nama layer, pilih frame-nya, Export sebagai SVG, dan nyalakan *Include "id" attribute* di menu titik tiga. Garis (stroke) pakai posisi *Center*; *Inside* dan *Outside* diekspor sebagai mask, yang ditolak |
| Affinity Designer | Export sebagai SVG. Nama layer menjadi nama part |

Siluetnya tetap perlu nama berakhiran `_s`. Contoh dari ketiganya ada di `tests/drawings/`. File Inkscape dan Figma di sana hasil ekspor sungguhan; file Affinity baru tiruan dari bentuk ekspornya.

## Isi character.toml

Format [TOML](https://toml.io/en/v1.0.0). `#` untuk komentar. Titik ditulis `[x, y]` dan memakai koordinat drawing.svg (x ke kanan, y ke bawah). Nama yang memuat titik ditulis dalam tanda kutip: `"hips.pos" = [0, 4]`. Satu bagian, misalnya `[legs]`, hanya boleh muncul sekali.

`[character]`
| Nama | Isi |
|---|---|
| `kind` | `"game"` bila tidak ditulis, atau `"mascot"` untuk [maskot](#maskot), yang membutuhkan lebih sedikit dari isi di bawah |
| `body` wajib | `"two_legs"`, `"four_legs"`, atau `"own"` untuk [kerangka sendiri](#kerangka-sendiri) |
| `origin` wajib | titik di tanah tepat di bawah tokoh |
| `collision` wajib | lebar dan tinggi kotak tabrakan |
| `shadow` wajib | setengah lebar dan setengah tinggi bayangan |
| `size` | ukuran di game, bawaan 1.0. Tulis ukuran yang benar-benar dipakai: di bawah 0.6, tepi dibuat lebih lebar supaya tetap halus saat kecil |
| `jump_speed` | bawaan 1000 |
| `gravity` | bawaan 1.0; 2 = jatuh dua kali lebih kuat. Untuk lompatan setinggi `h` px selama `t` detik: `gravity` = 8h / t² / 2380, lalu `jump_speed` = √(4300 x gravity x h) |
| `contour` | tebal tambahan garis luar di siluet seluruh badan saja, seperti gaya stiker. Garis di antara part tetap setebal `data-line` |
| `ink` | warna garis luar, misalnya `"#2B1026"` |
| `dust` | nama part debu untuk mendarat, lari, dan mengerem |

`[bones]`: `nama = ["induk", [x, y]]`. Titik = sendinya. Induk ditulis lebih dulu. `root` berinduk `""` dan titiknya sama dengan `origin`. Tulang wajib:
- dua kaki: `root hips chest neck head an_u an_l an_h af_u af_l af_h` (a = lengan; n = dekat, f = jauh; u/l/h = bahu/siku/pergelangan)
- empat kaki: `root hips spine chest ribs neck head` (`ribs` di titik yang sama dengan `chest`)
- ditambah tiga tulang untuk tiap kaki (pangkal paha, lutut, mata kaki). Beri lutut sedikit tekukan ke depan; kaki depan empat kaki menekuk ke belakang.
- kerangka sendiri: `root` dan satu tulang di atasnya, lihat [di bawah](#kerangka-sendiri)

`[legs]`: `ln = { bones = ["ln_u", "ln_l", "ln_f"], ball = [x, y] }`. `ball` = titik tumpu telapak di tanah. Nama kaki tetap: dua kaki `ln lf`; empat kaki `hn hf fn ff` (h belakang, f depan, lalu n dekat, f jauh). Opsional, langkah jalan: `phase lift roll toe heel bend`; langkah lari: `run_phase run_lift run_roll run_toe run_heel` (arti tiap nama ada di komentar `crates/core/src/body/*.toml`). Telapak berputar pada `ball`, jadi jari yang jauh di depan `ball` masuk tanah saat tumit naik. Telapak besar: kecilkan `roll` dan `run_roll` (bawaan dua kaki 44 dan 82; Gupala 20 dan 38).

`[chains]` (opsional): benda yang berayun, misalnya rambut, ekor, pita, lampu. `kuncir = { bones = [...], tip = [x, y], stiffness = 120, damping = 8, drag = 0.4, limit = 0.4 }`. Stiffness kecil = lemas, drag besar = lebih tertinggal, limit = tekukan terbanyak per tulang (radian). Nama chain tidak boleh sama dengan nama tulang.

`[parts]`: urutan tulis = urutan gambar, **dari belakang ke depan**. Pilih salah satu:
- kaku: `topi = { bone = "head" }`
- melengkung sepanjang tulang: `kuncir = { bones = [...], tip = [x, y], blend = 30 }`
- tegak, menekuk di ketinggian tertentu: `kaki = { bones = [a, b, c], bends = [y_lutut, y_mata_kaki], blend = [18, 9] }`

Tekukan lebih dari sekitar 130 derajat melipat gambar ke dirinya sendiri. Jauhkan gelang, retakan, dan bayangan dari ketinggian `bends`.

Tambahan: `art` (id gambar bila beda nama part), `line` (tebal garis luar, menggantikan `data-line`; 0 = tanpa garis), `shift = [x, y]`, `tint = [merah, hijau, biru, alpha]` (masing-masing 0 sampai 1, keempatnya wajib), dan `line_under = "part_lain"` agar garis luarnya masuk ke bawah part lain sehingga keduanya menyatu tanpa garis di sambungan.

`loose = true` berarti sebuah part memang boleh meninggalkan tubuh, misalnya senjata yang dilempar atau api yang melesat: `tombak = { bone = "tombak", loose = true }`. `bonekit check` lalu tidak memberi petunjuk saat part itu terlepas, di klip mana pun. Di game tidak ada yang berubah. Beri part seperti ini tulang sendiri, karena yang lain di tulangnya juga tidak diperiksa.

`[face]`, `[eyes]`, `[face_parts]` (opsional): mulai dari milik karakter contoh, misalnya Jalak atau Kirana, lalu ganti titiknya.

Setelan `[face]`:

| Nama | Isi |
|---|---|
| `bone` wajib | tulang yang membawa wajah |
| `after` wajib | nama part tempat wajah digambar di atasnya |
| `eye_travel` | sejauh apa iris bergeser saat melirik, bawaan `[13, 11]` |
| `mouth_open`, `mouth_closed` | bagian wajah yang tampil saat `mouth` di atas 0, dan yang tampil saat 0 |

Setelan satu mata di `[eyes]`. Setiap gambar adalah id sebuah grup; urutan di sini dari belakang ke depan:

| Nama | Isi |
|---|---|
| `eye` wajib | gambar putih mata. Setiap mata perlu gambar **sendiri**, digambar di tempatnya: gambar ini tidak dipindah |
| `at` wajib | pusat mata |
| `iris`, `pupil`, `glint` wajib | gambar iris, pupil, dan kilau di dalamnya. Boleh dipakai bersama kedua mata |
| `iris_at` wajib | posisi iris di mata ini |
| `iris_pivot` wajib | pusat iris di gambarnya |
| `lid_low`, `lid` wajib | gambar kelopak bawah dan atas. Boleh dipakai bersama kedua mata |
| `lid_at` wajib | tengah tepi bawah kelopak atas di gambarnya |
| `drop` | jarak turun kelopak sampai mata tertutup, bawaan 70 |
| `brow` wajib | gambar alis. Setiap mata perlu gambar **sendiri**, digambar di tempatnya |
| `brow_at` wajib | titik putar alis |
| `width` | lebar iris dan kelopak dibanding gambarnya, bawaan 1 |
| `depth`, `brow_depth` | geseran mata dan alis saat wajah menoleh, bawaan `[0, 0]` |
| `turn` | seberapa mata melebar atau menyempit saat wajah menoleh, bawaan 0 |
| `tilt` | seberapa alis berputar saat mengernyit atau terangkat, bawaan 0 |

Satu bagian di `[face_parts]` adalah gambar dengan nama yang sama, dengan `at` (wajib) dan `depth`.

- Bentuk **pertama** di gambar mata menjadi topeng iris dan kelopak, jadi harus bentuk mata terluar.
- `lid_at` dan `iris_pivot` adalah titik di gambar kelopak dan gambar iris, bukan di mata yang bersangkutan. Bila kedua mata memakai gambar itu bersama, mata jauh mengulang titik mata dekat.
- `depth` = geseran (px) saat menoleh. Hidung besar, pipi kecil.
- Urutan tulis di `[face_parts]` = urutan gambar, dari belakang ke depan. Semuanya di atas mata dan alis.

`[rest]` (opsional): keadaan diam. Sudut rantai, satu angka per tulang: `kuncir = [18, -16, -24, -22]`. Sudut satu tulang: `senjata = 40`, dipakai semua klip berulang yang tidak menulis tulang itu. Part yang biasanya tersembunyi: `"tongkat.show" = 0`.

`[effects]` (opsional): gambar yang muncul bergantian, misalnya tebasan. `tebas = { frames = ["t1", "t2", "t3"], clips = ["attack"], at = [x, y], start = 0.17, step = 0.035, turn = [-8, 14], grow = [0.96, 1.04], loop = false }`.
- `frames` = id part di gambar, digambar langsung di tempatnya muncul. `at` = titik putarnya. `start` = detik dalam klip, `step` = lama tiap gambar, `turn` dan `grow` = putaran dan ukuran dari awal ke akhir.
- `clips` berisi nama klip sekali jalan, atau `"hit"` untuk ledakan kecil yang muncul di titik kena saat pukulan mengenai sesuatu. Untuk `"hit"`, `at` dipindah ke titik kena itu.
- Gambarnya mengikuti tempat berdiri dan arah hadap tokoh, tidak mengikuti tulang. Urutan kerja: selesaikan posenya, lihat dengan `bonekit look hero --clip attack --joints -o attack.png`, baca letak senjata atau mulutnya di sana, baru gambar efeknya.
- Id di `frames` boleh diulang, misalnya untuk gelombang yang muncul dua kali.

### Kerangka sendiri

Dengan `body = "own"` Anda yang menentukan tulangnya: burung, ular, laba-laba, hantu. Yang wajib hanya dua:

- `root`, tulang pertama, di titik yang sama dengan `origin`.
- Satu tulang dengan induk `"root"`. Yang pertama adalah **batang tubuh**: ia membawa semua yang lain, dan pose bawaan mencondongkan serta mendorongnya.

Selebihnya bebas, begitu juga semua nama lainnya. `[legs]` boleh berisi berapa pun kaki dengan nama apa pun, atau tidak ada sama sekali:

```toml
[character]
body = "own"

[bones]
root = ["", [300, 700]]
body = ["root", [290, 590]]        # batang tubuh
head = ["body", [340, 440]]
wing = ["body", [262, 456]]
n_u = ["body", [282, 596]]         # satu kaki adalah tiga tulang, masing-masing menggantung di tulang sebelumnya
n_l = ["n_u", [274, 634]]
n_f = ["n_l", [281, 676]]

[legs]
near = { bones = ["n_u", "n_l", "n_f"], ball = [306, 698], bend = 1.0 }
```

**Yang bergerak sendiri.** Semua klip sudah ada sejak awal, dalam pose umum yang cocok untuk bentuk apa pun (`crates/core/src/body/own.toml`): badan bernapas, naik turun saat berjalan, memipih sebelum melompat dan saat mendarat, melempar diri ke depan untuk memukul, tersentak, rebah memipih, lalu mengembang lagi. Tulang bernama `head` ikut mengangguk. Kaki melangkah seperti biasa, setiap kaki kedua terlambat setengah siklus menurut urutan di `[legs]`: dua kaki berjalan, empat kaki berderap, enam kaki bergerak tiga-tiga. Isi `phase` dan `run_phase` untuk irama lain. Tanpa kaki, badan meluncur, dan `stride`, `cycle`, serta `duty` hanya menentukan kecepatannya.

**Yang Anda tulis.** Apa pun yang hanya dimiliki makhluk itu, di klip yang sama: sayap yang mengepak di `[rise]`, `[top]`, dan `[fall]`, leher yang mengayun di `[walk]`. Atau biarkan menggantung di `[chains]`. Jarak untuk batang tubuh mengikuti tinggi `collision`, jadi pastikan ukurannya pas.

- `bend = 1.0` membuat lutut menekuk ke belakang, seperti burung. Tanpa itu, lutut menekuk ke depan.
- Batang tubuh yang tergeletak di tanah tidak boleh condong: tulis `coil = 0.0` di setiap klip, seperti Naga.
- Untuk klip pendek yang cepat berulang, misalnya kepakan sayap, beri `[rise]`, `[top]`, dan `[fall]` `length` sekitar 0.3.

Karena tidak ada daftar tulang untuk dicocokkan, build memeriksa bagaimana tulang saling menggantung: tulang kaki atau rantai yang tidak berurutan, dua sendi di satu titik, tulang yang tidak menggantung di mana pun, kaki yang bernama sama dengan tulang, dan kerangka tanpa batang tubuh, semuanya disebut beserta barisnya.

Contoh: `jalak`, burung dengan sayap, ekor, dan jambul, dan `naga`, ular tanpa kaki.

### Menghadap kiri

Saat berbalik, gambar ditampilkan seperti di cermin. Untuk kebanyakan tokoh itu cukup, dan tidak ada yang perlu ditulis. Tetapi bekas luka lalu pindah pipi, pedang pindah tangan, dan huruf di baju terbaca terbalik. `[facing_left]` (boleh tidak ada) menyebut apa yang harus tetap di sisinya. Setiap baris adalah pasangan yang bertukar peran selama tokoh menghadap kiri:

```toml
[facing_left]
an_u = "af_u"            # tulang: masing-masing melakukan gerak pasangannya
an_l = "af_l"
an_h = "af_h"
staff = "staff_far"      # part: staff_far digambar menggantikan staff
letter = "letter_left"
badge = ""               # part tanpa pasangan: disembunyikan
```

- **Detail di satu sisi**, misalnya bekas luka atau plester: gambar sekali lagi di tempat yang terlihat dari sisi lain, sebagai part atau bagian wajah tersendiri, lalu pasangkan. Pasangkan dengan `""` bila tidak terlihat dari sana.
- **Huruf**: gambar yang kedua dengan tulisan cermin. Cermin saat berbalik meluruskannya lagi.
- **Senjata di satu tangan**: pasangkan ketiga tulang lengan, supaya lengan jauh yang memukul. Beri senjata tulang kedua di tangan jauh (`staff_far = ["af_h", [x, y]]`) dan part kedua di tulang itu, yang boleh memakai gambar yang sama lewat `art`, lalu pasangkan keduanya. Bila tulang dan part bernama sama, satu baris berlaku untuk keduanya.
- Part kedua tampil setiap kali part pertama seharusnya tampil. `"staff.show"` di sebuah klip mengatur keduanya, dan part kedua tidak punya `.show` sendiri.
- Tulang kaki tidak bisa dipasangkan, karena kaki melangkah sendiri. Area pukulan, efek, dan bagian badan lain tetap dicerminkan seperti biasa.
- Setiap part yang berpasangan menjadi mesh tersendiri, jadi pasangkan hanya yang terlihat.

Contoh: Kirana memegang tongkat di tangan kanan dan memakai plester di pipi kanan, ke mana pun ia berjalan.

### Klip gerak

Dua jenis. Semua sudah punya isi bawaan di `crates/core/src/body/<jenis>.toml`; **tulis hanya saluran yang ingin diganti**, di bagian bernama sama.

| Klip berulang | Kapan |
|---|---|
| `[idle]` | diam |
| `[walk]` `[run]` | jalan dan lari; dicampur halus menurut kecepatan |
| `[brake]` | dicampurkan saat mengerem atau berbalik ketika kencang |
| `[crouch]` `[rise]` `[top]` `[fall]` `[land]` | ancang-ancang lompat, naik, puncak, turun, mendarat |

Panjang klip berulang: `[idle]` 5 detik, `[crouch]` 0.22 dan `[land]` 0.8 (empat kaki 0.2 dan 0.75), yang lain 1. Bisa diubah dengan `length`, tetapi saluran bawaan yang kuncinya lewat dari panjang baru harus ditulis ulang; untuk masing-masing, build memberi baris yang pas. Panjang `[walk]` dan `[run]` selalu `cycle` x `loops` (`loops` bawaan 4), `length` diabaikan di sana.

| Klip sekali jalan | Kapan | Detik, dua dan empat kaki |
|---|---|---|
| `[attack]` | serang saat berdiri, jalan, dan lari | 0.5 dan 0.58 |
| `[attack_run]` | opsional; bila ditulis, dipakai saat lari | 0.5 |
| `[attack_air]` | serang di udara | 0.46 |
| `[attack2]` `[attack3]` ... | boleh tidak ada; pukulan berikutnya dalam [rangkaian](#serangan-beruntun) | 0.5 |
| `[block]` | menangkis; pose terakhirnya bertahan selama `block()` menyala | 0.16 |
| `[stun]` | pusing; berulang sampai waktunya habis, jadi akhirnya harus bertemu awalnya | 1.5 |
| `[hurt]` | kena | 0.5 |
| `[defeated]` | jatuh; pose terakhirnya bertahan sampai `revive()` | 1.15 dan 1.2 |
| `[get_up]` | bangun; pose pertamanya harus sama dengan pose terakhir `[defeated]` | 0.95 |
| `[clip.nama]` | klip buatan sendiri, dipanggil dengan `play(&"nama")` | 1 |
| `[state.nama]` | hanya untuk maskot dan benda bergambar: yang bertahan selama sesuatu benar, lihat [Keadaan yang bertahan](#keadaan-yang-bertahan) | 1 |

Klip sekali jalan hanya mengubah saluran yang ditulisnya; sisanya tetap mengikuti gerak di bawahnya. Saat tokoh jalan atau lari, kaki dan pinggul tetap melangkah (daftar `lower` di file jenis tubuh), jadi satu `[attack]` cukup untuk berdiri dan bergerak.

`[defeated]` dan `[get_up]` bawaan pas untuk badan ramping. Badan atau kepala besar tenggelam ke tanah: tulis ulang keduanya sebagai pasangan, dengan `hips.pos` y dan putaran `hips` yang lebih kecil (pose tergeletak bawaan dua kaki 92 dan 64; Gupala 52 dan 54). Dengan `body = "own"`, tokoh yang kalah memipih di tempatnya berdiri. Itu cocok untuk badan yang rendah dan bulat; bila kakinya atau lehernya panjang, tulis ulang pasangan ini dengan `fresh = true`, supaya ia terlipat atau roboh.

Pengaturan klip sekali jalan: `length` (detik), `fade_in`, `fade_out`, dan `fresh = true` untuk membuang semua isi bawaan. Khusus serangan: `active = [mulai, selesai]`, `hit = [x, y, lebar, tinggi]`, dan `combo = [mulai, selesai]` (lihat [Serangan beruntun](#serangan-beruntun)). Tanpa `hit`, area pukulan disesuaikan dengan kotak tabrakan.

Nama saluran:
- `<tulang>` derajat dari pose gambar, + = searah jarum jam. Lengan: negatif = ke depan, -180 = lurus ke atas. Badan: positif = condong ke depan.
Saluran yang namanya memuat titik ditulis dalam tanda kutip, misalnya `"hips.pos" = [0, 12]`.
- `<tulang>.pos` geseran px, `<tulang>.scale` ukuran, selalu dua angka, `[1, 1]` seperti digambar. Yang sering dipakai: `hips.pos` (badan turun = y positif) dan `root.scale` (gepeng dan memanjang).
- `<kaki>.foot` geseran telapak dari tempat berdirinya (y negatif = terangkat). Ia dihitung dari tanah dan tidak mengikuti `root.pos`: bila klip buatan sendiri mengangkat badan dari tanah, angkat kedua telapak sebanyak itu atau lebih, atau kakinya memanjang seperti egrang. `<kaki>.roll` putaran telapak (positif = tumit naik). `"<kaki>.scale" = [-1, 1]` memutar telapak dan lutut menghadap ke belakang, untuk kuda-kuda lebar. Perlu telapak sebagai part sendiri dengan pergelangan bulat.
- `<rantai>` satu angka per tulang.
- `<part>.show` 1 tampil, 0 sembunyi. Hanya di klip sekali jalan dan `[rest]`. Berlaku juga untuk `[face_parts]`, dan untuk mata beserta alisnya lewat nama di `[eyes]` (`"near.show" = 0`), misalnya untuk mata `><`.
- `<nama>.opacity`: seberapa banyak ia terlihat, 1 utuh, 0 tidak sama sekali, `0.5` separuh. Namanya boleh tulang, part, bagian di `[face_parts]`, atau mata, dan semua yang menumpang di atasnya ikut memudar: `"root.opacity"` adalah seluruh karakter beserta bayangannya, `"head.opacity"` kepala beserta wajahnya. Ia boleh ada di semua klip dan keadaan dan di `[rest]`, dengan kunci, easing, dan gelombang seperti angka lain: `"star.opacity" = [[0.0, 1], [0.2, 0]]`. Ia memudar sebagai satu gambar, jadi yang tertutup bentuk-bentuknya tidak tembus. Sesudah klip sekali jalan ia kembali seperti semula, jadi yang harus tetap hilang ditulis di sebuah [keadaan](#keadaan-yang-bertahan), untuk maskot atau benda bergambar: `[state.gone]` dengan `fade = 0.6` dan `"root.opacity" = 0`. Di game, `[defeated]` mempertahankan pose terakhirnya, jadi juga yang dipudarkannya. `.show` berganti seketika, `.opacity` perlahan.
- Jarak di `character.toml` (`.pos`, `.foot`, `stride`, `lift`) dipakai apa adanya, dalam px gambar. Hanya angka bawaan di `crates/core/src/body/*.toml` yang disesuaikan dengan panjang kaki tokoh.
- wajah: `look` dua angka -1 sampai 1 (`[x, y]`), `lid` 0 buka 1 tutup, `lid_bend` 0 mengantuk 1 senang, `brow` -1 marah 1 heran, `mouth` 0..1, `pupil` sekitar 1.

Nilainya salah satu dari:
- tetap: `an_u = 44.0`; rantai: `kuncir = [30, 6, -10, -14]`
- kunci waktu: `head = [[0.0, 0.0], [0.15, -9.0, 0.5], [0.22, -12.0]]` yaitu `[detik, nilai, easing menuju kunci ini]`. Easing 0.3 sampai 0.5 = melesat lalu pelan (bagus untuk pukulan), di atas 1 = pelan lalu cepat, -1.8 = pelan di kedua ujung.
- gelombang: `{ base = 3.5, sin = [[besar, kali per klip, tunda]], cos = [...], breath = [[besar, tunda]], bump = [[besar, saat, lebar]] }`
- kedip: `lid = { keys = [[0.0, 0.1], [5.0, 0.1]], blink = [0.6, 2.1] }`

Untuk rantai, `besar`, `tunda`, `saat`, dan detik kunci boleh `[tulang pertama, tambahan per tulang]`, sehingga ujungnya menyusul belakangan. Di `[walk]` dan `[run]`, gelombang dihitung per siklus langkah (0.0 = kaki `ln` atau `hn` menyentuh tanah).

Kecepatan jalan dan lari dihitung dari klipnya: `stride / (duty x cycle) x size`. `stride` = jarak telapak selama menapak, `cycle` = detik per siklus, `duty` = bagian siklus saat satu kaki menapak. Di `[run]`, `duty` di bawah 0.5 membuat tokoh melayang di antara langkah. Telapak tidak meluncur pada kecepatan berapa pun, jadi angka ini aman diubah.

### Serangan

Urutan yang terbukti kuat, dengan `length` sekitar 0.6 detik:
1. 0.00 sampai 0.16 ancang-ancang: badan mundur dan berputar ke belakang (`hips.pos` x negatif, `chest` negatif), senjata terangkat tinggi di belakang.
2. 0.16 sampai 0.22 pukulan: semua saluran melesat dengan easing 0.35, kaki depan melangkah maju (`ln.foot` x sekitar 90), `root.scale` melebar.
3. 0.22 sampai 0.36 tahan pose akhir hampir diam. Di sinilah siluet terbaca.
4. Sisanya kembali ke sikap biasa dengan easing -1.8.

Mulai `active` saat senjata terlihat menyentuh (sekitar 0.20), lamanya 0.12. Saat itu tangan, kaki, atau senjata yang memukul harus sudah menjangkau ke dalam `hit`, tidak tinggal di badan. `hit` digambar di koordinat drawing.svg untuk tokoh menghadap kanan; otomatis dibalik saat menghadap kiri.

Senjata yang muncul hanya saat menyerang: buat tulangnya sebagai anak `an_h`, beri `"tongkat.show" = 0` di `[rest]`, lalu `"tongkat.show" = [[0.0, 0.0], [0.09, 0.0], [0.091, 1.0], [0.54, 1.0], [0.541, 0.0], [0.62, 0.0]]` di `[attack]`. Angka itu untuk klip 0.62 detik, jadi tulis juga `length = 0.62` di sana. Contoh: `staff` dan `staff_back` milik Kirana.

Senjata yang **selalu dipegang**: tulangnya juga anak `an_h`, tetapi klip bawaan menggerakkan lengan tanpa tahu ada senjata, sehingga senjata menembus tanah atau wajah. Beri tulang senjata saluran sendiri di SEMUA klip: `idle walk run brake crouch rise top fall land attack attack_air block stun hurt defeated get_up` dan klip sendiri. Di klip berulang yang tidak menulisnya, senjata memakai sudut `[rest]` (0 bila tidak ada); di klip sekali jalan, sudut dari klip di bawahnya.

Putaran dihitung lurus dari angka ke angka, jadi -95 dan 265 pose yang sama tetapi jalannya berlawanan. Bila senjata melintas di depan wajah saat berpindah klip, tambah atau kurangi 360 di semua klip dengan pose itu supaya lewat belakang. Contoh: `gada` milik Gupala.

Bila tangan atau cakar tertutup kepala saat memukul, buat salinan part itu sesudah `head` di `[parts]`, tampilkan hanya saat menyerang, dan sembunyikan yang asli. Contoh: `leg_strike` dan `front_near` milik Oren.

Mulut dan ekspresi khusus (meringis, lemas) dibuat sebagai `[face_parts]` tambahan yang disembunyikan di `[rest]` (`"nama.show" = 0`). Contoh: `mouth_ouch`.

### Serangan beruntun

Tulis pukulan sesudah yang pertama sebagai `[attack2]`, `[attack3]`, dan seterusnya, sebanyak yang Anda mau. Masing-masing ditulis seperti `[attack]`, dengan `length`, `active`, dan `hit` sendiri. Tidak ada pose bawaan untuknya, jadi tulis setiap saluran yang harus bergerak.

```toml
[attack2]
length = 0.5
active = [0.1, 0.22]
combo = [0.1, 0.45]
chest = [[0.0, 20.0], [0.15, -15.0, 0.4], [0.3, -13.0], [0.5, 0.0, -1.8]]
```

- `attack()` saat sebuah pukulan berjalan melanjutkan ke pukulan berikutnya, bila dipanggil di antara kedua detik di `combo`. Lebih awal atau lebih lambat dari itu hasilnya `false`. Tanpa `combo`, rentangnya dari awal `active` sampai klip habis. Letaknya di klip yang ditinggalkan, jadi `[attack]` menentukan kapan `[attack2]` boleh diminta.
- Pukulan yang sedang jalan selalu menyelesaikan bagian `active`-nya dulu. Sesudah itu pukulan berikutnya langsung mulai.
- Sesudah pukulan terakhir, sesudah jeda, dan sesudah apa pun yang memotong serangan, rangkaian mulai lagi dari `[attack]`. Serangan di udara tidak punya rangkaian. Saat lari, rangkaian mulai dari `[attack_run]` bila ada, lalu `[attack2]`.
- Mulai setiap pukulan dari pose tempat pukulan sebelumnya bertahan, supaya sambungannya tidak tersentak.
- Bagi game, setiap pukulan adalah serangan tersendiri dengan sinyalnya sendiri. `strike()` menyebut pukulan keberapa yang jalan, misalnya untuk membuat yang terakhir lebih kuat.

Contoh: Kirana menyapu ke bawah, menyapu balik ke atas, lalu menusuk.

### Tangkis dan pusing

Keduanya bawaan di setiap tokoh, dan bisa diubah seperti klip lain. Tokoh yang membawa senjata sebaiknya menulis ke mana senjatanya: lihat `[block]` milik Kirana dan Gupala, dan `[stun]` milik Gupala.

```
hero.block()          # tangkisan naik, sampai hero.block(false)
hero.stun(1.5)        # tidak bisa bertindak selama satu setengah detik
```

- Selama menangkis, `hurt(dorongan)` dari depan tidak menyakiti. Tokoh terdorong 0,3 dari `dorongan`, mengirim `blocked`, dan `hurt()` memberi `false`, jadi game tidak mengurangi nyawa. `dorongan` ke arah hadapnya datang dari belakang dan tetap menyakiti. Tanpa `dorongan`, tangkisan berlaku.
- Ia bisa berjalan sambil menangkis, tetapi tidak berlari. `attack()` keluar dari tangkisan, yang kembali sendiri bila masih ditahan. Di udara, tangkisan menunggu sampai di tanah.
- `stun()` saat sudah pusing tidak pernah memendekkan, hanya yang lebih lama yang berlaku. Bila kena pukul di tengahnya, sentakannya tampil dan waktunya tetap jalan.
- Tampilkan bintang di atas kepala dengan efek: `clips = ["stun"]` dan `loop = true`. Contoh: `daze` milik Kirana.

### Klip buatan sendiri

Tambahkan satu bagian di `character.toml`, bangun ulang, selesai. Tidak ada kode bersama yang diubah:

```toml
[clip.nod]
length = 0.8
head = [[0.0, 0.0], [0.2, 14.0, 0.5], [0.4, -4.0, -1.8], [0.6, 10.0, -1.8], [0.8, 0.0, -1.8]]
```

Dipanggil dengan `hero.play(&"nod")`. Contoh lengkap: `[clip.wave]` milik Kirana. Nama hanya huruf, angka, dan garis bawah.

Klip buatan sendiri tidak pernah mengenai sasaran, apa pun namanya: `active`, `hit`, dan `combo` tidak berpengaruh di dalamnya, dan `bonekit check` serta `bonekit build` mengatakannya. Yang harus mengenai ditulis sebagai `[attack]`, `[attack2]` dan seterusnya, `[attack_run]`, atau `[attack_air]`, dan dimainkan dengan `attack()`.

### Gerakan siap pakai

`bonekit move` menulis klip yang sudah jadi ke dalam `character.toml`, jadi lambaian atau anggukan tidak dimulai dari baris kosong:

```sh
bonekit move pip                                              # yang bisa dilakukan karakter ini, dan alasan untuk sisanya
bonekit move pip wave                                         # menulis [clip.wave]
bonekit move pip wave --arm left --size small --speed calm
```

| | |
|---|---|
| Berkata | `wave` melambai, `nod` mengangguk, `shake_head` menggeleng, `point` menunjuk |
| Merasa | `cheer` bersorak, `think` berpikir, `sad` sedih, `sleep` tidur, `surprised` kaget, `angry` marah, `laugh` tertawa, `sneeze` bersin, `dizzy` pusing |
| Bergerak | `pop_in` muncul, `wobble` bergoyang, `wrong` bergetar karena salah |

Setiap gerakan ditulis satu kali untuk semua, lalu dipaskan ke karakter Anda: ke sendinya, panjang lengannya, pose berdirinya, dan ukuran kepalanya, sehingga tidak ada tangan yang menutupi wajah. Yang tidak punya lengan melambai dengan sayap, kaki depan, kepala, atau seluruh badannya. Gerakan yang tidak bisa dilakukan badannya tidak ditawarkan: *think* butuh tangan kosong yang sampai ke dagu, *sleep* butuh mata yang bisa menutup, dan *angry*, *laugh*, *sneeze*, serta *dizzy* butuh wajah. Untuk komponen ada `wave`, `pop_in`, `wobble`, dan `wrong`.

- **Lengan dikenali dari nama tulangnya**: `lengan`, `tangan`, `sayap`, `arm`, `hand`, `wing`, `paw`, atau `flipper`, seperti `arm_l` atau `tangan_kiri`. Nama lain tidak ditebak. Kalau begitu hanya gerakan seluruh badan yang ditawarkan.
- **Tidak ada yang ditimpa.** Kalau `[clip.wave]` sudah ada, yang baru menjadi `[clip.wave_2]`.
- **Ini baru awalnya.** Yang ditulis adalah klip biasa. Lihat hasilnya, `bonekit look pip --clip wave --moments 12`, lalu ubah kuncinya sampai cocok dengan karakter ini: yang pemalu melambai kecil dan terlambat, yang berat melambai pelan.
- **Empat di antaranya menggambar mulut.** *Angry* mendapat mulut cemberut dan gigi terkatup, *laugh* mulut terbuka, *sneeze* mulut bulat dan semburan, *dizzy* bintang yang berputar di atas kepala, dan masing-masing mata yang cocok. Semuanya digambar ke dalam `drawing.svg` dengan garis dan ukuran wajah yang sudah ada, di tempat mulutnya, dan hanya terlihat di klip itu. Bagiannya bernama `mouth_frown`, `eyes_joy`, `dizzy_star_a`, dan seterusnya. Silakan gambar ulang dengan gaya Anda sendiri: gerakan berikutnya memakai yang sudah ada.
- **Letak wajahnya harus diketahui.** `[face]` dan `[eyes]` mengatakannya. Kalau wajahnya hanya digambar, nama bagiannya yang mengatakannya: `eyes`, atau `eye_l` dan `eye_r`, serta `mouth` atau `mulut`. Kalau tidak ada mulut, tulang bernama `mouth` menunjukkan tempatnya. Paruh membuka dan tidak digambari. Di editor tidak ada yang perlu diberi nama: [tekan wajahnya satu kali](#menambah-gerakan). Tanpa wajah hanya *dizzy* yang cocok, untuk benda yang memang tidak punya wajah: wajah yang digambar tetapi tidak diberi nama akan tetap tersenyum di bawah bintang.
- **Gerakan lainnya membiarkan wajah yang digambar.** *Sad* menurunkan kepala dan kelopak mata serta menghilangkan senyum, kalau `[face]` memilikinya. Kalau mata dan mulut menyatu dengan badan, hanya posenya yang bisa bercerita.

### Warna lain di satu klip

Merah saat marah, biru saat kedinginan, dan di semua klip lain tetap seperti semula:

```sh
bonekit recolor pip "#E8303A" --clip angry                    # berubah menjadi merah, lalu kembali
bonekit recolor pip "#E8303A" --clip angry --part head        # hanya kepalanya, beserta kelopak matanya
bonekit recolor pip "#E8303A" --clip angry --from 0.4 --to 2  # dari detik ini sampai detik itu. --stay: sampai klipnya selesai
```

Jangan pernah mengubah warna di gambar untuk ini: warna itu milik semua klip. Setiap bagian yang berwarna utama mendapat gambar kedua dengan warna baru, tepat di atas yang pertama, dan hanya klip ini yang menampilkannya. Warna yang lebih terang dan lebih gelap ikut berubah. Garis tepi, pupil, pipi, dan semua yang berwarna lain tetap. Bila dijalankan lagi untuk klip yang sama, warnanya dibuat ulang.

Yang ditulisnya bisa juga ditulis sendiri, di sini untuk bagian `body`:

1. Di `drawing.svg`, salinan grup `body` dengan id `body_angry` dan warna lain. Bentuk di dalamnya yang punya id juga mendapat id baru, karena satu id tidak boleh ada dua kali. Selain itu tidak ada yang diubah.
2. Di `[parts]`, baris `body` sekali lagi, tepat di bawahnya, sebagai `body_angry`. Di `[rest]`, `"body_angry.opacity" = 0`. Tanpa baris ini salinannya terlihat di **semua** klip dan saat diam.
3. Lalu yang menunjuk ke sana: bila `[face]` berisi `after = "body"`, isinya harus menjadi `after = "body_angry"`, karena kalau tidak, salinannya menutupi wajah. Kelopak mata juga berwarna sama: salinan `lid` dan `lid_low`, dan baris kedua untuk setiap mata di `[eyes]` yang menyebut keduanya, disembunyikan dan ditampilkan seperti badannya.
4. Di `[clip.angry]`, kuncinya: `"body_angry.opacity" = [[0.0, 0], [0.5, 1, -1.8], [1.5, 1], [2.0, 0, -1.8]]`.

Dengan urutan ini filenya bisa dibangun sesudah setiap langkah. Dengan cara yang sama apa pun bisa muncul hanya di satu klip, misalnya kepulan asap. Klipnya harus sudah ada, dan benda bergambar untuk halaman web memakai [keadaan](#keadaan-yang-bertahan) untuk ini.

### Gerakan dari film

Gerakan ditiru dengan melihat, bukan disalin: urutan pose, waktu, dan beratnya. Hasilnya tepat sampai kira-kira sepersepuluh detik. Sudut sendi, jari, dan apa pun yang tertutup badan tidak bisa diambil dari film.

1. **Lihat.** `bonekit look jump.mp4 --moments 16 -o film.png`, lalu bagian yang paling ramai, lebih rapat: `--from 0.3 --to 0.7 --moments 12`. Untuk wajah atau tangan, satu saat dalam ukuran besar: `--from 0.5 --moments 1 --size 900`.
2. **Catat detiknya**: kapan ancang-ancang, memukul atau meninggalkan tanah, di titik tertinggi, mendarat, dan diam lagi. Itulah waktu untuk kunci Anda. Hitung dari detik saat gerakannya mulai.
3. **Sebutkan apa yang mendahului dan apa yang menyusul**, di mana beratnya, dan apa yang dilakukan wajahnya. Itu yang diambil, bukan garis luarnya: karakter Anda berbadan lain, dan mungkin tidak berlengan atau berkaki empat.
4. **Tentukan tempatnya.** Yang dilakukan game sendiri masuk ke klip milik game, karena kalau tidak, ia tidak pernah terlihat di sana: serangan ke `[attack]`, jalan ke `[walk]`, jatuh ke `[defeated]`. **Lompatan masuk ke lima klip**: sampai detik kaki meninggalkan tanah `[crouch]`, saat naik `[rise]`, di titik tertinggi `[top]`, saat turun `[fall]`, dan sejak mendarat `[land]`. Game yang menaikkan dan menurunkan karakter serta mencampur ketiga klip di udara menurut kecepatannya, jadi tulis satu pose dengan sedikit gerak di masing-masing, tanpa ketinggian. Biarkan `jump_speed` dan `gravity` seperti semula kecuali diminta mengubahnya: levelnya dibuat untuk angka itu. Gerakan lain menjadi [klip buatan sendiri](#klip-buatan-sendiri), yang mengangkat karakter dengan `"root.pos"` dan `.foot` setiap kaki. Bila satu kata bisa berarti keduanya, tanyakan: orang yang berkata "jump" biasanya memaksudkan lompatan di game.
5. **Tulis kuncinya**, dan beri klip buatan sendiri `length` sepanjang film atau bagiannya.
6. **Bandingkan.** `bonekit look hero --clip nod --moments 16 -o nod.png` menampilkan saat yang sama dengan lembar filmnya. Periksa satu per satu: apakah titik tertinggi, pendaratan, dan diamnya ada di detik yang sama?

Bonekit menampilkan karakter dari samping. Putaran badan di film menjadi satu saat ketika badannya sempit, yaitu `"root.scale"` dengan angka pertama yang kecil, dan game yang membalik karakternya. Gerakan ke arah kamera tidak bisa ditampilkan.

## Menyalin ke game

1. Buka isi `bonekit-godot-addon.zip` di proyek Godot 4 Anda, atau salin `godot/addons/bonekit/` ke `res://addons/bonekit/`, lalu nyalakan addon **Bonekit** di Project > Project Settings > Plugins. Cukup sekali per proyek.
2. Salin file tokoh yang dipakai, misalnya ke `res://characters/`.
3. Taruh `res://characters/hero.bonekit` di atas lantai yang punya collision, sama seperti menaruh scene lain. Dari skrip: `load("res://characters/hero.bonekit").instantiate()`.

Addon hanya bekerja di editor: ia mengubah file karakter menjadi scene biasa saat impor. Hasil ekspor game memuat scene itu, bukan file `.bonekit`. Setelah karakter dibangun ulang, cukup timpa file `.bonekit` di proyek game; editor mengimpornya lagi sendiri.

Selain menyalakan addon, tidak perlu pengaturan proyek apa pun, termasuk MSAA. Jangan pakai `scale` pada node tokoh, pakai `size`.

Tanpa skrip pun tokoh bisa dicoba: panah, Shift, `ui_accept`, dan X. Begitu skrip game memanggil `move()`, tombol bawaan itu mati sendiri. Bisa juga dimatikan lewat `player_input`.

## Mengendalikan dari skrip game

| Panggilan | Arti |
|---|---|
| `move(arah, lari := false)` | terus bergerak sampai dipanggil lagi. `arah` -1 sampai 1; 0 berhenti, 0.5 separuh kecepatan |
| `jump()` | lompat bila di tanah |
| `attack(ulang := false) -> bool` | memilih sendiri serangan berdiri, lari, atau udara, atau pukulan berikutnya dalam [rangkaian](#serangan-beruntun). `false` bila sedang tidak bisa. `attack(true)` memotong serangan yang sedang jalan dan mulai lagi, untuk game yang menyerang lebih cepat dari klipnya. Serangan lama mengirim `attack_finished` sebelum yang baru mengirim `attack_started` |
| `strike() -> int` | pukulan keberapa yang jalan: 1 untuk yang pertama, 0 bila tidak menyerang |
| `block(nyala := true)` | mengangkat tangkisan sampai `block(false)` |
| `stun(detik := 1.0)` | tidak bisa bertindak selama itu |
| `hurt(dorongan := Vector2.ZERO) -> bool` | tersentak; `dorongan` dalam px/detik. `false` bila tidak menyakiti: tertangkis, atau sudah kalah |
| `defeat()` | jatuh dan tetap di bawah. Di udara, jatuh ke tanah dulu |
| `revive()` | bangun lagi |
| `play(&"nama") -> bool` | klip buatan sendiri |
| `set_state(&"nama", on) -> bool`, `set("nama", on)` | mengaktifkan atau mematikan sebuah [keadaan](#keadaan-yang-bertahan) milik maskot atau benda bergambar |
| `react(&"click") -> bool` | memainkan yang [dijawab filenya](#reaksi-di-dalam-file) untuk `click`, `double_click`, `hold`, atau `seen`. `false` bila tidak ada jawabannya |
| `look_to(titik) -> bool`, `look_ahead()` | mata dan kepalanya mengejar sebuah titik di dunia, lihat [Mengikuti pointer](#mengikuti-pointer), dan memandang ke depan lagi. `false` bila tidak ada bagiannya yang bisa mengikuti |
| `set_value(&"nama", angka) -> bool`, `get_value(&"nama") -> float` | memberi sebuah [nilai](#mengikuti-sebuah-angka) milik maskot atau benda bergambar angkanya, 0 sampai 1, dan membaca yang terakhir diberikan |
| `hit_stop(detik := 0.07)` | membekukan pose sekejap supaya pukulan terasa berat |
| `face_towards(arah)` | menghadap -1 kiri atau 1 kanan |
| `facing()`, `state()`, `can_act()`, `down` | arah hadap; nama keadaan; boleh bertindak; sedang kalah |

`own_clips()` berisi nama klip sendiri. `state()` berisi `idle walk run crouch air land attack block stun hurt defeated get_up` atau nama klip sendiri. Yang bisa diatur di Inspector: `size` (boleh diubah saat game jalan), `walk_speed`, `run_speed`, `jump_speed`, `gravity`, `reduced_motion`, `hit_mask`. Percepat game 2x dengan `Engine.time_scale`.

| Sinyal | Kapan |
|---|---|
| `attack_started` | serangan dimulai |
| `hit_started`, `hit_ended` | awal dan akhir bagian yang bisa mengenai |
| `hit(target)` | mengenai body atau area jenis apa pun; sekali per sasaran per serangan |
| `attack_finished` | serangan selesai, juga bila terpotong |
| `hurt_finished` | selesai tersentak, sekali per panggilan `hurt()` |
| `blocked` | pukulan tertangkis |
| `stun_finished` | pusingnya selesai, juga bila dihentikan oleh kalah |
| `defeat_finished` | sudah tergeletak diam |
| `revived` | sudah berdiri dan bisa dikendalikan |
| `clip_finished(nama)` | klip sendiri selesai atau terpotong |
| `clip_completed(nama)`, `clip_cut(nama)` | mana dari keduanya yang terjadi, tepat sebelum `clip_finished` |
| `clip_mark(tanda, klip)` | klip sendiri melewati salah satu [tandanya](#reaksi-di-dalam-file) |
| `landed` | menyentuh tanah |
| `footstep(kaki)` | satu telapak menapak, untuk suara langkah |

Yang memotong yang lain, dari yang terkuat: `defeat`, `hurt`, `stun`, `attack`, `block`, klip sendiri; masing-masing memotong yang di belakangnya. Pusing dan tangkis tampil lagi bila masih berlaku. Lompat dan lari tidak memotong serangan: kaki mengikuti lompatan, badan menyelesaikan pukulan. Semua fungsi aman dipanggil dari dalam sinyal.

Area pukulan adalah node `HitArea`. Hanya menyala di antara `hit_started` dan `hit_ended`, dan hanya mencari sasaran di lapisan fisika `hit_mask` (bawaan lapisan 1). Di sana ia menemukan setiap `StaticBody2D`, `AnimatableBody2D`, `CharacterBody2D`, `RigidBody2D`, dan `Area2D`, juga `TileMapLayer` yang punya tabrakan. Ia tidak pernah menemukan tokohnya sendiri, dan tidak ditemukan oleh area lain.

Lantai dan dinding juga `StaticBody2D`: bila berada di lapisan `hit_mask`, serangan yang menjangkaunya mengirim `hit` untuknya, paling sering serangan di udara. Taruh lantai dan dinding di lapisan sendiri, dan taruh yang bisa dipukul, misalnya peti, di lapisan yang disebut `hit_mask`. Sampai 0.1.0-alpha.3 serangan tidak menemukan `StaticBody2D`. Addon yang baru sudah cukup untuk itu: karakter tidak perlu dibangun atau diimpor ulang.

Agar tokoh tidak saling menghalangi tetapi tetap bisa dipukul, taruh tokoh di lapisan 2, biarkan `collision_mask` tokoh di 1 (lantai), dan isi `hit_mask` = 2.

### Gerak minimal

Untuk pemain yang sensitif terhadap gerakan, dan untuk perangkat lemah. Ada satu sakelar di tokoh, di Inspector atau dari skrip, dan satu untuk seluruh game. Keduanya boleh diubah saat game jalan:

```
hero.reduced_motion = true                            # tokoh ini
VectorCharacter.reduced_motion_everywhere = true      # semua tokoh
```

| Hilang atau diredam | Tetap |
|---|---|
| Rambut, ekor, pita, dan semua isi `[chains]` menggantung diam | Kecepatan jalan dan lari, dan langkah kaki |
| Badan yang berdiri, dan yang pusing, diam dan hanya berkedip | Serangan, dengan detik kena yang sama |
| Tidak ada gepeng dan molor (`root.scale`), di klip mana pun | Lompat, kena, kalah, dan bangun |
| Badan tidak naik turun saat jalan dan lari, dan lebih sedikit merendah saat mendarat | Semua sinyal, di saat yang sama |
| Berbalik arah langsung, tanpa gerak memipih | Gambar tebasan dan ledakan, tanpa berputar dan membesar |
| Tidak ada debu. Efek yang berulang hanya menampilkan gambar pertamanya | `hit_stop()`, yang tidak terjadi bila tidak dipanggil |

Tidak ada yang perlu ditulis di `character.toml`. Biarkan pemain memilihnya di setelan game Anda, dan mulai dari setelan sistem: `VectorCharacter.reduced_motion_everywhere = DisplayServer.accessibility_should_reduce_animation() == 1`. Baca sakelar yang sama sebelum menggoyang kamera atau memberi kilat sendiri; Bonekit tidak menggerakkan kamera. Coba dengan M di pratinjau dan di demo.

Yang dihemat sepersepuluh sampai seperempat waktu skrip dan animasi. Biaya menggambar tetap sama. Perpindahan pertama memakan sekitar 5 ms per jenis tokoh.

### Inti Rust, untuk banyak karakter atau perangkat yang lambat

Addon punya dua runtime yang melakukan hal yang sama. Yang ditulis dalam GDScript selalu ada dan tidak membutuhkan apa pun. **Inti Rust** memerlukan jauh di bawah separuh waktunya bila ada beberapa karakter, tetapi ia adalah pustaka untuk setiap platform, yang Anda bangun sendiri dan yang membuat game lebih besar. Game Anda tidak berubah: fungsinya, sinyalnya, dan nodenya sama.

**Pakailah bila** beberapa karakter tampak sekaligus, bila game harus mencapai 120 gambar per detik di HP, atau bila perangkat yang lambat tidak bertahan di 60. **Tidak perlu** untuk satu atau dua karakter pada 60, untuk game yang hanya ada di web, dan bila ukuran unduhan lebih penting. Ukur dulu: game yang menunggu kartu grafis tidak mendapat apa-apa.

1. Bangun di salinan repo Bonekit, dengan [Rust](https://rustup.rs) 1.94 atau lebih baru. Sebutkan platform game Anda, dan selalu komputer tempat Anda bekerja, karena kalau tidak, Godot mengeluh setiap kali dibuka:

   ```sh
   tools/build-core.sh                          # untuk komputer ini
   tools/build-core.sh macos android-arm64      # untuk kedua ini
   ```

2. Salin `godot/addons/bonekit/`, yang sekarang berisi folder `core/`, ke proyek Anda, lalu buka Godot lagi. Selebihnya berjalan sendiri.
3. `hero.runtime()` menjawab runtime mana yang bermain: `rust` atau `gdscript`.

Bila pustakanya tidak ada, seperti di web, runtime GDScript yang bermain. Setelan proyek `bonekit/runtime` menentukannya untuk semua karakter: `auto`, `gdscript`, atau `rust`. Dengan `rust`, log berisi keluhan bila pustakanya tidak ada.

| Platform | Nama untuk skrip | Yang dibutuhkan |
|---|---|---|
| macOS | `macos` | Kedua jenis prosesor: `rustup target add aarch64-apple-darwin x86_64-apple-darwin` |
| Linux | `linux-x86_64`, `linux-arm64` | Berjalan bila pustaka C-nya sebaru tempat membangunnya, paling sedikit glibc 2.34 |
| Windows | `windows-x86_64` | Visual Studio Build Tools di Windows, atau MinGW di tempat lain. Sudah dibangun, tetapi belum dicoba |
| Android, 64 bit | `android-arm64` | `rustup target add aarch64-linux-android` dan Android NDK di `ANDROID_NDK_HOME` |
| Web, iOS, Android 32 bit | | Tidak ada. GDScript yang bermain |

Satu perbedaan: inti Rust menghitung pose tanpa melihat nodenya. Bila skrip Anda memperbesar atau menggeser tulang yang tidak digerakkan klip mana pun, rambut, kaki, dan wajah tidak mengikutinya. Dengan runtime GDScript semuanya ikut.

Pustakanya memuat [godot-rust](https://github.com/godot-rust/gdext), yang berlisensi MPL 2.0. Bila game Anda dibagikan, sebutkan itu di halaman kreditnya beserta tautan ke sumbernya.

### Contoh siap salin

Susunan scene: satu `Node2D` bernama Player dengan skrip `player.gd`, satu `Node2D` bernama Enemy dengan skrip `enemy.gd`. Masing-masing punya satu anak bernama `Hero`, yaitu scene karakter. Lantai di lapisan 1.

```gdscript
# player.gd
extends Node2D

@onready var hero: VectorCharacter = $Hero


func _ready() -> void:
	hero.collision_layer = 2
	hero.hit_mask = 2
	hero.hit.connect(_on_hit)


func _physics_process(_dt: float) -> void:
	hero.move(Input.get_axis("ui_left", "ui_right"), Input.is_key_pressed(KEY_SHIFT))
	if Input.is_action_just_pressed("ui_accept"):
		hero.jump()
	if Input.is_key_pressed(KEY_X):
		hero.attack()


func _on_hit(target: Node2D) -> void:
	hero.hit_stop()
	var foe := target.get_parent()
	if foe.has_method("take_hit"):
		foe.take_hit(hero.facing())
```

```gdscript
# enemy.gd
extends Node2D

var lives := 3

@onready var hero: VectorCharacter = $Hero


func _ready() -> void:
	hero.collision_layer = 2
	hero.move(0.0)     # this script is in control, not the keys
	hero.defeat_finished.connect(_on_defeat_finished)


func take_hit(direction: float) -> void:
	if hero.down:
		return
	lives -= 1
	if lives > 0:
		hero.hurt(Vector2(220.0 * direction, 0.0))
	else:
		hero.defeat()


func _on_defeat_finished() -> void:
	await get_tree().create_timer(2.0).timeout
	lives = 3
	hero.revive()
```

Kedua skrip ini dijalankan oleh `tests/check.sh` persis seperti tertulis di sini.

## Memasang di halaman web

Sebuah halaman bisa memainkan karakter tanpa Godot. Pemutarnya dua file yang diletakkan bersebelahan, `bonekit.js` dan `bonekit.wasm`, bersama 160 KB bila server mengompresinya. Ia menggerakkan dan menggambar karakter seperti Godot; pemeriksaan di setiap perubahan menahan keduanya pada gambar yang sama.

1. Ambil `bonekit-web-player.zip` dari [halaman rilis](https://github.com/mangerik/bonekit/releases) dan buka isinya. File ini ada di rilis mulai v0.1.0-alpha.8. Isinya kedua file itu, lisensinya, dan halaman contoh dengan maskot yang menjawab klik. Baris pertama `bonekit.js` menyebut versinya. Biarkan `NOTICES.txt` di samping kedua file itu saat Anda menaruhnya di internet.

   Atau bangun sendiri kedua file itu, dari salinan repo Bonekit dan dengan [Rust](https://rustup.rs). Hasilnya ada di `target/player/`:

   ```sh
   rustup target add wasm32-unknown-unknown
   tools/build-player.sh
   ```
2. Salin `bonekit.js`, `bonekit.wasm`, dan karakter Anda, di sini `hero.bonekit`, ke sebelah halaman ini. Panah, Shift, spasi, dan X menggerakkannya:

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <style>canvas { display: block; width: 100%; height: 70vh; }</style>
   <canvas id="game" tabindex="0"></canvas>
   <script type="module">
   	import { Stage } from './bonekit.js';
   
   	const canvas = document.querySelector('#game');
   	const stage = await Stage.on(canvas);
   	const hero = await stage.add('hero.bonekit');
   
   	const keys = new Set();
   	addEventListener('keydown', (e) => {
   		keys.add(e.code);
   		if (e.code === 'Space') hero.jump();
   		if (e.code === 'KeyX') hero.attack();
   	});
   	addEventListener('keyup', (e) => keys.delete(e.code));
   	addEventListener('blur', () => keys.clear());
   
   	stage.ontick = () => hero.move(keys.has('ArrowRight') - keys.has('ArrowLeft'), keys.has('ShiftLeft'));
   	stage.onframe = () => { stage.view = { x: hero.shown.x, y: -220, zoom: canvas.clientHeight / 600 }; };
   	hero.addEventListener('landed', () => console.log('back on the ground'));
   </script>
   ```
3. Lihat lewat server, karena halaman yang dibuka dengan klik dua kali tidak bisa memuat `bonekit.wasm`: jalankan `python3 -m http.server` di foldernya, lalu buka `http://localhost:8000`.

File karakter berukuran besar, 0,8 sampai 4,5 MB untuk contoh-contohnya, tetapi menyusut menjadi seperempat atau kurang bila dikompresi server. Banyak server hanya melakukannya untuk jenis file yang dikenal, jadi nyalakan untuk `.bonekit`. Pemutarnya sendiri paling cepat mulai bila dikirim sebagai `application/wasm`.

**Panggung**

| | |
|---|---|
| `await Stage.on(canvas, { pixels: 2 })` | Mulai di sebuah `<canvas>`. Yang dipakai adalah ukurannya di halaman. `pixels` membatasi banyaknya piksel per piksel CSS, supaya HP tidak terbebani |
| `await stage.add(file, { x, y, size, facing })` | Memuat karakter dan menaruhnya di sana. Gagal dengan alasannya bila filenya tidak bisa dipakai |
| `stage.view = { x, y, zoom }` | Titik dunia di tengah, dan piksel CSS untuk satu px dunia. y mengarah ke bawah, lantai ada di 0 |
| `stage.ontick`, `stage.onframe` | Fungsi Anda: sebelum setiap tick 1/60 detik, untuk aturan; sebelum setiap gambar, untuk kamera |
| `stage.world` | Fungsi Anda untuk dinding dan panggung: `(hero, { x, y, vx, vy }, dt)` mengembalikan `{ x, y, vx, vy, floor }`. Tanpa itu ada lantai di ketinggian `stage.floor` |
| `await stage.addPicture(file, { x, y, depth, every, front })` | Pemandangan, misalnya sebuah SVG. `depth` 0 ikut bersama pandangan, 1 berdiri di dunia, `every` mengulangnya |
| `stage.cast` | Karakter-karakternya, dari belakang ke depan |
| `stage.paused`, `stage.close()` | Menahan semuanya; mengakhirinya dan menurunkan semua karakter |

**Karakter** menerima perintah yang sama seperti [di Godot](#mengendalikan-dari-skrip-game), dengan ejaan JavaScript: `move(direction, run)`, `jump()`, `attack(again)`, `block(on)`, `stun(seconds)`, `hurt(x, y)`, `defeat()`, `revive()`, `play(clip)`, `react(event)`, `set(state, on)`, `setValue(name, number)`, `getValue(name)`, `lookAt(x, y)`, `lookAhead()`, `hitStop(seconds)`, `faceTowards(direction)`, dan `place(x, y)`. Yang bisa dibaca: `mascot`, `state`, `strike`, `canAct`, `facing`, `down`, `x`, `y`, `speed`, `onFloor`, `ownClips`, dan `size`, yang juga boleh diubah. `remove()` menurunkannya dari panggung.

**Sinyal** menjadi event dengan nama yang sama: `hero.addEventListener('footstep', (e) => ...)`. `e.detail` berisi kaki, klip, atau apa yang kena, dan untuk `clip_mark` berisi `{ mark, clip }`.

**Pukulan.** Pemutar tidak tahu apa yang bisa kena. Selama sebuah serangan mengenai, `hero.hitArea` adalah kotak di dunia, selain itu `null`. Bandingkan dengan sasaran Anda di `ontick`, lalu beri tahu dengan `hero.touch(target, x)`; sinyal `hit` datang sekali untuk setiap sasaran dan serangan.

Ia mengikuti setelan gerak minimal milik sistem, juga saat setelan itu berubah; `stage.reducedMotion = true` atau `false` memutuskannya untuk halaman ini, `null` mengikuti sistem lagi. Saat tidak terlihat ia berhenti dan tidak memakan apa pun. Bila browser mengambil kartu grafis lalu mengembalikannya, ia meneruskan sendiri. Yang dibutuhkan WebGL 2 dan WebAssembly, yang ada di Chrome, Firefox, dan Safari terbaru. Halaman dengan Content-Security-Policy harus mengizinkan `script-src 'wasm-unsafe-eval'` dan `img-src data:`.

Halaman demo Bonekit memakai semua ini. Halaman itu ada di `site/`, dan `tools/build-page.sh` membangunnya.

### Di dalam tombol atau tautan

**Baru, dan masih bisa berubah.** `<bonekit-view>` menaruh file karakter di halaman dengan satu baris HTML, tanpa skrip buatan Anda. Ia menjawab orang yang memakai tombol atau tautan di sekelilingnya. Teks, tata letak, fokus, dan arti sebuah klik tetap milik halaman. Di samping halaman ini ada `bonekit.js` dan `bonekit.wasm`, keduanya dari `bonekit-web-player.zip` di [halaman rilis](https://github.com/mangerik/bonekit/releases) (mulai v0.1.0-alpha.8, atau [bangun sendiri](#memasang-di-halaman-web)), `send.bonekit` dari contoh di bawah, dan `pip.bonekit`, [maskotnya](#maskot):

   ```html
   <!DOCTYPE html>
   <meta charset="utf-8">
   <script type="module" src="bonekit.js"></script>
   <style>
   	#send bonekit-view { width: 40px; height: 40px; }
   	#pip { height: 200px; }
   </style>
   <button id="send"><bonekit-view src="send.bonekit"></bonekit-view> Send</button>
   <a id="home" href="#home"><bonekit-view src="send.bonekit"></bonekit-view> Home</a>
   <bonekit-view id="pip" src="pip.bonekit" hover="nod" click="cheer" label="Pip, our turnip"></bonekit-view>
   ```

Elemen ini mencari tombol, tautan, atau elemen lain terdekat di sekelilingnya yang bisa mendapat fokus. Bila tidak ada, ia menjawab untuk dirinya sendiri, seperti Pip di sini.

| Yang dilakukan orang | Klip yang main | |
|---|---|---|
| datang dengan mouse atau pena | `hover` | Tidak dengan jari |
| menekan | `press` | |
| melepas, keluar selagi menekan, atau mulai menggulir | `release` | |
| datang dengan keyboard | `focus` | Bila browser akan menampilkan fokusnya, `:focus-visible` |
| mengeklik, atau menekan Enter atau spasi | `click` | Ini `click` milik halaman sendiri |

Beri nama klip Anda seperti itu, atau sebut klipnya dengan atribut bernama sama: `hover="nod"`. Klip yang tidak ada di file tidak melakukan apa-apa. Klip yang datang belakangan menggantikan yang sedang main, jadi `click` langsung menyusul `release`. Tombol yang `disabled` atau `aria-disabled="true"` tidak memainkan apa pun.

**Filenya juga bisa mengatakannya:** `[on]` menyebut klip untuk klik, klik dua kali, tekan lama, dan saat ia mulai terlihat, beberapa bergiliran bila Anda mau. Lihat [Reaksi di dalam file](#reaksi-di-dalam-file), `bonekit guide ui`. Atribut didahulukan daripadanya, dan ia didahulukan daripada klip yang bernama `click`.

**Yang harus bertahan,** seperti hover selama mouse masih di sana atau sakelar yang menyala, bukan klip melainkan keadaan di dalam file, `[state.hover]` dan `[state.on]`: lihat [Keadaan yang bertahan](#keadaan-yang-bertahan), `bonekit guide ui`. Keduanya mengikuti tombol yang sama dengan sendirinya.

**Mata yang mengikuti mouse** datang dari `[follow]` di dalam file, dan `follow="off"` mematikannya untuk satu elemen: lihat [Mengikuti pointer](#mengikuti-pointer).

**Ukuran.** Karakter dalam keadaan berdiri memenuhi elemennya dan perbandingannya tetap; yang memakai `kind = "ui"` memenuhinya dengan `box`-nya. Beri elemen itu lebar dan tinggi di CSS, supaya tidak ada yang bergeser saat memuat; bila hanya satu, yang lain mengikuti. Yang digerakkan klip lebih jauh keluar digambar melewati tepinya dan tidak memakan tempat.

**Buram** adalah urusan halamannya, bukan filenya: `bonekit-view { filter: blur(6px); }` membuat seluruh tokoh buram. Dengan `opacity: 0` di sebelahnya dan `transition: filter 0.5s, opacity 0.5s`, ia muncul dari tidak ada sampai tajam saat halaman mencabut keduanya.

**Untuk orang yang tidak bisa melihatnya.** Di dalam tombol atau tautan, gambarnya disembunyikan dari pembaca layar, jadi tulis nama tombolnya sebagai teks atau `aria-label`. Bila berdiri sendiri, ia butuh `label="..."` yang menyebut siapa dia; `label=""` berarti ia hanya hiasan. Elemen yang berdiri sendiri tidak bisa dicapai dengan keyboard: taruh di dalam `<button>` bila klik padanya melakukan sesuatu yang penting.

**Dari skrip.** `view.play('cheer')` memainkan klip dan menjawab apakah bisa. `view.react('hold')` memainkan yang dijawab filenya untuk itu. `view.set('listening', true)` mengaktifkan sebuah [keadaan](#keadaan-yang-bertahan). `view.setValue('loaded', 0.4)` memberi sebuah [nilai](#mengikuti-sebuah-angka) angkanya. `view.lookAt(x, y)` dan `view.lookAhead()` memilih [ke mana ia memandang](#mengikuti-pointer). `view.character` adalah [karakternya](#memasang-di-halaman-web), atau `null` sampai ia ada; saat itu elemennya mengirim `load`, atau `error` dengan alasannya. Ia juga mengirim [`clip_completed`, `clip_cut`, dan `clip_mark`](#reaksi-di-dalam-file). `src` lain menggantikan yang pertama tanpa jeda kosong.

**Ikon yang beraksi.** Pesawat kertas ini diam sampai ada yang datang, dan terbang pergi saat diklik. Ia [benda bergambar](#sakelar-penanda-muat-dan-ikon-bergambar), jadi ia punya kotak dan tidak punya tulang. Inilah seluruh `send/character.toml`:

```toml
[character]
kind = "ui"
box = [10, 10, 100, 100]

[parts]
trail = { at = [16, 104] }
plane = { at = [56, 64] }

[idle]
"trail.scale" = [0, 0]

[clip.hover]
length = 0.5
plane = [[0.0, 0], [0.2, -14, 0.5], [0.5, 0, -1.8]]

[clip.press]
length = 0.3
"plane.scale" = [[0.0, [1, 1]], [0.08, [0.86, 0.86], 0.5], [0.3, [1, 1], -1.8]]

[clip.focus]
length = 0.4
"plane.scale" = [[0.0, [1, 1]], [0.15, [1.1, 1.1], 0.5], [0.4, [1, 1], -1.8]]

[clip.click]
length = 0.9
"plane.pos" = [[0.0, [0, 0]], [0.12, [-10, 10], 0.5], [0.4, [80, -80], 2.0], [0.41, [-60, 60]], [0.9, [0, 0], 0.4]]
"plane.scale" = [[0.0, [1, 1]], [0.2, [1, 1]], [0.4, [0, 0], 2.0], [0.41, [0, 0]], [0.8, [1, 1], 0.5]]
"trail.scale" = [[0.0, [0, 0]], [0.16, [0, 0]], [0.32, [1, 1], 0.5], [0.5, [0, 0], 2.0]]
```

Dan `send/drawing.svg`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120" width="120" height="120">
<g id="trail" fill="none" stroke="#635BFF" stroke-width="9" stroke-linecap="round">
<path d="M16 104 L52 68"/><path d="M12 76 L30 58"/><path d="M44 108 L62 90"/>
</g>
<g id="plane">
<path d="M110 10 L10 48 L44 63 L72 48 L57 76 L72 110 Z" fill="#635BFF"/>
</g>
</svg>
```

**Yang belum bisa**

- **Maskot yang dipakai sebagai tombol bernapas, melirik, dan berkedip.** Makhluk hidup boleh begitu. Untuk benda, tulis `kind = "ui"`.
- **Yang selalu berputar**, seperti penanda muat, ditulis di `[idle]`, yang akhirnya harus bertemu awalnya. Katakan juga dengan kata-kata.

**Kapan CSS lebih baik.** Tombol polos dibuat dengan CSS: tombol yang berganti warna, sedikit membesar, atau menggeser ikon. CSS tidak perlu memuat apa pun, sedangkan pemutarnya 160 KB dan setiap file menambah sedikit. `<bonekit-view>` pantas untuk yang bergambar dan hidup: karakter di dalam tombol, sakelar bergambar, penanda muat, ikon yang beraksi, maskot.

Tombolnya bekerja sebagai tombol sebelum pemutarnya ada, saat filenya hilang, dan tanpa WebGL; yang tidak ada hanya gambarnya. Bila browser kehilangan kartu grafisnya sebelum ada yang digambar dan tidak mendapatkannya kembali dalam dua detik, elemennya memberi kabar `error`, sama seperti saat filenya hilang, sehingga kontrol asli dari [komponen yang sudah jadi](#yang-sudah-jadi-tinggal-ambil) terlihat lagi. Pemutar tidak pernah menahan tombol keyboard atau gulir, dan dari semua klik hanya yang datang sesudah [tekan lama yang dijawab filenya](#reaksi-di-dalam-file). Semua elemen di satu halaman berbagi satu konteks WebGL. Mereka tidak meminta satu frame pun selagi di luar layar, atau selagi tidak ada yang bergerak di dalamnya. Di Chrome pada Mac dengan M2 Pro, 40 ikon berukuran 40 x 40 yang semuanya bergerak berjalan pada 60 frame per detik dengan 0,5 ms JavaScript per frame; Firefox butuh 6 ms untuk hal yang sama.

## Memeriksa

- Cari kesalahan dan kelalaian tanpa membangun: `bonekit check hero`, lihat [Kesalahan dan petunjuk](#kesalahan-dan-petunjuk).
- Main dengan tokoh mana pun: pratinjau, lihat [Melihat perubahan langsung](#melihat-perubahan-langsung).
- Main demo di repo ini: `godot --path godot`.
- Melihat semua gerakan berurutan tanpa menekan tombol: `godot --path mygame res://addons/bonekit/preview.tscn -- --show`.
- Melihat sebagai gambar, cara terbaik menilai gerak: `bonekit look hero --clip attack --moments 12 -o attack.png`, lihat [Melihat hasilnya](#melihat-hasilnya).
- Merekam film semua gerakan: `godot --path mygame --fixed-fps 60 --write-movie moves.avi res://addons/bonekit/preview.tscn -- --show`. Filmnya butuh sekitar 250 MB. Jangan tutupi jendela Godot selama merekam, nanti gambarnya membeku.
- Cek otomatis repo ini: `tests/check.sh`, harus berakhir `ALL OK`. Semua folder di `characters/` dibangun dan dicek; gerakan tokoh baru di sana perlu direkam sekali, lihat [CONTRIBUTING.md](../../CONTRIBUTING.md#rules-that-people-enforce). File di `godot/characters/` diperiksa sama dengan hasil bangun dari sumbernya. Folder yang namanya diawali `_` hanya contoh.
- Ukur kelancaran: `godot --path godot -- --zoom` (semua tokoh di `godot/characters/` menyerang bersamaan).

Periksa di gambar: celah di sambungan, part yang tertutup atau salah urutan, senjata yang menembus tanah, siluet pukulan yang tertutup kepala, dan wajah yang tersenyum saat kesakitan.

### Contoh uji di kondisi game: Raka dari Lelembut

`godot --path godot --rendering-method gl_compatibility --resolution 408x782 demo/lelembut.tscn` menjalankan Raka dalam jendela, ukuran, kecepatan, dan lompatan game Lelembut. Tombolnya tertulis di layar; tambahkan `-- --duel` supaya main sendiri atau `-- --measure` untuk mengukur kelancaran. Gambar asli game dibaca dari `godot/demo/lelembut_original/`, yang tidak ikut ke git. Tanpa folder itu scene tetap jalan, tetapi tanpa latar dan pembandingnya.

## Folder dari versi lama

Datanya diubah dulu dari `character.cfg` menjadi `character.toml`, sekali saja. Gambarnya tidak perlu diubah. Dari folder repo ini, untuk folder tokoh lama `hero`:

```sh
godot --headless -s tools/to_toml.gd -- hero
bonekit build hero -o mygame/characters
```

Perintah yang sama berlaku untuk folder versi 2 yang masih memakai `character.cfg`. Komentar dan urutannya tetap, dan `character.cfg` boleh dihapus sesudahnya. Di folder versi 1, lari, rem, serang, kena, kalah, dan bangun diambil dari pose bawaan jenis tubuh. File `.scn` dari pembuat lama yang sudah ada di game harus diganti dengan file `.bonekit` yang baru, dan folder `res://karakter/runtime/` dihapus karena isinya sekarang ada di addon; jangan campur versi. Sesudah itu ganti juga alamat `.scn` di scene dan skrip game menjadi `.bonekit`.

## Batas

- Kerangka sendiri hanya mendapat pose umum untuk seluruh badan. Sayap, lengan tambahan, dan cara bergerak seperti berenang atau terbang Anda tulis sendiri.
- Berbalik arah adalah cermin cepat. Yang harus tetap di sisinya perlu gambar kedua, lihat [Menghadap kiri](#menghadap-kiri).
- Gerak kaki, wajah, dan klip sekali jalan baru terlihat benar saat game jalan, bukan di pratinjau editor.
- Scene karakter dibuat ulang setiap impor dan tidak bisa disunting. Buat scene turunan (New Inherited Scene) bila perlu menambah node.
- Kilat warna lewat `modulate` pada node tokoh aman. Alpha di bawah 1 membuat part yang bertumpuk saling tembus. Untuk memudarkan karakter, tulis `"root.opacity"` di sebuah klip atau keadaan.
- Debu masih gambar kecil, jadi agak lembut bila di-zoom dekat.
- Bila tampil jauh lebih kecil dari `size` di `character.toml` (kira-kira separuhnya), tepi gambar mulai kurang halus. Bangun ulang dengan `size` yang dipakai.
- Saat tergeletak, kotak tabrakan tetap berdiri tegak.
- Di ekspor Web, konsol Chrome mencatat `WebGL: INVALID_OPERATION: bindBuffer` saat part tersembunyi muncul. Ini [kesalahan di Godot 4.7](https://github.com/godotengine/godot/issues/124726) yang sudah diperbaiki di 4.8. Gambarnya tetap benar.
- Di renderer Compatibility yang mahal adalah jumlah mesh bertulang, bukan jumlah titik. Part yang berurutan digabung otomatis; setiap part yang punya `.show` atau `.opacity` memutus gabungan itu, jadi pakai seperlunya. Oren, Kirana, Gupala, dan Raka bersamaan: hampir semua frame di bawah 33 ms di Mac ini. Belum diukur di HP.
