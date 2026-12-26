// Lirik di layar: waktu tiap kata, susunan baris, dan geraknya.
use crate::kanvas::{campur, gaya, kotak, matriks, putih, Gaya, Kanvas, Kotak, Teks};
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

pub struct Kata {
    pub w: String,
    t: f64,
    d: f64,
}
#[derive(Default)]
pub struct Baris {
    pub t: f64,
    pub s: String,
    akhir: f64,
    lead: f64,
    pub reff: bool,
    w: Vec<Kata>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Letak {
    Tengah,
    Kiri,
    Lirik,
    Cover,
}

pub fn urai(txt: &str, kata: &Value) -> Vec<Baris> {
    static WAKTU: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(\d+):(\d+)(?:[.:](\d+))?\]").unwrap());
    static TANDA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[[^\]]*\]").unwrap());
    let mut l: Vec<Baris> = vec![];
    for b in txt.trim_start_matches('\u{feff}').lines() {
        let s = TANDA.replace_all(b, "").trim().to_string();
        for m in WAKTU.captures_iter(b) {
            let n = |i: usize| m.get(i).and_then(|x| x.as_str().parse::<f64>().ok()).unwrap_or(0.0);
            let pecah = m.get(3).and_then(|x| format!("0.{}", x.as_str()).parse::<f64>().ok()).unwrap_or(0.0);
            l.push(Baris { t: (n(1) * 60.0 + n(2) + pecah) * 1000.0, s: s.clone(), ..Default::default() })
        }
    }
    l.sort_by(|a, b| a.t.total_cmp(&b.t));
    let mut asli: Vec<(f64, Vec<Value>)> = kata.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_array()?.clone()))).collect();
    gabung_latar(&mut l, &mut asli);
    let kunci = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>();
    let mut n: HashMap<String, usize> = HashMap::new();
    for b in l.iter().filter(|b| !b.s.is_empty()) {
        *n.entry(kunci(&b.s)).or_default() += 1
    }
    let puncak = l.iter().filter(|b| b.s.split_whitespace().count() > 2).map(|b| n[&kunci(&b.s)]).max().unwrap_or(1);
    for i in 0..l.len() {
        let c = if l[i].s.is_empty() { 0 } else { n[&kunci(&l[i].s)] };
        let akhir = l.get(i + 1).map_or(l[i].t + 6000.0, |b| b.t);
        let lead = if i > 0 { ((l[i].t - l[i - 1].t) * 0.18).min(300.0) } else { 0.0 }; // naik sedikit lebih awal
        let b = &mut l[i];
        (b.akhir, b.lead, b.reff) = (akhir, lead, puncak > 1 && c > 1 && c as f64 >= puncak as f64 * 0.6);
        let ws: Vec<&str> = b.s.split_whitespace().collect();
        let tot: f64 = ws.iter().map(|w| w.chars().count() as f64 + 2.0).sum();
        let dur = (akhir - b.t).min((tot * 95.0).max(700.0)) * 0.86;
        let mut a = 0.0;
        b.w = ws
            .iter()
            .map(|w| {
                let r = Kata { w: w.to_string(), t: b.t + dur * a / tot, d: 0.0 };
                a += w.chars().count() as f64 + 2.0;
                r
            })
            .collect();
        // Waktu per kata yang asli, kalau lagunya punya.
        if !b.s.is_empty() {
            let r = asli.iter().find(|x| (x.0 - b.t.round()).abs() < 0.5).or_else(|| asli.iter().find(|x| (x.0 - b.t).abs() < 30.0));
            if let Some((_, r)) = r {
                b.w = r.iter().filter_map(|x| Some(Kata { t: x[0].as_f64()?, w: x[1].as_str()?.into(), d: 0.0 })).collect()
            }
        }
        for j in 0..b.w.len() {
            let nx = b.w.get(j + 1).map_or(akhir.min(b.w[j].t + (b.w[j].w.chars().count() as f64 * 85.0).max(260.0)), |x| x.t);
            b.w[j].d = (nx - b.w[j].t).clamp(120.0, 900.0)
        }
    }
    tuntas(&mut l);
    l
}
/// Sahutan pendek vokal latar kadang ditulis di barisnya sendiri, padahal nyaris tidak terdengar. Baris seperti itu
/// disatukan ke baris sebelumnya, jadi tampil kecil di bawahnya dan tidak menggantikan vokal utamanya.
fn gabung_latar(l: &mut Vec<Baris>, asli: &mut Vec<(f64, Vec<Value>)>) {
    let penuh = |s: &str| s.starts_with('(') && s.ends_with(')') && s.matches('(').count() == s.matches(')').count();
    let mut i = 1;
    while i < l.len() {
        let (a, b) = (&l[i - 1], &l[i]);
        let ada = |t: f64| asli.iter().position(|x| (x.0 - t.round()).abs() < 0.5);
        let (ia, ib) = (ada(a.t), ada(b.t));
        // Waktu per katanya harus lengkap di keduanya, atau tidak ada sama sekali.
        if penuh(&b.s) && b.s.split_whitespace().count() <= 5 && !a.s.is_empty() && !penuh(&a.s) && b.t - a.t < 6000.0 && ia.is_some() == ib.is_some() {
            if let (Some(ia), Some(ib)) = (ia, ib) {
                let t = std::mem::take(&mut asli[ib].1);
                asli[ia].1.extend(t);
                asli.remove(ib);
            }
            let b = l.remove(i);
            l[i - 1].s += &format!(" {}", b.s)
        } else {
            i += 1
        }
    }
}
/// Kata terakhir sering baru mulai sesaat sebelum baris berikutnya: baris berikutnya menunggu sebentar sampai kata itu terisi.
fn tuntas(l: &mut [Baris]) {
    for i in 0..l.len().saturating_sub(1) {
        let (a, b) = l.split_at_mut(i + 1);
        let (l, b) = (&mut a[i], &mut b[0]);
        let n = l.w.len();
        if n == 0 {
            continue;
        }
        let di = latar(&l.w).contains(&true);
        let akhir = l.w[n - 1].t;
        let (isi, tahan) = if di { (160.0, 60.0) } else { (110.0, 40.0) };
        let bawah: f64 = if di { if b.akhir - b.t < 1500.0 { -60.0 } else { -120.0 } } else { b.lead.min(110.0) };
        b.lead = bawah.max(b.lead.min(b.t - (akhir + isi + tahan)));
        let batas = b.t - b.lead - tahan;
        if akhir - (batas - isi) > 0.0 {
            // Rapatkan kata-kata di sekitar 0,9 detik terakhir, urutannya tetap.
            let p = l.t.max((akhir - 900.0).min(batas - isi - 300.0));
            let k = ((batas - isi - p) / (akhir - p)).max(0.0);
            for o in l.w.iter_mut().filter(|o| o.t > p) {
                o.t = p + (o.t - p) * k
            }
        }
        for j in 0..n {
            let nx = if j < n - 1 { l.w[j + 1].t } else { batas };
            let o = &mut l.w[j];
            o.d = o.d.min((nx - o.t).max(isi)).min(batas - o.t).max(90.0)
        }
    }
}
/// Suara latar = kata di dalam kurung. Kalau satu baris isinya suara latar semua, baris itu tetap jadi baris utama.
fn latar(w: &[Kata]) -> Vec<bool> {
    let mut buka = false;
    let o: Vec<bool> = w
        .iter()
        .map(|k| {
            let awal = k.w.contains('(');
            let di = buka || awal;
            buka |= awal;
            if k.w.contains(')') {
                buka = false
            }
            di
        })
        .collect();
    if buka || o.iter().all(|x| *x) {
        vec![false; w.len()]
    } else {
        o
    }
}

// ---------- susunan ----------
struct Huruf {
    x: f32,
    y: f32,
    t: Rc<Teks>,
    /// Kata ke berapa di barisnya; None = tidak ikut diisi.
    j: Option<usize>,
    latar: bool,
}
struct Susunan {
    l: Vec<Huruf>,
    h: f32,
    /// Tinggi bagian utama, tanpa suara latar.
    hm: f32,
    u: f32,
}
const SELA: f32 = 0.235;
fn besar(u: f32) -> Gaya {
    Gaya { rapat: -0.022, tinggi: 1.16, baris: 0, ..gaya(u, 800) }
}
/// Bagi kata ke beberapa baris; `rata` = lebar tiap baris dibuat seimbang.
fn bungkus(w: &[(f32, f32)], maks: f32, rata: bool) -> Vec<Vec<usize>> {
    let bagi = |m: f32| {
        let (mut o, mut x): (Vec<Vec<usize>>, f32) = (vec![vec![]], 0.0);
        for (i, (l, s)) in w.iter().enumerate() {
            if x > 0.0 && x + s + l > m {
                o.push(vec![]);
                x = 0.0
            }
            x += if x > 0.0 { s + l } else { *l };
            o.last_mut().unwrap().push(i)
        }
        o
    };
    let a = bagi(maks);
    if !rata || a.len() < 2 {
        return a;
    }
    let (mut lo, mut hi) = (maks / a.len() as f32 * 0.6, maks);
    for _ in 0..9 {
        let m = (lo + hi) / 2.0;
        if bagi(m).len() <= a.len() {
            hi = m
        } else {
            lo = m
        }
    }
    bagi(hi)
}
fn susun(k: &Kanvas, b: &Baris, lebar: f32, tinggi: f32, atas: f32, tengah: bool) -> Susunan {
    const U: f32 = 60.0;
    let di = latar(&b.w);
    let teks: Vec<String> = b.w.iter().zip(&di).map(|(o, d)| if *d { let t = o.w.replace(['(', ')'], ""); if o.w.contains(')') { t.trim_end_matches([',', '.', ';']).into() } else { t } } else { o.w.clone() }).collect();
    let lw: Vec<f32> = teks.iter().map(|t| k.susun(t, besar(U), f32::INFINITY).w / U).collect();
    let utama: Vec<usize> = (0..b.w.len()).filter(|i| !di[*i]).collect();
    let adl: Vec<usize> = (0..b.w.len()).filter(|i| di[*i]).collect();
    let bagi = |u: f32| {
        let a = bungkus(&utama.iter().map(|i| (lw[*i] * u, SELA * u)).collect::<Vec<_>>(), lebar, tengah);
        let v = (u * 0.42).max(15.0);
        let c = bungkus(&adl.iter().map(|i| (lw[*i] * v, if b.w[*i].w.contains('(') { v } else { SELA * v })).collect::<Vec<_>>(), lebar, tengah);
        let hm = a.len() as f32 * u * 1.16;
        let h = hm + if adl.is_empty() { 0.0 } else { v * 0.4 + c.len() as f32 * v * 1.25 };
        (a, c, v, hm, h)
    };
    // Ukuran huruf tetap sama, baru mengecil kalau barisnya kepanjangan.
    let muat = |u: f32| bagi(u).4 <= tinggi && utama.iter().all(|i| lw[*i] * u <= lebar);
    let mut u = atas;
    if tengah && !muat(u) {
        let (mut lo, mut hi) = (14.0, u);
        for _ in 0..9 {
            let m = (lo + hi) / 2.0;
            if muat(m) {
                lo = m
            } else {
                hi = m
            }
        }
        u = lo
    }
    let (a, c, v, hm, h) = bagi(u);
    let mut l = vec![];
    for (kel, bagian, u, dasar, tl, lt) in [(&utama, a, u, 0.0, 1.16, false), (&adl, c, v, hm + v * 0.4, 1.25, true)] {
        for (r, isi) in bagian.iter().enumerate() {
            let sela = |n: usize| if n == 0 { 0.0 } else if lt && b.w[kel[isi[n]]].w.contains('(') { u } else { SELA * u };
            let tot: f32 = isi.iter().enumerate().map(|(n, i)| lw[kel[*i]] * u + sela(n)).sum();
            let mut x = if tengah { (lebar - tot) / 2.0 } else { 0.0 };
            for (n, i) in isi.iter().enumerate() {
                x += sela(n);
                let j = kel[*i];
                l.push(Huruf { x, y: dasar + r as f32 * u * tl, t: k.susun(&teks[j], Gaya { tinggi: tl, ..besar(u) }, f32::INFINITY), j: Some(j), latar: lt });
                x += lw[j] * u
            }
        }
    }
    Susunan { l, h, hm, u }
}

/// Susunan sederhana untuk cuplikan: rata kiri, satu ukuran, suara latar tetap di dalam barisnya.
fn susun_polos(k: &Kanvas, b: &Baris, lebar: f32, u: f32) -> Susunan {
    let g = Gaya { tinggi: 1.27, ..besar(u) };
    let t: Vec<Rc<Teks>> = b.w.iter().map(|o| k.susun(&o.w, g, f32::INFINITY)).collect();
    let baris = bungkus(&t.iter().map(|t| (t.w, SELA * u)).collect::<Vec<_>>(), lebar, false);
    let mut l = vec![];
    for (r, isi) in baris.iter().enumerate() {
        let mut x = 0.0;
        for j in isi {
            l.push(Huruf { x, y: r as f32 * u * 1.27, t: t[*j].clone(), j: Some(*j), latar: false });
            x += t[*j].w + SELA * u
        }
    }
    let h = baris.len() as f32 * u * 1.27;
    Susunan { l, h, hm: h, u }
}

/// Kurva gerak: cepat di awal, melandai di akhir.
pub fn landai(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}
fn lembut(t: f32) -> f32 {
    // Mendekati cubic-bezier(.35,.1,.15,1)
    let t = t.clamp(0.0, 1.0);
    let a = t * t * (3.0 - 2.0 * t);
    campur(a, landai(t), (t * 1.6).min(1.0))
}
struct Baring {
    i: Option<usize>,
    s: Susunan,
    dari: (f32, f32, f32),
    ke: (f32, f32, f32),
    mulai: f64,
    lama: f64,
    tunda: f64,
    utama: bool,
    baru: bool,
}
impl Baring {
    fn kini(&self, n: f64) -> (f32, f32, f32) {
        let t = |tunda: f64| ((n - self.mulai - tunda) / self.lama.max(1.0)) as f32;
        let (e, o) = (lembut(t(self.tunda)), landai(t(0.0)));
        (campur(self.dari.0, self.ke.0, e), campur(self.dari.1, self.ke.1, e), campur(self.dari.2, self.ke.2, o))
    }
}
#[derive(Default)]
pub struct Lirikan {
    pub l: Vec<Baris>,
    cur: Option<i32>,
    tampil: Vec<Baring>,
    pergi: Vec<(Baring, f64)>,
    daftar: Vec<(usize, f32, Susunan)>,
    geser: Option<f32>,
    /// Daftarnya sedang digulir sendiri, jadi berhenti mengikuti lagu.
    pub bebas: Option<f32>,
    batas: (f32, f32),
    /// Baris yang terlihat dan waktunya, supaya bisa diklik.
    pub kena: Vec<(Kotak, f64)>,
    ukuran: (f32, f32, u8),
    /// Cuplikan di panel kanan: baris yang tampil, yang baru pergi, baris saat ini, lebar, dan tingginya.
    cup: (Vec<Baring>, Vec<(Baring, f64)>, Option<i32>, f32, f32),
    /// Seberapa tampak bar di bawah (0..1); daftar lirik memudar sebelum menyentuhnya.
    pub bar: f32,
}
impl Lirikan {
    pub fn isi(&mut self, l: Vec<Baris>) {
        self.l = l;
        self.bersih()
    }
    pub fn bersih(&mut self) {
        self.cur = None;
        self.daftar.clear();
        self.geser = None;
        self.bebas = None;
        self.tampil.clear();
        self.pergi.clear();
        self.cup = Default::default()
    }
    /// Roda mouse di layar lirik; cuma berlaku kalau liriknya berbentuk daftar.
    pub fn gulir(&mut self, d: f32) {
        if let Some(g) = self.bebas.or(self.geser).filter(|_| !self.daftar.is_empty()) {
            self.bebas = Some((g - d).clamp(self.batas.0, self.batas.1))
        }
    }
    fn di(&self, p: f64) -> i32 {
        self.l.iter().take_while(|b| b.t - b.lead <= p).count() as i32 - 1
    }
    pub fn reff(&self, p: f64) -> bool {
        self.l.get(self.di(p).max(0) as usize).is_some_and(|b| b.reff && !b.s.is_empty())
    }
    /// Berapa milidetik lagi baris berikutnya mulai.
    pub fn berikut(&self, p: f64) -> Option<f64> {
        self.l.get((self.di(p) + 1) as usize).map(|b| b.t - b.lead - p)
    }
    /// Ada kata yang sedang terisi, jadi layar perlu digambar lebih sering.
    pub fn terisi(&self, p: f64) -> bool {
        self.l.get(self.di(p).max(0) as usize).is_some_and(|b| b.w.iter().any(|k| p >= k.t - 60.0 && p <= k.t + k.d + 60.0))
    }

    /// Cuplikan kecil: baris sekarang dan dua berikutnya, sama besar dan rata kiri, dengan gerakan yang sama seperti layar lirik.
    /// Mengembalikan tinggi yang dibutuhkan, dan benar kalau masih ada yang bergerak.
    pub fn cuplikan(&mut self, k: &Kanvas, q: Kotak, p: f64, n: f64, geser: bool) -> (f32, bool) {
        const U: f32 = 18.5;
        const SELANG: f32 = 9.0;
        if self.cup.3 != q.w {
            self.cup = (vec![], vec![], None, q.w, 0.0)
        }
        let i = self.di(p);
        if self.cup.2 != Some(i) {
            let awal = self.cup.2.is_none();
            self.cup.2 = Some(i);
            let b = usize::try_from(i).ok().and_then(|i| self.l.get(i)).filter(|b| !b.s.is_empty());
            let lama = if geser { 140.0 } else { b.map_or(620.0, |b| ((b.akhir - b.t - 400.0) * 0.5).clamp(240.0, 620.0)) };
            let mut mau = vec![b.map(|_| i as usize)];
            mau.extend(self.l.iter().enumerate().skip((i + 1).max(0) as usize).filter(|x| !x.1.s.is_empty()).take(2).map(|x| Some(x.0)));
            let mut sisa = std::mem::take(&mut self.cup.0);
            let mut y = 0.0;
            for (j, m) in mau.into_iter().enumerate() {
                let mut x = sisa.iter().position(|x| x.i == m).map(|j| sisa.remove(j)).unwrap_or_else(|| {
                    let s = match m {
                        Some(i) => susun_polos(k, &self.l[i], q.w, U),
                        None => {
                            let t = k.susun("♪", besar(U), q.w);
                            Susunan { h: U * 1.27, hm: U * 1.27, u: U, l: vec![Huruf { x: 0.0, y: 0.0, t, j: None, latar: false }] }
                        }
                    };
                    Baring { i: m, s, dari: (0.0, 1.0, 0.0), ke: (0.0, 1.0, 0.0), mulai: n, lama, tunda: 0.0, utama: false, baru: true }
                });
                let ke = (y, 1.0, if j < 2 { 1.0 } else { 0.62 });
                x.dari = if awal { ke } else if x.baru { (y + U * 1.3, 1.0, 0.0) } else { x.kini(n) };
                (x.ke, x.tunda, x.mulai, x.lama, x.utama) = (ke, 50.0, n, lama, j == 0);
                y += x.s.h + SELANG;
                self.cup.0.push(x)
            }
            // Yang baru berangkat tepat di atas atau di bawah tetangganya, lalu semuanya bergerak bersama: tidak pernah bertabrakan.
            let l = &mut self.cup.0;
            if !awal {
                let e = l.iter().position(|x| !x.baru).unwrap_or(0);
                for j in (0..e).rev() {
                    l[j].dari.0 = l[j + 1].dari.0 - l[j].s.h - SELANG
                }
                for j in e + 1..l.len() {
                    if l[j].baru {
                        l[j].dari.0 = l[j - 1].dari.0 + l[j - 1].s.h + SELANG
                    }
                }
            }
            l.iter_mut().for_each(|x| x.baru = false);
            for x in sisa {
                self.cup.1.push((Baring { ke: x.kini(n), ..x }, n))
            }
            self.cup.4 = y
        }
        let mut gerak = false;
        self.cup.1.retain(|x| n - x.1 < 90.0);
        for (b, t) in &self.cup.1 {
            gerak = true;
            let (y, s, o) = b.ke;
            lukis(k, q, b, None, p, (y, s, o * (1.0 - ((n - t) / 90.0) as f32)))
        }
        for b in &self.cup.0 {
            gerak |= n - b.mulai < b.lama + b.tunda + 30.0;
            let (y, s, o) = b.kini(n);
            // Tanda jeda di sini seterang baris utama.
            lukis(k, q, b, b.i.map(|i| &self.l[i]), p, (y, s, if b.i.is_none() { o / 0.45 } else { o }))
        }
        k.pindah(None);
        (self.cup.4, gerak)
    }

    /// Gambar lirik di kotak q. Mengembalikan benar kalau masih ada yang bergerak.
    #[allow(clippy::too_many_arguments)]
    pub fn gambar(&mut self, k: &Kanvas, q: Kotak, layar: (f32, f32), letak: Letak, p: f64, n: f64, geser: bool) -> bool {
        if self.l.is_empty() || letak == Letak::Cover {
            return false;
        }
        let uk = (q.w, q.h, letak as u8);
        if self.ukuran != uk {
            self.ukuran = uk;
            self.bersih()
        }
        let i = self.di(p);
        self.kena.clear();
        if letak == Letak::Kiri {
            return self.gambar_daftar(k, q, layar, i, p);
        }
        let kecil = (layar.1 * 0.029).clamp(17.0, 34.0) * if letak == Letak::Lirik { 1.4 } else { 1.0 };
        if self.cur != Some(i) {
            self.cur = Some(i);
            let b = usize::try_from(i).ok().and_then(|i| self.l.get(i));
            let on = b.is_some_and(|b| !b.s.is_empty());
            let mut nx = self.l.iter().enumerate().skip((i + 1).max(0) as usize).find(|x| !x.1.s.is_empty()).map(|x| x.0);
            let (utama, lama) = if let (true, Some(b)) = (on, b) {
                if nx.is_some_and(|j| self.l[j].t - b.t >= 15_000.0) {
                    nx = None
                }
                (Some(i as usize), if geser { 140.0 } else { ((b.akhir - b.t - 400.0) * 0.5).clamp(240.0, 620.0) })
            } else {
                (None, 620.0)
            };
            self.atur(k, q, layar, letak, kecil, utama, nx, lama, n);
        }
        let mut gerak = false;
        self.pergi.retain(|x| n - x.1 < 90.0);
        for (b, t) in &self.pergi {
            gerak = true;
            let (y, s, o) = b.ke;
            lukis(k, q, b, None, p, (y, s, o * (1.0 - ((n - t) / 90.0) as f32)));
        }
        for b in &self.tampil {
            gerak |= n - b.mulai < b.lama + b.tunda + 30.0;
            lukis(k, q, b, b.i.map(|i| &self.l[i]), p, b.kini(n))
        }
        k.pindah(None);
        gerak
    }
    #[allow(clippy::too_many_arguments)]
    fn atur(&mut self, k: &Kanvas, q: Kotak, layar: (f32, f32), letak: Letak, kecil: f32, a: Option<usize>, b: Option<usize>, lama: f64, n: f64) {
        // a = baris utama, b = baris berikutnya. Sesudah baris terakhir layarnya dibiarkan kosong.
        let mau: Vec<usize> = a.into_iter().chain(b).collect();
        let mut sisa = std::mem::take(&mut self.tampil);
        let tinggi = (q.h - kecil * 2.2).min(q.h * 0.7);
        for m in &mau {
            let t = sisa.iter().position(|x| x.i == Some(*m)).map(|j| sisa.remove(j)).unwrap_or_else(|| {
                let b = &self.l[*m];
                let atas = (if letak == Letak::Lirik { (layar.1 * 0.125).min(layar.0 * 0.085) } else { (layar.1 * 0.082).min(layar.0 * 0.075) }) * if b.reff { 1.16 } else { 1.0 };
                let s = susun(k, b, q.w, tinggi, atas, true);
                Baring { i: Some(*m), s, dari: (0.0, 1.0, 0.0), ke: (0.0, 1.0, 0.0), mulai: n, lama, tunda: 0.0, utama: false, baru: true }
            });
            self.tampil.push(t)
        }
        for x in sisa {
            self.pergi.push((Baring { ke: x.kini(n), ..x }, n))
        }
        let skala = |b: &Baring| (kecil / b.s.u).clamp(0.35, 0.62);
        let ha = a.map_or(0.0, |_| self.tampil[0].s.h);
        let ib = if a.is_some() { 1 } else { 0 };
        let sela = if a.is_some() && self.tampil.len() > ib { kecil * 0.8 } else { 0.0 };
        // Baris berikutnya tidak boleh sampai tertutup bar di bawah.
        let zb = self.tampil.get(ib).map_or(1.0, |x| skala(x).min((q.h - ha - sela) / x.s.hm.max(1.0)).max(0.2));
        let hb = self.tampil.get(ib).map_or(0.0, |x| x.s.hm * zb);
        let y = ((q.h - ha - sela - hb) / 2.0).max(0.0);
        for (j, x) in self.tampil.iter_mut().enumerate() {
            let utama = a.is_some() && j == 0;
            let ke = if utama { (y, 1.0, 1.0) } else { (y + ha + sela, zb, 1.0) };
            x.dari = if x.baru { (ke.0 + kecil * 1.3, ke.1 * 0.92, 0.0) } else { x.kini(n) };
            x.tunda = if x.baru && !utama && a.is_some() { 160.0 } else { 50.0 };
            (x.ke, x.mulai, x.lama, x.utama, x.baru) = (ke, n, lama, utama, false)
        }
    }
    /// Tata letak kiri: lirik jadi daftar yang bergulir.
    fn gambar_daftar(&mut self, k: &Kanvas, q: Kotak, layar: (f32, f32), i: i32, p: f64) -> bool {
        let u = (layar.1 * 0.062).min(layar.0 * 0.035);
        if self.daftar.is_empty() {
            let mut y = 0.0;
            for (j, b) in self.l.iter().enumerate().filter(|x| !x.1.s.is_empty()) {
                let s = susun(k, b, q.w * 0.9, 9999.0, u, false);
                let h = s.h;
                self.daftar.push((j, y, s));
                y += h + u * 0.62
            }
        }
        let kini = usize::try_from(i).ok().filter(|i| self.l.get(*i).is_some_and(|b| !b.s.is_empty()));
        let di = self.daftar.iter().find(|x| x.0 as i32 >= i.max(0)).or(self.daftar.last());
        let ke = di.map_or(0.0, |x| layar.1 * 0.4 - x.1 - x.2.h / 2.0);
        self.batas = (layar.1 * 0.4 - self.daftar.last().map_or(0.0, |x| x.1), layar.1 * 0.4);
        let ke = self.bebas.unwrap_or(ke);
        let g = self.geser.map_or(ke, |g| g + (ke - g) * if self.bebas.is_some() { 0.3 } else { 0.13 });
        self.geser = Some(g);
        let bawah = campur(0.92, (layar.1 - 122.0) / layar.1, self.bar);
        for (j, y, s) in &self.daftar {
            let y = q.y + g + y;
            let t = (y + s.h / 2.0) / layar.1;
            // Memudar di atas dan bawah.
            let f = ((t - 0.04) / 0.2).clamp(0.0, 1.0) * ((bawah - t - s.h / 2.0 / layar.1 * self.bar) / 0.2).clamp(0.0, 1.0);
            if f <= 0.0 {
                continue;
            }
            // Baris di belakang tombol "Follow lyrics" dipudarkan.
            let f = if self.bebas.is_some() { f * ((layar.1 - 176.0 - y - s.h) / 24.0).clamp(0.0, 1.0) } else { f };
            if f > 0.2 {
                self.kena.push((kotak(q.x, y, q.w * 0.92, s.h), self.l[*j].t))
            }
            let on = kini == Some(*j);
            let z = if on { 1.09 } else { 1.0 };
            k.pindah(Some(matriks(z, z, q.x, y - s.h * (z - 1.0) / 2.0)));
            for h in &s.l {
                kata(k, h, h.j.and_then(|x| self.l[*j].w.get(x)), p, f * if on { 1.0 } else if self.bebas.is_some() { 0.6 } else { 0.34 }, on)
            }
        }
        k.pindah(None);
        (g - ke).abs() > 0.4
    }
}
fn kata(k: &Kanvas, h: &Huruf, o: Option<&Kata>, p: f64, a: f32, isi: bool) {
    let Some(o) = o.filter(|_| isi) else { return k.tulis_teks(&h.t, h.x, h.y, putih(a)) };
    let q = ((p - o.t) / o.d) as f32;
    let (redup, terang) = (putih(0.45 * a), putih(a));
    if q <= 0.0 {
        k.tulis_teks(&h.t, h.x, h.y, redup)
    } else if q >= 1.0 {
        k.tulis_teks(&h.t, h.x, h.y, terang)
    } else {
        let w = h.t.w.max(1.0);
        let e = h.x + w * (1.012 - 1.3 * (1.0 - q));
        if let Some(g) = k.gradasi((e, 0.0), (e + w * 0.276, 0.0), &[(0.0, terang), (1.0, redup)]) {
            k.tulis_kuas(&h.t, h.x, h.y, &g)
        }
    }
}
fn lukis(k: &Kanvas, q: Kotak, b: &Baring, l: Option<&Baris>, p: f64, (y, s, o): (f32, f32, f32)) {
    let cx = q.x + q.w / 2.0;
    k.pindah(Some(matriks(s, s, cx - q.w / 2.0 * s, q.y + y)));
    for h in &b.s.l {
        if h.latar && !b.utama {
            continue;
        }
        let a = o * if h.latar { 0.78 } else { 1.0 };
        match (l, h.j) {
            (Some(l), Some(j)) => kata(k, h, l.w.get(j), p, a, true),
            _ => k.tulis_teks(&h.t, h.x, h.y, putih(a * if b.i.is_none() { 0.45 } else { 1.0 })),
        }
    }
}

#[cfg(test)]
mod tes {
    use super::*;
    #[test]
    fn sahutan_tidak_jadi_baris_utama() {
        let t = "[00:10.00] satu dua tiga\n[00:12.00] (empat lima)\n[00:15.00] enam tujuh\n[00:18.00] (delapan)\n[00:18.50]\n[00:20.00] (sembilan sepuluh)";
        let k = serde_json::json!({"10000": [[10000, "satu"], [10400, "dua"], [10900, "tiga"]], "12000": [[12000, "(empat"], [12500, "lima)"]], "15000": [[15000, "enam"], [15500, "tujuh"]], "18000": [[18000, "(delapan)"]], "20000": [[20000, "(sembilan"], [20500, "sepuluh)"]]});
        for k in [k, Value::Null] {
            let l = urai(t, &k);
            assert_eq!(l.iter().map(|b| b.t).collect::<Vec<_>>(), [10_000.0, 15_000.0, 18_500.0, 20_000.0]);
            assert_eq!(l[0].w.len(), 5);
            assert_eq!(latar(&l[0].w), [false, false, false, true, true]);
            // Sesudah jeda, sahutan yang berdiri sendiri tetap barisnya sendiri.
            assert_eq!(latar(&l[3].w), [false, false]);
        }
        let l = urai(t, &serde_json::json!({"10000": [[10000, "satu"]], "12000": [[12000, "(empat"], [12500, "lima)"]]}));
        assert_eq!(l[0].w[1].t, 12_000.0)
    }
}
