// Alat gambar. Bagian yang sama di semua sistem ada di sini: ukuran, warna, gaya teks, dan panel kaca.
// Mesinnya Direct2D di Windows (windows/kanvas.rs) dan OpenGL di Mac serta Linux (lintas/kanvas.rs). Tidak ada mesin browser.
use crate::data::{agen, catat};
use std::cell::Cell;
use std::io::Read;

#[cfg(asli)]
#[path = "windows/kanvas.rs"]
mod mesin;
#[cfg(not(asli))]
#[path = "lintas/kanvas.rs"]
mod mesin;
pub use mesin::*;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Kotak {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn kotak(x: f32, y: f32, w: f32, h: f32) -> Kotak {
    Kotak { x, y, w, h }
}
impl Kotak {
    pub fn isi(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn kanan(&self) -> f32 {
        self.x + self.w
    }
    pub fn bawah(&self) -> f32 {
        self.y + self.h
    }
    pub fn dalam(&self, d: f32) -> Kotak {
        kotak(self.x + d, self.y + d, self.w - d * 2.0, self.h - d * 2.0)
    }
    pub fn iris(&self, o: Kotak) -> Kotak {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        kotak(x, y, (self.kanan().min(o.kanan()) - x).max(0.0), (self.bawah().min(o.bawah()) - y).max(0.0))
    }
}
pub const fn warna(r: u8, g: u8, b: u8, a: f32) -> Warna {
    Warna { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}
// Tema terang sedang dipakai untuk bagian yang sedang digambar. Layar lirik selalu gelap.
// Tiap utas sendiri-sendiri: Dynamic Island digambar di utas lain dan selalu gelap.
thread_local!(static TERANG: Cell<bool> = const { Cell::new(false) });
pub fn terang() -> bool {
    TERANG.get()
}
/// Mengembalikan nilai sebelumnya.
pub fn atur_terang(y: bool) -> bool {
    TERANG.replace(y)
}
/// Putih apa adanya, untuk tulisan di atas gambar.
pub const fn asli(a: f32) -> Warna {
    Warna { r: 1.0, g: 1.0, b: 1.0, a }
}
/// Warna tulisan dan sorotan: putih, atau hampir hitam di tema terang.
pub fn putih(a: f32) -> Warna {
    if terang() { Warna { a: if a < 0.3 { a * 0.8 } else { a.powf(0.8) }, ..warna(28, 20, 38, 1.0) } } else { asli(a) }
}
/// Kebalikannya: tulisan di atas tombol yang terisi penuh.
pub fn gelap() -> Warna {
    if terang() { asli(1.0) } else { warna(23, 18, 31, 1.0) }
}
pub fn hijau() -> Warna {
    if terang() { warna(14, 122, 66, 1.0) } else { warna(126, 232, 166, 1.0) }
}
pub fn merah() -> Warna {
    if terang() { warna(186, 32, 46, 1.0) } else { warna(255, 158, 158, 1.0) }
}
/// Dasar menu dan jendela kecil.
pub fn muka(r: u8, g: u8, b: u8, a: f32) -> Warna {
    if terang() { warna(250, 247, 253, a) } else { warna(r, g, b, a) }
}
pub fn campur(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn matriks(sx: f32, sy: f32, x: f32, y: f32) -> Matriks {
    Matriks { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: x, M32: y }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rata {
    Kiri,
    Tengah,
    Kanan,
}
/// Gaya teks: ukuran, ketebalan, jumlah baris paling banyak (0 = bebas), perataan, dan jarak huruf (per ukuran huruf).
#[derive(Clone, Copy)]
pub struct Gaya {
    pub u: f32,
    pub t: u16,
    pub baris: u8,
    pub rata: Rata,
    pub rapat: f32,
    pub tinggi: f32,
}
pub fn gaya(u: f32, t: u16) -> Gaya {
    Gaya { u, t, baris: 1, rata: Rata::Kiri, rapat: if u >= 18.0 { -0.022 } else { 0.0 }, tinggi: 1.32 }
}
impl Gaya {
    pub fn baris(self, baris: u8) -> Self {
        Gaya { baris, ..self }
    }
    pub fn tengah(self) -> Self {
        Gaya { rata: Rata::Tengah, ..self }
    }
    pub fn kanan(self) -> Self {
        Gaya { rata: Rata::Kanan, ..self }
    }
    pub fn tinggi(self, tinggi: f32) -> Self {
        Gaya { tinggi, ..self }
    }
}/// Gambar mentah (BGRA) dari utas lain, tinggal dijadikan gambar layar.
#[derive(Clone)]
pub struct Mentah {
    pub w: u32,
    pub h: u32,
    pub b: Vec<u8>,
}

impl Kanvas {
    /// Panel kaca utama.
    pub fn kaca(&self, q: Kotak, r: f32) {
        self.bayang(q, r, 14.0, 0.16);
        self.kaca_isi(q, r)
    }
    /// Bagian dalam panel kaca tanpa cincin bayangan di luarnya (yang mengenai dalamnya cukup satu lapis).
    pub fn kaca_dalam(&self, q: Kotak, r: f32) {
        self.bulat(kotak(q.x, q.y + 14.0 * 0.4, q.w, q.h), r, warna(0, 0, 0, if terang() { 0.05 } else { 0.16 * 0.85 }));
        self.kaca_isi(q, r)
    }
    fn kaca_isi(&self, q: Kotak, r: f32) {
        let t = terang();
        self.bulat(q, r, if t { asli(0.46) } else { warna(15, 11, 20, 0.4) });
        let z = if t { 2.4 } else { 1.0 };
        self.bulat_gradasi(q, r, (q.x, q.y), (q.x + q.w * 0.45, q.y + q.h.min(900.0)), &[(0.0, asli(0.15 * z)), (0.26, asli(0.045 * z)), (0.55, asli(0.0)), (1.0, asli(0.025 * z))]);
        self.tepi(q, r, 1.0)
    }
    /// Kaca kecil di dalam panel: kartu, tombol, kotak pintasan.
    pub fn kaca_kecil(&self, q: Kotak, r: f32, terang: f32) {
        self.bulat_gradasi(q, r, (q.x, q.y), (q.x + q.w * 0.18, q.bawah()), &[(0.0, putih(0.17 + terang)), (1.0, putih(0.07 + terang * 0.8))]);
        self.tepi(q, r, 0.62)
    }
    pub fn lebar(&self, s: &str, g: Gaya) -> f32 {
        self.susun(s, g, f32::INFINITY).w
    }
}

// ---------- huruf ----------
/// Huruf Plus Jakarta Sans diunduh dari Google Fonts tiap Halofy dibuka dan cuma disimpan di memori.
pub fn unduh_huruf() -> Vec<Vec<u8>> {
    let ambil = |u: &str| -> std::result::Result<Vec<u8>, String> {
        let mut b = vec![];
        agen().get(u).call().map_err(|e| e.to_string())?.into_reader().take(4_000_000).read_to_end(&mut b).map_err(|e| e.to_string())?;
        Ok(b)
    };
    let css = match ambil("https://fonts.googleapis.com/css2?family=Plus+Jakarta+Sans:wght@500;700;800&display=swap") {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            catat(format!("huruf: {e}"));
            return vec![];
        }
    };
    let l: Vec<&str> = css.split("url(").skip(1).filter_map(|x| x.split(')').next()).filter(|u| u.starts_with("https://fonts.gstatic.com/") && u.ends_with(".ttf")).collect();
    std::thread::scope(|s| l.iter().map(|u| s.spawn(|| ambil(u).ok())).collect::<Vec<_>>().into_iter().filter_map(|j| j.join().ok().flatten()).collect())
}
