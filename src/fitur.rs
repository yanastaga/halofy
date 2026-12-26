// Fitur pengaturan: ubah playlist, urutan lagu, folder, Jam, timer tidur, dan kecepatan podcast.
use crate::app::*;
use crate::gambar;
use crate::kanvas::{Kotak, Mentah};
use crate::{cari, hemat, jendela, soloist};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;

/// Isian dialog "Edit details". u kosong berarti playlist baru.
pub struct Rincian {
    pub u: String,
    pub ket: Isian,
    pub publik: bool,
    pub g: String,
    pub berkas: Option<PathBuf>,
    pub foto: Option<(ID2D1Bitmap, Mentah)>,
    /// Lagu yang langsung dimasukkan ke playlist baru.
    pub lagu: Vec<Isi>,
}
pub enum Bentuk {
    /// Satu kotak isian, dengan tulisan samarnya.
    Nama(&'static str),
    /// Pertanyaan sebelum menghapus, dengan nama tombolnya.
    Tanya(String, &'static str),
    /// Sebagian sudah ada di playlist: penjelasannya, tombol utama, dan tombol keduanya.
    Ada(String, &'static str, Option<(&'static str, Aksi)>),
    Rincian(Box<Rincian>),
    /// Langkah-langkah menyiapkan Halochord tanpa aplikasi Spotify.
    Siap(crate::siap::Siap),
    /// Daftar tombol keyboard.
    Tombol,
    /// Lompat ke halaman atau playlist.
    Lompat,
}
/// Daftar yang urutannya bisa diubah dengan diseret.
#[derive(Clone)]
pub struct Sela {
    pub q: Kotak,
    /// Letak baris pertama dan tinggi tiap baris.
    pub y0: f32,
    pub tb: f32,
    pub l: Rc<Vec<Isi>>,
    pub antre: bool,
}
impl Sela {
    /// Disisipkan sebelum baris ke berapa.
    pub fn di(&self, y: f32) -> usize {
        ((y - self.y0) / self.tb).round().clamp(0.0, self.l.len() as f32) as usize
    }
}
pub const URUTAN: [&str; 7] = ["Custom order", "Title", "Artist", "Album", "Duration", "Date added", "Plays"];

impl App {
    // ---------- mengubah playlist ----------
    pub fn punya(&self, u: &str) -> Option<bool> {
        self.milik.get(u).copied()
    }
    /// Pastikan dulu playlist itu milik sendiri, lalu lanjutkan.
    fn tanya_tentang(&mut self, x: &Isi, f: impl FnOnce(&mut App, Isi, Value) + 'static) {
        let u = x.u.clone();
        // Rc tidak boleh pindah utas, jadi kelanjutannya dititipkan di sini dulu.
        self.titipan += 1;
        let no = self.titipan;
        self.lanjutan.push((no, Box::new({
            let x = x.clone();
            move |a: &mut App, v: Value| f(a, x, v)
        })));
        self.tanya(move || cari::tentang(&u), move |a, v| {
            let Some(i) = a.lanjutan.iter().position(|l| l.0 == no) else { return };
            let f = a.lanjutan.swap_remove(i).1;
            f(a, v)
        })
    }
    pub fn edit_playlist(&mut self, x: &Isi) {
        // Halamannya sedang terbuka: isinya sudah ada, jadi langsung tampil.
        let g = self.rinci(x).g;
        let h = self.h();
        if h.x.u == x.u && h.punya && h.sudah > 0 {
            let (n, r) = (h.judul.clone(), Rincian { u: x.u.clone(), ket: Isian::baru(&h.ket).panjang(), publik: h.publik, g, berkas: None, foto: None, lagu: vec![] });
            return self.buka_dialog("Edit details", &n, Bentuk::Rincian(Box::new(r)), |_, _| {});
        }
        self.tanya_tentang(x, |a, x, v| {
            if let Some(e) = salah(&v) {
                return a.kabari(e);
            }
            a.milik.insert(x.u.clone(), v["punya"] == true);
            if v["punya"] != true {
                return a.kabari("Only the owner can edit this playlist");
            }
            let g = a.rinci(&x).g;
            let r = Rincian { u: x.u.clone(), ket: Isian::baru(&polos(&teks(&v, "ket"))).panjang(), publik: v["publik"] == true, g, berkas: None, foto: None, lagu: vec![] };
            a.buka_dialog("Edit details", &teks(&v, "n"), Bentuk::Rincian(Box::new(r)), |_, _| {})
        })
    }
    /// `lagu`: yang langsung dimasukkan. Boleh juga satu playlist atau album, disalin semua isinya.
    pub fn buat_baru(&mut self, lagu: Vec<Isi>) {
        let r = Rincian { u: String::new(), ket: Isian::baru("").panjang(), publik: false, g: lagu.first().map_or(String::new(), |x| x.g.clone()), berkas: None, foto: None, lagu };
        self.buka_dialog("New playlist", "", Bentuk::Rincian(Box::new(r)), |_, _| {})
    }
    /// Pilih foto dari laptop untuk sampul.
    pub fn pilih_sampul(&mut self) {
        if std::mem::replace(&mut self.memilih, true) {
            return;
        }
        self.kerja(|| jendela::pilih_gambar().map(|f| gambar::sampul(&f)), |a, r| {
            a.memilih = false;
            let Some(r) = r else { return };
            let Some(Dialog { bentuk: Bentuk::Rincian(d), .. }) = &mut a.dialog else { return };
            match r {
                Ok((f, m)) => {
                    d.foto = a.k.jadikan(&m).map(|b| (b, m));
                    d.berkas = Some(f)
                }
                Err(e) => {
                    crate::data::catat(format!("sampul: {e}"));
                    a.kabari("Couldn't open that image. Try a JPG or PNG.")
                }
            }
        })
    }
    pub fn simpan_rincian(&mut self, n: String, r: Rincian) {
        let Rincian { u, ket, publik, berkas, foto, lagu, .. } = r;
        let ket = ket.teks().trim().to_string();
        #[cfg(feature = "uji")]
        if !boleh_uji(&u) {
            return println!("simpan_playlist {u} {n} {ket} {publik} {berkas:?}");
        }
        // Playlist yang sudah ada langsung tampil berubah; kalau Spotify menolak, dikembalikan.
        let lama = (!u.is_empty()).then(|| {
            let h = self.hal.iter().find(|h| h.x.u == u);
            let k = h.map_or((String::new(), false), |h| (h.ket.clone(), h.publik));
            let nama = self.pustaka.iter().find(|x| x.u == u).map(|x| x.n.clone()).or_else(|| h.map(|h| h.judul.clone())).unwrap_or_else(|| n.clone());
            let g = self.rinci.get(&u).map_or(String::new(), |r| r.g.clone());
            self.isi_baru(&u, &n, &ket, publik);
            if let Some((_, m)) = &foto {
                self.sampul_baru(&u, m)
            }
            (nama, k, g)
        });
        self.kabari(if berkas.is_some() { "Uploading cover..." } else { "Saving..." });
        if let Some(k) = &mut self.kabar {
            k.2 += Duration::from_secs(40)
        }
        let ada_foto = berkas.is_some();
        let (u2, n2, k2) = (u.clone(), n.clone(), ket.clone());
        let lagu: Vec<Item> = lagu.iter().map(|x| (**x).clone()).collect();
        self.tanya(move || cari::simpan_playlist(&u2, &n2, &k2, publik, berkas.as_deref()), move |a, v| {
            if let Some(e) = salah(&v) {
                if let Some((n, (k, p), g)) = lama {
                    a.isi_baru(&u, &n, &k, p);
                    if ada_foto {
                        a.pasang_sampul(&u, &g)
                    }
                }
                return a.kabari(e);
            }
            let baru = u.is_empty();
            let u = if baru { teks(&v, "u") } else { u };
            a.milik.insert(u.clone(), true);
            if baru {
                let pl = Rc::new(Item { u: u.clone(), n: n.clone(), ..Default::default() });
                a.pustaka.insert(a.pustaka.iter().take_while(|p| p.suka).count(), pl.clone());
                a.lkp.isi.insert(u.clone(), Default::default());
                match &lagu[..] {
                    [] => {
                        a.kabari(format!("{n} created"));
                        a.buka(&pl)
                    }
                    [x] if !x.putaran() => a.semua_ke(&Rc::new(x.clone()), &pl),
                    l => a.masukkan(l.iter().cloned().map(Rc::new).collect(), &pl),
                }
            } else {
                a.kabari("Playlist saved")
            }
            if let Some((_, m)) = foto {
                if baru {
                    a.sampul_baru(&u, &m)
                }
                let g = lama.map_or(String::new(), |l| l.2);
                a.sampul_asli(u.clone(), g, 0)
            }
            a.tunda(900, |a| a.muat_pustaka())
        })
    }
    fn isi_baru(&mut self, u: &str, n: &str, ket: &str, publik: bool) {
        for h in self.hal.iter_mut().filter(|h| h.x.u == u) {
            (h.ket, h.publik) = (ket.into(), publik)
        }
        self.nama_baru(u, n)
    }
    fn nama_baru(&mut self, u: &str, n: &str) {
        for h in self.hal.iter_mut().filter(|h| h.x.u == u) {
            if self.dari == h.judul {
                self.dari = n.into()
            }
            h.judul = n.into();
            h.x = Rc::new(Item { n: n.into(), ..(*h.x).clone() })
        }
        for x in self.pustaka.iter_mut().filter(|x| x.u == u) {
            *x = Rc::new(Item { n: n.into(), ..(**x).clone() })
        }
        for y in self.setelan["riwayat"].as_array_mut().into_iter().flatten().filter(|y| y["u"] == json!(u)) {
            y["n"] = json!(n)
        }
        self.simpan_setelan()
    }
    /// Sampul baru langsung tampil dari laptop, lalu diganti alamat aslinya begitu Spotify selesai mengolahnya.
    fn sampul_baru(&mut self, u: &str, m: &Mentah) {
        let g = format!("lokal:{u}:{}", crate::data::kini());
        self.g.titip(&g, &self.k, m);
        cari::lupa();
        self.pasang_sampul(u, &g)
    }
    fn pasang_sampul(&mut self, u: &str, g: &str) {
        self.rinci.insert(u.into(), Rinci { g: g.into(), ..Default::default() });
        let ids: Vec<u64> = self.hal.iter_mut().filter(|h| h.x.u == u).map(|h| {
            h.x = Rc::new(Item { g: g.into(), ..(*h.x).clone() });
            h.id
        }).collect();
        for x in self.pustaka.iter_mut().filter(|x| x.u == u && !x.g.is_empty()) {
            *x = Rc::new(Item { g: g.into(), ..(**x).clone() })
        }
        if g.starts_with("https:") {
            for y in self.setelan["riwayat"].as_array_mut().into_iter().flatten().filter(|y| y["u"] == json!(u)) {
                y["g"] = json!(g)
            }
            self.simpan_setelan();
            for id in ids {
                if let Some(h) = self.hal.iter_mut().find(|h| h.id == id) {
                    h.warna = None
                }
                self.warnai(id, g.into())
            }
        }
    }
    fn sampul_asli(&mut self, u: String, lama: String, n: u32) {
        self.tunda(4000, move |a| {
            let u2 = u.clone();
            a.tanya(move || cari::gambar_baru(&u2), move |a, v| {
                let g = teks(&v, "g");
                let ujung = |s: &str| s.rsplit('/').next().unwrap_or("").to_string();
                if (g.is_empty() || ujung(&g) == ujung(&lama)) && n < 5 {
                    return a.sampul_asli(u, lama, n + 1);
                }
                if !g.is_empty() {
                    a.pasang_sampul(&u, &g)
                }
            })
        })
    }
    pub fn hapus_playlist(&mut self, x: &Isi) {
        let y = x.clone();
        self.buka_dialog(&format!("Delete {}?", x.n), "", Bentuk::Tanya("This deletes the playlist from your Spotify account too.".into(), "Delete"), move |a, _| {
            let (u, n) = (y.u.clone(), y.n.clone());
            a.atur("hapuspl", &y.u, "", "", 0, move |a, _| {
                a.lupakan(&u);
                a.kabari(format!("{n} deleted"))
            })
        })
    }
    /// Buang satu isi koleksi dari semua tempat yang menampilkannya.
    fn lupakan(&mut self, u: &str) {
        self.pustaka.retain(|x| x.u != u);
        self.milik.remove(u);
        self.lkp.isi.remove(u);
        self.susun_ada();
        for k in ["riwayat", "dicari"] {
            if let Some(l) = self.setelan[k].as_array_mut() {
                l.retain(|y| y["u"] != json!(u))
            }
        }
        if let Some(l) = self.setelan["pin"].as_array_mut() {
            l.retain(|y| *y != json!(u))
        }
        self.simpan_setelan();
        // Halamannya juga dibuang dari jejak maju dan mundur, supaya tombol Back tidak membuka yang sudah dihapus.
        for i in (1..self.hal.len()).rev() {
            if self.hal[i].k == K::Isi && self.hal[i].x.u == u {
                self.hal.remove(i);
                if i <= self.di {
                    if i == self.di {
                        self.masuk = 0.0
                    }
                    self.di -= 1
                }
            }
        }
        if self.hal[0].k == K::Isi && self.hal[0].x.u == u {
            self.hal[0] = Halaman::default()
        }
        self.tunda(900, |a| a.muat_pustaka())
    }
    pub fn simpan_koleksi(&mut self, x: &Isi, y: bool) {
        let x = x.clone();
        let (u, n) = (x.u.clone(), x.n.clone());
        self.tanya(move || cari::atur("suka", "", &u, if y { "1" } else { "0" }, 0), move |a, v| {
            if let Some(e) = salah(&v) {
                return a.kabari(e);
            }
            a.kabari(if y { format!("{n} added to Your Library") } else { format!("{n} removed from Your Library") });
            a.tunda(700, |a| a.muat_pustaka())
        })
    }
    pub fn semua_ke(&mut self, x: &Isi, pl: &Isi) {
        let (u, pl) = (x.u.clone(), (**pl).clone());
        self.kabari(format!("Adding songs to {}...", pl.n));
        self.tanya(move || cari::alamat_isi(&u), move |a, v| {
            if let Some(e) = salah(&v) {
                return a.kabari(e);
            }
            let l: Vec<Isi> = v["l"].as_array().into_iter().flatten().filter_map(|u| u.as_str()).map(|u| Rc::new(Item { u: u.into(), ..Default::default() })).collect();
            if l.is_empty() { a.kabari("There are no songs to add") } else { a.masukkan(l, &Rc::new(pl)) }
        })
    }

    // ---------- urutan ----------
    /// Pindahkan lagu di playlist yang sedang dibuka: nomor `dari` ke sebelum nomor `ke`.
    pub fn urutkan(&mut self, dari: usize, ke: usize) {
        if ke == dari || ke == dari + 1 || !self.h().punya {
            return;
        }
        let h = self.h();
        let Some(i) = h.lagu.iter().position(|x| x.p == Some(dari)) else { return };
        let x = h.lagu.remove(i);
        let j = h.lagu.iter().position(|y| y.p >= Some(ke)).unwrap_or(h.lagu.len());
        h.lagu.insert(j, x.clone());
        // Nomor urut lain ikut bergeser, termasuk yang tidak ditampilkan.
        let akhir = if ke > dari { ke - 1 } else { ke };
        for y in h.lagu.iter_mut() {
            let Some(p) = y.p else { continue };
            let q = if p == dari { akhir } else if p > dari && p <= akhir { p - 1 } else if p < dari && p >= akhir { p + 1 } else { p };
            if q != p {
                *y = Rc::new(Item { p: Some(q), ..(**y).clone() })
            }
        }
        h.versi += 1;
        let (id, u) = (h.id, h.x.u.clone());
        #[cfg(feature = "uji")]
        if !boleh_uji(&u) {
            return println!("atur urutkan {u} {} {ke} {dari}", x.u);
        }
        let (l, n) = (x.u.clone(), ke.to_string());
        self.memindah += 1;
        self.tanya(move || cari::atur("urutkan", &u, &l, &n, dari), move |a, v| {
            a.memindah -= 1;
            if let Some(e) = salah(&v) {
                a.kabari(e);
                a.segarkan_hal(id)
            }
        })
    }
    /// Lagu yang diseret dilepas di atas daftar. Benar kalau dipakai.
    pub fn jatuhkan(&mut self, x: &Isi, kx: f32, ky: f32) -> bool {
        let Some(s) = self.sela.iter().find(|s| s.q.isi(kx, ky)).cloned() else { return false };
        let n = s.di(ky);
        if s.antre {
            // Cuma di dalam kelompoknya sendiri: antrean buatan sendiri, atau lanjutan playlist.
            let (Some(i), Some(a)) = (x.i, s.l.first().and_then(|y| y.i)) else { return false };
            if soloist::nyala() {
                self.kabari("The queue order can only be changed in the Spotify app")
            } else if s.l.iter().any(|y| y.i == Some(i)) {
                let ke = a + n - (a + n > i) as usize;
                if ke != i {
                    let letak = |l: &[Isi], i: Option<usize>| l.iter().position(|y| y.i == i);
                    let sebelum = s.l.get(n).map(|y| y.i);
                    if let Some(d) = letak(&self.antrean, Some(i)) {
                        let y = self.antrean.remove(d);
                        let j = match sebelum {
                            Some(b) => letak(&self.antrean, b),
                            None => letak(&self.antrean, s.l.last().and_then(|y| y.i)).map(|j| j + 1),
                        };
                        let j = j.unwrap_or(d).min(self.antrean.len());
                        self.antrean.insert(j, y)
                    }
                    self.atur("antrepindah", "", &x.u, &ke.to_string(), i, |a, _| a.muat_antre())
                }
            }
            return true;
        }
        // Nomor asli lagu yang akan ada di bawahnya.
        let ke = s.l.get(n).and_then(|y| y.p).or_else(|| s.l.last().and_then(|y| y.p).map(|p| p + 1)).unwrap_or(0);
        match x.p.filter(|p| self.h().lagu.iter().any(|y| y.p == Some(*p) && y.u == x.u)) {
            Some(p) if self.memindah == 0 => self.urutkan(p, ke),
            Some(_) => self.kabari("One moment, still moving the last song"),
            None => {
                let (pl, n, x) = (self.h().x.clone(), self.h().judul.clone(), x.clone());
                let (ada, t) = (self.di_dalam(&pl, &x), format!("{} is already in {n}.", x.n));
                let kirim = move |a: &mut App| {
                    let (u, n) = (pl.u.clone(), n.clone());
                    a.atur("tambah", &pl.u, &x.u, &ke.to_string(), 0, move |a, _| {
                        a.kabari(format!("Added to {n}"));
                        if a.h().x.u == u {
                            a.segarkan()
                        }
                    })
                };
                if ada { self.buka_dialog("Already added", "", Bentuk::Ada(t, "Add anyway", None), move |a, _| kirim(a)) } else { kirim(self) }
            }
        }
        true
    }
    /// Lagu yang ditampilkan sesudah disaring dan diurutkan. Dihitung ulang hanya kalau ada yang berubah.
    pub fn tampak(&mut self, h: &Halaman) -> Rc<Vec<Isi>> {
        let cari = if self.saring_buka { self.saring_lagu.teks().trim().to_lowercase() } else { String::new() };
        let k = format!("{} {} {} {} {} {} {cari}", h.id, h.lagu.len(), h.versi, h.urut, h.turun, if h.urut == 4 || h.urut == 6 { self.rinci.len() } else { 0 });
        if let Some((_, l)) = self.tampak.as_ref().filter(|t| t.0 == k) {
            return l.clone();
        }
        let mut l: Vec<Isi> = h.lagu.iter().filter(|x| cari.is_empty() || [&x.n, &x.a, &x.m].iter().any(|t| t.to_lowercase().contains(&cari))).cloned().collect();
        match h.urut {
            1 => l.sort_by_cached_key(|x| x.n.to_lowercase()),
            2 => l.sort_by_cached_key(|x| x.a.to_lowercase()),
            3 => l.sort_by_cached_key(|x| x.m.to_lowercase()),
            4 => l.sort_by_key(|x| self.rinci.get(&x.u).map_or(i64::MAX, |r| r.d as i64)),
            // Dua ini mulai dari yang terbaru dan yang paling sering diputar.
            5 => l.sort_by(|a, b| b.t.cmp(&a.t)),
            6 => l.sort_by_key(|x| std::cmp::Reverse(self.rinci.get(&x.u).map_or(0, |r| r.n))),
            _ => {}
        }
        if h.turun && h.urut > 0 {
            l.reverse()
        }
        let l = Rc::new(l);
        self.tampak = Some((k, l.clone()));
        l
    }
    pub fn buka_saring(&mut self, y: bool) {
        self.saring_buka = y;
        self.saring_lagu = Isian::default();
        self.fokus = if y { Fokus::Saring } else { Fokus::Tidak }
    }
    /// Kepala kolom diklik: urutkan, lalu dibalik, lalu kembali ke urutan aslinya.
    pub fn urut_kolom(&mut self, n: u8) {
        self.ganti_hal();
        let h = self.h();
        (h.urut, h.turun) = if n == 0 || h.urut == n && h.turun { (0, false) } else { (n, h.urut == n) }
    }
    pub fn menu_urut(&mut self, q: Kotak, id: u64) {
        let kini = self.h().urut;
        let bertanggal = self.h().lagu.iter().any(|x| !x.t.is_empty());
        let l = std::iter::once(judul("Sort by"))
            .chain(URUTAN.iter().enumerate().filter(|x| x.0 < 5 || x.0 == 5 && bertanggal).map(|(i, n)| {
                let mut p = pilihan(*n, move |a| {
                    a.ganti_hal();
                    a.h().urut = i as u8;
                    a.h().turun = false;
                    a.h().g.ke = 0.0
                });
                p.nyala = kini as usize == i;
                p
            }))
            .collect();
        self.buka_opsi(q, true, id, l)
    }

    // ---------- folder ----------
    /// Yang terlihat di kolom kiri: isi folder yang tertutup dilewati.
    pub fn terlihat(&self, x: &Item) -> bool {
        let mut f = x.f.clone();
        while !f.is_empty() {
            if !self.folder_buka(&f) {
                return false;
            }
            f = self.pustaka.iter().find(|y| y.u == f).map_or(String::new(), |y| y.f.clone())
        }
        true
    }
    pub fn folder_buka(&self, u: &str) -> bool {
        self.setelan["folder"].as_array().is_some_and(|l| l.iter().any(|x| x == u))
    }
    pub fn buka_tutup_folder(&mut self, u: &str) {
        let y = !self.folder_buka(u);
        if !self.setelan["folder"].is_array() {
            self.setelan["folder"] = json!([])
        }
        if let Some(l) = self.setelan["folder"].as_array_mut() {
            l.retain(|x| x != u);
            if y {
                l.push(u.into())
            }
        }
        self.simpan_setelan()
    }
    pub fn folder_baru(&mut self, x: Option<Isi>) {
        self.buka_dialog("New folder", "", Bentuk::Nama("Folder name"), move |a, n| {
            let n2 = n.clone();
            a.atur("folderbaru", "", x.as_ref().map_or("", |x| &x.u), &n, 0, move |a, v| {
                let u = teks(&v, "u");
                if !a.folder_buka(&u) {
                    a.buka_tutup_folder(&u)
                }
                a.kabari(format!("{n2} created"));
                a.muat_pustaka()
            })
        })
    }
    pub fn ke_folder(&mut self, x: &Isi, f: &str, n: &str) {
        if x.f == f || x.f.is_empty() && f == "root" {
            return;
        }
        let t = if f == "root" { format!("{} moved out of the folder", x.n) } else { format!("{} moved to {n}", x.n) };
        self.atur("folderpindah", f, &x.u, "", 0, move |a, _| {
            a.kabari(t);
            a.muat_pustaka()
        })
    }
    fn menu_folder(&mut self, x: &Isi) -> Vec<Pilih> {
        let (a, b, c) = (x.clone(), x.clone(), x.clone());
        vec![
            pilihan(if self.folder_buka(&x.u) { "Close folder" } else { "Open folder" }, move |z| z.buka_tutup_folder(&a.u)),
            pilihan("Rename", move |z| {
                let b = b.clone();
                z.buka_dialog("Rename folder", &b.n.clone(), Bentuk::Nama("Folder name"), move |z, n| z.atur("foldernama", &b.u, "", &n, 0, |z, _| z.muat_pustaka()))
            }),
            pilihan("Remove folder", move |z| {
                let c = c.clone();
                z.buka_dialog(&format!("Remove {}?", c.n), "", Bentuk::Tanya("The playlists inside stay in Your Library.".into(), "Remove"), move |z, _| z.atur("folderhapus", &c.u, "", "", 0, |z, _| z.muat_pustaka()))
            }),
        ]
    }
    /// Tombol tambah di kolom kiri.
    pub fn menu_tambah(&mut self, q: Kotak, id: u64) {
        let mut l = vec![pilihan("New playlist", |a| a.buat_baru(vec![]))];
        if !soloist::nyala() {
            l.push(pilihan("New folder", |a| a.folder_baru(None)))
        }
        self.buka_opsi(q, false, id, l)
    }

    // ---------- menu playlist, album, artis, podcast ----------
    /// Ganti isi menu yang sedang terbuka (menu bertingkat).
    pub fn isi_opsi(&mut self, l: Vec<Pilih>) {
        if let Some(o) = &mut self.opsi {
            o.isi = l;
            o.untuk.clear();
            o.ceklis.clear();
            o.cari = false;
            o.g = Gulir::default()
        }
    }
    fn bertingkat(t: &str, f: impl Fn(&mut App) -> Vec<Pilih> + 'static) -> Pilih {
        let mut p = pilihan(t, move |a| {
            let l = f(a);
            a.isi_opsi(l)
        });
        p.tetap = true;
        p
    }
    fn isi_menu(&mut self, x: &Isi) -> Vec<Pilih> {
        if x.folder() {
            return self.menu_folder(x);
        }
        let ini = self.h().k == K::Isi && self.h().x.u == x.u && self.rumah;
        let ada = self.pustaka.iter().find(|p| p.u == x.u).cloned();
        let (jenis, y) = (x.j().to_string(), x.clone());
        let buat = |t: String, f: fn(&mut App, &Isi)| {
            let y = y.clone();
            pilihan(t, move |a| f(a, &y))
        };
        let mut l = vec![];
        if !ini {
            l.push(buat("Play".into(), |a, x| a.putar(x, 0, false, None)));
            l.push(buat(format!("Go to {}", x.nama_jenis().to_lowercase()), |a, x| a.buka(x)))
        }
        let punya = self.punya(&x.u) == Some(true) && !x.suka;
        if ini && jenis != "artist" {
            l.push(buat("Refresh".into(), |a, _| {
                a.segarkan();
                a.muat_pustaka();
                a.kabari("Refreshed")
            }))
        }
        if punya {
            l.push(buat("Edit details".into(), |a, x| a.edit_playlist(x)))
        }
        if jenis == "playlist" || jenis == "album" {
            l.push(buat("Add to queue".into(), |a, x| {
                a.kabari("Adding to queue...");
                a.atur("antresemua", &x.u, "", "", 0, |a, v| {
                    a.kabari(format!("Added {} to queue", banyak(v["jumlah"].as_u64().unwrap_or(0) as usize, "song")));
                    a.muat_antre()
                })
            }));
            let y = x.clone();
            l.push(Self::bertingkat("Add to other playlist", move |a| {
                let z = y.clone();
                [judul("Add all songs to"), pilihan("+ New playlist", move |a| a.buat_baru(vec![z.clone()]))]
                    .into_iter()
                    .chain(a.playlist_sendiri().iter().filter(|p| p.u != y.u).map(|p| {
                        let (y, p) = (y.clone(), p.clone());
                        pilihan(p.n.clone(), move |a| a.semua_ke(&y, &p))
                    }))
                    .collect()
            }))
        }
        if let Some(p) = ada.filter(|p| jenis == "playlist" && !p.suka && !soloist::nyala()) {
            l.push(Self::bertingkat("Move to folder", move |a| {
                let mut l = vec![judul("Move to")];
                let y = p.clone();
                l.push(pilihan("+ New folder", move |a| a.folder_baru(Some(y.clone()))));
                if !p.f.is_empty() {
                    let y = p.clone();
                    l.push(pilihan("Out of this folder", move |a| a.ke_folder(&y, "root", "")))
                }
                for f in a.pustaka.iter().filter(|f| f.folder() && f.u != p.f) {
                    let (y, f) = (p.clone(), f.clone());
                    l.push(pilihan(f.n.clone(), move |a| a.ke_folder(&y, &f.u, &f.n)))
                }
                l
            }));
        }
        if !x.suka && !punya {
            let simpan = self.pustaka.iter().any(|p| p.u == x.u);
            let t = match (jenis.as_str(), simpan) {
                ("artist" | "show", true) => "Unfollow",
                ("artist" | "show", false) => "Follow",
                (_, true) => "Remove from Your Library",
                _ => "Add to Your Library",
            };
            l.push(buat(t.into(), if simpan { |a, x| a.simpan_koleksi(x, false) } else { |a, x| a.simpan_koleksi(x, true) }))
        }
        if jenis == "artist" && self.boleh_radio() {
            l.push(buat("Go to artist radio".into(), |a, x| a.ke_radio(x)))
        }
        if self.pustaka.iter().any(|p| p.u == x.u) && !x.suka {
            l.push(buat(if self.disematkan(&x.u) { "Unpin from Your Library" } else { "Pin to the top" }.into(), |a, x| a.sematkan(x)))
        }
        if x.u != crate::web::SUKA {
            l.push(buat("Copy link".into(), |a, x| a.salin_tautan(x)))
        }
        if punya {
            l.push(buat("Delete playlist".into(), |a, x| a.hapus_playlist(x)))
        }
        l
    }
    /// Klik kanan, atau tombol titik tiga di halamannya.
    pub fn menu_isi(&mut self, x: &Isi, q: Kotak, kanan: bool, pemilik: u64) {
        let l = self.isi_menu(x);
        self.buka_opsi(q, kanan, pemilik, l);
        // Playlist di koleksi: tanyakan dulu milik siapa, lalu pilihannya dilengkapi.
        if x.j() == "playlist" && !x.suka && self.punya(&x.u).is_none() && self.pustaka.iter().any(|p| p.u == x.u) {
            if let Some(o) = &mut self.opsi {
                o.untuk = x.u.clone()
            }
            self.tanya_tentang(x, |a, x, v| {
                if salah(&v).is_some() {
                    return;
                }
                a.milik.insert(x.u.clone(), v["punya"] == true);
                if a.opsi.as_ref().is_some_and(|o| o.untuk == x.u) {
                    let l = a.isi_menu(&x);
                    a.isi_opsi(l)
                }
            })
        }
    }

    // ---------- Jam: dengar bareng ----------
    pub fn menu_jam(&self, v: &Value) -> Vec<Pilih> {
        if !v.is_object() {
            return vec![];
        }
        let suruh = |t: &str, n: &'static str, k: &'static str| {
            pilihan(t, move |a| {
                a.atur("jam", "", "", n, 0, move |a, _| a.kabari(k))
            })
        };
        let mut l = vec![judul("Jam")];
        if v["aktif"] != true {
            l.push(pilihan("Start a Jam", |a| {
                a.atur("jam", "", "", "create", 0, |a, _| {
                    a.tanya(cari::perangkat, |a, v| {
                        let k = teks(&v["jam"], "kunci");
                        if !k.is_empty() && jendela::salin(&tautan_jam(&k)) {
                            a.kabari("Jam started. Invite link copied, send it to your friends.")
                        } else {
                            a.kabari("Jam started")
                        }
                    })
                })
            }));
            return l;
        }
        let orang: Vec<&str> = v["orang"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
        l.push(judul(orang.join(", ")));
        let k = teks(v, "kunci");
        l.push(pilihan("Copy invite link", move |a| a.kabari(if jendela::salin(&tautan_jam(&k)) { "Invite link copied" } else { "Couldn't copy the link" })));
        l.push(if v["tuan"] == true { suruh("End Jam", "end", "Jam ended") } else { suruh("Leave Jam", "leave", "You left the Jam") });
        l
    }

    // ---------- timer tidur dan kecepatan ----------
    pub fn atur_tidur(&mut self, menit: Option<u64>) {
        self.tidur_no += 1;
        let no = self.tidur_no;
        self.tidur = menit.map(|m| Instant::now() + Duration::from_secs(m * 60));
        self.tidur_akhir = false;
        match menit {
            Some(m) => {
                self.kabari(format!("Music stops in {}", banyak(m as usize, "minute")));
                self.tunda(m * 60_000, move |a| {
                    if a.tidur_no == no {
                        a.tidurkan()
                    }
                })
            }
            None => self.kabari("Sleep timer off"),
        }
    }
    fn tidurkan(&mut self) {
        self.tidur = None;
        self.tidur_akhir = false;
        self.hentikan(self.tidur_no, 0)
    }
    /// Pas di sela dua lagu Spotify sebentar tidak mengaku sedang memutar, jadi dicoba lagi beberapa detik.
    fn hentikan(&mut self, no: u32, n: u32) {
        if self.tidur_no != no {
            return;
        }
        if self.main {
            self.suruh("jeda");
            self.kabari("Sleep timer ended. Good night.")
        } else if self.ada_lagu() && n < 10 {
            self.tunda(400, move |a| a.hentikan(no, n + 1))
        }
    }
    pub fn tidur_akhir_lagu(&mut self) {
        self.tidur_no += 1;
        self.tidur = None;
        self.tidur_akhir = true;
        self.kabari("Music stops after this song");
        self.tunggu_akhir(self.tidur_no)
    }
    fn tunggu_akhir(&mut self, no: u32) {
        if self.tidur_no != no {
            return;
        }
        let sisa = self.len - self.mentah();
        if self.main && self.len > 0.0 && self.d.iklan == 0 && sisa < 420.0 {
            return self.tidurkan();
        }
        let n = if self.main && self.len > 0.0 { (sisa - 300.0).clamp(40.0, 1000.0) } else { 1000.0 };
        self.tunda(n as u64, move |a| a.tunggu_akhir(no))
    }
    fn menu_tidur(&self) -> Vec<Pilih> {
        let mut l = vec![judul("Stop music in")];
        l.extend([5u64, 10, 15, 30, 45, 60].map(|m| pilihan(if m == 60 { "1 hour".to_string() } else { format!("{m} minutes") }, move |a| a.atur_tidur(Some(m)))));
        let mut p = pilihan("End of this song", |a| a.tidur_akhir_lagu());
        p.nyala = self.tidur_akhir;
        l.push(p);
        if self.tidur.is_some() || self.tidur_akhir {
            l.push(pilihan("Turn off timer", |a| a.atur_tidur(None)))
        }
        l
    }
    /// Tambahan untuk menu titik tiga di bar bawah.
    pub fn menu_dengar(&mut self) -> Vec<Pilih> {
        let t = match self.tidur {
            Some(t) => format!("Sleep timer: {} min left", t.saturating_duration_since(Instant::now()).as_secs() / 60 + 1),
            None if self.tidur_akhir => "Sleep timer: end of song".into(),
            None => "Sleep timer".into(),
        };
        let mut l = vec![Self::bertingkat(&t, |a| a.menu_tidur())];
        if self.uri.contains(":episode:") && !soloist::nyala() {
            let kini = self.laju;
            l.push(Self::bertingkat(&format!("Playback speed: {kini}x"), move |_| {
                std::iter::once(judul("Playback speed"))
                    .chain([0.5, 0.8, 1.0, 1.2, 1.5, 1.8, 2.0].map(|v: f64| {
                        let mut p = pilihan(format!("{v}x"), move |a| {
                            a.atur("laju", "", "", &v.to_string(), 0, move |a, _| {
                                a.ganti_laju(v);
                                a.kabari(format!("Playing at {v}x"))
                            })
                        });
                        p.nyala = v == kini;
                        p
                    }))
                    .collect()
            }))
        }
        l
    }
    /// Tambahan untuk menu profil.
    pub fn menu_spotify(&self) -> Vec<Pilih> {
        let mut p = pilihan("Hide Spotify in the background", |a| {
            let y = !hemat::nyala();
            a.setelan["hemat"] = y.into();
            a.simpan_setelan();
            hemat::atur(y);
            a.kabari(if y { "Spotify hides itself when minimized" } else { "Spotify stays on the taskbar" })
        });
        p.nyala = hemat::nyala();
        vec![pilihan("Open Spotify", |_| drop(std::thread::spawn(hemat::tampilkan))), p]
    }
}
fn tautan_jam(k: &str) -> String {
    format!("https://open.spotify.com/socialsession/{k}")
}
/// Diuji dengan server Spotify tiruan di laptop ini, jadi semuanya boleh dijalankan sungguhan.
#[cfg(feature = "uji")]
pub fn tiruan() -> bool {
    soloist::nyala() && std::env::var_os("HALO_UJI_API").is_some()
}
/// Saat diuji, yang boleh benar-benar berubah cuma playlist khusus uji.
#[cfg(feature = "uji")]
pub fn boleh_uji(u: &str) -> bool {
    tiruan() || !u.is_empty() && std::env::var("HALO_UJI_PL").is_ok_and(|x| x == u)
}
