// Dynamic Island: pil kaca yang warnanya dari cover, digambar dengan OpenGL di utas jendela utama.
use crate::data::{catat, kini, kunci, Data};
use crate::kanvas::{asli, atur_terang, campur, gaya, kotak, warna, Bitmap, Kanvas, Mentah, Rak, Warna};
use crate::pusat::Pusat;
use crate::{gambar, gl, ikon, jendela, suara};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Instant;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId, WindowLevel};

const CW: f32 = 430.0;
const CH: f32 = 190.0;
const KECIL: (f32, f32) = (152.0, 36.0);
const BESAR: (f32, f32) = (372.0, 156.0);
const ATAS: f32 = 10.0;
/// Kepekatan kacanya: tembus sedikit, tapi tulisannya tetap terbaca di atas jendela putih.
const KACA: f32 = 0.88;
static NYALA: AtomicBool = AtomicBool::new(false);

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
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tombol {
    Buka,
    Prev,
    Main,
    Next,
}
pub struct Pulau {
    p: Arc<Pusat>,
    layar: Option<(Rc<Window>, Kanvas)>,
    gagal: bool,
    letak: (i32, i32),
    cover: Option<(Arc<Vec<u8>>, Option<Bitmap>)>,
    /// Isi kacanya: cover yang diburamkan. Yang lama ikut disimpan sebentar supaya pergantiannya memudar.
    kaca: Option<Bitmap>,
    kaca_lama: Option<Bitmap>,
    ganti: Instant,
    aksen: Warna,
    d: Data,
    muncul: Pegas,
    mekar: Pegas,
    sorot: Pegas,
    di_atas: bool,
    tembus: bool,
    kursor: (f32, f32),
    pergi: Instant,
    ditekan: bool,
    jeda: Option<Instant>,
    belakang: Option<Instant>,
    gambar_akhir: Instant,
    cek_akhir: Instant,
    alam: alam::Alam,
}
/// Warna batang nada: warna paling kuat di cover, dicerahkan supaya terlihat di atas kacanya.
fn aksen(m: &Mentah) -> Warna {
    let (mut s, mut n) = ([0f32; 3], 0f32);
    for p in m.b.chunks_exact(4).step_by(7) {
        let (r, g, b) = (p[2] as f32 / 255.0, p[1] as f32 / 255.0, p[0] as f32 / 255.0);
        let (x, y) = (r.max(g).max(b), r.min(g).min(b));
        let w = (x - y).powi(2) * x;
        s = [s[0] + r * w, s[1] + g * w, s[2] + b * w];
        n += w;
    }
    if n < 25.0 {
        return Warna { r: 0.94, g: 0.93, b: 0.96, a: 1.0 };
    }
    let m = s.iter().fold(0f32, |a, b| a.max(*b));
    let f = |v: f32| campur(v / m, 1.0, 0.45);
    Warna { r: f(s[0]), g: f(s[1]), b: f(s[2]), a: 1.0 }
}

/// Yang berbeda di tiap sistem: letak kursor di seluruh layar, dan ada tidaknya program yang memenuhi layar.
#[cfg(target_os = "linux")]
mod alam {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, KeyButMask};
    use x11rb::rust_connection::RustConnection;
    #[derive(Default)]
    pub struct Alam(Option<(RustConnection, u32, [u32; 3])>);
    impl Alam {
        /// Wayland tidak mengizinkan program menentukan letak jendelanya.
        pub fn bisa() -> bool {
            std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_some()
        }
        fn x(&mut self) -> Option<&(RustConnection, u32, [u32; 3])> {
            if self.0.is_none() {
                let (c, n) = x11rb::connect(None).ok()?;
                let r = c.setup().roots.get(n)?.root;
                let a = |s: &[u8]| c.intern_atom(false, s).ok().and_then(|x| x.reply().ok()).map_or(0, |x| x.atom);
                let l = [a(b"_NET_ACTIVE_WINDOW"), a(b"_NET_WM_STATE"), a(b"_NET_WM_STATE_FULLSCREEN")];
                self.0 = Some((c, r, l))
            }
            self.0.as_ref()
        }
        pub fn tetikus(&mut self, _: f32) -> Option<(f32, f32, bool)> {
            let (c, r, _) = self.x()?;
            let p = c.query_pointer(*r).ok()?.reply().ok()?;
            Some((p.root_x as f32, p.root_y as f32, p.mask.contains(KeyButMask::BUTTON1) || p.mask.contains(KeyButMask::BUTTON3)))
        }
        pub fn layar_penuh(&mut self) -> bool {
            let Some((c, r, [aktif, keadaan, penuh])) = self.x() else { return false };
            let isi = |w: u32, a: u32, t: AtomEnum| c.get_property(false, w, a, t, 0, 32).ok().and_then(|x| x.reply().ok()).and_then(|x| x.value32().map(|v| v.collect::<Vec<_>>())).unwrap_or_default();
            isi(*r, *aktif, AtomEnum::WINDOW).first().filter(|w| **w != 0).is_some_and(|w| isi(*w, *keadaan, AtomEnum::ATOM).contains(penuh))
        }
        /// Panel di atas layar, supaya jamnya tidak tertutup.
        pub fn turun(&self) -> f32 {
            let d = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
            if ["GNOME", "Unity", "MATE", "XFCE", "Budgie", "Pantheon", "COSMIC"].iter().any(|n| d.contains(n)) { 28.0 } else { 0.0 }
        }
    }
}
#[cfg(target_os = "macos")]
mod alam {
    #[derive(Default)]
    pub struct Alam;
    impl Alam {
        pub fn bisa() -> bool {
            true
        }
        pub fn tetikus(&mut self, k: f32) -> Option<(f32, f32, bool)> {
            crate::mac::tetikus().map(|(x, y, t)| (x * k, y * k, t))
        }
        /// Island tidak ikut ke ruang layar penuh, jadi tidak perlu diperiksa.
        pub fn layar_penuh(&mut self) -> bool {
            false
        }
        /// Di bawah bar menu, supaya tidak tertutup lekukan kamera.
        pub fn turun(&self) -> f32 {
            (crate::mac::bar_menu() - 6.0).max(0.0)
        }
    }
}
#[cfg(windows)]
mod alam {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    #[derive(Default)]
    pub struct Alam;
    impl Alam {
        pub fn bisa() -> bool {
            true
        }
        pub fn tetikus(&mut self, _: f32) -> Option<(f32, f32, bool)> {
            let mut p = Default::default();
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p) }.ok()?;
            Some((p.x as f32, p.y as f32, unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0))
        }
        pub fn layar_penuh(&mut self) -> bool {
            crate::bantu::layar_penuh()
        }
        pub fn turun(&self) -> f32 {
            0.0
        }
    }
}

pub fn mulai(_: Arc<Pusat>) {
    NYALA.store(alam::Alam::bisa(), Relaxed)
}
impl Pulau {
    pub fn baru(p: Arc<Pusat>) -> Self {
        let n = Instant::now();
        Pulau {
            p,
            layar: None,
            gagal: false,
            letak: (0, 0),
            cover: None,
            kaca: None,
            kaca_lama: None,
            ganti: n,
            aksen: asli(1.0),
            d: Data::default(),
            muncul: Pegas::default(),
            mekar: Pegas::default(),
            sorot: Pegas::default(),
            di_atas: false,
            tembus: false,
            kursor: (0.0, 0.0),
            pergi: n,
            ditekan: false,
            jeda: None,
            belakang: None,
            gambar_akhir: n,
            cek_akhir: n,
            alam: Default::default(),
        }
    }
    pub fn tutup(&mut self) {
        (self.cover, self.kaca, self.kaca_lama) = (None, None, None);
        self.layar = None
    }
    /// Jendelanya baru dibuat waktu island pertama kali dibutuhkan.
    fn siapkan(&mut self, el: &ActiveEventLoop, rak: &Rak) -> Result<(), String> {
        let m = el.primary_monitor().or_else(|| el.available_monitors().next()).ok_or("tidak ada layar")?;
        let (k, p, u) = (m.scale_factor() as f32, m.position(), m.size());
        let uk = PhysicalSize::new((CW * k).ceil() as u32, (CH * k).ceil() as u32);
        self.letak = (p.x + (u.width as i32 - uk.width as i32) / 2, p.y + (self.alam.turun() * k) as i32);
        // Uji di laptop sendiri: di luar layar supaya tidak mengganggu yang sedang dikerjakan.
        #[cfg(all(feature = "uji", windows))]
        if std::env::var_os("HALO_UJI_TAMPAK").is_none() {
            self.letak.0 -= 9000
        }
        let di = PhysicalPosition::new(self.letak.0, self.letak.1);
        if self.layar.is_none() {
            #[allow(unused_mut)]
            let mut a = Window::default_attributes().with_title("Halofy island").with_inner_size(uk).with_position(di).with_decorations(false).with_resizable(false).with_active(false).with_visible(false).with_window_level(WindowLevel::AlwaysOnTop);
            #[cfg(target_os = "linux")]
            {
                use winit::platform::x11::{WindowAttributesExtX11, WindowType};
                a = a.with_override_redirect(true).with_x11_window_type(vec![WindowType::Notification]).with_name("halofy", "halofy-island")
            }
            #[cfg(target_os = "macos")]
            {
                use winit::platform::macos::WindowAttributesExtMacOS;
                a = a.with_has_shadow(false).with_accepts_first_mouse(true)
            }
            #[cfg(windows)]
            {
                use winit::platform::windows::WindowAttributesExtWindows;
                a = a.with_skip_taskbar(true).with_undecorated_shadow(false).with_class_name("HalofyPulau")
            }
            let (w, l, g) = gl::buat(el, a, true)?;
            #[cfg(target_os = "macos")]
            crate::mac::rapikan_pulau(&w);
            let k = Kanvas::baru(g, Box::new(l), rak.clone(), uk.width, uk.height, k)?;
            self.layar = Some((w, k))
        }
        if let Some((w, kv)) = &mut self.layar {
            if kv.k != k {
                kv.k = k;
                kv.bersihkan_teks();
                let _ = w.request_inner_size(uk);
                kv.ukuran(uk.width, uk.height)
            }
            w.set_outer_position(di)
        }
        Ok(())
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
    #[cfg(feature = "uji")]
    pub fn mekarkan(&mut self, y: bool) {
        (self.mekar.ke, self.pergi) = (y as u8 as f32, Instant::now() + std::time::Duration::from_secs(5))
    }
    fn klik(&mut self) {
        let Some(b) = self.tombol(self.kursor.0, self.kursor.1) else { return };
        if self.mekar.ke == 0.0 {
            self.mekar.ke = 1.0;
            self.pergi = Instant::now();
            return self.ditekan = true; // klik yang membuka ini tidak dihitung
        }
        let c = match b {
            Tombol::Buka => return jendela::tampilkan(),
            Tombol::Prev => "prev",
            Tombol::Main => "toggle",
            Tombol::Next => "next",
        };
        let _ = kunci(&self.p.tombol).send(c.into());
    }
    /// Kejadian di jendela island. Benar kalau perlu segera digambar lagi.
    pub fn kejadian(&mut self, id: WindowId, e: &WindowEvent) -> bool {
        let Some(k) = self.layar.as_ref().filter(|l| l.0.id() == id).map(|l| l.1.k) else { return false };
        match e {
            WindowEvent::CursorMoved { position: p, .. } => {
                self.kursor = (p.x as f32 / k, p.y as f32 / k);
                self.atas(self.tombol(self.kursor.0, self.kursor.1).is_some())
            }
            WindowEvent::CursorLeft { .. } => self.atas(false),
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => self.klik(),
            _ => return false,
        }
        true
    }
    fn atas(&mut self, y: bool) {
        if y != self.di_atas {
            self.di_atas = y;
            self.sorot.ke = y as u8 as f32;
            if !y {
                self.pergi = Instant::now()
            }
        }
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
        self.belakang.get_or_insert_with(Instant::now).elapsed().as_millis() > 220 && !self.alam.layar_penuh()
    }
    /// Satu putaran. Mengembalikan jeda sampai putaran berikutnya (ms).
    pub fn putar(&mut self, el: &ActiveEventLoop, rak: &Rak) -> u64 {
        if !NYALA.load(Relaxed) || self.gagal {
            return 1000;
        }
        if self.cek_akhir.elapsed().as_millis() >= 100 {
            self.cek_akhir = Instant::now();
            self.d = kunci(&self.p.data).clone();
            let y = self.boleh();
            #[cfg(feature = "uji")]
            if y != (self.muncul.ke == 1.0) {
                println!("island: {y} {} depan {} penuh {}", self.d.status, jendela::di_depan(), self.alam.layar_penuh())
            }
            if y && self.muncul.ke == 0.0 {
                if let Err(e) = self.siapkan(el, rak) {
                    catat(format!("island: {e}"));
                    self.gagal = true;
                    return 1000;
                }
                if let Some((w, _)) = &self.layar {
                    w.set_visible(true)
                }
                self.gambar_akhir = Instant::now();
            }
            self.muncul.ke = y as u8 as f32;
            if !y || !self.di_atas && self.mekar.ke == 1.0 && self.pergi.elapsed().as_millis() > 2200 {
                self.mekar.ke = 0.0
            }
            suara::aktif(y && self.d.status == "PLAYING");
        }
        if self.muncul.ke == 0.0 && self.muncul.x == 0.0 {
            return 100;
        }
        self.periksa_kursor();
        let dt = self.gambar_akhir.elapsed().as_secs_f32().min(0.05);
        self.gambar_akhir = Instant::now();
        let gerak = !(self.muncul.diam() && self.mekar.diam() && self.sorot.diam());
        self.muncul.langkah(dt, 260.0, 27.0);
        self.mekar.langkah(dt, 300.0, 27.0);
        self.sorot.langkah(dt, 420.0, 34.0);
        if self.muncul.ke == 0.0 && self.muncul.x < 0.004 {
            self.muncul = Pegas::default();
            if let Some((w, _)) = &self.layar {
                w.set_visible(false)
            }
            return 100;
        }
        self.gambar();
        // Halus saat bergerak; selebihnya cukup mengikuti nada, dan hampir berhenti saat dijeda.
        if gerak { 12 } else if self.d.status == "PLAYING" || self.mekar.ke == 1.0 { 38 } else { 90 }
    }
    /// Klik di luar pil harus sampai ke jendela di bawahnya, dan klik di mana pun di luarnya mengecilkan island yang sedang besar.
    fn periksa_kursor(&mut self) {
        let Some(k) = self.layar.as_ref().map(|l| l.1.k) else { return };
        let Some((x, y, turun)) = self.alam.tetikus(k) else { return };
        let (x, y) = ((x - self.letak.0 as f32) / k, (y - self.letak.1 as f32) / k);
        let (l, t, w, h, _) = self.pil();
        let di = kotak(l, t.min(0.0), w, h + t.max(0.0)).isi(x, y);
        let baru = turun && !self.ditekan;
        self.ditekan = turun;
        if self.mekar.ke == 1.0 && baru && !di {
            self.mekar.ke = 0.0
        }
        if self.tembus == di {
            self.tembus = !di;
            if let Some((w, _)) = &self.layar {
                let _ = w.set_cursor_hittest(di);
            }
            if !di {
                self.atas(false)
            }
        }
    }
    fn gambar(&mut self) {
        let (l, t, w, h, r) = self.pil();
        let Some((_, k)) = &self.layar else { return };
        // Cover baru.
        let c = kunci(&self.p.kecil).clone();
        if let Some(b) = c.filter(|b| !self.cover.as_ref().is_some_and(|(l, _)| Arc::ptr_eq(l, b))) {
            if let Ok(m) = gambar::buka(&b, 160) {
                self.aksen = aksen(&m);
                self.cover = Some((b, k.jadikan(&m)));
                self.kaca_lama = std::mem::replace(&mut self.kaca, k.jadikan(&gambar::buram(&m, 0.085)));
                self.ganti = Instant::now()
            }
        }
        let e = self.mekar.x;
        let main = self.d.status == "PLAYING";
        // Tampilannya sama di tema gelap maupun terang.
        let tema = atur_terang(false);
        k.mulai();
        k.kosongkan();
        k.pudar.set(self.muncul.x.clamp(0.0, 1.0));
        // Bayangan tipis, lalu pilnya.
        for i in 1..=4 {
            let j = i as f32 * 1.6;
            k.bulat(kotak(l - j, t - j + 2.0, w + j * 2.0, h + j * 2.0), r + j, warna(0, 0, 0, 0.07))
        }
        let q = kotak(l, t, w, h);
        let z = (self.ganti.elapsed().as_secs_f32() / 0.6).min(1.0);
        if z >= 1.0 {
            self.kaca_lama = None
        }
        match (&self.kaca_lama, &self.kaca) {
            (a, Some(b)) => {
                if let Some(a) = a {
                    k.gambar(a, q, r, KACA)
                }
                k.gambar(b, q, r, if a.is_some() { z * z * (3.0 - 2.0 * z) } else { KACA })
            }
            _ => k.bulat(q, r, Warna { r: 0.1, g: 0.09, b: 0.13, a: KACA }),
        }
        // Pantulan: terang di atas, bening di tengah, sedikit terang lagi di bawah.
        k.bulat_gradasi(q, r, (l, t), (l + w * 0.16, t + h), &[(0.0, asli(0.22)), (0.3, asli(0.05)), (0.6, asli(0.0)), (1.0, asli(0.06))]);
        k.tepi(q, r, 1.15);

        // Cover: kecil di kiri, membesar saat mekar.
        let s = campur(24.0, 62.0, e);
        let q = kotak(l + campur(8.0, 20.0, e), t + campur((KECIL.1 - 24.0) / 2.0 + self.sorot.x * 1.5, 20.0, e), s, s);
        let sudut = campur(7.0, 14.0, e);
        match self.cover.as_ref().and_then(|c| c.1.as_ref()) {
            Some(b) => k.gambar(b, q, sudut, 1.0),
            None => k.bulat(q, sudut, asli(0.14)),
        }

        // Batang nada.
        let (tb, jr, tg) = (campur(2.8, 3.4, e), campur(4.9, 6.0, e), campur(17.0, 26.0, e));
        let (kanan, tengah) = (l + w - campur(13.0, 24.0, e), t + campur(KECIL.1 / 2.0 + self.sorot.x * 1.5, 51.0, e));
        for (i, v) in suara::nada().iter().enumerate() {
            let x = kanan - (suara::BATANG - 1 - i) as f32 * jr;
            let v = (v * (tg - tb) / 2.0).max(0.15);
            k.garis((x, tengah - v), (x, tengah + v), Warna { a: if main { 1.0 } else { 0.5 }, ..self.aksen }, tb)
        }

        // Isi saat mekar.
        let a = ((e - 0.55) / 0.45).clamp(0.0, 1.0);
        if a > 0.0 {
            let (x, lebar) = (l + 96.0, w - 96.0 - 70.0);
            let judul = if self.d.iklan > 0 { format!("Ad {}", self.d.iklan) } else { self.d.title.clone() };
            k.tulis(&judul, gaya(16.0, 700).baris(1), x, t + 28.0, lebar, asli(a));
            k.tulis(&self.d.artist, gaya(13.5, 500).baris(1), x, t + 51.0, lebar, asli(a * 0.68));
            if self.d.end > 0 {
                let laju = f32::from_bits(self.p.laju.load(Relaxed)) as f64;
                let pos = self.d.pos + if self.d.maju() { ((kini() - self.d.at) as f64 * laju) as i64 } else { 0 };
                let z = (pos as f32 / self.d.end as f32).clamp(0.0, 1.0);
                let (g, y) = (w - 40.0, t + 95.0);
                k.bulat(kotak(l + 20.0, y, g, 4.0), 2.0, asli(0.2 * a));
                k.bulat(kotak(l + 20.0, y, (g * z).max(4.0), 4.0), 2.0, asli(a))
            }
            let (y, o) = (t + 126.0, self.di_atas.then(|| self.tombol(self.kursor.0, self.kursor.1)).flatten());
            for (i, (b, g, u)) in [(Tombol::Prev, ikon::PREV, 23.0), (Tombol::Main, if main { ikon::JEDA } else { ikon::PUTAR }, 27.0), (Tombol::Next, ikon::NEXT, 23.0)].into_iter().enumerate() {
                let x = l + w / 2.0 + (i as f32 - 1.0) * 66.0;
                if o == Some(b) {
                    k.bulat(kotak(x - 26.0, y - 20.0, 52.0, 40.0), 20.0, asli(0.13 * a))
                }
                k.ikon(g, x, y, u, asli(if self.d.iklan > 0 { a * 0.35 } else { a }))
            }
        }
        let _ = k.selesai();
        atur_terang(tema);
    }
}
