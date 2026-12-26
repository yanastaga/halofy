<div align="center">

<img src="ikon.png" width="104" alt="Ikon Halochord">

# Halochord

**Musikmu, di balik kaca.**

Pemutar musik Windows gratis untuk pengguna Spotify Premium, dengan tampilan kaca, lirik berjalan, dan Dynamic Island.<br>
Seluruhnya ditulis dengan Rust, tanpa mesin browser.

[**Unduh untuk Windows**](https://github.com/yanastaga/halochord/releases/latest) · [English](README.md)

<img src="docs/home.webp" alt="Beranda Halochord">

<img src="docs/island.webp" alt="Dynamic Island yang membesar dan mengecil">

<img src="docs/lyrics.webp" alt="Lirik layar penuh">

</div>

## Cara pasang

Butuh Windows, internet, dan **Spotify Premium**. Halochord dibuat dan diuji di Windows 11.

1. Unduh `Halochord.exe` dari [Releases](https://github.com/yanastaga/halochord/releases/latest), lalu taruh di folder tersendiri. Filenya belum bertanda tangan digital, jadi Windows bisa memberi peringatan saat pertama dibuka.
2. Pilih cara memutar musiknya:

**A. Dengan aplikasi Spotify.** Pasang aplikasi Spotify versi terbaru, login di sana, lalu buka Halochord. Spotify harus tetap berjalan di latar belakang.

**B. Tanpa aplikasi Spotify berjalan.** Disiapkan sekali saja:

1. Klik tombol profil di Halochord, pilih **Play without the Spotify app**.
2. Buat app di [dashboard Spotify](https://developer.spotify.com/dashboard) dengan alamat redirect `http://127.0.0.1:8989/login`. Centang **Web API** kalau ditanya.
3. Tempel **Client ID** ke Halochord, lalu login. Client secret tidak dipakai.
4. Ambil kunci pribadimu di [halaman Soloist](https://developer.spotify.com/dashboard/soloist), lalu tempel. Halochord mengunduh Soloist langsung dari Spotify.
5. Putar lagu di aplikasi Spotify, buka daftar perangkat, pilih **Halochord**. Setelah itu aplikasi Spotify boleh ditutup.

**Tidak ada di sini:** unduhan offline, equalizer, crossfade, aktivitas teman, dan video musik. Di cara B, mix buatan Spotify seperti Discover Weekly, folder playlist, Jam, dan pengurutan antrean juga tidak tersedia.

## Data kamu

Login dan kunci Soloist tersimpan di komputermu, di folder `sistem` di sebelah aplikasinya. Jangan bagikan folder itu. Tidak ada server, iklan, atau pelacakan. Judul lagu dan artis dikirim ke [LRCLIB](https://lrclib.net) untuk mencari lirik.

## Catatan

Halochord adalah proyek hobi independen dan nonkomersial. **Halochord tidak dibuat oleh, berafiliasi dengan, atau didukung Spotify.** Spotify adalah merek dagang Spotify AB, dan Dynamic Island merek dagang Apple Inc. Kalau ada keberatan soal hak cipta atau merek, silakan [buka issue](https://github.com/yanastaga/halochord/issues).

Lagu, artis, cover, dan lirik di gambar hanya karangan. Lisensi: [MIT](LICENSE).
