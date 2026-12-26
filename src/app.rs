// Keadaan aplikasi: data, halaman, pemutaran, dan semua perubahan. Gambarnya ada di tampilan.rs.
use crate::data::{catat, kini, kunci, simpan, sistem, Data};
use crate::fitur::{Bentuk, Sela};
use crate::gambar::{self, Kumpulan};
use crate::kanvas::{Bitmap, Kanvas, Kecil, Kotak, Mentah};
use crate::lirikan::{self, Letak, Lirikan};
use crate::pusat::Pusat;
use crate::{cari, jendela, lirik, soloist};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub type Tugas = Box<dyn FnOnce(&mut App) + Send>;
pub type Aksi = Rc<dyn Fn(&mut App)>;

/// Lagu, album, playlist, artis, podcast, atau episode.
#[derive(Clone, Default, Debug)]
pub struct Item {
    pub u: String,
    pub n: String,
    pub a: String,
    pub g: String,
    pub m: String,
    /// Nomor urut di playlist atau di antrean.
    pub p: Option<usize>,
    pub i: Option<usize>,
    pub q: bool,
    pub suka: bool,
    /// Tanggal masuk playlist atau koleksi; cuma ada tanpa aplikasi Spotify.
    pub t: String,
    /// Folder tempatnya di koleksi, dan sedalam apa.
    pub f: String,
    pub lap: usize,
}
pub type Isi = Rc<Item>;
pub fn teks(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").into()
}
impl Item {
    pub fn dari(v: &Value) -> Isi {
        let n = |k: &str| v[k].as_u64().map(|x| x as usize);
        Rc::new(Item { u: teks(v, "u"), n: teks(v, "n"), a: teks(v, "a"), g: teks(v, "g"), m: teks(v, "m"), p: n("p"), i: n("i"), q: v["q"] == true, suka: v["suka"].as_u64().is_some(), t: teks(v, "t"), f: teks(v, "f"), lap: n("lap").unwrap_or(0) })
    }
    pub fn j(&self) -> &str {
        self.u.split(':').nth(1).unwrap_or("")
    }
    pub fn lagu(&self) -> bool {
        self.j() == "track"
    }
    pub fn folder(&self) -> bool {
        self.u.contains(":folder:")
    }
    pub fn putaran(&self) -> bool {
        self.lagu() || self.j() == "episode"
    }
    pub fn nama_jenis(&self) -> &'static str {
        match self.j() {
            "track" => "Song",
            "artist" => "Artist",
            "album" => "Album",
            "show" => "Podcast",
            "episode" => "Episode",
            "user" => "Folder",
            _ => "Playlist",
        }
    }
    fn json(&self) -> Value {
        json!({"u": self.u, "n": self.n, "a": self.a, "g": self.g})
    }
}
pub fn butir(v: &Value) -> Vec<Isi> {
    v.as_array().into_iter().flatten().map(Item::dari).collect()
}
/// Playlist buatan Spotify (Daily Mix, Discover Weekly, dan sejenisnya). Covernya berlogo Spotify dan tidak boleh diubah, jadi tidak ikut direkomendasikan.
pub fn buatan_spotify(x: &Item) -> bool {
    x.u.starts_with("spotify:playlist:37i9dQZ")
}
/// Isi rekomendasi: tanpa playlist buatan Spotify.
fn saran(v: &Value) -> Vec<Isi> {
    let mut l = butir(v);
    l.retain(|x| !buatan_spotify(x));
    l
}
/// Angka dengan koma per ribuan.
pub fn ringkas(n: u64) -> String {
    let s = n.to_string();
    s.bytes().enumerate().flat_map(|(i, b)| (i > 0 && (s.len() - i) % 3 == 0).then_some(',').into_iter().chain(Some(b as char))).collect()
}
pub fn banyak(n: usize, s: &str) -> String {
    format!("{} {s}{}", ringkas(n as u64), if n == 1 { "" } else { "s" })
}
pub fn menit(ms: f64) -> String {
    let s = (ms / 1000.0).max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}
pub fn tanggal(s: &str) -> String {
    const B: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let l: Vec<usize> = s.split('-').filter_map(|x| x.parse().ok()).collect();
    match l[..] {
        [y, m, d] if (1..13).contains(&m) => format!("{} {d}, {y}", B[m - 1]),
        [y, m] if (1..13).contains(&m) => format!("{} {y}", B[m - 1]),
        [y, ..] => y.to_string(),
        _ => String::new(),
    }
}
/// Buang tanda HTML dari keterangan.
pub fn polos(t: &str) -> String {
    polos_utuh(t).trim().into()
}
pub fn polos_utuh(t: &str) -> String {
    let (mut o, mut di) = (String::new(), false);
    for c in t.chars() {
        match c {
            '<' => di = true,
            '>' => di = false,
            c if !di => o.push(c),
            _ => {}
        }
    }
    for (a, b) in [("&amp;", "&"), ("&quot;", "\""), ("&#39;", "'"), ("&#x27;", "'"), ("&#x2F;", "/"), ("&lt;", "<"), ("&gt;", ">"), ("&nbsp;", " ")] {
        o = o.replace(a, b)
    }
    o
}

/// Posisi gulir yang bergerak halus.
#[derive(Clone, Copy, Default)]
pub struct Gulir {
    pub y: f32,
    pub ke: f32,
    pub maks: f32,
}
impl Gulir {
    pub fn geser(&mut self, d: f32) {
        self.ke = (self.ke + d).clamp(0.0, self.maks.max(0.0))
    }
    /// Benar kalau masih bergerak.
    pub fn langkah(&mut self, dt: f32) -> bool {
        self.ke = self.ke.clamp(0.0, self.maks.max(0.0));
        self.y += (self.ke - self.y) * (1.0 - (-dt * 17.0).exp());
        if (self.y - self.ke).abs() < 0.3 {
            self.y = self.ke;
            return false;
        }
        true
    }
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum K {
    #[default]
    Awal,
    Jelajah,
    Genre,
    Cari,
    Isi,
    Semua,
    Setelan,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Rupa {
    Jajar,
    Kotak,
    Daftar,
}
pub struct Bagian {
    pub judul: String,
    pub l: Vec<Isi>,
    pub rupa: Rupa,
    pub g: Gulir,
}
pub fn bagian(judul: &str, l: Vec<Isi>, rupa: Rupa) -> Option<Bagian> {
    (!l.is_empty()).then(|| Bagian { judul: judul.into(), l, rupa, g: Gulir::default() })
}
#[derive(Default)]
pub struct Halaman {
    pub id: u64,
    pub k: K,
    pub judul: String,
    pub x: Isi,
    pub pesan: String,
    pub bagian: Vec<Bagian>,
    pub lagu: Vec<Isi>,
    pub jumlah: usize,
    pub sudah: usize,
    pub sibuk: bool,
    /// Berubah lagi sementara isinya masih diambil, jadi diambil sekali lagi sesudahnya.
    pub ulang: bool,
    /// Isi baru yang belum lengkap. Daftar lama tetap tampil sampai yang baru sepanjang itu, supaya gulirannya tidak melompat.
    pub segar: Option<Vec<Isi>>,
    /// Barusan gagal: jangan dicoba lagi sebelum ini.
    pub jeda: Option<Instant>,
    pub punya: bool,
    pub publik: bool,
    /// Urutan tampilan (lihat fitur::URUTAN); isi aslinya tidak berubah.
    pub urut: u8,
    pub turun: bool,
    /// Bertambah tiap isi atau urutannya berubah.
    pub versi: u32,
    pub suka: bool,
    pub simpan: bool,
    pub ket: String,
    pub sub: String,
    pub tentang: String,
    pub g: Gulir,
    pub jenis: String,
    pub q: String,
    pub warna: Option<[f32; 3]>,
    /// Pembuat albumnya, supaya namanya bisa diklik.
    pub artis: Vec<Isi>,
    /// Lagu yang disarankan untuk playlist sendiri. None = belum diminta.
    pub saran: Option<Vec<Isi>>,
    pub saran_ke: usize,
    pub saran_sibuk: bool,
    /// Keterangan yang ada tautannya, sudah dipecah.
    pub ket_link: Vec<(String, Option<String>)>,
    /// Semua rilisan artisnya, jenis yang ditampilkan (0 semua, 1 album, 2 single dan EP), dan susunan terakhirnya.
    pub disko: Vec<Isi>,
    pub disko_j: u8,
    pub disko_k: (u8, usize),
    /// Lagu yang disukai dari artis ini.
    pub suka_artis: Vec<Isi>,
}

#[derive(Default)]
pub struct Isian {
    pub t: Vec<char>,
    pub k: usize,
    pub s: usize,
    pub panjang: bool,
}
impl Isian {
    pub fn baru(t: &str) -> Self {
        let t: Vec<char> = t.chars().collect();
        Isian { k: t.len(), s: 0, t, panjang: false }
    }
    /// Untuk keterangan playlist: boleh sampai 300 huruf.
    pub fn panjang(self) -> Self {
        Isian { panjang: true, s: self.k, ..self }
    }
    pub fn teks(&self) -> String {
        self.t.iter().collect()
    }
    pub fn pilih(&self) -> (usize, usize) {
        (self.k.min(self.s), self.k.max(self.s))
    }
    pub fn terpilih(&self) -> String {
        let (a, b) = self.pilih();
        self.t[a..b].iter().collect()
    }
    pub fn ketik(&mut self, s: &str) {
        let (a, b) = self.pilih();
        let l: Vec<char> = s.chars().filter(|c| !c.is_control()).take(if self.panjang { 300usize } else { 120 }.saturating_sub(self.t.len() - (b - a))).collect();
        self.k = a + l.len();
        self.t.splice(a..b, l);
        self.s = self.k
    }
    pub fn hapus(&mut self, depan: bool, kata: bool) {
        if self.k == self.s {
            self.s = self.ke(if depan { 1 } else { -1 }, kata)
        }
        self.ketik("")
    }
    pub fn ke(&self, d: i32, kata: bool) -> usize {
        let mut i = self.k as i32;
        loop {
            i += d;
            if i <= 0 || i >= self.t.len() as i32 || !kata || (self.t[i as usize - 1] == ' ') != (self.t[i as usize] == ' ') && self.t[i as usize - 1] == ' ' {
                return i.clamp(0, self.t.len() as i32) as usize;
            }
        }
    }
    pub fn pindah(&mut self, k: usize, tetap: bool) {
        self.k = k.min(self.t.len());
        if !tetap {
            self.s = self.k
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fokus {
    Tidak,
    Cari,
    Nama,
    Ket,
    Saring,
    /// Kotak cari di menu "Add to playlist" dan di kolom koleksi.
    Menu,
    Sisi,
    /// Kotak cari di halaman Settings.
    Atur,
}
pub struct Dialog {
    pub judul: String,
    pub isian: Isian,
    pub aksi: Rc<dyn Fn(&mut App, String)>,
    pub bentuk: Bentuk,
}
#[derive(Clone)]
pub struct Pilih {
    pub t: String,
    pub nyala: bool,
    pub judul: bool,
    pub tetap: bool,
    pub aksi: Option<Aksi>,
    /// Sudah ada atau belum, untuk daftar yang dicentang.
    pub centang: Option<bool>,
    /// Gambar kecil di depannya.
    pub x: Option<Isi>,
}
pub fn pilihan(t: impl Into<String>, f: impl Fn(&mut App) + 'static) -> Pilih {
    Pilih { t: t.into(), nyala: false, judul: false, tetap: false, aksi: Some(Rc::new(f)), centang: None, x: None }
}
pub fn judul(t: impl Into<String>) -> Pilih {
    Pilih { t: t.into(), nyala: false, judul: true, tetap: false, aksi: None, centang: None, x: None }
}
pub struct Opsi {
    pub x: f32,
    pub y: f32,
    /// Tinggi tombol asalnya, supaya menu bisa muncul di atasnya kalau tidak muat di bawah.
    pub tt: f32,
    pub kanan: bool,
    pub isi: Vec<Pilih>,
    pub orang: bool,
    pub pemilik: u64,
    /// Playlist yang keterangannya masih ditunggu.
    pub untuk: String,
    /// Lagu yang sedang dipilihkan playlistnya, dan ada kotak carinya atau tidak.
    pub ceklis: Vec<Isi>,
    pub cari: bool,
    pub g: Gulir,
    pub muncul: f32,
}
#[derive(Default, Clone)]
pub struct Orang {
    pub id: String,
    pub n: String,
    pub g: String,
    pub premium: bool,
}
#[derive(Default, Clone)]
pub struct Rinci {
    pub g: String,
    pub d: f64,
    pub e: bool,
    pub m: String,
    /// Berapa kali diputar, tanggal terbit, dan jenis rilisannya.
    pub n: u64,
    pub r: String,
    pub j: String,
}
#[derive(Default)]
pub struct Beranda {
    pub untuk: Vec<Isi>,
    pub mix: Vec<Isi>,
    pub artis: Vec<Isi>,
    pub radio: Vec<Isi>,
    pub podcast: Vec<Isi>,
}
/// Keterangan lagu yang jalan, untuk panel kanan.
#[derive(Default)]
pub struct Info {
    pub u: String,
    pub artis: Vec<Isi>,
    pub album: Option<Isi>,
    pub baris: Vec<(&'static str, String)>,
    pub foto: String,
    pub pendengar: String,
    pub cerita: String,
    pub mirip: Vec<Isi>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tarik {
    Waktu,
    Volume,
    Bilah(u8),
}
pub struct Kena {
    pub q: Kotak,
    pub id: u64,
    pub tip: String,
    pub aksi: Option<Aksi>,
    pub kanan: Option<Aksi>,
    pub seret: Option<Isi>,
    pub tarik: Option<Tarik>,
}
pub struct LatarLayar {
    pub buram: Bitmap,
    pub awan: Vec<Bitmap>,
    pub warna: Vec<[f32; 3]>,
}

pub struct App {
    pub p: Arc<Pusat>,
    pub k: Kanvas,
    pub g: Kumpulan,
    kirim: Sender<Tugas>,
    terima: Receiver<Tugas>,
    pub nanti: Vec<(Instant, Tugas)>,
    pub w: f32,
    pub t: f32,
    // masukan
    pub kena: Vec<Kena>,
    pub batas: Kotak,
    pub kursor: (f32, f32),
    pub panas: u64,
    pub panas_sejak: Instant,
    pub tekan: Option<(u64, f32, f32)>,
    pub tarik: Option<Tarik>,
    pub seret: Option<Isi>,
    pub tarik_q: Kotak,
    pub jajar: Vec<(Kotak, usize)>,
    pub telan: bool,
    pub potong_huruf: u16,
    pub periksa: Instant,
    pub sasaran: Vec<(Kotak, Isi)>,
    pub sela: Vec<Sela>,
    pub naik: HashMap<u64, (f32, u32)>,
    pub fokus: Fokus,
    pub fokus_id: u64,
    pub cari: Isian,
    pub gerak: bool,
    pub ke: u32,
    pub dt: f32,
    pub dt_asli: f32,
    pub terakhir: Instant,
    pub wara: Instant,
    // lagu yang jalan
    pub d: Data,
    pub len: f64,
    dasar: f64,
    t0: Instant,
    pub main: bool,
    pub geser: Option<f64>,
    lompat: i64,
    pub kunci_lagu: String,
    /// Lagu yang penggantinya sudah disiapkan menjelang habis.
    lanjut_siap: String,
    /// Untuk memeriksa kecepatan: lagunya, lalu di milidetik ke berapa lirik dan cover tajamnya siap.
    pub siap: (String, Option<i64>, Option<i64>),
    cover_id: i64,
    pub uri: String,
    pub dari: String,
    pub hati: bool,
    pub info: Info,
    pub antrean: Vec<Isi>,
    pub lirik: Lirikan,
    pub ket: String,
    pub cover: Option<Bitmap>,
    pub cover_lama: Option<Bitmap>,
    /// Versi kecilnya, untuk bar bawah.
    pub cover_mini: Option<Bitmap>,
    pub cover_sejak: Instant,
    /// Cover yang sudah terpasang untuk lagu ini.
    cover_punya: i64,
    pub latar: Option<LatarLayar>,
    pub latar_lama: Option<LatarLayar>,
    pub latar_sejak: Instant,
    /// Kata di cuplikan panel kanan sedang terisi, jadi beranda digambar lebih sering.
    pub mengisi: bool,
    pub tinggi_cuplik: f32,
    pub gerak_cuplik: bool,
    /// Kotak liriknya sedang meninggi atau memendek, jadi isi di bawahnya ikut bergeser.
    pub gerak_tinggi: bool,
    /// Letak panel dan kotak liriknya, kalau kotak itu boleh digambar sendiri tanpa seluruh layar.
    pub petak: Option<(Kotak, Kotak)>,
    /// Judul panjang di bar bawah yang sedang bergeser.
    pub judul_jalan: Vec<(String, crate::kanvas::Gaya, Kotak, crate::kanvas::Warna)>,
    pub kapan_penuh: Instant,
    pub tadi_sebagian: bool,
    /// Latar yang sudah jadi (kecil), ukurannya, dan kapan dibuat.
    pub alas: Option<(Kecil, (f32, f32), Instant)>,
    pub volume: f32,
    kirim_v: Option<Instant>,
    // halaman
    pub rumah: bool,
    pub masuk: f32,
    pub letak: Letak,
    pub hal: Vec<Halaman>,
    pub di: usize,
    urut: u64,
    pub pustaka: Vec<Isi>,
    pub data: Option<Beranda>,
    kapan: Instant,
    muat: bool,
    pub saringan: u8,
    pub sorotan: usize,
    pub ket_mix: HashMap<String, String>,
    pub pita: HashMap<String, Option<Bitmap>>,
    pub rinci: HashMap<String, Rinci>,
    pub diminta: HashSet<String>,
    pub perlu: Vec<String>,
    merinci: u8,
    pub disukai: HashSet<String>,
    pub orang: Option<Orang>,
    pub sisi: Gulir,
    pub lebar: bool,
    pub lebar_n: f32,
    pub saring_sisi: u8,
    pub panel: bool,
    pub panel_n: f32,
    pub panel_antre: bool,
    pub gulir_lagu: Gulir,
    pub gulir_antre: Gulir,
    pub opsi: Option<Opsi>,
    pub dialog: Option<Dialog>,
    pub kabar: Option<(String, Option<Aksi>, Instant)>,
    pub sibuk: Option<u64>,
    pub setelan: Value,
    pub besar: bool,
    pub penuh: bool,
    pub ikon: Option<Bitmap>,
    // pengaturan
    /// Playlist mana yang milik sendiri.
    pub milik: HashMap<String, bool>,
    #[allow(clippy::type_complexity)]
    pub lanjutan: Vec<(u32, Box<dyn FnOnce(&mut App, Value)>)>,
    pub titipan: u32,
    pub memilih: bool,
    pub memindah: u32,
    pub saring_buka: bool,
    pub saring_lagu: Isian,
    pub tampak: Option<(String, Rc<Vec<Isi>>)>,
    pub tidur: Option<Instant>,
    pub tidur_akhir: bool,
    pub tidur_no: u32,
    pub laju: f64,
    /// Bertambah tiap akunnya ganti; hasil tugas dari akun sebelumnya dibuang.
    angkatan: Arc<AtomicU32>,
    /// Nomor permintaan terakhir untuk akun, volume, dan lagu yang jalan. Yang lebih lama berhenti mengulang.
    no_akun: u32,
    no_volume: u32,
    no_kini: u32,
    /// Lagu baru ganti: alamatnya baru ditanyakan sesudah ini, karena Spotify telat sedikit.
    kini_pada: Instant,
    /// Suka yang masih dikirim, dan nomor perubahan terakhirnya.
    mengirim_suka: HashSet<String>,
    pub suka_versi: u32,
    pub lkp: crate::lengkap::Lengkap,
    pub st: crate::setara::Setara,
}

/// Artis yang mirip, menurut pencarian Spotify. Yang cuma mirip namanya dibuang.
fn serupa(n: &str, l: Vec<Isi>) -> Vec<Isi> {
    if soloist::nyala() {
        return vec![]; // Web API cuma mencari yang namanya sama
    }
    let k: Vec<String> = n.to_lowercase().split_whitespace().filter(|k| k.chars().count() > 3).map(String::from).collect();
    l.into_iter()
        .filter(|x| {
            let m = x.n.to_lowercase();
            m != n.to_lowercase() && !k.iter().any(|k| m.contains(k.as_str()))
        })
        .take(12)
        .collect()
}
/// Catatan di laptop yang isinya milik satu akun saja.
const PER_AKUN: [&str; 3] = ["riwayat", "dicari", "artis"];
/// Tukar catatan di setelan ke akun ini; punya akun sebelumnya disimpan sampai akun itu masuk lagi.
/// None = masih akun yang sama. Some(benar) = catatannya memang ditukar.
fn pasang_akun(s: &mut Value, id: &str) -> Option<bool> {
    let lalu = teks(s, "akun");
    if lalu == id || id.is_empty() {
        return None;
    }
    s["akun"] = id.into();
    let mut lain = s["akun_lain"].as_object().cloned().unwrap_or_default();
    if lalu.is_empty() && !lain.contains_key(id) {
        return Some(false); // baru pertama kali dicatat: catatan yang ada memang miliknya
    }
    let milik: serde_json::Map<String, Value> = PER_AKUN.iter().map(|k| (k.to_string(), s[*k].take())).collect();
    if lain.len() >= 5 {
        lain.clear()
    }
    if !lalu.is_empty() {
        lain.insert(lalu, milik.into());
    }
    let punya = lain.remove(id).unwrap_or_default();
    for k in PER_AKUN {
        s[k] = punya[k].clone()
    }
    s["akun_lain"] = lain.into();
    Some(true)
}
fn nilai(s: String) -> Value {
    serde_json::from_str(&s).unwrap_or(Value::Null)
}
pub fn salah(v: &Value) -> Option<String> {
    v["salah"].as_str().map(String::from)
}

impl App {
    pub fn baru(p: Arc<Pusat>, k: Kanvas, w: f32, t: f32) -> Self {
        let (kirim, terima) = channel();
        let s = std::fs::read(sistem().join("setelan.json")).ok();
        let s: Value = s.map_or(json!({}), |t| {
            serde_json::from_slice(&t).ok().filter(|v: &Value| v.is_object()).unwrap_or_else(|| {
                // Berkasnya rusak: disisihkan dulu, jangan langsung ditimpa setelan kosong.
                catat("setelan: berkasnya rusak, disimpan sebagai setelan-rusak.json");
                let _ = std::fs::write(sistem().join("setelan-rusak.json"), t);
                json!({})
            })
        });
        let n = Instant::now();
        let letak = match s["letak"].as_str() {
            Some("kiri") => Letak::Kiri,
            Some("lirik") => Letak::Lirik,
            Some("cover") => Letak::Cover,
            _ => Letak::Tengah,
        };
        let (lebar, panel) = (s["lebar"] != false, s["panel"] != false);
        let mut a = App {
            p,
            k,
            g: Kumpulan::baru(),
            kirim,
            terima,
            nanti: vec![],
            w,
            t,
            kena: vec![],
            batas: Kotak::default(),
            kursor: (-1.0, -1.0),
            panas: 0,
            panas_sejak: n,
            tekan: None,
            tarik: None,
            seret: None,
            tarik_q: Kotak::default(),
            jajar: vec![],
            telan: false,
            potong_huruf: 0,
            periksa: n,
            sasaran: vec![],
            sela: vec![],
            naik: HashMap::new(),
            fokus: Fokus::Tidak,
            fokus_id: 0,
            cari: Isian::default(),
            gerak: true,
            ke: 0,
            dt: 0.016,
            dt_asli: 0.016,
            terakhir: n,
            wara: n,
            d: Data::default(),
            len: 0.0,
            dasar: 0.0,
            t0: n,
            main: false,
            geser: None,
            lompat: 0,
            kunci_lagu: String::new(),
            lanjut_siap: String::new(),
            siap: Default::default(),
            cover_id: 0,
            uri: String::new(),
            dari: String::new(),
            hati: false,
            info: Info::default(),
            antrean: vec![],
            lirik: Lirikan::default(),
            ket: String::new(),
            cover: None,
            cover_lama: None,
            cover_mini: None,
            cover_sejak: n,
            cover_punya: 0,
            latar: None,
            latar_lama: None,
            latar_sejak: n,
            mengisi: false,
            tinggi_cuplik: 83.0,
            gerak_cuplik: false,
            gerak_tinggi: false,
            petak: None,
            judul_jalan: vec![],
            kapan_penuh: n,
            tadi_sebagian: false,
            alas: None,
            volume: 1.0,
            kirim_v: None,
            rumah: true,
            masuk: 1.0,
            letak,
            hal: vec![Halaman::default()],
            di: 0,
            urut: 0,
            pustaka: vec![],
            data: None,
            kapan: n,
            muat: false,
            saringan: 0,
            sorotan: usize::MAX,
            ket_mix: HashMap::new(),
            pita: HashMap::new(),
            rinci: HashMap::new(),
            diminta: HashSet::new(),
            perlu: vec![],
            merinci: 0,
            disukai: HashSet::new(),
            orang: None,
            sisi: Gulir::default(),
            lebar,
            lebar_n: lebar as u8 as f32,
            saring_sisi: 0,
            panel,
            panel_n: panel as u8 as f32,
            panel_antre: false,
            gulir_lagu: Gulir::default(),
            gulir_antre: Gulir::default(),
            opsi: None,
            dialog: None,
            kabar: None,
            sibuk: None,
            setelan: s,
            besar: false,
            penuh: false,
            ikon: None,
            milik: HashMap::new(),
            lanjutan: vec![],
            titipan: 0,
            memilih: false,
            memindah: 0,
            saring_buka: false,
            saring_lagu: Isian::default(),
            tampak: None,
            tidur: None,
            tidur_akhir: false,
            tidur_no: 0,
            laju: 1.0,
            angkatan: Arc::default(),
            no_akun: 0,
            no_volume: 0,
            no_kini: 0,
            kini_pada: n,
            mengirim_suka: HashSet::new(),
            suka_versi: 0,
            lkp: Default::default(),
            st: Default::default(),
        };
        a.terapkan();
        a.siapkan_gambar();
        a.muat_huruf();
        a.muat_beranda();
        a.muat_akun();
        a.baca_volume();
        a.kabar_spotify();
        a.tunda(0, |a| jendela::baki(a.ya("baki")));
        if let Some(u) = jendela::AWAL.get() {
            a.tunda(1200, move |a| a.buka_tautan(u))
        }
        a
    }
    fn muat_huruf(&mut self) {
        self.kerja(crate::kanvas::unduh_huruf, |a, l| {
            if l.is_empty() {
                return;
            }
            match crate::kanvas::susun_huruf(&a.k, &l) {
                Ok(c) => a.k.pakai_huruf(c),
                Err(e) => catat(format!("huruf: {e}")),
            }
            a.lirik.bersih();
        })
    }
    /// Gambar yang melekat ke layar; dibuat lagi kalau layarnya dibuat ulang.
    fn siapkan_gambar(&mut self) {
        self.ikon = gambar::buka(include_bytes!("../ikon.png"), 96).ok().and_then(|m| self.k.jadikan(&m));
        self.pasang_latar(gambar::latar(&gambar::polos()));
    }

    // ---------- tugas di belakang layar ----------
    pub fn kerja<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static, lalu: impl FnOnce(&mut App, T) + Send + 'static) {
        let tx = self.kirim.clone();
        std::thread::spawn(move || {
            let r = f();
            let _ = tx.send(Box::new(move |a: &mut App| lalu(a, r)));
            jendela::bangunkan()
        });
    }
    pub fn tanya(&self, f: impl FnOnce() -> String + Send + 'static, lalu: impl FnOnce(&mut App, Value) + Send + 'static) {
        self.kerja(move || nilai(f()), lalu)
    }
    /// Seperti `tanya`, tapi jawabannya dibuang kalau akunnya sudah ganti.
    pub fn tanya_akun(&self, f: impl FnOnce() -> String + Send + 'static, lalu: impl FnOnce(&mut App, Value) + Send + 'static) {
        let no = self.angkatan.load(Relaxed);
        self.tanya(f, move |a, v| {
            if a.angkatan.load(Relaxed) == no {
                lalu(a, v)
            }
        })
    }
    pub fn tunda(&mut self, ms: u64, f: impl FnOnce(&mut App) + Send + 'static) {
        self.nanti.push((Instant::now() + Duration::from_millis(ms), Box::new(f)))
    }
    /// Jalankan hasil tugas dan yang sudah waktunya. Benar kalau ada yang berubah.
    pub fn urus(&mut self) -> bool {
        let mut ada = false;
        while let Ok(f) = self.terima.try_recv() {
            f(self);
            ada = true
        }
        // Antreannya bisa berubah di tengah lagu, jadi lagu berikutnya dipastikan siap sebelum yang ini habis.
        if soloist::nyala() && self.main && self.len > 0.0 && self.len - self.mentah() < 25_000.0 && self.lanjut_siap != self.kunci_lagu {
            self.lanjut_siap = self.kunci_lagu.clone();
            std::thread::spawn(soloist::siapkan_lanjut);
        }
        let n = Instant::now();
        while let Some(i) = self.nanti.iter().position(|x| x.0 <= n) {
            let f = self.nanti.swap_remove(i).1;
            f(self);
            ada = true
        }
        if !self.perlu.is_empty() && self.merinci < 2 {
            let n = self.perlu.len().min(50);
            let l: Vec<String> = self.perlu.drain(..n).collect();
            self.merinci += 1;
            let semua = l.clone();
            self.tanya(move || cari::rincian(&l.join(",")), move |a, v| {
                a.merinci -= 1;
                if salah(&v).is_some() {
                    // Gagal: boleh diminta lagi sebentar kemudian.
                    return a.tunda(4000, move |a| a.diminta.retain(|u| !semua.contains(u)));
                }
                for (u, r) in v.as_object().into_iter().flatten().filter(|x| x.1.is_object()) {
                    a.rinci.insert(u.clone(), Rinci { g: teks(r, "g"), d: r["d"].as_f64().unwrap_or(0.0), e: r["e"] == true, m: teks(r, "m"), n: r["n"].as_u64().unwrap_or(0), r: teks(r, "r"), j: teks(r, "j") });
                }
            })
        }
        ada
    }
    /// Minta keterangan album (tahun dan jenisnya) walaupun gambarnya sudah ada.
    pub fn minta(&mut self, l: &[Isi]) {
        for x in l {
            if !self.rinci.contains_key(&x.u) && self.diminta.insert(x.u.clone()) {
                self.perlu.push(x.u.clone())
            }
        }
    }
    /// Gambar dan durasi menyusul untuk daftar yang datang tanpa keduanya.
    pub fn rinci(&mut self, x: &Item) -> Rinci {
        if let Some(r) = self.rinci.get(&x.u) {
            let mut r = r.clone();
            if !x.g.is_empty() {
                r.g = x.g.clone()
            }
            return r;
        }
        if (x.putaran() || x.g.is_empty()) && self.diminta.insert(x.u.clone()) {
            self.perlu.push(x.u.clone())
        }
        Rinci { g: x.g.clone(), ..Default::default() }
    }
    pub fn kabari(&mut self, t: impl Into<String>) {
        self.kabar = Some((t.into(), None, Instant::now() + Duration::from_millis(4500)))
    }
    pub fn simpan_setelan(&mut self) {
        self.setelan["lebar"] = self.lebar.into();
        self.setelan["panel"] = self.panel.into();
        self.setelan["letak"] = match self.letak {
            Letak::Kiri => "kiri",
            Letak::Lirik => "lirik",
            Letak::Cover => "cover",
            Letak::Tengah => "tengah",
        }
        .into();
        if let Err(e) = simpan(&sistem().join("setelan.json"), self.setelan.to_string()) {
            catat(format!("setelan: {e}"))
        }
    }

    // ---------- lagu yang jalan ----------
    pub fn mentah(&self) -> f64 {
        if self.main && !self.d.muat {
            self.dasar + self.t0.elapsed().as_secs_f64() * 1000.0 * self.laju
        } else {
            self.dasar
        }
    }
    /// Podcast bisa diputar lebih cepat atau lebih pelan.
    pub fn ganti_laju(&mut self, v: f64) {
        (self.dasar, self.t0) = (self.mentah(), Instant::now());
        self.laju = v;
        self.p.laju.store((v as f32).to_bits(), Relaxed)
    }
    pub fn posisi(&self) -> f64 {
        self.geser.unwrap_or_else(|| self.mentah()).clamp(0.0, self.len.max(0.0))
    }
    pub fn ada_lagu(&self) -> bool {
        !self.kunci_lagu.is_empty()
    }
    pub fn suruh(&self, c: &str) {
        // Saat diuji cukup dicatat, supaya lagu yang sedang didengar tidak terganggu.
        #[cfg(feature = "uji")]
        if !crate::fitur::tiruan() {
            return println!("suruh {c}");
        }
        let _ = kunci(&self.p.tombol).send(c.into());
    }
    pub fn ganti(&mut self, c: &str) {
        if self.d.iklan == 0 && self.ada_lagu() {
            self.suruh(c)
        }
    }
    pub fn ke_waktu(&mut self, ms: f64) {
        if self.d.iklan > 0 || self.len <= 0.0 {
            return;
        }
        let ms = ms.clamp(0.0, (self.len - 500.0).max(0.0)).round();
        self.geser = None;
        (self.dasar, self.t0) = (ms, Instant::now());
        self.lompat = kini();
        self.suruh(&format!("seek {}", ms as i64));
        self.tunda(1600, |a| a.samakan())
    }
    /// Cocokkan jam dengan kabar terakhir dari Spotify. Sesudah lompat, kabar lama diabaikan sebentar.
    fn samakan(&mut self) {
        let d = &self.d;
        if d.at < self.lompat && kini() - self.lompat < 1500 {
            return;
        }
        // Saat lagu berganti Spotify mengabarkan posisi 0 lebih dulu, padahal suaranya baru jalan setengah detik kemudian.
        let at = d.pos as f64 + if d.maju() { (kini() - d.at) as f64 * self.laju - if d.pos == 0 { 500.0 } else { 0.0 } } else { 0.0 };
        if (at - self.mentah()).abs() > 40.0 {
            (self.dasar, self.t0) = (at, Instant::now())
        }
    }
    pub fn kabar_spotify(&mut self) {
        let d = kunci(&self.p.data).clone();
        crate::media::kabari(&self.p, &d);
        if soloist::nyala() && self.tarik != Some(Tarik::Volume) && self.kirim_v.is_none() {
            if let Some(v) = soloist::volume_baru() {
                self.volume = v as f32 / 100.0
            }
        }
        let main = d.status == "PLAYING";
        if main != self.main || d.muat != self.d.muat {
            self.dasar = self.mentah();
            self.t0 = Instant::now();
            (self.main, self.d.muat) = (main, d.muat)
        }
        if d.putus || d.status == "NONE" || d.title.is_empty() {
            let balik = self.d.putus && !d.putus;
            self.d = Data { putus: d.putus, ..Default::default() };
            if self.ada_lagu() {
                self.kunci_lagu.clear();
                (self.len, self.cover_id, self.geser) = (0.0, 0, None);
                self.lirik.isi(vec![]);
                self.cover_lama = self.cover.take();
                self.cover_mini = None;
                self.cover_sejak = Instant::now();
                self.uri.clear();
                self.info = Info::default();
                self.antrean.clear();
                self.hati = false;
                self.pasang_latar(gambar::latar(&gambar::polos()))
            }
            self.rumah = true;
            if balik {
                if self.k.koleksi().is_none() {
                    self.muat_huruf()
                }
                self.muat_beranda()
            }
            return;
        }
        let k = format!("{} - {}{}", d.artist, d.title, if d.iklan > 0 { format!(" #{}", d.iklan) } else { String::new() });
        // Judul sama tapi albumnya lain: versi lain dari lagunya, jadi alamatnya juga lain.
        let versi = k == self.kunci_lagu && d.album != self.d.album;
        self.d = d;
        self.len = self.d.end.max(0) as f64;
        if k != self.kunci_lagu {
            (self.lompat, self.geser) = (0, None);
            self.kunci_lagu = k;
            if !self.podcast() {
                self.laju = 1.0;
                self.p.laju.store(1f32.to_bits(), Relaxed)
            }
            self.samakan();
            self.uri.clear();
            self.hati = false;
            self.lagu_baru();
            self.kini_pada = Instant::now() + Duration::from_millis(600);
            self.kini_tunda(600)
        } else if versi {
            self.kini_tunda(600)
        }
        if soloist::nyala() && soloist::asal_baru() {
            self.kini_tunda(300)
        }
        self.samakan();
        if self.d.cover != 0 && self.d.cover != self.cover_id {
            self.cover_id = self.d.cover;
            self.cover_baru()
        }
    }
    pub fn podcast(&self) -> bool {
        self.d.iklan == 0 && self.d.artist.is_empty()
    }
    fn lagu_baru(&mut self) {
        let judul = |t: String| lirikan::urai(&format!("[00:00.00] {t}"), &Value::Null);
        if self.d.iklan > 0 {
            self.ket = format!("Ad {}", self.d.iklan);
            return self.lirik.isi(judul(self.ket.clone()));
        }
        if self.podcast() {
            self.ket = "Podcast".into();
            return self.lirik.isi(judul(self.d.title.clone()));
        }
        self.ket = "finding lyrics...".into();
        self.lirik.isi(vec![]);
        self.muat_lirik(0)
    }
    fn tandai(&mut self, lirik: bool) {
        if self.siap.0 != self.kunci_lagu {
            self.siap = (self.kunci_lagu.clone(), None, None)
        }
        let p = self.mentah() as i64;
        (if lirik { &mut self.siap.1 } else { &mut self.siap.2 }).get_or_insert(p);
    }
    fn muat_lirik(&mut self, n: u32) {
        let (d, k) = (self.d.clone(), self.kunci_lagu.clone());
        self.kerja(
            move || {
                let v = lirik::find(&d);
                let l = if v["status"] == "ok" { lirikan::urai(v["lrc"].as_str().unwrap_or(""), &v["words"]) } else { vec![] };
                (teks(&v, "status"), l)
            },
            move |a, (s, l)| {
                if a.kunci_lagu != k {
                    return;
                }
                #[cfg(feature = "uji")]
                println!("lirik {s} {} baris, lagu sudah jalan {:.1} detik, percobaan {}", l.len(), a.mentah() / 1000.0, n + 1);
                if !l.is_empty() {
                    a.ket.clear();
                    a.tandai(true);
                    return a.lirik.isi(l);
                }
                a.ket = match s.as_str() {
                    "plain" => "lyrics aren't synced yet",
                    "instrumental" => "instrumental",
                    "error" => "couldn't load lyrics, trying again",
                    _ => "no lyrics yet",
                }
                .into();
                if n == 0 {
                    a.lirik.isi(lirikan::urai(&format!("[00:00.00] {}", a.d.title), &Value::Null))
                }
                if s == "error" && n < 5 {
                    // Sinyal yang tersendat biasanya pulih sebentar lagi.
                    a.tunda([1500, 3000, 8000, 15_000, 30_000][n as usize], move |a| {
                        if a.kunci_lagu == k {
                            a.muat_lirik(n + 1)
                        }
                    })
                }
            },
        )
    }
    pub fn pasang_latar(&mut self, l: gambar::Latar) {
        let Some(buram) = self.k.jadikan(&l.buram) else { return };
        let awan = l.awan.iter().filter_map(|m| self.k.jadikan(m)).collect();
        self.st.utama = l.utama;
        self.warna_tepi();
        self.latar_lama = self.latar.take();
        self.latar = Some(LatarLayar { buram, awan, warna: l.warna });
        self.latar_sejak = Instant::now()
    }
    fn pasang_cover(&mut self, m: &Mentah) {
        if m.w >= 500 {
            self.tandai(false)
        }
        self.cover_lama = self.cover.take();
        self.cover = self.k.jadikan(m);
        self.cover_mini = self.k.jadikan(&gambar::kecilkan(m, 120));
        self.cover_sejak = Instant::now()
    }
    fn cover_baru(&mut self) {
        let Some(b) = kunci(&self.p.kecil).clone() else { return self.cover_id = 0 };
        let (id, d) = (self.cover_id, self.d.clone());
        let b2 = b.clone();
        // Cover dari Spotify sudah 640 titik, jadi langsung dipasang; ukuran aslinya menyusul tanpa terasa.
        let langsung = soloist::nyala();
        if langsung {
            let b = b.clone();
            self.kerja(move || crate::cover::siap(&soloist::gambar_kini(), true).and_then(|b| gambar::buka(&b, 900).ok()).or_else(|| gambar::buka(&b, 900).ok()), move |a, m| {
                if let Some(m) = m.filter(|_| a.cover_id == id && a.cover_punya != id) {
                    a.cover_punya = id;
                    a.pasang_cover(&m)
                }
            })
        }
        self.kerja(move || gambar::buka(&b2, 300).ok().map(|m| (gambar::latar(&m), m)), move |a, r| {
            let Some((l, m)) = r.filter(|_| a.cover_id == id) else { return };
            a.pasang_latar(l);
            if langsung {
                return;
            }
            // Versi kecil baru dipakai kalau versi besarnya belum juga datang.
            a.tunda(3000, move |a| {
                if a.cover_id == id && a.cover.as_ref().is_none_or(|_| a.cover_sejak.elapsed().as_millis() > 3100) {
                    a.pasang_cover(&m)
                }
            })
        });
        self.kerja(move || gambar::cover_besar(&d, &b), move |a, m| {
            if let Some(m) = m.filter(|_| a.cover_id == id) {
                // Gambarnya sama, cuma lebih tajam: diganti tanpa memudar.
                let sama = std::mem::replace(&mut a.cover_punya, id) == id;
                let (lama, sejak) = (a.cover_lama.clone(), a.cover_sejak);
                a.pasang_cover(&m);
                if sama && langsung {
                    (a.cover_lama, a.cover_sejak) = (lama, sejak)
                }
            }
        })
    }

    /// Alamat lagu yang jalan, sudah disukai atau belum, dan dari playlist mana.
    pub fn kini_tunda(&mut self, ms: u64) {
        self.no_kini += 1;
        self.kini_ke(ms, self.no_kini, 0)
    }
    fn kini_ke(&mut self, ms: u64, no: u32, n: u64) {
        if !self.ada_lagu() || self.d.iklan > 0 {
            return;
        }
        let k = self.kunci_lagu.clone();
        let ms = ms.max(self.kini_pada.saturating_duration_since(Instant::now()).as_millis() as u64);
        self.tunda(ms, move |a| {
            if a.kunci_lagu != k || a.no_kini != no {
                return;
            }
            a.tanya(cari::sekarang, move |a, v| {
                if a.kunci_lagu != k || a.no_kini != no {
                    return;
                }
                if salah(&v).is_some() || v["u"].is_null() {
                    // Lagu dari berkas sendiri memang tidak punya alamat, jadi tidak ditanyakan selamanya.
                    if n < 8 {
                        a.kini_ke(2500 + n * 1500, no, n + 1)
                    }
                    return;
                }
                // Spotify masih menyebut lagu sebelumnya.
                if n < 2 && !teks(&v, "n").is_empty() && teks(&v, "n") != a.d.title && a.uri != teks(&v, "u") {
                    return a.kini_ke(900, no, n + 1);
                }
                let baru = a.uri != teks(&v, "u");
                (a.uri, a.dari, a.hati) = (teks(&v, "u"), teks(&v, "dari"), v["suka"] == true);
                if a.hati {
                    a.disukai.insert(a.uri.clone());
                } else {
                    a.disukai.remove(&a.uri);
                }
                if baru {
                    let d = a.dari.clone();
                    let b = a.data.as_ref();
                    let asal = a.pustaka.iter().chain(b.into_iter().flat_map(|b| b.untuk.iter().chain(&b.mix))).find(|x| x.n == d && !x.lagu()).cloned();
                    if let Some(x) = asal {
                        a.catat(&x)
                    }
                    a.catat(&Item { u: a.uri.clone(), n: a.d.title.clone(), a: a.d.artist.clone(), ..Default::default() })
                }
                a.muat_info();
                a.muat_antre();
                if baru {
                    a.langkah_pintar()
                }
            })
        })
    }
    pub fn muat_antre(&mut self) {
        if !self.panel || !self.ada_lagu() {
            return;
        }
        self.tanya(cari::antrean, |a, v| {
            if salah(&v).is_none() {
                a.antrean = butir(&v["lagu"])
            }
        })
    }
    pub fn muat_info(&mut self) {
        if !self.panel || self.uri.is_empty() || self.info.u == self.uri {
            return;
        }
        let u = self.uri.clone();
        self.info = Info { u: u.clone(), ..Default::default() };
        let u2 = u.clone();
        self.tanya(move || cari::info(&u2), move |a, v| {
            if a.uri != u {
                return;
            }
            if salah(&v).is_some() {
                return a.info.u.clear();
            }
            a.info.artis = butir(&v["a"]);
            a.info.album = v["al"].is_object().then(|| Item::dari(&v["al"])).map(|x| Rc::new(Item { g: teks(&v, "g"), ..(*x).clone() }));
            let m = &v["m"];
            let angka = |k: &str| m[k].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
            let nada = teks(m, "key");
            let l = [
                (if u.contains(":episode:") { "Podcast" } else { "Album" }, a.info.album.as_ref().map_or(String::new(), |x| x.n.clone())),
                ("Released", tanggal(&teks(m, "release_date"))),
                ("Plays", if angka("total_plays") > 0.0 { ringkas(angka("total_plays") as u64) } else { String::new() }),
                ("Tempo", if angka("bpm") > 0.0 { format!("{} BPM", angka("bpm").round()) } else { String::new() }),
                ("Key", if nada.is_empty() { nada } else { format!("{nada} {}", teks(m, "mode")) }),
                ("Genre", teks(m, "genres")),
            ];
            a.info.baris = l.into_iter().filter(|x| !x.1.is_empty()).collect();
            let Some(x) = a.info.artis.first().cloned() else { return };
            let (n, au, u2) = (x.n.clone(), x.u.clone(), u.clone());
            a.tanya(move || cari::info(&au), move |a, v| {
                if a.uri == u && salah(&v).is_none() {
                    a.info.foto = teks(&v, "g");
                    a.info.pendengar = v["m"]["monthly_listeners"].as_str().and_then(|x| x.parse().ok()).map_or(String::new(), |n: u64| ringkas(n) + " monthly listeners");
                    a.info.cerita = polos(v["d"].as_str().unwrap_or(""))
                }
            });
            // Playlist buatan Spotify tidak muncul di pencarian Web API, jadi tidak perlu ditanyakan.
            if soloist::nyala() {
                return;
            }
            a.tanya(move || cari::cari(&n, "playlist"), move |a, v| {
                if a.uri == u2 {
                    a.info.mirip = butir(&v["playlist"]).into_iter().filter(|x| x.a == "Spotify").take(4).collect()
                }
            })
        })
    }
    pub fn baca_volume(&mut self) {
        self.no_volume += 1;
        self.volume_ke(self.no_volume)
    }
    fn volume_ke(&mut self, no: u32) {
        self.tanya(cari::volume, move |a, v| match v["v"].as_f64() {
            _ if a.no_volume != no => {}
            Some(v) if a.tarik != Some(Tarik::Volume) && a.kirim_v.is_none() => a.volume = (v / 100.0) as f32,
            None if salah(&v).is_some() => a.tunda(3000, move |a| {
                if a.no_volume == no {
                    a.volume_ke(no)
                }
            }),
            _ => {}
        })
    }
    pub fn atur_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        if self.kirim_v.is_none() {
            self.kirim_v = Some(Instant::now());
            self.tunda(220, |a| {
                a.kirim_v = None;
                let i = (a.volume * 100.0).round() as usize;
                a.atur("volume", "", "", "", i, |_, _| {})
            })
        }
    }

    // ---------- riwayat: dicatat sendiri di laptop, karena riwayat Spotify tidak bisa dibaca ----------
    pub fn riwayat(&self) -> Vec<Isi> {
        butir(&self.setelan["riwayat"])
    }
    pub fn catat(&mut self, x: &Item) {
        // Liked Songs selalu ada di pustaka, dan alamatnya beda di tiap mesin.
        if x.u.is_empty() || x.n.is_empty() || x.u == crate::web::SUKA {
            return;
        }
        let mut l = self.riwayat();
        l.retain(|y| y.u != x.u);
        l.insert(0, Rc::new(x.clone()));
        let (mut a, mut b) = (0, 0);
        l.retain(|y| {
            let n = if y.lagu() { &mut a } else { &mut b };
            *n += 1;
            *n <= 40
        });
        self.setelan["riwayat"] = l.iter().map(|x| x.json()).collect::<Vec<_>>().into();
        self.simpan_setelan()
    }
    pub fn pintasan(&self) -> Vec<Isi> {
        let mut ada = HashSet::new();
        let b = self.data.as_ref();
        let l = self.riwayat();
        self.pustaka
            .iter()
            .filter(|x| x.suka)
            .chain(l.iter().filter(|x| !x.putaran()))
            .chain(&self.pustaka)
            .chain(b.into_iter().flat_map(|b| b.untuk.iter().chain(&b.artis)))
            .filter(|x| !x.folder() && !buatan_spotify(x) && ada.insert(x.u.clone()))
            .take(8)
            .map(|x| self.pustaka.iter().find(|p| p.u == x.u).unwrap_or(x).clone())
            .collect()
    }

    // ---------- memutar ----------
    pub fn putar(&mut self, x: &Item, id: u64, antre: bool, dari: Option<Isi>) {
        if self.sibuk.is_some() {
            return;
        }
        self.sibuk = Some(id);
        if self.h().k == K::Cari && self.rumah && !antre {
            self.catat_cari(x)
        }
        // Playlist yang sama dengan yang sedang jalan cukup dilompati; playlist lain dipindah dulu supaya sesudahnya lanjut dari sana.
        let asal = dari.as_ref().filter(|d| soloist::nyala() || !self.ada_lagu() || d.n != self.dari).map_or(String::new(), |d| d.u.clone());
        let c = if !x.putaran() { Some(x.clone()) } else { dari.map(|d| (*d).clone()) };
        if let Some(c) = c {
            self.catat(&c)
        }
        let (p, u) = (self.p.clone(), x.u.clone());
        #[cfg(feature = "uji")]
        let kerja = move || {
            if crate::fitur::tiruan() {
                return cari::putar(&p, &u, antre, &asal);
            }
            println!("putar {u} antre={antre} dari={asal} {}", p.dengar.load(std::sync::atomic::Ordering::Relaxed));
            String::from("{}")
        };
        #[cfg(not(feature = "uji"))]
        let kerja = move || cari::putar(&p, &u, antre, &asal);
        self.tanya(kerja, |a, v| {
            a.sibuk = None;
            match salah(&v) {
                Some(e) => a.kabari(e),
                // Lagunya bisa sama tapi playlistnya lain; Windows tidak mengabarkan itu.
                None => a.kini_tunda(1000),
            }
        })
    }

    // ---------- akun dan pustaka ----------
    pub fn muat_akun(&mut self) {
        self.no_akun += 1;
        self.akun_ke(self.no_akun)
    }
    fn akun_ke(&mut self, no: u32) {
        self.tanya(cari::profil, move |a, v| {
            if a.no_akun != no {
                return;
            }
            if salah(&v).is_some() || v["id"].is_null() {
                return a.tunda(4000, move |a| {
                    if a.no_akun == no {
                        a.akun_ke(no)
                    }
                });
            }
            let o = Orang { id: teks(&v, "id"), n: teks(&v, "n"), g: teks(&v, "g"), premium: v["paket"] == "premium" };
            let ganti = pasang_akun(&mut a.setelan, &o.id);
            if ganti.is_some() {
                a.simpan_setelan()
            }
            let beda = ganti == Some(true) || a.orang.as_ref().is_some_and(|l| l.id != o.id);
            a.orang = Some(o);
            if beda {
                a.mulai_lagi()
            }
        })
    }
    /// Keluar dari akun ini: semua catatannya di laptop dihapus.
    pub fn lupakan_akun(&mut self) {
        let id = teks(&self.setelan, "akun");
        for k in PER_AKUN {
            self.setelan[k] = Value::Null
        }
        if let Some(m) = self.setelan["akun_lain"].as_object_mut() {
            m.remove(&id);
        }
        self.setelan["akun"] = Value::Null;
        self.simpan_setelan()
    }
    /// Akun atau mesin suaranya diganti: isi beranda dan koleksinya ikut ganti.
    pub fn mulai_lagi(&mut self) {
        self.angkatan.fetch_add(1, Relaxed);
        self.pustaka.clear();
        self.data = None;
        self.disukai.clear();
        self.mengirim_suka.clear();
        self.milik.clear();
        self.ket_mix.clear();
        self.sorotan = usize::MAX;
        self.lkp = Default::default();
        self.st.rilis.clear();
        self.st.episode.clear();
        (self.hati, self.info, self.uri) = (false, Info::default(), String::new());
        self.antrean.clear();
        self.tutup_opsi();
        if self.dialog.as_ref().is_some_and(|d| !matches!(d.bentuk, Bentuk::Siap(_))) {
            (self.dialog, self.fokus) = (None, Fokus::Tidak)
        }
        self.cari = Isian::default();
        self.hal = vec![Halaman::default()];
        self.di = 0;
        self.muat = false;
        self.muat_beranda();
        self.kini_tunda(600)
    }
    pub fn muat_pustaka(&mut self) {
        self.tanya_akun(cari::pustaka, |a, v| a.pasang_pustaka(&v));
    }
    fn pasang_pustaka(&mut self, v: &Value) {
        if salah(v).is_none() {
            self.pustaka = butir(&v["isi"]);
            self.muat_suka();
            self.muat_isi_pl(false)
        }
    }
    fn muat_suka(&mut self) {
        let no = self.suka_versi;
        self.tanya_akun(cari::semua_suka, move |a, v| {
            if a.suka_versi != no || !a.mengirim_suka.is_empty() {
                return a.tunda(900, |a| a.muat_suka()); // ada yang baru saja diklik, jadi daftar ini sudah usang
            }
            if let Some(l) = v.as_array() {
                a.disukai = l.iter().filter_map(|x| x.as_str().map(String::from)).collect();
                if !a.uri.is_empty() {
                    a.hati = a.disukai.contains(&a.uri)
                }
            }
        })
    }
    /// Artis yang paling sering muncul di playlist sendiri; dihitung sekali sehari, dipakai untuk memilih mix.
    pub fn muat_beranda(&mut self) {
        if self.muat || self.d.putus {
            return;
        }
        self.muat = true;
        let (lagu, lama) = (self.riwayat().iter().filter(|x| x.lagu()).map(|x| x.a.clone()).collect::<Vec<_>>(), self.setelan["artis"].clone());
        let tx = self.kirim.clone();
        let (angkatan, no) = (self.angkatan.clone(), self.angkatan.load(Relaxed));
        std::thread::spawn(move || {
            let basi = || angkatan.load(Relaxed) != no;
            // Diperiksa lagi waktu dijalankan, karena akunnya bisa ganti sementara ini masih mengantre.
            let lapor = |f: Tugas| {
                let _ = tx.send(Box::new(move |a: &mut App| {
                    if a.angkatan.load(Relaxed) == no {
                        f(a)
                    }
                }));
                jendela::bangunkan()
            };
            let mut p = nilai(cari::pustaka());
            for i in 0..24 {
                let Some(e) = salah(&p) else { break };
                let web = soloist::nyala();
                let m = if i < 18 && !web { "Starting Spotify...".into() } else { e };
                lapor(Box::new(move |a| a.pesan_awal(&m)));
                if web {
                    break; // jatah permintaannya terbatas, jadi tidak dicoba terus-menerus
                }
                std::thread::sleep(Duration::from_millis(900)); // Spotify baru dibuka, butuh beberapa detik
                if basi() {
                    return;
                }
                p = nilai(cari::pustaka())
            }
            if salah(&p).is_some() {
                return lapor(Box::new(|a| {
                    a.muat = false;
                    a.tunda(if soloist::nyala() { 45_000 } else { 8000 }, |a| a.muat_beranda())
                }));
            }
            let l: Vec<String> = p["isi"].as_array().into_iter().flatten().map(|x| teks(x, "u")).collect();
            lapor(Box::new(move |a| {
                a.pesan_awal("");
                a.pasang_pustaka(&p)
            }));
            let kunci = l.join(",");
            let jam = kini() / 1000;
            let mut artis: Vec<String> = lama["l"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
            if lama["kunci"] != json!(kunci) || jam - lama["w"].as_i64().unwrap_or(0) > 86_400 || artis.is_empty() {
                let mut n: HashMap<String, usize> = HashMap::new();
                let mut tambah = |a: &str, w: usize| {
                    let x = a.split(", ").next().unwrap_or("");
                    if !x.is_empty() {
                        *n.entry(x.into()).or_default() += w
                    }
                };
                for u in l.iter().filter(|u| u.contains(":playlist:") && !soloist::nyala()).take(4) {
                    nilai(cari::isi(u, 0))["lagu"].as_array().into_iter().flatten().for_each(|x| tambah(x["a"].as_str().unwrap_or(""), 1))
                }
                lagu.iter().for_each(|x| tambah(x, 3));
                let mut n: Vec<_> = n.into_iter().collect();
                n.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                artis = n.into_iter().take(8).map(|x| x.0).collect();
                let s = json!({"kunci": kunci, "w": jam, "l": artis});
                lapor(Box::new(move |a| {
                    a.setelan["artis"] = s;
                    a.simpan_setelan()
                }))
            }
            for i in 0..4 {
                if basi() {
                    return;
                }
                let v = nilai(cari::beranda(&artis.join("|")));
                if salah(&v).is_none() || i == 3 || soloist::nyala() {
                    return lapor(Box::new(move |a| {
                        a.muat = false;
                        a.kapan = Instant::now();
                        a.data = Some(Beranda { untuk: saran(&v["untuk"]), mix: saran(&v["mix"]), artis: butir(&v["artis"]), radio: saran(&v["radio"]), podcast: butir(&v["podcast"]) });
                        a.muat_rak();
                        if v["kurang"] == true {
                            a.tunda(300_000, |a| a.muat_beranda())
                        }
                    }));
                }
                std::thread::sleep(Duration::from_millis(2500))
            }
        });
    }
    fn pesan_awal(&mut self, t: &str) {
        for h in self.hal.iter_mut().filter(|h| h.k == K::Awal) {
            h.pesan = t.into()
        }
    }
    /// Jendela kembali dipakai: yang bisa berubah dari luar diperiksa lagi.
    pub fn kembali(&mut self) {
        self.muat_akun();
        self.muat_pustaka();
        self.kini_tunda(200);
        self.tunda(400, |a| a.baca_volume());
        if self.kapan.elapsed().as_secs() > 3600 {
            self.muat_beranda()
        }
    }

    // ---------- berpindah halaman ----------
    pub fn h(&mut self) -> &mut Halaman {
        &mut self.hal[self.di]
    }
    fn cari_hal(&mut self, id: u64) -> Option<&mut Halaman> {
        self.hal.iter_mut().find(|h| h.id == id)
    }
    pub fn pindah(&mut self, h: Halaman) -> u64 {
        self.urut += 1;
        self.hal.truncate(self.di + 1);
        self.hal.push(Halaman { id: self.urut, ..h });
        if self.hal.len() > 30 {
            self.hal.remove(0);
        }
        self.di = self.hal.len() - 1;
        self.tutup_opsi();
        self.buka_saring(false);
        self.lepas_pilihan();
        self.ganti_hal();
        self.rumah = true;
        self.masuk = 0.0;
        if self.hal[self.di].k != K::Cari {
            self.cari = Isian::default();
            self.fokus = Fokus::Tidak
        }
        self.urut
    }
    pub fn mundur_hal(&mut self) -> bool {
        self.ke_hal(self.di.wrapping_sub(1))
    }
    pub fn maju_hal(&mut self) -> bool {
        self.ke_hal(self.di + 1)
    }
    fn ke_hal(&mut self, i: usize) -> bool {
        if i >= self.hal.len() {
            return false;
        }
        self.di = i;
        self.ganti_hal();
        self.buka_saring(false);
        self.lepas_pilihan();
        self.cari = Isian::baru(&self.hal[i].q);
        self.fokus = Fokus::Tidak;
        self.masuk = 0.0;
        true
    }
    pub fn ke_awal(&mut self) {
        if self.h().k == K::Awal {
            self.h().g.ke = 0.0
        } else {
            self.pindah(Halaman::default());
        }
        self.rumah = true
    }
    pub fn ke_jelajah(&mut self) {
        if self.h().k != K::Jelajah {
            self.pindah(Halaman { k: K::Jelajah, judul: "Browse all".into(), ..Default::default() });
        }
        self.rumah = true
    }
    pub fn buka(&mut self, x: &Isi) {
        if x.putaran() || x.u.is_empty() {
            return;
        }
        if x.folder() {
            return self.buka_tutup_folder(&x.u);
        }
        if self.h().k == K::Isi && self.h().x.u == x.u {
            self.rumah = true;
            if self.h().lagu.is_empty() && self.h().bagian.is_empty() && !self.h().sibuk {
                let (id, x) = (self.h().id, self.h().x.clone());
                self.isi_hal(id, x) // tadi gagal dimuat
            }
            return;
        }
        if self.h().k == K::Cari && self.rumah {
            self.catat_cari(x)
        }
        let mut x = x.clone();
        if let Some(p) = self.pustaka.iter().find(|p| p.u == x.u) {
            x = p.clone()
        }
        let id = self.pindah(Halaman { k: K::Isi, judul: x.n.clone(), pesan: "Loading...".into(), suka: x.suka, x: x.clone(), ..Default::default() });
        self.isi_hal(id, x)
    }
    fn isi_hal(&mut self, id: u64, x: Isi) {
        let j = x.j().to_string();
        let u = x.u.clone();
        let u2 = u.clone();
        self.tanya(move || cari::tersimpan(&u2), move |a, v| {
            let y = v[&u] == true;
            if let Some(h) = a.cari_hal(id) {
                h.simpan = y
            }
        });
        let (u2, j2) = (x.u.clone(), j.clone());
        self.tanya(move || cari::info(&u2), move |a, v| {
            let Some(h) = a.cari_hal(id) else { return };
            if salah(&v).is_some() {
                return;
            }
            let mut x = (*h.x).clone();
            if x.g.is_empty() {
                x.g = teks(&v, "g")
            }
            if x.n.is_empty() {
                x.n = teks(&v, "n")
            }
            h.judul = x.n.clone();
            let g = x.g.clone();
            h.x = Rc::new(x);
            let m = &v["m"];
            match j2.as_str() {
                "artist" => {
                    h.sub = m["monthly_listeners"].as_str().and_then(|x| x.parse().ok()).map_or(String::new(), |n: u64| ringkas(n) + " monthly listeners");
                    h.tentang = polos(v["d"].as_str().unwrap_or(""))
                }
                "playlist" => {}
                _ => {
                    h.artis = butir(&v["a"]);
                    if j2 == "album" {
                        h.tentang = teks(m, "copyright")
                    }
                    h.sub = [tanggal(&teks(m, "release_date")), teks(m, "genres")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" • ");
                    if j2 == "show" {
                        h.ket = polos(v["d"].as_str().unwrap_or(""))
                    }
                }
            }
            a.warnai(id, g);
            if j2 == "album" {
                a.album_lain(id)
            }
        });
        if !x.g.is_empty() {
            self.warnai(id, x.g.clone())
        }
        if j == "artist" {
            let n = x.n.clone();
            let n2 = n.clone();
            self.tanya(move || cari::suka_artis(&n2), move |a, v| {
                if let Some(h) = a.cari_hal(id) {
                    h.suka_artis = butir(&v["lagu"])
                }
            });
            return self.kerja(
                move || {
                    std::thread::scope(|s| ["track", "album", "artist"].map(|t| s.spawn(|| nilai(cari::cari(&n, t)))).map(|j| j.join().unwrap_or(Value::Null)))
                },
                move |a, [l, b, d]| {
                    let Some(h) = a.cari_hal(id) else { return };
                    if let Some(e) = salah(&l) {
                        return h.pesan = e;
                    }
                    let n = h.x.n.clone();
                    let punya = |v: &Value| butir(v).into_iter().filter(|y| y.a.split(", ").any(|a| a == n)).collect::<Vec<_>>();
                    h.bagian = [
                        bagian("Popular", punya(&l["lagu"]).into_iter().take(10).collect(), Rupa::Daftar),
                        bagian("Discography", punya(&b["album"]), Rupa::Jajar),
                        bagian("Fans also like", serupa(&n, butir(&d["artis"])), Rupa::Jajar),
                    ]
                    .into_iter()
                    .flatten()
                    .collect();
                    h.pesan = if h.bagian.is_empty() { "Couldn't find songs, but the Play button still works.".into() } else { String::new() };
                    h.disko = punya(&b["album"]);
                    h.disko_k = (9, 0);
                    let l = h.disko.clone();
                    a.minta(&l)
                },
            );
        }
        self.lagi(id)
    }
    /// Album lain dari artis yang sama, di bawah daftar lagunya.
    fn album_lain(&mut self, id: u64) {
        let Some(x) = self.cari_hal(id).and_then(|h| h.artis.first().cloned()) else { return };
        let n = x.n.clone();
        let n2 = n.clone();
        self.tanya(move || cari::cari(&n2, "album"), move |a, v| {
            let Some(h) = a.cari_hal(id) else { return };
            let u = h.x.u.clone();
            h.bagian = bagian(&format!("More by {n}"), butir(&v["album"]).into_iter().filter(|y| y.u != u && y.a.split(", ").any(|a| a == n)).collect(), Rupa::Jajar).into_iter().collect();
            let l: Vec<Isi> = h.bagian.iter().flat_map(|b| b.l.clone()).collect();
            a.minta(&l)
        })
    }
    pub fn warnai(&mut self, id: u64, g: String) {
        if g.is_empty() || self.cari_hal(id).is_none_or(|h| h.warna.is_some()) {
            return;
        }
        self.kerja(move || gambar::warna_utama(&g), move |a, w| {
            if let Some(h) = a.cari_hal(id) {
                h.warna = w
            }
        })
    }
    /// Ambil 100 lagu berikutnya untuk halaman itu.
    pub fn lagi(&mut self, id: u64) {
        let Some(h) = self.cari_hal(id) else { return };
        if h.sibuk || h.sudah > 0 && h.sudah >= h.jumlah || h.jeda.is_some_and(|j| j > Instant::now()) {
            return;
        }
        let n = h.sudah;
        self.muat_lagu(id, n)
    }
    /// Isi halaman itu mungkin berubah: ambil lagi dari awal.
    pub fn segarkan_hal(&mut self, id: u64) {
        let Some(h) = self.cari_hal(id) else { return };
        if h.sibuk {
            return h.ulang = true;
        }
        h.segar = None;
        self.muat_lagu(id, 0)
    }
    fn muat_lagu(&mut self, id: u64, n: usize) {
        let Some(h) = self.cari_hal(id) else { return };
        h.sibuk = true;
        let u = h.x.u.clone();
        self.tanya(move || cari::isi(&u, n), move |a, v| {
            let orang = a.orang.as_ref().map_or(String::new(), |o| o.n.clone());
            let id_orang = a.orang.as_ref().map_or(String::new(), |o| o.id.clone());
            let Some(h) = a.hal.iter_mut().find(|h| h.id == id) else { return };
            h.sibuk = false;
            if std::mem::take(&mut h.ulang) {
                return a.segarkan_hal(id);
            }
            h.versi += 1;
            if let Some(e) = salah(&v) {
                h.segar = None;
                h.jeda = Some(Instant::now() + Duration::from_secs(4));
                if h.lagu.is_empty() {
                    h.pesan = e
                } else if n == 0 {
                    a.kabari(e)
                }
                return;
            }
            h.jeda = None;
            let pl = h.x.j() == "playlist";
            let mut lagu = butir(&v["lagu"]);
            let jumlah = v["jumlah"].as_u64().unwrap_or(0) as usize;
            let mut awal = n;
            if n == 0 && h.lagu.len() > lagu.len() && jumlah > lagu.len() && !lagu.is_empty() || h.segar.is_some() {
                let kosong = lagu.is_empty();
                let mut l = h.segar.take().unwrap_or_default();
                l.append(&mut lagu);
                if l.len() < h.lagu.len() && l.len() < jumlah && !kosong {
                    let n = l.len();
                    h.segar = Some(l);
                    return a.muat_lagu(id, n);
                }
                (lagu, awal) = (l, 0)
            }
            if awal == 0 {
                h.lagu.clear();
                h.suka = v["suka"] == true;
                h.punya = pl && !h.suka && v["punya"] == true;
                h.publik = v["publik"] == true;
                if pl {
                    a.milik.insert(h.x.u.clone(), h.punya);
                }
                if h.judul.is_empty() {
                    h.judul = teks(&v, "n")
                }
                if pl {
                    h.ket = polos(v["ket"].as_str().unwrap_or(""));
                    h.ket_link = crate::setara::potongan(v["ket"].as_str().unwrap_or(""));
                    let p = teks(&v, "pemilik");
                    h.sub = if h.suka || h.punya || p == id_orang { orang } else if h.x.a.is_empty() { p } else { h.x.a.clone() }
                }
            }
            h.jumlah = jumlah;
            h.sudah = (awal + lagu.len()).max(awal + 100);
            let g = if pl { String::new() } else { h.x.g.clone() };
            h.lagu.extend(lagu.into_iter().map(|x| if x.g.is_empty() && !g.is_empty() { Rc::new(Item { g: g.clone(), ..(*x).clone() }) } else { x }));
            h.pesan = if h.jumlah > 0 {
                String::new()
            } else if h.punya {
                "It's quiet in here. Find a song, then drag it onto this playlist on the left.".into()
            } else {
                "Nothing here yet.".into()
            };
            // Gambar dan durasinya diminta sekaligus, jadi sudah siap waktu digulir.
            let l: Vec<Isi> = h.lagu.iter().skip(awal).cloned().collect();
            if awal == 0 && a.h().id == id {
                a.lkp.pilih.clear()
            }
            for x in l {
                a.rinci(&x);
            }
        })
    }
    pub fn segarkan(&mut self) {
        let h = self.h();
        if h.k == K::Isi && h.x.j() != "artist" {
            let id = h.id;
            self.segarkan_hal(id)
        }
    }
    pub fn semua(&mut self, judul: &str, l: Vec<Isi>) {
        self.pindah(Halaman { k: K::Semua, judul: judul.into(), bagian: bagian(judul, l, Rupa::Kotak).into_iter().collect(), ..Default::default() });
    }
    pub fn genre(&mut self, g: &'static str) {
        let id = self.pindah(Halaman { k: K::Genre, judul: g.into(), pesan: "Loading...".into(), ..Default::default() });
        self.tanya(move || cari::cari(g, "playlist"), move |a, v| {
            let Some(h) = a.cari_hal(id) else { return };
            let l = saran(&v["playlist"]);
            h.pesan = salah(&v).unwrap_or(if l.is_empty() { "No results found.".into() } else { String::new() });
            h.bagian = bagian(g, l, Rupa::Kotak).into_iter().collect()
        })
    }
    pub fn cari_ubah(&mut self) {
        let t = self.cari.teks();
        // Tautan Spotify yang ditempel di kotak cari langsung dibuka.
        if let Some(u) = crate::setara::tautan(&t) {
            self.cari = Isian::default();
            self.fokus = Fokus::Tidak;
            return self.buka_tautan(&u);
        }
        self.tunda(if t.trim().is_empty() { 0 } else { 320 }, move |a| {
            if a.cari.teks() == t {
                a.cari_lagu(None)
            }
        })
    }
    pub fn cari_lagu(&mut self, jenis: Option<&'static str>) {
        let q = self.cari.teks().trim().to_string();
        if q.is_empty() {
            if self.h().k == K::Cari {
                self.mundur_hal();
                self.fokus = Fokus::Cari
            }
            return;
        }
        if self.h().k != K::Cari {
            let f = self.fokus;
            self.pindah(Halaman { k: K::Cari, pesan: "Searching...".into(), ..Default::default() });
            self.fokus = f
        }
        let h = self.h();
        if let Some(j) = jenis {
            h.jenis = j.into()
        }
        if h.q == q && jenis.is_none() && !h.bagian.is_empty() {
            return;
        }
        h.q = q.clone();
        let (id, j) = (h.id, h.jenis.clone());
        let (q2, j2) = (q.clone(), j.clone());
        self.tanya(move || cari::cari(&q2, &j2), move |a, v| {
            let Some(h) = a.cari_hal(id) else { return };
            if h.q != q || h.jenis != j {
                return;
            }
            let satu = !j.is_empty();
            h.bagian = [("track", "Songs", "lagu"), ("artist", "Artists", "artis"), ("album", "Albums", "album"), ("playlist", "Playlists", "playlist"), ("show", "Podcasts", "podcast"), ("episode", "Episodes", "episode")]
                .into_iter()
                .filter(|x| !satu || x.0 == j)
                .filter_map(|(k, n, p)| {
                    let mut l = butir(&v[p]);
                    let daftar = k == "track" || k == "episode" && satu;
                    if daftar && !satu {
                        l.truncate(6)
                    }
                    bagian(n, l, if daftar { Rupa::Daftar } else if satu { Rupa::Kotak } else { Rupa::Jajar })
                })
                .collect();
            // Hasil teratas: yang namanya sama persis dengan yang diketik, atau lagu pertama.
            let l = |k: &str| butir(&v[k]);
            let k = q.to_lowercase();
            h.x = if satu {
                Isi::default()
            } else {
                let sama = ["artis", "album", "playlist"].into_iter().find_map(|k2| l(k2).into_iter().take(6).find(|x| x.n.to_lowercase() == k && (k2 != "playlist" || x.a == "Spotify")));
                sama.or_else(|| l("lagu").into_iter().next()).or_else(|| l("artis").into_iter().next()).unwrap_or_default()
            };
            h.g = Gulir::default();
            h.pesan = salah(&v).unwrap_or(if h.bagian.is_empty() { "No results found. Try a different search.".into() } else { String::new() })
        })
    }

    // ---------- mengubah akun: suka, playlist, antrean ----------
    pub fn atur(&mut self, a: &'static str, u: &str, l: &str, n: &str, i: usize, lalu: impl FnOnce(&mut App, Value) + Send + 'static) {
        let (u, l, n, x) = (u.to_string(), l.to_string(), n.to_string(), a);
        #[cfg(feature = "uji")]
        if a != "suka" && !crate::fitur::boleh_uji(if a == "semua" { &l } else { &u }) {
            return println!("atur {a} {u} {l} {n} {i}");
        }
        self.tanya(move || cari::atur(a, &u, &l, &n, i), move |a, v| match salah(&v) {
            Some(e) => a.kabari(e),
            None => {
                lalu(a, v);
                if ["tambah", "buang", "semua"].contains(&x) {
                    a.tunda(1200, |a| a.muat_isi_pl(true))
                }
            }
        })
    }
    /// Suka = masuk Liked Songs. Memasukkan ke playlist tidak sama dengan suka.
    pub fn sukai(&mut self, u: &str) {
        self.pasang_suka(u, !self.disukai.contains(u));
        // Klik cepat berkali-kali: cukup satu yang dikirim, dan yang terakhir menyusul sesudahnya.
        if self.mengirim_suka.insert(u.into()) {
            self.kirim_suka(u.into())
        }
    }
    fn pasang_suka(&mut self, u: &str, y: bool) {
        self.suka_versi += 1;
        if y {
            self.disukai.insert(u.into());
        } else {
            self.disukai.remove(u);
        }
        if self.uri == u {
            self.hati = y
        }
        self.segarkan_ceklis()
    }
    fn kirim_suka(&mut self, u: String) {
        let (y, l) = (self.disukai.contains(&u), u.clone());
        self.tanya_akun(move || cari::atur("suka", "", &l, if y { "1" } else { "0" }, 0), move |a, v| {
            a.suka_versi += 1;
            if let Some(e) = salah(&v) {
                a.mengirim_suka.remove(&u);
                if a.disukai.contains(&u) == y {
                    a.pasang_suka(&u, !y);
                }
                return a.kabari(e);
            }
            if a.disukai.contains(&u) != y {
                return a.kirim_suka(u);
            }
            a.mengirim_suka.remove(&u);
            a.kabari(if y { "Added to Liked Songs" } else { "Removed from Liked Songs" });
            a.muat_pustaka();
            if a.h().suka {
                a.segarkan()
            }
        })
    }
    pub fn simpan_hal(&mut self) {
        let h = self.h();
        h.simpan = !h.simpan;
        let (id, u) = (h.id, h.x.u.clone());
        if self.mengirim_suka.insert(u.clone()) {
            self.kirim_simpan(id, u)
        }
    }
    fn kirim_simpan(&mut self, id: u64, u: String) {
        let Some(y) = self.cari_hal(id).map(|h| h.simpan) else {
            self.mengirim_suka.remove(&u);
            return;
        };
        let l = u.clone();
        self.tanya_akun(move || cari::atur("suka", "", &l, if y { "1" } else { "0" }, 0), move |a, v| {
            if let Some(e) = salah(&v) {
                a.mengirim_suka.remove(&u);
                if let Some(h) = a.cari_hal(id) {
                    h.simpan = !y
                }
                return a.kabari(e);
            }
            if a.cari_hal(id).is_some_and(|h| h.simpan != y) {
                return a.kirim_simpan(id, u);
            }
            a.mengirim_suka.remove(&u);
            a.kabari(if y { "Added to Your Library" } else { "Removed from Your Library" });
            a.tunda(900, |a| a.muat_pustaka())
        })
    }
    pub fn buang(&mut self, x: &Item) {
        let h = self.h();
        let (id, pl, n, Some(i)) = (h.id, h.x.u.clone(), h.judul.clone(), x.p) else { return };
        let l = x.u.clone();
        self.atur("buang", &pl.clone(), &x.u, "", i, move |a, _| {
            if let Some(h) = a.cari_hal(id) {
                h.versi += 1;
                h.lagu = h.lagu.iter().filter(|y| y.p != Some(i)).map(|y| if y.p > Some(i) { Rc::new(Item { p: y.p.map(|p| p - 1), ..(**y).clone() }) } else { y.clone() }).collect();
                h.jumlah = h.jumlah.saturating_sub(1);
                h.sudah = h.sudah.saturating_sub(1);
                if !h.lagu.iter().any(|y| y.u == l) {
                    a.catat_isi(&pl, &[Rc::new(Item { u: l.clone(), ..Default::default() })], false)
                }
            }
            a.lepas_pilihan();
            let urung: Aksi = Rc::new(move |a: &mut App| {
                a.kabar = None;
                let p2 = pl.clone();
                a.atur("tambah", &pl, &l, &i.to_string(), 0, move |a, _| {
                    a.kabari("Restored");
                    if a.h().x.u == p2 {
                        a.segarkan()
                    }
                })
            });
            a.kabar = Some((format!("Removed from {n}"), Some(urung), Instant::now() + Duration::from_secs(8)))
        })
    }
    pub fn buka_dialog(&mut self, judul: &str, isi: &str, bentuk: Bentuk, f: impl Fn(&mut App, String) + 'static) {
        self.tutup_opsi();
        self.fokus = if matches!(bentuk, Bentuk::Tanya(..) | Bentuk::Ada(..)) { Fokus::Tidak } else { Fokus::Nama };
        // Nama yang sudah ada tidak dipilih semua, supaya tidak terhapus tidak sengaja.
        let mut isian = Isian::baru(isi);
        isian.s = isian.k;
        self.dialog = Some(Dialog { judul: judul.into(), isian, aksi: Rc::new(f), bentuk })
    }

    // ---------- menu ----------
    pub fn tutup_opsi(&mut self) -> bool {
        if self.fokus == Fokus::Menu {
            self.fokus = Fokus::Tidak
        }
        self.opsi.take().is_some()
    }
    pub fn buka_opsi(&mut self, q: Kotak, kanan: bool, pemilik: u64, isi: Vec<Pilih>) {
        if pemilik != 0 && self.opsi.as_ref().is_some_and(|o| o.pemilik == pemilik) {
            self.opsi = None;
            return;
        }
        self.opsi = Some(Opsi { x: if kanan { q.kanan() } else { q.x }, y: q.bawah(), tt: q.h, kanan, isi, orang: false, pemilik, untuk: String::new(), ceklis: vec![], cari: false, g: Gulir::default(), muncul: 0.0 })
    }
    pub fn menu_lagu(&mut self, x: &Isi, antre: bool, q: Kotak, kanan: bool, pemilik: u64) {
        let mut l = vec![];
        let y = x.clone();
        let buat = |t: &str, f: fn(&mut App, &Isi)| {
            let y = y.clone();
            pilihan(t, move |a| f(a, &y))
        };
        // Soloist cuma bisa menambah ke antrean, tidak bisa mengurutkan atau membuangnya.
        let web = soloist::nyala();
        if x.lagu() && !antre && !web {
            l.push(buat("Play next", |a, x| {
                a.atur("berikut", "", &x.u, "", 0, |a, _| {
                    a.kabari("Playing next");
                    a.muat_antre()
                })
            }))
        }
        if antre && !web && x.i.is_some_and(|i| i > 0) {
            l.push(buat("Move to next", |a, x| a.atur("antrenaik", "", &x.u, "", x.i.unwrap_or(0), |a, _| a.muat_antre())))
        }
        l.push(buat("Add to queue", |a, x| {
            a.atur("antre", "", &x.u, "", 0, |a, _| {
                a.kabari("Added to queue");
                a.muat_antre()
            })
        }));
        if antre && !web {
            l.push(buat("Remove from queue", |a, x| a.atur("antrebuang", "", &x.u, "", x.i.unwrap_or(0), |a, _| a.muat_antre())))
        }
        if x.lagu() {
            let mut p = buat("Add to playlist", |a, x| a.isi_ceklis(vec![x.clone()]));
            p.tetap = true;
            l.push(p);
            l.push(buat(if self.disukai.contains(&x.u) { "Remove from Liked Songs" } else { "Save to Liked Songs" }, |a, x| a.sukai(&x.u)));
            fn cari_info(a: &mut App, x: &Isi, album: bool) {
                let (u, g) = (x.u.clone(), x.g.clone());
                a.tanya(move || cari::info(&u), move |a, v| {
                    let y = if album { Item { g, ..(*Item::dari(&v["al"])).clone() } } else { (*Item::dari(&v["a"][0])).clone() };
                    if y.u.is_empty() {
                        a.kabari(if album { "Couldn't find the album" } else { "Couldn't find the artist" })
                    } else {
                        a.buka(&Rc::new(y))
                    }
                })
            }
            if x.a.contains(", ") {
                // Lebih dari satu artis: pilih dulu yang mana.
                let mut p = buat("Go to artist", |a, x| {
                    a.isi_opsi(vec![judul("Loading...")]);
                    let Some(o) = &mut a.opsi else { return };
                    o.untuk = x.u.clone();
                    let (u, u2) = (x.u.clone(), x.u.clone());
                    a.tanya(move || cari::info(&u), move |a, v| {
                        if a.opsi.as_ref().is_none_or(|o| o.untuk != u2) {
                            return;
                        }
                        let l = butir(&v["a"]);
                        if let [x] = &l[..] {
                            return a.buka(x);
                        }
                        let mut m = vec![judul(if l.is_empty() { "Couldn't find the artist" } else { "Artists" })];
                        m.extend(l.into_iter().map(|x| {
                            let y = x.clone();
                            let mut p = pilihan(x.n.clone(), move |a| a.buka(&y));
                            p.x = Some(x);
                            p
                        }));
                        a.isi_opsi(m)
                    })
                });
                p.tetap = true;
                l.push(p)
            } else {
                l.push(buat("Go to artist", |a, x| cari_info(a, x, false)))
            }
            l.push(buat("Go to album", |a, x| cari_info(a, x, true)));
            if self.boleh_radio() {
                l.push(buat("Go to song radio", |a, x| a.ke_radio(x)))
            }
        } else if x.j() == "episode" {
            l.push(buat("Go to podcast", |a, x| a.ke_album(x)))
        }
        l.push(buat("Copy link", |a, x| a.salin_tautan(x)));
        if x.lagu() {
            let mut p = buat("Copy details", |a, x| {
                let l = a.menu_salin(x);
                a.isi_opsi(l)
            });
            p.tetap = true;
            l.push(p)
        }
        if !antre && x.p.is_some() && self.h().punya {
            if x.p > Some(0) {
                l.push(buat("Move to top", |a, x| a.urutkan(x.p.unwrap_or(0), 0)))
            }
            if self.h().sudah >= self.h().jumlah && x.p < self.h().lagu.last().and_then(|y| y.p) {
                l.push(buat("Move to bottom", |a, x| {
                    let n = a.h().lagu.last().and_then(|y| y.p).map_or(0, |p| p + 1);
                    a.urutkan(x.p.unwrap_or(0), n)
                }))
            }
            l.push(buat("Remove from this playlist", |a, x| a.buang(x)))
        }
        if !antre && self.rumah && self.h().k == K::Isi && self.h().lagu.iter().any(|y| y.u == x.u && y.p == x.p) {
            l.push(buat("Select songs", |a, x| a.lkp.pilih = vec![x.clone()]))
        }
        self.buka_opsi(q, kanan, pemilik, l)
    }
    pub fn salin_tautan(&mut self, x: &Item) {
        let t = crate::setara::alamat_web(&x.u);
        self.kabari(if jendela::salin(&t) { "Link copied to clipboard" } else { "Couldn't copy the link" })
    }
    pub fn menu_alat(&mut self, q: Kotak, id: u64) {
        self.buka_opsi(q, true, id, vec![judul("Looking for devices...")]);
        if self.opsi.is_none() {
            return;
        }
        self.tanya(cari::perangkat, move |a, v| {
            let isi = match salah(&v) {
                Some(e) => vec![judul(e)],
                None => std::iter::once(judul("Connect"))
                    .chain(v["alat"].as_array().into_iter().flatten().map(|d| {
                        let (n, alat, aktif) = (teks(d, "n"), teks(d, "id"), d["aktif"] == true);
                        let mut p = pilihan(if d["ini"] == true { format!("{n} (this computer)") } else { n.clone() }, move |a| {
                            if aktif {
                                return;
                            }
                            let n = n.clone();
                            a.atur("pindahalat", "", "", &alat, 0, move |a, _| {
                                a.kabari(format!("Playing on {n}"));
                                a.tunda(1200, |a| a.baca_volume())
                            })
                        });
                        p.nyala = aktif;
                        p
                    }))
                    .chain(a.menu_jam(&v["jam"]))
                    .collect(),
            };
            if let Some(o) = a.opsi.as_mut().filter(|o| o.pemilik == id) {
                o.isi = isi
            }
        })
    }
    pub fn menu_akun(&mut self, q: Kotak, id: u64) {
        let profil = |t: &str, k: &'static str| {
            pilihan(t, move |a| {
                a.atur("spotify", "", "", "", 0, move |a, _| {
                    std::thread::spawn(crate::hemat::tampilkan);
                    if !k.is_empty() {
                        a.kabari(k)
                    }
                })
            })
        };
        if soloist::nyala() {
            let mut l = vec![pilihan("Settings", |a| a.buka_setelan())];
            l.extend(self.menu_mesin());
            self.buka_opsi(q, true, id, l);
            if let Some(o) = &mut self.opsi {
                o.orang = self.orang.is_some()
            }
            return;
        }
        let mut l = vec![profil("View profile in Spotify", ""), profil("Switch account", "Log out in Spotify and sign in with the other account. Halofy will follow.")];
        l.extend(self.menu_spotify());
        l.push(pilihan("Settings", |a| a.buka_setelan()));
        l.push(pilihan("Play without the Spotify app", |a| a.siap_buka()));
        self.buka_opsi(q, true, id, l);
        if let Some(o) = &mut self.opsi {
            o.orang = self.orang.is_some()
        }
    }
    pub fn menu_lain(&mut self, q: Kotak, id: u64) {
        let mut l = vec![pilihan(if self.penuh { "Exit full screen" } else { "Full screen" }, |a| a.layar_penuh())];
        if self.ada_lagu() {
            l.extend(self.menu_dengar());
            l.push(judul("Lyrics layout"));
            for (n, v) in [("Center", Letak::Tengah), ("Left", Letak::Kiri), ("Lyrics only", Letak::Lirik), ("Cover only", Letak::Cover)] {
                let mut p = pilihan(n, move |a| {
                    a.letak = v;
                    a.lirik.bersih();
                    a.simpan_setelan();
                    a.buka_lirik()
                });
                p.nyala = self.letak == v;
                l.push(p)
            }
        }
        self.buka_opsi(q, true, id, l)
    }
    pub fn layar_penuh(&mut self) {
        jendela::minta_penuh(!self.penuh)
    }
    pub fn buka_lirik(&mut self) {
        if self.ada_lagu() {
            self.rumah = false;
            self.fokus = Fokus::Tidak;
            self.wara = Instant::now();
            self.lirik.bersih()
        }
    }
    pub fn atur_panel(&mut self, buka: bool, antre: bool) {
        (self.panel, self.panel_antre) = (buka, antre);
        self.simpan_setelan();
        if buka {
            self.muat_antre();
            self.muat_info()
        }
    }
    /// Tombol Esc: tutup yang paling atas dulu.
    pub fn mundur(&mut self) {
        if self.st.luncur.take().is_some() || self.st.besar.take().is_some() {
            return;
        }
        if let Some(d) = self.dialog.take() {
            if let Bentuk::Siap(_) = d.bentuk {
                self.siap_tutup()
            }
            return self.fokus = Fokus::Tidak;
        }
        if self.tutup_opsi() {
            return;
        }
        if self.rumah && (self.lepas_pilihan() | std::mem::take(&mut self.st.garis)) {
            return;
        }
        if self.fokus == Fokus::Sisi {
            self.lkp.cari_sisi = false;
            return self.fokus = Fokus::Tidak;
        }
        if self.saring_buka && self.rumah {
            return self.buka_saring(false);
        }
        if self.fokus != Fokus::Tidak {
            return self.fokus = Fokus::Tidak;
        }
        if self.penuh {
            return self.layar_penuh();
        }
        if !self.rumah {
            return self.rumah = true;
        }
        self.mundur_hal();
    }
    pub fn dialog_simpan(&mut self) {
        let Some(d) = &self.dialog else { return };
        let n = d.isian.teks().trim().to_string();
        if let Bentuk::Siap(_) = d.bentuk {
            return self.siap_lanjut(n);
        }
        if let Bentuk::Lompat = d.bentuk {
            return self.lompat_pilih();
        }
        if let Bentuk::Tombol = d.bentuk {
            self.dialog = None;
            return;
        }
        if n.is_empty() && !matches!(d.bentuk, Bentuk::Tanya(..) | Bentuk::Ada(..)) {
            return;
        }
        self.fokus = Fokus::Tidak;
        let Some(d) = self.dialog.take() else { return };
        match d.bentuk {
            Bentuk::Rincian(r) => self.simpan_rincian(n, *r),
            _ => (d.aksi)(self, n),
        }
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn catatan_per_akun() {
        let mut s = json!({"riwayat": ["a1"], "dicari": ["a2"], "tema": 1});
        // Pertama kali: catatan yang sudah ada jadi milik akun ini.
        assert_eq!(pasang_akun(&mut s, "a"), Some(false));
        assert_eq!((pasang_akun(&mut s, "a"), &s["riwayat"]), (None, &json!(["a1"])));
        // Akun lain mulai kosong, tapi setelan tampilannya tetap.
        assert_eq!(pasang_akun(&mut s, "b"), Some(true));
        assert!(s["riwayat"].is_null() && s["dicari"].is_null() && s["tema"] == 1);
        s["riwayat"] = json!(["b1"]);
        // Kembali ke akun pertama: catatannya balik lagi.
        assert_eq!(pasang_akun(&mut s, "a"), Some(true));
        assert_eq!((&s["riwayat"], &s["dicari"], &s["akun_lain"]["b"]["riwayat"]), (&json!(["a1"]), &json!(["a2"]), &json!(["b1"])));
        // Keluar dari akun a, lalu b masuk lagi.
        for k in PER_AKUN {
            s[k] = Value::Null
        }
        s["akun"] = Value::Null;
        assert_eq!(pasang_akun(&mut s, "b"), Some(true));
        assert_eq!((&s["riwayat"], s["akun_lain"].as_object().map(|m| m.len())), (&json!(["b1"]), Some(0)));
    }
    #[test]
    fn berkas_ditulis_utuh() {
        let d = std::env::temp_dir().join(format!("halo-uji-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.json");
        for t in ["satu", "dua yang lebih panjang", "x"] {
            simpan(&f, t).unwrap();
            assert_eq!(std::fs::read_to_string(&f).unwrap(), t)
        }
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1); // berkas sementaranya tidak tertinggal
        std::fs::remove_dir_all(&d).unwrap()
    }
}
