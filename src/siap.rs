// Penyiapan Halofy tanpa aplikasi Spotify: login akun, pasang Soloist, lalu pilih Halofy sekali di Spotify.
use crate::app::*;
use crate::fitur::Bentuk;
use crate::kanvas::*;
use crate::tampilan::{id, isian_id};
use crate::{cari, hemat, jendela, masuk, soloist};
use std::rc::Rc;

const DASBOR: &str = "https://developer.spotify.com/dashboard";
const HALAMAN_KUNCI: &str = "https://developer.spotify.com/dashboard/soloist";
const LEBAR: f32 = 560.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Langkah {
    Akun,
    /// Menunggu user selesai di browser.
    Browser,
    Kunci,
    Pasang,
    Pilih,
}
#[derive(Clone)]
pub struct Siap {
    pub l: Langkah,
    pub salah: String,
    /// Client ID yang sedang dipakai login.
    klien: String,
}
fn mulai_dari() -> Langkah {
    if !masuk::ada() {
        Langkah::Akun
    } else if !soloist::terpasang() || !soloist::ada_kunci() {
        Langkah::Kunci
    } else {
        Langkah::Pilih
    }
}

impl App {
    fn siapnya(&mut self) -> Option<&mut Siap> {
        match self.dialog.as_mut().map(|d| &mut d.bentuk) {
            Some(Bentuk::Siap(s)) => Some(s),
            _ => None,
        }
    }
    pub fn siap_buka(&mut self) {
        self.buka_dialog("", "", Bentuk::Siap(Siap { l: Langkah::Akun, salah: String::new(), klien: masuk::klien() }), |_, _| {});
        self.siap_ke(mulai_dari(), "")
    }
    fn siap_ke(&mut self, l: Langkah, salah: &str) {
        let Some(s) = self.siapnya() else { return };
        (s.l, s.salah) = (l, salah.into());
        let klien = s.klien.clone();
        if let Some(d) = &mut self.dialog {
            d.isian = Isian::baru(if l == Langkah::Akun { &klien } else { "" });
            d.isian.s = d.isian.k
        }
        self.fokus = if matches!(l, Langkah::Akun | Langkah::Kunci) { Fokus::Nama } else { Fokus::Tidak };
        if l == Langkah::Pilih {
            soloist::atur_lihat(false);
            std::thread::spawn(soloist::mulai);
            self.siap_pantau()
        }
    }
    pub fn siap_tutup(&mut self) {
        masuk::batal();
        let lihat = self.setelan["lihat"] == true;
        soloist::atur_lihat(lihat);
        if lihat || !soloist::nyala() {
            std::thread::spawn(soloist::berhenti);
        }
    }
    /// Tanpa pemutar: akun gratis cukup melihat-lihat dan mencari.
    fn cuma_lihat(&mut self) {
        self.dialog = None;
        self.setelan["lihat"] = true.into();
        soloist::atur_lihat(true);
        std::thread::spawn(soloist::berhenti);
        self.ganti_mesin(true);
        self.kabari("Browse and search are ready. Playing music needs Spotify Premium.")
    }
    /// Tombol utama atau Enter.
    pub fn siap_lanjut(&mut self, n: String) {
        let Some(s) = self.siapnya() else { return };
        match s.l {
            Langkah::Akun if !n.is_empty() => {
                if !masuk::sah_klien(&n) {
                    return s.salah = "A Client ID has 32 letters and numbers. Copy it again from the dashboard.".into();
                }
                s.klien = n.clone();
                self.siap_ke(Langkah::Browser, "");
                self.kerja(move || masuk::masuk(&n), |a, r| {
                    if a.siapnya().is_none_or(|s| s.l != Langkah::Browser) {
                        return;
                    }
                    match r {
                        Ok(()) => {
                            cari::mulai_lagi();
                            a.siap_ke(mulai_dari(), "");
                            jendela::tampilkan()
                        }
                        // Kosong berarti dibatalkan karena login diulang.
                        Err(e) if e.is_empty() => {}
                        Err(e) => a.siap_ke(Langkah::Akun, &e),
                    }
                })
            }
            Langkah::Kunci if !n.is_empty() => {
                self.siap_ke(Langkah::Pasang, "");
                self.kerja(move || if soloist::terpasang() { Ok(()) } else { soloist::pasang() }.and_then(|_| soloist::simpan_kunci(&n)), |a, r| match r {
                    Ok(()) => a.siap_ke(Langkah::Pilih, ""),
                    Err(e) => a.siap_ke(Langkah::Kunci, &e),
                })
            }
            _ => {}
        }
    }
    fn siap_pantau(&mut self) {
        let k = soloist::keadaan();
        let Some(s) = self.siapnya().filter(|s| s.l == Langkah::Pilih) else { return };
        s.salah = k.salah;
        soloist::mulai(); // tidak berbuat apa-apa kalau sudah jalan
        if k.masuk {
            self.dialog = None;
            self.setelan["lihat"] = false.into();
            self.ganti_mesin(true);
            return self.kabari("You're all set. The Spotify app can stay closed from now on.");
        }
        self.tunda(500, |a| a.siap_pantau())
    }
    /// Pindah antara Soloist dan aplikasi Spotify.
    pub fn ganti_mesin(&mut self, y: bool) {
        self.setelan["mesin"] = if y { "soloist" } else { "spotify" }.into();
        self.simpan_setelan();
        soloist::atur(y);
        cari::mulai_lagi();
        if y {
            std::thread::spawn(soloist::mulai);
            hemat::kembalikan() // jendela Spotify yang tersembunyi dimunculkan lagi supaya bisa ditutup
        } else {
            std::thread::spawn(soloist::berhenti);
            hemat::buka()
        }
        self.orang = None;
        self.mulai_lagi();
        self.muat_akun()
    }
    /// Menu profil waktu memakai Soloist.
    pub fn menu_mesin(&self) -> Vec<Pilih> {
        let mut l = vec![];
        if !masuk::ada() || !soloist::keadaan().masuk {
            l.push(pilihan(if masuk::ada() { "Set up player" } else { "Connect Spotify" }, |a| a.siap_buka()))
        }
        if cfg!(windows) {
            l.push(pilihan("Use the Spotify app instead", |a| {
                a.ganti_mesin(false);
                a.kabari("Back to the Spotify app")
            }))
        }
        if !masuk::ada() {
            return l;
        }
        l.push(pilihan("Log out", |a| {
            a.buka_dialog("Log out?", "", Bentuk::Tanya(if cfg!(windows) { "Halofy forgets this account and your Soloist key, then goes back to the Spotify app." } else { "Halofy forgets this account and your Soloist key." }.into(), "Log out"), |a, _| {
                a.lupakan_akun(); // riwayatnya tidak ikut ke akun berikutnya
                cari::lupakan_beranda();
                a.setelan["lihat"] = false.into();
                soloist::atur_lihat(false);
                masuk::keluar();
                soloist::lupa_kunci(); // sebelum mesinnya diganti, supaya pemutarnya tidak dinyalakan lagi
                std::thread::spawn(soloist::keluar);
                a.ganti_mesin(!cfg!(windows));
                a.kabari("Logged out")
            })
        }));
        l
    }

    // ---------- gambar ----------
    fn pil(&mut self, t: &'static str, kanan: f32, y: f32, utama: bool, bisa: bool, f: impl Fn(&mut App) + 'static) -> f32 {
        let g = gaya(15.0, 800);
        let w = self.k.lebar(t, g) + 44.0;
        let b = kotak(kanan - w, y, w, 42.0);
        let s = self.tekan(b, id(("siap", t)), "", f);
        self.k.bulat(b, 21.0, if utama { putih(if bisa { 1.0 - 0.08 * s } else { 0.4 }) } else { putih(0.12 + 0.08 * s) });
        self.k.tulis(t, g.tengah(), b.x, b.y + 11.0, b.w, if utama { gelap() } else { putih(1.0) });
        b.x
    }
    /// Satu petunjuk bernomor, dengan tombol kecil di kanannya.
    fn petunjuk(&mut self, no: usize, t: &str, q: Kotak, tombol: Option<(&'static str, Aksi)>) {
        self.k.bulat(kotak(q.x, q.y + 6.0, 28.0, 28.0), 14.0, putih(0.14));
        self.k.tulis(&no.to_string(), gaya(14.0, 800).tengah(), q.x, q.y + 11.5, 28.0, putih(1.0));
        let mut kanan = q.kanan();
        if let Some((n, f)) = tombol {
            let g = gaya(14.0, 700);
            let w = self.k.lebar(n, g) + 30.0;
            let b = kotak(q.kanan() - w, q.y + 3.0, w, 34.0);
            let s = self.tekan(b, id(("petunjuk", no, n)), "", move |a| f(a));
            self.k.bulat(b, 17.0, putih(0.14 + 0.1 * s));
            self.k.tulis(n, g.tengah(), b.x, b.y + 8.0, b.w, putih(1.0));
            kanan = b.x - 14.0
        }
        let g = gaya(15.0, 500).baris(2).tinggi(1.35);
        let w = kanan - q.x - 42.0;
        let dua = self.k.lebar(t, gaya(15.0, 500)) > w;
        self.k.tulis(t, g, q.x + 42.0, q.y + if dua { 0.0 } else { 10.0 }, w, putih(0.92));
    }
    fn kotak_isian(&mut self, q: Kotak, kosong: &str, rahasia: bool) {
        self.catat_kena(q, isian_id(Fokus::Nama), "", Some(Rc::new(|_| {})));
        self.k.bulat(q, 15.0, putih(0.1));
        self.k.bingkai(q, 15.0, putih(if self.fokus == Fokus::Nama { 0.5 } else { 0.16 }), 1.0);
        let d = kotak(q.x + 16.0, q.y, q.w - 32.0, q.h);
        let n = self.dialog.as_ref().map_or(0, |d| d.isian.t.len());
        if rahasia && n > 0 {
            // Kuncinya tidak pernah ditampilkan.
            self.k.tulis(&"•".repeat(n.min(48)), gaya(16.0, 500), d.x, q.y + 13.0, d.w, putih(1.0));
            return;
        }
        self.isian(d, Fokus::Nama, kosong, 16.0)
    }
    pub fn siap_gambar(&mut self) {
        let Some(s) = self.siapnya().cloned() else { return };
        let isi = self.dialog.as_ref().is_some_and(|d| !d.isian.teks().trim().is_empty());
        let (judul, ket, tg) = match s.l {
            Langkah::Akun => (if cfg!(windows) { "Play without the Spotify app" } else { "Connect to Spotify" }, "Connect your account once and Halofy plays music on its own. On Spotify Free you can browse and search.", 464.0),
            Langkah::Browser => ("Finish in your browser", "Log in to Spotify there, then choose Agree. This window moves on by itself.", 212.0),
            Langkah::Kunci => ("Add the player", "Soloist is Spotify's own player and needs Premium. On Spotify Free, choose Just browse.", 382.0),
            Langkah::Pasang => ("Installing the player...", "Downloading Soloist straight from Spotify, about 10 MB.", 212.0),
            Langkah::Pilih => ("Pick Halofy in Spotify", "You only do this once, in the Spotify app on this computer with the same account.", 382.0),
        };
        let penuh = kotak(0.0, 0.0, self.w, self.t);
        // Klik di luar tidak menutup, supaya langkahnya tidak hilang waktu bolak-balik ke browser.
        self.catat_kena(penuh, id("dialog-luar"), "", None);
        self.k.bulat(penuh, 0.0, warna(8, 5, 12, 0.55));
        let q = kotak(((self.w - LEBAR) / 2.0).round(), ((self.t - tg) / 2.0).round(), LEBAR, tg);
        self.catat_kena(q, id("dialog"), "", None);
        self.k.bayang(q, 28.0, 30.0, 0.5);
        self.k.bulat(q, 28.0, muka(37, 29, 46, 1.0));
        self.k.tepi(q, 28.0, 1.0);
        let d = kotak(q.x + 28.0, q.y + 24.0, q.w - 56.0, q.h - 48.0);
        let no = match s.l {
            Langkah::Akun | Langkah::Browser => 0,
            Langkah::Kunci | Langkah::Pasang => 1,
            Langkah::Pilih => 2,
        };
        for i in 0..3 {
            self.k.bulat(kotak(d.kanan() - 62.0 + i as f32 * 22.0, d.y + 12.0, 18.0, 5.0), 2.5, putih(if i <= no { 0.95 } else { 0.22 }))
        }
        self.k.tulis(judul, gaya(23.0, 800), d.x, d.y, d.w - 76.0, putih(1.0));
        self.k.tulis(ket, gaya(15.0, 500).baris(2).tinggi(1.45), d.x, d.y + 38.0, d.w, putih(0.76));
        let y = d.y + 96.0;
        let b = |i: usize| kotak(d.x, y + i as f32 * 50.0, d.w, 40.0);
        let tautan = |u: &'static str| -> Aksi { Rc::new(move |_: &mut App| masuk::buka(u)) };
        let mut catatan = "";
        match s.l {
            Langkah::Akun => {
                self.petunjuk(1, "Create an app in Spotify's dashboard and tick Web API.", b(0), Some(("Open dashboard", tautan(DASBOR))));
                self.petunjuk(2, "Add http://127.0.0.1:8989/login as its redirect address.", b(1), Some(("Copy address", Rc::new(|a: &mut App| a.kabari(if jendela::salin(masuk::ALAMAT) { "Address copied" } else { "Couldn't copy the address" })))));
                self.petunjuk(3, "Paste the app's Client ID here. No secret needed.", b(2), None);
                self.kotak_isian(kotak(d.x, y + 152.0, d.w, 48.0), "Client ID", false);
                // Aturan Spotify: pemilik app di dasbornya harus Premium.
                self.k.tulis("Spotify requires the app's owner to have Premium. On Free, a friend with Premium can add you to their app and share its Client ID.", gaya(13.0, 500).baris(2).tinggi(1.35), d.x, y + 210.0, d.w, putih(0.62));
            }
            Langkah::Kunci => {
                self.petunjuk(1, "Get your personal key from Spotify's Soloist page.", b(0), Some(("Open page", tautan(HALAMAN_KUNCI))));
                self.petunjuk(2, "Paste it here. It stays on this computer.", b(1), None);
                self.kotak_isian(kotak(d.x, y + 102.0, d.w, 48.0), "Soloist key", true)
            }
            Langkah::Pilih => {
                self.petunjuk(1, "Play any song in the Spotify app.", b(0), Some(("Open Spotify", Rc::new(|_: &mut App| drop(std::thread::spawn(hemat::tampilkan))))));
                self.petunjuk(2, "Click the devices icon at the bottom right, then choose Halofy.", b(1), None);
                self.petunjuk(3, if cfg!(target_os = "macos") { "If your Mac asks about the local network, choose Allow." } else if cfg!(windows) { "If Windows asks about network access, choose Allow." } else { "If a firewall asks about network access, choose Allow." }, b(2), None);
                catatan = if soloist::keadaan().tahu { "Waiting for Spotify..." } else { "Starting the player..." }
            }
            _ => {}
        }
        let by = q.bawah() - 66.0;
        let x = match s.l {
            Langkah::Akun => self.pil("Log in", d.kanan(), by, true, isi, |a| a.dialog_simpan()),
            Langkah::Browser => self.pil("Open again", d.kanan(), by, true, true, |a| {
                let k = a.siapnya().map_or(String::new(), |s| {
                    s.l = Langkah::Akun;
                    s.klien.clone()
                });
                a.siap_lanjut(k)
            }),
            Langkah::Kunci => self.pil("Install player", d.kanan(), by, true, isi, |a| a.dialog_simpan()),
            _ => d.kanan() + 10.0,
        };
        let x = if s.l == Langkah::Kunci { self.pil("Just browse", x - 10.0, by, false, true, |a| a.cuma_lihat()) } else { x };
        let x = self.pil("Cancel", x - 10.0, by, false, true, |a| a.mundur());
        let (t, c) = if s.salah.is_empty() { (catatan, putih(0.72)) } else { (s.salah.as_str(), merah()) };
        self.k.tulis(t, gaya(14.0, 600).baris(3).tinggi(1.3), d.x, by + if t.len() < 40 { 12.0 } else { -2.0 }, x - d.x - 16.0, c);
    }
}
