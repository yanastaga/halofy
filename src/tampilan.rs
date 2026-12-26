// Menggambar semua yang terlihat di jendela Halochord, sekaligus mencatat bagian mana yang bisa ditekan.
use crate::app::*;
use crate::fitur::Bentuk;
use crate::gambar;
use crate::ikon;
use crate::jendela;
use crate::kanvas::*;
use crate::lirikan::{landai, Letak};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::{ID2D1Bitmap, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR};

pub fn redup() -> Warna {
    putih(0.72)
}
const JARAK: f32 = 10.0;
const ATAS: f32 = 60.0;
const BAR: f32 = 84.0;
const GENRE: [&str; 24] = [
    "Pop", "Hip Hop", "R&B", "Trap Soul", "Indie", "Rock", "Lo-fi", "Jazz", "Soul", "K-Pop", "Dangdut", "Indonesian Pop", "Koplo", "Electronic", "Acoustic", "Classical", "Metal", "Reggae", "Chill", "Focus", "Workout", "Sleep", "Travel", "Sad",
];

/// Nama daerah klik tiap kotak isian.
pub fn isian_id(f: Fokus) -> u64 {
    match f {
        Fokus::Cari => id("cari"),
        _ => id(("isian", f as u8)),
    }
}
pub fn id(x: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    x.hash(&mut h);
    h.finish() | 1
}
/// "Nov 22, 2025".
fn tanggal_pendek(t: &str) -> String {
    let t = tanggal(t);
    match t.split_once(' ') {
        Some((b, s)) => format!("{} {s}", &b[..3]),
        None => t,
    }
}
/// 1 = album (termasuk kompilasi), 2 = single dan EP.
fn jenis_rilis(r: &Rinci) -> u8 {
    if r.j.eq_ignore_ascii_case("single") || r.j.eq_ignore_ascii_case("ep") { 2 } else { 1 }
}
/// Warna hati lagu yang disukai.
fn merah_muda() -> Warna {
    if terang() { warna(226, 58, 104, 1.0) } else { warna(255, 125, 155, 1.0) }
}
fn w3(k: [f32; 3], a: f32) -> Warna {
    Warna { r: k[0], g: k[1], b: k[2], a }
}
fn jam_sekarang() -> (u16, u16, u16) {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (t.wHour, t.wDay, t.wDayOfWeek)
}

impl App {
    // ---------- masukan ----------
    pub fn catat_kena(&mut self, q: Kotak, id: u64, tip: &str, aksi: Option<Aksi>) -> usize {
        self.kena.push(Kena { q: q.iris(self.batas), id, tip: tip.into(), aksi, kanan: None, seret: None, tarik: None });
        self.kena.len() - 1
    }
    /// Daerah yang bisa ditekan. Hasilnya seberapa menyala sorotannya (0..1).
    pub fn tekan(&mut self, q: Kotak, id: u64, tip: &str, f: impl Fn(&mut App) + 'static) -> f32 {
        self.catat_kena(q, id, tip, Some(Rc::new(f)));
        self.sorot(id)
    }
    fn sorot(&mut self, id: u64) -> f32 {
        let ke = if self.panas == id && self.seret.is_none() { 1.0 } else { 0.0 };
        self.gerakkan(id, ke, 16.0)
    }
    /// Nilai yang bergerak halus menuju `ke`, diingat menurut id.
    pub fn gerakkan(&mut self, id: u64, ke: f32, cepat: f32) -> f32 {
        let n = self.ke;
        let e = self.naik.entry(id).or_insert((ke, n));
        e.0 += (ke - e.0) * (1.0 - (-self.dt * cepat).exp());
        e.1 = n;
        if (e.0 - ke).abs() < 0.01 {
            e.0 = ke
        } else {
            self.gerak = true
        }
        e.0
    }
    pub fn tombol_ikon(&mut self, d: &'static str, x: f32, y: f32, r: f32, u: f32, c: Warna, nama: &'static str, f: impl Fn(&mut App) + 'static) -> f32 {
        let i = id(nama);
        let s = self.tekan(kotak(x - r, y - r, r * 2.0, r * 2.0), i, nama, f);
        self.k.bulat(kotak(x - r, y - r, r * 2.0, r * 2.0), r, putih(0.16 * s));
        self.k.ikon(d, x, y, u, c);
        if self.fokus_id == i {
            self.k.bingkai(kotak(x - r, y - r, r * 2.0, r * 2.0), r, putih(0.9), 2.0)
        }
        s
    }
    pub fn gambar_url(&mut self, u: &str, q: Kotak, r: f32) {
        self.gambar_a(u, q, r, 1.0)
    }
    pub fn gambar_a(&mut self, u: &str, q: Kotak, r: f32, a: f32) {
        let b = self.g.ambil(u, q.w * self.k.k > 110.0);
        if b.as_ref().is_none_or(|b| b.1 < 1.0) {
            self.k.bulat(q, r, putih(0.09 * a));
            if b.is_none() {
                self.k.ikon("M9 17.5a2.5 2.5 0 1 1-1.5-2.3V6.3c0-.5.3-.9.8-1l8-1.7c.6-.1 1.2.3 1.2 1v10.900a2.5 2.5 0 1 1-1.5-2.3V8.300L9 9.800z", q.x + q.w / 2.0, q.y + q.h / 2.0, q.w.min(q.h) * 0.42, putih(0.35 * a))
            }
        }
        if let Some((b, m)) = b {
            self.k.gambar(&b, q, r, m * a)
        }
    }
    /// Tulisan yang bisa diklik, bergaris bawah waktu disorot. Mengembalikan lebarnya.
    pub fn tautan(&mut self, t: &str, g: Gaya, q: (f32, f32, f32), c: Warna, i: u64, f: impl Fn(&mut App) + 'static) -> f32 {
        let (x, y, w) = q;
        let l = self.k.lebar(t, g).min(w);
        if l < 6.0 {
            return 0.0;
        }
        let s = self.tekan(kotak(x, y - 1.0, l, g.u * 1.4), i, "", f);
        self.k.tulis(t, g, x, y, w, Warna { a: c.a + (1.0 - c.a) * s, ..c });
        if s > 0.3 {
            self.k.bulat(kotak(x, y + g.u * 1.26, l, 1.0), 0.0, Warna { a: 0.85 * s, ..c })
        }
        l
    }
    /// Lingkaran tambah, atau centang hijau kalau lagunya sudah ada di playlist sendiri. `f` diberi letak tombolnya.
    fn cek(&mut self, x: f32, y: f32, u: f32, on: bool, i: u64, f: impl Fn(&mut App, Kotak) + 'static) {
        let q = kotak(x - 17.0, y - 17.0, 34.0, 34.0);
        let s = self.tekan(q, i, if on { "In your playlist" } else { "Add to playlist" }, move |a| f(a, q));
        let z = self.gerakkan(id(("cek", i)), on as u8 as f32, 14.0);
        self.k.bulat(q, 17.0, putih(0.14 * s));
        let u = u * (1.0 + 0.22 * (z * (1.0 - z) * 4.0) * on as u8 as f32);
        let c = kotak(x - u / 2.0, y - u / 2.0, u, u);
        if on {
            self.k.bulat(c, u / 2.0, hijau());
            self.k.ikon(ikon::CEK, x, y, u * 0.94, gelap())
        } else {
            self.k.bingkai(c.dalam(0.8), u / 2.0, putih(0.7 + 0.3 * s), 1.6);
            self.k.ikon(ikon::TAMBAH, x, y, u * 0.72, putih(0.7 + 0.3 * s))
        }
    }
    pub fn teks_tengah(&self, s: &str, g: Gaya, q: Kotak, c: Warna) {
        self.k.tulis(s, g.tengah(), q.x, q.y + (q.h - g.u * g.tinggi) / 2.0, q.w, c);
    }

    // ---------- satu gambar penuh ----------
    /// Benar kalau masih ada yang bergerak dan perlu digambar lagi segera.
    pub fn gambar(&mut self) -> windows::core::Result<bool> {
        self.ke = self.ke.wrapping_add(1);
        self.dt_asli = self.terakhir.elapsed().as_secs_f32().min(0.1);
        // Gerakan yang baru mulai tidak boleh langsung melompat sejauh jeda sejak gambar sebelumnya.
        self.dt = if (self.gerak || self.gerak_tinggi) && !self.tadi_sebagian { self.dt_asli } else { self.dt_asli.min(0.012) };
        if self.st.tenang {
            self.dt = 1.0 // semua gerakan langsung sampai
        }
        self.terakhir = Instant::now();
        self.gerak = self.g.terima(&self.k);
        self.gerak_tinggi = false;
        self.judul_jalan.clear();
        (self.mengisi, self.gerak_cuplik, self.petak, self.tadi_sebagian, self.kapan_penuh) = (false, false, None, false, Instant::now());
        // Yang terkena kursor menurut gambar sebelumnya.
        let (x, y) = self.kursor;
        let p = self.kena.iter().rev().find(|e| e.q.isi(x, y)).map_or(0, |e| e.id);
        if p != self.panas {
            (self.panas, self.panas_sejak) = (p, Instant::now())
        }
        if self.ke % 300 == 0 {
            let n = self.ke;
            self.naik.retain(|_, v| n - v.1 < 300)
        }
        self.kena.clear();
        self.sasaran.clear();
        self.sela.clear();
        self.jajar.clear();
        self.st.sisi.clear();
        self.p.dengar.store(!self.rumah && self.main, Relaxed);
        let penuh = kotak(0.0, 0.0, self.w, self.t);
        self.batas = penuh;
        self.k.mulai();
        atur_terang(false);
        self.latar_gambar();
        let r = self.gerakkan(id("rumah"), self.rumah as u8 as f32, 11.0);
        self.tabir(r);
        if r < 0.99 || !self.rumah {
            self.layar_lirik(1.0 - r)
        }
        self.luncur_langkah();
        // Layar lirik selalu gelap; beranda mengikuti temanya.
        atur_terang(self.st.terang && self.rumah);
        if self.rumah {
            if self.d.putus {
                self.layar_putus()
            } else {
                self.layar_rumah(r)
            }
        }
        self.batas = penuh;
        self.tombol_jendela();
        self.lapisan_atas();
        self.luncur_gambar();
        self.besar_gambar();
        atur_terang(false);
        self.gerak |= self.g.memudar();
        self.k.selesai()?;
        Ok(self.gerak)
    }

    /// Lapisan putih di atas latar untuk tema terang.
    fn tabir(&self, a: f32) {
        if self.st.terang {
            self.k.bulat(kotak(0.0, 0.0, self.w, self.t), 0.0, warna(246, 242, 250, 0.7 * a))
        }
    }
    /// Tidak ada menu, jendela kecil, atau keterangan yang mungkin menutupi kotak lirik.
    pub fn atas_kosong(&self) -> bool {
        let tip = self.panas != 0 && self.kena.iter().any(|e| e.id == self.panas && !e.tip.is_empty());
        self.rumah && !tip && self.opsi.is_none() && self.dialog.is_none() && self.kabar.is_none() && self.seret.is_none() && self.tarik.is_none() && self.st.besar.is_none() && self.st.luncur.is_none()
    }
    /// Hanya kotak lirik di panel kanan dan judul yang bergeser di bar, di atas gambar penuh sebelumnya. Jauh lebih ringan untuk kartu grafis.
    pub fn gambar_sebagian(&mut self) -> windows::core::Result<bool> {
        (self.gerak, self.gerak_tinggi) = (false, false);
        self.dt = 0.012;
        self.tadi_sebagian = true;
        let n = self.kena.len();
        self.k.mulai();
        atur_terang(self.st.terang);
        if let Some((q, b)) = self.petak.filter(|_| self.mengisi || self.gerak_cuplik) {
            self.batas = q;
            self.k.potong_mulai(kotak(b.x, b.y, b.w, b.bawah().min(q.bawah() - 1.0) - b.y));
            self.alas_tempel();
            self.tabir(1.0);
            self.k.kaca_dalam(q, 22.0);
            self.cuplikan_gambar(b.x, b.y, b.w);
            self.k.potong_usai()
        }
        let bar = self.letak_bar();
        let judul = std::mem::take(&mut self.judul_jalan);
        if self.nada_bar() {
            // Gambar suaranya ada di belakang tombol, jadi seisi bar digambar lagi.
            self.k.potong_mulai(bar);
            self.alas_tempel();
            self.tabir(1.0);
            self.bar(bar, true);
            self.k.potong_usai()
        } else {
            self.judul_sebagian(judul, bar)
        }
        atur_terang(false);
        self.kena.truncate(n);
        self.batas = kotak(0.0, 0.0, self.w, self.t);
        self.k.selesai()?;
        Ok(self.gerak)
    }
    fn judul_sebagian(&mut self, l: Vec<(String, Gaya, Kotak, Warna)>, bar: Kotak) {
        for (t, g, q, c) in l {
            self.k.potong_mulai(kotak(q.x - 8.0, q.y - 2.0, q.w + 8.0, q.h + 4.0));
            self.alas_tempel();
            self.tabir(1.0);
            self.k.kaca_dalam(bar, 22.0);
            self.jalan(&t, g, q, c);
            self.k.potong_usai()
        }
    }

    /// Latar yang bergerak pelan. Dibuat kecil dan tidak tiap kali gambar, karena memang buram: jauh lebih ringan.
    fn latar_gambar(&mut self) {
        let (w, h) = (self.w, self.t);
        let t = self.alir();
        if self.alas.as_ref().is_none_or(|a| a.1 != (w, h)) {
            self.alas = self.k.kecil(w, h, 3.0).map(|r| (r, (w, h), Instant::now() - std::time::Duration::from_secs(9)))
        }
        let jeda = if self.rumah { 80 } else { 30 };
        if self.alas.as_ref().is_some_and(|a| a.2.elapsed().as_millis() < jeda) && self.latar_lama.is_none() {
            return self.alas_tempel();
        }
        let a = (self.latar_sejak.elapsed().as_secs_f32() / 0.7).min(1.0);
        if a < 1.0 {
            self.gerak = true
        }
        const ALIR: [[f32; 8]; 6] = [
            [0.2, 0.25, 0.26, 0.26, 0.29, 0.36, 0.5, 0.0],
            [0.8, 0.72, 0.26, 0.26, 0.32, 0.26, 0.52, 2.1],
            [0.5, 0.55, 0.4, 0.34, 0.24, 0.31, 0.42, 4.2],
            [0.82, 0.2, 0.24, 0.24, 0.26, 0.34, 0.44, 1.2],
            [0.18, 0.82, 0.26, 0.24, 0.3, 0.22, 0.44, 5.3],
            [0.6, 0.3, 0.42, 0.26, 0.21, 0.28, 0.27, 3.3],
        ];
        // Di layar lirik, latarnya ikut mengembang pelan mengikuti keras suara; di bagian reff sedikit lebih kuat.
        let v = if self.main && !self.rumah { f32::from_bits(self.p.puncak.load(Relaxed)).min(1.0) * if self.lirik.reff(self.mentah()) { 1.5 } else { 1.0 } } else { 0.0 };
        let ketuk = self.gerakkan(id("ketuk"), v, 7.0);
        let Some((rt, _, kapan)) = &mut self.alas else { return };
        *kapan = Instant::now();
        let rt = rt.clone();
        unsafe { rt.BeginDraw() };
        let pindah = |m: Matrix3x2| unsafe { rt.SetTransform(&m) };
        let gambar = |b: &ID2D1Bitmap, q: Kotak, a: f32| unsafe { rt.DrawBitmap(b, Some(&q.r()), a, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) };
        let satu = |l: &LatarLayar, a: f32| {
            let s = (w * w + h * h).sqrt() * (1.12 + ketuk * 0.03);
            let putar = |r: f32, sx: f32, sy: f32, x: f32, y: f32| {
                let (c, d) = (r.cos(), r.sin());
                Matrix3x2 { M11: c * sx, M12: d * sx, M21: -d * sy, M22: c * sy, M31: x, M32: y }
            };
            pindah(putar(t * 0.05, 1.0, 1.0, w / 2.0, h / 2.0));
            gambar(&l.buram, kotak(-s / 2.0, -s / 2.0, s, s), a);
            for (j, (b, o)) in l.awan.iter().zip(ALIR).enumerate() {
                let [x, y, ax, ay, u, v, r, f] = o;
                let r = r * w.max(h * 1.2) * (1.0 + ketuk * 0.06);
                pindah(putar(f + t * 0.06 * if j % 2 == 1 { -1.0 } else { 1.0 }, 1.15, 0.8, w * (x + ax * (t * u + f).sin()), h * (y + ay * (t * v + f * 1.7).cos())));
                gambar(b, kotak(-r, -r, r * 2.0, r * 2.0), a * 0.9)
            }
        };
        unsafe { rt.Clear(Some(&warna(18, 12, 24, 1.0))) };
        if let Some(l) = self.latar_lama.as_ref().filter(|_| a < 1.0) {
            satu(l, 1.0)
        }
        if let Some(l) = &self.latar {
            satu(l, a)
        }
        let _ = unsafe { rt.EndDraw(None, None) };
        if a >= 1.0 {
            self.latar_lama = None
        }
        self.alas_tempel()
    }
    fn alas_tempel(&self) {
        if let Some(b) = self.alas.as_ref().and_then(|a| unsafe { a.0.GetBitmap() }.ok()) {
            self.k.gambar(&b, kotak(0.0, 0.0, self.w, self.t), 0.0, 1.0)
        }
    }
    /// Jam latar: jalan terus, melambat saat dijeda.
    fn alir(&mut self) -> f32 {
        let l = self.naik.entry(id("alir")).or_insert((20.0, 0));
        l.0 += if self.st.tenang { 0.0 } else { self.dt_asli } * if self.main || self.kunci_lagu.is_empty() { 1.0 } else { 0.25 };
        l.1 = self.ke;
        l.0
    }

    // ---------- beranda ----------
    fn layar_putus(&mut self) {
        let q = kotak(JARAK, ATAS, self.w - JARAK * 2.0, self.t - ATAS - JARAK);
        self.k.kaca(q, 22.0);
        self.k.tulis("You're offline", gaya(40.0, 800).tengah(), q.x, q.y + q.h * 0.38, q.w, putih(1.0));
        self.k.tulis("Connect to the internet and Halochord will pick up where it left off.", gaya(16.5, 500).tengah(), q.x, q.y + q.h * 0.38 + 62.0, q.w, redup());
    }
    fn layar_rumah(&mut self, _r: f32) {
        self.garis_atas();
        let y = ATAS;
        let h = self.t - ATAS - BAR - JARAK * 2.0;
        let sempit = self.w < 1120.0;
        let ln = self.gerakkan(id("lebar-n"), self.lebar as u8 as f32, 13.0);
        let pn = self.gerakkan(id("panel-n"), (self.panel && !(sempit && self.lebar && self.w < 980.0)) as u8 as f32, 13.0);
        (self.lebar_n, self.panel_n) = (ln, pn);
        let ls = campur(72.0, if self.w > 1500.0 { 300.0 } else { 262.0 }, ln);
        let lp = 312.0;
        self.sisi_gambar(kotak(JARAK, y, ls, h));
        let kiri = JARAK * 2.0 + ls;
        let ambil = if sempit { 0.0 } else { (lp + JARAK) * pn };
        self.tengah(kotak(kiri, y, self.w - kiri - JARAK - ambil, h));
        if pn > 0.02 {
            self.panel_gambar(kotak(self.w - (lp + JARAK) * pn, y, lp, h), sempit)
        }
        self.bar(self.letak_bar(), false)
    }
    fn letak_bar(&self) -> Kotak {
        kotak(JARAK, self.t - BAR - JARAK, self.w - JARAK * 2.0, BAR)
    }

    fn garis_atas(&mut self) {
        let c = ATAS / 2.0;
        if let Some(b) = self.ikon.clone() {
            self.k.gambar(&b, kotak(20.0, c - 15.0, 30.0, 30.0), 9.0, 1.0)
        }
        let luas = self.w > 900.0;
        let mut x = 60.0;
        if luas {
            x += self.k.tulis("Halochord", gaya(17.0, 800), 60.0, c - 11.0, 140.0, putih(1.0)).0 + 12.0
        }
        let (m, j) = (self.di > 0, self.di + 1 < self.hal.len());
        self.tombol_ikon(ikon::MUNDUR, x + 19.0, c, 19.0, 21.0, putih(if m { 1.0 } else { 0.3 }), "Go back", |a| {
            a.mundur_hal();
        });
        self.tombol_ikon(ikon::MAJU, x + 59.0, c, 19.0, 21.0, putih(if j { 1.0 } else { 0.3 }), "Go forward", |a| {
            a.maju_hal();
        });
        // Tengah: beranda dan kotak cari.
        let lb = (self.w * 0.34).clamp(260.0, 520.0);
        let kiri = ((self.w - lb - 52.0) / 2.0).max(x + 92.0);
        let di = self.h().k == K::Awal;
        let s = self.tekan(kotak(kiri, c - 22.0, 44.0, 44.0), id("Home"), "Home", |a| a.ke_awal());
        self.k.kaca_kecil(kotak(kiri, c - 22.0, 44.0, 44.0), 22.0, if di { 0.1 } else { 0.0 } + s * 0.08);
        self.k.ikon(ikon::RUMAH, kiri + 22.0, c, 23.0, putih(1.0));
        let q = kotak(kiri + 52.0, c - 22.0, lb, 44.0);
        let f = self.fokus == Fokus::Cari;
        let s = self.tekan(q, id("cari"), "", |a| a.fokus = Fokus::Cari);
        self.k.kaca_kecil(q, 22.0, s * 0.05 + if f { 0.06 } else { 0.0 });
        if f {
            self.k.bingkai(q, 22.0, putih(0.8), 1.6)
        }
        self.k.ikon(ikon::CARI, q.x + 24.0, c, 20.0, putih(if f { 1.0 } else { 0.8 }));
        self.isian(kotak(q.x + 44.0, q.y, q.w - 44.0 - 92.0, q.h), Fokus::Cari, "What do you want to play?", 15.5);
        if !self.cari.t.is_empty() {
            self.tombol_ikon(ikon::SILANG, q.kanan() - 66.0, c, 17.0, 17.0, putih(0.85), "Clear search", |a| {
                a.cari = Isian::default();
                a.fokus = Fokus::Cari;
                a.cari_lagu(None)
            });
        }
        self.k.garis((q.kanan() - 45.0, c - 11.0), (q.kanan() - 45.0, c + 11.0), putih(0.24), 1.0);
        let di = self.h().k == K::Jelajah;
        self.tombol_ikon(ikon::KISI, q.kanan() - 23.0, c, 18.0, 19.0, if di { hijau() } else { putih(0.95) }, "Browse", |a| a.ke_jelajah());
        // Kanan: profil. Tetap ada waktu akunnya belum diketahui, karena menu untuk login lagi ada di sini.
        {
            let o = self.orang.clone();
            let q = kotak(self.w - if self.penuh { 64.0 } else { 196.0 }, c - 22.0, 44.0, 44.0);
            let i = id("akun");
            let buka = self.opsi.as_ref().is_some_and(|x| x.pemilik == i);
            let s = self.tekan(q, i, o.as_ref().map_or("Account", |o| &o.n), move |a| a.menu_akun(q, i));
            let s = s.max(buka as u8 as f32);
            self.k.kaca_kecil(q, 22.0, s * 0.14);
            match o {
                Some(o) => self.wajah(&o, q.dalam(5.0 - s)),
                None => {
                    self.k.bulat(kotak(q.x + 17.0, c - 10.5, 10.0, 10.0), 5.0, putih(0.9));
                    self.k.bulat(kotak(q.x + 13.0, c + 2.0, 18.0, 9.0), 4.5, putih(0.9))
                }
            }
        }
    }
    fn wajah(&mut self, o: &Orang, q: Kotak) {
        if o.g.is_empty() {
            self.k.bulat(q, q.w / 2.0, putih(0.2));
            let n: String = o.n.chars().next().unwrap_or('?').to_uppercase().collect();
            self.teks_tengah(&n, gaya(q.w * 0.44, 800), q, putih(1.0))
        } else {
            self.gambar_url(&o.g, q, q.w / 2.0)
        }
    }
    /// Kotak isian teks dengan kursor dan pilihan.
    pub fn isian(&mut self, q: Kotak, f: Fokus, kosong: &str, u: f32) {
        let g = gaya(u, 500);
        let i = match f {
            Fokus::Nama => match &self.dialog {
                Some(d) => &d.isian,
                None => return,
            },
            Fokus::Saring => &self.saring_lagu,
            Fokus::Menu => &self.lkp.saring_menu,
            Fokus::Sisi => &self.lkp.saring_sisi,
            Fokus::Atur => &self.st.cari,
            _ => &self.cari,
        };
        let y = q.y + (q.h - u * g.tinggi) / 2.0;
        let t = i.teks();
        let ke = |n: usize| if n == 0 { 0.0 } else { let s: String = i.t[..n].iter().collect(); self.k.lebar(&s.replace(' ', "\u{a0}"), g) };
        let (a, b) = i.pilih();
        let kx = ke(i.k);
        let geser = (kx - q.w + 4.0).max(0.0);
        let on = self.fokus == f;
        let kedip = self.wara.elapsed().as_millis() % 1060 < 560;
        self.k.potong(kotak(q.x - 2.0, q.y, q.w + 4.0, q.h), || {
            if t.is_empty() {
                self.k.tulis(kosong, g, q.x, y, q.w, putih(0.66));
            }
            if on && a != b {
                self.k.bulat(kotak(q.x - geser + ke(a), y, ke(b) - ke(a), u * g.tinggi), 4.0, putih(0.3))
            }
            self.k.tulis(&t.replace(' ', "\u{a0}"), g, q.x - geser, y, 9000.0, putih(1.0));
            if on && kedip {
                self.k.bulat(kotak(q.x - geser + kx, y + 1.0, 1.6, u * g.tinggi - 2.0), 0.8, putih(1.0))
            }
        })
    }
    /// Kotak isian beberapa baris, untuk keterangan playlist.
    fn isian_banyak(&mut self, q: Kotak, kosong: &str, u: f32) {
        let Some(Dialog { bentuk: Bentuk::Rincian(r), .. }) = &self.dialog else { return };
        let i = &r.ket;
        let g = gaya(u, 500).baris(0).tinggi(1.38);
        let t = i.teks();
        let l = self.k.susun(&t, g, q.w);
        let ke = |n: usize| i.t[..n].iter().map(|c| c.len_utf16()).sum::<usize>() as u32;
        let (mut kx, mut ky, mut m) = (0.0, 0.0, Default::default());
        let _ = unsafe { l.l.HitTestTextPosition(ke(i.k), false, &mut kx, &mut ky, &mut m) };
        let tb = u * g.tinggi;
        let geser = (ky + tb - q.h).max(0.0);
        let on = self.fokus == Fokus::Ket;
        let kedip = self.wara.elapsed().as_millis() % 1060 < 560;
        let (a, b) = i.pilih();
        self.k.potong(kotak(q.x - 2.0, q.y, q.w + 4.0, q.h), || {
            if t.is_empty() {
                self.k.tulis(kosong, g, q.x, q.y, q.w, putih(0.6));
            }
            if on && a != b {
                let mut l2 = [windows::Win32::Graphics::DirectWrite::DWRITE_HIT_TEST_METRICS::default(); 24];
                let mut n = 0;
                if unsafe { l.l.HitTestTextRange(ke(a), ke(b) - ke(a), 0.0, 0.0, Some(&mut l2), &mut n) }.is_ok() {
                    for m in &l2[..n as usize] {
                        self.k.bulat(kotak(q.x + m.left, q.y + m.top - geser, m.width, m.height), 3.0, putih(0.3))
                    }
                }
            }
            self.k.tulis(&t, g, q.x, q.y - geser, q.w, putih(1.0));
            if on && kedip {
                self.k.bulat(kotak(q.x + kx, q.y + ky - geser + 1.0, 1.6, tb - 2.0), 0.8, putih(1.0))
            }
        })
    }
    /// Klik di kotak isian: pindahkan kursor teks ke huruf terdekat.
    pub fn klik_isian(&mut self, x: f32) {
        let f = self.fokus;
        let Some(q) = self.kena.iter().rev().find(|e| e.id == isian_id(f)).map(|e| e.q) else { return };
        let ky = self.kursor.1;
        if f == Fokus::Ket {
            let Some(Dialog { bentuk: Bentuk::Rincian(r), .. }) = &mut self.dialog else { return };
            let l = self.k.susun(&r.ket.teks(), gaya(15.0, 500).baris(0).tinggi(1.38), q.w - 32.0);
            let (mut ujung, mut di, mut m) = (Default::default(), Default::default(), Default::default());
            if unsafe { l.l.HitTestPoint(x - q.x - 16.0, ky - q.y - 12.0, &mut ujung, &mut di, &mut m) }.is_ok() {
                let n = m.textPosition as usize + if ujung.as_bool() { m.length as usize } else { 0 };
                let mut u = 0;
                let k = r.ket.t.iter().take_while(|c| {
                    u += c.len_utf16();
                    u <= n
                }).count();
                r.ket.pindah(k, false)
            }
            return;
        }
        let lompat = self.dialog.as_ref().is_some_and(|d| matches!(d.bentuk, Bentuk::Lompat));
        let (kiri, g) = match f {
            Fokus::Nama if lompat => (44.0, gaya(16.5, 500)),
            Fokus::Nama => (16.0, gaya(16.0, 500)),
            Fokus::Saring | Fokus::Menu | Fokus::Sisi | Fokus::Atur => (36.0, gaya(14.0, 500)),
            _ => (44.0, gaya(15.5, 500)),
        };
        let x = x - q.x - kiri;
        let t = match self.isian_mut() {
            Some(i) => i.t.clone(),
            None => return,
        };
        let n = (0..=t.len())
            .min_by(|a, b| {
                let l = |n: &usize| (if *n == 0 { 0.0 } else { self.k.lebar(&t[..*n].iter().collect::<String>().replace(' ', "\u{a0}"), g) } - x).abs();
                l(a).total_cmp(&l(b))
            })
            .unwrap_or(0);
        if let Some(i) = self.isian_mut() {
            i.pindah(n, false)
        }
    }

    // ---------- kiri: koleksi ----------
    /// Baris cari dan urutan di atas koleksi.
    fn alat_sisi(&mut self, q: Kotak, y: f32) {
        if self.lkp.cari_sisi {
            self.kotak_cari(kotak(q.x + 12.0, y - 2.0, q.w - 62.0, 34.0), Fokus::Sisi, "Search in Your Library");
            self.tombol_ikon(ikon::SILANG, q.kanan() - 30.0, y + 15.0, 16.0, 16.0, putih(0.85), "Close library search", |a| {
                a.lkp.cari_sisi = false;
                a.fokus = Fokus::Tidak
            });
            return;
        }
        self.tombol_ikon(ikon::CARI, q.x + 28.0, y + 15.0, 17.0, 18.0, putih(0.85), "Search in Your Library", |a| {
            a.lkp.cari_sisi = true;
            a.lkp.saring_sisi = Isian::default();
            a.fokus = Fokus::Sisi
        });
        let t = crate::lengkap::SUSUNAN[self.susunan()];
        let g = gaya(13.5, 700);
        let w = self.k.lebar(t, g) + 44.0;
        let (b, i) = (kotak(q.kanan() - 12.0 - w, y - 1.0, w, 32.0), id("susun"));
        let s = self.tekan(b, i, "", move |a| a.menu_susun(b, i));
        self.k.bulat(b, 16.0, putih(0.12 * s));
        self.k.tulis(t, g, b.x + 12.0, b.y + 7.0, w - 40.0, putih(0.8 + 0.2 * s));
        self.k.ikon(ikon::URUT, b.kanan() - 18.0, b.y + 16.0, 17.0, putih(0.8 + 0.2 * s))
    }
    /// Isi koleksi dalam bentuk padat (satu baris tanpa gambar) atau petak.
    fn isi_sisi(&mut self, x: &Isi, b: Kotak, padat: bool, a: f32, nama: &str) {
        let jalan = self.ada_lagu() && !self.dari.is_empty() && self.dari == x.n;
        let c = if jalan { Warna { a, ..hijau() } } else { putih(a) };
        let ket = if x.folder() || x.j() == "artist" { x.nama_jenis().to_string() } else { format!("{} • {}", x.nama_jenis(), if x.a.is_empty() || x.a == "Spotify" && x.suka { nama } else { &x.a }) };
        if padat {
            let mut kx = b.x + 10.0 + x.lap as f32 * 14.0;
            let ik = if x.folder() { Some(ikon::FOLDER) } else if self.disematkan(&x.u) { Some(ikon::PIN) } else { None };
            if let Some(d) = ik {
                self.k.ikon(d, kx + 7.0, b.y + 17.0, 15.0, if x.folder() { putih(0.8 * a) } else { Warna { a, ..hijau() } });
                kx += 21.0
            }
            let w = self.k.tulis(&x.n, gaya(14.5, 700), kx, b.y + 7.0, b.kanan() - kx - 10.0, c).0;
            let sisa = b.kanan() - kx - w - 18.0;
            if sisa > 40.0 {
                self.k.tulis(&ket, gaya(13.0, 500), kx + w + 8.0, b.y + 8.0, sisa, putih(0.6 * a));
            }
            return;
        }
        let g = kotak(b.x + 8.0, b.y + 8.0, b.w - 16.0, b.w - 16.0);
        if x.folder() {
            self.k.bulat(g, 12.0, putih(0.09 * a));
            self.k.ikon(ikon::FOLDER, g.x + g.w / 2.0, g.y + g.h / 2.0, 42.0, putih(0.85 * a))
        } else {
            let r = self.rinci(x);
            self.gambar_a(&r.g, g, if x.j() == "artist" { g.w / 2.0 } else { 12.0 }, a)
        }
        let p = if self.disematkan(&x.u) { 16.0 } else { 0.0 };
        if p > 0.0 {
            self.k.ikon(ikon::PIN, g.x + 6.0, g.bawah() + 16.0, 13.0, Warna { a, ..hijau() })
        }
        self.k.tulis(&x.n, gaya(14.0, 700), g.x + p, g.bawah() + 6.0, g.w - p, c);
    }
    fn sisi_gambar(&mut self, q: Kotak) {
        self.k.kaca(q, 22.0);
        let n = self.lebar_n;
        let luas = n > 0.6;
        self.k.potong_mulai(q);
        self.batas = q;
        let i = id("Your Library");
        let s = self.tekan(kotak(q.x + 8.0, q.y + 10.0, if luas { 150.0 } else { 56.0 }, 42.0), i, if self.lebar { "Collapse Your Library" } else { "Expand Your Library" }, |a| {
            a.lebar = !a.lebar;
            a.simpan_setelan()
        });
        self.k.ikon(ikon::KOLEKSI, q.x + campur(36.0, 28.0, n), q.y + 31.0, 23.0, putih(0.78 + 0.22 * s));
        if luas {
            self.k.tulis("Your Library", gaya(16.0, 800), q.x + 48.0, q.y + 20.0, 120.0, putih((n - 0.6) / 0.4));
        }
        let (bx, by) = if luas { (q.kanan() - 32.0, q.y + 31.0) } else { (q.x + 36.0, q.y + 80.0) };
        self.k.kaca_kecil(kotak(bx - 19.0, by - 19.0, 38.0, 38.0), 19.0, 0.0);
        let (tb, ti) = (kotak(bx - 19.0, by - 19.0, 38.0, 38.0), id("Create playlist or folder"));
        self.tombol_ikon(ikon::TAMBAH, bx, by, 19.0, 19.0, putih(1.0), "Create playlist or folder", move |a| a.menu_tambah(tb, ti));
        let mut atas = if luas { q.y + 60.0 } else { q.y + 108.0 };
        let jenis = [("playlist", "Playlists"), ("artist", "Artists"), ("album", "Albums"), ("show", "Podcasts")];
        let ada: Vec<_> = jenis.into_iter().enumerate().filter(|x| self.pustaka.iter().any(|p| p.j() == x.1 .0)).collect();
        let ada_jenis: Vec<usize> = ada.iter().map(|x| x.0).collect();
        if luas && ada.len() > 1 {
            let mut x = q.x + 12.0;
            // Playlist sedang dipilih: tersisa itu dan "By you", seperti di Spotify.
            let satu = self.saring_sisi == 1;
            for (i, (_, n)) in ada.into_iter().filter(|x| !satu || x.0 == 0) {
                let v = i as u8 + 1;
                x += self.keping(n, x, atas, self.saring_sisi == v, move |a| a.saring_sisi = if a.saring_sisi == v { 0 } else { v }) + 8.0
            }
            if satu {
                let y = self.lkp.sendiri;
                self.keping("By you", x, atas, y, move |a| {
                    a.lkp.sendiri = !y;
                    a.sisi = Gulir::default()
                });
            }
            atas += 44.0;
            self.alat_sisi(q, atas);
            atas += 40.0
        } else if luas {
            self.alat_sisi(q, atas);
            atas += 40.0
        }
        if self.saring_sisi > 0 && ada_jenis.iter().all(|x| *x as u8 + 1 != self.saring_sisi) {
            self.saring_sisi = 0
        }
        let d = kotak(q.x, atas, q.w, q.bawah() - atas - 6.0);
        self.batas = d.iris(q);
        self.k.potong_usai();
        self.k.potong_mulai(d);
        let l = self.koleksi(if !luas || self.saring_sisi == 0 { "" } else { jenis[self.saring_sisi as usize - 1].0 });
        if l.is_empty() && self.lkp.cari_sisi && luas {
            self.k.tulis("Nothing found in Your Library.", gaya(14.0, 500).baris(2).tengah(), q.x + 14.0, d.y + 24.0, q.w - 28.0, redup());
        }
        let ada_folder = l.iter().any(|x| x.folder());
        // 0 = padat, 1 = daftar, 2 = petak.
        let rupa = if luas { self.rupa_sisi() } else { 1 };
        let lk = (q.w - 14.0) / 2.0;
        let t = [36.0, 62.0, lk + 40.0][rupa];
        self.sisi.maks = if rupa == 2 { l.len().div_ceil(2) } else { l.len() } as f32 * t - d.h + 6.0;
        if self.seret.is_some() && d.isi(self.kursor.0, self.kursor.1) {
            // Lagu dibawa ke dekat tepi: koleksinya ikut bergulir.
            let ky = self.kursor.1;
            let v = if ky < d.y + 40.0 { ky - d.y - 40.0 } else if ky > d.bawah() - 40.0 { ky - d.bawah() + 40.0 } else { 0.0 };
            if v != 0.0 {
                self.sisi.geser(v * self.dt_asli * 14.0);
                self.gerak = true
            }
        }
        self.gerak |= self.sisi.langkah(self.dt);
        let kini = self.h().x.u.clone();
        let nama = self.orang.as_ref().map_or(String::new(), |o| o.n.clone());
        for (i, x) in l.iter().enumerate() {
            let b = if rupa == 2 { kotak(q.x + 7.0 + (i % 2) as f32 * lk, d.y + (i / 2) as f32 * t - self.sisi.y, lk - 2.0, t - 2.0) } else { kotak(q.x + 7.0, d.y + i as f32 * t - self.sisi.y, q.w - 14.0, t - 2.0) };
            if b.bawah() < d.y || b.y > d.bawah() {
                continue;
            }
            let y = x.clone();
            let ni = id(("pl", &x.u));
            let mut s = self.tekan(b, ni, if luas { "" } else { &x.n }, move |a| a.buka(&y));
            self.st.sisi.push((ni, x.clone()));
            let im = id(("pl-main", &x.u));
            if self.panas == im {
                s = self.gerakkan(ni, 1.0, 16.0)
            }
            if let Some(e) = self.kena.last_mut() {
                let y = x.clone();
                let (kx, ky) = self.kursor;
                e.kanan = Some(Rc::new(move |a: &mut App| a.menu_isi(&y, kotak(kx, ky, 0.0, 0.0), false, 0)));
                if ada_folder && x.j() == "playlist" && !x.suka {
                    e.seret = Some(x.clone())
                }
            }
            if x.j() == "playlist" || x.folder() {
                self.sasaran.push((b.iris(self.batas), x.clone()))
            }
            let cocok = self.seret.as_ref().is_some_and(|l| if l.putaran() { x.j() == "playlist" } else if l.j() == "album" { x.j() == "playlist" && !x.suka } else { x.folder() && l.f != x.u });
            let sasar = cocok && b.isi(self.kursor.0, self.kursor.1);
            let di = kini == x.u;
            self.k.bulat(b, 13.0, putih(0.1 * s + if di { 0.13 } else { 0.0 } + if sasar { 0.16 } else { 0.0 }));
            if di || sasar {
                self.k.tepi(b, 13.0, if sasar { 1.6 } else { 0.7 })
            }
            if rupa != 1 {
                self.isi_sisi(x, b, rupa == 0, (n - 0.6) / 0.4, &nama);
                if rupa == 2 && !x.folder() {
                    self.putar_bulat(b.kanan() - 32.0, b.y + b.w - 32.0, 19.0, s, im, x)
                }
                continue;
            }
            let g = kotak(b.x + campur((b.w - 48.0) / 2.0, 7.0 + x.lap as f32 * 14.0, n), b.y + 6.0, 48.0, 48.0);
            if x.folder() {
                let buka = self.folder_buka(&x.u);
                self.k.bulat(g, 10.0, putih(0.09));
                self.k.ikon(ikon::FOLDER, g.x + 24.0, g.y + 24.0, 25.0, putih(0.85));
                if luas {
                    self.k.ikon(if buka { ikon::BAWAH } else { ikon::MAJU }, b.kanan() - 20.0, b.y + 30.0, 16.0, putih(0.6 + 0.4 * s))
                }
            } else {
                let r = self.rinci(x);
                self.gambar_url(&r.g, g, if x.j() == "artist" { 24.0 } else { 10.0 });
                if luas && s > 0.02 && self.seret.is_none() {
                    // Covernya jadi tombol putar waktu disorot.
                    let y = x.clone();
                    let z = self.tekan(g, im, "", move |a| a.putar(&y, im, false, None));
                    self.k.bulat(g, if x.j() == "artist" { 24.0 } else { 10.0 }, warna(0, 0, 0, 0.5 * s));
                    self.k.ikon(ikon::PUTAR, g.x + 25.0, g.y + 24.0, 21.0 + 3.0 * z, asli(s))
                }
            }
            if luas {
                let jalan = self.ada_lagu() && !self.dari.is_empty() && self.dari == x.n;
                let a = (n - 0.6) / 0.4;
                let c = if jalan { Warna { a, ..hijau() } } else { putih(a) };
                let w = b.kanan() - g.kanan() - if jalan || x.folder() { 44.0 } else { 20.0 };
                self.k.tulis(&x.n, gaya(15.0, 700), g.kanan() + 12.0, b.y + 10.0, w, c);
                let k = if x.j() == "artist" { "Artist".to_string() } else if x.folder() { banyak(self.pustaka.iter().filter(|p| p.f == x.u && !p.folder()).count(), "playlist") } else { format!("{} • {}", x.nama_jenis(), if x.a.is_empty() || x.a == "Spotify" && x.suka { &nama } else { &x.a }) };
                let p = if self.disematkan(&x.u) { 17.0 } else { 0.0 };
                if p > 0.0 {
                    self.k.ikon(ikon::PIN, g.kanan() + 18.0, b.y + 39.5, 14.0, Warna { a, ..hijau() })
                }
                self.k.tulis(&k, gaya(13.0, 500), g.kanan() + 12.0 + p, b.y + 31.0, w - p, putih(0.68 * a));
                if jalan {
                    self.nada(b.kanan() - 26.0, b.y + 37.0, 1.0)
                }
            }
        }
        self.k.potong_usai();
        self.batas = kotak(0.0, 0.0, self.w, self.t);
        self.bilah(d, 0)
    }
    /// Tanda sedang diputar: tiga batang kecil yang naik turun.
    fn nada(&mut self, x: f32, y: f32, z: f32) {
        let t = if self.main { self.mentah() as f32 / 1000.0 } else { 0.0 };
        for i in 0..4 {
            let f = i as f32;
            let h = if self.main { 3.0 + 9.0 * (0.5 + 0.5 * (t * (5.1 + f * 1.3) + f * 1.9).sin()) } else { 3.0 };
            self.k.bulat(kotak(x + f * 4.2 * z, y - h * z, 2.6 * z, h * z), 1.3, hijau())
        }
    }
    pub fn keping(&mut self, t: &'static str, x: f32, y: f32, nyala: bool, f: impl Fn(&mut App) + 'static) -> f32 {
        let g = gaya(14.0, 700);
        let w = self.k.lebar(t, g) + 28.0;
        let q = kotak(x, y, w, 33.0);
        let s = self.tekan(q, id(("keping", t, y as i32 / 400, x as i32 / 500)), "", f);
        if nyala {
            self.k.bulat(q, 16.5, putih(1.0 - s * 0.08))
        } else {
            self.k.kaca_kecil(q, 16.5, s * 0.1)
        }
        self.teks_tengah(t, g, q, if nyala { gelap() } else { putih(1.0) });
        w
    }
    pub fn gulir_mut(&mut self, i: u8) -> &mut Gulir {
        match i {
            0 => &mut self.sisi,
            1 => &mut self.hal[self.di].g,
            2 => &mut self.gulir_lagu,
            _ => &mut self.gulir_antre,
        }
    }
    /// Bilah gulir tipis; muncul saat kursor ada di daerahnya.
    fn bilah(&mut self, q: Kotak, i: u8) {
        let g = *self.gulir_mut(i);
        if g.maks <= 1.0 {
            return;
        }
        let di = q.isi(self.kursor.0, self.kursor.1) || self.tarik == Some(Tarik::Bilah(i));
        let a = self.gerakkan(id(("bilah", i)), di as u8 as f32, 9.0);
        let h = (q.h * q.h / (q.h + g.maks)).max(36.0);
        let b = kotak(q.kanan() - 9.0, q.y + (q.h - h) * (g.y / g.maks), 5.0, h);
        let k = self.catat_kena(kotak(q.kanan() - 13.0, q.y, 13.0, q.h), id(("bilah-k", i)), "", None);
        self.kena[k].tarik = Some(Tarik::Bilah(i));
        self.k.bulat(b, 2.5, putih(0.34 * a))
    }

    // ---------- tengah ----------
    fn tengah(&mut self, q: Kotak) {
        self.k.kaca(q, 22.0);
        let mut h = std::mem::take(&mut self.hal[self.di]);
        self.gerak |= h.g.langkah(self.dt);
        self.masuk += (1.0 - self.masuk) * (1.0 - (-self.dt * 12.0).exp());
        if self.masuk < 0.995 {
            self.gerak = true
        } else {
            self.masuk = 1.0
        }
        // Kepala halaman diwarnai cover-nya, seperti di Spotify, tapi tetap kaca.
        if let Some(w) = h.warna {
            let a = if terang() { 0.4 } else { 0.62 } * (1.0 - h.g.y / 420.0).clamp(0.0, 1.0) * self.masuk;
            if a > 0.0 {
                self.k.bulat_gradasi(kotak(q.x + 1.0, q.y + 1.0, q.w - 2.0, 420.0f32.min(q.h - 2.0)), 21.0, (0.0, q.y), (0.0, q.y + 420.0), &[(0.0, w3(w, a)), (0.55, w3(w, a * 0.4)), (1.0, w3(w, 0.0))])
            }
        }
        self.batas = q;
        self.k.potong_mulai(kotak(q.x, q.y + 1.0, q.w, q.h - 2.0));
        let geser = (1.0 - self.masuk) * 10.0;
        let (x, w) = (q.x + 22.0, q.w - 44.0);
        let y0 = q.y + 18.0 - h.g.y + geser;
        let mut y = y0;
        match h.k {
            K::Awal => y = self.hal_awal(&mut h, x, y, w, q),
            K::Jelajah => y = self.hal_jelajah(x, y, w),
            K::Setelan => y = self.hal_setelan(x, y, w),
            K::Isi => y = self.hal_isi(&mut h, x, y, w, q),
            K::Cari => {
                let mut kx = x;
                for (v, n) in [("", "All"), ("track", "Songs"), ("artist", "Artists"), ("album", "Albums"), ("playlist", "Playlists"), ("show", "Podcasts"), ("episode", "Episodes")] {
                    kx += self.keping(n, kx, y, h.jenis == v, move |a| a.cari_lagu(Some(v))) + 8.0
                }
                y += 50.0;
                if !h.x.u.is_empty() && w > 560.0 && h.bagian.first().is_some_and(|b| b.judul == "Songs") {
                    y = self.teratas(&mut h, x, y, w);
                    let b = h.bagian.remove(0);
                    y = self.bagian_gambar(&mut h, x, y, w, q);
                    h.bagian.insert(0, b)
                } else {
                    y = self.bagian_gambar(&mut h, x, y, w, q)
                }
            }
            _ => y = self.bagian_gambar(&mut h, x, y, w, q),
        }
        if !h.pesan.is_empty() && h.k != K::Awal {
            self.k.tulis(&h.pesan, gaya(15.0, 500).baris(3).tengah(), x + 20.0, y + 30.0, w - 40.0, redup());
            y += 90.0
        }
        self.k.potong_usai();
        self.batas = kotak(0.0, 0.0, self.w, self.t);
        h.g.maks = y - y0 + 40.0 - q.h;
        let semua = h.urut > 0 || self.saring_buka && !self.saring_lagu.t.is_empty();
        if h.k == K::Isi && (semua || h.g.ke > h.g.maks - 900.0) && h.sudah > 0 && h.sudah < h.jumlah && !h.sibuk {
            let id = h.id;
            self.tunda(0, move |a| a.lagi(id))
        }
        self.hal[self.di] = h;
        self.pilihan_gambar(q);
        self.bilah(kotak(q.x, q.y + 10.0, q.w, q.h - 20.0), 1)
    }

    fn hal_awal(&mut self, h: &mut Halaman, x: f32, mut y: f32, w: f32, q: Kotak) -> f32 {
        let podcast = self.saringan == 2;
        let untuk: Vec<Isi> = self.data.as_ref().map_or(vec![], |d| if crate::soloist::nyala() { d.mix.clone() } else { d.untuk.clone() });
        if !podcast && !untuk.is_empty() {
            let t = atur_terang(false); // tulisannya di atas gambar
            self.sorotan_gambar(&untuk, kotak(x, y, w, 196.0));
            atur_terang(t);
            y += 214.0
        }
        let mut kx = x;
        for (i, n) in ["All", "Music", "Podcasts"].into_iter().enumerate() {
            let v = i as u8;
            kx += self.keping(n, kx, y, self.saringan == v, move |a| {
                a.saringan = v;
                a.h().g.ke = 0.0;
                a.h().bagian.clear()
            }) + 8.0
        }
        y += 48.0;
        if !podcast {
            // Pintasan.
            let l = self.pintasan();
            let n = if w > 760.0 { 4 } else { 2 };
            let lb = (w - 9.0 * (n - 1) as f32) / n as f32;
            for (i, p) in l.iter().enumerate() {
                let b = kotak(x + (i % n) as f32 * (lb + 9.0), y + (i / n) as f32 * 65.0, lb, 56.0);
                self.petak(p, b)
            }
            y += l.len().div_ceil(n) as f32 * 65.0
        }
        let Some(d) = &self.data else {
            let t = if h.pesan.is_empty() { "Getting your mixes ready..." } else { &h.pesan };
            self.k.tulis(t, gaya(15.0, 500).tengah(), x, y + 30.0, w, redup());
            return y + 80.0;
        };
        // Susunan baris dibuat ulang kalau isinya berubah; geserannya diingat menurut judul.
        let baru: Vec<Isi> = self.riwayat().into_iter().filter(|x| x.lagu()).take(18).collect();
        if podcast && d.podcast.is_empty() {
            self.k.tulis("Podcasts couldn't be loaded. They'll be back in a few minutes.", gaya(15.0, 500).tengah(), x, y + 30.0, w, redup());
            return y + 80.0;
        }
        let l = if podcast {
            vec![bagian("New podcast episodes", self.st.episode.clone(), Rupa::Jajar), bagian("Popular podcasts", d.podcast.clone(), Rupa::Kotak)]
        } else {
            // Tanpa aplikasi Spotify, berandanya disusun dari yang sering didengar.
            let j = if crate::soloist::nyala() { ["Albums you keep coming back to", "Your top songs this month", "Albums you played recently"] } else { ["Your top mixes", "Made for you", "Radio from your artists"] };
            let mut l = vec![
                bagian(j[0], d.mix.clone(), Rupa::Jajar),
                bagian(j[1], d.untuk.clone(), Rupa::Jajar),
                bagian("Jump back in", self.lanjutkan(), Rupa::Jajar),
                bagian("New releases from your artists", self.st.rilis.clone(), Rupa::Jajar),
                bagian("Recently played", baru, Rupa::Jajar),
                bagian("Your favorite artists", d.artis.clone(), Rupa::Jajar),
                bagian(j[2], d.radio.clone(), Rupa::Jajar),
            ];
            if self.saringan == 0 {
                l.push(bagian("New podcast episodes", self.st.episode.clone(), Rupa::Jajar));
                l.push(bagian("Podcasts", d.podcast.clone(), Rupa::Jajar))
            }
            l
        };
        let mut l: Vec<Bagian> = l.into_iter().flatten().filter(|b| self.rak_tampil(&b.judul)).collect();
        for b in &mut l {
            if let Some(o) = h.bagian.iter().find(|o| o.judul == b.judul) {
                b.g = o.g
            }
        }
        h.bagian = l;
        self.bagian_gambar(h, x, y + 4.0, w, q)
    }
    /// Pilihan teratas: ganti sendiri tiap hari, dan bisa dipilih dari kotak kecil di kanannya.
    fn sorotan_gambar(&mut self, l: &[Isi], q: Kotak) {
        let (jam, tgl, hari) = jam_sekarang();
        if self.sorotan >= l.len().min(9) {
            let cari = |n: &str| l.iter().take(9).position(|x| x.n == n);
            let mut i = None;
            if hari == 1 {
                i = cari("Discover Weekly")
            }
            if hari == 5 {
                i = cari("Release Radar")
            }
            self.sorotan = i.or(cari(&format!("Daily Mix {}", tgl % 6 + 1))).unwrap_or(0)
        }
        let x = l[self.sorotan].clone();
        self.k.bulat(q, 20.0, putih(0.06));
        if !self.pita.contains_key(&x.g) {
            self.pita.insert(x.g.clone(), None);
            let g = x.g.clone();
            self.kerja(move || (gambar::pita(&g), g), |a, (m, g)| {
                match m.and_then(|m| a.k.jadikan(&m)) {
                    Some(b) => drop(a.pita.insert(g, Some(b))),
                    None => a.tunda(15_000, move |a| drop(a.pita.remove(&g))),
                }
            })
        }
        if let Some(Some(b)) = self.pita.get(&x.g) {
            self.k.gambar(b, q, 20.0, 0.85)
        }
        self.k.bulat_gradasi(q, 20.0, (q.x, 0.0), (q.kanan(), 0.0), &[(0.0, warna(10, 7, 14, 0.3)), (0.45, warna(10, 7, 14, 0.52)), (1.0, warna(10, 7, 14, 0.3))]);
        self.k.bulat_gradasi(q, 20.0, (0.0, q.y), (q.w * 0.04, q.y + q.h * 0.42), &[(0.0, putih(0.2)), (1.0, putih(0.0))]);
        self.k.tepi(q, 20.0, 1.0);
        let g = kotak(q.x + 18.0, q.y + 18.0, 160.0, 160.0);
        self.k.bayang(g, 14.0, 16.0, 0.3);
        let y = x.clone();
        self.tekan(g, id("sorot-g"), "", move |a| a.buka(&y));
        self.gambar_url(&x.g, g, 14.0);
        let kecil = q.w > 700.0;
        let (tx, tw) = (g.kanan() + 22.0, q.w - 160.0 - 58.0 - if kecil { 190.0 } else { 0.0 });
        let sapa = if (4..12).contains(&jam) { "morning" } else if (12..18).contains(&jam) { "afternoon" } else { "evening" };
        self.k.tulis(&format!("Good {sapa}, {}", if crate::soloist::nyala() { "on repeat lately" } else { "made for you" }), gaya(14.0, 700), tx, q.y + 22.0, tw, putih(0.86));
        self.k.tulis(&x.n, gaya((q.w * 0.042).clamp(26.0, 42.0), 800).tinggi(1.2), tx, q.y + 42.0, tw, putih(1.0));
        if !self.ket_mix.contains_key(&x.u) {
            self.ket_mix.insert(x.u.clone(), String::new());
            let u = x.u.clone();
            self.kerja(move || (crate::cari::isi(&u, 0), u), |a, (s, u)| {
                let v: serde_json::Value = serde_json::from_str(&s).unwrap_or_default();
                let t = polos(v["ket"].as_str().unwrap_or(""));
                a.ket_mix.insert(u, if t.is_empty() { v["jumlah"].as_u64().map_or(String::new(), |n| banyak(n as usize, "song")) } else { t });
            })
        }
        self.k.tulis(&self.ket_mix[&x.u], gaya(14.5, 500), tx, q.y + 100.0, tw, putih(0.86));
        let y = x.clone();
        let lebar = self.tombol_putar(tx, q.y + 134.0, id("sorot-main"), move |a| a.putar(&y, id("sorot-main"), false, None));
        let y = x.clone();
        let muat = tx + lebar + 140.0 < q.kanan() - 14.0;
        self.tombol_teks(if !muat { "View" } else if x.j() == "album" { "View album" } else { "View playlist" }, tx + lebar + 8.0, q.y + 134.0, move |a| a.buka(&y));
        if kecil {
            for (i, m) in l.iter().take(9).enumerate() {
                let b = kotak(q.kanan() - 186.0 + (i % 3) as f32 * 58.0, q.y + 15.0 + (i / 3) as f32 * 58.0, 50.0, 50.0);
                let s = self.tekan(b, id(("mix", i)), &m.n, move |a| a.sorotan = i);
                let on = i == self.sorotan;
                let b = kotak(b.x, b.y - 2.0 * s, 50.0, 50.0);
                self.gambar_a(&m.g, b, 11.0, if on { 1.0 } else { 0.7 + 0.3 * s });
                if on {
                    self.k.bingkai(kotak(b.x - 3.0, b.y - 3.0, 56.0, 56.0), 14.0, putih(1.0), 2.0)
                }
            }
        }
    }
    fn tombol_putar(&mut self, x: f32, y: f32, i: u64, f: impl Fn(&mut App) + 'static) -> f32 {
        let q = kotak(x, y, 96.0, 40.0);
        let s = self.tekan(q, i, "", f);
        let a = if self.sibuk == Some(i) { 0.6 } else { 1.0 };
        self.k.bulat(q, 20.0, putih(a * (1.0 - 0.08 * s)));
        self.k.ikon(ikon::PUTAR, x + 25.0, y + 20.0, 19.0, gelap());
        self.k.tulis("Play", gaya(15.0, 800), x + 41.0, y + 10.0, 60.0, gelap());
        96.0
    }
    fn tombol_teks(&mut self, t: &'static str, x: f32, y: f32, f: impl Fn(&mut App) + 'static) -> f32 {
        let w = self.k.lebar(t, gaya(15.0, 800)) + 36.0;
        let q = kotak(x, y, w, 40.0);
        let s = self.tekan(q, id(("tt", t)), "", f);
        self.k.kaca_kecil(q, 20.0, 0.06 + 0.1 * s);
        self.teks_tengah(t, gaya(15.0, 800), q, putih(1.0));
        w
    }
    /// Tombol bulat kecil untuk memutar, muncul saat disorot.
    pub fn putar_bulat(&mut self, cx: f32, cy: f32, r: f32, a: f32, i: u64, x: &Isi) {
        let q = kotak(cx - r, cy - r, r * 2.0, r * 2.0);
        let y = x.clone();
        let s = self.tekan(q, i, "", move |a| a.putar(&y, i, false, None));
        let a = a.max(s);
        if a < 0.02 {
            return;
        }
        let q = kotak(q.x, q.y + 6.0 * (1.0 - a), q.w, q.h).dalam(-1.0 * s);
        self.k.bayang(q, r, 8.0, 0.3 * a);
        self.k.bulat(q, r + s, putih(a));
        self.k.ikon(ikon::PUTAR, cx + 1.0, cy + 6.0 * (1.0 - a), r * 0.95, Warna { a, ..gelap() })
    }
    fn petak(&mut self, x: &Isi, q: Kotak) {
        let i = id(("petak", &x.u));
        let y = x.clone();
        let mut s = self.tekan(q, i, "", move |a| a.buka(&y));
        let im = id(("petak-main", &x.u));
        if self.panas == im {
            s = self.gerakkan(i, 1.0, 16.0)
        }
        self.k.kaca_kecil(q, 12.0, 0.1 * s);
        let r = self.rinci(x);
        self.gambar_url(&r.g, kotak(q.x, q.y, 56.0, 56.0), 12.0);
        let jalan = self.ada_lagu() && self.dari == x.n;
        let w = q.w - 56.0 - 24.0 - if s > 0.3 || jalan { 40.0 } else { 0.0 };
        self.k.tulis(&x.n, gaya(14.0, 700), q.x + 68.0, q.y + 18.5, w, if jalan { hijau() } else { putih(1.0) });
        if jalan && s < 0.3 {
            self.nada(q.kanan() - 30.0, q.y + 35.0, 1.0)
        }
        self.putar_bulat(q.kanan() - 27.0, q.y + 28.0, 18.0, s, im, x)
    }
    fn kartu(&mut self, x: &Isi, q: Kotak, kunci: &str) {
        let i = id(("kartu", kunci, &x.u));
        let im = id(("kartu-main", kunci, &x.u));
        let y = x.clone();
        let satu = x.putaran();
        let k = self.catat_kena(q, i, "", Some(Rc::new(move |a: &mut App| if satu { a.putar(&y, i, false, None) } else { a.buka(&y) })));
        if x.lagu() {
            let (y, (kx, ky)) = (x.clone(), self.kursor);
            self.kena[k].kanan = Some(Rc::new(move |a: &mut App| a.menu_lagu(&y, false, kotak(kx, ky, 0.0, 0.0), false, 0)));
            self.kena[k].seret = Some(x.clone())
        } else {
            let (y, (kx, ky)) = (x.clone(), self.kursor);
            self.kena[k].kanan = Some(Rc::new(move |a: &mut App| a.menu_isi(&y, kotak(kx, ky, 0.0, 0.0), false, 0)));
            if x.j() == "album" {
                self.kena[k].seret = Some(x.clone())
            }
        }
        let ia = id(("kartu-artis", kunci, &x.u));
        let ke = if [i, im, ia].contains(&self.panas) && self.seret.is_none() { 1.0 } else { 0.0 };
        let s = self.gerakkan(i, ke, 16.0);
        if s > 0.0 {
            self.k.bulat(q, 16.0, putih(0.1 * s));
            self.k.tepi(q, 16.0, 0.6 * s)
        }
        let r = self.rinci(x);
        let g = kotak(q.x + 10.0, q.y + 10.0, q.w - 20.0, q.w - 20.0);
        let artis = x.j() == "artist";
        let sudut = if artis { g.w / 2.0 } else { 13.0 };
        self.k.bayang(g, sudut, 9.0, 0.17);
        self.gambar_a(&r.g, g, sudut, if self.sibuk == Some(i) { 0.55 } else { 1.0 });
        let kini = self.sama(x);
        self.k.tulis(&x.n, gaya(15.0, 700), g.x, g.bawah() + 9.0, g.w, if kini { hijau() } else { putih(1.0) });
        let a = if artis { "Artist" } else if !x.a.is_empty() && x.a != "Spotify" { &x.a } else { x.nama_jenis() };
        if x.j() == "album" && !r.r.is_empty() && (kunci == "Discography" || kunci.starts_with("More by ")) {
            // Di halaman artisnya sendiri: tahun dan jenisnya. Tanggal lengkapnya muncul waktu disorot.
            self.k.tulis(&format!("{} • {}", r.r.split('-').next().unwrap_or(""), if r.j.is_empty() { "Album" } else { &r.j }), gaya(13.5, 500), g.x, g.bawah() + 30.0, g.w, redup());
            self.kena[k].tip = tanggal(&r.r)
        } else if (x.lagu() || x.j() == "album") && !x.a.is_empty() {
            let (y, b) = (x.clone(), kotak(g.x, g.bawah() + 29.0, g.w, 20.0));
            self.tautan(a, gaya(13.5, 500), (g.x, g.bawah() + 30.0, g.w), redup(), ia, move |a| a.menu_asal(&y, b, ia));
        } else {
            self.k.tulis(a, gaya(13.5, 500), g.x, g.bawah() + 30.0, g.w, redup());
        }
        self.putar_bulat(g.kanan() - 30.0, g.bawah() - 30.0, 22.0, s, im, x)
    }
    fn bagian_gambar(&mut self, h: &mut Halaman, x: f32, mut y: f32, w: f32, q: Kotak) -> f32 {
        let id_hal = h.id;
        let tb = if self.st.padat { 40.0 } else { 56.0 };
        let artis = h.x.j() == "artist";
        let jenis: Vec<(u8, &'static str)> = if artis { [(0, "All"), (1, "Albums"), (2, "Singles and EPs")].into_iter().filter(|j| j.0 == 0 || h.disko.iter().any(|x| self.rinci.get(&x.u).is_some_and(|r| jenis_rilis(r) == j.0))).collect() } else { vec![] };
        for (n, b) in h.bagian.iter_mut().enumerate() {
            let tampak = |y: f32, t: f32| y + t > q.y - 80.0 && y < q.bawah() + 80.0;
            if tampak(y, 40.0) {
                let l = self.k.tulis(&b.judul, gaya(21.0, 800), x, y + 5.0, w - 190.0, putih(1.0)).0;
                if jenis.len() > 2 && b.judul == "Discography" && w > 620.0 {
                    let mut kx = x + l + 16.0;
                    for (j, n) in jenis.iter().copied() {
                        kx += self.keping(n, kx, y + 2.0, h.disko_j == j, move |a| a.h().disko_j = j) + 6.0
                    }
                }
            }
            let atas = y + 42.0;
            match b.rupa {
                Rupa::Jajar => {
                    let lk = 168.0;
                    let t = lk - 20.0 + 68.0;
                    b.g.maks = b.l.len() as f32 * lk - w - 20.0;
                    self.gerak |= b.g.langkah(self.dt);
                    if tampak(y, t + 50.0) {
                        if b.g.maks > 4.0 {
                            let (l, j) = (b.l.clone(), b.judul.clone());
                            let s = self.tekan(kotak(x + w - 148.0, y + 3.0, 74.0, 32.0), id(("semua", n, id_hal)), "", move |a| a.semua(&j, l.clone()));
                            self.k.tulis("Show all", gaya(14.0, 700), x + w - 140.0, y + 10.0, 70.0, putih(0.76 + 0.24 * s));
                            for (i, (d, arah)) in [(ikon::MUNDUR, -1.0f32), (ikon::MAJU, 1.0)].into_iter().enumerate() {
                                let c = kotak(x + w - 68.0 + i as f32 * 36.0, y + 3.0, 32.0, 32.0);
                                let bisa = if arah < 0.0 { b.g.ke > 3.0 } else { b.g.ke < b.g.maks - 3.0 };
                                let s = self.tekan(c, id(("geser", n, i, id_hal)), "", move |a| {
                                    if let Some(b) = a.h().bagian.get_mut(n) {
                                        b.g.geser(w * 0.8 * arah)
                                    }
                                });
                                if bisa {
                                    self.k.kaca_kecil(c, 16.0, 0.1 * s)
                                }
                                self.k.ikon(d, c.x + 16.0, c.y + 16.0, 17.0, putih(if bisa { 1.0 } else { 0.3 }))
                            }
                        }
                        let d = kotak(q.x, atas - 4.0, q.w, t + 8.0).iris(q);
                        self.jajar.push((d, n));
                        self.k.potong_mulai(d);
                        self.batas = d;
                        for (i, y2) in b.l.iter().enumerate() {
                            let kx = x - 10.0 + i as f32 * lk - b.g.y;
                            if kx + lk > q.x && kx < q.kanan() {
                                self.kartu(y2, kotak(kx, atas, lk - 4.0, t), &b.judul)
                            }
                        }
                        self.k.potong_usai();
                        self.batas = q
                    }
                    y = atas + t + 14.0
                }
                Rupa::Kotak => {
                    let k = ((w + 20.0) / 172.0).floor().max(2.0);
                    let lk = (w + 20.0) / k;
                    let t = lk - 24.0 + 68.0;
                    for (i, y2) in b.l.iter().enumerate() {
                        let ky = atas + (i / k as usize) as f32 * (t + 6.0);
                        if tampak(ky, t) {
                            self.kartu(y2, kotak(x - 10.0 + (i % k as usize) as f32 * lk, ky, lk - 4.0, t), &b.judul)
                        }
                    }
                    y = atas + b.l.len().div_ceil(k as usize) as f32 * (t + 6.0) + 16.0
                }
                Rupa::Daftar => {
                    for (i, y2) in b.l.iter().enumerate() {
                        let b = kotak(x - 8.0, atas + i as f32 * tb, w + 16.0, tb);
                        if tampak(b.y, tb) {
                            self.baris_lagu(y2, b, Baris { putar: artis && w > 560.0, ..Default::default() })
                        }
                    }
                    y = atas + b.l.len() as f32 * tb + 18.0
                }
            }
        }
        y
    }
    /// Pencarian: hasil teratas di kiri, empat lagu di kanan.
    fn teratas(&mut self, h: &mut Halaman, x: f32, y: f32, w: f32) -> f32 {
        let lb = (w * 0.38).clamp(220.0, 380.0);
        self.k.tulis("Top result", gaya(21.0, 800), x, y + 5.0, lb, putih(1.0));
        let t = h.x.clone();
        let q = kotak(x, y + 44.0, lb, 224.0);
        let (i, im) = (id("teratas"), id("teratas-main"));
        let (a, satu) = (t.clone(), t.putaran());
        let k = self.catat_kena(q, i, "", Some(Rc::new(move |z: &mut App| if satu { z.putar(&a, i, false, None) } else { z.buka(&a) })));
        let (a, (kx, ky)) = (t.clone(), self.kursor);
        self.kena[k].kanan = Some(Rc::new(move |z: &mut App| {
            let q = kotak(kx, ky, 0.0, 0.0);
            if satu {
                z.menu_lagu(&a, false, q, false, 0)
            } else {
                z.menu_isi(&a, q, false, 0)
            }
        }));
        let ke = if self.panas == i || self.panas == im { 1.0 } else { 0.0 };
        let s = self.gerakkan(i, ke, 16.0);
        self.k.kaca_kecil(q, 18.0, 0.07 * s);
        let r = self.rinci(&t);
        let g = kotak(q.x + 18.0, q.y + 18.0, 104.0, 104.0);
        let sudut = if t.j() == "artist" { 52.0 } else { 12.0 };
        self.k.bayang(g, sudut, 12.0, 0.25);
        self.gambar_url(&r.g, g, sudut);
        self.k.tulis(&t.n, gaya(27.0, 800), q.x + 18.0, q.y + 136.0, lb - 36.0, putih(1.0));
        let j = if t.a.is_empty() || t.a == "Spotify" { t.nama_jenis().to_string() } else { format!("{} • {}", t.nama_jenis(), t.a) };
        self.k.tulis(&j, gaya(14.0, 500), q.x + 18.0, q.y + 178.0, lb - 100.0, redup());
        self.putar_bulat(q.kanan() - 44.0, q.bawah() - 44.0, 25.0, s, im, &t);
        let kx = x + lb + 22.0;
        self.k.tulis("Songs", gaya(21.0, 800), kx, y + 5.0, 200.0, putih(1.0));
        let l: Vec<Isi> = h.bagian[0].l.iter().take(4).cloned().collect();
        for (n, l) in l.iter().enumerate() {
            self.baris_lagu(l, kotak(kx - 8.0, y + 44.0 + n as f32 * 56.0, x + w - kx + 16.0, 56.0), Baris::default())
        }
        y + 44.0 + 224.0 + 22.0
    }
    fn hal_jelajah(&mut self, x: f32, y: f32, w: f32) -> f32 {
        self.k.tulis("Browse all", gaya(24.0, 800), x, y + 2.0, w, putih(1.0));
        let n = (w / 190.0).floor().max(2.0);
        let l = (w - 12.0 * (n - 1.0)) / n;
        // Warnanya dari awan latar, jadi tetap senada dengan cover.
        let l6 = self.latar.as_ref().map_or(vec![[0.3, 0.2, 0.4]], |l| l.warna.clone());
        for (i, g) in GENRE.into_iter().enumerate() {
            let (k, b) = ((i % n as usize) as f32, (i / n as usize) as f32);
            let q = kotak(x + k * (l + 12.0), y + 48.0 + b * 104.0, l, 92.0);
            let s = self.tekan(q, id(("genre", g)), "", move |a| a.genre(g));
            self.k.kaca_kecil(q, 16.0, 0.02 + 0.09 * s);
            let c = l6[[0, 1, 5, 3, 4, 0, 3, 5][(i + b as usize) % 8] % l6.len()];
            let t = 0.62;
            self.k.bulat_gradasi(q, 16.0, (q.kanan(), q.bawah()), (q.x + q.w * 0.25, q.y), &[(0.0, w3(c.map(|v| (v * 1.9 + 0.08).min(1.0)), t)), (1.0, w3(c, 0.0))]);
            self.k.tulis(g, gaya(17.0, 800), q.x + 16.0, q.y + 14.0, q.w - 24.0, putih(1.0));
        }
        y + 48.0 + (24.0 / n).ceil() * 104.0
    }

    // ---------- playlist, album, artis, podcast ----------
    fn hal_isi(&mut self, h: &mut Halaman, x: f32, mut y: f32, w: f32, q: Kotak) -> f32 {
        let j = h.x.j().to_string();
        let r = self.rinci(&h.x);
        let u = if w > 620.0 { 188.0 } else { 120.0 };
        let g = kotak(x + 2.0, y + 6.0, u, u);
        let sudut = if j == "artist" { u / 2.0 } else { 16.0 };
        self.k.bayang(g, sudut, 20.0, 0.34);
        self.gambar_url(&if r.g.is_empty() { h.x.g.clone() } else { r.g }, g, sudut);
        let (tx, tw) = (g.kanan() + 24.0, w - u - 30.0);
        let ug = (tw * 0.085).clamp(28.0, 68.0);
        let ug = if self.k.lebar(&h.judul, gaya(ug, 800)) > tw { (ug * 0.68).max(26.0) } else { ug };
        let judul = self.k.susun(&h.judul, gaya(ug, 800).baris(2).tinggi(1.14), tw);
        let ket = if h.ket.is_empty() { 0.0 } else { 24.0 };
        let mut ty = g.bawah() - judul.h - ket - 24.0 - 26.0;
        ty = ty.max(g.y - 4.0);
        if h.punya {
            // Klik sampulnya untuk mengganti.
            let y = h.x.clone();
            let s = self.tekan(g, id("sampul"), "", move |a| a.edit_playlist(&y));
            if s > 0.0 {
                self.k.bulat(g, sudut, warna(0, 0, 0, 0.55 * s));
                self.k.ikon(ikon::PENA, g.x + u / 2.0, g.y + u / 2.0 - 12.0, 34.0, asli(s));
                self.k.tulis("Edit details", gaya(14.5, 700).tengah(), g.x, g.y + u / 2.0 + 14.0, u, asli(s));
            }
        } else if !h.suka {
            // Selain itu, klik untuk melihat gambarnya lebih besar.
            let b = self.rinci(&h.x).g;
            self.tekan(g, id("sampul"), "View cover", move |a| a.buka_besar(&b));
        }
        let nama = if h.punya { if h.publik { "Public playlist" } else { "Private playlist" } } else { h.x.nama_jenis() };
        self.k.tulis(nama, gaya(14.0, 700), tx, ty, tw, putih(0.86));
        self.k.tulis(&h.judul, gaya(ug, 800).baris(2).tinggi(1.14), tx, ty + 22.0, tw, putih(1.0));
        ty += 28.0 + judul.h;
        if ket > 0.0 {
            if h.ket_link.is_empty() {
                self.k.tulis(&h.ket, gaya(14.0, 500), tx, ty, tw, putih(0.76));
            } else {
                let mut lx = tx;
                for (i, (t, u)) in h.ket_link.iter().enumerate() {
                    let sisa = tx + tw - lx;
                    if sisa < 20.0 {
                        break;
                    }
                    let g = gaya(14.0, if u.is_some() { 700 } else { 500 });
                    match u.clone() {
                        Some(u) => {
                            self.tautan(t, g, (lx, ty, sisa), putih(0.92), id(("ket-link", i)), move |a| if u.starts_with("spotify:") { a.buka_tautan(&u) } else { crate::luar::buka_web(&u) });
                        }
                        None => drop(self.k.tulis(t, g, lx, ty, sisa, putih(0.76))),
                    }
                    lx += self.k.lebar(&format!("{t}."), g) - self.k.lebar(".", g) // spasi di ujung tidak ikut terukur sendiri
                }
            }
            ty += ket
        }
        // Pemilik, jumlah lagu, dan lamanya.
        let mut mx = tx;
        let saya = self.orang.clone().filter(|o| o.n == h.sub && !h.sub.is_empty());
        if let Some(o) = saya {
            self.wajah(&o, kotak(mx, ty - 1.0, 22.0, 22.0));
            mx += 29.0
        }
        let g14 = gaya(14.0, 700);
        for (i, a) in h.artis.iter().enumerate() {
            let t = if i + 1 < h.artis.len() { format!("{},", a.n) } else { a.n.clone() };
            let a = a.clone();
            mx += self.tautan(&t, g14, (mx, ty, tx + tw - mx), putih(0.95), id(("hal-artis", i)), move |z| z.buka(&a)) + 6.0
        }
        if !h.sub.is_empty() {
            let t = if h.artis.is_empty() { h.sub.clone() } else { format!("• {}", h.sub) };
            mx += self.k.tulis(&t, g14, mx, ty, tx + tw - mx, putih(0.95)).0 + 6.0
        }
        if h.sudah > 0 {
            let mut t = banyak(h.jumlah, if j == "show" { "episode" } else { "song" });
            let l: Vec<f64> = h.lagu.iter().filter_map(|x| self.rinci.get(&x.u).map(|r| r.d)).filter(|d| *d > 0.0).collect();
            if l.len() == h.jumlah && h.jumlah > 0 {
                let m = (l.iter().sum::<f64>() / 60_000.0).round() as u64;
                t += &if m >= 60 { format!(", {} hr {} min", m / 60, m % 60) } else { format!(", {m} min") }
            }
            self.k.tulis(&if h.sub.is_empty() && h.artis.is_empty() { t } else { format!("• {t}") }, gaya(14.0, 500), mx, ty, tx + tw - mx, putih(0.8));
        }
        y = g.bawah() + 22.0;
        // Tombol.
        let i = id(("hal-main", h.id));
        let x2 = h.x.clone();
        let c = kotak(x + 2.0, y, 54.0, 54.0);
        let jalan = self.ada_lagu() && self.dari == h.judul && !h.judul.is_empty();
        let s = self.tekan(c, i, if jalan && self.main { "Pause" } else { "Play" }, move |a| if jalan { a.suruh("toggle") } else { a.putar(&x2, i, false, None) });
        self.k.bayang(c, 27.0, 10.0, 0.25);
        let cd = c.dalam(-1.5 * s);
        self.k.bulat(cd, 30.0, putih(if self.sibuk == Some(i) { 0.6 } else { 1.0 }));
        if jalan && self.main {
            self.k.ikon(ikon::JEDA, c.x + 27.0, c.y + 27.0, 26.0, gelap())
        } else {
            self.k.ikon(ikon::PUTAR, c.x + 28.5, c.y + 27.0, 26.0, gelap())
        }
        let mut bx = x + 88.0;
        if j != "show" {
            let y2 = h.x.clone();
            self.tombol_ikon(ikon::ACAK, bx, y + 27.0, 21.0, 23.0, putih(0.9), "Shuffle play", move |a| a.putar_acak(&y2, i));
            bx += 48.0
        }
        if !h.suka {
            if h.punya {
                let e = h.x.clone();
                self.tombol_ikon(ikon::PENA, bx, y + 27.0, 21.0, 22.0, putih(0.9), "Edit details", move |a| a.edit_playlist(&e));
            } else {
                let on = h.simpan;
                if j == "artist" || j == "show" {
                    let t = if on { "Following" } else { "Follow" };
                    let b = kotak(bx - 19.0, y + 10.0, self.k.lebar(t, g14) + 34.0, 34.0);
                    let s = self.tekan(b, id("simpan-hal"), "", |a| a.simpan_hal());
                    self.k.bingkai(b, 17.0, putih(0.4 + 0.6 * s), 1.2);
                    self.teks_tengah(t, g14, b, putih(1.0));
                    bx += b.w - 40.0
                } else {
                    self.cek_simpan(bx, y + 27.0, on)
                }
            }
            bx += 48.0
        }
        let (mx, mi) = (h.x.clone(), id("More for this page"));
        let mq = kotak(bx - 21.0, y + 6.0, 42.0, 42.0);
        self.tombol_ikon(ikon::TITIK, bx, y + 27.0, 21.0, 22.0, putih(0.9), "More for this page", move |a| a.menu_isi(&mx, mq, false, mi));
        bx += 48.0;
        let mut batas = x + w;
        if j == "playlist" && !h.lagu.is_empty() {
            // Kanan: urutkan dan cari di playlist ini.
            let g = gaya(14.0, 700);
            let t = crate::fitur::URUTAN[h.urut as usize];
            let tw = self.k.lebar(t, g);
            let b = kotak(x + w - tw - 50.0, y + 9.0, tw + 50.0, 36.0);
            let ui = id("urut");
            let s = self.tekan(b, ui, "", move |a| a.menu_urut(b, ui));
            self.k.bulat(b, 18.0, putih(0.12 * s));
            self.k.tulis(t, g, b.x + 14.0, b.y + 9.0, tw + 4.0, if h.urut > 0 { hijau() } else { putih(0.86) });
            self.k.ikon(ikon::URUT, b.kanan() - 20.0, b.y + 18.0, 18.0, if h.urut > 0 { hijau() } else { putih(0.86) });
            let n = self.gerakkan(id("saring-lebar"), self.saring_buka as u8 as f32, 16.0);
            let lb = campur(36.0, 210.0f32.min(b.x - bx - 20.0).max(120.0), n);
            let c = kotak(b.x - lb - 6.0, y + 9.0, lb, 36.0);
            batas = c.x;
            if self.saring_buka {
                self.catat_kena(c, isian_id(Fokus::Saring), "", Some(Rc::new(|_| {})));
                self.k.bulat(c, 18.0, putih(0.11));
                self.k.bingkai(c, 18.0, putih(if self.fokus == Fokus::Saring { 0.55 } else { 0.2 }), 1.0);
                self.isian(kotak(c.x + 36.0, c.y, (c.w - 70.0).max(1.0), c.h), Fokus::Saring, "Find in playlist", 14.0);
                self.tombol_ikon(ikon::SILANG, c.kanan() - 18.0, c.y + 18.0, 14.0, 14.0, putih(0.8), "Close search", |a| a.buka_saring(false));
                self.k.ikon(ikon::CARI, c.x + 19.0, c.y + 18.0, 17.0, putih(0.9))
            } else {
                self.tombol_ikon(ikon::CARI, c.x + 18.0, c.y + 18.0, 18.0, 19.0, putih(0.86), "Find in playlist", |a| a.buka_saring(true));
            }
        }
        if jalan && bx + 22.0 < batas {
            self.nada(bx - 6.0, y + 34.0, 1.3)
        }
        y += 72.0;
        if j == "artist" {
            y = self.suka_artis(h, x, y, w);
            self.susun_disko(h);
            y = self.bagian_gambar(h, x, y, w, q);
            if !h.tentang.is_empty() {
                self.k.tulis("About", gaya(21.0, 800), x, y + 5.0, w, putih(1.0));
                let tw = w.min(760.0);
                let (_, t) = self.k.tulis(&h.tentang, gaya(15.0, 500).baris(0).tinggi(1.5), x, y + 44.0, tw, putih(0.84));
                y += 60.0 + t
            }
            return y;
        }
        if h.lagu.is_empty() {
            return y;
        }
        // Kepala tabel, seperti di Spotify.
        let kolom = w > 640.0 && j == "playlist";
        let tgl = kolom && w > 780.0 && h.lagu.iter().any(|x| !x.t.is_empty());
        let putar = w > 520.0 && j == "album" && h.lagu.iter().any(|x| self.rinci.get(&x.u).is_some_and(|r| r.n > 0));
        let urut = (h.urut, h.turun);
        self.k.tulis("#", gaya(14.0, 500).tengah(), x - 2.0, y, 34.0, redup());
        // Nama kolomnya bisa diklik untuk mengurutkan.
        self.kepala("Title", 1, urut, x + 40.0, y);
        if kolom {
            self.kepala("Album", 3, urut, x + w * if tgl { 0.46 } else { 0.56 }, y);
        }
        if tgl {
            self.kepala("Date added", 5, urut, x + w * 0.7, y);
        }
        if putar {
            let l = self.k.lebar("Plays", gaya(14.0, 500));
            self.kepala("Plays", 6, urut, x + w - 176.0 - l, y);
        }
        let s = self.tekan(kotak(x + w - 78.0, y - 6.0, 32.0, 30.0), id(("kepala", 4)), "Duration", |a| a.urut_kolom(4));
        self.k.ikon(ikon::JAM, x + w - 62.0, y + 9.0, 17.0, if urut.0 == 4 { hijau() } else { putih(0.72 + 0.28 * s) });
        y += 28.0;
        self.k.bulat(kotak(x, y, w, 1.0), 0.0, putih(0.12));
        y += 9.0;
        let tb = if self.st.padat { 40.0 } else { 56.0 };
        self.st.tabel = (y + h.g.y - q.y, tb, q.h);
        let daftar = if j == "playlist" || j == "album" { self.tampak(h) } else { Rc::new(h.lagu.clone()) };
        if daftar.is_empty() {
            self.k.tulis(if h.sudah < h.jumlah { "Searching..." } else { "No songs match your search." }, gaya(15.0, 500).tengah(), x, y + 26.0, w, redup());
            return y + 80.0;
        }
        if let Some(u) = self.st.tuju.clone() {
            // Dibuka lewat tautan lagunya: tunjuk barisnya.
            let i = daftar.iter().position(|x| x.u == u);
            if i.is_some() || h.sudah >= h.jumlah {
                self.st.tuju = None
            }
            if let Some(i) = i {
                (self.st.baris, self.st.garis) = (Some(i), true);
                self.tunda(0, move |a| a.lihat_baris(i))
            }
        }
        // Urutan hanya bisa diubah di playlist sendiri, waktu tampilannya memang urutan aslinya.
        let bebas = h.punya && h.urut == 0 && !(self.saring_buka && !self.saring_lagu.t.is_empty());
        if bebas {
            self.sela.push(crate::fitur::Sela { q: kotak(x - 8.0, y - 28.0, w + 16.0, daftar.len() as f32 * tb + 90.0).iris(q), y0: y, tb, l: daftar.clone(), antre: false });
            if self.seret.as_ref().is_some_and(|s| s.putaran()) {
                // Dekat tepi atas atau bawah, daftarnya ikut bergulir.
                let (kx, ky) = self.kursor;
                if kx > q.x && kx < q.kanan() {
                    let d = if ky < q.y + 70.0 { ky - q.y - 70.0 } else if ky > q.bawah() - 70.0 { ky - q.bawah() + 70.0 } else { 0.0 };
                    if d != 0.0 {
                        h.g.geser(d.clamp(-90.0, 90.0) * self.dt_asli * 11.0);
                        self.gerak = true
                    }
                }
            }
        }
        for (i, l) in daftar.iter().enumerate() {
            let b = kotak(x - 8.0, y + i as f32 * tb, w + 16.0, tb);
            if b.bawah() > q.y && b.y < q.bawah() {
                self.baris_lagu(l, b, Baris { no: Some(i + 1), kolom, tgl, putar, dari: Some((h.x.clone(), h.judul.clone())), polos: j == "album", ..Default::default() })
            }
        }
        self.garis_sela();
        y += daftar.len() as f32 * tb;
        if h.sudah < h.jumlah {
            return y;
        }
        if j == "album" {
            if !h.tentang.is_empty() {
                y += 18.0 + self.k.tulis(&h.tentang, gaya(12.5, 500).baris(3).tinggi(1.5), x, y + 18.0, w, putih(0.6)).1
            }
            if !h.bagian.is_empty() {
                y = self.bagian_gambar(h, x, y + 26.0, w, q)
            }
        }
        if bebas { self.saran_gambar(h, x, y + 26.0, w, q) } else { y }
    }
    /// Lagu yang mungkin cocok, di bawah playlist sendiri. Baru dicari waktu bagian ini terlihat.
    fn saran_gambar(&mut self, h: &mut Halaman, x: f32, y: f32, w: f32, q: Kotak) -> f32 {
        let tampak = y < q.bawah() + 60.0;
        let Some(l) = h.saran.clone() else {
            if tampak && !h.saran_sibuk {
                let id = h.id;
                self.tunda(0, move |a| a.muat_saran(id))
            }
            if tampak {
                self.k.tulis("Finding songs that fit...", gaya(14.0, 500), x, y + 6.0, w, redup());
            }
            return y + 60.0;
        };
        if l.is_empty() && !h.saran_sibuk {
            return y;
        }
        self.k.tulis("Recommended", gaya(21.0, 800), x, y + 5.0, w - 120.0, putih(1.0));
        self.k.tulis("Based on the artists in this playlist", gaya(14.0, 500), x, y + 33.0, w - 120.0, redup());
        let t = if h.saran_sibuk { "Finding..." } else { "Refresh" };
        let l2 = self.k.lebar(t, gaya(14.0, 700));
        self.tautan(t, gaya(14.0, 700), (x + w - l2, y + 14.0, l2 + 2.0), putih(0.8), id("saran-lagi"), |a| {
            a.h().saran_ke += 1;
            let id = a.h().id;
            a.muat_saran(id)
        });
        let tb = if self.st.padat { 40.0 } else { 56.0 };
        for (i, l) in l.iter().enumerate() {
            let b = kotak(x - 8.0, y + 64.0 + i as f32 * tb, w + 16.0, tb);
            if b.bawah() > q.y && b.y < q.bawah() {
                self.baris_lagu(l, b, Baris { tambah: true, kolom: w > 640.0, ..Default::default() })
            }
        }
        y + 64.0 + l.len() as f32 * tb
    }
    /// Nama kolom. Diklik sekali mengurutkan, dua kali membalik, tiga kali kembali semula.
    fn kepala(&mut self, t: &'static str, n: u8, (urut, turun): (u8, bool), x: f32, y: f32) {
        let g = gaya(14.0, 500);
        let l = self.k.lebar(t, g);
        let on = urut == n;
        let s = self.tekan(kotak(x - 4.0, y - 6.0, l + if on { 24.0 } else { 8.0 }, 30.0), id(("kepala", n)), "", move |a| a.urut_kolom(n));
        let c = if on { hijau() } else { putih(0.72 + 0.28 * s) };
        self.k.tulis(t, g, x, y, l + 4.0, c);
        if on {
            let (cx, cy, d) = (x + l + 11.0, y + 9.5, if turun == (n < 5) { 2.5 } else { -2.5 });
            self.k.garis((cx - 4.0, cy - d), (cx, cy + d), c, 1.6);
            self.k.garis((cx, cy + d), (cx + 4.0, cy - d), c, 1.6)
        }
    }
    /// Baris "Liked Songs" di halaman artis: lagu dari artis itu yang sudah disukai.
    fn suka_artis(&mut self, h: &Halaman, x: f32, y: f32, w: f32) -> f32 {
        if h.suka_artis.is_empty() {
            return y;
        }
        let q = kotak(x, y, w.min(420.0), 64.0);
        let (l, n) = (h.suka_artis.clone(), h.judul.clone());
        let s = self.tekan(q, id("suka-artis"), "", move |a| {
            a.pindah(Halaman { k: K::Semua, judul: "Liked Songs".into(), bagian: bagian(&format!("Liked songs by {n}"), l.clone(), Rupa::Daftar).into_iter().collect(), ..Default::default() });
        });
        self.k.kaca_kecil(q, 16.0, 0.08 * s);
        let g = kotak(q.x + 8.0, q.y + 8.0, 48.0, 48.0);
        self.k.bulat(g, 10.0, putih(0.12));
        self.k.ikon(ikon::HATI, g.x + 24.0, g.y + 24.5, 25.0, merah_muda());
        self.k.tulis("Liked Songs", gaya(15.0, 700), g.kanan() + 14.0, q.y + 12.0, q.w - 90.0, putih(1.0));
        self.k.tulis(&format!("{} by {}", banyak(h.suka_artis.len(), "song"), h.judul), gaya(13.5, 500), g.kanan() + 14.0, q.y + 33.0, q.w - 90.0, redup());
        y + 86.0
    }
    /// Rilisan artisnya: disaring menurut jenisnya, yang terbaru di depan.
    fn susun_disko(&mut self, h: &mut Halaman) {
        let k = (h.disko_j, h.disko.iter().filter(|x| self.rinci.contains_key(&x.u)).count());
        if h.disko_k == k || h.disko.is_empty() {
            return;
        }
        let ganti = h.disko_k.0 != k.0;
        h.disko_k = k;
        let r = |x: &Isi| self.rinci.get(&x.u).cloned().unwrap_or_default();
        let mut l: Vec<Isi> = h.disko.iter().filter(|x| h.disko_j == 0 || jenis_rilis(&r(x)) == h.disko_j).cloned().collect();
        l.sort_by_cached_key(|x| std::cmp::Reverse(crate::data::hari(&r(x).r).unwrap_or(i64::MIN)));
        if let Some(b) = h.bagian.iter_mut().find(|b| b.judul == "Discography") {
            b.l = l;
            if ganti {
                b.g = Gulir::default()
            }
        }
    }
    fn cek_simpan(&mut self, x: f32, y: f32, on: bool) {
        self.cek(x, y, 23.0, on, id("simpan-hal"), |a, _| a.simpan_hal());
        if let Some(e) = self.kena.last_mut() {
            e.tip = if on { "Remove from Your Library" } else { "Save to Your Library" }.into()
        }
    }
    /// Tombol untuk lagu-lagu yang dipilih, mengambang di bawah halamannya.
    fn pilihan_gambar(&mut self, q: Kotak) {
        let n = self.lkp.pilih.len();
        if n == 0 {
            return;
        }
        let punya = self.h().punya;
        let t = format!("{n} selected");
        let g = gaya(15.0, 700);
        let lt = self.k.lebar(&t, g);
        let w = lt + 48.0 + 4.0 * 42.0 + if punya { 86.0 } else { 0.0 };
        let b = kotak(q.x + (q.w - w) / 2.0, q.bawah() - 66.0, w, 50.0);
        self.catat_kena(b, id("pilihan"), "", None);
        self.k.bayang(b, 25.0, 18.0, 0.45);
        self.k.bulat(b, 25.0, muka(46, 38, 57, 0.98));
        self.k.tepi(b, 25.0, 1.0);
        let cy = b.y + 25.0;
        self.k.tulis(&t, g, b.x + 22.0, cy - 10.0, lt + 2.0, putih(1.0));
        let mut x = b.x + 22.0 + lt + 30.0;
        let i = id("Add selected to playlist");
        let k = kotak(x - 18.0, cy - 18.0, 36.0, 36.0);
        self.tombol_ikon(ikon::TAMBAH, x, cy, 18.0, 21.0, putih(1.0), "Add selected to playlist", move |a| {
            let l = a.pilihan_urut();
            a.menu_ceklis(l, k, false, i)
        });
        x += 42.0;
        self.tombol_ikon(ikon::ANTRE, x, cy, 18.0, 20.0, putih(1.0), "Add selected to queue", |a| {
            let l = a.pilihan_urut();
            a.antre_banyak(&l)
        });
        x += 42.0;
        let suka = self.lkp.pilih.iter().all(|x| self.disukai.contains(&x.u));
        self.hati(x, cy, 21.0, suka, if suka { "Remove selected from Liked Songs" } else { "Save selected to Liked Songs" }, id("suka-pilihan"), move |a| {
            let l = a.pilihan_urut();
            a.suka_banyak(l, !suka)
        });
        x += 24.0;
        if punya {
            let r = kotak(x, cy - 17.0, 80.0, 34.0);
            let s = self.tekan(r, id("buang-pilihan"), "", |a| a.buang_banyak());
            self.k.bulat(r, 17.0, putih(0.1 + 0.1 * s));
            self.teks_tengah("Remove", gaya(14.0, 700), r, putih(1.0));
            x += 86.0
        }
        self.tombol_ikon(ikon::SILANG, x + 18.0, cy, 18.0, 17.0, putih(0.9), "Clear selection", |a| {
            a.lepas_pilihan();
        });
    }
    /// Garis tempat lagu yang diseret akan disisipkan.
    fn garis_sela(&mut self) {
        let Some(l) = &self.seret else { return };
        let (kx, ky) = self.kursor;
        let Some(s) = self.sela.last().filter(|s| s.q.isi(kx, ky)) else { return };
        if !l.putaran() || s.antre && !s.l.iter().any(|y| y.i == l.i) {
            return;
        }
        let y = s.y0 + s.di(ky) as f32 * s.tb;
        self.k.bulat(kotak(s.q.x + 8.0, y - 1.5, s.q.w - 16.0, 3.0), 1.5, hijau());
        self.k.bulat(kotak(s.q.x + 3.0, y - 5.0, 10.0, 10.0), 5.0, hijau())
    }
    fn hati(&mut self, x: f32, y: f32, u: f32, on: bool, tip: &str, i: u64, f: impl Fn(&mut App) + 'static) {
        let q = kotak(x - 20.0, y - 20.0, 40.0, 40.0);
        let s = self.tekan(q, i, tip, f);
        let z = self.gerakkan(id(("hati", i)), on as u8 as f32, 14.0);
        self.k.bulat(q, 20.0, putih(0.14 * s));
        // Membesar sebentar waktu baru disukai.
        let u = u * (1.0 + 0.28 * (z * (1.0 - z) * 4.0) * on as u8 as f32);
        if on {
            self.k.ikon(ikon::HATI, x, y, u, merah_muda())
        } else {
            self.k.ikon_isi(ikon::HATI, x, y, u, putih(0.7 + 0.3 * s), Some(1.9))
        }
    }
    pub fn sama(&self, x: &Item) -> bool {
        self.ada_lagu() && x.putaran() && if self.uri.is_empty() { x.n == self.d.title && x.a.split(", ").next() == self.d.artist.split(", ").next() } else { x.u == self.uri }
    }
    fn baris_lagu(&mut self, x: &Isi, q: Kotak, o: Baris) {
        let kunci = (&x.u, o.no, o.antre, x.i, q.x as i32);
        let i = id(("lagu", kunci));
        let (y, dari) = (x.clone(), o.dari.as_ref().map(|d| if d.0.n == d.1 { d.0.clone() } else { Rc::new(Item { n: d.1.clone(), ..(*d.0).clone() }) }));
        let antre = o.antre;
        let no = o.no;
        let k = self.catat_kena(q, i, "", Some(Rc::new(move |a: &mut App| {
            if let Some(n) = no {
                (a.st.baris, a.st.garis) = (Some(n - 1), false)
            }
            if no.is_none_or(|n| !a.klik_pilih(&y, n)) {
                a.putar(&y, i, antre, dari.clone())
            }
        })));
        let dipilih = no.is_some() && self.terpilih(x);
        let (y, (kx, ky)) = (x.clone(), self.kursor);
        self.kena[k].kanan = Some(Rc::new(move |a: &mut App| {
            let q = kotak(kx, ky, 0.0, 0.0);
            if dipilih && a.lkp.pilih.len() > 1 { a.menu_banyak(q) } else { a.menu_lagu(&y, antre, q, false, 0) }
        }));
        if x.lagu() || x.p.is_some() || antre {
            self.kena[k].seret = Some(x.clone())
        }
        let (it, ih, ic, ia, im) = (id(("titik", kunci)), id(("hati-b", kunci)), id(("cek-b", kunci)), id(("artis-b", kunci)), id(("album-b", kunci)));
        let buka = self.opsi.as_ref().is_some_and(|o| [it, ic, ia].contains(&o.pemilik));
        let ke = if ([i, it, ih, ic, ia, im].contains(&self.panas) && self.seret.is_none()) || buka { 1.0 } else { 0.0 };
        let s = self.gerakkan(i, ke, 18.0);
        if s > 0.0 || dipilih {
            self.k.bulat(kotak(q.x, q.y + 1.0, q.w, q.h - 2.0), 13.0, putih(0.1 * s + if dipilih { 0.17 } else { 0.0 }))
        }
        if let (true, Some(n)) = (self.fokus_id == i, no) {
            (self.st.baris, self.st.garis) = (Some(n - 1), true)
        }
        if self.fokus_id == i || self.st.garis && no.is_some() && no == self.st.baris.map(|b| b + 1) {
            self.k.bingkai(kotak(q.x, q.y + 1.0, q.w, q.h - 2.0), 13.0, putih(0.9), 2.0)
        }
        // Baris padat: satu baris saja, tanpa cover.
        let padat = q.h < 50.0;
        let r = self.rinci(x);
        let kini = self.sama(x);
        let a = if self.sibuk == Some(i) { 0.55 } else { 1.0 };
        let cy = q.y + q.h / 2.0;
        let mut kx = q.x + 8.0;
        if let Some(n) = o.no {
            if dipilih {
                self.k.ikon(ikon::CEK, kx + 14.0, cy, 21.0, putih(1.0))
            } else if s > 0.3 && self.lkp.pilih.is_empty() {
                self.k.ikon(ikon::PUTAR, kx + 15.0, cy, 17.0, putih(s))
            } else if kini && self.main {
                self.nada(kx + 7.0, cy + 6.0, 1.0)
            } else {
                self.k.tulis(&n.to_string(), gaya(14.5, 500).tengah(), kx - 3.0, cy - 9.5, 34.0, if kini { hijau() } else { redup() });
            }
            kx += 40.0
        }
        if padat && o.no.is_none() {
            if s > 0.0 {
                self.k.ikon(ikon::PUTAR, kx + 11.0, cy, 17.0, putih(s))
            } else if kini && self.main {
                self.nada(kx + 3.0, cy + 6.0, 1.0)
            }
            kx += 30.0
        }
        if !o.polos && !padat {
            let g = kotak(kx, cy - 22.0, 44.0, 44.0);
            self.gambar_a(&r.g, g, 8.0, a);
            if o.no.is_none() && s > 0.0 {
                self.k.bulat(g, 8.0, warna(0, 0, 0, 0.5 * s));
                self.k.ikon(ikon::PUTAR, g.x + 23.0, cy, 22.0, asli(s))
            }
            kx += 56.0
        }
        let sempit = q.w < 340.0;
        let kanan = q.kanan() - if sempit { 8.0 + 34.0 * s } else { 170.0 };
        let dalam = |z: f32| q.x + 8.0 + (q.w - 16.0) * z;
        let album = if o.kolom { dalam(if o.tgl { 0.46 } else { 0.56 }) } else if o.putar { kanan - 110.0 } else { kanan };
        let tw = album - kx - 14.0;
        let c = if kini { hijau() } else { putih(a) };
        // Padat: artisnya di kolom sendiri, di kanan judul.
        let (mut ax, ay, tw) = if padat {
            let jw = tw * 0.57;
            self.k.tulis(&x.n, gaya(14.5, 700), kx, cy - 10.0, jw - 14.0, c);
            (kx + jw, cy - 9.5, tw)
        } else {
            self.k.tulis(&x.n, gaya(15.0, 700), kx, cy - 19.5, tw, c);
            (kx, cy + 1.0, tw)
        };
        if r.e {
            // Tanda E (explicit).
            self.k.bulat(kotak(ax, ay + 2.5, 15.0, 15.0), 3.5, putih(0.62));
            self.k.tulis("E", gaya(10.0, 800).tengah(), ax - 1.0, ay + 3.5, 17.0, gelap());
            ax += 21.0
        }
        let art = if x.a.is_empty() { x.nama_jenis() } else { &x.a };
        if x.a.is_empty() {
            self.k.tulis(art, gaya(13.5, 500), ax, ay, tw - (ax - kx), putih(0.72 * a));
        } else {
            // Diklik: pilih mau ke artisnya atau ke albumnya.
            let y = x.clone();
            let l = self.k.lebar(art, gaya(13.5, 500)).min(tw - (ax - kx));
            let b = kotak(ax, ay - 1.0, l, 20.0);
            self.tautan(art, gaya(13.5, 500), (ax, ay, tw - (ax - kx)), putih(0.72 * a), ia, move |a| a.menu_asal(&y, b, ia));
            if let Some(e) = self.kena.last_mut().filter(|e| e.id == ia) {
                e.seret = Some(x.clone())
            }
        }
        if o.kolom {
            let m = if x.m.is_empty() { &r.m } else { &x.m };
            let y = x.clone();
            let ujung = if o.tgl { dalam(0.7) } else { kanan };
            self.tautan(m, gaya(13.5, 500), (album, cy - 9.0, ujung - album - 14.0), redup(), im, move |a| a.ke_album(&y));
            if o.tgl {
                self.k.tulis(&tanggal_pendek(&x.t), gaya(13.5, 500), ujung, cy - 9.0, kanan - ujung - 8.0, redup());
            }
        }
        if o.putar && r.n > 0 {
            self.k.tulis(&ringkas(r.n), gaya(13.5, 500).kanan(), album, cy - 9.0, kanan - album - 14.0, redup());
        }
        if !sempit {
            // Hati cuma penuh kalau lagunya memang ada di Liked Songs.
            let on = x.lagu() && self.disukai.contains(&x.u);
            let ada = self.bercentang(x);
            if o.tambah {
                let b = kotak(q.kanan() - 162.0, cy - 16.0, 58.0, 32.0);
                let y = x.clone();
                let s = self.tekan(b, ic, "", move |a| a.terima_saran(&y));
                self.k.bingkai(b, 16.0, putih(0.45 + 0.55 * s), 1.2);
                self.teks_tengah("Add", gaya(13.5, 700), b, putih(1.0))
            } else if x.lagu() && (ada || s > 0.05) {
                let y = x.clone();
                self.cek(q.kanan() - 148.0, cy, 17.0, ada, ic, move |a, q| a.menu_ceklis(vec![y.clone()], q, true, ic))
            }
            if x.lagu() && !o.tambah && (on || s > 0.05) {
                let u = x.u.clone();
                self.hati(q.kanan() - 116.0, cy, 18.0, on, if on { "Remove from Liked Songs" } else { "Save to Liked Songs" }, ih, move |a| a.sukai(&u))
            }
            if r.d > 0.0 {
                self.k.tulis(&menit(r.d), gaya(13.5, 500).kanan(), q.kanan() - 100.0, cy - 9.0, 50.0, redup());
            }
        }
        if s > 0.02 {
            let b = kotak(q.kanan() - 40.0, cy - 17.0, 34.0, 34.0);
            let y = x.clone();
            let t = self.tekan(b, it, "More options", move |a| a.menu_lagu(&y, antre, b, true, it));
            self.k.bulat(b, 17.0, putih(0.16 * t));
            self.k.ikon(ikon::TITIK, b.x + 17.0, cy, 20.0, putih(s))
        }
    }

    // ---------- kanan ----------
    fn panel_gambar(&mut self, q: Kotak, tebal: bool) {
        if tebal {
            self.k.bulat(q, 22.0, muka(30, 23, 38, 0.97));
            self.catat_kena(q, id("panel-alas"), "", None);
        }
        self.k.kaca(q, 22.0);
        self.batas = q;
        self.k.potong_mulai(kotak(q.x, q.y + 1.0, q.w, q.h - 2.0));
        if self.panel_antre {
            self.panel_antrean(q)
        } else {
            self.panel_lagu(q)
        }
        self.k.potong_usai();
        self.batas = kotak(0.0, 0.0, self.w, self.t);
        // Tab di atasnya.
        let b = kotak(q.x + 12.0, q.y + 12.0, 238.0, 38.0);
        self.catat_kena(b, id("tab-alas"), "", None);
        // Makin rapat begitu isinya lewat di belakangnya, supaya tulisannya tidak bertumpuk.
        let pekat = 0.66 + 0.31 * (self.gulir_mut(if self.panel_antre { 3 } else { 2 }).y / 60.0).clamp(0.0, 1.0);
        self.k.bulat(b, 19.0, muka(24, 18, 31, pekat));
        self.k.tepi(b, 19.0, 0.5);
        let kini = if !self.panel_antre { 0 } else if self.lkp.riwayat { 2 } else { 1 };
        for (i, (n, x, w)) in [("Now playing", 3.0, 104.0), ("Queue", 107.0, 63.0), ("Recent", 170.0, 65.0)].into_iter().enumerate() {
            let c = kotak(b.x + x, b.y + 3.0, w, 32.0);
            let s = self.tekan(c, id(("tab", n)), "", move |a| {
                a.lkp.riwayat = i == 2;
                a.gulir_antre = Gulir::default();
                a.atur_panel(true, i > 0)
            });
            self.k.bulat(c, 16.0, putih(if kini == i { 0.24 } else { 0.1 * s }));
            self.teks_tengah(n, gaya(13.5, 700), c, putih(1.0))
        }
        self.k.bulat(kotak(q.kanan() - 50.0, q.y + 12.0, 38.0, 38.0), 19.0, muka(24, 18, 31, pekat));
        self.tombol_ikon(ikon::SILANG, q.kanan() - 31.0, q.y + 31.0, 19.0, 18.0, putih(0.95), "Close panel", |a| {
            let n = a.panel_antre;
            a.atur_panel(false, n)
        });
        self.bilah(kotak(q.x, q.y + 56.0, q.w, q.h - 66.0), if self.panel_antre { 3 } else { 2 })
    }
    /// Kotak lirik di panel kanan. Gerakannya sama dengan layar lirik, hurufnya tetap kecil. Mengembalikan tepi bawahnya.
    fn cuplikan_gambar(&mut self, kx: f32, y: f32, kw: f32) -> f32 {
        let q = kotak(kx + 16.0, y + 41.0, kw - 32.0, 0.0);
        let g = gaya(18.5, 800).baris(3).tinggi(1.27);
        let ket = self.ket.clone();
        let ke = if ket.is_empty() { self.tinggi_cuplik } else { self.k.susun(&ket, g, q.w).h + 9.0 };
        let lain = std::mem::replace(&mut self.gerak, false);
        let b = kotak(kx, y, kw, 50.0 + self.gerakkan(id("tinggi-cuplik"), ke, 10.0));
        self.gerak_tinggi |= self.gerak;
        self.gerak = lain;
        if b.y > self.batas.bawah() || b.bawah() < self.batas.y {
            return b.bawah(); // sedang tergulir keluar panel
        }
        let s = self.tekan(b, id("plir"), "Open lyrics", |a| a.buka_lirik());
        self.k.kaca_kecil(b, 17.0, 0.05 * s);
        self.k.tulis("Lyrics", gaya(14.0, 700), kx + 16.0, y + 13.0, kw, putih(0.82));
        if !ket.is_empty() {
            self.k.tulis(&ket, g, q.x, q.y, q.w, putih(1.0));
            return b.bawah();
        }
        let n = self.lahir().elapsed().as_secs_f64() * 1000.0;
        let (p, geser) = (self.geser.unwrap_or_else(|| self.mentah()), self.geser.is_some());
        let mut l = std::mem::take(&mut self.lirik);
        self.k.potong_mulai(kotak(b.x + 1.0, y + 36.0, b.w - 2.0, b.h - 37.0));
        let (h, gerak) = l.cuplikan(&self.k, q, p, n, geser);
        self.k.potong_usai();
        self.gerak_tinggi |= h != self.tinggi_cuplik;
        self.gerak_cuplik = gerak;
        self.tinggi_cuplik = h;
        self.mengisi = self.main && l.terisi(p);
        self.lirik = l;
        b.bawah()
    }
    fn panel_lagu(&mut self, q: Kotak) {
        if !self.ada_lagu() {
            self.k.tulis("Nothing is playing yet. Pick a song or a mix to get started.", gaya(15.0, 500).baris(3).tengah(), q.x + 26.0, q.y + q.h * 0.38, q.w - 52.0, redup());
            return;
        }
        self.gerak |= self.gulir_lagu.langkah(self.dt);
        let mut y = q.y - self.gulir_lagu.y;
        let y0 = y;
        // Cover yang memudar ke bawah.
        let c = kotak(q.x, y, q.w, q.w * 1.02);
        self.cover_pudar(c, q);
        self.tekan(kotak(c.x, c.y + 56.0, c.w, c.h - 100.0), id("hcov"), "Open lyrics", |a| a.buka_lirik());
        y = c.bawah() - 44.0;
        let ada = self.uri.contains(":track:") && self.d.iklan == 0;
        self.k.tulis(&self.d.title, gaya(19.5, 800), q.x + 16.0, y, q.w - if ada { 68.0 } else { 32.0 }, putih(1.0));
        self.cek_kini(q.kanan() - 30.0, y + 14.0, id("cek-panel"));
        y += 27.0;
        let l = if self.info.artis.is_empty() || self.info.u != self.uri { vec![Rc::new(Item { n: self.d.artist.clone(), ..Default::default() })] } else { self.info.artis.clone() };
        let mut x = q.x + 16.0;
        for (i, a) in l.iter().enumerate() {
            let t = if i + 1 < l.len() { format!("{},", a.n) } else { a.n.clone() };
            let w = self.k.lebar(&t, gaya(14.5, 500));
            let b = kotak(x, y, w.min(q.kanan() - 16.0 - x), 20.0);
            if b.w < 14.0 {
                break;
            }
            let c = a.clone();
            let s = if a.u.is_empty() { 0.0 } else { self.tekan(b, id(("pa", i)), "", move |a| a.buka(&c)) };
            self.k.tulis(&t, gaya(14.5, 500), x, y, b.w, putih(0.84 + 0.16 * s));
            if s > 0.3 {
                self.k.bulat(kotak(x, y + 18.0, b.w, 1.0), 0.0, putih(0.8 * s))
            }
            x += w + 5.0
        }
        y += 34.0;
        let (kx, kw) = (q.x + 12.0, q.w - 24.0);
        // Cuplikan lirik.
        if self.d.iklan == 0 && !self.podcast() {
            let bawah = self.cuplikan_gambar(kx, y, kw);
            // Di bawah tab dan tidak di panel mengambang: boleh digambar sendiri.
            if self.ket.is_empty() && y > q.y + 60.0 && y < q.bawah() - 40.0 && self.w >= 1120.0 {
                self.petak = Some((q, kotak(kx, y, kw, bawah - y)))
            }
            y = bawah + 14.0
        }
        // Tentang artisnya.
        let inf = std::mem::take(&mut self.info);
        if let (Some(a), false) = (inf.artis.first(), inf.pendengar.is_empty()) {
            let g = gaya(14.0, 500).baris(3).tinggi(1.4);
            let t = if inf.cerita.is_empty() { 0.0 } else { self.k.susun(&inf.cerita, g, kw - 32.0).h + 8.0 };
            let b = kotak(kx, y, kw, 150.0 + 60.0 + t + 10.0);
            let c = Rc::new(Item { g: inf.foto.clone(), ..(**a).clone() });
            let s = self.tekan(b, id("part"), "", move |a| a.buka(&c));
            self.k.kaca_kecil(b, 17.0, 0.05 * s);
            if let Some((f, m)) = self.g.ambil(&inf.foto, true) {
                let fq = kotak(b.x + 1.0, b.y + 1.0, b.w - 2.0, 158.0);
                if let Some(p) = self.k.gradasi((0.0, fq.y + 80.0), (0.0, fq.bawah()), &[(0.0, putih(1.0)), (1.0, putih(0.0))]) {
                    // Wajah biasanya di atas, jadi potongannya digeser ke atas.
                    self.k.lapis(kotak(fq.x, fq.y, fq.w, fq.h + 40.0), 16.0, Some(&p), || self.k.potong(fq, || self.k.gambar(&f, kotak(fq.x, fq.y - fq.w * 0.12, fq.w, fq.w), 0.0, m)))
                }
            }
            self.k.bulat_gradasi(kotak(b.x + 1.0, b.y + 1.0, b.w - 2.0, 80.0), 16.0, (0.0, b.y), (0.0, b.y + 62.0), &[(0.0, warna(10, 7, 14, 0.62)), (1.0, warna(10, 7, 14, 0.0))]);
            self.k.tulis("About the artist", gaya(14.0, 700), kx + 16.0, y + 13.0, kw, asli(0.92));
            self.k.tulis(&a.n, gaya(17.0, 800), kx + 16.0, y + 158.0, kw - 32.0, putih(1.0));
            self.k.tulis(&inf.pendengar, gaya(14.0, 500), kx + 16.0, y + 182.0, kw - 32.0, putih(0.8));
            self.k.tulis(&inf.cerita, g, kx + 16.0, y + 208.0, kw - 32.0, putih(0.76));
            y = b.bawah() + 14.0
        }
        // Berikutnya.
        let l: Vec<Isi> = self.antrean.iter().take(3).cloned().collect();
        if !l.is_empty() {
            let b = kotak(kx, y, kw, 48.0 + l.len() as f32 * 54.0);
            self.k.kaca_kecil(b, 17.0, 0.0);
            self.k.tulis("Next in queue", gaya(14.0, 700), kx + 16.0, y + 13.0, kw, putih(0.82));
            let s = self.tekan(kotak(b.kanan() - 100.0, y + 8.0, 92.0, 28.0), id("buka-antre"), "", |a| a.atur_panel(true, true));
            self.k.tulis("Open queue", gaya(13.0, 700).kanan(), b.kanan() - 116.0, y + 14.0, 100.0, putih(0.7 + 0.3 * s));
            for (i, x) in l.iter().enumerate() {
                self.baris_lagu(x, kotak(kx + 4.0, y + 40.0 + i as f32 * 54.0, kw - 8.0, 54.0), Baris { antre: true, ..Default::default() })
            }
            y = b.bawah() + 14.0
        }
        if !inf.baris.is_empty() {
            let b = kotak(kx, y, kw, 48.0 + inf.baris.len() as f32 * 26.0);
            self.k.kaca_kecil(b, 17.0, 0.0);
            self.k.tulis(if self.podcast() { "About the episode" } else { "About the song" }, gaya(14.0, 700), kx + 16.0, y + 13.0, kw, putih(0.82));
            for (i, (n, v)) in inf.baris.iter().enumerate() {
                let by = y + 40.0 + i as f32 * 26.0;
                self.k.tulis(n, gaya(14.0, 500), kx + 16.0, by, 80.0, redup());
                let c = if i == 0 { inf.album.clone() } else { None };
                let s = c.map_or(0.0, |c| self.tekan(kotak(kx + 96.0, by - 3.0, kw - 112.0, 24.0), id("p-album"), "", move |a| a.buka(&c)));
                self.k.tulis(v, gaya(14.0, 700).kanan(), kx + 90.0, by, kw - 106.0, putih(1.0 - 0.0 * s));
                if s > 0.3 {
                    let w = self.k.lebar(v, gaya(14.0, 700)).min(kw - 106.0);
                    self.k.bulat(kotak(kx + kw - 16.0 - w, by + 18.0, w, 1.0), 0.0, putih(0.8 * s))
                }
            }
            y = b.bawah() + 14.0
        }
        if let (Some(a), false) = (inf.artis.first(), inf.mirip.is_empty()) {
            let b = kotak(kx, y, kw, 48.0 + inf.mirip.len() as f32 * 54.0);
            self.k.kaca_kecil(b, 17.0, 0.0);
            self.k.tulis(&format!("More like {}", a.n), gaya(14.0, 700), kx + 16.0, y + 13.0, kw - 32.0, putih(0.82));
            for (i, x) in inf.mirip.iter().enumerate() {
                let r = kotak(kx + 4.0, y + 40.0 + i as f32 * 54.0, kw - 8.0, 52.0);
                let c = x.clone();
                let s = self.tekan(r, id(("mirip", i)), "", move |a| a.buka(&c));
                self.k.bulat(r, 13.0, putih(0.1 * s));
                self.gambar_url(&x.g, kotak(r.x + 8.0, r.y + 4.0, 44.0, 44.0), 8.0);
                self.k.tulis(&x.n, gaya(15.0, 700), r.x + 64.0, r.y + 6.0, r.w - 74.0, putih(1.0));
                self.k.tulis("Playlist", gaya(13.5, 500), r.x + 64.0, r.y + 27.0, r.w - 74.0, redup());
            }
            y = b.bawah() + 14.0
        }
        self.info = inf;
        self.gulir_lagu.maks = y - y0 - q.h
    }
    /// Cover dengan perpindahan halus dari cover sebelumnya. `bulat` = sudut.
    fn cover_gambar(&mut self, q: Kotak, r: f32, a: f32) {
        let t = (self.cover_sejak.elapsed().as_secs_f32() / 0.3).min(1.0);
        if t < 1.0 {
            self.gerak = true
        } else {
            self.cover_lama = None
        }
        if let Some(b) = &self.cover_lama {
            self.k.gambar(b, q, r, a * if self.cover.is_some() { 1.0 } else { 1.0 - t })
        }
        if let Some(b) = &self.cover {
            self.k.gambar(b, q, r, a * t)
        }
    }
    fn cover_pudar(&mut self, c: Kotak, panel: Kotak) {
        if c.bawah() < panel.y {
            return;
        }
        let Some(p) = self.k.gradasi((0.0, c.y + c.h * 0.6), (0.0, c.bawah()), &[(0.0, putih(1.0)), (1.0, putih(0.0))]) else { return };
        let (b, l) = (self.cover.clone(), self.cover_lama.clone());
        let t = (self.cover_sejak.elapsed().as_secs_f32() / 0.3).min(1.0);
        self.gerak |= t < 1.0;
        let redup = if self.d.iklan > 0 { 0.4 } else { 1.0 };
        self.k.lapis(panel.dalam(1.0), 21.0, Some(&p), || {
            if let Some(b) = l.filter(|_| t < 1.0) {
                self.k.gambar(&b, c, 0.0, redup)
            }
            if let Some(b) = b {
                self.k.gambar(&b, c, 0.0, t * redup)
            }
        })
    }
    /// Lagu yang baru saja diputar, yang terakhir paling atas.
    fn panel_riwayat(&mut self, q: Kotak) {
        self.gerak |= self.gulir_antre.langkah(self.dt);
        let l: Vec<Isi> = self.riwayat().into_iter().filter(|x| x.putaran()).collect();
        if l.is_empty() {
            self.k.tulis("Songs you play will show up here.", gaya(15.0, 500).baris(2).tengah(), q.x + 26.0, q.y + q.h * 0.4, q.w - 52.0, redup());
            return;
        }
        let y = q.y + 64.0 - self.gulir_antre.y;
        self.k.tulis("Recently played", gaya(14.0, 700), q.x + 18.0, y + 4.0, q.w - 36.0, putih(0.84));
        for (i, x) in l.iter().enumerate() {
            let b = kotak(q.x + 8.0, y + 30.0 + i as f32 * 54.0, q.w - 16.0, 54.0);
            if b.bawah() > q.y && b.y < q.bawah() {
                self.baris_lagu(x, b, Baris::default())
            }
        }
        self.gulir_antre.maks = 64.0 + 44.0 + l.len() as f32 * 54.0 - q.h
    }
    fn panel_antrean(&mut self, q: Kotak) {
        if self.lkp.riwayat {
            return self.panel_riwayat(q);
        }
        if !self.ada_lagu() {
            self.k.tulis("Your queue is empty.", gaya(15.0, 500).tengah(), q.x + 26.0, q.y + q.h * 0.4, q.w - 52.0, redup());
            return;
        }
        self.gerak |= self.gulir_antre.langkah(self.dt);
        let mut y = q.y + 64.0 - self.gulir_antre.y;
        let y0 = y - 64.0;
        let (x, w) = (q.x + 8.0, q.w - 16.0);
        let kini = Rc::new(Item { u: self.uri.clone(), n: self.d.title.clone(), a: self.d.artist.clone(), ..Default::default() });
        let (a, b): (Vec<Isi>, Vec<Isi>) = self.antrean.iter().cloned().partition(|x| x.q);
        let dari = if self.dari.is_empty() { "Next up".to_string() } else { format!("Next from: {}", self.dari) };
        for (n, (j, l)) in [("Now playing".to_string(), vec![kini]), ("Next in queue".into(), a), (dari, b.into_iter().take(40).collect())].into_iter().enumerate() {
            if l.is_empty() || n == 0 && self.uri.is_empty() {
                continue;
            }
            let g = gaya(14.0, 700);
            match self.asal().filter(|_| n == 2) {
                // Klik nama playlistnya untuk membukanya.
                Some(p) => {
                    let l = self.k.tulis("Next from: ", g, x + 10.0, y + 4.0, w, putih(0.84)).0 + 5.0;
                    self.tautan(&p.n.clone(), g, (x + 10.0 + l, y + 4.0, w - 20.0 - l), putih(0.84), id("asal"), move |a| a.buka(&p));
                }
                None => drop(self.k.tulis(&j, g, x + 10.0, y + 4.0, w - 20.0, putih(0.84))),
            }
            if n == 1 && !crate::soloist::nyala() {
                let t = "Clear queue";
                let l = self.k.lebar(t, gaya(13.0, 700));
                self.tautan(t, gaya(13.0, 700), (x + w - 12.0 - l, y + 4.5, l + 2.0), putih(0.7), id("bersihkan"), |a| {
                    a.buka_dialog("Clear your queue?", "", Bentuk::Tanya("Songs you added will be removed. The playlist you're playing continues.".into(), "Clear"), |a, _| a.bersihkan_antre())
                });
            }
            y += 30.0;
            if n > 0 {
                self.sela.push(crate::fitur::Sela { q: kotak(x, y - 14.0, w, l.len() as f32 * 54.0 + 28.0).iris(q), y0: y, tb: 54.0, l: Rc::new(l.clone()), antre: true });
            }
            for x2 in &l {
                let b = kotak(x, y, w, 54.0);
                if b.bawah() > q.y && b.y < q.bawah() {
                    self.baris_lagu(x2, b, Baris { antre: n > 0, ..Default::default() })
                }
                y += 54.0
            }
            if n > 0 {
                self.garis_sela()
            }
            y += 14.0
        }
        self.gulir_antre.maks = y - y0 - q.h
    }

    // ---------- bar tombol ----------
    fn waktu(&mut self, q: Kotak, a: f32) {
        // Garis waktu: digeser atau diklik untuk lompat.
        let p = self.posisi();
        let g = gaya(13.0, 700);
        let cy = q.y + q.h / 2.0;
        self.k.tulis(&menit(p), g.kanan(), q.x, cy - 8.5, 46.0, putih(0.82 * a));
        self.k.tulis(&format!("-{}", menit(self.len - p)), g, q.kanan() - 46.0, cy - 8.5, 60.0, putih(0.82 * a));
        let b = kotak(q.x + 56.0, cy - 12.0, q.w - 112.0, 24.0);
        let i = id("waktu");
        let k = self.catat_kena(b, i, "", None);
        if self.d.iklan == 0 {
            self.kena[k].tarik = Some(Tarik::Waktu)
        }
        let t = self.tarik == Some(Tarik::Waktu);
        let s = if self.d.iklan > 0 { 0.0 } else { self.sorot(i).max(t as u8 as f32) };
        let z = if self.len > 0.0 { (p / self.len) as f32 } else { 0.0 };
        self.k.bulat(kotak(b.x, cy - 2.5, b.w, 5.0), 2.5, putih(0.27 * a));
        self.k.bulat(kotak(b.x, cy - 2.5, (b.w * z).max(5.0), 5.0), 2.5, putih(a * if self.d.iklan > 0 { 0.6 } else { 1.0 }));
        if self.d.iklan == 0 {
            let r = 5.0 + 2.0 * s;
            self.k.bulat(kotak(b.x + b.w * z - r, cy - r, r * 2.0, r * 2.0), r, putih(a))
        }
    }
    fn tombol_main(&mut self, x: f32, y: f32, r: f32) {
        let q = kotak(x - r, y - r, r * 2.0, r * 2.0);
        let s = self.tekan(q, id("Play"), if self.main { "Pause" } else { "Play" }, |a| a.suruh("toggle"));
        self.k.bulat(q.dalam(-1.0 * s), r + 1.0, putih(1.0));
        self.k.ikon(if self.main { ikon::JEDA } else { ikon::PUTAR }, x + if self.main { 0.0 } else { 1.0 }, y, r * 1.15, gelap())
    }
    /// Judul dan artis lagu yang jalan. Judulnya membuka album; artisnya membuka pilihan artis atau album.
    fn nama_kini(&mut self, j: (&str, Gaya, f32, f32), a: (&str, Gaya, f32, f32), x: f32, w: f32) {
        let bisa = !self.uri.is_empty() && self.d.iklan == 0;
        let (ij, ia) = (id("judul-kini"), id("artis-kini"));
        let (mut sj, mut sa) = (0.0, 0.0);
        if bisa {
            sj = self.tekan(kotak(x, j.2 - 1.0, j.3, 22.0), ij, "", |a| {
                let x = a.lagu_kini();
                a.ke_album(&x)
            });
            if self.uri.contains(":track:") {
                // Lagu yang jalan bisa diseret ke playlist di kiri.
                let l = self.lagu_kini();
                if let Some(e) = self.kena.last_mut() {
                    e.seret = Some(l)
                }
            }
            let b = kotak(x, a.2, a.3, 20.0);
            sa = self.tekan(b, ia, "", move |a| {
                let x = a.lagu_kini();
                a.menu_asal(&x, b, ia)
            })
        }
        self.jalan(j.0, j.1, kotak(x, j.2, w, j.1.u * 1.42), putih(1.0));
        self.jalan(a.0, a.1, kotak(x, a.2, w, a.1.u * 1.45), putih(0.78 + 0.22 * sa));
        for (t, s) in [(j, sj), (a, sa)] {
            if s > 0.3 && t.3 < w {
                self.k.bulat(kotak(x, t.2 + t.1.u * 1.26, t.3, 1.0), 0.0, putih(0.85 * s))
            }
        }
    }
    fn cek_kini(&mut self, x: f32, y: f32, i: u64) {
        if self.uri.contains(":track:") && self.d.iklan == 0 {
            let on = self.lkp.ada.contains(&self.uri);
            self.cek(x, y, 19.0, on, i, move |a, q| a.ceklis_kini(q, i))
        }
    }
    fn hati_kini(&mut self, x: f32, y: f32) {
        if self.uri.is_empty() || self.d.iklan > 0 || !self.uri.contains(":track:") {
            return;
        }
        let u = self.uri.clone();
        let on = self.hati;
        self.hati(x, y, 22.0, on, if on { "Remove from Liked Songs" } else { "Save to Liked Songs" }, id("suka"), move |a| a.sukai(&u))
    }
    fn bar(&mut self, q: Kotak, sebagian: bool) {
        self.catat_kena(q, id("bar-alas"), "", None);
        if sebagian { self.k.kaca_dalam(q, 22.0) } else { self.k.kaca(q, 22.0) }
        self.nada_gambar(q);
        let ada = self.ada_lagu();
        let tengah = (q.w * 0.4).max(240.0);
        let kiri = (q.w - tengah) / 2.0;
        let cy = q.y + q.h / 2.0;
        // Kiri: lagu.
        if ada {
            let c = kotak(q.x + 11.0, cy - 31.0, 62.0, 62.0);
            self.tekan(c, id("tmb"), "Open lyrics", |a| a.buka_lirik());
            if self.uri.contains(":track:") {
                let l = self.lagu_kini();
                if let Some(e) = self.kena.last_mut() {
                    e.seret = Some(l)
                }
            }
            self.k.bulat(c, 13.0, putih(0.08));
            let t = (self.cover_sejak.elapsed().as_secs_f32() / 0.3).min(1.0);
            if let Some(b) = &self.cover_mini {
                self.k.gambar(b, c, 13.0, t * if self.d.iklan > 0 { 0.4 } else { 1.0 })
            }
            // Bar sempit: hati disembunyikan supaya judul terbaca; Liked Songs tetap ada di daftar tanda centang.
            let sempit = kiri < 300.0;
            let geser = if sempit { 36.0 } else { 0.0 };
            let w = kiri - 62.0 - 24.0 - 98.0 + geser;
            let iklan = self.d.iklan > 0;
            let j = if iklan { "Advertisement".to_string() } else { self.d.title.clone() };
            let a = if iklan { self.ket.clone() } else if self.podcast() { "Podcast".into() } else { self.d.artist.clone() };
            let (w1, w2) = (self.k.lebar(&j, gaya(15.5, 700)).min(w), self.k.lebar(&a, gaya(13.5, 500)).min(w));
            let x = c.kanan() + 13.0;
            self.nama_kini((&j, gaya(15.5, 700), cy - 21.0, w1), (&a, gaya(13.5, 500), cy + 2.0, w2), x, w);
            if !sempit {
                self.hati_kini(x + w1.max(w2) + 26.0, cy)
            }
            self.cek_kini(x + w1.max(w2) + 62.0 - geser, cy, id("Add to playlist"))
        }
        // Tengah: tombol dan garis waktu.
        let cx = q.x + q.w / 2.0;
        let (ty, hidup) = (q.y + 28.0, if ada && self.d.iklan == 0 { 1.0 } else { 0.35 });
        let (acak, ulang) = (self.d.acak, self.d.ulang);
        self.tombol_ikon(ikon::ACAK, cx - 96.0, ty, 19.0, 20.0, if acak { hijau() } else { putih(0.85) }, if acak { "Disable shuffle" } else { "Enable shuffle" }, move |a| a.suruh(if acak { "acak 0" } else { "acak 1" }));
        self.tombol_ikon(ikon::PREV, cx - 49.0, ty, 19.0, 23.0, putih(hidup), "Previous", |a| a.ganti("prev"));
        self.tombol_main(cx, ty, 20.0);
        self.tombol_ikon(ikon::NEXT, cx + 49.0, ty, 19.0, 23.0, putih(hidup), "Next", |a| a.ganti("next"));
        self.tombol_ikon(ikon::ULANG, cx + 96.0, ty, 19.0, 20.0, if ulang > 0 { hijau() } else { putih(0.85) }, ["Enable repeat", "Enable repeat one", "Disable repeat"][ulang.min(2) as usize], move |a| a.suruh(["ulang 1", "ulang 2", "ulang 0"][ulang.min(2) as usize]));
        if ulang == 2 {
            self.k.bulat(kotak(cx + 101.0, ty - 13.0, 12.0, 12.0), 6.0, hijau());
            self.k.tulis("1", gaya(9.5, 800).tengah(), cx + 101.0, ty - 13.5, 12.0, gelap());
        }
        if ada && self.len > 0.0 {
            self.waktu(kotak(q.x + kiri, q.y + 53.0, tengah, 24.0), 1.0)
        }
        // Kanan.
        let mut x = q.kanan() - 32.0;
        let i = id("More");
        let b = kotak(x - 19.0, cy - 19.0, 38.0, 38.0);
        self.tombol_ikon(ikon::TITIK, x, cy, 19.0, 21.0, putih(0.9), "More", move |a| a.menu_lain(b, i));
        x -= 40.0;
        if self.w > 940.0 {
            self.tombol_ikon(ikon::PENUH, x, cy, 19.0, 20.0, putih(0.9), "Full screen", |a| a.layar_penuh());
            x -= 30.0;
            let l = if self.w < 1080.0 { 54.0 } else { 88.0 };
            let b = kotak(x - l, cy - 12.0, l, 24.0);
            let i = id("volume");
            let k = self.catat_kena(b, i, "", None);
            self.kena[k].tarik = Some(Tarik::Volume);
            let s = self.sorot(i).max((self.tarik == Some(Tarik::Volume)) as u8 as f32);
            self.k.bulat(kotak(b.x, cy - 2.0, b.w, 4.0), 2.0, putih(0.27));
            self.k.bulat(kotak(b.x, cy - 2.0, (b.w * self.volume).max(4.0), 4.0), 2.0, putih(1.0));
            let r = 4.5 + 2.0 * s;
            self.k.bulat(kotak(b.x + b.w * self.volume - r, cy - r, r * 2.0, r * 2.0), r, putih(1.0));
            x = b.x - 18.0;
            let bisu = self.volume < 0.005;
            self.tombol_ikon(ikon::VOLUME, x, cy, 17.0, 21.0, putih(if bisu { 0.4 } else { 0.9 }), if bisu { "Unmute" } else { "Mute" }, |a| a.bisukan());
            x -= 38.0
        }
        let i = id("Connect to a device");
        let b = kotak(x - 19.0, cy - 19.0, 38.0, 38.0);
        self.tombol_ikon(ikon::ALAT, x, cy, 19.0, 20.0, putih(0.9), "Connect to a device", move |a| a.menu_alat(b, i));
        let (p, n) = (self.panel, self.panel_antre);
        self.tombol_ikon(ikon::ANTRE, x - 40.0, cy, 19.0, 20.0, if p && n { hijau() } else { putih(0.9) }, "Queue", move |a| {
            a.lkp.riwayat = false;
            a.atur_panel(!(p && n), true)
        });
        self.tombol_ikon(ikon::PANEL, x - 80.0, cy, 19.0, 20.0, if p && !n { hijau() } else { putih(0.9) }, "Now playing view", move |a| a.atur_panel(!(p && !n), false));
        self.tombol_ikon(ikon::LIRIK, x - 120.0, cy, 19.0, 20.0, putih(if ada { 0.9 } else { 0.35 }), "Lyrics", |a| a.buka_lirik());
    }
    /// Teks yang tidak muat bergeser dari kanan ke kiri, berhenti sebentar, lalu mengulang.
    fn jalan(&mut self, t: &str, g: Gaya, q: Kotak, c: Warna) {
        let w = self.k.lebar(t, g);
        if w <= q.w || self.st.tenang {
            self.k.tulis(t, g, q.x, q.y, q.w, c);
            return;
        }
        let i = id(("jalan", t));
        let n = self.ke;
        // Yang diingat kapan mulai bergesernya, jadi lajunya tetap berapa pun jumlah gambarnya.
        let kini = self.lahir().elapsed().as_secs_f32();
        let e = self.naik.entry(i).or_insert((kini + 2.2, n));
        e.1 = n;
        let (jauh, v) = (w + 48.0, 42.0);
        if (kini - e.0) * v > jauh {
            e.0 = kini + 9.0
        }
        let x = ((kini - e.0) * v).max(0.0);
        if x > 0.0 {
            if self.rumah {
                self.judul_jalan.push((t.into(), g, q, c))
            } else {
                self.gerak = true
            }
        }
        let d = kotak(q.x - 8.0, q.y - 2.0, q.w + 8.0, q.h + 4.0);
        let Some(p) = self.k.gradasi((d.x, 0.0), (d.kanan(), 0.0), &[(0.0, putih(0.0)), (8.0 / d.w, putih(1.0)), (1.0 - 20.0 / d.w, putih(1.0)), (1.0, putih(0.0))]) else { return };
        self.k.lapis(d, 0.0, Some(&p), || {
            self.k.tulis(t, g, q.x - x, q.y, f32::INFINITY, c);
            if x > 0.0 {
                self.k.tulis(t, g, q.x - x + jauh, q.y, f32::INFINITY, c);
            }
        })
    }

    // ---------- layar lirik ----------
    pub fn diam(&self) -> bool {
        !self.rumah && self.wara.elapsed().as_millis() > 3500 && self.tarik.is_none() && self.opsi.is_none()
    }
    fn layar_lirik(&mut self, a: f32) {
        let (w, h) = (self.w, self.t);
        let v = if self.letak == Letak::Kiri && w < h * 1.15 { Letak::Tengah } else { self.letak }; // jendela sempit: tata letak kiri tidak muat
        let (s, cx, cy) = match v {
            Letak::Tengah => ((w * 0.72).min(h * 0.46), w / 2.0, h * 0.07 + (w * 0.72).min(h * 0.46) / 2.0),
            Letak::Kiri => ((w * 0.37).min(h * 0.6), w * 0.07 + (w * 0.37).min(h * 0.6) / 2.0, h * 0.46),
            Letak::Cover => ((w * 0.8).min(h * 0.66), w / 2.0, h * 0.46),
            Letak::Lirik => ((w * 0.72).min(h * 0.46), w / 2.0, h * 0.3),
        };
        let (s2, x2, y2) = (self.gerakkan(id("cs"), s, 8.0), self.gerakkan(id("cx"), cx, 8.0), self.gerakkan(id("cy"), cy, 8.0));
        let tampak = self.gerakkan(id("ca"), (v != Letak::Lirik) as u8 as f32, 9.0) * a;
        if tampak > 0.01 {
            let c = kotak(x2 - s2 / 2.0, y2 - s2 / 2.0, s2, s2);
            self.k.bayang(c, s2 * 0.055, s2 * 0.09, 0.4 * tampak);
            self.k.bulat(c, s2 * 0.055, putih(0.1 * tampak));
            self.cover_gambar(c, s2 * 0.055, tampak * if self.d.iklan > 0 { 0.4 } else { 1.0 });
            self.k.bingkai(c, s2 * 0.055, putih(0.14 * tampak), 1.0)
        }
        if self.rumah {
            return;
        }
        let q = match v {
            Letak::Kiri => kotak(w * 0.12 + s, 0.0, w * 0.83 - s, h),
            Letak::Lirik => kotak(w * 0.11, h * 0.08, w * 0.78, h * 0.89 - 116.0),
            _ => {
                let y = h * 0.07 + s + h * 0.035;
                kotak(w * 0.11, y, w * 0.78, h - y - 116.0 - h * 0.024)
            }
        };
        let akhir = if self.d.artist.is_empty() { self.d.title.clone() } else { format!("{} · {}", self.d.title, self.d.artist) };
        let n = self.lahir().elapsed().as_secs_f64() * 1000.0;
        let p = self.geser.unwrap_or_else(|| self.mentah());
        let geser = self.geser.is_some() || self.st.tenang;
        let mut l = std::mem::take(&mut self.lirik);
        l.bar = self.naik.get(&id("bar-l")).map_or(1.0, |x| x.0);
        self.gerak |= l.gambar(&self.k, q, (w, h), v, p, n, &akhir, geser);
        self.gerak |= self.main && l.terisi(p);
        let (kena, bebas) = (std::mem::take(&mut l.kena), l.bebas.is_some());
        self.lirik = l;
        for (i, (b, t)) in kena.into_iter().enumerate() {
            // Klik satu baris: lagunya lompat ke sana.
            self.catat_kena(b, id(("baris-lirik", i)), "", Some(Rc::new(move |a: &mut App| {
                a.lirik.bebas = None;
                a.ke_waktu(t)
            })));
        }
        if bebas {
            let g = gaya(14.5, 700);
            let b = kotak(q.x, h - 170.0, self.k.lebar("Follow lyrics", g) + 36.0, 38.0);
            let s = self.tekan(b, id("ikuti-lirik"), "", |a| a.lirik.bebas = None);
            self.k.bayang(b, 19.0, 10.0, 0.3);
            self.k.bulat(b, 19.0, putih(0.92 + 0.08 * s));
            self.teks_tengah("Follow lyrics", g, b, gelap())
        }
        // Bar mengambang, hilang sendiri kalau kursornya diam.
        let di = self.diam();
        let t = self.gerakkan(id("bar-l"), !di as u8 as f32, 9.0);
        if t < 0.02 {
            return;
        }
        let bw = 780.0f32.min(w * 0.94);
        let b = kotak((w - bw) / 2.0, h - 116.0 + 24.0 * (1.0 - t), bw, 100.0);
        self.catat_kena(b, id("bar-alas"), "", None);
        self.k.bulat(b, 34.0, warna(15, 11, 20, 0.34 * t));
        self.k.bulat_gradasi(b, 34.0, (b.x, b.y), (b.x + b.w * 0.2, b.bawah()), &[(0.0, putih(0.2 * t)), (1.0, putih(0.07 * t))]);
        self.k.tepi(b, 34.0, t);
        if t < 0.6 {
            return;
        }
        let ty = b.y + 36.0;
        let info = [self.d.artist.clone(), self.ket.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
        let tw = b.w / 2.0 - 28.0 - 176.0;
        let j = self.d.title.clone();
        let (w1, w2) = (self.k.lebar(&j, gaya(18.0, 700)).min(tw), self.k.lebar(&info, gaya(14.5, 500)).min(tw));
        self.nama_kini((&j, gaya(18.0, 700), ty - 23.0, w1), (&info, gaya(14.5, 500), ty + 2.0, w2), b.x + 28.0, tw);
        let cx = b.x + b.w / 2.0;
        self.cek_kini(cx - 154.0, ty, id("Add to playlist"));
        self.hati_kini(cx - 118.0, ty);
        let hidup = if self.d.iklan == 0 { 1.0 } else { 0.35 };
        self.tombol_ikon(ikon::PREV, cx - 58.0, ty, 24.0, 27.0, putih(hidup), "Previous", |a| a.ganti("prev"));
        self.tombol_main(cx, ty, 24.0);
        self.tombol_ikon(ikon::NEXT, cx + 58.0, ty, 24.0, 27.0, putih(hidup), "Next", |a| a.ganti("next"));
        self.tombol_ikon(ikon::RUMAH, b.kanan() - 86.0, ty, 23.0, 25.0, putih(1.0), "Back to Home", |a| a.rumah = true);
        let i = id("More options");
        let m = kotak(b.kanan() - 56.0, ty - 22.0, 44.0, 44.0);
        self.tombol_ikon(ikon::TITIK, b.kanan() - 36.0, ty, 23.0, 24.0, putih(1.0), "More options", move |a| a.menu_lain(m, i));
        if self.len > 0.0 {
            self.waktu(kotak(b.x + 14.0, b.y + 67.0, b.w - 28.0, 24.0), 1.0)
        }
    }
    fn lahir(&self) -> Instant {
        static L: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *L.get_or_init(Instant::now)
    }

    // ---------- lapisan paling atas ----------
    fn tombol_jendela(&mut self) {
        if self.penuh || self.diam() {
            return;
        }
        for (i, (n, c)) in [("Minimize", "kecil"), (if self.besar { "Restore" } else { "Maximize" }, "besar"), ("Close", "tutup")].into_iter().enumerate() {
            // Sejajar dengan foto profil. Daerah kliknya penuh sampai tepi layar, sorotnya bulat.
            let (x, y) = (self.w - 116.0 + i as f32 * 42.0, ATAS / 2.0);
            let q = kotak(x - 21.0, 0.0, if i == 2 { 53.0 } else { 42.0 }, ATAS);
            let s = self.tekan(q, id(("jdl", i)), n, move |_| jendela::tombol(c));
            self.k.bulat(kotak(x - 18.0, y - 18.0, 36.0, 36.0), 18.0, if i == 2 { warna(211, 48, 58, s) } else { putih(0.14 * s) });
            let c = putih(0.85 + 0.15 * s);
            match i {
                0 => self.k.garis((x - 5.5, y), (x + 5.5, y), c, 1.3),
                1 if self.besar => {
                    // Kotak belakang hanya tampak di atas dan di kanan kotak depan.
                    let blk = kotak(x - 2.5, y - 5.5, 8.0, 8.0);
                    self.k.potong(kotak(x - 4.0, y - 7.0, 12.0, 3.2), || self.k.bingkai(blk, 2.0, c, 1.3));
                    self.k.potong(kotak(x + 3.8, y - 3.8, 4.0, 8.0), || self.k.bingkai(blk, 2.0, c, 1.3));
                    self.k.bingkai(kotak(x - 5.5, y - 2.5, 8.0, 8.0), 2.0, c, 1.3)
                }
                1 => self.k.bingkai(kotak(x - 5.5, y - 5.5, 11.0, 11.0), 2.4, c, 1.3),
                _ => {
                    self.k.garis((x - 5.0, y - 5.0), (x + 5.0, y + 5.0), c, 1.3);
                    self.k.garis((x + 5.0, y - 5.0), (x - 5.0, y + 5.0), c, 1.3)
                }
            }
        }
    }
    /// Kotak kecil berikon kaca pembesar.
    pub fn kotak_cari(&mut self, c: Kotak, f: Fokus, kosong: &str) {
        self.catat_kena(c, isian_id(f), "", Some(Rc::new(|_| {})));
        self.k.bulat(c, c.h / 2.0, putih(0.11));
        self.k.bingkai(c, c.h / 2.0, putih(if self.fokus == f { 0.55 } else { 0.2 }), 1.0);
        self.isian(kotak(c.x + 36.0, c.y, (c.w - 52.0).max(1.0), c.h), f, kosong, 14.0);
        self.k.ikon(ikon::CARI, c.x + 19.0, c.y + c.h / 2.0, 17.0, putih(0.9))
    }
    /// Yang terakhir dicari, muncul waktu kotak carinya diklik dan masih kosong.
    fn baru_dicari_gambar(&mut self) {
        if self.fokus != Fokus::Cari || !self.cari.t.is_empty() || !self.rumah || self.d.putus || self.opsi.is_some() || self.dialog.is_some() {
            return;
        }
        let l = self.baru_dicari();
        let Some(c) = self.kena.iter().find(|e| e.id == id("cari")).map(|e| e.q).filter(|_| !l.is_empty()) else { return };
        let q = kotak(c.x, c.bawah() + 8.0, c.w, 44.0 + l.len() as f32 * 54.0 + 52.0);
        let q = kotak(q.x, q.y, q.w, q.h.min(self.t - q.y - 12.0));
        self.catat_kena(q, id("baru-dicari"), "", None);
        self.k.bayang(q, 20.0, 20.0, 0.42);
        self.k.bulat(q, 20.0, muka(36, 29, 45, 0.985));
        self.k.tepi(q, 20.0, 1.0);
        self.batas = q;
        self.k.potong_mulai(q.dalam(1.0));
        self.k.tulis("Recent searches", gaya(14.0, 700), q.x + 18.0, q.y + 15.0, q.w - 36.0, putih(0.84));
        for (i, x) in l.iter().enumerate() {
            let b = kotak(q.x + 8.0, q.y + 42.0 + i as f32 * 54.0, q.w - 16.0, 54.0);
            let ni = id(("baru-cari", i));
            let y = x.clone();
            let s = self.tekan(b, ni, "", move |a| {
                a.fokus = Fokus::Tidak;
                a.catat_cari(&y);
                if y.putaran() { a.putar(&y, ni, false, None) } else { a.buka(&y) }
            });
            self.k.bulat(b, 13.0, putih(0.1 * s));
            let r = self.rinci(x);
            self.gambar_url(&r.g, kotak(b.x + 8.0, b.y + 5.0, 44.0, 44.0), if x.j() == "artist" { 22.0 } else { 8.0 });
            self.k.tulis(&x.n, gaya(15.0, 700), b.x + 64.0, b.y + 8.0, b.w - 76.0, putih(1.0));
            let t = if x.a.is_empty() || x.j() == "artist" { x.nama_jenis().to_string() } else { format!("{} • {}", x.nama_jenis(), x.a) };
            self.k.tulis(&t, gaya(13.5, 500), b.x + 64.0, b.y + 28.0, b.w - 76.0, redup());
        }
        self.tautan("Clear recent searches", gaya(13.5, 700), (q.x + 18.0, q.y + 58.0 + l.len() as f32 * 54.0, q.w), putih(0.76), id("hapus-dicari"), |a| {
            a.setelan["dicari"] = serde_json::Value::Null;
            a.simpan_setelan()
        });
        self.k.potong_usai();
        self.batas = kotak(0.0, 0.0, self.w, self.t)
    }
    fn lapisan_atas(&mut self) {
        self.baru_dicari_gambar();
        if let Some(mut o) = self.opsi.take() {
            self.opsi_gambar(&mut o);
            self.opsi = Some(o)
        }
        // Lagu yang sedang diseret.
        if let Some(x) = self.seret.clone() {
            let (kx, ky) = self.kursor;
            let t = if x.a.is_empty() { x.n.clone() } else { format!("{} • {}", x.n, x.a) };
            let w = self.k.lebar(&t, gaya(14.0, 700)).min(280.0);
            let q = kotak(kx + 12.0, ky + 10.0, w + 28.0, 34.0);
            self.k.bayang(q, 17.0, 10.0, 0.35);
            self.k.bulat(q, 17.0, muka(46, 38, 57, 0.97));
            self.k.tepi(q, 17.0, 0.8);
            self.k.tulis(&t, gaya(14.0, 700), q.x + 14.0, q.y + 8.0, w, putih(1.0));
        }
        if let Some((t, f, s)) = self.kabar.clone() {
            if Instant::now() > s {
                self.kabar = None
            } else {
                let a = landai((s - Instant::now()).as_secs_f32() / 0.25);
                let g = gaya(15.0, 700);
                let u = if f.is_some() { 74.0 } else { 0.0 };
                let w = self.k.lebar(&t, g).min(self.w * 0.8);
                let naik = if self.lkp.pilih.is_empty() || !self.rumah { 74.0 } else { 142.0 };
                // Daftar centang sedang terbuka: di atas saja, supaya pilihannya tidak tertutup.
                let y = if self.opsi.as_ref().is_some_and(|o| !o.ceklis.is_empty()) { 74.0 } else { self.t - BAR - naik };
                let q = kotak((self.w - w - 40.0 - u) / 2.0, y, w + 40.0 + u, 46.0);
                self.k.bayang(q, 23.0, 14.0, 0.3 * a);
                self.k.bulat(q, 23.0, putih(a * 0.95));
                self.k.tulis(&t, g, q.x + 20.0, q.y + 13.0, w, Warna { a, ..gelap() });
                if let Some(f) = f {
                    let b = kotak(q.kanan() - 80.0, q.y + 5.0, 72.0, 36.0);
                    let s = self.tekan(b, id("Undo"), "", move |a| f(a));
                    self.k.bulat(b, 18.0, Warna { a: 0.12 * s, ..gelap() });
                    self.teks_tengah("Undo", gaya(15.0, 800), b, Warna { a, ..gelap() })
                }
            }
        }
        if self.dialog.is_some() {
            self.dialog_gambar()
        } else {
            self.tip()
        }
    }
    fn opsi_gambar(&mut self, o: &mut Opsi) {
        o.muncul += (1.0 - o.muncul) * (1.0 - (-self.dt * 20.0).exp());
        if o.muncul < 0.99 {
            self.gerak = true
        } else {
            o.muncul = 1.0
        }
        let a = o.muncul;
        let kepala = if o.orang { 78.0 } else if o.cari { 50.0 } else { 0.0 };
        let tb = |p: &Pilih| if p.judul { 32.0 } else { 42.0 };
        let isi: f32 = o.isi.iter().map(tb).sum::<f32>() + 14.0 + kepala;
        let w = o.isi.iter().map(|p| self.k.lebar(&p.t, gaya(15.0, 500)) + 62.0 + if p.x.is_some() { 38.0 } else { 0.0 } + if p.centang.is_some() { 24.0 } else { 0.0 }).fold(if o.orang || !o.ceklis.is_empty() { 280.0 } else { 224.0f32 }, f32::max).min(340.0);
        let h = isi.min(440.0).min(self.t * 0.72);
        o.g.maks = isi - h;
        self.gerak |= o.g.langkah(self.dt);
        let x = (if o.kanan { o.x - w } else { o.x }).clamp(8.0, (self.w - w - 8.0).max(8.0));
        let y = if o.y + h + 12.0 > self.t { (o.y - o.tt - h - 6.0).max(8.0) } else { o.y + 6.0 } + (1.0 - a) * 8.0;
        let q = kotak(x, y, w, h);
        let al = self.catat_kena(q, id("opsi"), "", None);
        self.k.bayang(q, 20.0, 20.0, 0.42 * a);
        self.k.bulat(q, 20.0, muka(36, 29, 45, 0.985 * a));
        self.k.bulat_gradasi(q, 20.0, (q.x, q.y), (q.x + 60.0, q.y + 160.0), &[(0.0, putih(0.09 * a)), (1.0, putih(0.0))]);
        self.k.tepi(q, 20.0, a);
        let _ = al;
        self.batas = q;
        self.k.potong_mulai(q.dalam(1.0));
        let mut by = q.y + 7.0 - o.g.y;
        if let (true, Some(p)) = (o.orang, self.orang.clone()) {
            self.wajah(&p, kotak(q.x + 17.0, by + 9.0, 48.0, 48.0));
            self.k.tulis(&p.n, gaya(17.0, 800), q.x + 78.0, by + 12.0, w - 92.0, putih(a));
            self.k.tulis(if p.premium { "Spotify Premium" } else { "Spotify Free" }, gaya(13.5, 500), q.x + 78.0, by + 35.0, w - 92.0, putih(0.72 * a));
            self.k.bulat(kotak(q.x + 14.0, by + 69.0, w - 28.0, 1.0), 0.0, putih(0.12 * a));
            by += kepala
        } else if o.cari {
            self.kotak_cari(kotak(q.x + 12.0, by + 5.0, w - 24.0, 36.0), Fokus::Menu, "Find a playlist");
            by += kepala
        }
        for (i, p) in o.isi.iter().enumerate() {
            let b = kotak(q.x + 7.0, by, w - 14.0, tb(p));
            by += b.h;
            if p.judul {
                self.k.tulis(&p.t, gaya(13.0, 700), b.x + 14.0, b.y + 9.0, b.w - 28.0, putih(0.7 * a));
                continue;
            }
            let (f, tetap) = (p.aksi.clone(), p.tetap);
            let ni = id(("opsi", i));
            let s = self.tekan(b, ni, "", move |a| {
                if !tetap {
                    a.opsi = None
                }
                if let Some(f) = &f {
                    f(a)
                }
            });
            self.k.bulat(b, 13.0, putih(0.13 * s * a));
            if self.fokus_id == ni {
                self.k.bingkai(b, 13.0, putih(0.9), 2.0)
            }
            let c = if p.nyala { hijau() } else { putih(1.0) };
            let mut tx = b.x + 14.0;
            if let Some(x) = &p.x {
                let r = self.rinci(x);
                self.gambar_a(&r.g, kotak(b.x + 9.0, b.y + 5.0, 32.0, 32.0), if x.j() == "artist" { 16.0 } else { 7.0 }, a);
                tx += 38.0
            }
            self.k.tulis(&p.t, gaya(15.0, 500), tx, b.y + 11.0, b.kanan() - tx - if p.centang.is_some() || p.tetap { 38.0 } else { 14.0 }, Warna { a, ..c });
            if let Some(on) = p.centang {
                let k = kotak(b.kanan() - 31.0, b.y + 11.5, 19.0, 19.0);
                if on {
                    self.k.bulat(k, 9.5, Warna { a, ..hijau() });
                    self.k.ikon(ikon::CEK, k.x + 9.5, k.y + 9.5, 18.0, gelap())
                } else {
                    self.k.bingkai(k.dalam(0.8), 9.0, putih((0.5 + 0.4 * s) * a), 1.5)
                }
            } else if p.tetap {
                self.k.ikon(ikon::MAJU, b.kanan() - 17.0, b.y + 21.0, 15.0, putih(0.7 * a))
            }
        }
        self.k.potong_usai();
        self.batas = kotak(0.0, 0.0, self.w, self.t)
    }
    fn bantuan_gambar(&mut self) {
        let l = crate::lengkap::TOMBOL;
        let kolom = if self.w > 1000.0 { 3 } else { 2 };
        let baris = l.len().div_ceil(kolom);
        // Jarak antarbarisnya merapat kalau jendelanya pendek.
        let jb = ((self.t - 150.0) / baris as f32).clamp(24.0, 38.0);
        let (lb, tg) = ((if kolom == 3 { 960.0f32 } else { 700.0 }).min(self.w - 32.0), 82.0 + baris as f32 * jb + 22.0);
        let penuh = kotak(0.0, 0.0, self.w, self.t);
        self.catat_kena(penuh, id("dialog-luar"), "", Some(Rc::new(|a: &mut App| a.mundur())));
        self.k.bulat(penuh, 0.0, warna(8, 5, 12, 0.55));
        let q = kotak((self.w - lb) / 2.0, (self.t - tg) / 2.0, lb, tg);
        self.catat_kena(q, id("dialog"), "", None);
        self.k.bayang(q, 28.0, 30.0, 0.5);
        self.k.bulat(q, 28.0, muka(37, 29, 46, 1.0));
        self.k.tepi(q, 28.0, 1.0);
        self.k.tulis("Keyboard shortcuts", gaya(21.0, 800), q.x + 26.0, q.y + 24.0, lb - 90.0, putih(1.0));
        self.tombol_ikon(ikon::SILANG, q.kanan() - 38.0, q.y + 38.0, 19.0, 18.0, putih(0.9), "Close", |a| a.mundur());
        let k = (lb - 52.0 - 34.0 * (kolom - 1) as f32) / kolom as f32;
        for (i, (n, t)) in l.iter().enumerate() {
            let (x, y) = (q.x + 26.0 + (i / baris) as f32 * (k + 34.0), q.y + 78.0 + (i % baris) as f32 * jb);
            let g = gaya(13.0, 700);
            let w = self.k.lebar(t, g) + 20.0;
            self.k.tulis(n, gaya(14.5, 500), x, y + 4.0, k - w - 8.0, putih(0.9));
            let b = kotak(x + k - w, y + 1.0, w, (jb - 4.0).min(27.0));
            self.k.bulat(b, 8.0, putih(0.12));
            self.teks_tengah(t, g, b, putih(0.95))
        }
    }
    fn dialog_gambar(&mut self) {
        let Some(d) = &self.dialog else { return };
        let judul = d.judul.clone();
        let isi = !d.isian.teks().trim().is_empty();
        // Disalin dulu, karena menggambar juga mengubah keadaan aplikasi.
        let (mut kosong, mut tanya, mut rinci, mut lain) = (None, None, None, None);
        match &d.bentuk {
            Bentuk::Nama(k) => kosong = Some(*k),
            Bentuk::Tanya(t, y) => tanya = Some((t.clone(), *y)),
            Bentuk::Siap(_) => return self.siap_gambar(),
            Bentuk::Tombol => return self.bantuan_gambar(),
            Bentuk::Lompat => return self.lompat_gambar(),
            Bentuk::Ada(t, y, l) => {
                tanya = Some((t.clone(), *y));
                lain = Some(l.clone())
            }
            Bentuk::Rincian(r) => rinci = Some((r.u.is_empty(), r.foto.as_ref().map(|f| f.0.clone()), r.g.clone(), r.publik)),
        }
        let (lb, tg) = if rinci.is_some() { (584.0, 356.0) } else { (if matches!(lain, Some(Some(_))) { 456.0 } else { 400.0 }, 206.0) };
        let penuh = kotak(0.0, 0.0, self.w, self.t);
        self.catat_kena(penuh, id("dialog-luar"), "", Some(Rc::new(|a: &mut App| a.mundur())));
        self.k.bulat(penuh, 0.0, warna(8, 5, 12, 0.55));
        let q = kotak((self.w - lb) / 2.0, (self.t - tg) / 2.0, lb, tg);
        self.catat_kena(q, id("dialog"), "", None);
        self.k.bayang(q, 28.0, 30.0, 0.5);
        self.k.bulat(q, 28.0, muka(37, 29, 46, 1.0));
        self.k.tepi(q, 28.0, 1.0);
        self.k.tulis(&judul, gaya(21.0, 800), q.x + 24.0, q.y + 22.0, lb - 48.0, putih(1.0));
        let (mut ya, mut hapus, mut bisa) = ("Save", false, isi);
        let nama = |a: &mut App, i: Kotak, k: &str| {
            a.catat_kena(i, isian_id(Fokus::Nama), "", Some(Rc::new(|_| {})));
            a.k.bulat(i, 15.0, putih(0.1));
            a.k.bingkai(i, 15.0, putih(if a.fokus == Fokus::Nama { 0.5 } else { 0.16 }), 1.0);
            a.isian(kotak(i.x + 16.0, i.y, i.w - 32.0, i.h), Fokus::Nama, k, 16.0)
        };
        if let Some(k) = kosong {
            nama(self, kotak(q.x + 24.0, q.y + 66.0, 352.0, 48.0), k)
        }
        if let Some((t, y)) = tanya {
            (ya, hapus, bisa) = (y, lain.is_none(), true);
            self.k.tulis(&t, gaya(15.0, 500).baris(3).tinggi(1.45), q.x + 24.0, q.y + 62.0, lb - 48.0, putih(0.78));
        }
        if let Some((baru, foto, g, publik)) = rinci {
                if baru {
                    ya = "Create"
                }
                let c = kotak(q.x + 24.0, q.y + 68.0, 184.0, 184.0);
                let s = self.tekan(c, id("sampul-pilih"), "", |a| a.pilih_sampul());
                self.k.bulat(c, 16.0, putih(0.09));
                let ada = foto.is_some() || !g.is_empty();
                match foto {
                    Some(b) => self.k.gambar(&b, c, 16.0, 1.0),
                    None if ada => self.gambar_url(&g, c, 16.0),
                    None => {}
                }
                let a = if ada { s } else { 0.7 + 0.3 * s };
                if ada {
                    self.k.bulat(c, 16.0, warna(0, 0, 0, 0.58 * s))
                }
                let ct = if ada { asli(a) } else { putih(a) };
                self.k.ikon(ikon::PENA, c.x + 92.0, c.y + 78.0, 34.0, ct);
                self.k.tulis(if self.memilih { "Opening..." } else { "Choose photo" }, gaya(14.5, 700).tengah(), c.x, c.y + 106.0, c.w, ct);
                let x = c.kanan() + 20.0;
                let w = q.kanan() - 24.0 - x;
                nama(self, kotak(x, c.y, w, 48.0), "Playlist name");
                let k = kotak(x, c.y + 60.0, w, 124.0);
                self.catat_kena(k, isian_id(Fokus::Ket), "", Some(Rc::new(|_| {})));
                self.k.bulat(k, 15.0, putih(0.1));
                self.k.bingkai(k, 15.0, putih(if self.fokus == Fokus::Ket { 0.5 } else { 0.16 }), 1.0);
                self.isian_banyak(kotak(k.x + 16.0, k.y + 12.0, k.w - 32.0, k.h - 24.0), "Add an optional description", 15.0);
                // Terbuka untuk umum atau tidak.
                let b = kotak(q.x + 24.0, q.y + 290.0, 200.0, 42.0);
                let s = self.tekan(b, id("publik"), if publik { "Anyone can find this playlist" } else { "Only you can find this playlist" }, |a| {
                    if let Some(Dialog { bentuk: Bentuk::Rincian(r), .. }) = &mut a.dialog {
                        r.publik = !r.publik
                    }
                });
                self.sakelar(b.x, b.y + 9.0, publik, s, id("publik"));
                self.k.tulis("Public playlist", gaya(15.0, 600), b.x + 54.0, b.y + 11.0, 140.0, putih(0.92));
        }
        let g = gaya(15.0, 800);
        let ly = self.k.lebar(ya, g) + 46.0;
        for (n, x, w, utama) in [("Cancel", q.kanan() - 24.0 - ly - 104.0, 94.0, false), (ya, q.kanan() - 24.0 - ly, ly, true)] {
            let b = kotak(x, q.bawah() - 66.0, w, 42.0);
            let s = self.tekan(b, id(("dialog", utama)), "", move |a| if utama { a.dialog_simpan() } else { a.mundur() });
            let c = if !utama { putih(0.12 + 0.08 * s) } else if hapus { warna(214, 58, 72, 1.0 - 0.1 * s) } else { putih(if bisa { 1.0 - 0.08 * s } else { 0.4 }) };
            self.k.bulat(b, 21.0, c);
            self.teks_tengah(n, g, b, if !utama { putih(1.0) } else if hapus { asli(1.0) } else { gelap() })
        }
        if let Some(Some((t, f))) = lain {
            let b = kotak(q.x + 24.0, q.bawah() - 66.0, self.k.lebar(t, g) + 36.0, 42.0);
            let s = self.tekan(b, id("dialog-lain"), "", move |a| {
                a.dialog = None;
                f(a)
            });
            self.k.bulat(b, 21.0, putih(0.12 + 0.08 * s));
            self.teks_tengah(t, g, b, putih(1.0))
        }
    }
    /// Keterangan kecil untuk tombol yang cuma bergambar.
    fn tip(&mut self) {
        let l = self.panas_sejak.elapsed().as_millis();
        if self.panas == 0 || self.tarik.is_some() || self.tekan.is_some() || self.seret.is_some() {
            return;
        }
        let Some((q, t)) = self.kena.iter().find(|e| e.id == self.panas && !e.tip.is_empty()).map(|e| (e.q, e.tip.clone())) else { return };
        if l < 520 || self.opsi.is_some() {
            return self.gerak |= l < 520;
        }
        let a = ((l - 520) as f32 / 120.0).min(1.0);
        self.gerak |= a < 1.0;
        let g = gaya(13.0, 700);
        let w = self.k.lebar(&t, g).min(320.0) + 22.0;
        let x = (q.x + q.w / 2.0 - w / 2.0).clamp(6.0, self.w - w - 6.0);
        let y = if q.y > self.t / 2.0 { q.y - 38.0 } else { q.bawah() + 8.0 };
        let b = kotak(x, y, w, 30.0);
        self.k.bayang(b, 10.0, 8.0, 0.3 * a);
        self.k.bulat(b, 10.0, muka(46, 38, 57, 0.98 * a));
        self.k.tepi(b, 10.0, 0.7 * a);
        self.k.tulis(&t, g, b.x + 11.0, b.y + 6.5, w - 18.0, putih(a));
    }
}

#[derive(Default)]
struct Baris {
    no: Option<usize>,
    antre: bool,
    kolom: bool,
    /// Album: semua covernya sama, jadi tidak ditampilkan.
    polos: bool,
    /// Lagu yang disarankan: ada tombol Add.
    tambah: bool,
    /// Kolom tanggal masuk playlist, dan kolom berapa kali diputar.
    tgl: bool,
    putar: bool,
    dari: Option<(Isi, String)>,
}
