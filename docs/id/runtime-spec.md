# Apa yang dilakukan runtime Bonekit

[English](../runtime-spec.md) · **Bahasa Indonesia**

Runtime menerima file karakter dan apa yang diminta game dari karakter itu, lalu memberikan apa yang digambar dan apa yang terjadi. Halaman ini menjelaskan perilakunya, supaya satu karakter bergerak sama di setiap engine. Isi filenya sendiri ada di [format.md](../format.md). Bagian terakhir menjelaskan [data uji](#data-uji) yang bisa dipakai runtime apa pun dalam bahasa apa pun.

Runtime di addon Godot, `godot/addons/bonekit/`, adalah acuannya. Bila ia melakukan sesuatu hanya karena cara kerja Godot, halaman ini menyebut apakah hal itu termasuk kontrak; lihat [Kebetulan](#kebetulan).

## Istilah

| Istilah | Arti |
|---|---|
| Tick | Satu langkah waktu, `dt` detik. Game memakai 1/60 |
| px | Satuan dunia game. y mengarah ke bawah |
| Unit | Satuan gambar. Satu unit sama dengan `size` px |
| `size` | Ukuran gambar di dunia. Boleh berubah saat game jalan. `k` = `size` / `size` di file |
| Gerak dasar | Berdiri, berjalan, berlari, ancang-ancang, udara, mendarat. Selalu berjalan |
| Klip sekali jalan | Klip yang punya `action` di file. Dimainkan di atas gerak dasar |
| `towards(a, b, d)` | `a` digeser ke arah `b` paling banyak sejauh `d` |
| `mix(a, b, t)` | `a + (b - a) t` |
| `smooth(a, b, x)` | `t t (3 - 2 t)` dengan `t` = `(x - a) / (b - a)`, ditahan antara 0 dan 1 |

Kecepatan dalam px per detik, waktu dalam detik, sudut searah jarum jam. Hitunglah dengan 64 bit.

## Masukan

### Setelan

Nilai awalnya dari file dan boleh berubah di antara dua tick: `size`, `walk_speed`, `run_speed`, `jump_speed`, `gravity`, dan `reduced_motion` yang awalnya mati. Di bawah ini `walk` berarti `walk_speed k` dan `run` berarti `run_speed k`.

### Perintah

Game boleh memberi perintah apa pun di antara dua tick, dan juga saat ia sedang diberi tahu sebuah sinyal.

| Perintah | Akibatnya | Jawaban |
|---|---|---|
| `move d [run]` | Terus bergerak: `d` dari -1, kiri, sampai 1, kanan. 0 berhenti | |
| `jump` | Meminta lompat. Tick berikutnya mengabulkan atau melupakannya | |
| `attack` | Memukul, atau meminta pukulan berikutnya dari [rangkaian](#serangan) | Tidak, bila sedang tidak bisa |
| `attack again` | Memotong serangan yang sedang jalan dan mulai lagi | Tidak, bila sedang tidak bisa |
| `block`, `block off` | Mengangkat tangkisan dan menahannya, menurunkannya | |
| `stun s` | Pusing selama `s` detik | |
| `hurt x y` | Tersentak, didorong `x y` px per detik | Tidak, bila tidak sakit |
| `defeat` | Jatuh dan tetap tergeletak | |
| `revive` | Bangun. Hanya bila sedang kalah dan belum sedang bangun | |
| `play clip` | Memainkan klip sekali jalan miliknya sendiri | Tidak, bila sedang tidak bisa |
| `hit_stop s` | Menahan semuanya selama `s` detik. Yang kedua tidak pernah memendekkan yang pertama | |
| `face d` | Menghadap kiri bila `d` di bawah 0, kanan bila di atas | |
| `touch target x` | Dunia menemukan `target`, yang tengahnya di `x`, di dalam area pukulan | |
| `place x y` | Dunia memindahkan karakter ke tempat lain | |
| `set nama`, `set nama off` | Mengaktifkan atau mematikan sebuah [keadaan yang bertahan](#keadaan-yang-bertahan) dari file | Tidak, bila file tidak punya nama itu |
| `look x y`, `look off` | [Mengikuti sebuah titik](#mengikuti-sebuah-titik) di dunia, memandang ke depan lagi | Tidak, bila tidak ada bagiannya yang bisa mengikuti |
| `value nama x` | Memberi sebuah [nilai](#nilai) di file angkanya, dari 0 sampai 1 | Tidak, bila file tidak punya nama itu |
| `react kejadian` | Memainkan jawaban file atas `click`, `double_click`, `hold`, atau `seen`, lihat [reaksi](#reaksi) | Tidak, bila tidak ada jawabannya |

Perintah untuk klip yang tidak ada di file tidak melakukan apa-apa dan menjawab tidak. File lama tidak punya `block` dan `stun`.

### Dunia

Runtime tidak mengenal dinding dan lantai. Di setiap tick ia mengatakan seberapa cepat karakter ingin bergerak. Game menggerakkannya dan menjawab dengan tempatnya, kecepatan yang tersisa, dan apakah ia berdiri di atas sesuatu. Sebelum jawaban pertama, karakter dianggap tidak berdiri.

### Maskot

File yang `kind`-nya `mascot` berisi karakter yang berdiri di suatu tempat dan memainkan klip. Nomor versi formatnya 2. Ia tidak punya angka untuk berjalan dan melompat, tidak punya gerak dasar selain `idle`, dan klip sekali jalannya hanya miliknya sendiri. Halaman ini berlaku untuknya, dengan perbedaan berikut:

- Perintah `move`, `jump`, `attack`, `block`, `stun`, `hurt`, `defeat`, dan `revive` tidak melakukan apa-apa, dan yang punya jawaban menjawab tidak. `play`, `face`, `look`, `hit_stop`, `place`, `size`, dan `reduced_motion` bekerja seperti pada semua karakter, dan `set`, `value`, serta `react` hanya di sini.
- Ia tidak meminta apa pun dari dunia. Sejak tick pertama ia dianggap berdiri, di tempat game meletakkannya, juga di udara. Bagian "Bergerak" dan "Langkah" tidak terjadi, dan bayangannya berada di kakinya.
- Ia selalu bisa bertindak. State-nya `idle` atau nama klip yang sedang berjalan, dan sinyalnya hanya sinyal klip sendiri: `clip_mark`, `clip_completed`, `clip_cut`, dan `clip_finished`.

Bila game memindahkannya, rantai dan telapaknya menyusul seperti pada karakter yang terbawa.

Benda bergambar untuk halaman web, `kind = "ui"` di `character.toml`, adalah maskot di dalam filenya. Selain itu ia punya `box`, yang dipaskan halaman ke elemennya, dan tidak punya bayangan untuk digambar. Baru, dan masih bisa berubah.

**Ia beristirahat** bila tidak ada tick yang mengubah yang terlihat sampai ada perintah: tidak ada klip yang berjalan dan tidak ada efek yang tampil, tidak ada sinyal yang menunggu, tidak ada hit stop, ia menghadap ke arah yang seharusnya, `reduced_motion` tidak diganti di tick terakhir, setiap jalur di `idle` yang dimainkannya hanya punya satu nilai, tidak ada [keadaan yang bertahan](#keadaan-yang-bertahan) yang bergerak, setiap [nilai](#nilai) sudah sampai, semua yang [mengikuti sebuah titik](#mengikuti-sebuah-titik) sudah sampai, dan rantai serta telapaknya sudah berhenti. Pemutar lalu boleh menghentikan tick dan gambarnya. `<bonekit-view>` melakukannya sesudah dua tick istirahat, dan berjalan lagi pada perintah berikutnya.

## Satu tick

Dengan urutan ini:

1. Perintah yang diberikan sejak tick terakhir.
2. Bila `reduced_motion` diganti, [semuanya beralih](#gerak-minimal).
3. Bila hit stop masih menahan: waktunya berkurang `dt` dan tick ini selesai di sini. Tidak ada yang bergerak, tidak ada waktu lain yang berjalan, tidak ada sinyal, dan gambarnya tetap.
4. Waktu pusing berkurang. Di 0 atau kurang: `stun_finished`.
5. [Kecepatan yang diinginkan](#bergerak).
6. Jawaban dunia.
7. [Langkah](#langkah), arah hadap, [klip sekali jalan](#klip-sekali-jalan), block dan stun, [keadaan yang bertahan](#keadaan-yang-bertahan), [nilai](#nilai), yang [mengikuti sebuah titik](#mengikuti-sebuah-titik), [efek](#efek).
8. [Sinyal](#sinyal) tick ini.
9. [Pose](#pose), lalu terakhir pilihan [gerak dasar berikutnya](#perpindahan-gerak-dasar).

## Apa yang bisa dilakukan sekarang

`Bisa bertindak` berarti: tidak kalah, tidak sedang `hurt`, tidak pusing. Kalah berlangsung dari perintah `defeat` sampai `get_up` selesai.

### Tangga

Yang lebih tinggi memotong yang di bawahnya, tidak pernah sebaliknya:

1. `defeat`, sampai `revive` membangunkannya
2. `hurt`
3. `stun`
4. serangan
5. `block`
6. klip sendiri

| Saat ini berjalan | `play` | `block` | `attack` | `stun` | `hurt` | `defeat` |
|---|---|---|---|---|---|---|
| Tidak ada | main | tampil | memukul | tampil | tersentak | jatuh |
| Klip sendiri | memulai yang baru | memotongnya | memotongnya | memotongnya | memotongnya | memotongnya |
| Block | tidak | | memotongnya | memotongnya | [ditangkis](#block-dan-stun) atau memotongnya | memotongnya |
| Serangan | tidak | menunggu | meminta pukulan berikutnya | memotongnya | memotongnya | memotongnya |
| Stun | tidak | menunggu | tidak | yang lebih lama berlaku | memotongnya | memotongnya dan pusingnya selesai |
| Hurt | tidak | menunggu | tidak | menunggu, waktunya berjalan | mulai lagi | memotongnya |
| Kalah, sedang bangun | tidak | menunggu | tidak | tidak ada | tidak | tidak ada |

*Menunggu* berarti diingat dan tampil begitu tidak ada yang lebih kuat.

Melompat dan bergerak berada di luar tangga. Keduanya tidak memotong apa pun: kaki melompat atau berjalan, badan menyelesaikan pukulannya.

### State

Nama state adalah klip sekali jalan yang sedang berjalan. Setiap serangan bernama `attack`. Sebuah klip adalah serangan bila punya `active`; namanya saja tidak menjadikannya serangan, jadi klip sendiri `attack_big` tetap bernama `attack_big`. Bila tidak ada, namanya gerak dasar: `idle`, `walk`, `run`, `crouch`, `air`, atau `land`. `run` adalah berjalan dengan [bagian lari](#langkah) di atas 0,5. Klip sekali jalan yang hanya sedang memudar tidak dihitung.

## Bergerak

`want` adalah arah dari `move`, atau 0 bila tidak bisa bertindak. Kecepatan `v` adalah yang disisakan dunia terakhir kali.

1. **Di tanah atau tidak** adalah jawaban dunia terakhir. Bila sekarang berdiri, di tick sebelumnya tidak, dan sudah di udara lebih dari 0,08 detik, karakter mendarat: sinyal `landed`, dan semburan [debu](#debu).
2. Dua jam: detik sejak mendarat, dan detik di udara. Yang satu 0 selama yang lain berjalan. Pendaratan **selesai** sesudah `mix(0.28, 0.1, bagian lari)` detik.
3. Karakter kalah yang tersentak di udara memulai `defeated` begitu berdiri.
4. **Lompatan** yang diminta dikabulkan bila karakter berdiri, belum sedang ancang-ancang, dan bisa bertindak. Ancang-ancangnya selama `panjang klip crouch x mix(1, 0.4, bagian lari)`. Lompatan yang tidak dikabulkan dilupakan.
5. **Arah hadap** mengikuti `want` bila `|want|` > 0,1, karakter berdiri, tidak sedang ancang-ancang, dan `v.x want` >= -0,2 `walk |want|`. Jadi ia mengerem dulu sebelum berbalik.
6. **Kecepatan tujuan** adalah `want run` bila berlari dan tidak menangkis, selain itu `want walk`. Nilainya 0 selama ancang-ancang atau dalam 0,2 detik pertama sesudah mendarat, bila bagian larinya di bawah 0,3 dan `|v.x|` di bawah 1,2 `walk`.
7. **Di tanah** `v.x` menuju kecepatan tujuan sejauh `dt` kali suatu laju, yang pertama cocok:

   | Kapan | Laju |
   |---|---|
   | Tidak bisa bertindak | 3,5 `walk` |
   | `\|tujuan\|` <= `walk` dan `\|v.x\|` <= 1,05 `walk` | 6,5 `walk` |
   | Melambat atau berbalik: `\|tujuan\|` < `\|v.x\|` atau `tujuan v.x` < 0 | 4,6 `run` |
   | Selain itu | 3,4 `run` |

8. **Di udara** `v.x` menuju `want max(|v.x|, 1.35 walk)` sejauh 3 `walk dt`. Tanpa `want` kecepatannya tetap.
9. **Ancang-ancang** berkurang `dt`. Di 0 atau kurang karakter lepas dari tanah: `v.y` = -`jump_speed sqrt(k)`, dan bila ada `want` juga `v.x` = `want max(|v.x|, 1.35 walk)`, dengan `v.x` dari sebelum butir 7. Detik di udara mulai dari 0,1.
10. **Gravitasi:** `v.y` bertambah `gravity dt` kali 2150 selama naik, 2600 selama turun. Juga di tanah, supaya dunia bisa mengatakan apakah tanahnya masih ada.

`v` adalah yang diminta runtime kepada dunia. `hurt` menambahkan dorongannya ke kecepatan sebelum tick berikutnya. Kena, pusing, atau kalah saat ancang-ancang membatalkan lompatan.

**Berbalik** butuh 0,1 detik: `turn` menuju arah hadap, 1 atau -1, sejauh 20 `dt`. Dengan `thin` = `mix(0.55, 1, |turn|)` gambar direntangkan sebesar `thin` di x, dengan tanda dari `turn`, dan `(2 - thin)^0.15` di y. Saat `turn` 0, tandanya dari arah hadap. **Menghadap kiri** di dalam pose berarti `turn` di bawah 0.

## Langkah

Sesudah dunia menjawab, dengan kecepatan `s` = `|v.x|` yang tersisa:

- **Bagian langkah**, seberapa kuat telapak mengikuti langkah: menuju 1 bila berdiri, bisa bertindak, dan `s` > 0,05 `walk`, selain itu menuju 0, sejauh 9 `dt`.
- **Bagian lari**: menuju `(s - walk) / (run - walk)`, ditahan antara 0 dan 1, sejauh 6 `dt`.
- **Bagian tanah**: menuju 1 bila berdiri, selain itu 0, sejauh 10 `dt`.
- **Bagian rem**: menuju `min(s / walk, 1)` bila berdiri, `s` > 0,5 `walk`, dan ingin berbalik atau ingin lebih lambat dengan selisih di atas 0,5 `walk`; selain itu menuju 0, sejauh 9 `dt`.
- **Fase** menghitung siklus langkah. Bertambah `s dt / (L size)`, dengan `L` = `mix(walk.stride / walk.duty, run.stride / run.duty, bagian lari)`. Karena itu telapak tidak pernah meluncur, pada kecepatan berapa pun.
- **Sinyal `footstep leg`** saat fase melewati bilangan bulat ditambah `phase` kaki itu, bila berdiri dan bagian langkahnya di atas 0,5.

Semua angka sebuah kaki, dan `duty`, dicampur dari `walk` dan `run` menurut bagian lari. Dengan `stride` = `L duty`, `p` = bagian pecahan dari `fase - leg.phase`, dan `q` = `(p - duty) / (1 - duty)`:

| | Di tanah, `p < duty` | Mengayun ke depan |
|---|---|---|
| `roll` dalam derajat | `roll smooth(0.62, 1, p / duty) - toe (1 - smooth(0, 0.14, p / duty))` | `mix(roll + 18 sin(pi min(2 q, 1)), -toe, smooth(0.15, 1, q))` |
| x | `stride (0.5 - p / duty)` | Kurva di bawah |
| y | `-h` | `-lift sin(pi q^0.85) - h` |

`h` = `heel sin(max(0, -roll))`: selama jarinya terangkat, telapak berputar di tumitnya. Kurvanya mulai dan berakhir dengan kecepatan tanah. Dengan `m` = `-stride (1 - duty) / duty`:

`x = (2q^3 - 3q^2 + 1) (-stride / 2) + (q^3 - 2q^2 + q) m + (3q^2 - 2q^3) stride / 2 + (q^3 - q^2) m`

Tempat ini dan `roll`, dikali bagian langkah, ditambahkan ke hasil klip untuk telapak itu.

## Klip sekali jalan

Klip sekali jalan bertumpuk, yang terbaru paling atas. Hanya yang terbaru yang bisa berjalan; yang lama sedang memudar.

- **Mulai.** Yang sedang berjalan diakhiri dulu. Yang baru mulai di waktu 0 dengan bobot 0.
- **Di setiap tick** waktunya bertambah `dt`. Bobotnya menuju 1 sejauh `dt / fade_in`, atau, bila pergi, menuju 0 sejauh `dt / fade_out`. Ia pergi bila sudah diakhiri, atau dengan sendirinya di `fade_out` detik terakhir. Waktunya tetap berjalan selama memudar.
- **Akhirnya** tiba saat waktunya mencapai panjang klip, atau saat sesuatu memotongnya. Saat itu ia mengirim [sinyalnya](#sinyal).
- **Empat tidak pernah berakhir sendiri:** block dan stun berlangsung selama masih berlaku, `defeated` (`hold` di file) bertahan di pose terakhir, begitu pula sentakan dari kekalahan di udara.
- **Ia hilang** bila sudah diakhiri dan bobotnya 0.

### Tanda

Baru, dan masih bisa berubah. Klip sendiri dari maskot atau benda bergambar bisa punya `marks`: saat yang punya nama, misalnya saat tangan bertepuk. Nomor versi format filenya lalu 4. Urutannya menurut waktu, dan beberapa boleh punya waktu atau nama yang sama.

Sebuah tanda dilewati di tick saat waktu klip mencapainya: `time` sama dengan atau di atas tanda itu, dan sebelum tick ini masih di bawahnya. Tanda di 0 dilewati di tick pertama. Saat itu sinyal `clip_mark` dikirim. Tanda-tanda di satu tick datang menurut urutan di file, dan sebelum akhir klip bila akhirnya jatuh di tick yang sama. Klip yang sudah diakhiri tidak melewati tanda lagi, walau waktunya tetap berjalan selama memudar. Hit stop menahan waktunya, jadi menahan tandanya juga.

### Serangan

`attack` memilih klipnya: `attack_air` di udara, `attack_run` bila bagian larinya di atas 0,5 dan file memilikinya, selain itu `attack`. Udara dihitung dari jawaban dunia terakhir yang sudah dilihat sebuah tick.

**Area pukulan** aktif dari tick saat waktu klip mencapai `active[0]` sampai mencapai `active[1]`. Areanya `hit`, dikali `size`, dari titik di bawah karakter; saat menghadap kiri dicerminkan. Selama aktif, `touch` pertama setiap target di setiap serangan mengirim `hit target`. Areanya ikut arah hadap.

**Rangkaian.** Pukulan 1 adalah `attack`, `attack_run`, atau `attack_air`; pukulan *n* adalah `attack`*n*. `attack` selama pukulan *n* meminta pukulan *n* + 1. Jawabannya ya bila:

- klip `attack`*n+1* ada dan punya `active`,
- karakter berdiri dan klip yang berjalan bukan `attack_air`,
- waktu klip yang berjalan berada di dalam `combo`, atau, tanpa `combo`, di antara `active[0]` dan akhir klip.

Pukulan berikutnya mulai di tick pertama saat area pukulan yang ini sudah pernah aktif dan sudah mati lagi. Ia mulai di tengah sinyal tick itu: sesudah `attack_finished` dari pukulan lama dan apa pun jawaban game untuknya, dan hanya bila karakter berdiri dan masih bisa bertindak.

### Block dan stun

- Tangkisan yang ditahan tampil sebagai `block` bila karakter berdiri, tidak sedang ancang-ancang, dan tidak ada yang lebih kuat. Selama `block` tampil, karakter berjalan dan tidak berlari.
- `hurt` terhadap tangkisan yang tampil tidak menyakiti bila `push.x` berlawanan dengan arah hadap atau 0. Saat itu kecepatannya bertambah 0,3 dari dorongan, `blocked` dikirim, dan `block` mulai lagi dari awal, sehingga tangkisannya tersentak.
- `stun` tampil sampai detiknya habis. Detiknya berjalan di setiap state. Stun 0,8 detik berlangsung 48 tick dari 1/60.
- `defeat` langsung mengakhiri stun.

### Kalah

Di tanah `defeat` memulai `defeated`. Di udara ia memulai `hurt`, yang lalu berlangsung sampai ke tanah dan tidak mengirim sinyalnya sendiri. `revive` memulai `get_up`, juga di udara. Saat itu selesai, karakter bisa bertindak lagi.

## Keadaan yang bertahan

Baru, dan masih bisa berubah. Keadaan seperti ini bertahan selama sesuatu benar: mouse ada di atas tombol, sakelar menyala, maskot mendengarkan. Hanya file [maskot](#maskot) atau benda bergambar yang bisa memilikinya, di `states`, dan nomor versi formatnya lalu 3. Masing-masing punya nama, `fade` dalam detik, `length`, apakah ia berulang (`loop`), dan track seperti klip.

**Aktif dan mati.** Setiap keadaan aktif atau mati sendiri-sendiri, dan berapa pun boleh aktif sekaligus. Perintah `set` mengubah satu di antaranya, kapan saja, juga saat sebuah klip berjalan atau hit stop menahan. Mengaktifkan yang sudah aktif tidak mengubah apa pun. Nama yang tidak ada di file tidak melakukan apa-apa dan jawabannya tidak. Keadaan bukan klip sekali jalan: tidak ada yang memotongnya, ia tidak memotong apa pun, ia tidak mengirim sinyal, dan yang dikatakan [State](#state) tidak berubah.

**Di setiap tick,** untuk setiap keadaan:

- Bila ia aktif atau bobotnya di atas 0, waktunya bertambah `dt`.
- Bobotnya menuju 1 selama ia aktif dan menuju 0 selama ia mati, sejauh `dt / fade`, dengan `fade` paling sedikit 0,001.
- Bila ia mati dan bobotnya 0, waktunya kembali 0. Jadi lain kali ia mulai dari awal.

Keadaan yang berakhir di tengah peralihannya kembali dari tempatnya saat itu, selama waktu yang sudah dipakainya datang. Yang diaktifkan lagi selagi memudar naik dari tempatnya saat itu, dan waktunya berjalan terus. Waktunya juga tetap berjalan selama memudar.

**Di awal** tidak ada asal untuk beralih. Keadaan yang aktif di tick pertama yang tidak ditahan hit stop langsung berbobot 1 di tick itu. Jadi sakelar yang sudah menyala saat halaman dibuka tidak berguling dulu.

**Yang ditampilkannya.** Keadaan dengan `loop` mulai lagi saat mencapai panjangnya. Yang lain bertahan di nilai terakhirnya sejak saat itu, selama ia aktif.

**Urutannya.** Yang lebih tinggi menutupi yang di bawahnya, saluran demi saluran:

1. gerak dasar, untuk maskot `idle`
2. [nilai](#nilai), menurut urutan di file
3. keadaan, menurut urutan di file: yang ditulis belakangan lebih tinggi. Urutan mengaktifkannya tidak berpengaruh
4. klip sekali jalan, dari yang paling lama ke yang terbaru

Setiap keadaan menggerakkan saluran yang punya track menuju nilainya, sebesar `smooth(0, 1, bobot)`. Saluran tanpa track di dalamnya tetap seperti yang dibuat lapisan di bawahnya. Jadi dua keadaan yang menggerakkan hal berbeda sama-sama terlihat utuh, dan dari dua yang menggerakkan hal yang sama, yang belakangan menang sejauh ia sudah tampil. Klip sekali jalan berlaku begitu juga di atas semuanya, dan sesudahnya keadaan terlihat lagi seperti adanya saat itu.

**Bagian tubuh.** Track untuk sebuah bagian menampilkan atau menyembunyikannya selama bobot keadaannya di atas 0,5, di kedua arah peralihan.

**Gerak minimal.** Keadaan tetap terlihat, tetapi tidak ada yang bergerak di perjalanannya: bobotnya 1 atau 0 di tick berikutnya. Setiap track memegang satu nilai: rata-rata bila keadaannya punya `loop`, seperti [di bawah](#gerak-minimal), dan selain itu nilai terakhirnya. Ini berlaku sejak tick saat `reduced_motion` diganti.

**Ia bergerak** selama bobotnya belum 1 atau 0, dan selama bobotnya di atas 0 dan ada tracknya yang punya lebih dari satu nilai, kecuali ia tidak punya `loop` dan sudah mencapai panjangnya. Selain itu tidak ada yang perlu digambar untuknya.

## Nilai

Baru, dan masih bisa berubah. Nilai adalah angka dari 0 sampai 1 yang memilih saat di dalam sebuah klip: sejauh apa sebuah penggeser, berapa yang sudah tiba, sejauh apa halaman digulir. Hanya file [maskot](#maskot) atau benda bergambar yang bisa memilikinya, di `values`, dan nomor versi formatnya lalu 6. Masing-masing punya `name`, `clip` yang dilaluinya, `ease` dalam detik, dan untuk gerak minimal ia bisa punya `still`, sebuah angka sendiri.

**Perintah `value`** memberi sebuah angka, kapan saja. Di bawah 0 dihitung sebagai 0, di atas 1 sebagai 1. Yang bukan angka tidak mengubah apa pun. Sampai perintah pertama angkanya 0. Yang menanyakan nilainya mendapat angka yang terakhir diberikan, bukan sejauh apa gambarnya sudah sampai.

**Yang ditampilkannya** adalah klip di detik `at length`, dengan `at` tempat nilai itu berada dalam perjalanannya ke angka itu. Tidak ada waktu yang berjalan di dalamnya: angka yang sama selalu berakhir di pose yang sama, dari sisi mana pun ia datang. Klipnya tidak dimainkan. Ia bukan klip sekali jalan, tidak memotong apa pun dan tidak dipotong apa pun, dan [State](#state) tidak berubah. Klip yang sama bisa dimainkan di sampingnya, seperti setiap klip sendiri.

**Di setiap tick** yang tidak ditahan hit stop, untuk setiap nilai. Di tick pertama `at` adalah angkanya, sehingga halaman yang terbuka di tengah mulai di sana. Sesudah itu angka yang melompat dihaluskan, dan yang terus datang, seperti di bawah jari, diikuti tanpa keterlambatan. `quiet` adalah waktu sejak angkanya terakhir berubah, 1 di tick pertama, dan `flow`, dari 0 sampai 1, adalah seberapa jauh ia terus datang:

```
quiet = quiet + dt
bila angkanya lain dari tick sebelumnya:
    bila quiet <= 0.06: flow = min(1, flow + quiet / 0.06)
    quiet = 0
bila quiet > 0.06: flow = 0
delay = ease (1 - flow)
```

Dengan `delay` di bawah 0,01, `at` adalah angkanya dan `speed` 0. Selain itu `at` mengejar angkanya dengan `speed` dan `delay`, seperti [di bawah](#mengikuti-sebuah-titik), dan sampai begitu ia lebih dekat dari 0,0005 dan lebih lambat dari 0,005. Jadi `ease` 0 selalu langsung mengikuti.

**Saluran demi saluran** sebuah nilai berada di atas gerak dasar dan di bawah [keadaan yang bertahan](#keadaan-yang-bertahan). Ia selalu berlaku utuh: saluran yang punya track di klipnya menjadi miliknya, dan apa yang dilakukan `idle` dengannya tidak terlihat. Dari dua nilai yang menggerakkan hal yang sama, yang belakangan di file menang. Keadaan atau klip sekali jalan yang menggerakkan hal yang sama menutupinya selama ia ada, dan sesudahnya nilai itu terlihat lagi seperti adanya saat itu. Yang [mengikuti sebuah titik](#mengikuti-sebuah-titik) ditambahkan kepadanya seperti kepada yang lain, hanya `look` menjadi milik nilai itu bila klipnya menggerakkannya. Track untuk sebuah bagian langsung menampilkan atau menyembunyikannya.

**Tanda.** Saat `at` naik melewati sebuah [tanda](#tanda) di klipnya, `clip_mark` dikirim: `at length` sama dengan atau di atas tanda itu, dan sebelum tick ini di bawahnya. Saat turun tidak ada yang dikirim, dan saat naik lagi ia dikirim lagi. Tick pertama tidak mengirim apa pun, dan tidak ada `clip_completed` maupun `clip_cut`. Tanda dari nilai datang sesudah tanda dari klip sekali jalan, menurut urutan di file.

**Gerak minimal.** Nilai tanpa `still` langsung menampilkan angkanya: `at` adalah angkanya, dan `speed` 0. Yang punya `still` tetap di sana, angka apa pun yang diberikan, dan tidak mengirim tanda. Angkanya diingat dan berlaku lagi saat saklar dikembalikan. Klipnya sendiri tidak ditenangkan, karena ia menunjukkan sejauh apa sesuatu.

**Ia sudah sampai** saat `at` adalah angkanya, atau `still` bila itu yang berlaku, `speed` 0, dan `quiet` di atas 0,06.

Dari mana angkanya datang adalah urusan yang memberi perintah. `<bonekit-view>` mengambilnya dari penggeser, penanda kemajuan, atau guliran halaman; aturannya ada di [panduan](guide.md#mengikuti-sebuah-angka). Di dalam game, game yang memberikannya.

## Reaksi

Baru, dan masih bisa berubah. File [maskot](#maskot) atau benda bergambar bisa mengatakan sendiri klip mana yang menjawab apa yang terjadi padanya. Itulah daftar `on`, dan dengannya nomor versi formatnya 4. Empat kejadian punya nama: `click`, `double_click`, `hold` untuk tekan lama, dan `seen` untuk saat ia mulai terlihat.

**Perintah `react`** memainkan klip sebuah kejadian, dengan aturan yang sama seperti `play`. Jadi reaksi adalah klip sendiri seperti yang lain: ia memotong yang sedang berjalan, ia berada di atas semua [keadaan yang bertahan](#keadaan-yang-bertahan) dan [nilai](#nilai), dan sesudahnya semuanya terlihat lagi. Jawabannya tidak, dan tidak terjadi apa-apa, bila file tidak punya klip untuk kejadian itu atau bila `play` menolaknya.

**Bergiliran.** Kejadian dengan beberapa klip memainkan yang pertama di kali pertama, yang berikutnya di kali berikutnya, dan sesudah yang terakhir kembali ke yang pertama. Setiap kejadian menghitung sendiri. Jawaban tidak, tidak dihitung.

**Terlihat sekali.** `seen` hanya dijawab di kali pertama, dan sejak itu dengan tidak. Dengan `seen_again` di file, ia dijawab setiap kali.

Apa itu klik, berapa lama sebuah tekanan, dan kapan sesuatu terlihat adalah urusan yang memberi perintah. `<bonekit-view>` memberikannya sendiri; aturannya ada di [panduan](guide.md#reaksi-di-dalam-file). Di dalam game, game yang memberikannya.

## Mengikuti sebuah titik

Baru, dan masih bisa berubah. Mata, kepala, dan badan mengejar sebuah titik: mouse di halaman web, atau seseorang di dalam game. Perintah `look x y` memberikan titiknya, di dunia, sampai `look` berikutnya; `look off` mengakhirinya. Titik yang bukan dua angka berhingga sama dengan `look off`. Yang memberi perintah memberikannya lagi saat titiknya bergerak.

**Yang mengikuti** tertulis di `follow` di dalam file, hanya di file [maskot](#maskot) atau benda bergambar, dan dengannya nomor versi formatnya 5:

| Isian | Arti |
|---|---|
| `from` | Dari mana ia memandang, di dalam gambar |
| `reach` | Jarak, dalam unit gambar, yang sejak itu ia tidak bergerak lebih jauh |
| `forget` | Detik tanpa gerakan sesudah pointer tidak menarik lagi. Ini urusan yang memberi perintah, runtime tidak melakukan apa pun dengannya |
| `moves` | Sebuah daftar: `channel`, yaitu `look`, sudut sebuah tulang, atau tempatnya; `most`, dua angka, sejauh apa ia bergerak untuk titik di kanan dan untuk titik di bawah; dan `delay` dalam detik |

File tanpa `follow` yang punya mata tetap bisa melakukannya bila diperintah, juga karakter untuk game. `from` lalu adalah tengah kedua matanya dan `reach` dua kali tingginya di atas tanah. Dua hal bergerak: `look` dengan `most` 1, 1 dan `delay` 0,12, dan tulang wajah dengan 0,3. Maskot memiringkan kepalanya 6 derajat untuk titik di samping; karakter untuk game, yang berdiri menyamping, mengangguk 9 derajat untuk titik di bawah. Tanpa `follow` dan tanpa mata tidak ada yang mengikuti, dan jawaban perintahnya tidak.

**Arahnya.** Titik itu dibawa ke dalam gambar: dikurangi tempat karakter, dibagi `size`, dan dibalik selama ia menghadap kiri. Dengan `far = (titik - from) / reach` dan panjangnya `l`:

`aim = far (2 - l)` bila `l` di bawah 1, selain itu `far / l`

Jadi ia tidak pernah lebih panjang dari 1, bernilai 0 tepat di tempat ia memandang, dan berubah di sana tanpa lompatan.

**Di setiap tick,** untuk setiap entri `moves`: tiga angka mengejar `aim.x`, `aim.y`, dan 1 selama ada titik, dan mengejar 0, 0, dan 0 selama tidak ada. Masing-masing juga punya kecepatan, dan keduanya berawal di 0. Dengan `rate = 2 / delay`, `delay` paling sedikit 0,01, dan `left = exp(-rate dt)`:

```
off = at - goal
push = speed + rate off
at = goal + (off + push dt) left
speed = (speed - rate push dt) left
```

Ia mulai dengan lembut, sampai dengan lembut, dan bila berangkat dari diam tidak pernah melewati tujuannya. Begitu ketiganya lebih dekat dari 0,0005 dan lebih lambat dari 0,005, semuanya berada di tujuan dan diam.

Karakter yang kalah tidak mengikuti apa pun: seolah-olah tidak ada titik. Hit stop menahan ini seperti semua yang lain.

**Di dalam pose** ia datang sesudah nilai, keadaan yang bertahan, dan klip sekali jalan, dan sebelum rantai, sehingga yang bergantung pada kepala ikut berayun. `x`, `y`, dan `on` adalah ketiga angka itu:

- Sebuah tulang berputar `most.x x + most.y y` derajat lebih jauh, atau tempatnya bergeser `most.x x`, `most.y y`. Nilainya ditambahkan. Jadi klip atau keadaan yang memutar kepala memutarnya dari tempat ia berada karena mengikuti, dan tidak ada lompatan di awal maupun di akhirnya.
- Mata tidak bisa memandang dua hal. Keadaan yang bertahan atau klip sekali jalan yang punya track untuk `look` memegangnya, sejauh ia diletakkan di atas pose. [Nilai](#nilai) dengan track seperti itu memegangnya utuh, dan `free` lalu 0. Selain itu `free` adalah hasil kali `1 - smooth(0, 1, bobot)` dari semuanya. `way` adalah `x, y` dikurangi 0,2 kali `x, y` dari entri `moves` berikutnya, bila ada, dan dipotong ke panjang 1. Lalu `look = look (1 - on free) + way most free`. Jadi mata bergerak lebih dulu, dan kembali sedikit begitu kepala sudah menyusul.

Keadaan yang sedang bertahan tetap berjalan, begitu juga mengikuti, di bawah dan sesudah setiap klip.

**Gerak minimal.** Tidak ada yang mengikuti: semua angka dan kecepatan langsung 0, juga di tick saat saklar diganti. Titiknya diingat dan berlaku lagi saat saklar dikembalikan.

**Batas.** Program yang menulis file memastikan `most` tetap di dalam batas sendi: paling banyak 45 derajat, dan tidak pernah lebih dari batas sebuah rantai.

Kapan sebuah pointer dihitung, dan berapa lama, adalah urusan yang memberi perintah. `<bonekit-view>` memberikannya sendiri; aturannya ada di [panduan](guide.md#mengikuti-pointer). Di dalam game, game yang memberikannya.

## Sinyal

| Sinyal | Kapan |
|---|---|
| `attack_started` | Serangan atau satu pukulan rangkaian mulai |
| `hit_started`, `hit_ended` | Area pukulan aktif dan mati. Keduanya tidak ada bila serangan terpotong sebelumnya; `hit_ended` datang bila terpotong di tengahnya |
| `hit target` | Sekali untuk setiap target dan serangan |
| `attack_finished` | Selesai atau terpotong. Sekali untuk setiap `attack_started` |
| `hurt_finished` | Sentakan selesai atau terpotong |
| `blocked` | Pukulan mengenai tangkisan |
| `stun_finished` | Pusing selesai, juga karena `defeat` |
| `defeat_finished` | `defeated` mencapai saat terakhirnya |
| `revived` | `get_up` selesai |
| `clip_mark mark clip` | Klip sendiri melewati salah satu [tandanya](#tanda), atau sebuah [nilai](#nilai) melewatinya saat naik |
| `clip_completed clip` | Klip sendiri mencapai panjangnya |
| `clip_cut clip` | Klip sendiri terpotong sebelum panjangnya |
| `clip_finished clip` | Klip sendiri selesai atau terpotong. Tepat sesudah `clip_completed` atau `clip_cut`, yang salah satunya selalu datang dulu |
| `landed`, `footstep leg` | Lihat di atas |

**Seketika** datang `attack_started`, `blocked`, dan `hit`: ketiganya milik perintah yang menyebabkannya. Semua yang lain dikirim bersama di dekat akhir tick, menurut urutan terjadinya. Jadi klip sendiri yang dipotong serangan melaporkan akhirnya sesudah `attack_started`. `attack again` adalah pengecualian: ia mengirim dulu sisa kabar serangan lama, beserta `attack_finished`, sebelum `attack_started` miliknya.

**Game boleh memberi perintah saat diberi tahu sebuah sinyal.** Perintah itu langsung berlaku, untuk sinyal sesudahnya dan untuk pose tick ini. Yang karena itu harus dikirim di dekat akhir tick datang di tick berikutnya.

## Pose

Pose dibuat sesudah sinyal, dengan urutan ini:

1. [Gerak dasar](#gerak-dasar) memberi nilai ke setiap saluran.
2. [Langkah](#langkah) menggerakkan telapak.
3. Klip dari [nilai](#nilai) diletakkan di atasnya.
4. [Keadaan yang bertahan](#keadaan-yang-bertahan) diletakkan di atas itu.
5. Klip sekali jalan diletakkan di atas itu.
6. Yang [mengikuti sebuah titik](#mengikuti-sebuah-titik) ditambahkan.
7. Saat menghadap kiri, [kedua sisi bertukar](#menghadap-kiri).
8. [Rantai](#rantai) berayun.
9. [Telapak menapak](#telapak-yang-menapak) dan kaki menekuk.
10. [Wajah](#wajah) mengikuti.

`format.md` menjelaskan nilai sebuah track di suatu waktu. Klip berulang mulai lagi saat mencapai panjangnya; yang lain bertahan di nilai terakhirnya.

### Gerak dasar

Setiap gerak menampilkan satu klip atau campuran. Klip yang dicampur sebesar `w` menyumbang `w` kali nilainya. Saluran yang tidak digerakkan sebuah klip bernilai `rest` di sana.

| Gerak | Klip |
|---|---|
| `idle`, `crouch`, `land` | Klip dengan nama itu |
| `walk` | `walk` dan `run` menurut bagian lari, dan di atas keduanya `brake` menurut bagian rem |
| `air` | Dengan `f` = `v.y / 700`, ditahan antara -1 dan 1: `rise` di -1, `top` di 0, `fall` di 1, di antaranya dicampur. `f` tetap selama berdiri |

`walk` dan `run` ditempatkan oleh langkah: di detik `(fase mod loops) cycle`. Keduanya selalu seirama dengan telapak dan satu sama lain.

### Perpindahan gerak dasar

Di akhir setiap tick dipilih gerak berikutnya: baris pertama yang cocok. Ia masuk perlahan selama detik yang tertulis, dengan laju tetap, sementara yang lama tetap berjalan dan memudar. **Perpindahan menunggu sampai peralihan sebelumnya selesai.** Sebuah gerak mulai dari saat pertama klipnya, di tick sesudah pilihan itu, dengan bobot satu tick.

| Dari | Ke | Kapan | Peralihan |
|---|---|---|---|
| `idle`, `walk` | `air` | Di udara lebih dari 0,08 detik | 0,12 |
| `idle`, `walk`, `land` | `crouch` | Ancang-ancang untuk lompat | 0,07 |
| `land` | `air` | Di udara lebih dari 0,08 detik | 0,12 |
| `idle` | `walk` | Bergerak | 0,2 |
| `walk` | `idle` | Berdiri dan tidak bergerak | 0,25 |
| `crouch` | `air` | Tidak berdiri | 0,07 |
| `crouch` | `walk` | Bergerak | 0,2 |
| `crouch` | `idle` | Tidak lagi ancang-ancang untuk lompat | 0,25 |
| `air` | `land` | Berdiri | 0,04 |
| `land` | `walk` | Bergerak dan pendaratannya selesai | 0,2 |
| `land` | `idle` | Klipnya habis dalam 0,3 detik | 0,3 |

*Bergerak* berarti: berdiri, tidak ancang-ancang, bisa bertindak, dan `|want|` > 0,1 atau `s` > 0,1 `walk`. Detik yang selisihnya di bawah 0,00001 dianggap sama di sini.

### Klip sekali jalan di atasnya

Dari yang paling lama ke yang terbaru, masing-masing menggerakkan saluran yang punya track menuju nilainya, sebesar `smooth(0, 1, bobot)`. Yang berulang mulai lagi saat mencapai panjangnya.

Saluran di `lower` mengikuti lebih lemah: sebesar bagian tanah kali satu dikurangi bagian langkah. Jadi langkah memegang kaki selama berjalan, dan lompatan memegangnya di udara. Klip dengan `air` sebaliknya: sebesar satu dikurangi bagian tanah.

**Bagian tubuh.** Sebuah bagian tampil menurut nilai `rest`-nya, [nilai](#nilai), dan [keadaan yang bertahan](#keadaan-yang-bertahan), kecuali klip sekali jalan punya track untuknya: di atas 0,5 ia tampil. Klip sekali jalan yang sudah diakhiri masih berlaku untuk bagian tubuh selama bobotnya di atas 0,5.

**Yang memudar.** Seberapa banyak yang terlihat dari sebuah tulang, bagian tubuh, bagian wajah, atau mata adalah angka seperti yang lain, dari 0 sampai 1. Klip mencampurnya, [nilai](#nilai), [keadaan yang bertahan](#keadaan-yang-bertahan), dan klip sekali jalan menimpanya menurut bobotnya, dan [gerak minimal](#gerak-minimal) memperlakukannya sama. Ia tidak ada di `lower`, dan tidak digerakkan oleh yang mengikuti sebuah titik. [Rupanya](#yang-terlihat-sebagian) ada di bawah.

### Menghadap kiri

Gambarnya dicerminkan. Bila file punya `facing_left`, di dalam pose:

- setiap pasangan `bones` bertukar gerak: geseran dari tempat diamnya, sudut, dan skala,
- untuk setiap pasangan `parts`, yang kedua tampil saat yang pertama seharusnya tampil, dan yang pertama disembunyikan. Saat menghadap kanan yang kedua disembunyikan.
- kedua anggota pasangan juga bertukar seberapa banyak mereka terlihat, bila mereka memudar.

### Rantai

Rantai tertinggal lalu berayun terus. Setiap tulang rantai menyeret satu partikel di ujungnya. Dengan `moved`, perpindahan sejak pose terakhir dalam unit, ke depan positif di x dan ke bawah di y; untuk setiap tulang dari pangkal rantai ke ujungnya:

1. `goal` adalah tempat ujungnya di pose sejauh ini, dalam ruang gambar.
2. Partikel baru mulai di `goal` dengan kecepatan 0.
3. Tempatnya dikurangi `moved drag`. Kecepatannya bertambah `(goal - tempat) stiffness dt`, lalu menyusut dengan faktor `exp(-damping dt)`. Tempatnya bertambah `kecepatan dt`.
4. Tulangnya berputar sebesar sudut dari `goal` ke partikel, dilihat dari sendinya, ditahan antara -`limit` dan `limit` radian.

Bila `moved` lebih panjang dari 150 unit, karakter dipindahkan dan bukan bergerak: saat itu nilainya dianggap 0, dan semua telapak melupakan tempat berdirinya.

### Telapak yang menapak

Telapak yang diletakkan pose di tanah tetap di tempatnya di dunia, juga selama klip bercampur. Ia mengingat satu titik di dunia, geseran dari pose, dan sejauh mana ia melangkah kembali ke tempatnya. Untuk setiap kaki menurut urutan di file, dengan telapak dari pose di `x`, `y`:

- **Sedang melangkah:** berlanjut sebesar `dt / 0.17`. Geserannya adalah geseran saat mulai kali `1 - smooth(0, 1, langkah)`, dan telapak terangkat `20 sin(pi langkah)` unit. Langkahnya selesai di 1 atau bila tidak ada tanah. Lalu, bila berdiri, telapak mengambil titik tempat ia sedang tergantung.
- **Menapak:** karakter berdiri, `y` lebih rendah dari 2,5 unit di atas `ball`, dan `turn` bernilai 1 atau -1. Tanpa titik, ia mengambil `x` ditambah geserannya. Titiknya mundur `moved.x`, dan geserannya adalah titik dikurangi `x`. Bila geserannya lebih besar dari 40 unit selama karakter bergerak atau ancang-ancang, atau 7 selain itu, dan kurang dari separuh kaki sedang melangkah, ia mulai melangkah.
- **Selain itu** ia tidak punya titik, dan geserannya menyusut dengan faktor `exp(-16 dt)`.

Telapaknya lalu berada di `x` ditambah geseran.

**Kaki** mengikuti telapak, dihitung di ruang tulang di atas paha, sehingga gepeng di atasnya ikut benar. Dengan tiga bagian `a` (paha), `b` (betis), dan `c` (telapak, sampai `ball`) seperti saat diam:

1. `yaw` adalah skala x telapak: tandanya, dan paling kecil 0,6. `c.x` dikalikan dengannya. Ini memutar telapak dan lutut dari mengarah ke depan menjadi ke belakang.
2. Pergelangan adalah telapak dikurangi `c`, diputar sebesar sudut telapak.
3. Kaki direntangkan bila pergelangan lebih jauh dari pinggul daripada 0,985 panjangnya, paling banyak sampai 1,35.
4. Lutut menekuk ke sisi `bend yaw` sehingga paha dan betis mencapai pergelangan. Jaraknya ditahan antara selisih kedua panjang ditambah 8 dan jumlahnya dikurangi 0,01.
5. Tulang telapak mengarah dari pergelangan ke telapak, dengan skala `yaw`, 1 kali panjang yang tersisa, dibagi panjang `c`.

## Wajah

Enam nilai datang dari klip: `look` (dua angka), `lid`, `lid_bend`, `brow`, `mouth`, `pupil`. Kedipan adalah kunci `lid` di dalam klip, jadi tidak ada unsur acak. Wajah menempel pada tulangnya.

| Bagian | Tempat |
|---|---|
| Setiap mata, alis, dan bagian wajah | Tempatnya ditambah `look depth` |
| Mata | Lebarnya dikali `1 + look.x turn` |
| Iris | Tempatnya ditambah `look eye_travel`, lebarnya dikali `width` |
| Pupil | Diskalakan `pupil` di x dan `mix(1, pupil, 0.5)` di y |
| Kelopak atas | Lebih rendah `mix(-4, drop, lid)` |
| Kelopak bawah | Lebih rendah dari yang atas sebesar `mix(110, 2, smooth(0.5, 0.9, lid))` |
| Kedua kelopak | Setiap titik lebih rendah `bow (x / (48 width))^2`, dengan `x` jaraknya dari tengah dan `bow` = `mix(14, mix(-13, 18, lid_bend), smooth(0.1, 0.85, lid))` |
| Alis | Lebih rendah `10 lid - 11 brow`, diputar `-brow tilt` radian |
| `mouth_open` | Terlihat selama `mouth` > 0,04, diskalakan `mix(0.8, 1, mouth)` di x dan `mouth` di y |
| `mouth_closed` | Terlihat selain itu |

Putih mata, iris, pupil, kilau, dan kelopak hanya terlihat di dalam topeng matanya.

## Efek

Sebuah efek milik klip-klip di `clips`. Selama salah satunya berjalan, `t` adalah waktu klip dikurangi `start`. Di bawah 0 tidak ada yang tampil. Gambar nomor `floor(t / step)` tampil; efek berulang mulai lagi sesudah gambar terakhir, yang lain selesai. Dengan `done` = bagian pecahan dari `t / (step x banyaknya gambar)`, gambarnya diputar `mix(turn[0], turn[1], done)` derajat dan diskalakan `mix(grow[0], grow[1], done)` di sekitar `at`.

**Semburan kena.** Efek terakhir yang memuat `hit` di `clips` tampil di tempat pukulan mengenai sasaran. Setiap `hit` memulainya lagi. Tempatnya di dunia adalah tengah area pukulan, ditambah, ke arah hadap, setengah jarak dari sana ke target, tetapi tidak di bawah 0, ditambah 0,2 lebar areanya. Ia tetap di sana sampai gambarnya habis.

**Bayangan** berada di tanah terakhir yang dipijak karakter. Dengan `height` = jaraknya dari sana / 260 px, ditahan antara 0 dan 1: skala `k mix(1, 0.6, height)`, kepekatan `mix(1, 0.45, height)`.

### Debu

Debu digambar dengan gambar `dust` di file; tanpa itu tidak ada debu. `half` adalah angka pertama `shadow.half`, dan `small` = `size` di file / 0,8, paling besar 1.

| | Mendarat | Jejak |
|---|---|---|
| Kapan | Bersama `landed` | Selama berdiri, `s` > `walk`, dan bagian rem di atas 0,5 atau bagian lari di atas 0,4 |
| Kepulan | `half / 12`, dibulatkan, sedikitnya 6, sekaligus | Setengahnya, sedikitnya 4, tersebar merata dalam 0,35 detik, berulang terus |
| Tempat | Sampai `half` ke kedua sisi dan 2 ke atas dan bawah, di sekitar 4 px di atas tanah | Setengah lebarnya |
| Arah | Ke atas, sampai 80 derajat ke kedua sisi | Sama |
| Kecepatan | 60 sampai 170 | 20 sampai 69,7 |
| Ukuran gambar | 0,5 sampai 1,1 | 0,7 dari itu |
| Umur | 0,55 | 0,35 |

Tempat, kecepatan, dan ukuran dikalikan `k`; kecepatan dan ukuran juga dikalikan `small`. Kepulan jatuh dengan 120 `small` px per detik kuadrat dan tidak ikut bergerak bersama karakter. Ukurannya dikali 0,4 di awal, 1 di seperempat umurnya, dan 0 di akhir, dengan peralihan halus di antaranya.

**Acak.** Hanya di sini ada unsur acak. Runtime menerima benih, satu bilangan bulat 32 bit, dan mendapat kepulan yang sama untuk benih dan masukan yang sama. Pembangkitnya Mulberry32. `state` mulai dari benih, setiap langkah dipotong ke 32 bit, `>>` mengisi dengan nol:

```
state = state + 0x6D2B79F5
t = (state ^ (state >> 15)) * (state | 1)
t = t ^ (t + (t ^ (t >> 7)) * (t | 61))
number = (t ^ (t >> 14)) / 4294967296
```

Benih 1 memberi 0.6270739405881613, 0.002735721180215478, 0.5274470399599522. Setiap kepulan mengambil lima angka: tempat di x, tempat di y, arah, kecepatan, ukuran, masing-masing dari ujung rendah ke ujung tinggi rentangnya. Arah berjalan dari kiri ke kanan. Addon Godot memakai pembangkit milik Godot dengan benih baru setiap kali, jadi kepulannya satu per satu tidak termasuk data uji.

## Gerak minimal

Saklarnya tidak mengubah kecepatan, waktu, dan sinyal apa pun. Yang berubah hanya yang terlihat:

- Rantai tidak berayun. Sesudah saklar diganti, semua partikel mulai dari awal.
- `turn` langsung sama dengan arah hadap.
- Tidak ada yang [mengikuti sebuah titik](#mengikuti-sebuah-titik), sejak tick berikutnya.
- Tidak ada debu.
- Efek diputar dan diskalakan seperti di tengah jalannya. Yang berulang hanya menampilkan gambar pertamanya.
- Klipnya lebih tenang. Panjangnya tetap:

| Saluran | Di | Nilai |
|---|---|---|
| Skala tulang akar | Setiap klip | 1, 1. Tidak di `defeated` dan `get_up` bila y-nya berakhir di bawah 0,8 di `defeated`: tubuh yang jatuh dengan menjadi rata harus tetap terlihat |
| Sudut tulang di dalam rantai | Setiap klip yang memilikinya, dan setiap gerak dasar | Rata-rata `idle` |
| Semua kecuali `lid` | `idle` | Nilai di detik 0 |
| Semua kecuali `lid` dan bagian tubuh | `stun` | Rata-rata klip |
| Tempat batang tubuh, tulang pertama yang menempel pada akar | `walk`, `run` | Rata-rata klip |
| Sama | `land` | 0,4 jarak dari nilai terakhirnya ke setiap kunci, dan tidak pernah lebih tinggi dari nilai terakhir |

Baris pertama yang cocok berlaku. [Keadaan yang bertahan](#keadaan-yang-bertahan) dan [nilai](#nilai) punya aturannya sendiri. Rata-rata adalah rerata 24 nilai, di detik `n panjang / 24`. Gerak dasar memakai klip baru satu tick sesudah saklar diganti. Klip sekali jalan yang sedang berjalan tetap memakai klip saat ia mulai.

## Keluaran

Sesudah setiap tick runtime harus memberikan:

| Apa | Di bagian |
|---|---|
| Kecepatan yang dimintanya dari dunia | [Bergerak](#bergerak) |
| Sinyal, berurutan | [Sinyal](#sinyal) |
| State, arah hadap, apakah bisa bertindak, nomor pukulan | [State](#state) |
| Area pukulan, selama aktif | [Serangan](#serangan) |
| Setiap tulang: sudut, tempat, skala | [Pose](#pose) |
| Wajah dan bagian mana yang tampil | [Wajah](#wajah) |
| Rentangan gambar | [Bergerak](#bergerak) |
| Bayangan, efek, dan debu | [Efek](#efek) |

Yang digambar, dari belakang ke depan: bayangan, `skins` dengan wajah di belakang mesh nomor `below`, efek, debu.

### Yang terlihat sebagian

`fades` di file menyebut dengan saluran mana setiap benda memudar, dari yang terluar: semua yang membawanya dan miliknya sendiri. Tabelnya dijelaskan di `format.md`. Untuk setiap benda, dari belakang ke depan:

1. Saluran di atas 0,998 tidak dihitung: bendanya utuh.
2. Saluran terluar yang dihitung membentuk sebuah **kelompok**. Benda-benda yang berurutan dan sekelompok dilukis bersama, yang satu di atas yang sebelumnya, seolah-olah utuh, lalu gambar yang dihasilkan diletakkan dengan nilai saluran itu. Jadi yang tertutup bentuk lain tidak tembus.
3. Setiap saluran yang lebih dalam dan dihitung dikalikan ke alpha bendanya sendiri, di dalam kelompok, bentuk demi bentuk.
4. Bayangan tidak pernah masuk kelompok. Alphanya dikalikan dengan saluran yang membawa seluruh karakter.
5. Yang memudar bersama mata adalah iris, putih mata, kelopak, dan alisnya. Topengnya tetap utuh.
6. Benda di bawah 0,002, menurut kelompoknya atau alphanya sendiri, tidak dilukis.

Kelompok hanya satu tingkat, karena Godot tidak bisa menaruh satu kelompok di dalam yang lain. Kelompok yang berisi satu benda dengan satu bentuk dilukis tanpa gambar tersendiri: rupanya sama dan tidak menambah biaya. Selama semuanya utuh, tidak ada kelompok yang dibuat. Efek dan debu tidak memudar.

## Kebetulan

Hal-hal yang dilakukan addon karena cara kerja Godot.

| Apa | Kontrak? |
|---|---|
| Perpindahan gerak dasar menunggu peralihan sebelumnya, jadi bisa terlambat sampai 0,3 detik | **Ya.** Mudah dilakukan, dan tanpa itu tiga klip harus bercampur |
| Jam `brake` mulai saat mulai berjalan, dan hanya berjalan selama bagian remnya di atas 0,00001 | **Ya.** Klipnya berulang, dan ini terlihat |
| `rise`, `top`, dan `fall` masing-masing punya jam yang berjalan, dan mulai lagi bersama udara, hanya selama bagiannya di atas 0,00001. Yang masuk belakangan meneruskan lompatan sebelumnya | **Ya.** Klipnya berulang, dan ini hampir tidak terlihat |
| Di tick pertama karakter belum berada di tanah | **Ya,** lewat jawaban pertama dunia. Tidak ada yang terlihat darinya |
| Gerak dasar mengganti klipnya satu tick sesudah `reduced_motion` diganti | **Ya.** Rantai yang mulai berayun lagi berangkat dari sana |
| Klip sendiri melaporkan akhirnya sesudah `attack_started` yang memotongnya | **Ya** |
| Di tick terakhir peralihan, gerak lama masih menyumbang 0,00001 dari nilainya | Tidak. Ini di bawah toleransi |
| Tempat dan kecepatan berukuran 32 bit, sehingga sebuah bagian bisa berhenti di 0,99999996 dan bukan 1 | Tidak, tetapi dunia di data uji memilikinya, lihat di bawah |
| Tulang tanpa saluran apa pun menyimpan apa yang dilakukan tick sebelumnya | Tidak. Program ini tidak menulis file seperti itu |
| `attack again` mengirim `attack_finished`, dan game memulai serangan lain sebelum perintah itu kembali | Tidak. Yang berlaku hanya urutan sinyalnya |
| Badan bergerak sedikit kurang dari yang diminta, selisih sehelai rambut | Tidak. Itu urusan dunia |

## Data uji

`tests/runtime/` berisi satu file teks untuk setiap karakter contoh: apa yang diperintahkan game, apa jawaban dunia, dan apa hasil addon. Kirana, Gupala, dan Raka berkaki dua, Oren berkaki empat. Jalak dan Naga punya tubuh sendiri, `body = "own"`; Naga tidak punya kaki sama sekali. Kirana punya rangkaian tiga pukulan dan `facing_left`. Kirana dan Naga juga melewati seluruh [tangga](#tangga), setiap state terhadap setiap perintah. `_mascot.txt` adalah [maskot](#maskot) dari templat, `characters/_mascot`, `_switch.txt` serta `_loader.txt` adalah kedua benda bergambar, dan `_states.txt` adalah maskot yang sama dengan [keadaan yang bertahan](#keadaan-yang-bertahan), [reaksi](#reaksi), [tanda](#tanda), dan [follow](#mengikuti-sebuah-titik) dari `tests/states.toml`. `_values.txt` adalah yang itu ditambah [nilai](#nilai) dari `tests/values.toml`. `_fades.txt` adalah maskot dengan keadaan itu dan yang memudar di `tests/fades.toml`, dan `_ghost.txt` adalah Kirana dengan `tests/fades-game.toml`. Semuanya dibangun sendiri oleh skripnya.

### Susunan

Baris yang diawali `#` adalah komentar. Angka punya paling banyak enam digit di belakang koma, ditulis dengan titik.

`[scene nama]` memulai satu adegan dengan karakter baru, di 0 0, menghadap kanan, dengan setelan dari filenya. Setiap adegan berjalan dengan tick 1/60 detik. Baris sesudahnya diawali nomor tick-nya, dihitung dari 1, dan berurutan. Tick tanpa baris adalah tick biasa.

| Baris | Arti |
|---|---|
| `5 do hurt -300 0 : yes` | Sebuah [perintah](#perintah) sebelum tick 5, dengan jawabannya bila ada. Juga `size s`, `calm 1` atau `calm 0` untuk `reduced_motion`, `set hover 1` atau `set hover 0`, `value sun 0.4`, `react click`, dan `look 900 -300` atau `look off` |
| `5 world x y vx vy floor` | Jawaban dunia di tick 5. `floor` bernilai 1 atau 0. Untuk tick tanpa baris ini lihat di bawah |
| `5 say hit a` | Sinyal di tick 5. Semuanya ada, berurutan. Yang dikirim perintah seketika berada sesudah perintahnya |
| `5 answer hit_stop 0.07` | Perintah yang diberikan game saat diberi tahu sinyal di baris sebelumnya |
| `5 is walk 1 1 0` | Mulai dari sini: state, arah hadap, bisa bertindak, nomor pukulan. Berlaku sampai baris seperti ini berikutnya |
| `5 see` | Apa yang terlihat sesudah tick 5, di baris-baris sesudahnya, yang tidak bernomor |

**Dunia tanpa baris.** Karakter bergerak sejauh kecepatannya kali 1/60. Bila sebelumnya berdiri dan `vy` tidak negatif, ia tetap di ketinggiannya, `vy` menjadi 0, dan ia masih berdiri. Selain itu ia tidak berdiri. Tempat dan kecepatan dibulatkan ke 32 bit. Ini penting: pada 60 tick per detik bagian lari berjalan 1, 0,9, 0,8, dan seterusnya, dan digit terakhirnya menentukan di tick mana nilainya 0,5.

Di tick yang ditahan hit stop, dunia tidak ditanya.

| Baris sesudah `see` | Arti |
|---|---|
| `place x y vx vy` | Di dunia, px dan px per detik |
| `rig x y` | Rentangan gambar, tanpa `size` |
| `shadow y skala kepekatan` | `y` dalam px di bawah karakter |
| `trail` | Hanya bila ada jejak debu |
| `hit kiri atas lebar tinggi` | Hanya selama area pukulan aktif. Dalam px dari karakter |
| `effect nama gambar sudut skala x y` | Untuk setiap efek yang tampil, menurut urutan di file. Derajat, dan unit di gambar |
| `bone nama sudut [x y [sx sy]]` | Terhadap induknya, dalam derajat dan unit. Tanpa `x y` ia di tempatnya di file, tanpa `sx sy` skalanya 1 |
| `face look.x look.y lid lid_bend brow mouth pupil` | |
| `hidden bagian ...` | Bagian yang punya saluran dan tidak tampil, menurut abjad. Hanya bila ada |
| `fade nama seberapa` | Satu untuk setiap saluran yang memudar, menurut urutan di file |

Tempat, skala, sudut, dan potongan wajah serta mesh mengikuti angka-angka ini. Gambarnya dibandingkan oleh `tests/pictures.sh`.

### Toleransi

Kata, bilangan bulat, dan tick saat sesuatu terjadi harus sama. **Angka sesudah `see` boleh berbeda 0,02** derajat, unit, px, atau apa pun satuannya, dan selisih satu putaran penuh adalah sudut yang sama. Batas inilah yang berlaku untuk `crates/play` sejak ia ada: jauh di bawah yang terlihat mata, dan jauh di atas akibat pembulatan.

| Asal selisih | Besarnya |
|---|---|
| File memuat tiga digit di belakang koma | 0,0005 |
| Dunia tanpa baris | Sampai 0,001 px, di atas itu tick-nya punya baris |
| Godot menyimpan tulang dalam 32 bit | Umumnya sampai 0,001 |
| Rantai dan telapak yang mengingat semua ini | Sampai 0,02, lihat di bawah |

Tulang rantai yang partikelnya lewat tepat di samping sendinya berputar beberapa derajat hanya karena beda di digit terakhir. Tidak ada toleransi yang bisa membedakannya dari kesalahan. Karena itu data ini hanya melihat bila setiap partikel sudah berjarak lebih dari 15 unit dari sendinya selama 8 tick, dan pengamatan yang jatuh di saat seperti itu datang sedikit lebih lambat.

### Membuatnya lagi

```sh
tests/runtime.sh            # Godot memainkan semuanya lagi, dan gagal bila berbeda dari tests/runtime/
tests/runtime.sh --write    # menulis tests/runtime/ lagi, sesudah perubahan yang memang dimaksud
```

`tests/check.sh` menjalankan yang pertama, jadi perubahan di addon yang mengubah perilaku karakter tidak bisa terlewat. File dibandingkan baris demi baris: kata harus sama, angka boleh berbeda 0,002, sebesar yang bisa dilakukan prosesor lain. Skrip ini juga membuktikan bahwa ia akan menyadarinya: kecepatan lari yang salah 2 persen harus gagal.

`tests/core.sh` menahan inti Rust di dalam Godot pada file yang sama, dengan toleransi di atas.

Siapa pun yang sengaja mengubah perilaku mengubahnya di sini, di addon, dan di setiap runtime lain, dalam pull request yang sama.
