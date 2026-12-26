// Tanda ceklis, pilih artis atau album, radio, pilih banyak lagu, dan susunan koleksi.
use crate::app::*;
use crate::fitur::Bentuk;
use crate::data::catat;
use crate::kanvas::{hijau, putih, Kotak};
use crate::{cari, ikon, soloist};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

#[derive(Default)]
pub struct Lengkap {
    /// Playlist yang boleh diubah, dan lagu apa saja di dalamnya.
    pub isi: HashMap<String, HashSet<String>>,
    /// Gabungan semuanya, untuk tanda ceklis.
    pub ada: HashSet<String>,
    kapan: Option<Instant>,
    sedang: bool,
    ulangi: bool,
    /// Playlist yang perubahannya masih dikirim.
    ubah: HashSet<String>,
    /// Perubahan berikutnya untuk playlist yang masih dikirim itu.
    tunggu: Vec<Ubahan>,
    /// Lagu yang sedang dipilih bersamaan di halaman ini.
    pub pilih: Vec<Isi>,
    pub jangkar: Option<usize>,
    pub ctrl: bool,
    pub shift: bool,
    pub saring_menu: Isian,
    pub saring_sisi: Isian,
    pub cari_sisi: bool,
    /// Deretan jenis di koleksi digeser ke ujung kanannya.
    pub keping_ujung: bool,
    /// Kolom kiri cuma menampilkan playlist buatan sendiri.
    pub sendiri: bool,
    /// Panel kanan menampilkan yang baru diputar, bukan antrean.
    pub riwayat: bool,
    /// Lagu yang diselipkan smart shuffle, dan sudah berapa lagu sejak yang terakhir.
    pub saranku: HashSet<String>,
    pintar_ke: u32,
    memintar: bool,
    /// Ada saran yang sudah di antrean tapi belum diputar.
    terselip: bool,
    /// Mode acak yang dipilih sebelum ada lagu.
    ingin_acak: Option<bool>,
}
struct Ubahan {
    u: String,
    n: String,
    l: Vec<String>,
    /// Lagu yang keadaannya memang berubah.
    beda: Vec<String>,
    masuk: bool,
}
pub const SUSUNAN: [&str; 5] = ["Default order", "Recently played", "Alphabetical", "Creator", "Recently added"];
pub const RUPA_SISI: [&str; 3] = ["Compact", "List", "Grid"];
pub const TOMBOL: &[(&str, &str)] = &[
    ("Play or pause", "Space"),
    ("Next song", "Ctrl + Right"),
    ("Previous song", "Ctrl + Left"),
    ("Volume up", "Ctrl + Up"),
    ("Volume down", "Ctrl + Down"),
    ("Back 10 seconds", "Shift + Left"),
    ("Forward 10 seconds", "Shift + Right"),
    ("Mute", "M"),
    ("Shuffle mode", "S"),
    ("Repeat", "R"),
    ("Like this song", "B"),
    ("Add to playlist", "A"),
    ("Quick jump", "Ctrl + K"),
    ("Search", "C"),
    ("Home", "Ctrl + H"),
    ("Liked Songs", "Ctrl + L"),
    ("Playing artist", "Ctrl + Shift + A"),
    ("Playing album", "Ctrl + Shift + B"),
    ("Settings", "Ctrl + ,"),
    ("Show or hide library", "Ctrl + B"),
    ("Find in playlist", "Ctrl + F"),
    ("Queue", "Q"),
    ("Lyrics", "L"),
    ("Full screen", "F"),
    ("Dynamic Island", "Ctrl + M"),
    ("Quit", "Ctrl + Q"),
    ("Go back", "Alt + Left"),
    ("Go forward", "Alt + Right"),
    ("New playlist", "Ctrl + N"),
    ("Move between songs", "Up / Down"),
    ("Extend selection", "Shift + Up / Down"),
    ("Select all songs", "Ctrl + A"),
    ("Copy song links", "Ctrl + C"),
    ("Cut songs", "Ctrl + X"),
    ("Paste song links", "Ctrl + V"),
    ("Play selection next", "Shift + N"),
    ("Queue selection", "Shift + Q"),
    ("Remove selected songs", "Delete"),
];

fn gabung(l: &[Isi]) -> String {
    l.iter().map(|x| x.u.as_str()).collect::<Vec<_>>().join(",")
}

impl App {
    // ---------- ada di playlist mana saja ----------
    /// Baca isi playlist sendiri. Cuma yang berubah yang diambil lagi; `paksa` = baru saja ada yang diubah.
    pub fn muat_isi_pl(&mut self, paksa: bool) {
        if self.lkp.sedang {
            self.lkp.ulangi |= paksa;
            return;
        }
        if !paksa && self.lkp.kapan.is_some_and(|k| k.elapsed().as_secs() < 60) {
            return;
        }
        self.lkp.sedang = true;
        let l: Vec<String> = self.pustaka.iter().filter(|p| p.j() == "playlist" && !p.suka).map(|p| p.u.clone()).collect();
        self.tanya_akun(move || cari::isi_sendiri(l), |a, v| {
            a.lkp.sedang = false;
            if salah(&v).is_some() {
                return;
            }
            a.lkp.kapan = Some(Instant::now());
            if std::mem::take(&mut a.lkp.ulangi) || !a.lkp.ubah.is_empty() {
                return a.tunda(900, |a| a.muat_isi_pl(true)); // sudah berubah lagi sementara dibaca
            }
            a.lkp.isi = v["pl"].as_array().into_iter().flatten().map(|x| (teks(x, "u"), x["l"].as_array().into_iter().flatten().filter_map(|y| y.as_str().map(String::from)).collect())).collect();
            a.susun_ada()
        })
    }
    pub fn susun_ada(&mut self) {
        self.lkp.ada = self.lkp.isi.values().flatten().cloned().collect();
        self.segarkan_ceklis()
    }
    /// Catat dulu di layar, sambil menunggu Spotify.
    pub fn catat_isi(&mut self, pl: &str, l: &[Isi], ada: bool) {
        let s = self.lkp.isi.entry(pl.into()).or_default();
        for x in l {
            if ada {
                s.insert(x.u.clone());
            } else {
                s.remove(&x.u);
            }
        }
        self.susun_ada()
    }
    pub fn bercentang(&self, x: &Item) -> bool {
        x.lagu() && self.lkp.ada.contains(&x.u)
    }
    /// Playlist yang boleh ditambahi lagu.
    pub fn playlist_sendiri(&self) -> Vec<Isi> {
        self.pustaka.iter().filter(|p| p.j() == "playlist" && !p.suka && (self.lkp.isi.contains_key(&p.u) || self.lkp.isi.is_empty() || self.punya(&p.u) == Some(true))).cloned().collect()
    }
    /// Menu "Add to playlist": tiap playlist diberi centang kalau lagunya sudah ada di sana.
    pub fn menu_ceklis(&mut self, l: Vec<Isi>, q: Kotak, kanan: bool, pemilik: u64) {
        self.buka_opsi(q, kanan, pemilik, vec![]);
        self.isi_ceklis(l)
    }
    pub fn isi_ceklis(&mut self, l: Vec<Isi>) {
        self.lkp.saring_menu = Isian::default();
        self.isi_opsi(vec![]);
        let banyak = self.playlist_sendiri().len() > 7;
        if let Some(o) = &mut self.opsi {
            o.ceklis = l;
            o.cari = banyak
        }
        self.segarkan_ceklis();
        self.muat_isi_pl(false)
    }
    pub fn segarkan_ceklis(&mut self) {
        let Some(l) = self.opsi.as_ref().map(|o| o.ceklis.clone()).filter(|l| !l.is_empty()) else { return };
        let q = self.lkp.saring_menu.teks().trim().to_lowercase();
        let mut m = vec![judul(if l.len() > 1 { format!("Add {} songs to", l.len()) } else { "Add to playlist".into() })];
        if q.is_empty() {
            let y = l.clone();
            m.push(pilihan("+ New playlist", move |a| a.buat_baru(y.clone())))
        }
        let mut pl = self.playlist_sendiri();
        pl.insert(0, self.pustaka.iter().find(|p| p.suka).cloned().unwrap_or_else(|| Rc::new(Item { u: "suka".into(), n: "Liked Songs".into(), g: "https://misc.scdn.co/liked-songs/liked-songs-300.png".into(), suka: true, ..Default::default() })));
        for p in pl.into_iter().filter(|p| q.is_empty() || p.n.to_lowercase().contains(&q)) {
            let (y, p2) = (l.clone(), p.clone());
            let mut x = pilihan(p.n.clone(), move |a| a.alih_ceklis(&y, &p2));
            x.tetap = true;
            x.centang = Some(l.iter().all(|x| self.di_dalam(&p, x)));
            x.x = Some(p);
            m.push(x)
        }
        if m.len() == 1 {
            m.push(judul("No playlist with that name"))
        }
        if let Some(o) = &mut self.opsi {
            o.isi = m
        }
    }
    pub fn di_dalam(&self, pl: &Item, x: &Item) -> bool {
        if pl.suka { self.disukai.contains(&x.u) } else { self.lkp.isi.get(&pl.u).is_some_and(|s| s.contains(&x.u)) }
    }
    /// Centang diklik: tambahkan yang belum ada, atau buang kalau semuanya sudah ada.
    fn alih_ceklis(&mut self, l: &[Isi], pl: &Isi) {
        let buang = l.iter().all(|x| self.di_dalam(pl, x));
        let mut m: Vec<Isi> = vec![];
        for x in l {
            if self.di_dalam(pl, x) == buang && !m.iter().any(|y| y.u == x.u) {
                m.push(x.clone())
            }
        }
        if pl.suka { self.suka_banyak(m, !buang) } else { self.ubah_isi(m, pl, !buang) }
    }
    /// Masukkan (atau buang) beberapa lagu. Layarnya langsung berubah; kalau Spotify menolak, dikembalikan.
    pub fn ubah_isi(&mut self, l: Vec<Isi>, pl: &Isi, masuk: bool) {
        if l.is_empty() {
            return;
        }
        // Yang dikembalikan kalau gagal cuma yang memang berubah.
        let beda: Vec<Isi> = l.iter().filter(|x| self.di_dalam(pl, x) != masuk).cloned().collect();
        self.catat_isi(&pl.u, &beda, masuk);
        let r = Ubahan { u: pl.u.clone(), n: pl.n.clone(), l: l.iter().map(|x| x.u.clone()).collect(), beda: beda.iter().map(|x| x.u.clone()).collect(), masuk };
        // Playlist yang sama diubah satu per satu, menurut urutan kliknya.
        if self.lkp.ubah.insert(r.u.clone()) { self.kirim_isi(r) } else { self.lkp.tunggu.push(r) }
    }
    fn kirim_isi(&mut self, r: Ubahan) {
        self.kirim_ubah(if r.masuk { "tambahbanyak" } else { "cabut" }, r.u.clone(), r.l.join(","), String::new(), move |a, e| {
            a.lkp.ubah.remove(&r.u);
            if let Some(i) = a.lkp.tunggu.iter().position(|x| x.u == r.u) {
                let b = a.lkp.tunggu.remove(i);
                a.lkp.ubah.insert(b.u.clone());
                a.kirim_isi(b)
            }
            if let Some(e) = e {
                let l: Vec<Isi> = r.beda.into_iter().map(|u| Rc::new(Item { u, ..Default::default() })).collect();
                a.catat_isi(&r.u, &l, !r.masuk);
                return a.kabari(e);
            }
            let (n, b) = (&r.n, if r.l.len() > 1 { format!("{} songs ", r.l.len()) } else { String::new() });
            a.kabari(match (r.masuk, r.l.len()) {
                (true, 1) => format!("Added to {n}"),
                (false, 1) => format!("Removed from {n}"),
                (true, _) => format!("{b}added to {n}"),
                _ => format!("{b}removed from {n}"),
            });
            a.sesudah_ubah(&r.u)
        })
    }
    fn sesudah_ubah(&mut self, u: &str) {
        if self.h().x.u == u {
            self.segarkan()
        } else {
            self.tunda(1500, |a| a.muat_pustaka()) // playlist tanpa gambar sendiri memakai cover lagu di dalamnya
        }
        self.tunda(1200, |a| a.muat_isi_pl(true))
    }
    /// Seperti `atur`, tapi kegagalannya juga dikabarkan ke pemanggil.
    fn kirim_ubah(&mut self, a: &'static str, u: String, l: String, n: String, lalu: impl FnOnce(&mut App, Option<String>) + Send + 'static) {
        #[cfg(feature = "uji")]
        if !crate::fitur::boleh_uji(&u) {
            println!("ubah {a} {u} {l} {n}");
            return self.tunda(150, move |a| lalu(a, None));
        }
        self.tanya(move || cari::atur(a, &u, &l, &n, 0), move |a, v| lalu(a, salah(&v)))
    }
    pub fn suka_banyak(&mut self, l: Vec<Isi>, y: bool) {
        if let [x] = &l[..] {
            if self.disukai.contains(&x.u) != y {
                self.sukai(&x.u.clone());
                self.segarkan_ceklis()
            }
            return;
        }
        let pasang = |a: &mut App, u: &[String], y: bool| {
            for u in u {
                if y {
                    a.disukai.insert(u.clone());
                } else {
                    a.disukai.remove(u);
                }
            }
            a.hati = a.disukai.contains(&a.uri);
            a.segarkan_ceklis()
        };
        // Yang sudah benar tidak ikut dikirim, jadi tidak ikut berubah juga kalau ternyata gagal.
        let mut u: Vec<String> = vec![];
        for x in l.iter().filter(|x| x.lagu() && self.disukai.contains(&x.u) != y) {
            if !u.contains(&x.u) {
                u.push(x.u.clone())
            }
        }
        if u.is_empty() {
            return self.kabari(if y { "Already in Liked Songs" } else { "Not in Liked Songs" });
        }
        self.suka_versi += 1;
        pasang(self, &u, y);
        self.kirim_ubah("sukabanyak", String::new(), u.join(","), if y { "1" } else { "0" }.into(), move |a, e| {
            a.suka_versi += 1;
            if let Some(e) = e {
                pasang(a, &u, !y);
                return a.kabari(e);
            }
            a.kabari(format!("{} {} Liked Songs", banyak(u.len(), "song"), if y { "added to" } else { "removed from" }));
            a.muat_pustaka();
            if a.h().suka {
                a.segarkan()
            }
        })
    }

    // ---------- artis, album, dan radio ----------
    /// Nama artis di bawah judul diklik: pilih mau ke artisnya atau ke albumnya.
    pub fn menu_asal(&mut self, x: &Isi, q: Kotak, pemilik: u64) {
        if x.u.is_empty() {
            return;
        }
        self.buka_opsi(q, false, pemilik, vec![judul("Loading...")]);
        let Some(o) = &mut self.opsi else { return };
        o.untuk = x.u.clone();
        let (u, u2, g) = (x.u.clone(), x.u.clone(), x.g.clone());
        self.tanya(move || cari::info(&u), move |a, v| {
            if a.opsi.as_ref().is_none_or(|o| o.untuk != u2) {
                return;
            }
            let artis = butir(&v["a"]);
            let g = if g.is_empty() { teks(&v, "g") } else { g };
            let al = v["al"].is_object().then(|| Rc::new(Item { g, ..(*Item::dari(&v["al"])).clone() }));
            let mut l = vec![];
            let ke = |x: &Isi| {
                let y = x.clone();
                let mut p = pilihan(x.n.clone(), move |a| a.buka(&y));
                p.x = Some(x.clone());
                p
            };
            if !artis.is_empty() {
                l.push(judul(if artis.len() > 1 { "Artists" } else { "Artist" }));
                l.extend(artis.iter().map(ke))
            }
            if let Some(x) = &al {
                l.push(judul(if x.j() == "show" { "Podcast" } else { "Album" }));
                l.push(ke(x))
            }
            match (&artis[..], &al) {
                ([], None) => {
                    a.opsi = None;
                    a.kabari(salah(&v).unwrap_or("Couldn't find the artist".into()))
                }
                ([x], None) | ([], Some(x)) => a.buka(&x.clone()),
                _ => a.isi_opsi(l),
            }
        })
    }
    /// Langsung ke albumnya (atau podcastnya).
    pub fn ke_album(&mut self, x: &Isi) {
        let (u, g) = (x.u.clone(), x.g.clone());
        self.tanya(move || cari::info(&u), move |a, v| {
            let y = Item { g, ..(*Item::dari(&v["al"])).clone() };
            if y.u.is_empty() { a.kabari("Couldn't find the album") } else { a.buka(&Rc::new(y)) }
        })
    }
    pub fn lagu_kini(&self) -> Isi {
        Rc::new(Item { u: self.uri.clone(), n: self.d.title.clone(), a: self.d.artist.clone(), ..Default::default() })
    }
    pub fn ke_radio(&mut self, x: &Isi) {
        self.kabari("Finding the radio...");
        let (u, n) = (x.u.clone(), x.n.clone());
        self.tanya(move || cari::radio(&u, &n), |a, v| {
            if let Some(e) = salah(&v) {
                return a.kabari(e);
            }
            a.kabar = None;
            let lagu = v["artis"] != true;
            let x = Item::dari(&v["x"]);
            if !lagu {
                a.kabari(format!("Opening {}", x.n))
            }
            a.buka(&x)
        })
    }
    /// Playlist, album, atau mix yang sedang diputar.
    pub fn asal(&self) -> Option<Isi> {
        if self.dari.is_empty() {
            return None;
        }
        let b = self.data.as_ref();
        let cocok = |x: &&Isi| x.n == self.dari && !x.lagu() && !x.folder();
        self.pustaka.iter().chain(b.into_iter().flat_map(|b| b.untuk.iter().chain(&b.mix).chain(&b.radio).chain(&b.artis))).find(cocok).cloned().or_else(|| self.hal.iter().filter(|h| h.k == K::Isi && h.judul == self.dari).map(|h| h.x.clone()).next()).or_else(|| self.riwayat().iter().find(cocok).cloned())
    }
    /// 0 = berurutan, 1 = acak, 2 = acak ditambah lagu yang disarankan.
    pub fn mode_acak(&self) -> usize {
        if !self.lkp.ingin_acak.unwrap_or(self.d.acak) { 0 } else if self.ya("pintar") { 2 } else { 1 }
    }
    /// Cuma memilih mode; lagu yang sedang jalan tidak diganti dan tidak ada yang mulai diputar.
    pub fn atur_acak(&mut self, m: usize) {
        self.setelan["pintar"] = (m == 2).into();
        self.simpan_setelan();
        if !self.ada_lagu() {
            // Belum ada lagu: diingat dulu, dan dipasang begitu ada yang diputar.
            self.lkp.ingin_acak = Some(m > 0)
        } else if self.d.acak != (m > 0) {
            self.d.acak = m > 0;
            self.suruh(if m > 0 { "acak 1" } else { "acak 0" })
        }
        self.lkp.pintar_ke = 0;
        if m == 2 {
            self.selipkan()
        }
        self.kabari(["Shuffle off", "Shuffle on", "Smart Shuffle on, with recommendations mixed in"][m.min(2)])
    }
    /// Tombol acak, dengan warna dan keterangan sesuai modenya.
    pub fn tombol_acak(&mut self, x: f32, y: f32, r: f32, u: f32, nama: [&'static str; 3]) {
        let m = self.mode_acak();
        let c = if m > 0 { hijau() } else { putih(0.88) };
        self.tombol_ikon(ikon::ACAK, x, y, r, u, c, nama[m], |a| a.atur_acak((a.mode_acak() + 1) % 3));
        if m == 2 {
            self.k.ikon(ikon::KILAU, x + u * 0.52, y - u * 0.5, u * 0.62, hijau())
        }
    }
    /// Lagu berganti saat smart shuffle nyala: tiap tiga lagu diselipkan satu saran.
    pub fn langkah_pintar(&mut self) {
        if let Some(y) = self.lkp.ingin_acak.take().filter(|y| *y != self.d.acak) {
            self.d.acak = y;
            self.suruh(if y { "acak 1" } else { "acak 0" })
        }
        if self.mode_acak() != 2 || self.d.iklan > 0 || !self.uri.contains(":track:") {
            return;
        }
        if self.lkp.saranku.contains(&self.uri) {
            self.lkp.terselip = false;
            return;
        }
        self.lkp.pintar_ke += 1;
        if self.lkp.pintar_ke >= 3 {
            (self.lkp.pintar_ke, self.lkp.terselip) = (0, false);
            self.selipkan()
        }
    }
    fn selipkan(&mut self) {
        // Tombolnya diklik bolak-balik: sarannya tetap satu, tidak menumpuk.
        if self.lkp.memintar || self.lkp.terselip || !self.ada_lagu() || !self.uri.contains(":track:") {
            return;
        }
        self.lkp.memintar = true;
        let (u, asal) = (self.uri.clone(), self.asal().map_or(String::new(), |x| x.u.clone()));
        let artis: Vec<String> = self.d.artist.split(", ").take(2).map(String::from).collect();
        let mut sudah: Vec<String> = self.lkp.saranku.iter().cloned().collect();
        sudah.push(u);
        sudah.extend(self.antrean.iter().map(|x| x.u.clone()));
        sudah.extend(self.riwayat().iter().filter(|x| x.lagu()).map(|x| x.u.clone()));
        self.tanya(move || cari::sisipan(&asal, artis, sudah), |a, v| {
            a.lkp.memintar = false;
            if let Some(e) = salah(&v) {
                return catat(format!("smart shuffle: {e}"));
            }
            if a.mode_acak() != 2 {
                return;
            }
            let u = teks(&v, "u");
            if a.lkp.saranku.len() > 300 {
                a.lkp.saranku.clear()
            }
            a.lkp.saranku.insert(u.clone());
            a.lkp.terselip = true;
            a.atur("antre", "", &u, "", 0, |a, _| a.muat_antre())
        })
    }

    // ---------- memilih beberapa lagu ----------
    /// Lagu yang tampil di halaman ini, menurut urutan yang terlihat.
    pub fn daftar_kini(&mut self) -> Rc<Vec<Isi>> {
        let h = std::mem::take(self.h());
        let l = if ["playlist", "album"].contains(&h.x.j()) { self.tampak(&h) } else { Rc::new(h.lagu.clone()) };
        *self.h() = h;
        l
    }
    pub fn terpilih(&self, x: &Item) -> bool {
        self.lkp.pilih.iter().any(|y| y.u == x.u && y.p == x.p)
    }
    pub fn lepas_pilihan(&mut self) -> bool {
        self.lkp.jangkar = None;
        !std::mem::take(&mut self.lkp.pilih).is_empty()
    }
    /// Klik di baris nomor `no` (mulai dari 1). Benar kalau kliknya dipakai untuk memilih.
    pub fn klik_pilih(&mut self, x: &Isi, no: usize) -> bool {
        if !(self.lkp.ctrl || self.lkp.shift || !self.lkp.pilih.is_empty()) {
            return false;
        }
        if let (true, Some(j)) = (self.lkp.shift, self.lkp.jangkar) {
            let l = self.daftar_kini();
            let (a, b) = (j.min(no), j.max(no).min(l.len()));
            for y in &l[a.saturating_sub(1)..b] {
                if !self.terpilih(y) {
                    self.lkp.pilih.push(y.clone())
                }
            }
            return true;
        }
        self.lkp.jangkar = Some(no);
        if self.terpilih(x) {
            self.lkp.pilih.retain(|y| y.u != x.u || y.p != x.p)
        } else {
            self.lkp.pilih.push(x.clone())
        }
        true
    }
    pub fn pilih_semua(&mut self) {
        if self.h().k == K::Isi && self.h().x.j() != "artist" {
            self.lkp.pilih = self.daftar_kini().to_vec();
            if self.h().sudah < self.h().jumlah {
                self.kabari(format!("Selected the {} songs loaded so far", self.lkp.pilih.len()))
            }
        }
    }
    /// Yang dipilih, menurut urutan di halamannya.
    pub fn pilihan_urut(&mut self) -> Vec<Isi> {
        let l = self.daftar_kini();
        l.iter().filter(|x| self.terpilih(x)).cloned().collect()
    }
    pub fn antre_banyak(&mut self, l: &[Isi]) {
        let n = l.len().min(100);
        self.kabari("Adding to queue...");
        self.kirim_ubah("antrebanyak", String::new(), gabung(l), String::new(), move |a, e| {
            a.kabari(e.unwrap_or(format!("{} added to queue", banyak(n, "song"))));
            a.muat_antre()
        });
        self.lepas_pilihan();
    }
    pub fn berikut_banyak(&mut self, l: &[Isi]) {
        let n = l.len().min(50);
        self.kabari("Adding to queue...");
        self.kirim_ubah("berikutbanyak", String::new(), gabung(l), String::new(), move |a, e| {
            a.kabari(e.unwrap_or(if n == 1 { "Playing next".into() } else { format!("{} will play next", banyak(n, "song")) }));
            a.muat_antre()
        });
        self.lepas_pilihan();
    }
    pub fn buang_banyak(&mut self) {
        let l: Vec<Isi> = self.pilihan_urut().into_iter().filter(|x| x.p.is_some()).collect();
        if l.is_empty() || !self.h().punya {
            return;
        }
        let (pl, n) = (self.h().x.clone(), self.h().judul.clone());
        self.buka_dialog(&format!("Remove {}?", banyak(l.len(), "song")), "", Bentuk::Tanya(format!("{} will be removed from {n} in your Spotify account too.", if l.len() == 1 { "It" } else { "They" }), "Remove"), move |a, _| {
            let p = l.iter().filter_map(|x| x.p).map(|p| p.to_string()).collect::<Vec<_>>().join(",");
            let (u, n, b) = (pl.u.clone(), n.clone(), l.len());
            a.lepas_pilihan();
            a.kirim_ubah("buangbanyak", pl.u.clone(), gabung(&l), p, move |a, e| {
                a.kabari(e.unwrap_or(format!("{} removed from {n}", banyak(b, "song"))));
                a.sesudah_ubah(&u)
            })
        })
    }
    pub fn menu_banyak(&mut self, q: Kotak) {
        let l = self.pilihan_urut();
        let (a1, a2, a3) = (l.clone(), l.clone(), l.clone());
        let suka = l.iter().all(|x| self.disukai.contains(&x.u));
        let mut m = vec![judul(format!("{} selected", banyak(l.len(), "song")))];
        let mut p = pilihan("Add to playlist", move |a| a.isi_ceklis(a1.clone()));
        p.tetap = true;
        m.push(p);
        if !soloist::nyala() {
            let l = l.clone();
            m.push(pilihan("Play next", move |a| a.berikut_banyak(&l)))
        }
        m.push(pilihan("Add to queue", move |a| a.antre_banyak(&a2)));
        m.push(pilihan("Copy links", |a| a.salin_banyak(false)));
        m.push(pilihan(if suka { "Remove from Liked Songs" } else { "Save to Liked Songs" }, move |a| a.suka_banyak(a3.clone(), !suka)));
        if self.h().punya {
            m.push(pilihan("Remove from this playlist", |a| a.buang_banyak()))
        }
        m.push(pilihan("Clear selection", |a| {
            a.lepas_pilihan();
        }));
        self.buka_opsi(q, false, 0, m)
    }

    // ---------- saran untuk playlist sendiri ----------
    pub fn muat_saran(&mut self, id: u64) {
        let Some(h) = self.hal.iter_mut().find(|h| h.id == id) else { return };
        if h.saran_sibuk || h.lagu.is_empty() {
            return;
        }
        h.saran_sibuk = true;
        let mut n: HashMap<&str, usize> = HashMap::new();
        for x in &h.lagu {
            *n.entry(x.a.split(", ").next().unwrap_or("")).or_default() += 1
        }
        let mut n: Vec<_> = n.into_iter().filter(|x| !x.0.is_empty()).collect();
        n.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let artis: Vec<String> = n.into_iter().take(8).map(|x| x.0.to_string()).collect();
        let sudah: Vec<String> = h.lagu.iter().map(|x| x.u.clone()).collect();
        let ke = h.saran_ke;
        self.tanya(move || cari::saran(artis, sudah, ke), move |a, v| {
            let Some(h) = a.hal.iter_mut().find(|h| h.id == id) else { return };
            h.saran_sibuk = false;
            h.saran = Some(butir(&v["lagu"]))
        })
    }
    /// Tombol Add di lagu yang disarankan: masuk ke playlist yang sedang dibuka.
    pub fn terima_saran(&mut self, x: &Isi) {
        let h = self.h();
        if let Some(l) = &mut h.saran {
            l.retain(|y| y.u != x.u)
        }
        let pl = Rc::new(Item { n: h.judul.clone(), ..(*h.x).clone() });
        self.ubah_isi(vec![x.clone()], &pl, true)
    }

    // ---------- yang baru dicari ----------
    pub fn catat_cari(&mut self, x: &Item) {
        if x.u.is_empty() || x.folder() {
            return;
        }
        let mut l = self.baru_dicari();
        l.retain(|y| y.u != x.u);
        l.insert(0, Rc::new(x.clone()));
        l.truncate(8);
        self.setelan["dicari"] = l.iter().map(|x| json!({"u": x.u, "n": x.n, "a": x.a, "g": x.g})).collect::<Vec<_>>().into();
        self.simpan_setelan()
    }
    pub fn baru_dicari(&self) -> Vec<Isi> {
        butir(&self.setelan["dicari"])
    }

    // ---------- susunan koleksi ----------
    pub fn susunan(&self) -> usize {
        (self.setelan["susun"].as_u64().unwrap_or(0) as usize).min(SUSUNAN.len() - 1)
    }
    pub fn rupa_sisi(&self) -> usize {
        (self.setelan["rupa_sisi"].as_u64().unwrap_or(1) as usize).min(RUPA_SISI.len() - 1)
    }
    pub fn menu_susun(&mut self, q: Kotak, id: u64) {
        let (s, r) = (self.susunan(), self.rupa_sisi());
        let satu = |i: usize, n: &str, kini: usize, k: &'static str| {
            let mut p = pilihan(n, move |a| {
                a.setelan[k] = i.into();
                a.sisi = Gulir::default();
                a.simpan_setelan()
            });
            p.nyala = i == kini;
            p
        };
        let mut l = vec![judul("Sort by")];
        let bertanggal = self.pustaka.iter().any(|x| !x.t.is_empty());
        l.extend(SUSUNAN.iter().enumerate().filter(|x| x.0 < 4 || bertanggal).map(|(i, n)| satu(i, n, s, "susun")));
        l.push(judul("View as"));
        l.extend(RUPA_SISI.iter().enumerate().map(|(i, n)| satu(i, n, r, "rupa_sisi")));
        self.buka_opsi(q, true, id, l)
    }
    pub fn disematkan(&self, u: &str) -> bool {
        self.setelan["pin"].as_array().into_iter().flatten().any(|x| x == u)
    }
    pub fn sematkan(&mut self, x: &Isi) {
        let mut l: Vec<Value> = self.setelan["pin"].as_array().cloned().unwrap_or_default();
        let ada = self.disematkan(&x.u);
        l.retain(|y| *y != json!(x.u));
        if !ada {
            l.push(json!(x.u))
        }
        self.setelan["pin"] = l.into();
        self.simpan_setelan();
        self.kabari(if ada { format!("{} unpinned", x.n) } else { format!("{} pinned to the top", x.n) })
    }
    /// Isi kolom kiri sesudah dicari, diurutkan, dan disematkan.
    pub fn koleksi(&self, jenis: &str) -> Vec<Isi> {
        let q = if self.lkp.cari_sisi { self.lkp.saring_sisi.teks().trim().to_lowercase() } else { String::new() };
        if !q.is_empty() {
            // Hasil cari ditampilkan rata, tanpa folder.
            let cocok = |p: &&Isi| !p.folder() && (jenis.is_empty() || p.j() == jenis) && (p.n.to_lowercase().contains(&q) || p.a.to_lowercase().contains(&q));
            return self.pustaka.iter().filter(cocok).map(|p| Rc::new(Item { lap: 0, ..(**p).clone() })).collect();
        }
        if jenis == "playlist" && self.lkp.sendiri {
            return self.playlist_sendiri().iter().map(|p| Rc::new(Item { lap: 0, ..(**p).clone() })).collect();
        }
        let l: Vec<Isi> = self.pustaka.iter().filter(|p| (jenis.is_empty() || p.j() == jenis || p.folder() && jenis == "playlist") && self.terlihat(p)).cloned().collect();
        let s = self.susunan();
        let pin = self.setelan["pin"].as_array().is_some_and(|l| !l.is_empty());
        if s == 0 && !pin {
            return l;
        }
        let baru: Vec<String> = if s == 1 { self.riwayat().iter().map(|x| x.u.clone()).collect() } else { vec![] };
        // Isi folder tetap menempel di bawah foldernya, jadi yang diurutkan tiap kelompoknya.
        let mut o = vec![];
        self.kelompok(&l, "", s, &baru, &mut o);
        o
    }
    fn kelompok(&self, l: &[Isi], f: &str, s: usize, baru: &[String], o: &mut Vec<Isi>) {
        let mut k: Vec<&Isi> = l.iter().filter(|x| x.f == f || f.is_empty() && !l.iter().any(|y| y.u == x.f)).collect();
        k.sort_by_cached_key(|x| {
            let atas = if x.suka { 0 } else if self.disematkan(&x.u) { 1 } else { 2 };
            let (n, t) = match s {
                1 => (baru.iter().position(|u| *u == x.u).unwrap_or(usize::MAX), String::new()),
                2 => (0, x.n.to_lowercase()),
                3 => (0, format!("{} {}", x.a.to_lowercase(), x.n.to_lowercase())),
                4 => (usize::MAX - crate::data::hari(&x.t).unwrap_or(0).max(0) as usize, String::new()),
                _ => (0, String::new()),
            };
            (atas, n, t)
        });
        for x in k {
            o.push(x.clone());
            if x.folder() && x.u != f {
                self.kelompok(l, &x.u, s, baru, o)
            }
        }
    }

    // ---------- tombol keyboard ----------
    pub fn bantuan(&mut self) {
        self.buka_dialog("Keyboard shortcuts", "", Bentuk::Tombol, |_, _| {});
        self.fokus = Fokus::Tidak
    }
    pub fn bisukan(&mut self) {
        let v = self.volume;
        if v > 0.005 {
            self.setelan["suara"] = v.into();
            self.atur_volume(0.0)
        } else {
            let v = self.setelan["suara"].as_f64().unwrap_or(0.6) as f32;
            self.atur_volume(v)
        }
    }
    pub fn acak_kini(&mut self) {
        if !self.ada_lagu() || self.d.iklan > 0 {
            return;
        }
        self.atur_acak((self.mode_acak() + 1) % 3)
    }
    pub fn ulang_kini(&mut self) {
        if !self.ada_lagu() || self.d.iklan > 0 {
            return;
        }
        let i = self.d.ulang.min(2) as usize;
        self.suruh(["ulang 1", "ulang 2", "ulang 0"][i]);
        self.kabari(["Repeat on", "Repeat one on", "Repeat off"][i])
    }
    /// Tombol centang untuk lagu yang sedang jalan.
    pub fn ceklis_kini(&mut self, q: Kotak, id: u64) {
        if self.uri.contains(":track:") {
            let x = self.lagu_kini();
            self.menu_ceklis(vec![x], q, false, id)
        }
    }
    pub fn bersihkan_antre(&mut self) {
        self.kirim_ubah("antrebersih", String::new(), String::new(), String::new(), |a, e| {
            a.kabari(e.unwrap_or("Queue cleared".into()));
            a.muat_antre()
        })
    }
    pub fn boleh_radio(&self) -> bool {
        !soloist::nyala()
    }
}
