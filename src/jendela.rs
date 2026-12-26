// Jendela utama di semua sistem: garis judul buatan sendiri, layar penuh, dan putaran gambar.
use crate::app::App;
use crate::data::{catat, simpan, sistem};
#[cfg(unix)]
use crate::data::kunci;
#[cfg(windows)]
pub use crate::bantu::*;
use crate::gl;
use crate::kanvas::{Kanvas, Rak};
use crate::luar;
use crate::pulau::Pulau;
use crate::pusat::Pusat;
use crate::tombol;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
#[cfg(unix)]
use std::sync::Mutex;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{CursorIcon, Fullscreen, ResizeDirection, Window, WindowId};

pub const NAMA: &str = "Halofy";
/// Mac memakai tiga tombol bulatnya sendiri di kiri atas.
const MAC: bool = cfg!(target_os = "macos");
const WINDOWS: bool = cfg!(windows);
pub static DI_TRAY: AtomicBool = AtomicBool::new(false);
/// Tautan yang diminta waktu Halofy belum terbuka.
pub static AWAL: OnceLock<String> = OnceLock::new();
static KABEL: OnceLock<EventLoopProxy<Pesan>> = OnceLock::new();
static MENUNGGU: AtomicBool = AtomicBool::new(false);
static ADA: AtomicBool = AtomicBool::new(false);
static DEPAN: AtomicBool = AtomicBool::new(false);
/// Windows tetap menganggap jendela di depan walau sudah dikecilkan lewat Win+M, jadi ini dicatat sendiri.
static KECIL: AtomicBool = AtomicBool::new(false);

pub enum Pesan {
    Tampil,
    Bangun,
    /// Jendelanya sedang ditarik; Windows menahan putaran biasa.
    #[cfg(windows)]
    Detak,
    #[cfg(windows)]
    Tema,
    Kabar,
    Penuh(bool),
    Tombol(&'static str),
    Baki(bool),
    /// Pilihan di menu tray; nomornya di `luar::MENU`.
    Menu(u8),
    Perintah(String, Sender<(u8, String)>),
    #[cfg(feature = "uji")]
    Uji(String),
}
pub fn kirim(p: Pesan) {
    if let Some(k) = KABEL.get() {
        let _ = k.send_event(p);
    }
}
/// Jendela utama sedang dipakai (ada di depan dan tidak dikecilkan).
pub fn di_depan() -> bool {
    DEPAN.load(Ordering::Relaxed) && !KECIL.load(Ordering::Relaxed)
}
pub fn ada() -> bool {
    ADA.load(Ordering::Relaxed)
}
pub fn baki(y: bool) {
    kirim(Pesan::Baki(y))
}
pub fn tampilkan() {
    kirim(Pesan::Tampil)
}
/// Garis tepinya digambar sendiri, jadi tidak ada yang perlu diberi tahu.
#[cfg(unix)]
pub fn warna(_: u32) {}
/// Ada hasil tugas atau gambar baru: bangunkan jendelanya.
pub fn bangunkan() {
    if !MENUNGGU.swap(true, Ordering::AcqRel) {
        kirim(Pesan::Bangun)
    }
}
pub fn kabar() {
    kirim(Pesan::Kabar)
}
pub fn minta_penuh(y: bool) {
    kirim(Pesan::Penuh(y))
}
#[cfg(unix)]
pub fn siapkan() {
    // XWayland dipakai lebih dulu, karena di Wayland program tidak boleh menentukan letak jendelanya dan Dynamic Island jadi tidak bisa.
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty()) && std::env::var_os("HALOFY_WAYLAND").is_none() {
        std::env::remove_var("WAYLAND_DISPLAY");
        std::env::remove_var("WAYLAND_SOCKET")
    }
}
#[cfg(unix)]
pub fn pesan(t: &str) {
    luar::pesan(t)
}
#[cfg(unix)]
pub fn sendirian(diam: bool) -> bool {
    luar::sendirian(diam)
}
/// Pencarian lewat aplikasi Spotify cuma ada di Windows.
#[cfg(unix)]
pub fn spotify() -> Option<u32> {
    None
}
pub fn pilih_gambar() -> Option<PathBuf> {
    #[cfg(feature = "uji")]
    if let Some(f) = std::env::var_os("HALO_UJI_GAMBAR") {
        return Some(f.into());
    }
    #[cfg(windows)]
    return berkas_gambar();
    #[cfg(unix)]
    luar::pilih_gambar()
}

// ---------- papan klip ----------
/// Versi uji punya papan klip sendiri, supaya punya pengguna tidak tertimpa.
#[cfg(all(feature = "uji", unix))]
static PAPAN: Mutex<String> = Mutex::new(String::new());
#[cfg(all(feature = "uji", unix))]
pub fn salin(t: &str) -> bool {
    *kunci(&PAPAN) = t.into();
    true
}
#[cfg(all(feature = "uji", unix))]
pub fn tempel() -> String {
    kunci(&PAPAN).clone()
}
/// Di Linux isinya hilang kalau pemegangnya dibuang, jadi disimpan selama program jalan.
#[cfg(all(not(feature = "uji"), unix))]
fn papan<T>(f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>) -> Option<T> {
    static P: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);
    let mut g = kunci(&P);
    if g.is_none() {
        *g = arboard::Clipboard::new().ok()
    }
    f(g.as_mut()?).ok()
}
#[cfg(all(not(feature = "uji"), unix))]
pub fn salin(t: &str) -> bool {
    papan(|p| p.set_text(t)).is_some()
}
#[cfg(all(not(feature = "uji"), unix))]
pub fn tempel() -> String {
    papan(|p| p.get_text()).unwrap_or_default()
}
/// Tombol di garis judul.
pub fn tombol(t: &str) {
    kirim(Pesan::Tombol(match t {
        "kecil" => "kecil",
        "keluar" => "keluar",
        "besar" => "besar",
        _ => "tutup",
    }))
}

// ---------- jendela ----------
fn letak() -> PathBuf {
    sistem().join("letak.txt")
}
struct Jendela {
    p: Arc<Pusat>,
    rak: Rak,
    app: Option<App>,
    win: Option<Rc<Window>>,
    pulau: Pulau,
    pulau_lagi: Instant,
    /// Kapan gambar berikutnya dibuat.
    berikut: Option<Instant>,
    /// Gambar berikutnya cukup kotak lirik di panel kanan.
    sebagian: bool,
    tombol: ModifiersState,
    kursor: (f32, f32),
    rupa: usize,
    klik: Option<(Instant, (f32, f32))>,
    tersembunyi: bool,
    /// Dibesarkan begitu dimunculkan dari tray.
    besarkan: bool,
    tertutup: bool,
    mengetik: bool,
    /// Letak dan ukuran jendela waktu tidak dibesarkan.
    biasa: Option<(PhysicalPosition<i32>, PhysicalSize<u32>)>,
}
impl Jendela {
    /// Kerjakan sesuatu dengan aplikasinya; yang gagal di tengah jalan tidak menutup program.
    fn dengan<T>(&mut self, f: impl FnOnce(&mut App) -> T) -> Option<T> {
        let a = self.app.as_mut()?;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(a))).ok()
    }
    /// Sama, lalu segera digambar ulang.
    fn masukan<T>(&mut self, f: impl FnOnce(&mut App) -> T) -> Option<T> {
        let r = self.dengan(f);
        self.segera();
        r
    }
    fn segera(&mut self) {
        if !self.tersembunyi {
            self.sebagian = false;
            self.berikut = Some(Instant::now())
        }
    }
    fn buat(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let mut a = Window::default_attributes().with_title(NAMA).with_inner_size(LogicalSize::new(1360.0, 860.0)).with_min_inner_size(LogicalSize::new(780.0, 560.0)).with_decorations(MAC).with_visible(false);
        if let Ok(g) = image::load_from_memory(include_bytes!("../ikon.png")) {
            let g = g.resize_exact(128, 128, image::imageops::FilterType::Triangle).into_rgba8();
            a = a.with_window_icon(winit::window::Icon::from_rgba(g.into_raw(), 128, 128).ok())
        }
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::WindowAttributesExtMacOS;
            a = a.with_titlebar_transparent(true).with_title_hidden(true).with_fullsize_content_view(true)
        }
        #[cfg(target_os = "linux")]
        {
            use winit::platform::x11::WindowAttributesExtX11;
            a = a.with_name("halofy", "halofy")
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
            // Bayangan, sudut bulat, dan gerakan mengecilnya tetap dari Windows.
            a = a.with_class_name(NAMA_KELAS).with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round).with_skip_taskbar(cfg!(feature = "uji"))
        }
        let mut besar = true;
        let l: Vec<i32> = std::fs::read_to_string(letak()).unwrap_or_default().split_whitespace().filter_map(|x| x.parse().ok()).collect();
        let l = match l[..] {
            [x, y, w, t, b, 2] => Some((x, y, w, t, b)),
            [a, b, c, d, e] => Some((a, b, c - a, d - b, e)),
            _ => None,
        };
        if let Some((x, y, w, t, b)) = l {
            // Layarnya bisa saja sudah dicabut.
            let di = el.available_monitors().any(|m| {
                let (p, u) = (m.position(), m.size());
                x < p.x + u.width as i32 - 60 && x + w > p.x + 60 && y >= p.y - 10 && y < p.y + u.height as i32 - 60
            });
            if di && w > 300 && t > 300 {
                a = a.with_position(PhysicalPosition::new(x, y)).with_inner_size(PhysicalSize::new(w as u32, t as u32));
                besar = b != 0
            }
        }
        if cfg!(feature = "uji") {
            // Jendela uji di laptop ditaruh di luar layar supaya tidak mengganggu.
            besar = false;
            a = a.with_active(false).with_inner_size(PhysicalSize::new(1360, 860));
            if WINDOWS && std::env::var_os("HALO_UJI_TAMPAK").is_none() {
                a = a.with_position(PhysicalPosition::new(-6000, 0))
            }
        }
        let (win, layar, g) = gl::buat(el, a, !MAC && !WINDOWS)?;
        #[cfg(target_os = "macos")]
        crate::mac::rapikan_utama(&win);
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(RawWindowHandle::Win32(h)) = win.window_handle().map(|h| h.as_raw()) {
                titip(h.hwnd.get())
            }
            if !cfg!(feature = "uji") {
                crate::hemat::pantau()
            }
        }
        let (u, k) = (win.inner_size(), win.scale_factor() as f32);
        let kanvas = Kanvas::baru(g, Box::new(layar), self.rak.clone(), u.width, u.height, k)?;
        self.app = Some(App::baru(self.p.clone(), kanvas, u.width as f32 / k, u.height as f32 / k));
        self.win = Some(win.clone());
        // Pertama kali dibuka: langsung ke penyiapan, karena tanpa akun tidak ada yang bisa ditampilkan.
        if crate::soloist::nyala() && !crate::masuk::ada() {
            self.dengan(|a| a.siap_buka());
        }
        self.tersembunyi = DI_TRAY.load(Ordering::Relaxed);
        self.besarkan = besar;
        if !self.tersembunyi && std::mem::take(&mut self.besarkan) {
            win.set_maximized(true)
        }
        ADA.store(true, Ordering::Relaxed);
        self.ukur();
        if !self.tersembunyi {
            win.set_visible(true);
            if !cfg!(feature = "uji") {
                win.focus_window()
            }
            self.segera()
        }
        Ok(())
    }
    fn ukur(&mut self) {
        let Some(win) = self.win.clone() else { return };
        let (u, k) = (win.inner_size(), win.scale_factor() as f32);
        if u.width == 0 || u.height == 0 {
            return;
        }
        let (besar, penuh) = (win.is_maximized(), win.fullscreen().is_some());
        if !besar && !penuh {
            if let Ok(p) = win.outer_position() {
                self.biasa = Some((p, u))
            }
        }
        self.dengan(|a| {
            if a.k.k != k {
                a.k.k = k;
                a.k.bersihkan_teks();
                a.lirik.bersih()
            }
            a.k.ukuran(u.width, u.height);
            a.k.sudut.set(if MAC || WINDOWS || besar || penuh { 0.0 } else { 12.0 });
            (a.w, a.t) = (u.width as f32 / k, u.height as f32 / k);
            (a.besar, a.penuh) = (besar, penuh)
        });
        if !self.tersembunyi {
            self.sebagian = false;
            self.lukis()
        }
    }
    fn lukis(&mut self) {
        if self.tersembunyi || self.win.as_ref().is_none_or(|w| w.is_minimized() == Some(true)) {
            crate::suara::aktif_bar(false);
            return self.berikut = None;
        }
        let mulai = Instant::now();
        let sebagian = std::mem::take(&mut self.sebagian);
        let depan = di_depan() || cfg!(feature = "uji");
        let tertutup = self.tertutup;
        let r = self.dengan(|a| {
            let gerak = if sebagian { a.gambar_sebagian() } else { a.gambar() };
            let gerak = match gerak {
                Ok(g) => g,
                Err(e) => {
                    catat(format!("gambar: {e}"));
                    return (false, 500);
                }
            };
            // Irama yang sama dengan versi Windows: beranda cukup 12 gambar per detik, lirik lebih halus, yang tidak dilihat lebih jarang lagi.
            let cuplik = a.mengisi || a.gerak_cuplik || !a.judul_jalan.is_empty();
            let nada = a.nada_bar() && depan;
            crate::suara::aktif_bar(nada);
            let s = !gerak && !a.gerak_tinggi && (cuplik || nada) && depan && a.atas_kosong() && a.kapan_penuh.elapsed().as_millis() < 70;
            let n = if gerak { 8 } else if cuplik || a.gerak_tinggi { 16 } else if nada { 33 } else if !a.main { 160 } else if a.rumah { 83 } else { 33 };
            let n = if n == 83 { a.lirik.berikut(a.posisi()).map_or(n, |t| (t.max(8.0) as u64).min(n)) } else { n };
            (s, if depan { n } else if tertutup { 1000 } else { n.max(if a.rumah { 250 } else { 66 }) })
        });
        #[cfg(feature = "uji")]
        crate::data::irama(sebagian, mulai.elapsed());
        let (s, n) = r.unwrap_or((false, 500));
        self.sebagian = s;
        // Tidak ada gunanya menggambar lebih sering daripada layarnya, dan 60 kali per detik sudah halus.
        self.berikut = Some(mulai + Duration::from_millis(n).max(Duration::from_micros(16_600)))
    }
    /// Satu langkah putaran utama. Hasilnya kapan harus bangun lagi.
    fn langkah(&mut self, el: &ActiveEventLoop) -> Instant {
        MENUNGGU.store(false, Ordering::Release);
        if self.dengan(|a| a.urus()).unwrap_or(false) && self.berikut.is_some() {
            self.segera()
        }
        if self.berikut.is_some_and(|b| b <= Instant::now()) {
            self.lukis()
        }
        if let Some(jaga) = self.dengan(|a| a.main && a.ya("terjaga") && crate::soloist::di_sini()) {
            luar::terjaga(jaga)
        }
        #[cfg(windows)]
        {
            if let (Some(h), Some((main, ada))) = (utama(), self.dengan(|a| (a.main, a.ada_lagu() && a.d.iklan == 0))) {
                luar::segarkan_tombol(h, main, ada)
            }
            *crate::data::kunci(&LETAK) = self.tulisan_letak().map(|t| (letak(), t))
        }
        self.rapikan_kursor();
        #[cfg(target_os = "macos")]
        if self.tersembunyi && crate::mac::aktif() {
            self.munculkan() // ikonnya di Dock diklik
        }
        if self.pulau_lagi <= Instant::now() {
            let n = self.pulau.putar(el, &self.rak);
            self.pulau_lagi = Instant::now() + Duration::from_millis(n)
        }
        let nanti = self.dengan(|a| a.nanti.iter().map(|x| x.0).min()).flatten();
        let batas = Instant::now() + Duration::from_millis(if MAC && self.tersembunyi { 300 } else { 1000 });
        [self.berikut, nanti, Some(self.pulau_lagi)].into_iter().flatten().fold(batas, Instant::min)
    }
    fn munculkan(&mut self) {
        let Some(w) = self.win.clone() else { return };
        self.tersembunyi = false;
        w.set_visible(true);
        if std::mem::take(&mut self.besarkan) {
            w.set_maximized(true)
        }
        if w.is_minimized() != Some(false) {
            w.set_minimized(false)
        }
        w.focus_window();
        #[cfg(windows)]
        ke_depan();
        self.segera()
    }
    fn sembunyikan(&mut self) {
        self.simpan_letak();
        if let Some(w) = &self.win {
            w.set_visible(false)
        }
        #[cfg(target_os = "macos")]
        crate::mac::sembunyi();
        self.tersembunyi = true;
        DEPAN.store(false, Ordering::Relaxed);
        crate::suara::aktif_bar(false);
        self.berikut = None
    }
    fn simpan_letak(&self) {
        if let (false, Some(t)) = (cfg!(feature = "uji"), self.tulisan_letak()) {
            let _ = simpan(&letak(), t);
        }
    }
    fn tulisan_letak(&self) -> Option<String> {
        let ((p, u), w) = (self.biasa?, self.win.as_ref()?);
        // Angka terakhir menandai susunan ini; dulu yang disimpan tepi kanan dan bawahnya.
        Some(format!("{} {} {} {} {} 2", p.x, p.y, u.width, u.height, (self.besarkan || w.is_maximized()) as u8))
    }
    fn perintah(&mut self, el: &ActiveEventLoop, t: &str) {
        let Some(w) = self.win.clone() else { return };
        match t {
            "kecil" => w.set_minimized(true),
            "besar" => w.set_maximized(!w.is_maximized()),
            "tutup" if luar::ada_baki() => self.sembunyikan(),
            _ => el.exit(),
        }
    }

    // ---------- tetikus ----------
    /// Tepi jendela yang bisa ditarik untuk mengubah ukurannya. Di Mac sudah diurus sistemnya.
    fn tepi(&self) -> Option<ResizeDirection> {
        use ResizeDirection::*;
        let a = self.app.as_ref()?;
        if MAC || a.besar || a.penuh || a.tarik.is_some() {
            return None;
        }
        let (x, y) = self.kursor;
        let (l, r, t, b) = (x < 5.0, x > a.w - 5.0, y < 5.0, y > a.t - 5.0);
        // Sudutnya dibuat lebih besar supaya gampang dipegang.
        let (l2, r2, t2, b2) = (x < 14.0, x > a.w - 14.0, y < 14.0, y > a.t - 14.0);
        Some(match () {
            _ if (l || t) && l2 && t2 => NorthWest,
            _ if (r || t) && r2 && t2 => NorthEast,
            _ if (l || b) && l2 && b2 => SouthWest,
            _ if (r || b) && r2 && b2 => SouthEast,
            _ if l => West,
            _ if r => East,
            _ if t => North,
            _ if b => South,
            _ => return None,
        })
    }
    fn rapikan_kursor(&mut self) {
        let r = match self.tepi() {
            Some(d) => 5 + d as usize,
            None => self.app.as_ref().map_or(1, |a| a.rupa_kursor()),
        };
        if std::mem::replace(&mut self.rupa, r) == r {
            return;
        }
        let Some(w) = &self.win else { return };
        w.set_cursor_visible(r != 0);
        w.set_cursor(match (r, self.tepi()) {
            (_, Some(d)) => CursorIcon::from(d),
            (2, _) => CursorIcon::Pointer,
            (3, _) => CursorIcon::Text,
            (4, _) => CursorIcon::NsResize,
            _ => CursorIcon::Default,
        })
    }
    fn tekan(&mut self) {
        let Some(w) = self.win.clone() else { return };
        if let Some(d) = self.tepi() {
            let _ = w.drag_resize_window(d);
            return;
        }
        let (x, y) = self.kursor;
        let dobel = self.klik.take().is_some_and(|(t, p)| t.elapsed().as_millis() < 420 && (p.0 - x).abs() + (p.1 - y).abs() < 6.0);
        if !dobel {
            self.klik = Some((Instant::now(), (x, y)))
        }
        // Bagian atas yang kosong dipakai untuk memindahkan jendela.
        let kosong = self.dengan(|a| !a.penuh && y < if a.rumah { 60.0 } else { 40.0 } && a.opsi.is_none() && a.dialog.is_none() && a.tarik.is_none() && !a.kena.iter().any(|e| e.q.isi(x, y))).unwrap_or(false);
        if kosong {
            if dobel {
                w.set_maximized(!w.is_maximized())
            } else {
                let _ = w.drag_window();
            }
            return;
        }
        let (c, s) = (self.ctrl(), self.tombol.shift_key());
        self.masukan(|a| {
            (a.lkp.ctrl, a.lkp.shift) = (c, s);
            a.tekan_kiri(x, y, dobel)
        });
    }
    /// Di Mac pintasannya memakai Command.
    fn ctrl(&self) -> bool {
        if MAC { self.tombol.super_key() } else { self.tombol.control_key() }
    }
    fn gerak(&mut self, x: f32, y: f32) {
        self.kursor = (x, y);
        if self.dengan(|a| (a.kursor.0 - x).abs() + (a.kursor.1 - y).abs() > 0.4).unwrap_or(false) {
            self.masukan(|a| a.gerak_kursor(x, y));
        }
    }
    fn ketik(&mut self, k: tombol::VIRTUAL_KEY, teks: Option<&str>, ulang: bool) {
        let (c, s, alt) = (self.ctrl(), self.tombol.shift_key(), self.tombol.alt_key());
        if MAC && c && k.0 == b'W' as u16 {
            return tombol("tutup");
        }
        let pakai = self.masukan(|a| a.tombol_tekan(k, c, s, alt, ulang)).unwrap_or(false);
        if !c && !(alt && pakai) {
            if let Some(t) = teks {
                self.masukan(|a| t.encode_utf16().for_each(|c| a.huruf(c)));
            }
        }
        // Bantuan mengetik huruf Jepang, Korea, dan Han cuma dinyalakan selama ada kotak isian yang dipakai.
        let m = self.dengan(|a| a.isian_mut().is_some()).unwrap_or(false);
        self.atur_ime(m)
    }
    fn atur_ime(&mut self, y: bool) {
        if std::mem::replace(&mut self.mengetik, y) != y {
            if let Some(w) = &self.win {
                w.set_ime_allowed(y)
            }
        }
    }
    #[cfg(feature = "uji")]
    fn uji(&mut self, el: &ActiveEventLoop, t: &str) {
        let b: Vec<&str> = t.split_whitespace().collect();
        // Letak dalam piksel, sama dengan alat uji di Windows.
        let k = if ["ukuran", "penuh"].contains(&b[0]) { 1.0 } else { self.app.as_ref().map_or(1.0, |a| a.k.k) };
        let n = |i: usize| b.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0) / if i < 3 { k } else { 1.0 };
        match b[0] {
            "arah" => self.gerak(n(1), n(2)),
            "klik" => {
                self.gerak(n(1), n(2));
                self.tekan();
                self.masukan(|a| a.lepas_kiri(n(1), n(2)));
            }
            "tekan" => {
                self.gerak(n(1), n(2));
                self.tekan()
            }
            "lepas" => drop(self.masukan(|a| a.lepas_kiri(n(1), n(2)))),
            "kanan" => {
                self.gerak(n(1), n(2));
                self.masukan(|a| a.tekan_kanan(n(1), n(2)));
            }
            "roda" => drop(self.masukan(|a| a.gulir(n(1), n(2), n(3), b.get(4).is_some()))),
            "ketik" => t[5..].trim().to_string().chars().for_each(|c| self.ketik(tombol::VIRTUAL_KEY(0), Some(&c.to_string()), false)),
            "tombol" => {
                let lama = self.tombol;
                if b.contains(&"ctrl") {
                    self.tombol |= if MAC { ModifiersState::SUPER } else { ModifiersState::CONTROL }
                }
                if b.contains(&"shift") {
                    self.tombol |= ModifiersState::SHIFT
                }
                self.ketik(tombol::menurut_nama(b[1]), None, false);
                self.tombol = lama
            }
            "ukuran" => {
                if let Some(w) = &self.win {
                    let _ = w.request_inner_size(PhysicalSize::new(n(1) as u32, n(2) as u32));
                }
            }
            "foto" => {
                let _ = std::fs::write(crate::data::folder().join("potret"), b.get(1).unwrap_or(&""));
                self.segera()
            }
            "penuh" => minta_penuh(n(1) > 0.0),
            // Tampilan layar penuh tanpa benar-benar memenuhi layar.
            "anggap-penuh" => drop(self.dengan(|a| a.penuh = n(1) > 0.0)),
            "belakang" => DEPAN.store(false, Ordering::Relaxed),
            "mekar" => self.pulau.mekarkan(b.get(1) != Some(&"0")),
            "tutup" => el.exit(),
            _ => println!("langkah tidak dikenal: {t}"),
        }
    }
}
impl ApplicationHandler<Pesan> for Jendela {
    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {}
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.win.is_none() {
            if let Err(e) = self.buat(el) {
                catat(format!("jendela: {e}"));
                pesan("Halofy couldn't open its window. It needs a graphics driver with OpenGL.");
                el.exit()
            }
        }
    }
    fn user_event(&mut self, el: &ActiveEventLoop, p: Pesan) {
        match p {
            Pesan::Tampil => self.munculkan(),
            Pesan::Bangun => {}
            #[cfg(windows)]
            Pesan::Detak => drop(self.langkah(el)),
            #[cfg(windows)]
            Pesan::Tema => drop(self.masukan(|a| a.terapkan())),
            Pesan::Kabar => {
                self.dengan(|a| a.kabar_spotify());
                if self.berikut.is_some() {
                    self.segera()
                }
            }
            Pesan::Penuh(y) => {
                if let Some(w) = &self.win {
                    w.set_fullscreen(y.then_some(Fullscreen::Borderless(None)))
                }
                self.dengan(|a| a.penuh = y);
                self.segera()
            }
            Pesan::Tombol(t) => self.perintah(el, t),
            Pesan::Baki(y) => luar::baki(y),
            Pesan::Menu(1) if self.tersembunyi => self.munculkan(),
            Pesan::Menu(1) => self.sembunyikan(),
            Pesan::Menu(2) => drop(self.masukan(|a| a.suruh("toggle"))),
            Pesan::Menu(3) => drop(self.masukan(|a| a.ganti("next"))),
            Pesan::Menu(4) => drop(self.masukan(|a| a.ganti("prev"))),
            Pesan::Menu(_) => el.exit(),
            Pesan::Perintah(t, balas) => {
                let r = match self.masukan(|a| a.perintah(&t)) {
                    Some(Ok((t, muncul))) => {
                        if muncul {
                            self.munculkan()
                        }
                        (1, t)
                    }
                    Some(Err(e)) => (2, e),
                    None => (0, String::new()),
                };
                let _ = balas.send(r);
            }
            #[cfg(feature = "uji")]
            Pesan::Uji(t) => self.uji(el, &t),
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        if self.win.as_ref().is_none_or(|w| w.id() != id) {
            if self.pulau.kejadian(id, &e) {
                self.pulau_lagi = Instant::now()
            }
            return;
        }
        let k = self.app.as_ref().map_or(1.0, |a| a.k.k);
        match e {
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                KECIL.store(self.win.as_ref().is_some_and(|w| w.is_minimized() == Some(true)), Ordering::Relaxed);
                self.ukur()
            }
            WindowEvent::Moved(p) => {
                if let Some(w) = self.win.as_ref().filter(|w| !w.is_maximized() && w.fullscreen().is_none()) {
                    self.biasa = Some((p, w.inner_size()))
                }
            }
            WindowEvent::RedrawRequested => self.segera(),
            WindowEvent::Occluded(y) => {
                self.tertutup = y;
                self.segera()
            }
            WindowEvent::CloseRequested => self.perintah(el, "tutup"),
            WindowEvent::ThemeChanged(_) => drop(self.masukan(|a| a.terapkan())),
            WindowEvent::Focused(y) => {
                DEPAN.store(y, Ordering::Relaxed);
                if y {
                    self.masukan(|a| a.aktif());
                } else {
                    self.tombol = ModifiersState::empty();
                    self.dengan(|a| {
                        a.st.luncur = None;
                        a.batal_tekan()
                    });
                }
            }
            WindowEvent::ModifiersChanged(m) => self.tombol = m.state(),
            // Waktu diuji, kursor komputer yang asli memang ada di tempat lain.
            WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. } if cfg!(feature = "uji") => {}
            WindowEvent::CursorMoved { position: p, .. } => self.gerak(p.x as f32 / k, p.y as f32 / k),
            WindowEvent::CursorLeft { .. } => drop(self.masukan(|a| {
                if a.tarik.is_none() && a.st.luncur.is_none() && a.seret.is_none() {
                    a.kursor = (-1.0, -1.0)
                }
            })),
            WindowEvent::MouseInput { state, button, .. } => {
                let ((x, y), turun) = (self.kursor, state == ElementState::Pressed);
                match button {
                    MouseButton::Left if turun => self.tekan(),
                    MouseButton::Left => drop(self.masukan(|a| a.lepas_kiri(x, y))),
                    MouseButton::Right if !turun => drop(self.masukan(|a| a.tekan_kanan(x, y))),
                    MouseButton::Middle if turun => drop(self.masukan(|a| a.tekan_tengah(x, y))),
                    MouseButton::Middle => drop(self.masukan(|a| a.lepas_tengah())),
                    MouseButton::Back if !turun => drop(self.masukan(|a| a.mundur_hal())),
                    MouseButton::Forward if !turun => drop(self.masukan(|a| a.maju_hal())),
                    _ => {}
                }
                let m = self.dengan(|a| a.isian_mut().is_some()).unwrap_or(false);
                self.atur_ime(m)
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x, y),
                    MouseScrollDelta::PixelDelta(p) => (p.x as f32 / k / 108.0, p.y as f32 / k / 108.0),
                };
                let ((x, y), datar) = (self.kursor, dx.abs() > dy.abs() || self.tombol.shift_key());
                let d = if dx.abs() > dy.abs() { -dx } else { -dy };
                self.masukan(|a| a.gulir(x, y, d, datar));
            }
            WindowEvent::KeyboardInput { event: e @ KeyEvent { state: ElementState::Pressed, .. }, .. } => self.ketik(tombol::dari(&e), e.text.as_deref(), e.repeat),
            WindowEvent::Ime(Ime::Commit(t)) => drop(self.masukan(|a| t.encode_utf16().for_each(|c| a.huruf(c)))),
            _ => {}
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.win.is_some() && !el.exiting() {
            let t = self.langkah(el);
            el.set_control_flow(ControlFlow::WaitUntil(t))
        }
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        ADA.store(false, Ordering::Relaxed);
        self.simpan_letak();
        luar::baki(false);
        luar::terjaga(false);
        #[cfg(windows)]
        lepas()
    }
}

/// Buka jendela utama dan jalan terus sampai ditutup.
pub fn jalankan(p: Arc<Pusat>) -> Result<(), String> {
    let el = EventLoop::<Pesan>::with_user_event().build().map_err(|e| e.to_string())?;
    let _ = KABEL.set(el.create_proxy());
    #[cfg(feature = "uji")]
    if let Some(f) = std::env::var_os("HALO_UJI_LANGKAH") {
        // Satu langkah per baris: "tunggu 500", "klik 100 200", "ketik halo", "tombol enter", "foto a.png", "tutup".
        let t = std::fs::read_to_string(f).unwrap_or_default();
        std::thread::spawn(move || {
            for b in t.lines().map(str::trim).filter(|b| !b.is_empty() && !b.starts_with('#')) {
                match b.strip_prefix("tunggu ").and_then(|n| n.parse().ok()) {
                    Some(n) => std::thread::sleep(Duration::from_millis(n)),
                    None => {
                        // Fotonya ditunggu sampai jadi, karena mesin tanpa kartu grafis bisa butuh beberapa detik untuk satu gambar.
                        let foto = b.strip_prefix("foto ").map(std::path::Path::new);
                        if let Some(f) = foto {
                            let _ = std::fs::remove_file(f);
                        }
                        kirim(Pesan::Uji(b.into()));
                        for _ in 0..foto.map_or(1, |_| 700) {
                            std::thread::sleep(Duration::from_millis(30));
                            if foto.is_some_and(|f| f.exists()) {
                                break;
                            }
                        }
                    }
                }
            }
        });
    }
    let n = Instant::now();
    let mut j = Jendela {
        pulau: Pulau::baru(p.clone()),
        p,
        rak: Rak::default(),
        app: None,
        win: None,
        pulau_lagi: n,
        berikut: None,
        sebagian: false,
        tombol: ModifiersState::empty(),
        kursor: (-1.0, -1.0),
        rupa: 1,
        klik: None,
        tersembunyi: false,
        besarkan: false,
        tertutup: false,
        mengetik: false,
        biasa: None,
    };
    let r = el.run_app(&mut j).map_err(|e| e.to_string());
    j.exiting_bersih();
    r
}
impl Jendela {
    /// Yang memakai kartu grafis dibuang sebelum sambungannya ditutup.
    fn exiting_bersih(&mut self) {
        self.pulau.tutup();
        self.app = None;
        self.win = None
    }
}
