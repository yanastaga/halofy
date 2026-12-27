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

impl Baris {
    fn lama(&self) -> f64 {
        ((self.akhir - self.t - 300.0) * 0.55).clamp(300.0, 680.0)
    }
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
        let lead = if i > 0 { ((l[i].t - l[i - 1].t) * 0.18).min(300.0) } else { 0.0 };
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
fn gabung_latar(l: &mut Vec<Baris>, asli: &mut Vec<(f64, Vec<Value>)>) {
    let penuh = |s: &str| s.starts_with('(') && s.ends_with(')') && s.matches('(').count() == s.matches(')').count();
    let mut i = 1;
    while i < l.len() {
        let (a, b) = (&l[i - 1], &l[i]);
        let ada = |t: f64| asli.iter().position(|x| (x.0 - t.round()).abs() < 0.5);
        let (ia, ib) = (ada(a.t), ada(b.t));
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

struct Huruf {
    x: f32,
    y: f32,
    t: Rc<Teks>,
    j: Option<usize>,
    latar: bool,
}
struct Susunan {
    l: Vec<Huruf>,
    h: f32,
    hm: f32,
    u: f32,
}
const SELA: f32 = 0.235;
fn besar(u: f32) -> Gaya {
    Gaya { rapat: -0.022, tinggi: 1.16, baris: 0, ..gaya(u, 800) }
}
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

pub fn landai(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}
type Keadaan = [f32; 4];
const PADAM: f32 = 2.4;
/// Pegas teredam pas: berangkat dengan kecepatan yang sedang dimiliki, tiba tanpa memantul.
fn pegas(x: f32, v: f32, ke: f32, w: f32, t: f32) -> (f32, f32) {
    let (a, b) = (x - ke, v + w * (x - ke));
    let e = (-w * t).exp();
    (ke + (a + b * t) * e, (b - w * (a + b * t)) * e)
}
fn genap(k: &Kanvas, v: f32) -> f32 {
    (v * k.k).round() / k.k
}
struct Baring {
    i: Option<usize>,
    urut: i32,
    s: Susunan,
    // Letak atas, ukuran, terang, dan terang suara latar.
    dari: Keadaan,
    laju: Keadaan,
    ke: Keadaan,
    tuju: Keadaan,
    mulai: f64,
    lama: f64,
    baru: bool,
    pergi: bool,
}
impl Baring {
    fn baru(i: Option<usize>, s: Susunan) -> Self {
        Baring { i, urut: 0, s, dari: [0.0; 4], laju: [0.0; 4], ke: [0.0; 4], tuju: [0.0; 4], mulai: 0.0, lama: 1.0, baru: true, pergi: false }
    }
    fn bergerak(&self, n: f64) -> bool {
        n - self.mulai < self.lama * 1.35
    }
    fn kini(&self, n: f64) -> (Keadaan, Keadaan) {
        if !self.bergerak(n) {
            return (self.ke, [0.0; 4]);
        }
        let (t, w) = ((n - self.mulai).max(0.0) as f32 / 1000.0, 6400.0 / self.lama as f32);
        let (mut x, mut v) = ([0.0; 4], [0.0; 4]);
        for j in 0..4 {
            (x[j], v[j]) = pegas(self.dari[j], self.laju[j], self.ke[j], if j == 2 && self.pergi { w * PADAM } else { w }, t)
        }
        (x, v)
    }
    fn berangkat(&mut self, n: f64, lama: f64) {
        (self.dari, self.laju) = self.kini(n);
        (self.mulai, self.lama) = (n, lama)
    }
    fn bawah(&self) -> (f32, f32) {
        (self.dari[0] + self.s.h * self.dari[1], self.laju[0] + self.s.h * self.laju[1])
    }
}
/// Semua baris berjalan seperti satu gulungan: jaraknya tetap, jadi tidak ada yang bertumpuk.
fn alirkan(tampil: &mut [Baring], pergi: &mut Vec<Baring>, sisa: Vec<Baring>, sela: f32, lama: f64, n: f64) {
    for x in tampil.iter_mut() {
        if !x.baru {
            x.berangkat(n, lama)
        }
        (x.ke, x.mulai, x.lama) = (x.tuju, n, lama)
    }
    pergi.iter_mut().for_each(|x| x.berangkat(n, lama));
    for mut x in sisa {
        x.berangkat(n, lama);
        (x.pergi, x.ke[2]) = (true, 0.0);
        pergi.push(x)
    }
    let taruh = |x: &mut Baring, y: f32, v: f32| {
        x.dari = [y, x.ke[1], 0.0, x.ke[3]];
        x.laju = [v, 0.0, 0.0, 0.0]
    };
    let naik = |x: &mut [Baring], mut y: f32, v: f32| {
        for b in x.iter_mut().rev() {
            y -= sela + b.s.h * b.ke[1];
            taruh(b, y, v)
        }
    };
    let turun = |x: &mut [Baring], (mut y, mut v): (f32, f32)| {
        for b in x.iter_mut() {
            if b.baru {
                taruh(b, y + sela, v)
            }
            (y, v) = b.bawah()
        }
    };
    let awal = tampil.first().map_or(0, |x| x.urut);
    if let Some(e) = tampil.iter().position(|x| !x.baru) {
        let (atas, bawah) = tampil.split_at_mut(e);
        naik(atas, bawah[0].dari[0], bawah[0].laju[0]);
        let mulai = bawah[0].bawah();
        turun(&mut bawah[1..], mulai)
    } else if let Some(x) = pergi.iter().max_by_key(|x| x.urut).filter(|x| x.urut < awal) {
        turun(tampil, x.bawah())
    } else if let Some(x) = pergi.iter().min_by_key(|x| x.urut) {
        naik(tampil, x.dari[0], x.laju[0])
    } else {
        for x in tampil.iter_mut() {
            taruh(x, x.ke[0] + sela, 0.0)
        }
    }
    tampil.iter_mut().for_each(|x| x.baru = false);
    pergi.sort_by_key(|x| x.urut);
    let mut y = tampil.first().map_or(0.0, |x| x.ke[0]);
    for x in pergi.iter_mut().rev().filter(|x| tampil.is_empty() || x.urut <= awal) {
        y -= sela + x.s.h * x.ke[1];
        x.ke[0] = y
    }
    let mut y = tampil.last().map_or(0.0, |x| x.ke[0] + x.s.h * x.ke[1]);
    for x in pergi.iter_mut().filter(|x| !tampil.is_empty() && x.urut > awal) {
        x.ke[0] = y + sela;
        y = x.ke[0] + x.s.h * x.ke[1]
    }
}
struct Larik {
    j: usize,
    y: f32,
    s: Susunan,
    // 1 = baris yang sedang dinyanyikan.
    nyala: (f32, f32),
}
#[derive(Default)]
pub struct Lirikan {
    pub l: Vec<Baris>,
    cur: Option<i32>,
    tampil: Vec<Baring>,
    pergi: Vec<Baring>,
    daftar: Vec<Larik>,
    geser: Option<(f32, f32)>,
    tadi: f64,
    redup: f32,
    pub bebas: Option<f32>,
    batas: (f32, f32),
    pub kena: Vec<(Kotak, f64)>,
    ukuran: (f32, f32, u8),
    cup: (Vec<Baring>, Vec<Baring>, Option<i32>, f32, f32),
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
    pub fn gulir(&mut self, d: f32) {
        if let Some(g) = self.bebas.or(self.geser.map(|g| g.0)).filter(|_| !self.daftar.is_empty()) {
            self.bebas = Some((g - d).clamp(self.batas.0, self.batas.1))
        }
    }
    fn di(&self, p: f64) -> i32 {
        self.l.iter().take_while(|b| b.t - b.lead <= p).count() as i32 - 1
    }
    pub fn reff(&self, p: f64) -> bool {
        self.l.get(self.di(p).max(0) as usize).is_some_and(|b| b.reff && !b.s.is_empty())
    }
    pub fn berikut(&self, p: f64) -> Option<f64> {
        self.l.get((self.di(p) + 1) as usize).map(|b| b.t - b.lead - p)
    }
    pub fn terisi(&self, p: f64) -> bool {
        self.l.get(self.di(p).max(0) as usize).is_some_and(|b| b.w.iter().any(|k| p >= k.t - 60.0 && p <= k.t + k.d + 60.0))
    }

    pub fn cuplikan(&mut self, k: &Kanvas, q: Kotak, p: f64, n: f64, geser: bool) -> (f32, bool) {
        const U: f32 = 18.5;
        const SELANG: f32 = 9.0;
        if self.cup.3 != q.w {
            self.cup = (vec![], vec![], None, q.w, 0.0)
        }
        let q = Kotak { x: genap(k, q.x), y: genap(k, q.y), ..q };
        let i = self.di(p);
        if self.cup.2 != Some(i) {
            let awal = self.cup.2.is_none();
            self.cup.2 = Some(i);
            let b = usize::try_from(i).ok().and_then(|i| self.l.get(i)).filter(|b| !b.s.is_empty());
            let lama = if geser { 140.0 } else { b.map_or(620.0, Baris::lama) };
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
                    Baring::baru(m, s)
                });
                x.urut = m.map_or(i, |m| m as i32);
                x.tuju = [genap(k, y), 1.0, if j < 2 { 1.0 } else { 0.62 }, 1.0];
                y += x.s.h + SELANG;
                self.cup.0.push(x)
            }
            alirkan(&mut self.cup.0, &mut self.cup.1, sisa, SELANG, lama, n);
            if awal {
                self.cup.0.iter_mut().for_each(|x| x.mulai = f64::MIN)
            }
            self.cup.4 = y
        }
        self.cup.1.retain(|x| x.kini(n).0[2] > 0.01);
        let mut gerak = false;
        for b in self.cup.1.iter().chain(&self.cup.0) {
            gerak |= b.bergerak(n);
            lukis(k, q, b, &self.l, p, n)
        }
        k.pindah(None);
        (self.cup.4, gerak)
    }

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
        let q = Kotak { x: genap(k, q.x), y: genap(k, q.y), ..q };
        if letak == Letak::Kiri {
            return self.gambar_daftar(k, q, layar, i, p, n, geser);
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
                (Some(i as usize), if geser { 140.0 } else { b.lama() })
            } else {
                (None, 620.0)
            };
            self.atur(k, q, layar, letak, kecil, utama, nx, lama, n);
        }
        self.pergi.retain(|x| x.kini(n).0[2] > 0.01);
        let mut gerak = false;
        for b in self.pergi.iter().chain(&self.tampil) {
            gerak |= b.bergerak(n);
            lukis(k, q, b, &self.l, p, n)
        }
        k.pindah(None);
        gerak
    }
    #[allow(clippy::too_many_arguments)]
    fn atur(&mut self, k: &Kanvas, q: Kotak, layar: (f32, f32), letak: Letak, kecil: f32, a: Option<usize>, b: Option<usize>, lama: f64, n: f64) {
        let mau: Vec<usize> = a.into_iter().chain(b).collect();
        let mut sisa = std::mem::take(&mut self.tampil);
        let tinggi = (q.h - kecil * 2.2).min(q.h * 0.7);
        for m in &mau {
            let t = sisa.iter().position(|x| x.i == Some(*m)).map(|j| sisa.remove(j)).unwrap_or_else(|| {
                let b = &self.l[*m];
                let atas = (if letak == Letak::Lirik { (layar.1 * 0.125).min(layar.0 * 0.085) } else { (layar.1 * 0.082).min(layar.0 * 0.075) }) * if b.reff { 1.16 } else { 1.0 };
                let s = susun(k, b, q.w, tinggi, atas, true);
                Baring::baru(Some(*m), s)
            });
            self.tampil.push(Baring { urut: *m as i32, ..t })
        }
        let skala = |b: &Baring| ((kecil / b.s.u).clamp(0.35, 0.62) * 16.0).round() / 16.0;
        let ha = a.map_or(0.0, |_| self.tampil[0].s.h);
        let ib = if a.is_some() { 1 } else { 0 };
        let sela = if a.is_some() && self.tampil.len() > ib { kecil * 0.8 } else { 0.0 };
        let zb = self.tampil.get(ib).map_or(1.0, |x| skala(x).min((q.h - ha - sela) / x.s.hm.max(1.0)).max(0.2));
        let zb = (zb * 16.0).floor() / 16.0;
        let hb = self.tampil.get(ib).map_or(0.0, |x| x.s.hm * zb);
        let y = ((q.h - ha - sela - hb) / 2.0).max(0.0);
        for (j, x) in self.tampil.iter_mut().enumerate() {
            let utama = a.is_some() && j == 0;
            x.tuju = if utama { [genap(k, y), 1.0, 1.0, 1.0] } else { [genap(k, y + ha + sela), zb, 1.0, 0.0] }
        }
        alirkan(&mut self.tampil, &mut self.pergi, sisa, sela.max(kecil * 0.8), lama, n)
    }
    #[allow(clippy::too_many_arguments)]
    fn gambar_daftar(&mut self, k: &Kanvas, q: Kotak, layar: (f32, f32), i: i32, p: f64, n: f64, cepat: bool) -> bool {
        // Kelipatan 1/16 supaya huruf yang diam tetap tajam.
        const KECIL: f32 = 15.0 / 16.0;
        let u = (layar.1 * 0.062).min(layar.0 * 0.035) / KECIL;
        let baru = self.daftar.is_empty();
        if baru {
            let mut y = 0.0;
            for (j, b) in self.l.iter().enumerate().filter(|x| !x.1.s.is_empty()) {
                let s = susun(k, b, q.w * 0.9 / KECIL, 9999.0, u, false);
                let h = s.h;
                self.daftar.push(Larik { j, y, s, nyala: (0.0, 0.0) });
                y += h + u * 0.56
            }
        }
        let kini = usize::try_from(i).ok().filter(|i| self.l.get(*i).is_some_and(|b| !b.s.is_empty()));
        let di = self.daftar.iter().find(|x| x.j as i32 >= i.max(0)).or(self.daftar.last());
        let ke = di.map_or(0.0, |x| layar.1 * 0.4 - x.y - x.s.h / 2.0);
        self.batas = (layar.1 * 0.4 - self.daftar.last().map_or(0.0, |x| x.y), layar.1 * 0.4);
        let ke = genap(k, self.bebas.unwrap_or(ke));
        let t = if (n - self.tadi) < 100.0 { ((n - self.tadi) / 1000.0) as f32 } else { 0.017 };
        self.tadi = n;
        let lama = kini.map_or(620.0, |i| self.l[i].lama()) as f32;
        let w = if self.bebas.is_some() || cepat { 24.0 } else { 6400.0 / lama };
        let susul = |(x, v): (f32, f32), ke: f32, sisa: f32| {
            let (x, v) = pegas(x, v, ke, w, t);
            if (x - ke).abs() < sisa && v.abs() < sisa * 20.0 { (ke, 0.0) } else { (x, v) }
        };
        let g = susul(self.geser.unwrap_or((ke, 0.0)), ke, 0.08);
        self.geser = Some(g);
        let jalan = g.0 != ke;
        let mut gerak = jalan;
        let redup = if self.bebas.is_some() { 0.6 } else { 0.34 };
        self.redup = if baru { redup } else { campur(self.redup, redup, 1.0 - (-t * 12.0).exp()) };
        if (self.redup - redup).abs() < 0.004 {
            self.redup = redup
        }
        gerak |= self.redup != redup;
        let bawah = campur(0.92, (layar.1 - 122.0) / layar.1, self.bar);
        for x in &mut self.daftar {
            let sasaran = (kini == Some(x.j)) as u8 as f32;
            x.nyala = if baru { (sasaran, 0.0) } else { susul(x.nyala, sasaran, 0.002) };
            let (a, h) = (x.nyala.0.clamp(0.0, 1.0), x.s.h);
            gerak |= x.nyala.0 != sasaran;
            let y = q.y + g.0 + x.y;
            let t = (y + h / 2.0) / layar.1;
            let f = ((t - 0.04) / 0.2).clamp(0.0, 1.0) * ((bawah - t - h / 2.0 / layar.1 * self.bar) / 0.2).clamp(0.0, 1.0);
            if f <= 0.0 {
                continue;
            }
            let f = if self.bebas.is_some() { f * ((layar.1 - 176.0 - y - h) / 24.0).clamp(0.0, 1.0) } else { f };
            if f > 0.2 {
                self.kena.push((kotak(q.x, y, q.w * 0.92, h), self.l[x.j].t))
            }
            let z = campur(KECIL, 1.0, a);
            let halus = jalan || x.nyala.0 != sasaran;
            let y = y + h * (1.0 - z) / 2.0;
            k.pindah(Some(matriks(z, z, q.x, if halus { y } else { genap(k, y) })));
            let c = |v: f32| f * campur(self.redup, v, a);
            for o in &x.s.l {
                kata(k, o, o.j.and_then(|j| self.l[x.j].w.get(j)), p, (c(0.45), c(1.0)), halus)
            }
        }
        k.pindah(None);
        gerak
    }
}
fn tulis(k: &Kanvas, h: &Huruf, a: f32, halus: bool) {
    if halus {
        k.tulis_halus(&h.t, h.x, h.y, putih(a))
    } else {
        k.tulis_teks(&h.t, h.x, h.y, putih(a))
    }
}
fn kata(k: &Kanvas, h: &Huruf, o: Option<&Kata>, p: f64, (redup, terang): (f32, f32), halus: bool) {
    let q = o.map_or(1.0, |o| ((p - o.t) / o.d) as f32);
    if q <= 0.0 || redup == terang {
        tulis(k, h, redup, halus)
    } else if q >= 1.0 {
        tulis(k, h, terang, halus)
    } else {
        let w = h.t.w.max(1.0);
        let e = h.x + w * (1.012 - 1.3 * (1.0 - q));
        if let Some(g) = k.gradasi((e, 0.0), (e + w * 0.276, 0.0), &[(0.0, putih(terang)), (1.0, putih(redup))]) {
            k.tulis_kuas(&h.t, h.x, h.y, &g)
        }
    }
}
fn lukis(k: &Kanvas, q: Kotak, b: &Baring, l: &[Baris], p: f64, n: f64) {
    let [y, s, o, latar] = b.kini(n).0;
    let h = (b.s.h * s).max(1.0);
    let o = o.clamp(0.0, 1.0) * ((y + h) / h).clamp(0.0, 1.0);
    if o < 0.004 {
        return;
    }
    let halus = b.bergerak(n);
    let x = q.x + q.w / 2.0 * (1.0 - s);
    k.pindah(Some(matriks(s, s, if halus { x } else { genap(k, x) }, q.y + y)));
    let l = b.i.and_then(|i| l.get(i));
    for h in &b.s.l {
        let a = o * if h.latar { 0.78 * latar.clamp(0.0, 1.0) } else { 1.0 };
        if a < 0.004 {
            continue;
        }
        match (l, h.j) {
            (Some(l), Some(j)) => kata(k, h, l.w.get(j), p, (0.45 * a, a), halus),
            _ => tulis(k, h, a, halus),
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
            assert_eq!(latar(&l[3].w), [false, false]);
        }
        let l = urai(t, &serde_json::json!({"10000": [[10000, "satu"]], "12000": [[12000, "(empat"], [12500, "lima)"]]}));
        assert_eq!(l[0].w[1].t, 12_000.0)
    }
    #[test]
    fn baris_bergerak_tanpa_bertumpuk() {
        let b = |u: i32, h: f32| Baring { urut: u, ..Baring::baru(Some(u as usize), Susunan { l: vec![], h, hm: h, u: 60.0 }) };
        let tinggi = [140.0, 70.0, 210.0, 70.0, 140.0, 70.0, 70.0, 210.0];
        // Lama tiap baris: ada yang panjang, ada yang sudah berganti sebelum geraknya selesai; lalu mundur.
        let langkah = [(0, 900.0), (1, 130.0), (2, 90.0), (3, 700.0), (4, 60.0), (5, 60.0), (6, 400.0), (2, 200.0), (3, 900.0)];
        let (mut tampil, mut pergi, mut n): (Vec<Baring>, Vec<Baring>, f64) = (vec![], vec![], 0.0);
        let mut tadi: HashMap<i32, f32> = HashMap::new();
        for (i, lama) in langkah {
            let mut sisa = std::mem::take(&mut tampil);
            for (u, ke) in [(i, [100.0, 1.0, 1.0, 1.0]), (i + 1, [100.0 + tinggi[i as usize] + 24.0, 0.5, 1.0, 0.0])] {
                let mut x = sisa.iter().position(|x| x.urut == u).map(|j| sisa.remove(j)).unwrap_or_else(|| b(u, tinggi[u as usize]));
                x.tuju = ke;
                tampil.push(x)
            }
            alirkan(&mut tampil, &mut pergi, sisa, 24.0, 620.0, n);
            for _ in 0..(lama / 10.0) as usize {
                pergi.retain(|x| x.kini(n).0[2] > 0.01);
                let mut l: Vec<(i32, f32, f32)> = pergi.iter().chain(&tampil).map(|x| (x.urut, x.kini(n).0)).filter(|x| x.1[2] > 0.05 || x.0 == i || x.0 == i + 1).map(|(u, k)| (u, k[0], k[0] + tinggi[u as usize] * k[1])).collect();
                l.sort_by(|a, b| a.1.total_cmp(&b.1));
                for w in l.windows(2) {
                    assert!(w[0].0 < w[1].0 && w[1].1 - w[0].2 > 4.0, "baris {} dan {} terlalu dekat: {:.1}", w[0].0, w[1].0, w[1].1 - w[0].2)
                }
                for (u, y, _) in &l {
                    if let Some(t) = tadi.get(u) {
                        assert!((y - t).abs() < 45.0, "baris {u} melompat {:.1}", y - t)
                    }
                }
                tadi = l.iter().map(|x| (x.0, x.1)).collect();
                n += 10.0
            }
        }
        assert!(tampil[0].kini(n).0[..3].iter().zip([100.0, 1.0, 1.0]).all(|(a, b)| (a - b).abs() < 0.01))
    }
}
