// Halofy: pemutar musik untuk pengguna Spotify Premium. Suaranya dari Soloist atau aplikasi Spotify, dua-duanya buatan Spotify.
#![cfg_attr(not(feature = "uji"), windows_subsystem = "windows")]
mod app;
mod brankas;
mod cari;
mod cover;
mod data;
mod fitur;
mod gambar;
mod iklan;
mod ikon;
mod jaringan;
mod kanvas;
mod lengkap;
mod lirik;
mod lirikan;
mod masukan;
mod masuk;
mod penjaga;
mod pusat;
mod setara;
mod siap;
mod soloist;
mod suara;
mod tampilan;
mod web;

// Bagian yang bersentuhan dengan sistem: satu untuk Windows, satu untuk Mac dan Linux.
macro_rules! sistem {
    ($($n:ident $w:literal $l:literal),*) => { $(
        #[cfg(asli)]
        #[path = $w]
        mod $n;
        #[cfg(not(asli))]
        #[path = $l]
        mod $n;
    )* };
}
sistem!(
    hemat "windows/hemat.rs" "lintas/hemat.rs",
    jendela "windows/jendela.rs" "lintas/jendela.rs",
    luar "windows/luar.rs" "lintas/luar.rs",
    media "windows/media.rs" "lintas/media.rs",
    pasang "windows/pasang.rs" "lintas/pasang.rs",
    pulau "windows/pulau.rs" "lintas/pulau.rs",
    spotify "windows/spotify.rs" "lintas/spotify.rs",
    tombol "windows/tombol.rs" "lintas/tombol.rs"
);
#[cfg(not(asli))]
#[path = "lintas/gl.rs"]
mod gl;
#[cfg(target_os = "macos")]
#[path = "lintas/mac.rs"]
mod mac;

fn main() {
    std::panic::set_hook(Box::new(|e| data::catat(e)));
    jendela::siapkan();
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("--pasang") => return pasang::pasang(),
        Some("--copot") => return pasang::copot(),
        // Tanpa ikon di tray, jendela yang tersembunyi tidak bisa dipanggil lagi, jadi dibuka seperti biasa.
        Some("--di-tray") if setara::tersimpan("baki") => jendela::DI_TRAY.store(true, std::sync::atomic::Ordering::Relaxed),
        _ => {}
    }
    if let Some(k) = luar::perintah(&a) {
        std::process::exit(k)
    }
    if let Some(u) = a.first().and_then(|t| setara::tautan(t)) {
        let _ = jendela::AWAL.set(u);
    }
    // Halofy sudah terbuka: cukup dimunculkan.
    if !jendela::sendirian(a.first().is_some_and(|x| x == "--di-tray")) {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let p = pusat::Pusat::baru(tx);
    hemat::siapkan();
    soloist::siapkan();
    if !soloist::nyala() {
        hemat::buka()
    }
    jaringan::mulai(p.clone());
    spotify::mulai(p.clone(), rx);
    if !cfg!(feature = "uji") {
        suara::mulai();
        pulau::mulai(p.clone())
    } else if std::env::var_os("HALO_UJI_SUARA").is_some() {
        suara::mulai();
        if std::env::var_os("HALO_UJI_PULAU").is_some() {
            pulau::mulai(p.clone())
        }
    }
    if let Err(e) = jendela::jalankan(p) {
        data::catat(format!("jendela: {e}"));
        jendela::pesan("Halofy couldn't open its window. Try again, or restart your computer first.")
    }
    if !cfg!(feature = "uji") {
        hemat::kembalikan()
    }
    std::process::exit(0)
}
