# Protokol antara Bonekit dan gateway AI

[English](../ai-protocol.md) · **Bahasa Indonesia**

Versi 1. Server [Bonekit AI](guide.md#bonekit-ai) memakainya, begitu juga sebuah gateway tiruan untuk uji.

Bonekit bekerja dengan agent yang sudah dimiliki orang, tanpa akun dan tanpa protokol ini. Halaman ini untuk jalan lain: agent berjalan di komputer orang itu, dan panggilannya ke model lewat sebuah **gateway**, yang meneruskannya ke pembuat model dan menghitung kredit. Siapa pun boleh membuat gateway atau klien dari halaman ini.

```
 editor ──▶ agent ──▶ klien di komputer ini ──HTTPS──▶ gateway ──▶ pembuat model
```

Editor dan program `bonekit` tidak membuka jaringan. Kliennya adalah program tersendiri, dan hanya klien yang tahu token akun.

## Istilah

| Istilah | Arti |
|---|---|
| Klien | Program di komputer orang yang berbicara dengan gateway |
| Token akun | Milik satu perangkat dari satu akun. Didapat saat [masuk](#masuk) |
| Run | Satu pesanan kepada agent, dari panggilan model yang pertama sampai yang terakhir. Punya `run_id` yang dibuat klien |
| Token run | Meloloskan panggilan agent, hanya untuk satu run |
| Kredit | Satuan hitung gateway. Bilangan bulat. Nilainya urusan gateway |
| Batas | Biaya tertinggi sebuah run. Disisihkan sebelum run mulai |
| Bagian penutup | Bagian terakhir dari sebuah batas. Gateway menyimpannya untuk panggilan-panggilan terakhir, supaya agent bisa menutup pekerjaannya |
| Harus, boleh | Seperti biasa di dokumen semacam ini: aturan, dan izin |

## Umum

- **Alamat.** Klien mengambil alamat gateway dari pengaturannya. Path di bawah ditambahkan di belakangnya. Halaman layanan, misalnya untuk membeli kredit, juga dari pengaturan: protokol tidak membawanya.
- **HTTPS.** Klien harus memakainya dan memeriksa sertifikatnya, kecuali ke alamat di komputer yang sama. Klien tidak boleh mengikuti pengalihan (redirect), karena tokennya akan ikut terkirim.
- **Versi.** Ada di path: `/v1/`. Di dalam satu versi, gateway boleh menambah field, jenis, dan kesalahan, dan klien harus melewati yang tidak dikenalnya. Perubahan lain berarti versi baru. Gateway yang tidak mengenal sebuah versi menjawab `404`.
- **Bentuk.** Permintaan dan jawaban berupa JSON dalam UTF-8, kecuali saat [masuk](#masuk), yang mengirim formulir, dan [panggilan ke model](#panggilan-ke-model). Waktu ditulis seperti `2030-01-31T14:02:00Z`, dalam UTC. Detiknya boleh berpecahan, seperti `14:02:00.511Z`; klien membaca keduanya.
- **Token** ditaruh di header `Authorization: Bearer <token>`, tidak pernah di alamat. Gateway menerima token akun di mana-mana kecuali untuk panggilan ke model, dan di sana hanya token run. Jawaban yang memuat token menyertakan `Cache-Control: no-store`.

| Panggilan | Token | Untuk |
|---|---|---|
| `POST /v1/device/code` | tidak ada | Mulai masuk |
| `POST /v1/device/token` | tidak ada | Bertanya apakah orangnya sudah setuju |
| `POST /v1/device/revoke` | akun | Mengeluarkan perangkat ini |
| `GET /v1/account` | akun | Kredit, paket, model yang ditawarkan |
| `POST /v1/estimate` | akun | Taksiran biaya sebuah run |
| `POST /v1/runs` | akun | Menyisihkan kredit dan memulai run |
| `POST /v1/model/…` | run | Panggilan ke model |
| `POST /v1/runs/{run_id}/finish` | akun | Mengakhiri run dan membayarnya |
| `GET /v1/runs` | akun | Run milik akun ini dan biayanya |

## Masuk

Alur perangkat dari [RFC 8628](https://www.rfc-editor.org/rfc/rfc8628). Klien tidak pernah melihat kata sandi.

**1.** `POST /v1/device/code`, sebagai `application/x-www-form-urlencoded`:

| Field | |
|---|---|
| `client_id` | Nama program kliennya. Tidak membuktikan apa pun |
| `device_label` | Boleh tidak ada, paling panjang 100 karakter. Yang lebih panjang mendapat `bad_request`, dan yang kosong dianggap tidak ada. Yang akan dilihat orang di daftar perangkatnya. Klien harus menampilkannya sebelum dikirim, karena nama komputer sering memuat nama orang |

Jawabannya memuat `device_code`, `user_code`, `verification_uri`, `expires_in`, dan `interval`, dua yang terakhir dalam detik, dan boleh memuat `verification_uri_complete`. Nilai yang biasa adalah 600 dan 5.

**2.** Klien menampilkan `user_code` dan membuka `verification_uri` di browser. Klien hanya membuka alamat `https`, atau alamat di komputer yang sama. Di sana orangnya masuk, dan menjawab apakah kode itu ada di layarnya.

**3.** Sementara itu klien bertanya setiap `interval` detik: `POST /v1/device/token`, sebagai formulir, dengan `grant_type` = `urn:ietf:params:oauth:grant-type:device_code`, `device_code`, dan `client_id`. Jawabannya `{"access_token": "…", "token_type": "Bearer"}`, atau kesalahan dengan status 400:

| `error` | Klien |
|---|---|
| `authorization_pending` | terus bertanya. Dengan `max_devices`: lihat di bawah |
| `slow_down` | terus bertanya, dan sejak itu dengan jeda 5 detik lebih lama |
| `access_denied` | berhenti: orangnya menolak |
| `expired_token` | berhenti, dan menawarkan kode baru |
| `invalid_grant` | berhenti: kodenya tidak dikenal, atau sudah memberikan tokennya |

**Tidak ada tempat untuk perangkat lain.** Sebuah akun boleh punya batas jumlah perangkat. Bila orangnya menjawab ya dan tidak ada tempat lagi, halamannya mengatakan itu, dan kodenya tetap seperti semula. Selama keadaannya begitu, `authorization_pending` memuat satu field lagi, `max_devices`, yaitu jumlah perangkat yang muat di akun itu:

```json
{ "error": "authorization_pending", "error_description": "A sentence in English for people.", "max_devices": 3 }
```

Klien terus bertanya, dan bisa memberi tahu orangnya mengapa tidak terjadi apa-apa, dan bahwa sebuah perangkat bisa dikeluarkan di halaman akunnya. Begitu ada tempat, field itu hilang, dan orangnya menjawab ya sekali lagi untuk kode yang sama. Field itu juga hilang bila orangnya menolak. Klien yang tidak mengenalnya terus bertanya sampai kodenya terlalu lama, seperti pada setiap `authorization_pending`.

**Token akun.**

- Klien menyimpannya di Keychain (macOS), Credential Manager (Windows), atau Secret Service (Linux). Bila tidak ada, klien boleh memakai file yang hanya bisa dibaca pemiliknya, dan harus mengatakannya di layar.
- Token ini tidak pernah sampai ke agent, ke log, atau ke folder karakter.
- Gateway hanya menyimpan hash-nya. Token berakhir saat perangkat itu keluar sendiri atau orangnya mengeluarkannya di halaman akunnya (`session_revoked`), atau sesudah 90 hari tidak dipakai (`session_expired`). Tidak ada token kedua untuk memperbaruinya; orangnya masuk lagi.
- Bila token akun berakhir, token run yang dimulai perangkat itu ikut berakhir.

**Keluar:** `POST /v1/device/revoke` dengan token akun dan tanpa isi. Jawabannya `{}`, dan sejak itu token ini mendapat `session_revoked`. Perangkat lain tetap masuk. Panggilan ini juga bekerja untuk akun yang dihentikan sementara dan layanan yang dimatikan. Klien lebih dulu menyelesaikan run-nya yang masih terbuka, karena sesudahnya tidak bisa lagi; gateway akan menyelesaikannya pada `expires_at`. Lalu klien melupakan tokennya, juga bila gateway tidak menjawab. Dalam hal itu klien mengatakan bahwa perangkatnya masih bisa dikeluarkan di halaman akun.

## Panggilan

### `GET /v1/account`

```json
{
  "signed_in_as": "m…@example.com",
  "account_id": "3f0b8a52-7c1e-4d0a-9a53-1f6f0c2b7e44",
  "device_label": "Desk",
  "credits": {
    "available": 120,
    "held": 30,
    "lots": [
      { "kind": "plan", "credits": 50, "expires_at": "2030-01-31T00:00:00Z" },
      { "kind": "bought", "credits": 100, "expires_at": null }
    ]
  },
  "plan": { "name": "Example", "ends_at": "2030-01-31T00:00:00Z", "renews": false },
  "models": [
    {
      "id": "example-1",
      "name": "Example",
      "detail": "A model by Example Ltd",
      "api": "openai-chat",
      "data_goes_to": ["Example Ltd (country)"],
      "about_credits": { "new": 40, "change": 10 },
      "prices": { "input": 10000, "cache_write": 10000, "cache_read": 1000, "output": 500000 }
    }
  ]
}
```

| Field | |
|---|---|
| `signed_in_as` | Hanya untuk layar. Gateway yang memendekkannya |
| `account_id` | Opsional. Sebuah string yang tetap sama selama akunnya ada, dan berbeda dari akun lain mana pun. Isinya tidak mengatakan apa pun tentang orangnya: bukan alamatnya, bukan sebagian darinya, dan bukan nomor urut akun. Dengan ini klien mengenali orang yang sama lagi sesudah keluar, untuk yang disimpannya di komputer orang itu. Tanpa ini klien harus menganggap setiap kali masuk sebagai orang lain |
| `device_label` | Seperti yang dikirim saat masuk, atau `null` bila tidak ada |
| `credits.available` | Yang bisa disisihkan oleh run baru. Tidak pernah di bawah nol |
| `credits.held` | Disisihkan untuk run yang belum diselesaikan |
| `credits.lots` | Asal kreditnya, menurut urutan pemakaiannya. Jumlahnya `available` + `held`. `kind` adalah `plan` (dari paket), `bought` (dibeli), atau `given` (diberi). `expires_at` bernilai `null` bila gateway tidak menyebut akhirnya. Apakah dan kapan kredit berakhir adalah aturan layanannya, bukan protokol ini |
| `plan` | `null` bila tidak ada. `renews` bernilai `false` bila orangnya harus membayar lagi sendiri |
| `models` | Yang ditawarkan saat ini. `id` dikirim kembali di panggilan lain, dan tidak berarti apa pun dengan sendirinya: ia boleh mewakili sebuah model atau sebuah tingkat seperti "lebih baik". `name` dan `detail`, yang boleh tidak ada, untuk layar |
| `api` | Bentuk [panggilan](#panggilan-ke-model) yang diminta model ini |
| `data_goes_to` | Siapa yang menerima kata-kata dan gambar dari sebuah run. Klien harus menampilkannya sebelum run pertama dengan model ini |
| `about_credits` | Kira-kira biaya karakter baru dan biaya satu perubahan |
| `prices` | Boleh tidak ada. Harga hari ini, dalam kredit per satu juta token. Hanya untuk layar, boleh berupa pecahan. Klien tidak boleh menghitung potongan darinya |

### `POST /v1/estimate`

```json
{ "model": "example-1", "purpose": "new", "drawing_bytes": 0, "character_bytes": 0, "pictures": 1 }
```

`purpose` adalah `new` untuk karakter baru, atau `change` untuk perubahan. Ukurannya adalah ukuran `drawing.svg` dan `character.toml`; isinya tidak dikirim. Jawabannya:

```json
{ "low_credits": 20, "high_credits": 60, "cap_credits": 80 }
```

Taksiran tidak menjanjikan apa pun dan tidak menyisihkan apa pun. `cap_credits` adalah batas yang diusulkan gateway. Klien menampilkan ketiganya sebelum orangnya memulai.

### `POST /v1/runs`

```json
{ "run_id": "5e0c1c36-6e0b-4d57-9d0f-7a4b8f0f6a11", "model": "example-1", "purpose": "new", "cap_credits": 80 }
```

`run_id` adalah UUID acak dengan huruf kecil, versi 4. **Klien mencatatnya sebelum mengirimnya**, sampai run itu selesai. `cap_credits` adalah yang disetujui orangnya, 1 atau lebih. Gateway memeriksa saldo dan menyisihkan batasnya dalam satu langkah, jadi run yang mulai pada saat yang sama tidak bisa memakai kredit yang sama. Jawabannya:

```json
{ "run_id": "5e0c1c36-6e0b-4d57-9d0f-7a4b8f0f6a11", "run_token": "…", "expires_at": "2030-01-31T14:32:00Z", "cap_credits": 80 }
```

Run berakhir pada `expires_at`, entah sudah diselesaikan atau belum. Gateway yang menentukan lamanya, dan klien hanya berpegang pada field ini. Agent tidak mendapat satu pun dari kedua token: klien memberinya alamat di komputer ini dan sebuah kata buatannya sendiri, lalu mengganti kata itu dengan token run.

### Panggilan ke model

`POST /v1/model/` diikuti path yang dipakai pembuat modelnya, dengan token run:

| `api` | Path sesudah `/v1/model/` | Bentuk |
|---|---|---|
| `openai-chat` | `v1/chat/completions` | Chat Completions dari OpenAI |
| `anthropic-messages` | `v1/messages` | Messages dari Anthropic |
| `google-generate-content` | `v1beta/models/{model}:streamGenerateContent` | Gemini API dari Google |

- Model yang disebut di permintaan adalah `id` dari run itu. Satu run punya satu model.
- Klien meneruskan isi permintaan seperti yang ditulis agent. Dari headernya klien hanya mengirim `Content-Type`, `Accept`, dan yang diawali `anthropic-`, serta `Authorization` miliknya sendiri.
- Gateway mengubah tiga hal di permintaan: nama modelnya, batas keluarannya, supaya cukup dengan sisa batas run, dan permintaan supaya jumlah token disebut di akhir. Jawabannya diteruskan apa adanya, juga selagi masih ditulis.
- **Yang dihitung adalah laporan pembuat model** di akhir setiap jawaban, dan yang ditagihnya untuk itu. Gateway tidak menghitung kata sendiri.
- **Bila klien pergi**, gateway mendengarkan pembuat model sampai habis, karena angkanya datang terakhir. Bila angkanya tidak pernah datang, panggilan itu tidak dipotong.
- Setiap panggilan adalah panggilan baru. Panggilan yang dikirim dua kali dihitung dua kali.
- Bila pembuat model menemukan kesalahan di permintaannya sendiri (400, 413, 422), jawabannya diteruskan. Kegagalan lain di pihaknya, sebelum ia mulai menjawab, menjadi `model_unavailable`. Gateway tidak pernah pindah ke model lain dengan sendirinya. Aliran yang putus tidak punya akhir, sama seperti pada pembuatnya.
- Sebelum setiap panggilan gateway memeriksa sisa batasnya. Bila tidak cukup untuk panggilan itu, jawabannya `cap_reached`.

**Sisa batasnya.** Bersama setiap jawaban model, gateway mengatakan dua hal, yang sudah menghitung jawaban ini dan semua jawaban lain yang sudah selesai:

| Nama | |
|---|---|
| `Bonekit-Credits-Left` | Sisa batasnya, bilangan bulat, dibulatkan ke bawah |
| `Bonekit-Closing` | `true` bila yang tersisa hanya bagian penutup, selain itu `false` |

Sebuah aliran memuatnya di paling akhir, di belakang kejadian terakhir dari pembuat model, sebagai dua komentar [server-sent events](https://html.spec.whatwg.org/multipage/server-sent-events.html), yang dilewati setiap pembaca aliran semacam itu. Jawaban yang datang sekaligus memuatnya sebagai header dengan nama yang sama. Aliran yang putus tidak punya keduanya.

```
data: [DONE]

: Bonekit-Credits-Left: 12
: Bonekit-Closing: true

```

Selama belum mengatakan `true`, gateway membatasi keluaran sebuah panggilan supaya bagian penutupnya tetap utuh. Sesudahnya, panggilan-panggilan berikutnya boleh memakai semua yang tersisa, dan di bonekit.com masing-masing boleh menulis sampai 4.000 token. Berapa yang muat urusan gateway. Jadi klien bisa membiarkan agent menutup pekerjaannya dengan satu suntingan kecil, satu pemeriksaan, dan kata-kata terakhirnya: yang sudah ditulisnya tetap ada, dan sebisa mungkin lolos `bonekit check`. Besarnya bagian penutup urusan gateway, yang harus memperhitungkan permintaan berikutnya kira-kira sebesar yang terakhir. Permintaan yang tiba-tiba jauh lebih besar tetap bisa mendapat `cap_reached`. Bagian penutup ada di dalam batasnya: tidak ada potongan yang melebihi batas, juga tidak untuk panggilan-panggilan ini.

### `POST /v1/runs/{run_id}/finish`

```json
{ "result": "done", "check": true }
```

`result` adalah `done` (selesai), `stopped` (dihentikan orangnya), atau `failed` (gagal). `check` mengatakan apakah `bonekit check` lolos di akhir, atau `null` bila tidak dijalankan. Jawabannya:

```json
{ "run_id": "5e0c1c36-6e0b-4d57-9d0f-7a4b8f0f6a11", "result": "done", "charged_credits": 42, "credits": { "available": 78, "held": 0, "lots": [] } }
```

`credits` sama seperti di `GET /v1/account`, dan menunjukkan saldo saat ini. Gateway lebih dulu menunggu panggilan run ini yang masih dihitung, jadi jawabannya bisa selama jawaban pembuat modelnya. Sejak saat diminta, run itu tidak menerima panggilan baru.

`charged_credits` tidak pernah melebihi batas, apa pun laporan pembuat modelnya. Sisa yang disisihkan bebas lagi. Apakah run yang gagal dipotong adalah aturan layanannya: klien menampilkan angkanya, dan tidak mengatakan "tidak ada yang dipotong" sebelum melihat angka nol.

**Run yang tidak pernah diselesaikan** diselesaikan gateway pada `expires_at`, dengan yang sudah terhitung sampai saat itu. Permintaan `finish` sesudahnya mendapat jawaban seperti biasa, dengan `result` = `null`.

### `GET /v1/runs`

Run milik akun ini, dari semua perangkatnya, yang terbaru lebih dulu:

```json
{
  "runs": [
    {
      "run_id": "5e0c1c36-6e0b-4d57-9d0f-7a4b8f0f6a11",
      "started_at": "2030-01-31T14:02:00Z",
      "model": "example-1",
      "purpose": "new",
      "state": "done",
      "charged_credits": 42
    }
  ],
  "next": "…"
}
```

`state` adalah `running` (sedang berjalan), `result` yang diberikan kepada `finish`, atau `unfinished` untuk run yang diselesaikan gateway sendiri. `charged_credits` bernilai `null` selama run berjalan. `model` adalah `id` yang dipilih, juga bila sudah tidak ditawarkan. Tidak ada kata-kata orang di daftar ini, karena gateway tidak punya.

Satu halaman memuat run sebanyak yang ditentukan gateway. `next` bernilai `null` di halaman terakhir; selain itu klien mendapat halaman berikutnya dengan `GET /v1/runs?after=<next>`. Isi `next` urusan gateway. Sejauh mana daftarnya ke belakang adalah aturan layanannya.

## `run_id` yang sama dua kali

Jawaban bisa hilang di jalan, jadi klien mengirim permintaan yang sama lagi, dengan `run_id` yang sama, sampai mendapat jawaban. Itu tidak pernah menambah biaya.

| Yang datang lagi | Gateway |
|---|---|
| `POST /v1/runs`, isi yang sama | memberi run yang sama, dengan batas dan akhir yang sama. Tidak ada yang disisihkan kedua kalinya. Token run-nya boleh baru; klien memakai yang terakhir diterimanya |
| `POST /v1/runs`, isi lain, atau run milik akun lain | `run_id_used` |
| `POST /v1/runs`, untuk run yang sudah berakhir | `run_finished`. Run baru butuh `run_id` baru |
| `finish`, juga dengan `result` lain | memberi `result` pertama dan `charged_credits` pertama. Satu run dipotong satu kali |

Klien yang tertutup di tengah jalan menyelesaikan run yang sudah dicatatnya begitu ia berjalan lagi. Sampai saat itu kreditnya tetap disisihkan. Klien yang menyelesaikan sebuah run belakangan mengirim `result` yang sebenarnya dari run itu, dan `failed` hanya untuk run yang terputus di tengah.

Penolakan tidak membuktikan bahwa sebuah run belum dimulai: jawaban atas permintaan pertama bisa hilang, dan hanya yang kedua yang ditolak. Karena itu sesudah setiap penolakan `POST /v1/runs` klien mengirim `finish` dengan `failed`, dan baru melupakan run itu sesudah mendapat hasilnya, atau `unknown_run`.

## Kesalahan

Setiap kesalahan yang dibuat gateway sendiri punya header `Bonekit-Error` berisi namanya, dan isi seperti ini. Di panggilan ke model, kesalahan tanpa header itu berasal dari pembuat modelnya.

```json
{ "error": "not_enough_credits", "error_description": "A sentence in English for people.", "needed": 80, "available": 12 }
```

Klien berpegang pada `error`. Bila tidak mengenalnya, klien berpegang pada statusnya. `error_description` tidak pernah mengulang isi permintaan.

`service_limit_reached` datang belakangan daripada yang lain. Klien yang tidak mengenalnya berpegang pada status 429, jadi ia menunggu selama `Retry-After` seperti pada `too_many_requests`. Batas untuk satu akun tetap `too_many_requests`. Run yang sudah mulai berjalan terus saat layanan mencapai batasnya, dan memintanya lagi tetap bekerja.

| `error` | Status | Kapan | Klien |
|---|---|---|---|
| `bad_request` | 400 | Permintaannya tidak sesuai halaman ini | punya kesalahan. Tidak mengulanginya |
| `model_not_offered` | 400 | Modelnya tidak ada di daftar, atau sebuah panggilan menyebut model lain daripada run-nya | meminta akunnya lagi dan membiarkan orangnya memilih |
| `invalid_token` | 401 | Tidak ada token, tidak dikenal, atau jenisnya salah | meminta orangnya masuk |
| `session_expired` | 401 | Token akun terlalu lama tidak dipakai | meminta orangnya masuk |
| `session_revoked` | 401 | Perangkatnya dikeluarkan | meminta orangnya masuk |
| `not_enough_credits` | 402 | Batasnya lebih besar daripada yang tersedia. Dengan `needed` dan `available` | menampilkan kedua angka, dan agent milik sendiri sebagai jalan pertama |
| `cap_reached` | 402 | Sisa batasnya, termasuk bagian penutup, tidak cukup untuk panggilan ini. Dengan `cap_credits` | menghentikan agent dan menyelesaikan run. Filenya tetap ada |
| `account_paused` | 403 | Akunnya sedang tidak boleh memulai apa pun | mengatakannya |
| `not_found` | 404 | Alamatnya tidak ada | |
| `unknown_run` | 404 | Akun ini tidak punya run itu | melupakan run itu |
| `run_finished` | 409 | Run-nya sudah berakhir: diselesaikan, atau melewati `expires_at` | menyelesaikannya, untuk tahu biayanya |
| `run_id_used` | 409 | Lihat [di atas](#run_id-yang-sama-dua-kali) | membuat `run_id` baru |
| `too_many_runs` | 409 | Run yang sedang berjalan di akun ini sudah sebanyak yang boleh | menunggu, atau menyelesaikan run yang dicatatnya |
| `request_too_large` | 413 | Dengan `max_bytes` | memberi tahu agent |
| `too_many_requests` | 429 | Terlalu banyak permintaan, atau sebuah batas per waktu tercapai. Dengan header `Retry-After` dalam detik | menunggu selama itu, dan memberi tahu orangnya berapa lama |
| `service_limit_reached` | 429 | Hanya `POST /v1/runs`: seluruh layanan mencapai batasnya sendiri, misalnya kredit sehari untuk semua akun bersama-sama. Orangnya tidak melakukan apa pun terlalu sering. Dengan header `Retry-After` dalam detik | menunggu selama itu, memberi tahu orangnya berapa lama, dan tidak mengatakan bahwa dia terlalu sering meminta |
| `internal` | 500 | Kesalahan di gateway | mencoba lagi nanti |
| `model_unavailable` | 502 | Pembuat modelnya tidak menjawab | menawarkan mencoba lagi, atau model lain dengan harganya. Tidak pernah menggantinya sendiri |
| `service_off` | 503 | Layanannya dimatikan | mengatakannya |

Akun yang dihentikan sementara, atau layanan yang dimatikan, menolak `POST /v1/estimate`, run baru, dan panggilan ke model. `GET /v1/account`, `GET /v1/runs`, `finish`, dan keluar tetap bekerja, begitu juga meminta lagi run yang sudah mulai.

Bila tidak ada jawaban sama sekali, atau jawabannya berstatus 500 ke atas tanpa header itu, gateway tidak terjangkau. Klien mengatakannya, dan bahwa editor serta agent milik sendiri bekerja seperti biasa.

## Yang ditampilkan klien

| Keadaan | Dari mana klien mengetahuinya |
|---|---|
| Belum masuk | Tidak punya token, atau salah satu dari ketiga kesalahan berstatus 401 |
| Siapa yang masuk, kredit, paket, model | `GET /v1/account` |
| Kira-kira biayanya, dan tidak pernah lebih dari berapa | `POST /v1/estimate` |
| Ke mana kata-katanya pergi | `data_goes_to` |
| Kredit kurang | `not_enough_credits`, atau `cap_credits` di atas `available` sebelum mulai |
| Batasnya hampir tercapai | `Bonekit-Closing` |
| Selesai, dengan biaya dan sisanya | Jawaban `finish` |
| Run yang lalu dan biayanya | `GET /v1/runs` |
| Run-nya gagal | Pengetahuannya sendiri, dan `charged_credits` |
| Pembuat model tidak menjawab | `model_unavailable` |
| Gateway tidak menjawab | Tidak ada jawaban |

## Yang dicatat

Ini aturan untuk kedua pihak, juga saat ada yang tidak beres, dan juga untuk log yang hanya dipakai mencari kesalahan.

**Klien boleh mencatat:** waktu, panggilan, status, nama kesalahan, `run_id`, `id` model, `purpose`, `result`, `check`, ukuran, lama, dan kredit.

**Klien tidak boleh mencatat:** token jenis apa pun, `device_code`, `user_code`, yang ditulis orangnya, yang dijawab model, gambar, film, isi kedua file, nama karakter, file, dan folder, `signed_in_as`, `account_id`, `device_label`, atau isi kesalahan apa pun dari panggilan ke model.

**Gateway boleh mencatat:** waktu, panggilan, status, nama kesalahan, `run_id`, model, jumlah token, ukuran, lama, dan alamat IP yang dipendekkan.

**Gateway tidak boleh mencatat atau menyimpan** isi permintaan dan jawaban, juga teks kesalahan dari pembuat model, karena teks itu bisa mengutip permintaannya. Gateway juga tidak boleh mencatat token dan kode, atau alamat dan nilai yang tidak dikenalnya, karena di dalamnya bisa ada kata-kata orang.

## Terhadap penyalahgunaan

- Hanya model di daftar, hanya dengan token run, hanya sampai batasnya.
- Token run berlaku untuk satu run dan berakhir bersamanya, jadi program yang mencurinya hanya mendapat sedikit.
- Gateway boleh membatasi perangkat, run yang bersamaan, ukuran, permintaan, dan kredit per hari, untuk satu akun dan untuk semuanya. Klien menemui batas itu sebagai kesalahan dari daftar di atas. Batas perangkat terlihat di halaman tempat orangnya menyetujui kode.

## Yang tidak ada di protokol ini

Membayar, mendaftar, faktur, pengembalian uang, menghapus akun, dan mengeluarkan perangkat lain dilakukan di halaman di browser. Aturan untuk kredit yang berakhir, pengembalian uang, dan run gratis milik layanannya.

## Mencobanya

`tests/gateway/fake.mjs` adalah gateway tanpa akun, model, atau jaringan sungguhan. Ia butuh [Node](https://nodejs.org) 22 atau lebih baru, hanya mendengarkan di `127.0.0.1`, dan punya perintah untuk memunculkan setiap kesalahan, yang dijelaskan di bagian atas filenya. Dari bentuk panggilan model ia mengenal `openai-chat`, sebagai aliran.

```sh
node tests/gateway/fake.mjs 8787
```

`tests/gateway.sh` mengujinya terhadap halaman ini, dan berakhir dengan `GATEWAY OK`. Tes yang sama bisa diberi gateway lain, dengan token dari akun yang tidak dipakai siapa pun selama itu. Tesnya memanggil model di sana, jadi memakan beberapa kredit:

```sh
BONEKIT_TOKEN=… tests/gateway.sh https://gateway.example
```

Di sana harus ada model dengan `openai-chat`. Tes yang sengaja memunculkan kesalahan hanya berjalan dengan gateway tiruan, dan mengatakannya.
