// Dynamic Island: pil hitam kecil di tengah atas layar, muncul saat Halochord sedang tidak di depan dan ada lagu.
// Digambar langsung (tanpa mesin browser) supaya ringan. Bagian transparannya tembus klik.
use crate::data::{catat, kini, kunci, Data};
use crate::pusat::Pusat;
use crate::{jendela, suara};
use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{w, Result, HSTRING};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows::Win32::UI::WindowsAndMessaging::*;

// Kanvas dan ukuran pil, dalam piksel layar 100%.
const CW: f32 = 430.0;
const CH: f32 = 190.0;
const KECIL: (f32, f32) = (152.0, 36.0);
const BESAR: (f32, f32) = (372.0, 156.0);
const ATAS: f32 = 10.0;

#[derive(Clone, Copy, Default)]
struct Pegas {
    x: f32,
    v: f32,
    ke: f32,
}
impl Pegas {
    fn langkah(&mut self, dt: f32, k: f32, c: f32) {
        let n = (dt / 0.004).ceil().max(1.0);
        for _ in 0..n as i32 {
            self.v += ((self.ke - self.x) * k - self.v * c) * dt / n;
            self.x += self.v * dt / n;
        }
        if (self.ke - self.x).abs() < 0.0008 && self.v.abs() < 0.008 {
            (self.x, self.v) = (self.ke, 0.0)
        }
    }
    fn diam(&self) -> bool {
        self.x == self.ke
    }
}
fn campur(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tombol {
    Buka,
    Prev,
    Main,
    Next,
}

struct Pulau {
    p: Arc<Pusat>,
    h: HWND,
    pabrik: ID2D1Factory,
    alas: ID2D1DCRenderTarget,
    judul: IDWriteTextFormat,
    artis: IDWriteTextFormat,
    huruf: IDWriteFactory,
    kuas: ID2D1SolidColorBrush,
    gaya: ID2D1StrokeStyle,
    dc: HDC,
    bitmap: HBITMAP,
    k: f32,
    ukuran: SIZE,
    letak: POINT,
    cover: Option<(Arc<Vec<u8>>, ID2D1Bitmap)>,
    aksen: D2D1_COLOR_F,
    d: Data,
    muncul: Pegas,
    mekar: Pegas,
    sorot: Pegas,
    di_atas: bool,
    kursor: (f32, f32),
    pergi: Instant,
    /// Tombol tetikus sedang ditekan waktu terakhir diperiksa.
    ditekan: bool,
    jeda: Option<Instant>,
    belakang: Option<Instant>,
    gambar_akhir: Instant,
    cek_akhir: Instant,
}

fn wic(b: &[u8]) -> Result<IWICFormatConverter> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(b)?;
        let g = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?.GetFrame(0)?;
        let k = f.CreateBitmapScaler()?;
        k.Initialize(&g, 160, 160, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&k, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        Ok(c)
    }
}
fn warna(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}
/// Warna batang nada: warna paling kuat di cover, dicerahkan supaya terlihat di atas hitam.
fn aksen(c: &IWICFormatConverter) -> D2D1_COLOR_F {
    let mut b = vec![0u8; 160 * 160 * 4];
    let (mut s, mut n) = ([0f32; 3], 0f32);
    if unsafe { c.CopyPixels(std::ptr::null(), 640, &mut b) }.is_ok() {
        for p in b.chunks_exact(4).step_by(7) {
            let (r, g, b) = (p[2] as f32 / 255.0, p[1] as f32 / 255.0, p[0] as f32 / 255.0);
            let (x, y) = (r.max(g).max(b), r.min(g).min(b));
            let w = (x - y).powi(2) * x;
            s = [s[0] + r * w, s[1] + g * w, s[2] + b * w];
            n += w;
        }
    }
    if n < 25.0 {
        return warna(0.94, 0.93, 0.96, 1.0);
    }
    let m = s.iter().fold(0f32, |a, b| a.max(*b));
    let f = |v: f32| campur(v / m, 1.0, 0.22);
    warna(f(s[0]), f(s[1]), f(s[2]), 1.0)
}

impl Pulau {
    fn baru(p: Arc<Pusat>, h: HWND) -> Result<Self> {
        unsafe {
            let pabrik: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let alas = pabrik.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            })?;
            alas.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let huruf: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let teks = |u: f32, b: DWRITE_FONT_WEIGHT| -> Result<IDWriteTextFormat> {
                let t = huruf.CreateTextFormat(w!("Segoe UI Variable Display"), None, b, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, u, w!("en"))?;
                t.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let e = huruf.CreateEllipsisTrimmingSign(&t)?;
                t.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &e)?;
                Ok(t)
            };
            let gaya = pabrik.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, ..Default::default() },
                None,
            )?;
            let mut s = Pulau {
                p,
                h,
                judul: teks(16.0, DWRITE_FONT_WEIGHT_BOLD)?,
                artis: teks(13.5, DWRITE_FONT_WEIGHT_NORMAL)?,
                kuas: alas.CreateSolidColorBrush(&warna(1.0, 1.0, 1.0, 1.0), None)?,
                huruf: huruf.clone(),
                gaya,
                pabrik,
                alas,
                dc: HDC::default(),
                bitmap: HBITMAP::default(),
                k: 0.0,
                ukuran: SIZE::default(),
                letak: POINT::default(),
                cover: None,
                aksen: warna(1.0, 1.0, 1.0, 1.0),
                d: Data::default(),
                muncul: Pegas::default(),
                mekar: Pegas::default(),
                sorot: Pegas::default(),
                di_atas: false,
                kursor: (0.0, 0.0),
                pergi: Instant::now(),
                ditekan: false,
                jeda: None,
                belakang: None,
                gambar_akhir: Instant::now(),
                cek_akhir: Instant::now(),
            };
            s.kanvas()?;
            Ok(s)
        }
    }
    /// Kanvas mengikuti skala layar utama.
    fn kanvas(&mut self) -> Result<()> {
        unsafe {
            let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(m, &mut i);
            let (k, r) = (x as f32 / 96.0, i.rcMonitor);
            let w = (CW * k).ceil() as i32;
            self.letak = POINT { x: (r.left + r.right - w) / 2, y: r.top };
            if k == self.k {
                return Ok(());
            }
            self.k = k;
            self.ukuran = SIZE { cx: w, cy: (CH * k).ceil() as i32 };
            if !self.dc.is_invalid() {
                let _ = DeleteDC(self.dc);
                let _ = DeleteObject(self.bitmap);
            }
            self.dc = CreateCompatibleDC(None);
            let b = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: self.ukuran.cx, biHeight: -self.ukuran.cy, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut q: *mut c_void = std::ptr::null_mut();
            let g = CreateDIBSection(self.dc, &b, DIB_RGB_COLORS, &mut q, None, 0)?;
            SelectObject(self.dc, g);
            self.bitmap = g;
            self.alas.BindDC(self.dc, &RECT { left: 0, top: 0, right: self.ukuran.cx, bottom: self.ukuran.cy })
        }
    }

    /// Letak pil sekarang: kiri, atas, lebar, tinggi, sudut.
    fn pil(&self) -> (f32, f32, f32, f32, f32) {
        let (e, s, o) = (self.mekar.x, self.muncul.x, self.sorot.x * (1.0 - self.mekar.x));
        let w = campur(campur(KECIL.0, BESAR.0, e) + o * 10.0, 60.0, (1.0 - s).clamp(0.0, 1.0));
        let h = campur(KECIL.1, BESAR.1, e) + o * 3.0;
        ((CW - w) / 2.0, campur(-h - 6.0, ATAS, s), w, h, campur(18.0, 38.0, e).min(h / 2.0))
    }
    fn tombol(&self, x: f32, y: f32) -> Option<Tombol> {
        let (l, t, w, h, _) = self.pil();
        if x < l || y < t || x > l + w || y > t + h {
            return None;
        }
        if self.mekar.x > 0.5 && y > t + 100.0 && self.d.iklan == 0 {
            for (i, b) in [Tombol::Prev, Tombol::Main, Tombol::Next].into_iter().enumerate() {
                if (x - (l + w / 2.0 + (i as f32 - 1.0) * 66.0)).abs() < 28.0 {
                    return Some(b);
                }
            }
        }
        Some(Tombol::Buka)
    }
    fn klik(&mut self, x: f32, y: f32) {
        let Some(b) = self.tombol(x, y) else { return };
        if self.mekar.ke == 0.0 {
            self.mekar.ke = 1.0;
            self.pergi = Instant::now();
            self.baru_ditekan(); // klik yang membuka ini tidak dihitung
            return;
        }
        let c = match b {
            Tombol::Buka => return jendela::tampilkan(),
            Tombol::Prev => "prev",
            Tombol::Main => "toggle",
            Tombol::Next => "next",
        };
        let _ = kunci(&self.p.tombol).send(c.into());
    }

    /// Ada tombol tetikus yang baru ditekan sejak pemeriksaan terakhir, di mana pun di layar.
    fn baru_ditekan(&mut self) -> bool {
        let (mut turun, mut sempat) = (false, false);
        for b in [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON] {
            let s = unsafe { GetAsyncKeyState(b.0 as i32) };
            turun |= s < 0;
            sempat |= s & 1 != 0
        }
        let baru = sempat || (turun && !self.ditekan);
        self.ditekan = turun;
        baru
    }
    /// Kursor di luar island yang sedang besar.
    fn kursor_di_luar(&self) -> bool {
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_err() {
            return false;
        }
        let (x, y) = ((p.x - self.letak.x) as f32 / self.k, (p.y - self.letak.y) as f32 / self.k);
        (x - CW / 2.0).abs() > BESAR.0 / 2.0 || y > ATAS + BESAR.1 || y < 0.0
    }

    /// Kapan island boleh terlihat.
    fn boleh(&mut self) -> bool {
        let d = &self.d;
        if d.putus || d.status == "NONE" || d.title.is_empty() || !jendela::ada() {
            return false;
        }
        // Dijeda lama: hilang sendiri, seperti di HP.
        if d.status == "PLAYING" {
            self.jeda = None
        } else if self.jeda.get_or_insert_with(Instant::now).elapsed().as_secs() > 60 && !self.di_atas {
            return false;
        }
        if jendela::di_depan() {
            self.belakang = None;
            return false;
        }
        // Tunggu sekejap supaya tidak berkedip saat cuma melewati jendela lain.
        self.belakang.get_or_insert_with(Instant::now).elapsed().as_millis() > 220 && !layar_penuh()
    }
    /// Satu putaran. Mengembalikan jeda sampai putaran berikutnya (ms).
    fn putar(&mut self) -> Result<u32> {
        if self.cek_akhir.elapsed().as_millis() >= 100 {
            self.cek_akhir = Instant::now();
            self.d = kunci(&self.p.data).clone();
            let y = self.boleh();
            if y && self.muncul.ke == 0.0 {
                self.kanvas()?;
                unsafe {
                    let _ = SetWindowPos(self.h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
                self.gambar_akhir = Instant::now();
            }
            self.muncul.ke = y as u8 as f32;
            if !y {
                self.mekar.ke = 0.0
            } else if !self.di_atas && self.mekar.ke == 1.0 && self.pergi.elapsed().as_millis() > 2200 {
                self.mekar.ke = 0.0
            }
            suara::aktif(y && self.d.status == "PLAYING");
        }
        // Klik di luar island yang sedang besar langsung mengecilkannya.
        if self.mekar.ke == 1.0 && self.baru_ditekan() && self.kursor_di_luar() {
            self.mekar.ke = 0.0
        }
        if self.muncul.ke == 0.0 && self.muncul.x == 0.0 {
            return Ok(100);
        }
        let dt = self.gambar_akhir.elapsed().as_secs_f32().min(0.05);
        self.gambar_akhir = Instant::now();
        let gerak = !(self.muncul.diam() && self.mekar.diam() && self.sorot.diam());
        self.muncul.langkah(dt, 260.0, 27.0);
        self.mekar.langkah(dt, 300.0, 27.0);
        self.sorot.langkah(dt, 420.0, 34.0);
        if self.muncul.ke == 0.0 && self.muncul.x < 0.004 {
            self.muncul = Pegas::default();
            unsafe {
                let _ = ShowWindow(self.h, SW_HIDE);
            }
            return Ok(100);
        }
        self.gambar()?;
        // Halus saat bergerak; selebihnya cukup mengikuti nada, dan hampir berhenti saat dijeda.
        Ok(if gerak { 12 } else if self.d.status == "PLAYING" || self.mekar.ke == 1.0 { 38 } else { 90 })
    }

    fn isi(&self, c: D2D1_COLOR_F) -> &ID2D1SolidColorBrush {
        unsafe { self.kuas.SetColor(&c) };
        &self.kuas
    }
    fn segitiga(&self, x: f32, y: f32, r: f32, arah: f32) -> Result<()> {
        unsafe {
            let g = self.pabrik.CreatePathGeometry()?;
            let s = g.Open()?;
            let t = |a: f32, b: f32| D2D_POINT_2F { x: x + a * arah, y: y + b };
            s.BeginFigure(t(-r * 0.62, -r * 0.8), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLines(&[t(r * 0.78, 0.0), t(-r * 0.62, r * 0.8)]);
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            s.Close()?;
            self.alas.FillGeometry(&g, &self.kuas, None);
            self.alas.DrawGeometry(&g, &self.kuas, 3.0, &self.gaya);
        }
        Ok(())
    }
    fn garis(&self, x: f32, y1: f32, y2: f32, tebal: f32) {
        unsafe { self.alas.DrawLine(D2D_POINT_2F { x, y: y1 }, D2D_POINT_2F { x, y: y2 }, &self.kuas, tebal, &self.gaya) }
    }
    fn teks(&self, t: &str, f: &IDWriteTextFormat, x: f32, y: f32, w: f32, a: f32) -> Result<()> {
        unsafe {
            let u: Vec<u16> = t.encode_utf16().collect();
            let l = self.huruf.CreateTextLayout(&u, f, w, 26.0)?;
            self.alas.DrawTextLayout(D2D_POINT_2F { x, y }, &l, self.isi(warna(1.0, 1.0, 1.0, a)), D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
        Ok(())
    }
    fn gambar(&mut self) -> Result<()> {
        // Cover baru.
        let c = kunci(&self.p.kecil).clone();
        if let Some(b) = c.filter(|b| !self.cover.as_ref().is_some_and(|(l, _)| Arc::ptr_eq(l, b))) {
            if let Ok(w) = wic(&b) {
                self.aksen = aksen(&w);
                self.cover = unsafe { self.alas.CreateBitmapFromWicBitmap(&w, None) }.ok().map(|g| (b, g));
            }
        }
        let (l, t, w, h, r) = self.pil();
        let e = self.mekar.x;
        let main = self.d.status == "PLAYING";
        let kotak = |x: f32, y: f32, w: f32, h: f32| D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
        let bulat = |q: D2D_RECT_F, r: f32| D2D1_ROUNDED_RECT { rect: q, radiusX: r, radiusY: r };
        unsafe {
            self.alas.BeginDraw();
            self.alas.SetTransform(&Matrix3x2 { M11: self.k, M12: 0.0, M21: 0.0, M22: self.k, M31: 0.0, M32: 0.0 });
            self.alas.Clear(Some(&warna(0.0, 0.0, 0.0, 0.0)));
            // Bayangan tipis, lalu pilnya.
            for i in 1..=4 {
                let j = i as f32 * 1.6;
                self.alas.FillRoundedRectangle(&bulat(kotak(l - j, t - j + 2.0, w + j * 2.0, h + j * 2.0), r + j), self.isi(warna(0.0, 0.0, 0.0, 0.07)));
            }
            self.alas.FillRoundedRectangle(&bulat(kotak(l, t, w, h), r), self.isi(warna(0.02, 0.018, 0.027, 1.0)));
            self.alas.DrawRoundedRectangle(&bulat(kotak(l + 0.5, t + 0.5, w - 1.0, h - 1.0), r - 0.5), self.isi(warna(1.0, 1.0, 1.0, 0.09)), 1.0, None);

            // Cover: kecil di kiri, membesar saat mekar.
            let s = campur(24.0, 62.0, e);
            let (x, y) = (l + campur(8.0, 20.0, e), t + campur((KECIL.1 - 24.0) / 2.0 + self.sorot.x * 1.5, 20.0, e));
            let k = bulat(kotak(x, y, s, s), campur(7.0, 14.0, e));
            match &self.cover {
                Some((_, b)) => {
                    let q = self.alas.CreateBitmapBrush(b, None, None)?;
                    q.SetInterpolationMode(D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
                    let z = s / b.GetSize().width;
                    q.SetTransform(&Matrix3x2 { M11: z, M12: 0.0, M21: 0.0, M22: z, M31: x, M32: y });
                    self.alas.FillRoundedRectangle(&k, &q);
                }
                None => self.alas.FillRoundedRectangle(&k, self.isi(warna(1.0, 1.0, 1.0, 0.14))),
            }

            // Batang nada.
            let (tb, jr, tg) = (campur(2.8, 3.4, e), campur(4.9, 6.0, e), campur(17.0, 26.0, e));
            let (kanan, tengah) = (l + w - campur(13.0, 24.0, e), t + campur(KECIL.1 / 2.0 + self.sorot.x * 1.5, 51.0, e));
            let n = suara::nada();
            let q = self.isi(self.aksen).clone();
            q.SetOpacity(if main { 1.0 } else { 0.5 });
            for (i, v) in n.iter().enumerate() {
                let x = kanan - (suara::BATANG - 1 - i) as f32 * jr;
                let v = (v * (tg - tb) / 2.0).max(0.15);
                self.garis(x, tengah - v, tengah + v, tb);
            }
            q.SetOpacity(1.0);

            // Isi saat mekar.
            let a = ((e - 0.55) / 0.45).clamp(0.0, 1.0);
            if a > 0.0 {
                let (x, lebar) = (l + 96.0, w - 96.0 - 70.0);
                let judul = if self.d.iklan > 0 { format!("Ad {}", self.d.iklan) } else { self.d.title.clone() };
                self.teks(&judul, &self.judul, x, t + 28.0, lebar, a)?;
                self.teks(&self.d.artist, &self.artis, x, t + 51.0, lebar, a * 0.68)?;
                if self.d.end > 0 {
                    let laju = f32::from_bits(self.p.laju.load(std::sync::atomic::Ordering::Relaxed)) as f64;
                    let pos = self.d.pos + if main { ((kini() - self.d.at) as f64 * laju) as i64 } else { 0 };
                    let z = (pos as f32 / self.d.end as f32).clamp(0.0, 1.0);
                    let (g, y) = (w - 40.0, t + 95.0);
                    self.alas.FillRoundedRectangle(&bulat(kotak(l + 20.0, y, g, 4.0), 2.0), self.isi(warna(1.0, 1.0, 1.0, 0.2 * a)));
                    self.alas.FillRoundedRectangle(&bulat(kotak(l + 20.0, y, (g * z).max(4.0), 4.0), 2.0), self.isi(warna(1.0, 1.0, 1.0, a)));
                }
                let (y, o) = (t + 126.0, self.di_atas.then(|| self.tombol(self.kursor.0, self.kursor.1)).flatten());
                for (i, b) in [Tombol::Prev, Tombol::Main, Tombol::Next].into_iter().enumerate() {
                    let x = l + w / 2.0 + (i as f32 - 1.0) * 66.0;
                    if o == Some(b) {
                        self.alas.FillRoundedRectangle(&bulat(kotak(x - 26.0, y - 20.0, 52.0, 40.0), 20.0), self.isi(warna(1.0, 1.0, 1.0, 0.13 * a)));
                    }
                    self.isi(warna(1.0, 1.0, 1.0, if self.d.iklan > 0 { a * 0.35 } else { a }));
                    match b {
                        Tombol::Main if main => {
                            self.garis(x - 5.0, y - 7.0, y + 7.0, 5.0);
                            self.garis(x + 5.0, y - 7.0, y + 7.0, 5.0);
                        }
                        Tombol::Main => self.segitiga(x + 1.0, y, 10.0, 1.0)?,
                        _ => {
                            let s = if b == Tombol::Next { 1.0 } else { -1.0 };
                            self.segitiga(x - 6.0 * s, y, 7.0, s)?;
                            self.segitiga(x + 5.0 * s, y, 7.0, s)?;
                        }
                    }
                }
            }
            self.alas.EndDraw(None, None)?;
            let _ = GdiFlush();
            let b = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (self.muncul.x.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            UpdateLayeredWindow(self.h, None, Some(&self.letak), Some(&self.ukuran), self.dc, Some(&POINT::default()), COLORREF(0), Some(&b), ULW_ALPHA)
        }
    }
}

/// Ada game, video, atau presentasi yang memenuhi layar.
fn layar_penuh() -> bool {
    unsafe {
        if SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE) {
            return true;
        }
        let h = GetForegroundWindow();
        let mut b = [0u16; 64];
        let n = GetClassNameW(h, &mut b) as usize;
        let k = String::from_utf16_lossy(&b[..n]);
        if h.is_invalid() || ["Progman", "WorkerW", "Shell_TrayWnd", "XamlExplorerHostIslandWindow", "Windows.UI.Core.CoreWindow", "ForegroundStaging"].contains(&k.as_str()) {
            return false;
        }
        let (mut r, mut i) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        let _ = GetWindowRect(h, &mut r);
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
        r == i.rcMonitor && GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 == 0
    }
}

type Kotak = Rc<RefCell<Option<Pulau>>>;
thread_local! {
    static SAYA: Kotak = Rc::new(RefCell::new(None));
}
unsafe extern "system" fn proses(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let saya = SAYA.with(|s| s.clone());
    let Ok(mut g) = saya.try_borrow_mut() else { return DefWindowProcW(h, m, w, l) };
    let Some(s) = g.as_mut() else { return DefWindowProcW(h, m, w, l) };
    let titik = || ((l.0 & 0xffff) as i16 as f32 / s.k, (l.0 >> 16 & 0xffff) as i16 as f32 / s.k);
    match m {
        WM_MOUSEMOVE => {
            s.kursor = titik();
            if !s.di_atas {
                s.di_atas = true;
                s.sorot.ke = 1.0;
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
            }
        }
        WM_MOUSELEAVE => {
            s.di_atas = false;
            s.sorot.ke = 0.0;
            s.pergi = Instant::now();
        }
        WM_LBUTTONUP => {
            let (x, y) = titik();
            s.klik(x, y)
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

fn jalan(p: Arc<Pusat>) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let i = HINSTANCE(GetModuleHandleW(None)?.0);
        let k = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proses), hInstance: i, hCursor: LoadCursorW(None, IDC_HAND)?, lpszClassName: w!("HalochordPulau"), ..Default::default() };
        RegisterClassExW(&k);
        let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("HalochordPulau"), &HSTRING::from("Halochord island"), WS_POPUP, 0, 0, 10, 10, None, None, i, None)?;
        let s = Pulau::baru(p, h)?;
        let saya = SAYA.with(|x| x.clone());
        *saya.borrow_mut() = Some(s);
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let ms = saya.borrow_mut().as_mut().map_or(Ok(100), |s| s.putar())?;
            // Klik langsung membangunkan, tidak menunggu jedanya habis.
            MsgWaitForMultipleObjects(None, false, ms, QS_ALLINPUT);
        }
    }
}
pub fn mulai(p: Arc<Pusat>) {
    std::thread::spawn(move || {
        // Kalau jendelanya hilang (misalnya tampilan Windows dimuat ulang), island dibuat lagi.
        let mut kali = 0;
        while kali < 20 {
            let mulai = Instant::now();
            if let Err(e) = jalan(p.clone()) {
                if jendela::utama().is_none() {
                    return; // Halochord memang sedang ditutup
                }
                catat(format!("island berhenti: {e}"));
                suara::aktif(false)
            }
            // Yang dihitung cuma gagal beruntun, bukan jumlahnya selama Halochord terbuka.
            kali = if mulai.elapsed().as_secs() > 60 { 1 } else { kali + 1 };
            // Jendela lama yang masih ada ditutup dulu, supaya tidak ada dua island.
            if let Some(s) = SAYA.with(|x| x.borrow_mut().take()) {
                let _ = unsafe { DestroyWindow(s.h) };
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    });
}
