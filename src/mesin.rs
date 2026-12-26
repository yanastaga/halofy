// Mesin gambar Mac dan Linux: OpenGL lewat femtovg. Bentuk dan ukurannya mengikuti versi Direct2D (windows/kanvas.rs).
use super::*;
use femtovg::imgref::Img;
use femtovg::renderer::OpenGl;
use femtovg::rgb::RGBA8;
use femtovg::{Canvas, Color, FillRule, FontId, ImageFlags, ImageId, LayerEffects, LineCap, LineJoin, MaskKind, Paint, Path, PixelFormat, RenderTarget, Solidity, TextContext, Transform2D};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub type Hasil<T> = std::result::Result<T, String>;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Warna {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
#[allow(non_snake_case)]
#[derive(Clone, Copy, Debug)]
pub struct Matriks {
    pub M11: f32,
    pub M12: f32,
    pub M21: f32,
    pub M22: f32,
    pub M31: f32,
    pub M32: f32,
}
fn ubah(m: Matriks) -> Transform2D {
    Transform2D::new(m.M11, m.M12, m.M21, m.M22, m.M31, m.M32)
}
fn cat(c: Warna) -> Color {
    Color::rgbaf(c.r, c.g, c.b, c.a.clamp(0.0, 1.0))
}

/// Tempat gambarnya ditampilkan: jendela utama atau Dynamic Island.
pub trait Layar {
    /// Perintah OpenGL sesudah ini ditujukan ke layar ini.
    fn pakai(&self);
    fn ukuran(&self, w: u32, t: u32);
    fn tukar(&self);
}

/// Gambar di memori kartu grafis. Dihapus begitu tidak ada lagi yang memakainya.
pub struct Gambar {
    id: ImageId,
    w: f32,
    h: f32,
    buang: Buang,
}
impl Drop for Gambar {
    fn drop(&mut self) {
        crate::data::kunci(&self.buang).push(self.id)
    }
}
pub type Bitmap = Arc<Gambar>;
/// Gambar yang menunggu dihapus. Gambarnya bisa dilepas dari utas mana pun, tapi menghapusnya harus di utas jendela.
type Buang = Arc<Mutex<Vec<ImageId>>>;
#[derive(Clone)]
pub struct Kecil {
    b: Bitmap,
    /// Ukuran menurut yang menggambar di atasnya.
    w: f32,
    h: f32,
}
pub struct Gradasi {
    a: (f32, f32),
    b: (f32, f32),
    l: Vec<(f32, Color)>,
}
impl Gradasi {
    /// z = perbesaran letaknya.
    fn cat(&self, z: f32) -> Paint {
        Paint::linear_gradient_stops(self.a.0 * z, self.a.1 * z, self.b.0 * z, self.b.1 * z, self.l.iter().copied())
    }
}

// ---------- huruf ----------
/// Plus Jakarta Sans: 500, 700, 800.
pub type Huruf = [FontId; 3];
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Aksara {
    Umum,
    Arab,
    Ibrani,
    Thai,
    India,
    Jepang,
    Korea,
    Han,
    Emoji,
}
fn aksara(c: char) -> Option<Aksara> {
    use Aksara::*;
    Some(match c as u32 {
        0..=0x24F | 0x2010..=0x2026 | 0x20AC | 0x2122 => return None,
        0x590..=0x5FF => Ibrani,
        0x600..=0x77F | 0x8A0..=0x8FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFE => Arab,
        0x900..=0xDFF => India,
        0xE00..=0xE7F => Thai,
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => Korea,
        0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => Jepang,
        0x2E80..=0x303F | 0x3100..=0x312F | 0x3200..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF => Han,
        0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x1F000..=0x1FAFF => Emoji,
        _ => Umum,
    })
}
/// Berkas huruf bawaan sistem untuk satu jenis aksara: alamat dan nomornya di dalam berkas itu.
#[cfg(target_os = "linux")]
fn berkas_huruf(a: Aksara) -> Vec<(String, u32)> {
    let pola = match a {
        Aksara::Umum => "sans-serif",
        Aksara::Arab => "sans-serif:lang=ar",
        Aksara::Ibrani => "sans-serif:lang=he",
        Aksara::Thai => "sans-serif:lang=th",
        Aksara::India => "sans-serif:lang=hi",
        Aksara::Jepang => "sans-serif:lang=ja",
        Aksara::Korea => "sans-serif:lang=ko",
        Aksara::Han => "sans-serif:lang=zh-cn",
        Aksara::Emoji => "emoji",
    };
    let mut l = vec![];
    if let Ok(o) = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", pola]).output() {
        let t = String::from_utf8_lossy(&o.stdout).into_owned();
        if let Some((f, i)) = t.split_once('\n') {
            l.push((f.to_string(), i.trim().parse::<u32>().unwrap_or(0) & 0xffff))
        }
    }
    for f in ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf", "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", "/usr/share/fonts/noto/NotoSans-Regular.ttf"] {
        l.push((f.into(), 0))
    }
    l
}
#[cfg(target_os = "macos")]
fn berkas_huruf(a: Aksara) -> Vec<(String, u32)> {
    let l: &[&str] = match a {
        Aksara::Umum | Aksara::Ibrani => &["SFNS.ttf", "HelveticaNeue.ttc"],
        Aksara::Arab => &["SFArabic.ttf", "GeezaPro.ttc"],
        Aksara::Thai => &["ThonburiUI.ttc", "Supplemental/Thonburi.ttc"],
        Aksara::India => &["Kohinoor.ttc"],
        Aksara::Jepang => &["ヒラギノ角ゴシック W3.ttc", "Hiragino Sans GB.ttc"],
        Aksara::Korea => &["AppleSDGothicNeo.ttc"],
        Aksara::Han => &["Hiragino Sans GB.ttc", "PingFang.ttc"],
        Aksara::Emoji => &["Apple Color Emoji.ttc"],
    };
    l.iter().chain(&["Supplemental/Arial Unicode.ttf", "Helvetica.ttc"]).map(|f| (format!("/System/Library/Fonts/{f}"), 0)).collect()
}
#[cfg(windows)]
fn berkas_huruf(a: Aksara) -> Vec<(String, u32)> {
    let f = match a {
        Aksara::Umum | Aksara::Arab | Aksara::Ibrani => "segoeui.ttf",
        Aksara::Thai => "LeelawUI.ttf",
        Aksara::India => "Nirmala.ttc",
        Aksara::Jepang => "YuGothM.ttc",
        Aksara::Korea => "malgun.ttf",
        Aksara::Han => "msyh.ttc",
        Aksara::Emoji => "seguiemj.ttf",
    };
    vec![(format!("C:/Windows/Fonts/{f}"), 0), ("C:/Windows/Fonts/segoeui.ttf".into(), 0)]
}
/// Huruf yang dipakai bersama oleh jendela utama dan island, supaya berkasnya cukup dibuka sekali.
#[derive(Clone, Default)]
pub struct Rak {
    ctx: TextContext,
    pakai: Rc<Cell<Option<Huruf>>>,
    sistem: Rc<RefCell<HashMap<Aksara, Option<FontId>>>>,
}
impl Rak {
    /// Berkasnya dipetakan, bukan disalin: yang masuk memori cuma bagian yang terpakai.
    fn sistem(&self, a: Aksara) -> Option<FontId> {
        *self.sistem.borrow_mut().entry(a).or_insert_with(|| {
            let r = berkas_huruf(a).into_iter().find_map(|(f, i)| {
                let m = unsafe { memmap2::Mmap::map(&std::fs::File::open(f).ok()?) }.ok()?;
                self.ctx.add_shared_font_with_index(m, i).ok()
            });
            if r.is_none() {
                catat("huruf sistem tidak ditemukan")
            }
            r
        })
    }
    /// Huruf untuk satu tulisan: yang utama dulu, lalu cadangan yang memang dibutuhkan isinya.
    fn untuk(&self, s: &str, tebal: u16) -> Vec<FontId> {
        let mut l = vec![];
        if let Some(h) = self.pakai.get() {
            l.push(h[if tebal < 600 { 0 } else if tebal < 750 { 1 } else { 2 }])
        }
        let mut a: Vec<Aksara> = vec![];
        for x in s.chars().filter_map(aksara) {
            if !a.contains(&x) {
                a.push(x)
            }
        }
        if l.is_empty() || !a.is_empty() {
            l.extend(self.sistem(Aksara::Umum))
        }
        for x in a.into_iter().filter(|x| *x != Aksara::Umum).take(6) {
            if let Some(f) = self.sistem(x).filter(|f| !l.contains(f)) {
                l.push(f)
            }
        }
        l
    }
}

// ---------- teks ----------
#[derive(PartialEq, Eq, Hash)]
struct KunciTeks(String, u32, u16, u32, u8, Rata);
struct Baris {
    s: String,
    x: f32,
    /// Huruf pertamanya di teks utuh, dihitung dalam UTF-16.
    mulai: u32,
    /// Tepi kiri tiap huruf, dan satu tepi kanan di ujungnya: (nomor UTF-16 dari awal baris, letak).
    tepi: Vec<(u32, f32)>,
}
pub struct Teks {
    baris: Vec<Baris>,
    huruf: Vec<FontId>,
    g: Gaya,
    pub w: f32,
    pub h: f32,
    dipakai: Cell<u32>,
}
impl Baris {
    fn letak(&self, n: u32) -> f32 {
        self.x + self.tepi.iter().rev().find(|t| t.0 <= n).or(self.tepi.first()).map_or(0.0, |t| t.1)
    }
}
impl Teks {
    fn tb(&self) -> f32 {
        self.g.u * self.g.tinggi
    }
    /// Letak kursor sebelum huruf ke-n (dihitung dalam UTF-16).
    pub fn letak(&self, n: u32) -> (f32, f32) {
        let i = self.baris.iter().rposition(|b| b.mulai <= n).unwrap_or(0);
        self.baris.get(i).map_or((0.0, 0.0), |b| (b.letak(n - b.mulai.min(n)), i as f32 * self.tb()))
    }
    /// Kotak-kotak yang ditempati huruf a sampai b.
    pub fn daerah(&self, a: u32, b: u32) -> Vec<Kotak> {
        let mut l = vec![];
        for (i, r) in self.baris.iter().enumerate() {
            let akhir = r.mulai + r.tepi.last().map_or(0, |t| t.0);
            if a.max(r.mulai) < b.min(akhir) {
                let (x, x2) = (r.letak(a.saturating_sub(r.mulai)), r.letak(b.min(akhir) - r.mulai));
                l.push(kotak(x, i as f32 * self.tb(), x2 - x, self.tb()))
            }
        }
        l
    }
    /// Sela huruf yang paling dekat dengan titik ini.
    pub fn dekat(&self, x: f32, y: f32) -> Option<u32> {
        let b = self.baris.get(((y / self.tb()).max(0.0) as usize).min(self.baris.len().checked_sub(1)?))?;
        let d = |t: &(u32, f32)| (b.x + t.1 - x).abs();
        b.tepi.iter().min_by(|p, q| d(p).total_cmp(&d(q))).map(|t| b.mulai + t.0)
    }
}

pub struct Kanvas {
    c: RefCell<Canvas<OpenGl>>,
    layar: Box<dyn Layar>,
    pub rak: Rak,
    /// Isi layar disimpan di sini, jadi boleh digambar ulang sebagian saja.
    isi: RefCell<Option<Bitmap>>,
    ukuran: Cell<(u32, u32)>,
    gerak: Cell<Option<Matriks>>,
    /// Letak titik nol lapisan yang sedang dibuka.
    asal: Cell<(f32, f32)>,
    ikon: RefCell<HashMap<usize, Rc<Path>>>,
    topeng: RefCell<HashMap<Vec<u32>, Bitmap>>,
    teks: RefCell<HashMap<KunciTeks, Rc<Teks>>>,
    buang: Buang,
    ke: Cell<u32>,
    /// Lengkung sudut jendela, untuk sistem yang tidak membulatkannya sendiri.
    pub sudut: Cell<f32>,
    /// Kepekatan seluruh isinya, untuk island yang muncul dan hilang perlahan.
    pub pudar: Cell<f32>,
    pub k: f32,
}
fn kotak_bulat(q: Kotak, r: f32) -> Path {
    let mut p = Path::new();
    let r = r.min(q.w / 2.0).min(q.h / 2.0);
    if r > 0.0 {
        p.rounded_rect(q.x, q.y, q.w, q.h, r)
    } else {
        p.rect(q.x, q.y, q.w, q.h)
    }
    p
}

impl Kanvas {
    pub fn baru(gl: OpenGl, layar: Box<dyn Layar>, rak: Rak, w: u32, t: u32, k: f32) -> Hasil<Self> {
        let c = Canvas::new_with_text_context(gl, rak.ctx.clone()).map_err(|e| format!("{e:?}"))?;
        Ok(Kanvas {
            c: RefCell::new(c),
            layar,
            rak,
            isi: RefCell::default(),
            ukuran: Cell::new((w.max(1), t.max(1))),
            gerak: Cell::new(None),
            asal: Cell::new((0.0, 0.0)),
            ikon: RefCell::default(),
            topeng: RefCell::default(),
            teks: RefCell::default(),
            buang: Arc::default(),
            ke: Cell::new(0),
            sudut: Cell::new(0.0),
            pudar: Cell::new(1.0),
            k,
        })
    }
    pub fn ukuran(&self, w: u32, t: u32) {
        self.ukuran.set((w.max(1), t.max(1)));
        self.layar.pakai();
        self.layar.ukuran(w.max(1), t.max(1))
    }
    pub fn pakai_huruf(&mut self, h: Huruf) {
        self.rak.pakai.set(Some(h));
        self.bersihkan_teks()
    }
    pub fn koleksi(&self) -> Option<Huruf> {
        self.rak.pakai.get()
    }
    pub fn bersihkan_teks(&self) {
        self.teks.borrow_mut().clear()
    }
    fn kosong(&self, w: u32, h: u32) -> Option<Bitmap> {
        self.layar.pakai();
        let id = self.c.borrow_mut().create_image_empty(w as usize, h as usize, PixelFormat::Rgba8, ImageFlags::FLIP_Y | ImageFlags::PREMULTIPLIED).ok()?;
        Some(Arc::new(Gambar { id, w: w as f32, h: h as f32, buang: self.buang.clone() }))
    }
    fn dasar(&self) {
        let mut c = self.c.borrow_mut();
        c.reset_transform();
        c.translate(self.asal.get().0, self.asal.get().1);
        c.scale(self.k, self.k)
    }
    pub fn mulai(&self) {
        self.layar.pakai();
        self.ke.set(self.ke.get().wrapping_add(1));
        let (w, t) = self.ukuran.get();
        if self.isi.borrow().as_ref().is_none_or(|b| (b.w, b.h) != (w as f32, t as f32)) {
            let b = self.kosong(w, t);
            *self.isi.borrow_mut() = b
        }
        {
            let mut c = self.c.borrow_mut();
            for i in crate::data::kunci(&self.buang).drain(..) {
                c.delete_image(i)
            }
            c.set_size(w, t, 1.0);
            c.reset();
            if let Some(b) = self.isi.borrow().as_ref() {
                c.set_render_target(RenderTarget::Image(b.id))
            }
        }
        self.pindah(None);
        // Teks yang sudah lama tidak tampil dibuang.
        if self.ke.get() % 240 == 0 {
            let n = self.ke.get();
            self.teks.borrow_mut().retain(|_, t| n.wrapping_sub(t.dipakai.get()) < 240)
        }
    }
    /// Kosongkan seluruh isi layar jadi tembus pandang.
    pub fn kosongkan(&self) {
        let (w, t) = self.ukuran.get();
        self.c.borrow_mut().clear_rect(0, 0, w, t, Color::rgbaf(0.0, 0.0, 0.0, 0.0))
    }
    pub fn selesai(&self) -> Hasil<()> {
        let (w, t) = self.ukuran.get();
        {
            let mut c = self.c.borrow_mut();
            c.set_render_target(RenderTarget::Screen);
            c.reset_transform();
            c.reset_scissor();
            c.clear_rect(0, 0, w, t, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
            if let Some(b) = self.isi.borrow().as_ref() {
                let (q, r) = (kotak(0.0, 0.0, b.w, b.h), self.sudut.get() * self.k);
                c.fill_path(&kotak_bulat(q, r), &Paint::image(b.id, 0.0, 0.0, b.w, b.h, 0.0, self.pudar.get()).with_anti_alias(r > 0.0));
                if r > 0.0 {
                    // Garis tepi tipis, supaya jendelanya tidak menyatu dengan yang di belakangnya.
                    let t = self.k.max(1.0);
                    c.stroke_path(&kotak_bulat(q.dalam(t / 2.0), r - t / 2.0), &Paint::color(Color::rgbaf(1.0, 1.0, 1.0, 0.14)).with_line_width(t))
                }
            }
            c.flush_to_output(());
        }
        #[cfg(feature = "uji")]
        self.potret();
        self.layar.tukar();
        Ok(())
    }
    /// Hanya untuk pengujian: simpan isi layar kalau ada berkas "potret" di folder program.
    #[cfg(feature = "uji")]
    fn potret(&self) {
        let f = crate::data::folder().join("potret");
        if !f.exists() || self.k <= 0.0 {
            return;
        }
        // Isi berkasnya nama gambar yang diminta; kosong berarti mentahannya saja. Yang namanya memuat "pulau" jatah kanvas island.
        let n = std::fs::read_to_string(&f).unwrap_or_default();
        if n.contains("pulau") != (self.ukuran.get().1 < 400) {
            return;
        }
        if let Ok(m) = self.c.borrow_mut().screenshot() {
            // Namanya berakhiran .film: tiap gambar ditambahkan ke satu berkas, didahului jamnya (ms), sampai permintaannya dihapus.
            if n.trim().ends_with(".film") {
                let mut o = (crate::data::kini() as u64).to_le_bytes().to_vec();
                o.extend(m.pixels().flat_map(|p| [p.r, p.g, p.b, p.a]));
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(n.trim()) {
                    let _ = std::io::Write::write_all(&mut f, &o);
                }
                return;
            }
            if !n.trim().is_empty() {
                let b: Vec<u8> = m.pixels().flat_map(|p| [p.r, p.g, p.b, p.a]).collect();
                let _ = image::save_buffer(n.trim(), &b, m.width() as u32, m.height() as u32, image::ExtendedColorType::Rgba8);
                let _ = std::fs::remove_file(f);
                return;
            }
            let mut o = vec![];
            o.extend((m.width() as u32).to_le_bytes());
            o.extend((m.height() as u32).to_le_bytes());
            o.extend(m.pixels().flat_map(|p| [p.b, p.g, p.r, p.a]));
            let _ = std::fs::write(crate::data::folder().join("potret.raw"), o);
        }
        let _ = std::fs::remove_file(f);
    }
    pub fn pindah(&self, m: Option<Matriks>) {
        self.gerak.set(m);
        self.dasar();
        if let Some(m) = m {
            self.c.borrow_mut().set_transform(&ubah(m))
        }
    }
    pub fn potong(&self, q: Kotak, f: impl FnOnce()) {
        self.potong_mulai(q);
        f();
        self.potong_usai()
    }
    pub fn potong_mulai(&self, q: Kotak) {
        let mut c = self.c.borrow_mut();
        c.save();
        c.intersect_scissor(q.x, q.y, q.w.max(0.0), q.h.max(0.0))
    }
    pub fn potong_usai(&self) {
        self.c.borrow_mut().restore();
        // Pemotongan tidak boleh ikut mengembalikan perpindahan yang diminta di dalamnya.
        self.pindah(self.gerak.get())
    }

    // ---- bentuk
    pub fn bulat(&self, q: Kotak, r: f32, c: Warna) {
        if c.a > 0.002 && q.w > 0.0 && q.h > 0.0 {
            self.c.borrow_mut().fill_path(&kotak_bulat(q, r), &Paint::color(cat(c)))
        }
    }
    fn tepian(&self, q: Kotak, r: f32, p: Paint, tebal: f32) {
        self.c.borrow_mut().stroke_path(&kotak_bulat(q.dalam(tebal / 2.0), r - tebal / 2.0), &p.with_line_width(tebal))
    }
    pub fn bingkai(&self, q: Kotak, r: f32, c: Warna, tebal: f32) {
        self.tepian(q, r, Paint::color(cat(c)), tebal)
    }
    fn pena(c: Warna, tebal: f32) -> Paint {
        Paint::color(cat(c)).with_line_width(tebal).with_line_cap(LineCap::Round).with_line_join(LineJoin::Round)
    }
    pub fn garis(&self, a: (f32, f32), b: (f32, f32), c: Warna, tebal: f32) {
        self.garis_sambung(&[a, b], c, tebal)
    }
    /// Garis patah-patah yang menyambung, tanpa bintik di sambungannya.
    pub fn garis_sambung(&self, l: &[(f32, f32)], c: Warna, tebal: f32) {
        let Some(awal) = l.first() else { return };
        let mut p = Path::new();
        p.move_to(awal.0, awal.1);
        for t in &l[1..] {
            p.line_to(t.0, t.1)
        }
        self.c.borrow_mut().stroke_path(&p, &Self::pena(c, tebal))
    }
    pub fn gradasi(&self, a: (f32, f32), b: (f32, f32), l: &[(f32, Warna)]) -> Option<Gradasi> {
        Some(Gradasi { a, b, l: l.iter().map(|x| (x.0, cat(x.1))).collect() })
    }
    pub fn bulat_gradasi(&self, q: Kotak, r: f32, a: (f32, f32), b: (f32, f32), l: &[(f32, Warna)]) {
        if let Some(g) = self.gradasi(a, b, l) {
            self.c.borrow_mut().fill_path(&kotak_bulat(q, r), &g.cat(1.0))
        }
    }
    /// Garis tepi kaca: terang di sudut kiri atas, meredup di tengah, terang tipis lagi di kanan bawah.
    pub fn tepi(&self, q: Kotak, r: f32, kuat: f32) {
        if let Some(g) = self.gradasi((q.x, q.y), (q.x + q.w.min(q.h * 1.6), q.bawah()), &[(0.0, putih(0.42 * kuat)), (0.4, putih(0.13 * kuat)), (0.75, putih(0.09 * kuat)), (1.0, putih(0.2 * kuat))]) {
            self.tepian(q, r, g.cat(1.0), 1.0)
        }
    }
    pub fn bayang(&self, q: Kotak, r: f32, luas: f32, a: f32) {
        // Dua bayangan yang memudar lurus, jumlahnya sama dengan cincin-cincin tipis di versi Direct2D.
        let a = if terang() { a * 0.36 } else { a } * 0.85;
        let (y, l) = (q.y + luas * 0.4, luas * 1.25);
        let mut c = self.c.borrow_mut();
        for (l, a) in [(l, a * 0.5), (l * 0.5, a * 0.5)] {
            let p = kotak(q.x - l, y - l, q.w + l * 2.0, q.h + l * 2.0);
            let d = kotak(q.x - l / 2.0, y - l / 2.0, q.w + l, q.h + l);
            c.fill_path(&kotak_bulat(p, r + l), &Paint::box_gradient(d.x, d.y, d.w, d.h, r + l / 2.0, l, cat(warna(0, 0, 0, a)), cat(warna(0, 0, 0, 0.0))))
        }
    }

    // ---- gambar
    pub fn jadikan(&self, m: &Mentah) -> Option<Bitmap> {
        let p: Vec<RGBA8> = m.b.chunks_exact(4).map(|p| RGBA8::new(p[2], p[1], p[0], p[3])).collect();
        self.layar.pakai();
        let f = if m.w.min(m.h) >= 128 { ImageFlags::PREMULTIPLIED | ImageFlags::GENERATE_MIPMAPS } else { ImageFlags::PREMULTIPLIED };
        let id = self.c.borrow_mut().create_image(Img::new(&p[..], m.w as usize, m.h as usize), f).ok()?;
        Some(Arc::new(Gambar { id, w: m.w as f32, h: m.h as f32, buang: self.buang.clone() }))
    }
    /// Gambar memenuhi kotak (dipotong seperlunya) dengan sudut bulat.
    pub fn gambar(&self, b: &Bitmap, q: Kotak, r: f32, a: f32) {
        let z = (q.w / b.w).max(q.h / b.h);
        let (w, h) = (b.w * z, b.h * z);
        let p = Paint::image(b.id, q.x + (q.w - w) / 2.0, q.y + (q.h - h) / 2.0, w, h, 0.0, a);
        self.c.borrow_mut().fill_path(&kotak_bulat(q, r), &p)
    }
    /// Gambar ke kanvas kecil yang kemudian dibesarkan; dipakai untuk latar yang memang buram.
    pub fn kecil(&self, w: f32, h: f32, bagi: f32) -> Option<Kecil> {
        let b = self.kosong((w / bagi).max(8.0) as u32, (h / bagi).max(8.0) as u32)?;
        Some(Kecil { b, w, h })
    }
    /// Kerjakan `f` di gambar lain, lalu kembali ke layar.
    fn di(&self, b: &Bitmap, z: (f32, f32), f: impl FnOnce()) {
        let lama = self.gerak.get();
        let asal = self.asal.replace((0.0, 0.0));
        {
            let mut c = self.c.borrow_mut();
            c.save();
            c.set_render_target(RenderTarget::Image(b.id));
            c.reset_transform();
            c.reset_scissor();
            c.scale(z.0, z.1)
        }
        f();
        {
            let mut c = self.c.borrow_mut();
            c.set_render_target(self.isi.borrow().as_ref().map_or(RenderTarget::Screen, |b| RenderTarget::Image(b.id)));
            c.restore()
        }
        self.gerak.set(lama);
        self.asal.set(asal)
    }
    /// Isi kanvas kecil: `f` menerima fungsi untuk menempel gambar dengan letak dan kepekatannya.
    pub fn isi_kecil(&self, rt: &Kecil, dasar: Warna, f: impl FnOnce(&dyn Fn(Matriks, &Bitmap, Kotak, f32))) {
        self.di(&rt.b, (rt.b.w / rt.w, rt.b.h / rt.h), || {
            self.c.borrow_mut().clear_rect(0, 0, rt.b.w as u32, rt.b.h as u32, cat(dasar));
            f(&|m, b, q, a| {
                let mut c = self.c.borrow_mut();
                c.save();
                c.set_transform(&ubah(m));
                c.fill_path(&kotak_bulat(q, 0.0), &Paint::image(b.id, q.x, q.y, q.w, q.h, 0.0, a).with_anti_alias(false));
                c.restore()
            })
        })
    }
    /// Gambar kanvas kecil dibesarkan sampai memenuhi kotaknya.
    pub fn tempel_kecil(&self, rt: &Kecil, q: Kotak) {
        self.c.borrow_mut().fill_path(&kotak_bulat(q, 0.0), &Paint::image(rt.b.id, q.x, q.y, q.w, q.h, 0.0, 1.0).with_anti_alias(false))
    }
    /// Lapisan dengan sudut bulat dan, kalau perlu, memudar mengikuti gradasi.
    pub fn lapis(&self, q: Kotak, r: f32, pudar: Option<&Gradasi>, f: impl FnOnce()) {
        let m = self.topeng(q, r, pudar);
        let (x, y) = self.c.borrow().transform().transform_point(q.x, q.y);
        self.potong_mulai(q);
        let e = match &m {
            Some(m) => LayerEffects::new().with_mask(m.id, MaskKind::Alpha, x, y, q.w * self.k, q.h * self.k),
            None => LayerEffects::new(),
        };
        // Lapisan punya titik nol sendiri. Geserannya diingat, karena teks dan perpindahan menyetel ulang letaknya.
        let lama = self.asal.get();
        {
            let mut c = self.c.borrow_mut();
            let a = c.transform().0;
            let _ = c.begin_layer(&e); // kalau tidak muat, isinya digambar biasa
            let b = c.transform().0;
            self.asal.set((lama.0 + b[4] - a[4], lama.1 + b[5] - a[5]))
        }
        f();
        self.c.borrow_mut().end_layer();
        self.asal.set(lama);
        self.potong_usai()
    }
    /// Pola kepekatan untuk `lapis`. Bentuknya jarang berubah, jadi disimpan.
    fn topeng(&self, q: Kotak, r: f32, g: Option<&Gradasi>) -> Option<Bitmap> {
        let (w, h) = ((q.w * self.k).ceil().clamp(1.0, 8192.0), (q.h * self.k).ceil().clamp(1.0, 8192.0));
        let (a, b) = g.map_or(((0.0, 0.0), (0.0, 1.0)), |g| ((g.a.0 - q.x, g.a.1 - q.y), (g.b.0 - q.x, g.b.1 - q.y)));
        let l: Vec<(f32, Color)> = g.map_or(vec![(0.0, Color::white()), (1.0, Color::white())], |g| g.l.iter().map(|x| (x.0, Color::rgbaf(1.0, 1.0, 1.0, x.1.a))).collect());
        let kunci: Vec<u32> = [w, h, r, a.0, a.1, b.0, b.1].into_iter().chain(l.iter().flat_map(|x| [x.0, x.1.a])).map(|v| (v * 64.0) as i32 as u32).collect();
        if let Some(b) = self.topeng.borrow().get(&kunci) {
            return Some(b.clone());
        }
        let m = self.kosong(w as u32, h as u32)?;
        self.di(&m, (self.k, self.k), || {
            let mut c = self.c.borrow_mut();
            c.clear_rect(0, 0, w as u32, h as u32, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
            c.fill_path(&kotak_bulat(kotak(0.0, 0.0, q.w, q.h), r), &Paint::linear_gradient_stops(a.0, a.1, b.0, b.1, l))
        });
        let mut t = self.topeng.borrow_mut();
        if t.len() >= 12 {
            t.clear()
        }
        t.insert(kunci, m.clone());
        Some(m)
    }

    // ---- ikon: bentuk SVG 24x24
    pub fn ikon(&self, d: &'static str, x: f32, y: f32, u: f32, c: Warna) {
        self.ikon_isi(d, x, y, u, c, None)
    }
    /// x dan y = titik tengahnya. garis = digambar garisnya saja setebal itu.
    pub fn ikon_isi(&self, d: &'static str, x: f32, y: f32, u: f32, w: Warna, garis: Option<f32>) {
        let g = self.ikon.borrow_mut().entry(d.as_ptr() as usize).or_insert_with(|| Rc::new(svg(d))).clone();
        let mut c = self.c.borrow_mut();
        c.save();
        c.translate(x - u / 2.0, y - u / 2.0);
        c.scale(u / 24.0, u / 24.0);
        match garis {
            Some(t) => c.stroke_path(&g, &Self::pena(w, t)),
            None => c.fill_path(&g, &Paint::color(cat(w)).with_fill_rule(FillRule::EvenOdd)),
        }
        c.restore()
    }

    // ---- teks
    // Ukuran hurufnya dihitung dalam piksel layar, bukan lewat perbesaran kanvas, karena yang terakhir dibulatkan femtovg dan hurufnya jadi buram di skala 125%.
    fn cat_teks(&self, p: Paint, h: &[FontId], g: Gaya) -> Paint {
        p.with_font(h).with_font_size(g.u * self.k).with_letter_spacing(g.rapat * g.u * self.k)
    }
    pub fn susun(&self, s: &str, g: Gaya, w: f32) -> Rc<Teks> {
        let w = if w.is_finite() { w.max(1.0) } else { 20_000.0 };
        let k = KunciTeks(s.into(), (g.u * 16.0) as u32, g.t, (w * 2.0) as u32, g.baris, g.rata);
        let n = self.ke.get();
        if let Some(t) = self.teks.borrow().get(&k) {
            t.dipakai.set(n);
            return t.clone();
        }
        let t = Rc::new(self.buat_teks(s, g, w, n));
        self.teks.borrow_mut().insert(k, t.clone());
        t
    }
    fn buat_teks(&self, s: &str, g: Gaya, w: f32, n: u32) -> Teks {
        let huruf = self.rak.untuk(s, g.t);
        let p = self.cat_teks(Paint::default(), &huruf, g);
        let mut c = self.c.borrow_mut();
        c.save();
        c.reset_transform();
        let mut baris: Vec<Baris> = vec![];
        let (mut awal, mut lebar) = (0u32, 0f32);
        // Titik-titiknya diukur tersendiri untuk memotong baris yang kepanjangan.
        let titik = c.measure_text(0.0, 0.0, "…", &p).map_or(0.0, |m| m.width() / self.k);
        for (i, par) in s.split('\n').enumerate() {
            if i > 0 {
                awal += 1
            }
            if g.baris > 0 && baris.len() >= g.baris as usize {
                break;
            }
            // Lebar tiap huruf: (nomor byte, huruf, lebar).
            let mut l: Vec<(usize, char, f32)> = par.char_indices().map(|(i, c)| (i, c, 0.0)).collect();
            if let Ok(m) = c.measure_text(0.0, 0.0, par, &p) {
                for h in &m.glyphs {
                    let j = l.partition_point(|x| x.0 <= h.byte_index).max(1) - 1;
                    if let Some(x) = l.get_mut(j) {
                        x.2 += h.advance_x / self.k + g.rapat * g.u
                    }
                }
            }
            let jumlah = |l: &[(usize, char, f32)]| -> f32 {
                let n = l.iter().rposition(|x| x.1 != ' ').map_or(0, |i| i + 1);
                l[..n].iter().map(|x| x.2).sum()
            };
            let mut a = 0;
            loop {
                let sisa = &l[a..];
                let akhir = g.baris > 0 && baris.len() + 1 == g.baris as usize;
                let (n, potong) = if jumlah(sisa) <= w + 0.01 {
                    (sisa.len(), false)
                } else if akhir || g.baris == 1 {
                    let mut x = titik;
                    let n = sisa.iter().take_while(|h| {
                        x += h.2;
                        x <= w
                    });
                    (n.count(), true)
                } else {
                    // Turun baris di spasi atau di antara huruf Han dan Jepang; kata yang kepanjangan dipotong di tengah.
                    let (mut x, mut putus, mut muat) = (0.0, 0, 0);
                    for (j, h) in sisa.iter().enumerate() {
                        x += h.2;
                        if x > w && h.1 != ' ' {
                            break;
                        }
                        muat = j + 1;
                        if h.1 == ' ' || h.1 == '-' || h.1 as u32 >= 0x2E80 && !(0xAC00..=0xD7AF).contains(&(h.1 as u32)) {
                            putus = j + 1
                        }
                    }
                    (if putus > 0 { putus } else { muat.max(1) }, false)
                };
                let d = &sisa[..n];
                let mut t: String = d.iter().map(|x| x.1).collect();
                let (mut x, mut u, mut tepi) = (0.0, 0, vec![(0, 0.0)]);
                for h in d {
                    x += h.2;
                    u += h.1.len_utf16() as u32;
                    tepi.push((u, x))
                }
                let mut lb = jumlah(d);
                if potong {
                    t.truncate(t.trim_end().len());
                    t.push('…');
                    lb += titik
                }
                lebar = lebar.max(lb);
                let geser = match g.rata {
                    Rata::Kiri => 0.0,
                    Rata::Tengah => (w - lb) / 2.0,
                    Rata::Kanan => w - lb,
                };
                baris.push(Baris { s: t, x: geser, mulai: awal, tepi });
                awal += u;
                a += n;
                if a >= l.len() || potong || akhir {
                    awal += l[a.min(l.len())..].iter().map(|x| x.1.len_utf16() as u32).sum::<u32>();
                    break;
                }
            }
        }
        c.restore();
        let h = baris.len() as f32 * g.u * g.tinggi;
        Teks { baris, huruf, g, w: lebar, h, dipakai: Cell::new(n) }
    }
    fn tulis_cat(&self, t: &Teks, x: f32, y: f32, p: Paint, bulatkan: bool) {
        let p = self.cat_teks(p, &t.huruf, t.g);
        let (mut c, k) = (self.c.borrow_mut(), self.k);
        c.save();
        c.reset_transform();
        c.translate(self.asal.get().0, self.asal.get().1);
        if let Some(m) = self.gerak.get() {
            c.set_transform(&ubah(Matriks { M31: m.M31 * k, M32: m.M32 * k, ..m }))
        }
        let mut y = (y + t.g.u * (t.g.tinggi / 2.0 + 0.36)) * k;
        for b in &t.baris {
            // Huruf yang diam ditaruh pas di piksel supaya tajam.
            let _ = c.fill_text((x + b.x) * k, if bulatkan { y.round() } else { y }, &b.s, &p);
            y += t.tb() * k
        }
        c.restore()
    }
    /// Tulis teks; hasilnya lebar dan tinggi yang terpakai.
    pub fn tulis(&self, s: &str, g: Gaya, x: f32, y: f32, w: f32, c: Warna) -> (f32, f32) {
        if s.is_empty() {
            return (0.0, 0.0);
        }
        let t = self.susun(s, g, w);
        self.tulis_cat(&t, x, y, Paint::color(cat(c)), true);
        (t.w, t.h)
    }
    /// Dua yang di bawah ini untuk teks yang bergerak: letaknya tidak dibulatkan ke piksel supaya tidak tersendat.
    pub fn tulis_kuas(&self, t: &Teks, x: f32, y: f32, b: &Gradasi) {
        self.tulis_cat(t, x, y, b.cat(self.k), false)
    }
    pub fn tulis_teks(&self, t: &Teks, x: f32, y: f32, c: Warna) {
        self.tulis_cat(t, x, y, Paint::color(cat(c)), false)
    }
}

/// Baca bentuk SVG (perintah M L H V C S A Z, besar maupun kecil).
fn svg(d: &str) -> Path {
    let (b, mut i) = (d.as_bytes(), 0);
    let angka = |i: &mut usize, bendera: bool| -> f32 {
        while *i < b.len() && (b[*i] == b' ' || b[*i] == b',') {
            *i += 1
        }
        let a = *i;
        if bendera {
            *i += 1;
            return if b.get(a) == Some(&b'1') { 1.0 } else { 0.0 };
        }
        let mut koma = false;
        while *i < b.len() {
            match b[*i] {
                b'-' | b'+' if *i == a => {}
                b'.' if !koma => koma = true,
                b'0'..=b'9' => {}
                _ => break,
            }
            *i += 1
        }
        d[a..*i].parse().unwrap_or(0.0)
    };
    let mut s = Path::new();
    let (mut x, mut y, mut ax, mut ay, mut kx, mut ky, mut c) = (0f32, 0f32, 0f32, 0f32, 0f32, 0f32, b'M');
    while i < b.len() {
        while i < b.len() && (b[i] == b' ' || b[i] == b',') {
            i += 1
        }
        if i >= b.len() {
            break;
        }
        if b[i].is_ascii_alphabetic() {
            c = b[i];
            i += 1
        }
        let (ox, oy) = if c.is_ascii_lowercase() { (x, y) } else { (0.0, 0.0) };
        let n = |i: &mut usize| angka(i, false);
        let lama = (x, y);
        match c.to_ascii_uppercase() {
            b'M' => {
                (x, y) = (ox + n(&mut i), oy + n(&mut i));
                (ax, ay) = (x, y);
                s.move_to(x, y);
                c = if c == b'm' { b'l' } else { b'L' };
            }
            b'L' => {
                (x, y) = (ox + n(&mut i), oy + n(&mut i));
                s.line_to(x, y)
            }
            b'H' => {
                x = ox + n(&mut i);
                s.line_to(x, y)
            }
            b'V' => {
                y = oy + n(&mut i);
                s.line_to(x, y)
            }
            k @ (b'C' | b'S') => {
                let p1 = if k == b'C' { (ox + n(&mut i), oy + n(&mut i)) } else { (2.0 * x - kx, 2.0 * y - ky) };
                let p2 = (ox + n(&mut i), oy + n(&mut i));
                (x, y) = (ox + n(&mut i), oy + n(&mut i));
                (kx, ky) = p2;
                s.bezier_to(p1.0, p1.1, p2.0, p2.1, x, y);
                continue;
            }
            b'A' => {
                let (rx, ry, r) = (n(&mut i), n(&mut i), n(&mut i));
                let (besar, arah) = (angka(&mut i, true), angka(&mut i, true));
                (x, y) = (ox + angka(&mut i, false), oy + angka(&mut i, false));
                s.svg_arc_to(rx, ry, r.to_radians(), besar > 0.5, arah > 0.5, x, y)
            }
            b'Z' => {
                s.close();
                s.solidity(Solidity::Solid);
                (x, y) = (ax, ay);
                // Sesudah z bisa langsung m, atau garis baru dari titik awal.
                let mut j = i;
                while j < b.len() && b[j] == b' ' {
                    j += 1
                }
                if j < b.len() && !b[j].eq_ignore_ascii_case(&b'm') {
                    s.move_to(x, y)
                }
            }
            _ => i += 1,
        }
        (kx, ky) = (x, y);
        if (x, y) == lama && i >= b.len() {
            break;
        }
    }
    s
}

/// Jadikan berkas-berkas huruf satu keluarga yang bisa dipakai. Urutannya dari Google Fonts: 500, 700, 800.
pub fn susun_huruf(k: &Kanvas, l: &[Vec<u8>]) -> Hasil<Huruf> {
    let f: Vec<FontId> = l.iter().filter_map(|b| k.rak.ctx.add_shared_font_with_index(b.clone(), 0).ok()).collect();
    match f[..] {
        [a, b, c] => Ok([a, b, c]),
        _ => Err(format!("cuma {} dari 3 huruf yang terbaca", f.len())),
    }
}
