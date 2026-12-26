<div align="center">

<img src="ikon.png" width="104" alt="Ikon Halofy">

# Halofy

**Musikmu, di balik kaca.**

Pemutar musik gratis untuk pengguna Spotify Premium di Windows, Mac, dan Linux, dengan tampilan kaca, lirik berjalan, dan Dynamic Island.<br>
Seluruhnya ditulis dengan Rust, tanpa mesin browser.

[**Unduh**](https://github.com/yanastaga/halofy/releases/latest) · [Cara pasang](#cara-pasang) · [English](README.md)

![Wajib Spotify Premium untuk memutar](https://img.shields.io/badge/Spotify%20Premium-wajib%20untuk%20memutar-1ed760)
![Windows, Mac, dan Linux](https://img.shields.io/badge/Windows%20%7C%20Mac%20%7C%20Linux-7a5cff)
![Rust](https://img.shields.io/badge/100%25-Rust-ffb35c)

<img src="docs/home.webp" alt="Beranda Halofy">

<img src="docs/island.webp" alt="Dynamic Island kaca yang membesar dan mengecil">

<img src="docs/lyrics.webp" alt="Lirik layar penuh">

<sub>Teks lirik di rekaman ini cuma contoh.</sub>

</div>

> [!IMPORTANT]
> **Memutar lagu wajib Spotify Premium.** Akun gratis hanya bisa melihat-lihat dan mencari. Halofy memutar lagu lewat pemutar buatan Spotify sendiri, dengan akunmu sendiri. Halofy tidak membuka fitur Premium dan tidak mengunduh lagu.

## Cara pasang

Butuh internet, dan **Spotify Premium** untuk memutar lagu.

### 1. Unduh aplikasinya

Unduh berkas yang sesuai dengan komputermu dari [Releases](https://github.com/yanastaga/halofy/releases/latest).

| Komputer | Berkas |
| --- | --- |
| **Windows** 64-bit | `Halofy.exe` |
| **Mac** dengan Apple silicon (M1 ke atas) | `Halofy-mac.zip` |
| **Linux** Intel atau AMD | `Halofy-linux-x64.tar.gz` |
| **Linux** ARM | `Halofy-linux-arm64.tar.gz` |

**Windows:** taruh `Halofy.exe` di folder tersendiri, misalnya folder `Halofy` di Documents, lalu buka. Setelannya disimpan di sebelah aplikasinya. Filenya belum bertanda tangan digital, jadi Windows bisa menampilkan peringatan biru saat pertama dibuka. Kalau kamu mengunduhnya dari halaman ini, pilih **More info**, lalu **Run anyway**.

**Mac:** buka zip-nya, pindahkan Halofy ke **Applications**, lalu buka. Halofy belum ditandatangani dengan akun pengembang Apple, jadi macOS akan menahannya saat pertama dibuka. Kalau kamu mengunduhnya dari halaman ini, buka **System Settings > Privacy & Security**, gulir ke bawah, lalu pilih **Open Anyway**.

**Linux:** butuh sistem keluaran 2024 ke atas, misalnya Ubuntu 24.04. Ekstrak berkasnya, lalu jalankan `halofy` dari foldernya. Supaya muncul di menu aplikasi, jalankan `./halofy --pasang` sekali. Dynamic Island butuh X11 atau XWayland, yang sudah ada di kebanyakan desktop.

> [!NOTE]
> Halofy dibuat dan dipakai tiap hari di Windows 11. Versi Mac dan Linux masih baru: setiap perubahan diuji di komputer GitHub dengan data contoh, tapi belum banyak dipakai di komputer sungguhan. Kalau ada yang aneh, silakan [buka issue](https://github.com/yanastaga/halofy/issues).

### 2. Pilih cara memutar musik

Halofy hanya memutar lewat pemutar buatan Spotify sendiri, jadi memutar lagu selalu butuh Premium.

| | A. Dengan aplikasi Spotify | B. Dengan Soloist |
| --- | --- | --- |
| **Jalan di** | Windows | Windows, Mac, dan Linux |
| **Persiapan** | Tidak ada | Beberapa menit, sekali saja |
| **Aplikasi Spotify** | Harus tetap terbuka di latar belakang | Boleh ditutup setelah selesai |
| **Cocok untuk** | Coba-coba dulu | Dipakai tiap hari |

**Untuk A,** pasang aplikasi Spotify versi terbaru, login di sana, lalu buka Halofy. Selesai.

**Untuk B,** ikuti tiga langkah di bawah. [Soloist](https://developer.spotify.com/personal/documentation/soloist) adalah pemutar latar belakang buatan Spotify, dan Halofy mengunduhnya langsung dari Spotify. Aplikasi Spotify di komputer dibutuhkan sekali saja, di langkah terakhir.

**Pakai Spotify Free?** Kerjakan langkah 1 di bawah, lalu pilih **Just browse** di langkah 2. Spotify mewajibkan pemilik Client ID punya Premium, jadi minta teman atau keluarga yang Premium untuk [mendaftarkanmu di app miliknya](#memasangkan-untuk-keluarga-atau-teman).

### 3. Pasang Soloist

Di Windows, klik tombol profil di kanan atas, lalu pilih **Play without the Spotify app**. Di Mac dan Linux, jendela yang sama bernama **Connect to Spotify**. Jendela itu akan memandumu.

**Langkah 1: sambungkan akun**

<img src="docs/setup-1.webp" width="560" alt="Jendela pertama, dengan tombol Open dashboard, Copy address, dan kolom Client ID">

1. Klik **Open dashboard**, login dengan akun Spotify kamu, lalu pilih **Create app**.
2. Isi nama dan deskripsinya, bebas.
3. Klik **Copy address** di Halofy, tempel di bagian **Redirect URIs**, lalu klik **Add**. Isinya harus persis `http://127.0.0.1:8989/login`.
4. Centang **Web API** kalau ditanya, setujui syarat Spotify, lalu simpan.
5. Salin **Client ID** dari halaman app itu, tempel ke Halofy, lalu klik **Log in**. Browser akan terbuka, pilih **Agree**. Client secret tidak pernah dipakai.

**Langkah 2: tambahkan pemutarnya**

<img src="docs/setup-2.webp" width="560" alt="Jendela kedua, dengan kolom kunci Soloist dan tombol Just browse">

1. Klik **Open page**, lalu buat kunci Soloist di halaman itu.
2. Tempel ke Halofy, lalu klik **Install player**. Unduhannya sekitar 10 MB.

Kunci ini pribadi, seperti kata sandi. Jangan dibagikan.

**Langkah 3: pilih Halofy, sekali saja**

<img src="docs/setup-3.webp" width="560" alt="Jendela ketiga, menunggu Halofy dipilih di Spotify">

1. Buka aplikasi Spotify di komputer yang sama, dengan akun yang sama, lalu putar lagu apa saja.
2. Klik ikon perangkat di kanan bawah, lalu pilih **Halofy**.
3. Kalau komputermu bertanya soal akses jaringan, pilih **Allow**.

Setelah itu aplikasi Spotify boleh ditutup.

### Kalau ada masalah

| Yang muncul | Solusinya |
| --- | --- |
| Browser bilang alamat redirect tidak valid | Buka app kamu di dashboard, klik **Edit** di sebelah **App details**, dan pastikan alamatnya persis `http://127.0.0.1:8989/login`, pakai `http` dan tanpa garis miring di akhir. |
| "A Client ID has 32 letters and numbers" | Salin ulang Client ID. Client secret bentuknya mirip, tapi tidak bisa dipakai. |
| Halofy tidak ada di daftar perangkat Spotify | Biarkan jendela pemasangannya terbuka, pastikan akunnya sama, dan izinkan Halofy serta Soloist di firewall. |
| Login berhasil, tapi koleksinya kosong | Kalau Client ID-nya milik orang lain, dia harus mendaftarkanmu dulu. Lihat di bawah. |
| "The player keeps stopping" | Buat kunci Soloist baru. Di Halofy, pilih **Log out** di menu profil, lalu ulangi pemasangannya dengan kunci baru itu. |
| Lagu berhenti beberapa menit setelah layar mati, waktu pakai baterai | Laptopnya tertidur. Di Windows, buka **Settings > System > Power & battery**, lalu panjangkan waktu tidur saat memakai baterai. |

Setiap versi Soloist berhenti berfungsi setelah 90 hari. Halofy mengunduh versi barunya sendiri sebelum itu.

### Memasangkan untuk keluarga atau teman

Mereka tidak perlu membuat app sendiri di dashboard. Buka app kamu, masuk ke **User Management**, lalu tambahkan nama dan email akun Spotify mereka (harus persis sama). Spotify membolehkan [paling banyak lima orang selain kamu](https://developer.spotify.com/personal/documentation/web-api/concepts/user-management). Setelah itu mereka bisa memakai Client ID kamu di langkah 1. Untuk memutar lagu, masing-masing tetap butuh Spotify Premium dan kunci Soloist sendiri.

### Yang tidak tersedia

Tidak ada unduhan offline, equalizer, crossfade, aktivitas teman, dan video musik. Dengan Soloist, mix buatan Spotify seperti Discover Weekly, folder playlist, Jam, dan pengurutan antrean juga tidak tersedia. Untuk kembali ke cara A di Windows, buka menu profil dan pilih **Use the Spotify app instead**.

## Data kamu

Login dan kunci Soloist tersimpan di komputermu, di folder bernama `sistem`. Jangan bagikan folder itu. Letaknya di sebelah `Halofy.exe` di Windows, di `~/Library/Application Support/Halofy` di Mac, dan di `~/.local/share/halofy` di Linux. Lirik dan cover tidak disimpan di komputermu. Tidak ada server, iklan, atau pelacakan. Judul lagu dan artis dikirim ke [LRCLIB](https://lrclib.net) untuk mencari lirik.

## Dibuat dengan Rust

Semua kode Halofy ditulis dengan Rust, sekitar 19.000 baris. Tidak ada Electron atau mesin browser: jendela, lirik, dan Dynamic Island digambar lewat OpenGL, dengan kode tampilan yang sama di ketiga sistem. Di laptop Windows kami, Halofy memakai 175 sampai 215 MB memori dan sekitar 10% dari satu inti prosesor waktu memutar lagu.

Yang bukan buatan kami hanya suaranya. Suara berasal dari aplikasi Spotify atau Soloist, program milik Spotify yang kodenya tertutup dan tidak ada di repo ini.

Untuk merakit sendiri di Windows 64-bit (cara untuk Mac dan Linux ada di [README bahasa Inggris](README.md#build-it-yourself)), pasang [Rust](https://rustup.rs), lalu jalankan:

```
rustup toolchain install stable-x86_64-pc-windows-gnu
git clone https://github.com/yanastaga/halofy
cd halofy
cargo +stable-x86_64-pc-windows-gnu run --locked --example rakit -- Halofy.exe
```

Hasilnya `Halofy.exe` di folder yang sama. Daftar isi kodenya ada di [README bahasa Inggris](README.md#find-your-way-around).

## Catatan

Halofy adalah proyek hobi independen dan nonkomersial. **Halofy tidak dibuat oleh, berafiliasi dengan, atau didukung Spotify.** Spotify adalah merek dagang Spotify AB, dan Dynamic Island merek dagang Apple Inc. Kalau ada keberatan soal hak cipta atau merek, silakan [buka issue](https://github.com/yanastaga/halofy/issues).

Sampai versi 4.4.1 namanya Halochord. Nama lagu, artis, dan cover di gambar milik pemiliknya masing-masing, dan teks liriknya hanya contoh. Lisensi: [MIT](LICENSE).
