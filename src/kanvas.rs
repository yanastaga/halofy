// Alat gambar: bentuk, teks, ikon, dan gambar lewat Direct2D bawaan Windows. Tidak ada mesin browser.
use crate::data::{agen, catat};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::Read;
use std::rc::Rc;
use windows::core::{w, Interface, Result, HSTRING};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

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
    pub fn r(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
    fn rr(&self, r: f32) -> D2D1_ROUNDED_RECT {
        let r = r.min(self.w / 2.0).min(self.h / 2.0).max(0.0);
        D2D1_ROUNDED_RECT { rect: self.r(), radiusX: r, radiusY: r }
    }
}
pub type Warna = D2D1_COLOR_F;
pub const fn warna(r: u8, g: u8, b: u8, a: f32) -> Warna {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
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
    D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a }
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
pub fn titik(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}
pub fn matriks(sx: f32, sy: f32, x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: x, M32: y }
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
}
#[derive(PartialEq, Eq, Hash)]
struct KunciTeks(String, u32, u16, u32, u8, Rata);
pub struct Teks {
    pub l: IDWriteTextLayout,
    pub w: f32,
    pub h: f32,
    dipakai: Cell<u32>,
}

pub struct Kanvas {
    pub pabrik: ID2D1Factory,
    pub rt: ID2D1HwndRenderTarget,
    pub huruf: IDWriteFactory,
    koleksi: Option<IDWriteFontCollection>,
    kuas: ID2D1SolidColorBrush,
    ujung: ID2D1StrokeStyle,
    ikon: RefCell<HashMap<usize, ID2D1PathGeometry>>,
    /// Susunan warna gradasi yang sudah pernah dibuat; membuatnya mahal, memakainya murah.
    warna: RefCell<HashMap<Vec<u32>, ID2D1GradientStopCollection>>,
    teks: RefCell<HashMap<KunciTeks, Rc<Teks>>>,
    ke: Cell<u32>,
    pub k: f32,
}

/// Gambar mentah (BGRA) dari utas lain, tinggal dijadikan gambar layar.
#[derive(Clone)]
pub struct Mentah {
    pub w: u32,
    pub h: u32,
    pub b: Vec<u8>,
}

impl Kanvas {
    pub fn baru(h: HWND, w: u32, t: u32, k: f32, koleksi: Option<IDWriteFontCollection>) -> Result<Self> {
        unsafe {
            let pabrik: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            // Isi layar dipertahankan, jadi boleh digambar ulang sebagian saja.
            // Langsung ditampilkan tanpa menunggu layar; iramanya diatur sendiri di jendela.rs.
            let rt = pabrik.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                    dpiX: 96.0 * k,
                    dpiY: 96.0 * k,
                    usage: if cfg!(feature = "uji") { D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE } else { D2D1_RENDER_TARGET_USAGE_NONE },
                    ..Default::default()
                },
                &D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: h, pixelSize: D2D_SIZE_U { width: w.max(1), height: t.max(1) }, presentOptions: D2D1_PRESENT_OPTIONS(D2D1_PRESENT_OPTIONS_IMMEDIATELY.0 | D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS.0) },
            )?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let huruf: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let ujung = pabrik.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() },
                None,
            )?;
            let kuas = rt.CreateSolidColorBrush(&putih(1.0), None)?;
            Ok(Kanvas { pabrik, rt, huruf, koleksi, kuas, ujung, ikon: RefCell::default(), warna: RefCell::default(), teks: RefCell::default(), ke: Cell::new(0), k })
        }
    }
    pub fn ukuran(&self, w: u32, t: u32) {
        let _ = unsafe { self.rt.Resize(&D2D_SIZE_U { width: w.max(1), height: t.max(1) }) };
    }
    pub fn pakai_huruf(&mut self, k: IDWriteFontCollection) {
        self.koleksi = Some(k);
        self.teks.borrow_mut().clear()
    }
    pub fn koleksi(&self) -> Option<IDWriteFontCollection> {
        self.koleksi.clone()
    }
    pub fn mulai(&self) {
        self.ke.set(self.ke.get().wrapping_add(1));
        unsafe {
            self.rt.BeginDraw();
            self.pindah(None);
        }
        // Teks yang sudah lama tidak tampil dibuang.
        if self.ke.get() % 240 == 0 {
            let n = self.ke.get();
            self.teks.borrow_mut().retain(|_, t| n.wrapping_sub(t.dipakai.get()) < 240)
        }
    }
    pub fn selesai(&self) -> Result<()> {
        #[cfg(feature = "uji")]
        self.potret();
        unsafe { self.rt.EndDraw(None, None) }
    }
    /// Hanya untuk pengujian: simpan isi layar kalau ada berkas "potret" di folder program.
    #[cfg(feature = "uji")]
    fn potret(&self) {
        use windows::Win32::Graphics::Gdi::*;
        let f = crate::data::folder().join("potret");
        if !f.exists() {
            return;
        }
        unsafe {
            let Ok(i) = self.rt.cast::<ID2D1GdiInteropRenderTarget>() else { return };
            let (u, Ok(d)) = (self.rt.GetPixelSize(), i.GetDC(D2D1_DC_INITIALIZE_MODE_COPY)) else { return catat("potret gagal") };
            let m = CreateCompatibleDC(d);
            let b = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: u.width as i32, biHeight: -(u.height as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut p = std::ptr::null_mut();
            if let Ok(h) = CreateDIBSection(m, &b, DIB_RGB_COLORS, &mut p, None, 0) {
                let l = SelectObject(m, h);
                let _ = BitBlt(m, 0, 0, u.width as i32, u.height as i32, d, 0, 0, SRCCOPY);
                let _ = GdiFlush();
                let mut o = vec![];
                o.extend(u.width.to_le_bytes());
                o.extend(u.height.to_le_bytes());
                o.extend(std::slice::from_raw_parts(p as *const u8, (u.width * u.height * 4) as usize));
                let _ = std::fs::write(crate::data::folder().join("potret.raw"), o);
                SelectObject(m, l);
                let _ = DeleteObject(h);
            }
            let _ = DeleteDC(m);
            let _ = i.ReleaseDC(None);
        }
        let _ = std::fs::remove_file(f);
    }
    pub fn pindah(&self, m: Option<Matrix3x2>) {
        unsafe { self.rt.SetTransform(&m.unwrap_or(matriks(1.0, 1.0, 0.0, 0.0))) }
    }
    pub fn potong(&self, q: Kotak, f: impl FnOnce()) {
        unsafe {
            self.rt.PushAxisAlignedClip(&q.r(), D2D1_ANTIALIAS_MODE_ALIASED);
            f();
            self.rt.PopAxisAlignedClip()
        }
    }
    pub fn potong_mulai(&self, q: Kotak) {
        unsafe { self.rt.PushAxisAlignedClip(&q.r(), D2D1_ANTIALIAS_MODE_ALIASED) }
    }
    pub fn potong_usai(&self) {
        unsafe { self.rt.PopAxisAlignedClip() }
    }

    // ---- bentuk
    fn cat(&self, c: Warna) -> &ID2D1SolidColorBrush {
        unsafe { self.kuas.SetColor(&c) };
        &self.kuas
    }
    pub fn bulat(&self, q: Kotak, r: f32, c: Warna) {
        if c.a > 0.002 && q.w > 0.0 && q.h > 0.0 {
            unsafe { self.rt.FillRoundedRectangle(&q.rr(r), self.cat(c)) }
        }
    }
    pub fn bingkai(&self, q: Kotak, r: f32, c: Warna, tebal: f32) {
        unsafe { self.rt.DrawRoundedRectangle(&q.dalam(tebal / 2.0).rr(r - tebal / 2.0), self.cat(c), tebal, None) }
    }
    pub fn garis(&self, a: (f32, f32), b: (f32, f32), c: Warna, tebal: f32) {
        unsafe { self.rt.DrawLine(titik(a.0, a.1), titik(b.0, b.1), self.cat(c), tebal, &self.ujung) }
    }
    /// Garis patah-patah yang menyambung, tanpa bintik di sambungannya.
    pub fn garis_sambung(&self, l: &[(f32, f32)], c: Warna, tebal: f32) {
        let Some(awal) = l.first() else { return };
        let l2: Vec<_> = l[1..].iter().map(|p| titik(p.0, p.1)).collect();
        let _ = (|| unsafe {
            let g = self.rt.GetFactory()?.CreatePathGeometry()?;
            let s = g.Open()?;
            s.BeginFigure(titik(awal.0, awal.1), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddLines(&l2);
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            s.Close()?;
            self.rt.DrawGeometry(&g, self.cat(c), tebal, &self.ujung);
            Ok::<_, windows::core::Error>(())
        })();
    }
    pub fn gradasi(&self, a: (f32, f32), b: (f32, f32), l: &[(f32, Warna)]) -> Option<ID2D1LinearGradientBrush> {
        // Kepekatan dibulatkan ke 1/255 supaya animasi tidak membuat susunan baru terus.
        let kunci: Vec<u32> = l.iter().flat_map(|x| [(x.0 * 1000.0) as u32, u32::from_be_bytes([x.1.r, x.1.g, x.1.b, x.1.a].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))]).collect();
        let mut m = self.warna.borrow_mut();
        if m.len() > 400 {
            m.clear()
        }
        unsafe {
            if !m.contains_key(&kunci) {
                let s: Vec<_> = l.iter().map(|x| D2D1_GRADIENT_STOP { position: x.0, color: x.1 }).collect();
                m.insert(kunci.clone(), self.rt.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?);
            }
            let c = &m[&kunci];
            self.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: titik(a.0, a.1), endPoint: titik(b.0, b.1) }, None, c).ok()
        }
    }
    pub fn bulat_gradasi(&self, q: Kotak, r: f32, a: (f32, f32), b: (f32, f32), l: &[(f32, Warna)]) {
        if let Some(g) = self.gradasi(a, b, l) {
            unsafe { self.rt.FillRoundedRectangle(&q.rr(r), &g) }
        }
    }
    /// Garis tepi kaca: terang di sudut kiri atas, meredup di tengah, terang tipis lagi di kanan bawah.
    pub fn tepi(&self, q: Kotak, r: f32, kuat: f32) {
        if let Some(g) = self.gradasi((q.x, q.y), (q.x + q.w.min(q.h * 1.6), q.bawah()), &[(0.0, putih(0.42 * kuat)), (0.4, putih(0.13 * kuat)), (0.75, putih(0.09 * kuat)), (1.0, putih(0.2 * kuat))]) {
            unsafe { self.rt.DrawRoundedRectangle(&q.dalam(0.5).rr(r - 0.5), &g, 1.0, None) }
        }
    }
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
    pub fn bayang(&self, q: Kotak, r: f32, luas: f32, a: f32) {
        // Isi satu lapis, lalu cincin-cincin tipis yang makin ke luar makin pudar.
        let a = if terang() { a * 0.36 } else { a };
        let n = (luas / 2.0).clamp(5.0, 26.0) as i32;
        let (l, y) = (luas * 1.25 / n as f32, q.y + luas * 0.4);
        self.bulat(kotak(q.x, y, q.w, q.h), r, warna(0, 0, 0, a * 0.85));
        for i in 0..n {
            let t = (i as f32 + 0.5) / n as f32;
            let j = l * (i as f32 + 0.5);
            let c = warna(0, 0, 0, a * 0.85 * (1.0 - t) * (1.0 - t));
            unsafe { self.rt.DrawRoundedRectangle(&kotak(q.x - j, y - j, q.w + j * 2.0, q.h + j * 2.0).rr(r + j), self.cat(c), l, None) }
        }
    }

    // ---- gambar
    pub fn jadikan(&self, m: &Mentah) -> Option<ID2D1Bitmap> {
        let p = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        unsafe { self.rt.CreateBitmap(D2D_SIZE_U { width: m.w, height: m.h }, Some(m.b.as_ptr() as *const c_void), m.w * 4, &p).ok() }
    }
    /// Gambar memenuhi kotak (dipotong seperlunya) dengan sudut bulat.
    pub fn gambar(&self, b: &ID2D1Bitmap, q: Kotak, r: f32, a: f32) {
        unsafe {
            let s = b.GetSize();
            let z = (q.w / s.width).max(q.h / s.height);
            let Ok(k) = self.rt.CreateBitmapBrush(b, None, None) else { return };
            k.SetInterpolationMode(D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
            k.SetTransform(&matriks(z, z, q.x + (q.w - s.width * z) / 2.0, q.y + (q.h - s.height * z) / 2.0));
            k.SetOpacity(a);
            self.rt.FillRoundedRectangle(&q.rr(r), &k)
        }
    }

    /// Gambar ke kanvas kecil yang kemudian dibesarkan; dipakai untuk latar yang memang buram.
    pub fn kecil(&self, w: f32, h: f32, bagi: f32) -> Option<ID2D1BitmapRenderTarget> {
        let u = D2D_SIZE_F { width: w, height: h };
        let p = D2D_SIZE_U { width: (w / bagi).max(8.0) as u32, height: (h / bagi).max(8.0) as u32 };
        unsafe { self.rt.CreateCompatibleRenderTarget(Some(&u), Some(&p), None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE).ok() }
    }
    /// Lapisan dengan sudut bulat dan, kalau perlu, memudar mengikuti gradasi.
    pub fn lapis(&self, q: Kotak, r: f32, pudar: Option<&ID2D1LinearGradientBrush>, f: impl FnOnce()) {
        use std::mem::ManuallyDrop;
        unsafe {
            let Some(g) = self.pabrik.CreateRoundedRectangleGeometry(&q.rr(r)).ok().and_then(|g| g.cast::<ID2D1Geometry>().ok()) else { return f() };
            let mut p = D2D1_LAYER_PARAMETERS {
                contentBounds: q.r(),
                geometricMask: ManuallyDrop::new(Some(g)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: matriks(1.0, 1.0, 0.0, 0.0),
                opacity: 1.0,
                opacityBrush: ManuallyDrop::new(pudar.and_then(|b| b.cast::<ID2D1Brush>().ok())),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            self.rt.PushLayer(&p, None);
            f();
            self.rt.PopLayer();
            ManuallyDrop::drop(&mut p.geometricMask);
            ManuallyDrop::drop(&mut p.opacityBrush)
        }
    }

    // ---- ikon: bentuk SVG 24x24
    pub fn ikon(&self, d: &'static str, x: f32, y: f32, u: f32, c: Warna) {
        self.ikon_isi(d, x, y, u, c, None)
    }
    /// x dan y = titik tengahnya. garis = digambar garisnya saja setebal itu.
    pub fn ikon_isi(&self, d: &'static str, x: f32, y: f32, u: f32, c: Warna, garis: Option<f32>) {
        let mut m = self.ikon.borrow_mut();
        let g = match m.entry(d.as_ptr() as usize) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => match svg(&self.pabrik, d) {
                Ok(g) => e.insert(g),
                Err(_) => return,
            },
        };
        unsafe {
            let mut lama = Matrix3x2::default();
            self.rt.GetTransform(&mut lama);
            let z = u / 24.0;
            let (tx, ty) = (x - u / 2.0, y - u / 2.0);
            self.pindah(Some(Matrix3x2 { M11: z * lama.M11, M12: 0.0, M21: 0.0, M22: z * lama.M22, M31: tx * lama.M11 + lama.M31, M32: ty * lama.M22 + lama.M32 }));
            match garis {
                Some(t) => self.rt.DrawGeometry(&*g, self.cat(c), t, &self.ujung),
                None => self.rt.FillGeometry(&*g, self.cat(c), None),
            }
            self.rt.SetTransform(&lama)
        }
    }

    // ---- teks
    pub fn susun(&self, s: &str, g: Gaya, w: f32) -> Rc<Teks> {
        let w = if w.is_finite() { w.max(1.0) } else { 20_000.0 };
        let k = KunciTeks(s.into(), (g.u * 16.0) as u32, g.t, (w * 2.0) as u32, g.baris, g.rata);
        let n = self.ke.get();
        if let Some(t) = self.teks.borrow().get(&k) {
            t.dipakai.set(n);
            return t.clone();
        }
        let t = Rc::new(self.buat_teks(s, g, w, n).or_else(|_| self.buat_teks("", g, w, n)).expect("teks"));
        self.teks.borrow_mut().insert(k, t.clone());
        t
    }
    fn buat_teks(&self, s: &str, g: Gaya, w: f32, n: u32) -> Result<Teks> {
        unsafe {
            let keluarga = if self.koleksi.is_some() { w!("Plus Jakarta Sans") } else { w!("Segoe UI Variable Display") };
            let f = self.huruf.CreateTextFormat(keluarga, self.koleksi.as_ref(), DWRITE_FONT_WEIGHT(g.t as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, g.u, w!("en"))?;
            f.SetWordWrapping(if g.baris == 1 { DWRITE_WORD_WRAPPING_NO_WRAP } else { DWRITE_WORD_WRAPPING_WRAP })?;
            f.SetTextAlignment(match g.rata {
                Rata::Kiri => DWRITE_TEXT_ALIGNMENT_LEADING,
                Rata::Tengah => DWRITE_TEXT_ALIGNMENT_CENTER,
                Rata::Kanan => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, g.u * g.tinggi, g.u * (g.tinggi / 2.0 + 0.36))?;
            if g.baris > 0 {
                let e = self.huruf.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &e)?;
            }
            let u: Vec<u16> = s.encode_utf16().collect();
            let tinggi = if g.baris > 0 { g.u * g.tinggi * g.baris as f32 + 0.5 } else { 100_000.0 };
            let l = self.huruf.CreateTextLayout(&u, &f, w, tinggi)?;
            if g.rapat != 0.0 {
                if let Ok(l) = l.cast::<IDWriteTextLayout1>() {
                    let _ = l.SetCharacterSpacing(0.0, g.rapat * g.u, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: u.len() as u32 });
                }
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            let h = if g.baris > 0 { m.height.min(tinggi) } else { m.height };
            Ok(Teks { l, w: m.width, h, dipakai: Cell::new(n) })
        }
    }
    /// Tulis teks; hasilnya lebar dan tinggi yang terpakai.
    pub fn tulis(&self, s: &str, g: Gaya, x: f32, y: f32, w: f32, c: Warna) -> (f32, f32) {
        if s.is_empty() {
            return (0.0, 0.0);
        }
        let t = self.susun(s, g, w);
        unsafe { self.rt.DrawTextLayout(titik(x, y), &t.l, self.cat(c), if g.baris == 0 { D2D1_DRAW_TEXT_OPTIONS_NONE } else { D2D1_DRAW_TEXT_OPTIONS_CLIP }) };
        (t.w, t.h)
    }
    pub fn lebar(&self, s: &str, g: Gaya) -> f32 {
        self.susun(s, g, f32::INFINITY).w
    }
    /// Dua yang di bawah ini untuk teks yang bergerak: letaknya tidak dibulatkan ke piksel supaya tidak tersendat.
    pub fn tulis_kuas(&self, t: &Teks, x: f32, y: f32, b: &ID2D1LinearGradientBrush) {
        unsafe { self.rt.DrawTextLayout(titik(x, y), &t.l, b, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP) }
    }
    pub fn tulis_teks(&self, t: &Teks, x: f32, y: f32, c: Warna) {
        unsafe { self.rt.DrawTextLayout(titik(x, y), &t.l, self.cat(c), D2D1_DRAW_TEXT_OPTIONS_NO_SNAP) }
    }
}

/// Baca bentuk SVG (perintah M L H V C S A Z, besar maupun kecil) menjadi bentuk Direct2D.
fn svg(p: &ID2D1Factory, d: &str) -> Result<ID2D1PathGeometry> {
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
    unsafe {
        let g = p.CreatePathGeometry()?;
        let s = g.Open()?;
        s.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
        let (mut x, mut y, mut ax, mut ay, mut kx, mut ky, mut buka, mut c) = (0f32, 0f32, 0f32, 0f32, 0f32, 0f32, false, b'M');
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
                    if buka {
                        s.EndFigure(D2D1_FIGURE_END_OPEN)
                    }
                    (x, y) = (ox + n(&mut i), oy + n(&mut i));
                    (ax, ay, buka) = (x, y, true);
                    s.BeginFigure(titik(x, y), D2D1_FIGURE_BEGIN_FILLED);
                    c = if c == b'm' { b'l' } else { b'L' };
                }
                b'L' => {
                    (x, y) = (ox + n(&mut i), oy + n(&mut i));
                    s.AddLine(titik(x, y))
                }
                b'H' => {
                    x = ox + n(&mut i);
                    s.AddLine(titik(x, y))
                }
                b'V' => {
                    y = oy + n(&mut i);
                    s.AddLine(titik(x, y))
                }
                k @ (b'C' | b'S') => {
                    let p1 = if k == b'C' { (ox + n(&mut i), oy + n(&mut i)) } else { (2.0 * x - kx, 2.0 * y - ky) };
                    let p2 = (ox + n(&mut i), oy + n(&mut i));
                    (x, y) = (ox + n(&mut i), oy + n(&mut i));
                    (kx, ky) = p2;
                    s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: titik(p1.0, p1.1), point2: titik(p2.0, p2.1), point3: titik(x, y) });
                    continue;
                }
                b'A' => {
                    let (rx, ry, r) = (n(&mut i), n(&mut i), n(&mut i));
                    let (besar, arah) = (angka(&mut i, true), angka(&mut i, true));
                    (x, y) = (ox + angka(&mut i, false), oy + angka(&mut i, false));
                    s.AddArc(&D2D1_ARC_SEGMENT {
                        point: titik(x, y),
                        size: D2D_SIZE_F { width: rx, height: ry },
                        rotationAngle: r,
                        sweepDirection: if arah > 0.5 { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                        arcSize: if besar > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    })
                }
                b'Z' => {
                    if buka {
                        s.EndFigure(D2D1_FIGURE_END_CLOSED)
                    }
                    (x, y, buka) = (ax, ay, false);
                    // Sesudah z bisa langsung m, atau garis baru dari titik awal.
                    let mut j = i;
                    while j < b.len() && b[j] == b' ' {
                        j += 1
                    }
                    if j < b.len() && !b[j].eq_ignore_ascii_case(&b'm') {
                        s.BeginFigure(titik(x, y), D2D1_FIGURE_BEGIN_FILLED);
                        buka = true
                    }
                }
                _ => i += 1,
            }
            (kx, ky) = (x, y);
            if (x, y) == lama && i >= b.len() {
                break;
            }
        }
        if buka {
            s.EndFigure(D2D1_FIGURE_END_OPEN)
        }
        s.Close()?;
        Ok(g)
    }
}

// ---------- huruf ----------
/// Huruf Plus Jakarta Sans diunduh dari Google Fonts tiap Halochord dibuka dan cuma disimpan di memori.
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
pub fn susun_huruf(f: &IDWriteFactory, l: &[Vec<u8>]) -> Result<IDWriteFontCollection> {
    unsafe {
        let f: IDWriteFactory5 = f.cast()?;
        let m = f.CreateInMemoryFontFileLoader()?;
        f.RegisterFontFileLoader(&m)?;
        let s = f.CreateFontSetBuilder()?;
        for b in l {
            let q = m.CreateInMemoryFontFileReference(&f, b.as_ptr() as *const c_void, b.len() as u32, None)?;
            s.AddFontFile(&q)?
        }
        let c: IDWriteFontCollection = f.CreateFontCollectionFromFontSet(&s.CreateFontSet()?)?.cast()?;
        let (mut i, mut ada) = (0, windows::Win32::Foundation::BOOL(0));
        c.FindFamilyName(&HSTRING::from("Plus Jakarta Sans"), &mut i, &mut ada)?;
        if !ada.as_bool() {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        Ok(c)
    }
}
