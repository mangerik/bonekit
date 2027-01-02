# Fitur Bonekit

[English](../features.md) · **Bahasa Indonesia**

Daftar lengkap kemampuan Bonekit saat ini. Semua yang tertulis di sini sudah ada. Karakter dibangun oleh program Rust `bonekit` dan dimainkan di Godot; perilakunya diperiksa oleh `tests/check.sh`, dan hasilnya dibandingkan dengan prototipe oleh `tests/compare.sh`. Yang belum ada ditulis terpisah di [bagian akhir](#yang-belum-ada).

Cara memakai tiap fitur dijelaskan di [guide.md](guide.md).

## Ringkasan

| Bidang | Yang didapat |
|---|---|
| [Membuat karakter](#membuat-karakter) | Gambar SVG dan satu file data menjadi karakter siap pakai di Godot dengan satu perintah |
| [Gambar](#gambar) | Vektor sungguhan, garis luar otomatis, tetap tajam di ukuran berapa pun |
| [Gerakan bawaan](#gerakan-bawaan) | Sebelas gerakan siap pakai untuk tubuh dua kaki, empat kaki, dan kerangka sendiri |
| [State dan perpindahannya](#state-dan-perpindahannya) | Perpindahan diatur kondisi fisik karakter, dengan aturan prioritas antar aksi |
| [Pertarungan](#pertarungan) | Tiga jenis serangan, serangan beruntun, tangkis, pusing, kena, kalah, dan bangun |
| [Gerak sekunder dan wajah](#gerak-sekunder-dan-wajah) | Rambut, ekor, dan kain berayun; mata, alis, dan mulut bergerak |
| [Gerak minimal](#gerak-minimal) | Satu sakelar yang meredam gerak yang tidak perlu |
| [Efek](#efek) | Tebasan, ledakan kecil saat kena, dan debu |
| [Antarmuka skrip](#antarmuka-skrip) | Enam belas fungsi dan tiga belas sinyal untuk mengendalikan karakter dari game |
| [Alat bantu](#alat-bantu) | Pemeriksaan otomatis, penampil gerakan, perekam, dan pengukur kelancaran |

## Membuat karakter

- **Satu perintah.** `bonekit build` membaca `drawing.svg` dan `character.toml`, lalu menulis satu file karakter (`.bonekit`) yang diimpor Godot sebagai scene.
- **Gambar dari alat mana pun.** Karakter digambar sebagai SVG biasa. Setiap grup bernama di gambar menjadi satu bagian tubuh, di layer mana pun letaknya. Ekspor dari Inkscape dan Figma dibangun tanpa disunting tangan; bentuk ekspor Affinity baru diuji dengan tiruan.
- **Satu file data.** Titik sendi, urutan tumpuk, kaki, wajah, dan gerakan ditulis di satu file teks, sehingga bisa disimpan dan dibandingkan di git.
- **Satu program, tanpa memasang apa pun.** Siap unduh untuk macOS, Windows, dan Linux, dengan checksum. File untuk Windows dan untuk Mac dengan Intel masih alpha: berjalan di mesin uji. Satu orang sudah membuka editornya di komputer sungguhan dengan Windows 10; di Mac sungguhan dengan Intel belum ada yang mencobanya. Addon Godot berupa zip yang dibuka di dalam proyek.
- **Mulai dari templat.** `bonekit new nama` membuat folder karakter terkecil yang sudah bisa semua gerakan. Tersedia juga enam karakter lengkap untuk ditiru.
- **Atau maskot.** `bonekit new nama --mascot` membuat karakter yang hanya berdiri dan memainkan klip menurut namanya: ia diam, dan punya klip yang cocok untuknya. Gunanya untuk halaman web, aplikasi, menu, atau merek, dan ia tidak dimintai apa pun yang hanya dibutuhkan game. Ia main di pemutar web dan di Godot, dan berdiri di mana pun ia diletakkan. Editor hanya menampilkan yang dimilikinya, dan agent diberi tahu bahwa ia maskot. [Perbedaannya](guide.md#maskot).
- **Maskot dari sebuah gambar.** `bonekit new nama --mascot --picture queen.png` menjiplak PNG berwarna rata menjadi bidang-bidang, sehingga maskotnya dimulai sebagai gambar itu sendiri. Agent lalu memotongnya menjadi bagian, dan `bonekit look --picture` menampilkan keduanya berdampingan dan menyebut di berapa dari 100 tempat keduanya tampak sama. Editor melakukannya bila sebuah gambar dikirim bersama maskot baru. Foto dan lukisan tidak dijiplak. [Caranya](guide.md#mengikuti-gambar).
- **Bangun ulang otomatis.** `bonekit watch` membangun ulang setiap kali gambar atau data disimpan. Editor Godot dan pratinjau yang sedang terbuka memuat hasilnya sendiri.
- **Gambar tanpa Godot.** `bonekit look` melukis setiap klip di satu lembar, sampai empat klip saat demi saat, atau satu saat dalam ukuran besar dengan nama sendinya, dan menyebut isinya dengan kata-kata, disertai petunjuk dari `bonekit check`. Jendela dan kartu grafis tidak diperlukan. [Cara memakainya](guide.md#melihat-hasilnya).
- **Gerakan dari film.** `bonekit look` juga memotong film `.mp4` atau `.mov` menjadi beberapa saat beserta detiknya, di satu lembar, supaya agent atau orang bisa menirunya. H.264 dan H.265 dibacanya sendiri tanpa program lain, dan filmnya tetap di komputer Anda. Ini tiruan dengan melihat, bukan salinan persis. [Cara memakainya](guide.md#gerakan-dari-film).
- **Juga untuk agent AI.** `bonekit guide` memberi agent cara kerja, gaya gambar karakter contoh, dan aturan kedua file, langsung dari programnya. `bonekit new` meninggalkan penunjuk ke sana di folder baru. Setiap agent yang bisa menjalankan perintah bisa memakainya. [Cara kerjanya](guide.md#dengan-agent-ai).
- **Tulisan yang bisa diubah.** `bonekit text` menulis kata ke dalam gambar dengan salah satu dari delapan font. Hasilnya bentuk, jadi setiap halaman dan game menampilkannya tanpa font itu, dan tetap bisa ditulis ulang: kata, ukuran, atau font lain, sedangkan tempat, warna, dan gerakannya tetap. [Cara kerjanya](guide.md#tulisan-di-dalam-gambar).
- **Tersambung ke agent.** `bonekit mcp` adalah server Model Context Protocol dengan delapan alat. Ia bekerja di satu folder proyek, tanpa jaringan. Klien resmi untuk protokol yang sekarang dan yang sebelumnya diuji dengannya.
- **Kesalahan yang jelas.** Build menyebut file, nomor baris, dan nama bagian, tulang, atau klip yang salah. Yang benar ikut disebut: nama yang mirip, atau baris yang tinggal disalin. File lama tidak ditimpa selama masih ada kesalahan. `bonekit check` hanya memeriksa tanpa menulis apa pun.
- **Petunjuk.** `bonekit check` juga menunjuk hal yang bisa dibangun tetapi tampak seperti kelalaian: anggota badan yang masuk jauh ke tanah, bagian yang terlepas dari tubuh selama sebuah klip, klip yang tidak bergerak, bagian yang melintang terhadap tulangnya, bentuk besar yang polos, atau path milik karakter contoh. [Daftarnya](guide.md#kesalahan-dan-petunjuk).
- **Juga untuk program lain.** `--json` memberi kesalahan dan petunjuk dari `check` dan `build` sebagai satu objek. Setiap petunjuk menyebut kode, klip, dan bagiannya, dan objek itu menghitung bentuk dan warna di seluruh gambar dan di setiap bagian.
- **Build cepat.** Satu karakter dibangun dalam 8 sampai 57 ms di Mac M2 Pro.
- **Hasil yang tetap.** Sumber yang sama selalu menghasilkan file yang sama. Mac, Linux, dan Windows menulis byte yang identik, dan setiap sistem diuji terhadap file yang sama.
- **Format terbuka.** Isi file karakter dijelaskan di [format.md](../format.md) dan tidak memuat apa pun yang khusus Godot.
- **Perilaku terbuka.** [runtime-spec.md](runtime-spec.md) menjelaskan apa yang dilakukan karakter di dalam game: bagaimana klip bercampur, apa memotong apa, bagaimana kaki melangkah, dan setiap sinyal. Data uji untuk keenam contoh menyertainya dalam teks biasa, untuk runtime dalam bahasa apa pun.
- **Runtime tanpa engine.** `crates/play`, dalam Rust, menerima perintah dan jawaban dunia, lalu memberikan apa yang digambar dan apa yang terjadi. Ia lolos seluruh data uji.
- **Karakter di halaman web.** Pemutar berukuran 160 KB memainkan karakter di sebuah kanvas, tanpa Godot: perintah, sinyal, dan gambarnya sama, termasuk wajah dan debunya. Ia mengikuti setelan gerak minimal dan beristirahat saat tidak terlihat. Mulai v0.1.0-alpha.8 ia siap diunduh, `bonekit-web-player.zip`, dengan halaman contoh; tidak perlu Rust. [Cara memakainya](guide.md#memasang-di-halaman-web).
- **Yang sudah jadi, tinggal ambil.** Baru, dan masih bisa berubah: sembilan belas benda bergambar, polos dan tanpa garis tepi: sakelar, kotak centang, slider yang ternyata anjing panjang, kemajuan, penanda muat, ikon, dan sebuah tombol. Saat diam semuanya biasa saja; begitu disentuh, ia menjadi seseorang selama sekitar satu detik. `bonekit new light --from switch` membuat folder Anda sendiri dan mencetak baris HTML-nya. Di dalamnya ada kotak centang, slider, bilah kemajuan, atau tombol yang asli, jadi keyboard, formulir, dan pembaca layar tetap bekerja. Setiap warna tertulis sekali di awal gambarnya, untuk diganti oleh Anda atau sebuah agent. Masing-masing paling besar 50 KB, 15 KB dengan gzip. [Cara mengambilnya](guide.md#yang-sudah-jadi-tinggal-ambil).
- **Atau benda bergambar untuk halaman web.** Baru, dan masih bisa berubah: `bonekit new nama --switch` atau `--loader` memulai sakelar atau penanda muat dalam file sekitar 28 KB, 8 KB dengan gzip. Ia diam sampai ada yang terjadi, dan selama diam pemutar tidak meminta satu frame pun. Ia punya kotak yang pas dengan halamannya dan tidak punya tulang yang harus ditulis. Tombol polos lebih baik dibuat dengan CSS. [Cara membuatnya](guide.md#sakelar-penanda-muat-dan-ikon-bergambar).
- **Di dalam tombol, dengan satu baris HTML.** Baru, dan masih bisa berubah: `<bonekit-view src="send.bonekit">` di dalam tombol atau tautan biasa memainkan klip saat hover, tekan, fokus, dan klik, dengan mouse, jari, dan keyboard. Tombolnya tetap milik halaman, juga saat filenya hilang. Berapa pun jumlahnya di satu halaman, semuanya berbagi satu konteks WebGL. [Cara memakainya](guide.md#di-dalam-tombol-atau-tautan).
- **Keadaan yang bertahan.** Baru, dan masih bisa berubah: `[state.hover]` bertahan selama mouse masih di sana, `[state.on]` menjadikan sakelar satu file yang menyala atau mati, dan maskot bisa "mendengarkan" atau "sibuk" selama halamannya mengatakan begitu. Beberapa boleh benar sekaligus, masing-masing datang dan pergi perlahan, dan yang diam tidak memakan apa pun. Di dalam tombol sebuah halaman, enam di antaranya mengikuti tombolnya sendiri; nama lain diaktifkan oleh halaman atau oleh skrip di Godot. [Cara memakainya](guide.md#keadaan-yang-bertahan).
- **Reaksi di dalam file.** Baru, dan masih bisa berubah: `[on]` menyebut klip yang menjawab klik, klik dua kali, tekan lama, dan saat ia mulai terlihat, atau beberapa klip yang bergiliran. Halamannya tidak membutuhkan skrip untuk itu. Halaman mendapat kabar saat klip selesai, saat klip terpotong, dan saat klip melewati sebuah tanda, misalnya saat untuk sebuah suara; Godot mendapat kabar yang sama sebagai sinyal. [Cara memakainya](guide.md#reaksi-di-dalam-file).
- **Mengikuti pointer.** Baru, dan masih bisa berubah: dengan satu baris `[follow]` mata sebuah maskot mengejar mouse atau jari, lalu kepalanya, lalu badannya, dan sesudah beberapa saat tanpa gerakan ia memandang ke depan lagi. Benda bergambar condong dengan bagian yang Anda sebut. Sejauh apa dan secepat apa tertulis di filenya, dan klip serta keadaan tetap berjalan di atasnya. Halaman atau game boleh memilih titiknya sendiri, di Godot untuk setiap karakter yang punya mata. [Cara memakainya](guide.md#mengikuti-pointer).
- **Mengikuti sebuah angka.** Baru, dan masih bisa berubah: `[value.nama]` menggerakkan gambar melalui sebuah klip dengan angka 0 sampai 1. Angkanya datang dari penggeser atau penanda kemajuan yang asli, sehingga keyboard dan pembaca layar tetap bekerja, dari guliran halaman, atau dari skrip. Gambarnya tepat di bawah jari, dan angka yang melompat dihaluskan. [Cara memakainya](guide.md#mengikuti-sebuah-angka).
- **Pemasangan sederhana.** Buka isi zip addon Bonekit di proyek Godot 4 dan bangun karakternya ke sana, lalu nyalakan addon itu sekali. Pengaturan render tidak perlu diubah. Addon hanya bekerja di editor; hasil ekspor game memuat scene biasa.

Bentuk SVG yang didukung: `path` dengan semua perintahnya termasuk yang memotong dirinya sendiri, lingkaran, elips, persegi dengan atau tanpa sudut bulat, poligon, garis, `use`, grup, semua `transform` termasuk `matrix()`, isian, garis, juga di belakang isian, garis putus-putus, transparansi, pemotongan dengan `clipPath`, serta gradasi lurus dan melingkar dengan `gradientTransform`. Gaya boleh ditulis sebagai atribut, `style`, atau CSS sederhana.

## Gambar

- **Vektor sungguhan.** Gambar diubah menjadi mesh poligon, bukan gambar bitmap. Karakter tetap tajam saat kamera mendekat.
- **Garis luar otomatis.** Garis luar tiap bagian dibuat dari siluetnya, dengan tebal dan warna yang bisa diatur.
- **Garis luar gaya stiker.** Garis tambahan bisa dipasang di siluet seluruh badan saja, tanpa menebalkan garis di antara bagian.
- **Sambungan tanpa garis.** Garis luar satu bagian bisa diselipkan di bawah bagian lain, sehingga keduanya terlihat menyatu.
- **Tiga cara menempel ke tulang.** Bagian bisa kaku (kepala, topi), melengkung sepanjang rantai tulang (ekor, kuncir), atau menekuk di ketinggian tertentu (lengan, kaki).
- **Pakai ulang gambar.** Lengan dan kaki sisi jauh memakai gambar sisi dekat dengan geseran dan warna yang berbeda.
- **Tepi halus di ukuran kecil.** Karakter yang tampil kecil dibangun dengan tepi yang lebih lebar supaya tidak bergerigi.
- **Kiri tetap kiri.** Berbalik arah mencerminkan gambar, tetapi Anda bisa menyebut apa yang tetap di sisinya: bekas luka, huruf, atau tangan yang memegang senjata beserta lengan yang memukul.
- **Ukuran bisa diubah saat game jalan.** Kecepatan dan langkah ikut menyesuaikan.
- **Ringan digambar.** Bagian yang berurutan digabung otomatis menjadi satu mesh.

## Gerakan bawaan

Karakter baru langsung punya semua gerakan di bawah, diambil dari pose bawaan jenis tubuhnya. Pemilik karakter hanya menulis bagian yang ingin diubah.

| Gerakan | Keterangan |
|---|---|
| Diam | Bernapas dan berkedip |
| Jalan dan lari | Dicampur halus menurut kecepatan nyata |
| Rem | Muncul saat berhenti mendadak atau berbalik ketika kencang |
| Lompat | Lima tahap: ancang-ancang, naik, puncak, turun, dan mendarat |
| Serang | Versi berdiri, berlari, dan di udara |
| Tangkis | Bertahan selama ditahan |
| Pusing | Terhuyung selama yang Anda tentukan |
| Kena | Tersentak, dengan dorongan yang bisa diatur |
| Kalah | Jatuh dan tetap tergeletak |
| Bangun | Berdiri lagi setelah kalah |

- **Dua jenis tubuh:** dua kaki dan empat kaki.
- **Atau kerangka sendiri.** Tulang apa saja, dengan nama apa saja dan berapa pun kakinya, juga tanpa kaki. Yang wajib hanya `root` dan satu batang tubuh. Seluruh badan bernapas, berjalan, melompat, memukul, jatuh, dan bangun dengan pose umum, dan Anda menulis apa yang hanya dimiliki makhluk itu, misalnya sayap. Contohnya seekor burung dan seekor ular.
- **Kaki menapak.** Langkah dihitung dari jarak yang benar-benar ditempuh. Telapak tidak meluncur di lantai pada kecepatan berapa pun.
- **Kecepatan dari langkah.** Kecepatan jalan dan lari diturunkan dari panjang langkah di klipnya, jadi gambar dan gerak selalu cocok.
- **Lompatan bisa diatur.** Kekuatan lompat dan gravitasi diatur per karakter, sehingga tinggi dan lama lompatan bisa disamakan dengan game.
- **Klip buatan sendiri.** Gerakan baru, misalnya melambai atau mengangguk, cukup ditulis di file data dan dipanggil dengan `play()`.
- **Gerakan siap pakai.** `bonekit move` menulis lambaian, anggukan, gelengan, tangan yang menunjuk, sorakan, berpikir, sedih, tidur, kaget, marah, tertawa, bersin, pusing, muncul, bergoyang, atau bergetar ke dalam file data, dipaskan ke sendi karakter Anda. Mulut dan mata yang dibutuhkan sebuah perasaan digambar untuk wajahnya sendiri. Yang tidak punya lengan melambai dengan sayap, kaki depan, atau kepalanya, dan yang tidak bisa dilakukan badannya tidak ditawarkan. Setelah itu masing-masing adalah klip biasa. [Cara kerjanya](guide.md#gerakan-siap-pakai).
- **Warna lain di satu klip.** `bonekit recolor` membuat karakter memerah saat marah, lalu kembali. Semua klip lain tetap seperti semula. Warna terang dan gelapnya ikut, sedangkan garis tepi, mata, dan pipi tetap. [Cara kerjanya](guide.md#warna-lain-di-satu-klip).
- **Tiga cara menulis gerak:** nilai tetap, kunci waktu dengan easing, dan gelombang untuk gerak berulang seperti napas dan ayunan.
- **Bagian bisa memudar.** Baru, dan masih bisa berubah: `"star.opacity" = [[0.0, 1], [0.2, 0]]` membuat sebuah bagian, tulang beserta semua yang ada di atasnya, mata, atau seluruh karakter muncul dan hilang perlahan, di klip, di keadaan, dan menurut sebuah angka. Ia memudar sebagai satu gambar, jadi tengkoraknya tidak tembus ke wajah, dan rupanya sama di editor, di halaman, dan di Godot. File yang memakainya membutuhkan pemutar dan addon dari versi yang sama atau lebih baru. [Cara menulisnya](guide.md#klip-gerak).

## State dan perpindahannya

Perpindahan state diatur oleh kondisi, bukan oleh urutan animasi. Ada dua lapis.

### Lapis gerak dasar

Lima state yang dijalankan state machine. Setiap perpindahan terjadi begitu syaratnya terpenuhi dan campuran dari perpindahan sebelumnya selesai, yang lamanya paling banyak 0,3 detik.

| Dari | Ke | Syarat |
|---|---|---|
| Diam | Jalan | Karakter bergerak di tanah |
| Jalan | Diam | Di tanah berhenti dan tidak sedang melompat, atau tidak bisa bertindak: pusing, kena, atau kalah |
| Diam, jalan, mendarat | Ancang-ancang | Lompat diminta |
| Ancang-ancang | Udara | Kaki lepas dari tanah |
| Ancang-ancang | Jalan, diam | Pukulan, pusing, atau kekalahan membatalkan lompatan |
| Diam, jalan, mendarat | Udara | Tidak menapak lebih dari 0,08 detik, misalnya jatuh dari tepi |
| Udara | Mendarat | Menyentuh tanah |
| Mendarat | Jalan | Bergerak dan pendaratan sudah selesai |
| Mendarat | Diam | Klip mendarat habis |

Di dalam state jalan, klip jalan, lari, dan rem dicampur menurut kecepatan. Di dalam state udara, pose naik, puncak, dan turun dicampur menurut kecepatan vertikal. Hanya satu perpindahan yang menunggu animasi habis: mendarat ke diam.

### Lapis aksi

Serang, tangkis, pusing, kena, kalah, bangun, dan klip sendiri dipicu dari skrip game dan dimainkan di atas gerak dasar. Aksi hanya mengubah bagian tubuh yang ditulisnya. Kaki dan pinggul tetap melangkah, sehingga satu klip serangan cukup untuk berdiri, berjalan, dan berlari.

Siapa memotong siapa mengikuti satu tangga. Yang lebih tinggi memotong yang di bawahnya, tidak pernah sebaliknya:

| Aksi | Memotong | Lamanya |
|---|---|---|
| Kalah | Semua yang di bawah | Sampai `revive()`, yang membangunkannya lagi |
| Kena | Pusing, serang, tangkis, klip sendiri | Selama klipnya |
| Pusing | Serang, tangkis, klip sendiri | Sekian detik menurut game |
| Serang | Tangkis, klip sendiri | Selama klipnya, atau sampai pukulan berikutnya dalam rangkaian |
| Tangkis | Klip sendiri | Selama ditahan |
| Klip sendiri | Tidak ada | Selama klipnya |

Pusing dan tangkis adalah keadaan, bukan gerakan sekali jalan: bila sebuah pukulan atau serangan sudah lewat dan keduanya masih berlaku, keduanya tampil lagi. Lompat dan lari berada di luar tangga dan tidak memotong apa pun: kaki mengikuti lompatan, badan menyelesaikan pukulan.

Keadaan saat ini bisa dibaca dengan `state()`. Nilainya salah satu dari `idle`, `walk`, `run`, `crouch`, `air`, `land`, `attack`, `block`, `stun`, `hurt`, `defeated`, `get_up`, atau nama klip sendiri. Akhir setiap aksi diberitahukan lewat sinyal.

## Pertarungan

- **Serangan memilih sendiri.** `attack()` memakai versi berdiri, berlari, atau udara sesuai keadaan karakter.
- **Serangan beruntun.** Pukulan yang saling menyambung bila `attack()` dipanggil lagi di saat yang tepat. Cukup tulis `[attack2]`, `[attack3]`, dan seterusnya, dan setiap klip menentukan kapan tekanan berikutnya berlaku.
- **Tangkis.** `block()` mengangkat tangkisan selama ditahan, juga sambil berjalan. Pukulan dari depan lalu tidak menyakiti: hanya mendorong sedikit dan mengirim sinyal `blocked`.
- **Pusing.** `stun(detik)` membuat karakter terhuyung dan tidak bisa bertindak selama itu.
- **Area pukulan otomatis.** Kotak pukulan hanya menyala pada rentang waktu yang ditulis di klip serangan, dan dibalik sendiri saat karakter menghadap kiri.
- **Satu pukulan, satu kena.** Setiap sasaran hanya dilaporkan sekali per serangan: body atau area jenis apa pun, juga yang tidak pernah bergerak, misalnya peti.
- **Serangan cepat.** `attack(true)` memotong serangan yang sedang jalan dan memulainya lagi, untuk game yang menyerang lebih cepat dari klipnya.
- **Rasa berat.** `hit_stop()` membekukan pose sekejap saat pukulan mengenai sasaran.
- **Lapisan fisika terpisah.** Sasaran pukulan diatur lewat `hit_mask`, sehingga karakter bisa dipukul tanpa saling menghalangi, dan lantai di lapisannya sendiri tidak ikut kena.
- **Senjata.** Senjata bisa selalu dipegang atau muncul hanya saat menyerang.
- **Kena, kalah, dan bangun.** `hurt()`, `defeat()`, dan `revive()` lengkap dengan sinyal selesainya.

## Gerak sekunder dan wajah

- **Rantai berayun.** Rambut, ekor, pita, dan kain mengikuti gerak tubuh dengan kelenturan, redaman, dan batas tekuk yang bisa diatur.
- **Mata.** Iris melirik, pupil membesar dan mengecil, kelopak menutup, dan kedipan terjadi sendiri.
- **Alis dan mulut.** Alis dari marah sampai heran, mulut dari tertutup sampai terbuka lebar.
- **Wajah menoleh.** Bagian wajah bergeser dengan kedalaman berbeda, sehingga kepala terasa berputar.
- **Ekspresi khusus.** Mulut meringis atau mata tertutup rapat bisa ditampilkan hanya di klip tertentu.

## Gerak minimal

- **Satu sakelar.** `reduced_motion` di satu karakter, atau `VectorCharacter.reduced_motion_everywhere` untuk seluruh game, juga saat game jalan. Untuk pemain yang sensitif terhadap gerakan dan untuk perangkat lemah.
- **Hanya yang tidak perlu yang hilang.** Bagian yang menggantung dan badan yang berdiri diam di tempat, tidak ada yang memipih atau naik turun, dan tidak ada debu. Kecepatan, lompatan, serangan, dan semua sinyal tetap di waktu yang sama.
- **Juga lebih ringan.** Menghemat sepersepuluh sampai seperempat waktu skrip dan animasi satu karakter.

## Efek

- **Efek gambar bergantian.** Tebasan dan gelombang muncul pada detik yang ditentukan di sebuah klip.
- **Efek kena.** Ledakan kecil muncul tepat di titik pukulan mengenai sasaran.
- **Debu.** Muncul saat mendarat, berlari, dan mengerem.
- **Bayangan.** Bayangan di tanah dibuat otomatis.

## Antarmuka skrip

Karakter dikendalikan dari skrip game lewat satu node. Tanpa skrip pun karakter bisa langsung dicoba dengan tombol panah, Shift, spasi, dan X.

| Fungsi | Kegunaan |
|---|---|
| `move(arah, lari)` | Bergerak, dengan kecepatan sebagian bila `arah` di antara 0 dan 1 |
| `jump()` | Lompat |
| `attack(ulang)` | Serang, atau melanjutkan rangkaian |
| `strike()` | Membaca pukulan keberapa yang sedang jalan |
| `block(nyala)` | Mengangkat dan menurunkan tangkisan |
| `stun(detik)` | Membuat pusing |
| `hurt(dorongan)` | Kena. `false` bila tidak menyakiti, karena tertangkis |
| `defeat()` dan `revive()` | Kalah dan bangun |
| `play(nama)` | Memainkan klip sendiri |
| `react(kejadian)` | Memainkan yang dijawab file maskot atau benda bergambar untuk `click`, `double_click`, `hold`, atau `seen` |
| `look_to(titik)` dan `look_ahead()` | Mata dan kepalanya mengejar sebuah titik di dunia, dan memandang ke depan lagi |
| `set_value(nama, angka)` dan `get_value(nama)` | Memberi sebuah nilai milik maskot atau benda bergambar angkanya, 0 sampai 1, dan membacanya |
| `hit_stop(detik)` | Membekukan pose sekejap |
| `face_towards(arah)` dan `facing()` | Mengatur dan membaca arah hadap |
| `state()` dan `can_act()` | Membaca keadaan dan apakah karakter bisa bertindak |
| `own_clips()` | Daftar klip sendiri |

| Sinyal | Kapan |
|---|---|
| `attack_started`, `attack_finished` | Awal dan akhir serangan |
| `hit_started`, `hit_ended` | Awal dan akhir rentang yang bisa mengenai |
| `hit(sasaran)` | Pukulan mengenai body atau area |
| `hurt_finished` | Selesai tersentak |
| `blocked` | Pukulan tertangkis |
| `stun_finished` | Pusingnya selesai |
| `defeat_finished`, `revived` | Sudah tergeletak, sudah berdiri lagi |
| `clip_finished(nama)` | Klip sendiri selesai |
| `clip_completed(nama)`, `clip_cut(nama)` | Klip sendiri main sampai akhir, atau terpotong |
| `clip_mark(tanda, klip)` | Klip sendiri melewati sebuah tanda |
| `landed` | Menyentuh tanah |
| `footstep(kaki)` | Satu telapak menapak, untuk suara langkah |

Yang bisa diatur di Inspector: ukuran, kecepatan jalan dan lari, kekuatan lompat, gravitasi, gerak minimal, lapisan sasaran pukulan, dan seluruh nilai wajah.

## Alat bantu

- **Editor.** Program tersendiri untuk macOS, Windows, dan Linux yang memutar semua klip karakter tanpa Godot: gerak lambat, frame demi frame, perbesaran, tulang, menghadap kiri, dan kunci setiap klip. Karakternya dimuat ulang saat filenya berubah, dan kesalahan ditampilkan beserta barisnya. Pemeriksaan di setiap perubahan menjaga gambarnya sama dengan gambar Godot.
- **Editor di Linux.** Berjalan di X11 dan di Wayland. Ubuntu dan Debian: file .deb. Pasang dengan `sudo apt install ./bonekit-editor-linux-x64.deb`, lalu buka Bonekit Editor dari menu aplikasi. Linux lain: file .tar.gz. Buka paketnya, lalu jalankan install.sh, tanpa sudo. [Yang dibutuhkan](guide.md#editor-di-linux).
- **Sambutan.** Saat editor pertama kali dibuka, lima karakter contoh menyambut Anda, hidup: mereka berlari masuk, melompat, berkicau, dan menyemburkan api, melirik penunjuk, dan menjawab saat ditekan. Dalam lima langkah pendek Anda mengatur yang cocok, menghubungkan agent, lalu membuka contoh atau memulai karakter sendiri. Agent yang ada di komputer Anda tampil lebih dulu; yang lain menunggu di balik satu baris. Jendela kecil punya susunannya sendiri. Sambutan bisa dilewati di setiap langkah dan [dilihat lagi](guide.md#sambutan).
- **Kanvas kosong.** Satu klik di layar awal, lalu Anda menggambar: dengan pena, pensil, persegi, elips, garis, dan poligon. Tulisan diketik di kanvas dengan salah satu dari delapan font, dan klik dua kali membukanya lagi untuk ditulis ulang. Setiap bentuk bisa diubah di titik-titiknya, juga yang berasal dari Inkscape, Figma, atau Affinity, lalu dipindahkan, diubah ukurannya, dan diputar dengan tangan atau dengan angka, lengkap dengan lapisan, isi dan garis tepi, gradient, sudut bulat, bila perlu masing-masing sendiri, opacity, ujung garis, garis putus-putus, serta pembatalan. Beberapa bentuk diratakan dan disamakan jaraknya dengan satu tekanan, atau menjadi satu bentuk: digabung, dipotongkan, atau diambil irisannya. Mode yang sama ada untuk setiap karakter, maskot, dan komponen. Hasilnya `drawing.svg` biasa, dan yang berubah di dalamnya hanya bentuk yang Anda sentuh. SVG atau PNG berwarna rata bisa dibuka sebagai salinan. [Caranya](guide.md#menggambar-di-editor).
- **Minta satu bagian, dan terus menggambar.** Pilih ekornya, tulis *lebih lebat*, dan agent Anda sendiri hanya menggambar itu sementara Anda mengerjakan yang lain. Jawabannya ada di bagian itu, sebelum dan sesudah, untuk disimpan atau dikembalikan, dan tidak ada gambar Anda yang hilang. [Caranya](guide.md#menggambar-di-editor).
- **Buat gambar bergerak.** Tekan *Make it move* di bawah gambar Anda, lalu katakan bagaimana: *buat dia berjalan*, *biar dia melambai*. Agent Anda sendiri mencari tahu apa itu, karakter game, maskot, atau komponen UI, lalu membuatnya bergerak di kanvas dalam sekitar dua menit. Saat diam ia terlihat seperti yang Anda gambar; bila lebih dari seperseratusnya tidak, editor mengatakannya dan menunjukkan tempatnya. *Take back* mengembalikan gambarnya saja. [Caranya](guide.md#menggambar-di-editor).
- **Komponen UI di editor.** Kesembilan belasnya ada di layar awal dan hidup di bawah penunjuk. Satu klik menjadikannya milik Anda, dan dengan *Make your own* agent Anda menggambar yang baru dari kata-kata Anda. Di panggung, Anda menyentuh, menekan, menyalakan, dan menggesernya dengan mouse, di latar terang dan gelap, dan memilih warnanya di sana, bisa diurungkan. *Put it in a web page* menulis folder yang langsung bekerja, lengkap dengan pemutarnya, lalu membukanya di browser. [Caranya](guide.md#komponen-ui-di-editor).
- **Semua karakter sekali lihat.** Editor mulai dengan karakter di sebuah folder, masing-masing di panggung kecil yang warnanya menonjolkannya, beserta siapa mereka dan berapa tulang serta gerakannya. Mereka berjalan selama penunjuk ada di atasnya. Yang baru muncul sendiri.
- **Satu warna aksen.** Di editor, tombol terpenting, yang menyala, dan yang sedang Anda pegang berwarna oranye, dan tidak ada yang lain. Kata dan garis tipis memakai tingkat yang lebih terang, supaya terbaca di atas dasar gelap.
- **Lapor masalah.** Editor memperlihatkan persis apa yang ikut dikirim, Anda bisa mengubahnya, dan editor membukakan formulir di GitHub atau surel. Editor sendiri tidak mengirim apa pun. Setelah tertutup karena kesalahan, editor menawarkan laporan satu kali saat dibuka lagi, dan jendela yang tidak bisa dibuka [menjelaskan sebabnya](guide.md#melaporkan-masalah).
- **Satu tab untuk setiap karakter.** Beberapa karakter terbuka di satu jendela, masing-masing dengan pilihan, detik, riwayat, dan percakapannya sendiri. Agent terus bekerja di balik tab lain, dan tabnya menunjukkan kapan ia bekerja, bertanya, atau selesai. Yang belum disimpan bertanda titik, dan menutupnya bertanya dulu. Bila tabnya banyak, deretannya bisa digulir, dan ujungnya menunjukkan bila ada tab tak terlihat yang membutuhkan Anda. Saat dibuka lagi, tab yang sama kembali. [Cara kerjanya](guide.md#beberapa-karakter-sekaligus).
- **Pengaturan.** Satu tempat untuk menghubungkan agent di komputer Anda, memeriksa apakah mereka menjawab, dan memutusnya, juga untuk ukuran isi jendela, gerak, panggung yang dipilih dari gambarnya, folder, hasil bangun ke game, dan semua tombol. Setiap halaman memakai lebar jendelanya. [Isinya](guide.md#pengaturan).
- **Memperbarui diri sendiri.** Bila ada versi baru, sebuah tombol kecil memberitahukannya. Satu klik mengunduhnya sementara Anda terus menggambar, dan seekor anjing dachshund memanjang mengikuti unduhannya. *Install now* mengamankan pekerjaan Anda, juga yang belum disimpan, lalu membuka lagi karakter yang sama. Hanya yang ditandatangani Bonekit yang diterima. Editor meminta satu file kecil dari bonekit.com sekali sehari, tidak mengirim apa pun tentang Anda, dan bisa dimatikan. Sesudah pembaruan, *What's new* menyebutkan satu kali apa yang dibawa versi barunya dan apa yang harus Anda lakukan. [Apa yang ditanyakan, dan caranya di setiap sistem](guide.md#versi-baru).
- **Sendi ditata dengan tangan.** Di editor, sendi, telapak, ujung, dan ketinggian tekukan diseret di atas gambar, dan anggota badannya berayun sementara itu, jadi sendi yang salah langsung kelihatan. Penyimpanan hanya mengubah angka-angka itu di `character.toml`, bisa dibatalkan, dan bisa sekaligus membangun ke game.
- **Pose diatur dengan tangan.** Pilih klip dan detiknya, putar tulang, taruh telapak, geser badan, dan atur wajah. Hasilnya menjadi kunci di `character.toml`; gelombang tetap berayun, dan gerakan bawaan menjadi baris di file itu.
- **Gerakan dengan satu tekanan.** *Add a movement* menampilkan karakter Anda sendiri di sebuah dinding, memainkan setiap gerakan siap pakai yang bisa ia lakukan. Satu tekanan memberinya satu gerakan, juga gambar biasa yang belum punya data apa pun. Kalau lengannya belum dikenal, Anda menekannya satu kali di gambar, begitu juga wajahnya. [Caranya](guide.md#menambah-gerakan).
- **Waktu diatur dengan tangan.** Gerakan klip terbentang di bawah karakter dalam baris. Kunci digeser, disalin, dan dihapus di sana, jalan ke sebuah kunci dipilih dari empat bentuk atau dilengkungkan, dan panjang klip serta waktu mengenainya diseret. Klip baru dimulai dari sebuah nama dan satu pose. Nilainya juga bisa dilihat dan ditarik sebagai kurva.
- **Semuanya punya angka.** Pohon semua tulang, penggaris dalam satuan gambar, kotak yang dikenai serangan dan kotak yang menyentuh dinding di panggung, serta putaran, waktu, dan letak dari yang dipegang, untuk diketik atau diseret.
- **Film untuk diunggah.** *Film* di kanan atas editor menyimpan gerakan sebagai film MP4, tegak, persegi, atau lebar, dengan 60 atau 30 gambar per detik, latar pilihan Anda, dan akhir yang menyambung ke awalnya. Beberapa gerakan mengalir menjadi satu film. Bila Anda mau, tokohnya muncul perlahan di awal dan menghilang di akhir, juga dari buram ke tajam. Dari sakelar, tombol, atau maskot yang digambar, yang difilmkan adalah saat seseorang memakainya, dengan penunjuk. Filmnya dibuat di komputer Anda oleh pembuat film macOS atau Windows; Linux memerlukan program `ffmpeg` untuk itu. [Cara menyimpannya](guide.md#menyimpan-film).
- **Galeri.** Di layar awal Anda mengambil sebuah karya, dari kami atau dari orang lain, dan membukanya sebagai salinan sendiri yang menyebut pembuatnya. *Share* mengirim milik Anda: gambarnya, bagian dan gerakannya, serta yang Anda tulis, tidak lebih. Seorang manusia melihatnya dulu sebelum orang lain. Anda memilih lisensinya, dan bisa menariknya kembali. Bonekit.com hanya ditanya saat Anda membuka galeri atau sebuah karya, membagikan, melihat keadaan karya Anda, menariknya kembali, atau melaporkan sebuah karya, dan paling banyak sekali sehari dengan sendirinya bila Anda menyalakannya. [Cara kerjanya](guide.md#galeri).
- **Obrolan dengan agent Anda sendiri.** Di sebelah kanan editor Anda mengatakan apa yang harus berubah, dan agent AI yang terpasang di komputer Anda mengerjakannya, di folder karakter itu. Agent di obrolan diminta hanya mengerjakan karakter yang sedang terbuka. Kalau ada karakter lain yang muncul di foldernya atau di sebelahnya, editor memberi tahu. Langkah-langkahnya, saat-saat yang dilihatnya, dan yang diubahnya tertulis di sana dengan kata-kata biasa, dan satu tekan membatalkan perubahannya. Obrolan baru menawarkan kalimat pembuka yang cocok untuk karakternya, dan agent, modelnya, serta boleh tidaknya ia meminta menjalankan perintah ada di kolom tulisan dan bisa diubah di sana. Penunjuk-penunjuk kecil memperlihatkan tempat ia bekerja: bagian digambar di panggung dan di kanvas, garisnya dulu lalu warnanya, kunci dipasang di garis waktu, dan pose bergerak ke tempat barunya. Kolom di layar awal memulai karakter baru dari satu kalimat: panggungnya kosong dulu, dan setiap bagian muncul di sana begitu ditulis. Gambar bisa ikut, misalnya sketsa karakternya, dan juga film untuk gerakan yang ditiru: dua pegangan memilih bagiannya, dan hanya beberapa saat darinya yang dikirim. Editor menampilkan persis apa yang dikirim. Di hari lain obrolannya bisa dilanjutkan, dan bila agent menawarkan beberapa model, Anda yang memilih. Untuk ini Bonekit tidak menyimpan kunci, tidak menjalankan model, dan tidak perlu akun. Claude Code, Codex, dan opencode langsung bekerja seperti yang dipasang oleh pembuatnya, dengan akun yang sudah masuk dan tanpa pengaturan lain; agent lain yang berbicara Agent Client Protocol dijalankan dengan cara yang sama. [Cara kerjanya](guide.md#berbicara-dengan-agent-anda).
- **Bonekit AI, bila Anda mau.** Obrolan yang sama untuk orang yang tidak punya agent sendiri. Berbayar, perlu akun, dan menampilkan biaya paling banyaknya sebelum setiap run. Semua yang lain bekerja tanpanya. [Cara kerjanya](guide.md#bonekit-ai).
- **Bekerja dengan agent lain.** *Copy for agent* menaruh yang Anda tunjuk di papan klip sebagai satu baris: klip, detik, anggota badan, nilai, dan baris di file. Yang diubah program lain ditandai sampai Anda memegang sesuatu. [Cara kerjanya](guide.md#bekerja-dengan-agent-lain).
- **Pemeriksaan otomatis.** `tests/check.sh` membangun semua karakter dan menjalankan lebih dari 300 cek. Karakter baru ikut diperiksa seperti yang lain begitu gerakannya direkam.
- **Dua runtime untuk Godot.** Yang ditulis dalam GDScript berjalan di mana pun Godot berjalan. [Inti Rust](guide.md#inti-rust-untuk-banyak-karakter-atau-perangkat-yang-lambat) adalah pustaka untuk macOS, Linux, Windows, dan Android 64 bit yang Anda bangun sendiri, untuk game dengan banyak karakter. Ia melakukan hal yang sama dalam waktu lebih singkat, dan bila tidak ada, GDScript yang mengambil alih.
- **Pratinjau.** `addons/bonekit/preview.tscn` memainkan karakter di proyek mana pun dan memuatnya ulang saat filenya berubah. Dengan `--show`, semua gerakannya dimainkan sendiri dan siap direkam.
- **Pengukur kelancaran.** Semua karakter menyerang bersamaan sambil waktu per frame dicatat.
- **Uji kondisi game.** Scene contoh menjalankan karakter pada ukuran layar, kecepatan, dan lompatan sebuah game nyata.
- **CI.** Setiap perubahan pada program diperiksa otomatis di GitHub, di Linux dan Windows, dan di macOS sebelum rilis.

## Performa terukur

Angka di bawah diukur di Mac M2 Pro dengan renderer Compatibility. Angka dari HP berasal dari Samsung Galaxy S23, HP kelas atas. HP kelas menengah belum diukur.

| Ukuran | Hasil |
|---|---|
| Menggambar satu karakter (Raka) | Sekitar 2,2 ms per frame |
| Empat karakter contoh bersamaan, langsung di Mac | 0 sampai 3 frame di atas 33 ms per pengukuran |
| Satu karakter di runtime Rust, tanpa menggambar | 0,001 sampai 0,005 ms per tick. Addon memerlukan 0,06 sampai 0,21 ms, termasuk fisika Godot |
| Empat karakter yang terus menyerang di Godot, per tick pada 60 per detik, tanpa menggambar | 3,3 ms dengan runtime GDScript, 1,2 ms dengan [inti Rust](guide.md#inti-rust-untuk-banyak-karakter-atau-perangkat-yang-lambat) |
| Keenamnya dengan cara yang sama | 4,7 ms dan 1,9 ms |
| Empat karakter contoh bersamaan, di Chrome | 60 frame per detik, tanpa frame di atas 25 ms |
| Satu karakter contoh di aplikasi Android, pada layar HP 120 Hz | 120 frame per detik |
| Empat bersamaan di aplikasi Android | 60 frame per detik bila game meminta 60, tanpa frame di atas 25 ms. Tanpa batas 110 sampai 115, dan 92 sampai 93 di HP yang hangat, jadi 120 tidak tercapai |
| Keenamnya bersamaan di aplikasi Android | 60 frame per detik bila game meminta 60. Tanpa batas 114 sampai 116 |
| Keenam karakter di halaman demo, di Chrome di HP | 60 frame per detik |

## Yang belum ada

| Fitur | Keterangan |
|---|---|
| Tulang dan bagian baru di editor | Ditambahkan di file data, seperti titik-titik mata, gelombang, dan efek. Editor langsung menampilkannya |
| State machine yang digambar di editor: keadaannya, dan apa yang membawa dari satu ke yang berikutnya | Direncanakan, belum dimulai |
| Teks, tata letak, dan skrip di dalam file | Tidak direncanakan. Teks dan tata letak tetap milik halaman atau game |
| Engine selain Godot dan browser | Belum ada. Runtime Rust yang menjadi dasarnya sudah ada |
| Inti Rust sebagai unduhan, di web, di iOS, dan dicoba di HP serta Windows | Belum |
| Pengujian di HP kelas menengah dan di iPhone | Belum. Satu HP Android yang kencang sudah diukur |
