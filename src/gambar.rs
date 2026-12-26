// Gambar: mengunduh, membuka, dan menyimpan sementara di memori; juga warna latar yang diambil dari cover.
use crate::data::{agen, catat, kunci, Data};
use crate::kanvas::{Kanvas, Mentah};
use crate::{cover, jendela};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

/// Buka gambar dan kecilkan sampai sisi pendeknya paling besar `maks`.
pub fn buka(b: &[u8], maks: u32) -> Result<Mentah> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(b)?;
        let g = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        g.GetSize(&mut w, &mut h)?;
        let z = (maks as f32 / w.min(h).max(1) as f32).min(1.0);
        let (w, h) = (((w as f32 * z).round() as u32).clamp(1, 4096), ((h as f32 * z).round() as u32).clamp(1, 4096));
        let k = f.CreateBitmapScaler()?;
        k.Initialize(&g, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&k, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut b = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut b)?;
        Ok(Mentah { w, h, b })
    }
}
/// Foto dari laptop dijadikan sampul playlist: dipotong persegi di tengah, diputar sesuai arah kameranya, dan dikecilkan.
/// Hasilnya berkas JPEG kecil dan gambar untuk pratinjaunya.
pub fn sampul(dari: &std::path::Path) -> std::result::Result<(std::path::PathBuf, Mentah), String> {
    let b = std::fs::read(dari).map_err(|e| e.to_string())?;
    let o = crate::data::sistem().join("sampul-baru.jpg");
    for u in [640, 480, 320] {
        let m = persegi(&b, u, &o).map_err(|e| e.to_string())?;
        if std::fs::metadata(&o).is_ok_and(|x| x.len() < 190_000) || u == 320 {
            return Ok((o, m));
        }
    }
    Err("too large".into())
}
fn persegi(b: &[u8], u: u32, ke: &std::path::Path) -> Result<Mentah> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(b)?;
        let g = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        g.GetSize(&mut w, &mut h)?;
        let n = w.min(h).max(1);
        let p = f.CreateBitmapClipper()?;
        p.Initialize(&g, &WICRect { X: ((w - n) / 2) as i32, Y: ((h - n) / 2) as i32, Width: n as i32, Height: n as i32 })?;
        let k = f.CreateBitmapScaler()?;
        k.Initialize(&p, u, u, WICBitmapInterpolationModeFant)?;
        // Arah kamera ada di keterangan EXIF nomor 274.
        let arah = g.GetMetadataQueryReader().ok().and_then(|m| {
            let mut v = windows::core::PROPVARIANT::default();
            m.GetMetadataByName(windows::core::w!("/app1/ifd/{ushort=274}"), &mut v).ok()?;
            u16::try_from(&v).ok()
        });
        let r = f.CreateBitmapFlipRotator()?;
        let penuh = f.CreateBitmapFromSource(&k, WICBitmapCacheOnLoad)?;
        r.Initialize(&penuh, match arah {
            Some(3) => WICBitmapTransformRotate180,
            Some(6) => WICBitmapTransformRotate90,
            Some(8) => WICBitmapTransformRotate270,
            _ => WICBitmapTransformRotate0,
        })?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&r, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut b = vec![0u8; (u * u * 4) as usize];
        c.CopyPixels(std::ptr::null(), u * 4, &mut b)?;
        // JPEG tidak punya bagian tembus pandang: bagian itu jadi putih.
        let rgb: Vec<u8> = b.chunks_exact(4).flat_map(|p| [0, 1, 2].map(|i| (p[i] as u16 + 255 - p[3] as u16).min(255) as u8)).collect();
        let o = f.CreateStream()?;
        o.InitializeFromFilename(&windows::core::HSTRING::from(ke), 0x4000_0000)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        e.Initialize(&o, WICBitmapEncoderNoCache)?;
        let mut q = None;
        let mut l = None;
        e.CreateNewFrame(&mut l, &mut q)?;
        let l = l.ok_or(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
        l.Initialize(q.as_ref())?;
        l.SetSize(u, u)?;
        let mut j = GUID_WICPixelFormat24bppBGR;
        l.SetPixelFormat(&mut j)?;
        l.WritePixels(u, u * 3, &rgb)?;
        l.Commit()?;
        e.Commit()?;
        Ok(Mentah { w: u, h: u, b })
    }
}
fn unduh(u: &str) -> Option<Vec<u8>> {
    #[cfg(feature = "uji")]
    if u.starts_with("http://127.0.0.1:") {
        return sekali(u).ok();
    }
    let rumah = u.strip_prefix("https://")?.split('/').next()?;
    if !rumah.ends_with(".scdn.co") && !rumah.ends_with(".spotifycdn.com") {
        return None;
    }
    // Sambungan lama kadang sudah diputus dari sana, jadi satu kegagalan belum berarti gambarnya tidak ada.
    for jeda in [300, 1200, 0] {
        let e = match sekali(u) {
            Ok(b) => return Some(b),
            Err(e) => e,
        };
        if jeda == 0 || e.starts_with("40") {
            catat(format!("gambar gagal diunduh: {e}"));
            return None;
        }
        std::thread::sleep(Duration::from_millis(jeda))
    }
    None
}
fn sekali(u: &str) -> std::result::Result<Vec<u8>, String> {
    #[cfg(feature = "uji")]
    {
        // Pura-pura gagal sekian kali di awal.
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if std::env::var("HALO_UJI_GAGAL").ok().and_then(|x| x.parse().ok()).is_some_and(|m: u32| n < m) {
            return Err("sengaja".into());
        }
    }
    let r = agen().get(u).timeout(Duration::from_secs(8)).call().map_err(|e| match e {
        ureq::Error::Status(k, _) => k.to_string(),
        ureq::Error::Transport(e) => e.kind().to_string(),
    })?;
    let mut b = vec![];
    r.into_reader().take(8_000_000).read_to_end(&mut b).map_err(|e| e.kind().to_string())?;
    Ok(b)
}

/// Gambar besar untuk dilihat sendiri, misalnya cover yang diklik.
pub fn besar(u: &str) -> Option<Mentah> {
    buka(&unduh(u)?, 900).ok()
}
/// Warna utama satu gambar, untuk kepala halaman playlist, album, dan artis.
pub fn warna_utama(u: &str) -> Option<[f32; 3]> {
    Some(palet(&buka(&unduh(u)?, 100).ok()?)[0])
}
/// Potongan tengah gambar yang diburamkan, untuk alas pilihan teratas di beranda.
pub fn pita(u: &str) -> Option<Mentah> {
    const N: usize = 128;
    let mut p = petak(&buka(&unduh(u)?, 200).ok()?, N);
    buramkan(&mut p, N, 5);
    jenuhkan(&mut p, 1.2);
    let b = p[N * 44..N * 84].iter().flat_map(|k| [k[2], k[1], k[0], 1.0].map(|v| (v * 255.0) as u8)).collect();
    Some(Mentah { w: N as u32, h: 40, b })
}

#[derive(Default)]
struct Antre {
    minta: VecDeque<(String, u32)>,
    jadi: Vec<(String, Option<Mentah>)>,
}
/// Angkanya: sudah berapa kali gagal.
enum Isi {
    Tunggu(u32),
    Ada(ID2D1Bitmap, u32),
    Gagal(Instant, u32),
}
/// Kumpulan gambar layar. Yang lama tidak terlihat dibuang supaya memorinya tetap kecil.
pub struct Kumpulan {
    a: Arc<(Mutex<Antre>, Condvar)>,
    isi: HashMap<String, (Isi, u32, f32)>,
    ke: u32,
    muatan: u32,
}
const PENUH: u32 = 36_000_000;
impl Kumpulan {
    pub fn baru() -> Self {
        let a: Arc<(Mutex<Antre>, Condvar)> = Arc::default();
        for _ in 0..4 {
            let a = a.clone();
            std::thread::spawn(move || loop {
                let (u, n) = {
                    let mut g = kunci(&a.0);
                    loop {
                        // Yang terakhir diminta paling dulu: itu yang sedang terlihat.
                        if let Some(x) = g.minta.pop_back() {
                            break x;
                        }
                        g = a.1.wait(g).unwrap_or_else(|e| e.into_inner())
                    }
                };
                let m = unduh(&u).and_then(|b| buka(&b, n).ok());
                kunci(&a.0).jadi.push((u, m));
                jendela::bangunkan();
            });
        }
        Kumpulan { a, isi: HashMap::new(), ke: 0, muatan: 0 }
    }
    /// Pindahkan gambar yang baru selesai ke layar. Benar kalau ada yang baru.
    pub fn terima(&mut self, k: &Kanvas) -> bool {
        self.ke += 1;
        let l = std::mem::take(&mut kunci(&self.a.0).jadi);
        let ada = !l.is_empty();
        for (u, m) in l {
            let ke = self.ke;
            let i = match m.and_then(|m| Some((k.jadikan(&m)?, m.w * m.h * 4))) {
                Some((b, n)) => {
                    self.muatan += n;
                    Isi::Ada(b, n)
                }
                None => {
                    // Dicoba lagi 2, 4, 8, ... sampai 64 detik kemudian.
                    let n = if let Some((Isi::Tunggu(n), ..)) = self.isi.get(&u) { n + 1 } else { 1 };
                    Isi::Gagal(Instant::now() + Duration::from_secs(1 << n.min(6)), n)
                }
            };
            self.isi.insert(u, (i, ke, 0.0));
        }
        if self.muatan > PENUH {
            let mut l: Vec<(u32, String, u32)> = self.isi.iter().filter_map(|(u, x)| if let Isi::Ada(_, n) = x.0 { Some((x.1, u.clone(), n)) } else { None }).collect();
            l.sort();
            for (t, u, n) in l {
                if self.muatan < PENUH * 2 / 3 || t + 3 > self.ke {
                    break;
                }
                self.isi.remove(&u);
                self.muatan -= n
            }
        }
        ada
    }
    /// Gambar dari alamatnya, dengan tingkat muncul 0..1. Kalau belum ada, diunduh dulu.
    pub fn ambil(&mut self, u: &str, besar: bool) -> Option<(ID2D1Bitmap, f32)> {
        if u.is_empty() {
            return None;
        }
        // Daftar kecil cukup memakai gambar 64 piksel dari Spotify.
        let u = if besar { u.to_string() } else { u.replace("ab67616d00001e02", "ab67616d00004851") };
        let k = if besar { format!("{u}#") } else { u.clone() };
        let ke = self.ke;
        let mut gagal = 0;
        match self.isi.get_mut(&k) {
            Some((Isi::Ada(b, _), t, m)) => {
                *t = ke;
                *m = (*m + 0.14).min(1.0);
                return Some((b.clone(), *m));
            }
            Some((Isi::Gagal(t, n), ..)) if Instant::now() >= *t => gagal = *n,
            Some(_) => return None,
            None => {}
        }
        self.isi.insert(k.clone(), (Isi::Tunggu(gagal), ke, 0.0));
        let mut g = kunci(&self.a.0);
        g.minta.push_back((k, if besar { 320 } else { 100 }));
        self.a.1.notify_one();
        None
    }
    /// Titip gambar buatan sendiri (sampul yang baru dipilih), dengan nama yang tidak pernah diunduh.
    pub fn titip(&mut self, u: &str, k: &Kanvas, m: &Mentah) {
        for u in [u.to_string(), format!("{u}#")] {
            if let Some(b) = k.jadikan(m) {
                let n = m.w * m.h * 4;
                self.muatan += n;
                if let Some((Isi::Ada(_, l), ..)) = self.isi.insert(u, (Isi::Ada(b, n), self.ke, 1.0)) {
                    self.muatan -= l
                }
            }
        }
    }
    /// Masih ada gambar yang sedang memudar masuk.
    pub fn memudar(&self) -> bool {
        self.isi.values().any(|(i, t, m)| matches!(i, Isi::Ada(..)) && *t == self.ke && *m < 1.0)
    }
    /// Layar dibuat ulang: semua gambar harus dibuat lagi.
    pub fn kosongkan(&mut self) {
        self.isi.clear();
        self.muatan = 0
    }
}

// ---------- cover lagu yang jalan ----------
/// Cover dari Spotify cuma 300x300. Yang ditampilkan versi besarnya, setelah dipastikan gambarnya sama.
/// Versi kecil yang dirata-rata, supaya cover besar tetap halus saat ditampilkan kecil.
pub fn kecilkan(m: &Mentah, n: u32) -> Mentah {
    let b = petak(m, n as usize).into_iter().flat_map(|k| [k[2], k[1], k[0], 1.0].map(|v| (v * 255.0 + 0.5) as u8)).collect();
    Mentah { w: n, h: n, b }
}
fn mini(m: &Mentah) -> Vec<f32> {
    let mut o = vec![0f32; 16 * 16 * 3];
    for y in 0..16 {
        for x in 0..16 {
            let (x0, x1, y0, y1) = (x * m.w / 16, ((x + 1) * m.w / 16).max(x * m.w / 16 + 1), y * m.h / 16, ((y + 1) * m.h / 16).max(y * m.h / 16 + 1));
            let mut n = 0f32;
            for yy in (y0..y1.min(m.h)).step_by(2) {
                for xx in (x0..x1.min(m.w)).step_by(2) {
                    let i = ((yy * m.w + xx) * 4) as usize;
                    for c in 0..3 {
                        o[((y * 16 + x) * 3) as usize + c] += m.b[i + c] as f32
                    }
                    n += 1.0
                }
            }
            for c in 0..3 {
                o[((y * 16 + x) * 3) as usize + c] /= n.max(1.0)
            }
        }
    }
    o
}
fn beda(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len() as f32
}
pub fn cover_besar(d: &Data, kecil: &[u8]) -> Option<Mentah> {
    const U: u32 = 900;
    // Alamat covernya diketahui: ambil ukuran aslinya langsung dari Spotify, tidak perlu mencari ke tempat lain.
    if crate::soloist::nyala() {
        let k = crate::soloist::keadaan();
        if let Some(m) = Some(k).filter(|k| k.judul == d.title).and_then(|k| cover::spotify(&k.gambar, true)).and_then(|b| buka(&b, U).ok()) {
            return Some(m);
        }
    }
    if let Some(m) = cover::saved(kecil).and_then(|b| buka(&b, U).ok()) {
        return Some(m);
    }
    let acuan = mini(&buka(kecil, 300).ok()?);
    let mut l: Vec<(f32, Arc<cover::Gambar>, Mentah)> = vec![];
    for i in 0..8 {
        let Ok(Some((g, pas))) = cover::art(d, i) else { break };
        let Ok(m) = buka(&g.isi, U) else { continue };
        let n = beda(&mini(&m), &acuan);
        // Nama albumnya sama persis dan gambarnya cocok: langsung dipakai.
        if pas && n < 6.0 {
            l = vec![(0.0, g, m)];
            break;
        }
        if n < 18.0 {
            l.push((n + if pas { 0.0 } else { 3.0 }, g, m))
        }
    }
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (_, g, m) = l.into_iter().next()?;
    let _ = cover::save(kecil, &g.isi);
    Some(m)
}

// ---------- latar ----------
/// Latar buram ditambah enam awan warna; semuanya dari cover. `utama` = warna untuk garis jendela dan kepala halaman.
pub struct Latar {
    pub buram: Mentah,
    pub awan: Vec<Mentah>,
    pub utama: [f32; 3],
    pub warna: Vec<[f32; 3]>,
}
fn lin(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn terang(k: &[f32; 3]) -> f32 {
    0.2126 * lin(k[0]) + 0.7152 * lin(k[1]) + 0.0722 * lin(k[2])
}
fn maks(k: &[f32; 3]) -> f32 {
    k[0].max(k[1]).max(k[2])
}
fn krom(k: &[f32; 3]) -> f32 {
    maks(k) - k[0].min(k[1]).min(k[2])
}
fn jenuhkan(p: &mut [[f32; 3]], s: f32) {
    for k in p {
        let l = 0.213 * k[0] + 0.715 * k[1] + 0.072 * k[2];
        *k = k.map(|v| (l + (v - l) * s).clamp(0.0, 1.0))
    }
}
/// Kecilkan jadi n x n titik RGB 0..1.
fn petak(m: &Mentah, n: usize) -> Vec<[f32; 3]> {
    let (w, h) = (m.w as usize, m.h as usize);
    let mut o = vec![[0f32; 3]; n * n];
    for y in 0..n {
        for x in 0..n {
            let (x0, y0) = (x * w / n, y * h / n);
            let (x1, y1) = (((x + 1) * w / n).max(x0 + 1), ((y + 1) * h / n).max(y0 + 1));
            let (mut s, mut c) = ([0f32; 3], 0f32);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let i = (yy * w + xx) * 4;
                    s = [s[0] + m.b[i + 2] as f32, s[1] + m.b[i + 1] as f32, s[2] + m.b[i] as f32];
                    c += 255.0
                }
            }
            o[y * n + x] = s.map(|v| v / c)
        }
    }
    o
}
fn buramkan(p: &mut [[f32; 3]], n: usize, r: usize) {
    let mut t = p.to_vec();
    for _ in 0..3 {
        for arah in 0..2 {
            for a in 0..n {
                let i = |b: usize| if arah == 0 { a * n + b } else { b * n + a };
                let mut s = [0f32; 3];
                let ambil = |b: isize| i(b.clamp(0, n as isize - 1) as usize);
                for b in -(r as isize)..=(r as isize) {
                    for c in 0..3 {
                        s[c] += p[ambil(b)][c]
                    }
                }
                for b in 0..n {
                    t[i(b)] = s.map(|v| v / (2 * r + 1) as f32);
                    for c in 0..3 {
                        s[c] += p[ambil(b as isize + r as isize + 1)][c] - p[ambil(b as isize - r as isize)][c]
                    }
                }
            }
            p.copy_from_slice(&t)
        }
    }
}
fn hsl(h: f32, s: f32, l: f32) -> [f32; 3] {
    let a = s * l.min(1.0 - l);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + h / 30.0) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}
/// Cover satu warna dikasih bidang terang, gelap, dan tetangganya, supaya gradasi kacanya tetap kelihatan.
fn ragam(p: &mut [[f32; 3]], n: usize) {
    let c = p.len() as f32;
    let m: [f32; 3] = std::array::from_fn(|i| p.iter().map(|k| k[i]).sum::<f32>() / c);
    let sd = (0..3).map(|i| p.iter().map(|k| (k[i] - m[i]).powi(2)).sum::<f32>() / c).sum::<f32>().sqrt() * 255.0;
    let a = ((62.0 - sd) / 18.0).clamp(0.0, 1.0);
    if a == 0.0 {
        return;
    }
    let (mx, kr) = (maks(&m), krom(&m));
    let h = if kr < 0.01 {
        0.0
    } else if mx == m[0] {
        60.0 * (((m[1] - m[2]) / kr + 6.0) % 6.0)
    } else if mx == m[1] {
        60.0 * ((m[2] - m[0]) / kr + 2.0)
    } else {
        60.0 * ((m[0] - m[1]) / kr + 4.0)
    };
    let s = if kr < 0.03 { 0.0 } else { (kr / mx * 0.75).min(0.75) };
    for (x, y, r, l, o) in [(0.5, 0.5, 0.75, 0.13, 0.75), (0.74, 0.42, 0.36, 0.03, 1.0), (0.24, 0.34, 0.36, 0.56, 1.0), (0.42, 0.76, 0.3, 0.4, 0.9), (0.86, 0.8, 0.3, 0.48, 0.9)] {
        let w = hsl(h, s, l);
        for j in 0..n {
            for i in 0..n {
                let t = ((i as f32 / n as f32 - x).powi(2) + (j as f32 / n as f32 - y).powi(2)).sqrt() / r;
                let q = o * a * if t < 0.5 { 1.0 - t } else { (1.0 - t).max(0.0) };
                let k = &mut p[j * n + i];
                *k = std::array::from_fn(|c| k[c] + (w[c] - k[c]) * q)
            }
        }
    }
}
/// Enam warna awan, sesuai porsinya di cover, cuma diubah terangnya.
fn palet(m: &Mentah) -> Vec<[f32; 3]> {
    const N: usize = 32;
    let mut p = petak(m, N);
    jenuhkan(&mut p, 1.2);
    let jarak = |a: &[f32; 3], b: &[f32; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>();
    let dekat = |x: &[f32; 3], k: &[[f32; 3]]| k.iter().enumerate().map(|(j, y)| (j, jarak(x, y))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
    let mut k = vec![p[N * N / 2 + N / 2]];
    while k.len() < 12 {
        let b = *p.iter().max_by(|a, b| dekat(a, &k).1.total_cmp(&dekat(b, &k).1)).unwrap_or(&p[0]);
        k.push(b)
    }
    let mut n = vec![0f32; k.len()];
    for _ in 0..8 {
        n.fill(0.0);
        let mut s = vec![[0f32; 3]; k.len()];
        for x in &p {
            let j = dekat(x, &k).0;
            n[j] += 1.0;
            for i in 0..3 {
                s[j][i] += x[i]
            }
        }
        for j in 0..k.len() {
            if n[j] > 0.0 {
                k[j] = s[j].map(|v| v / n[j])
            }
        }
    }
    #[derive(Clone, Copy, PartialEq)]
    struct O {
        k: [f32; 3],
        n: f32,
        l: f32,
        c: f32,
    }
    let mut c: Vec<O> = k.iter().zip(&n).filter(|x| *x.1 > 0.0).map(|(k, n)| O { k: *k, n: n / p.len() as f32, l: terang(k), c: krom(k) }).collect();
    c.sort_by(|a, b| b.l.total_cmp(&a.l));
    let mut t: Vec<O> = c.iter().copied().filter(|o| o.l >= 0.012 && o.n >= 0.008).collect();
    if t.is_empty() {
        t.push(c[0])
    }
    // Warna utama = yang porsinya terbesar; berikutnya yang besar dan berbeda dari yang sudah terpilih.
    let arah = |k: &[f32; 3]| k.map(|v| v / maks(k).max(0.001));
    let bobot = |o: &O| o.n * (0.45 + (o.c * 1.6).min(1.0));
    let mut l = vec![*t.iter().max_by(|a, b| bobot(a).total_cmp(&bobot(b))).unwrap_or(&t[0])];
    for _ in 0..2 {
        let s = t.iter().filter(|o| !l.contains(o)).map(|o| (*o, bobot(o) * (l.iter().map(|q| jarak(&arah(&o.k), &arah(&q.k)).sqrt()).fold(9.0, f32::min) * 2.2).min(1.0))).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((o, v)) = s {
            if v > bobot(&l[0]) * 0.03 {
                l.push(o)
            }
        }
    }
    let a = l[0];
    let b = *l.get(1).unwrap_or(&a);
    let d = *l.get(2).unwrap_or(&b);
    let muda = t.iter().copied().find(|o| o.n >= 0.03).unwrap_or(a);
    let tua = *c.last().unwrap_or(&a);
    let gelap = c.iter().filter(|o| o.l < 0.012).map(|o| o.n).sum::<f32>() > 0.35;
    // Terang tiap awan dipatok supaya teks putih selalu terbaca.
    [(a, 0.08), (if bobot(&b) > bobot(&a) * 0.35 { b } else { a }, 0.052), (tua, 0.003), (b, 0.07), if gelap { (tua, 0.004) } else { (d, 0.03) }, (muda, 0.094)]
        .map(|(o, mau)| {
            let mut k = o.k.map(|v| v.max(0.004));
            // Digelapkan bikin warna terlihat kusam, jadi kepekatannya dinaikkan. Jenis warnanya tetap.
            let x = maks(&k);
            let s = krom(&k) / x;
            let j = (s * (1.0 + 1.35 * (1.0 - s))).min(0.92) * (x / 0.32).min(1.0);
            let f = if s > 0.02 { j / s } else { 1.0 };
            k = k.map(|v| (x - (x - v) * f).max(0.002));
            // Kuning yang digelapkan jadi kusam, jadi digeser tipis ke emas.
            let [r, g, b] = k;
            if r >= g && g > b && (g - b) / (r - b) > 0.72 && krom(&k) / r > 0.35 {
                k = [r, b + (r - b) * 0.72, b]
            }
            let (mut a, mut b) = (0f32, 12f32);
            for _ in 0..18 {
                let m = (a + b) / 2.0;
                if terang(&k.map(|v| (v * m).min(1.0))) < mau {
                    a = m
                } else {
                    b = m
                }
            }
            k.map(|v| (v * a).min(1.0))
        })
        .to_vec()
}
fn awan(k: &[f32; 3]) -> Mentah {
    const N: usize = 96;
    let l = [(0.0, 1.0), (0.3, 0.95), (0.52, 0.66), (0.74, 0.22), (0.9, 0.04), (1.0, 0.0f32)];
    let mut b = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let t = (((x as f32 + 0.5) / N as f32 * 2.0 - 1.0).powi(2) + ((y as f32 + 0.5) / N as f32 * 2.0 - 1.0).powi(2)).sqrt();
            let a = l.windows(2).find(|w| t <= w[1].0).map_or(0.0, |w| w[0].1 + (w[1].1 - w[0].1) * (t - w[0].0) / (w[1].0 - w[0].0));
            let i = (y * N + x) * 4;
            for c in 0..3 {
                b[i + c] = (k[2 - c] * a * 255.0 + 0.5) as u8
            }
            b[i + 3] = (a * 255.0 + 0.5) as u8
        }
    }
    Mentah { w: N as u32, h: N as u32, b }
}
pub fn latar(m: &Mentah) -> Latar {
    const N: usize = 128;
    let mut p = petak(m, N);
    buramkan(&mut p, N, 7);
    jenuhkan(&mut p, 1.25);
    ragam(&mut p, N);
    // Gelapkan secukupnya sampai teks putih pasti terbaca, seterang apa pun cover-nya.
    let mut l: Vec<f32> = p.iter().step_by(5).map(terang).collect();
    l.sort_by(f32::total_cmp);
    let f = (0.045 / l[(l.len() as f32 * 0.96) as usize].max(0.001)).powf(1.0 / 2.3).min(1.25);
    let mut b = Vec::with_capacity(N * N * 4);
    for k in &p {
        let q = |v: f32, t: f32| (v * f * 255.0 + t).clamp(0.0, 255.0) as u8;
        b.extend([q(k[2], 12.0), q(k[1], 8.0), q(k[0], 9.0), 255])
    }
    let w = palet(m);
    Latar { buram: Mentah { w: N as u32, h: N as u32, b }, awan: w.iter().map(awan).collect(), utama: w[0], warna: w }
}
/// Gambar bawaan saat belum ada lagu.
pub fn polos() -> Mentah {
    const N: usize = 64;
    let mut b = vec![];
    for y in 0..N {
        for x in 0..N {
            let mut k = [75.0, 42.0, 122.0];
            for (cx, cy, r, w) in [(14.0, 16.0, 22.0, [224.0, 69.0, 127.0]), (53.0, 19.0, 20.0, [255.0, 159.0, 107.0]), (48.0, 53.0, 24.0, [61.0, 99.0, 201.0]), (13.0, 53.0, 18.0, [138.0, 63.0, 176.0f32])] {
                if (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2) < r * r {
                    k = w
                }
            }
            b.extend([k[2] as u8, k[1] as u8, k[0] as u8, 255])
        }
    }
    Mentah { w: N as u32, h: N as u32, b }
}
