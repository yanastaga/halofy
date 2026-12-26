// Jendela utama Halofy: garis judul buatan sendiri, layar penuh, putaran gambar, dan urusan proses Spotify di latar belakang.
use crate::app::App;
use crate::data::{catat, simpan, sistem};
use crate::kanvas::Kanvas;
use crate::luar;
use crate::pusat::Pusat;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{w, Result, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SHAppBarMessage, ABM_GETSTATE, ABS_AUTOHIDE, APPBARDATA, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const NAMA: &str = "Halofy";
const KELAS: PCWSTR = if cfg!(feature = "uji") { w!("HalofyUji") } else { w!("HalofyUtama") };
const TAMPIL: u32 = WM_APP + 1;
const WARNA: u32 = WM_APP + 2;
const BANGUN: u32 = WM_APP + 3;
const KABAR: u32 = WM_APP + 4;
const PENUH: u32 = WM_APP + 5;
const KELUAR: u32 = WM_APP + 7;
/// Baru menyala bersama Windows: tetap di tray sampai dipanggil.
pub static DI_TRAY: AtomicBool = AtomicBool::new(false);
/// Tautan yang diminta waktu Halofy belum terbuka.
pub static AWAL: OnceLock<String> = OnceLock::new();
static UTAMA: AtomicIsize = AtomicIsize::new(0);
/// Sudah ada pesan bangun yang belum dibaca, jadi tidak perlu dikirim lagi.
static MENUNGGU: AtomicBool = AtomicBool::new(false);
thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Letak jendela sebelum layar penuh.
    static LAMA: RefCell<Option<(WINDOWPLACEMENT, isize)>> = const { RefCell::new(None) };
    /// Kapan gambar berikutnya dibuat.
    static BERIKUT: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Gambar berikutnya cukup kotak lirik di panel kanan.
    static SEBAGIAN: Cell<bool> = const { Cell::new(false) };
    static TERAKHIR: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Bentuk jendela waktu pertama kali dimunculkan dari tray.
    static PERTAMA: Cell<Option<SHOW_WINDOW_CMD>> = const { Cell::new(None) };
}

pub fn utama() -> Option<HWND> {
    let h = UTAMA.load(Ordering::Relaxed);
    (h != 0).then_some(HWND(h as *mut c_void))
}
/// Jendela utama sedang dipakai (ada di depan dan tidak dikecilkan).
pub fn di_depan() -> bool {
    utama().is_some_and(|h| unsafe { GetForegroundWindow() == h && !IsIconic(h).as_bool() })
}
pub fn ada() -> bool {
    utama().is_some()
}
/// Jendela Halofy yang sedang terbuka, milik proses mana pun.
pub fn cari_jendela() -> Option<HWND> {
    unsafe { FindWindowW(KELAS, None) }.ok()
}
/// Pasang atau cabut ikon di tray.
pub fn baki(y: bool) {
    if let Some(h) = utama() {
        luar::baki(h, y)
    }
}
fn terlihat(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() }
}
/// Pesan dari Explorer: tombol taskbar baru dibuat, dan taskbar dibuka ulang.
fn pesan_taskbar() -> (u32, u32) {
    static P: OnceLock<(u32, u32)> = OnceLock::new();
    *P.get_or_init(|| unsafe { (RegisterWindowMessageW(w!("TaskbarButtonCreated")), RegisterWindowMessageW(w!("TaskbarCreated"))) })
}
fn suruh(m: u32, w: usize) {
    if let Some(h) = utama() {
        let _ = unsafe { PostMessageW(h, m, WPARAM(w), LPARAM(0)) };
    }
}
pub fn tampilkan() {
    suruh(TAMPIL, 0)
}
/// Warna garis tepi jendela mengikuti latar (0xRRGGBB).
pub fn warna(rgb: u32) {
    suruh(WARNA, rgb as usize)
}
/// Ada hasil tugas atau gambar baru: bangunkan jendelanya.
pub fn bangunkan() {
    if !MENUNGGU.swap(true, Ordering::AcqRel) {
        suruh(BANGUN, 0)
    }
}
/// Ada kabar baru dari Spotify.
pub fn kabar() {
    suruh(KABAR, 0)
}
pub fn minta_penuh(y: bool) {
    suruh(PENUH, y as usize)
}
pub fn siapkan() {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}
pub fn pesan(t: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(t), &HSTRING::from(NAMA), MB_OK | MB_ICONINFORMATION) };
}
/// Benar kalau belum ada Halofy lain. Kalau sudah ada, yang itu dimunculkan.
pub fn sendirian(diam: bool) -> bool {
    unsafe {
        // Kuncinya sengaja tidak pernah dilepas selama program jalan.
        let k = CreateMutexW(None, false, KELAS);
        if k.is_err() || GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        if diam {
            return false; // menyala bersama Windows padahal sudah terbuka: tidak usah diapa-apakan
        }
        for _ in 0..20 {
            if let Ok(h) = FindWindowW(KELAS, None) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(h, TAMPIL, WPARAM(0), LPARAM(0));
                break;
            }
            std::thread::sleep(Duration::from_millis(100))
        }
        false
    }
}
/// Tutup Halofy yang sedang terbuka secara baik-baik, paling lama 5 detik.
pub fn tutup_yang_terbuka() {
    unsafe {
        for i in 0..50 {
            let Ok(h) = FindWindowW(KELAS, None) else { return };
            // WM_CLOSE cuma menyembunyikan kalau Halofy disetel tinggal di tray; versi lama tidak kenal KELUAR.
            if i == 0 || i == 10 {
                let _ = PostMessageW(h, if i == 0 { KELUAR } else { WM_CLOSE }, WPARAM(0), LPARAM(0));
            }
            std::thread::sleep(Duration::from_millis(100))
        }
    }
}
/// Versi uji punya papan klip sendiri, supaya punya pengguna tidak tertimpa.
#[cfg(feature = "uji")]
static PAPAN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// Salin teks ke papan klip.
pub fn salin(t: &str) -> bool {
    #[cfg(feature = "uji")]
    if let Ok(mut p) = PAPAN.lock() {
        *p = t.into();
        return true;
    }
    let Some(h) = utama() else { return false };
    let b: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(h).is_err() {
            return false;
        }
        let ok = (|| {
            EmptyClipboard()?;
            let g = GlobalAlloc(GMEM_MOVEABLE, b.len() * 2)?;
            let p = GlobalLock(g) as *mut u16;
            if p.is_null() {
                return Err(windows::core::Error::from_win32());
            }
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            let _ = GlobalUnlock(g);
            SetClipboardData(13, HANDLE(g.0)).map(|_| ())
        })();
        let _ = CloseClipboard();
        ok.is_ok()
    }
}
pub fn tempel() -> String {
    #[cfg(feature = "uji")]
    if let Ok(p) = PAPAN.lock() {
        return p.clone();
    }
    let Some(h) = utama() else { return String::new() };
    unsafe {
        if OpenClipboard(h).is_err() {
            return String::new();
        }
        let t = GetClipboardData(13).ok().map(|g| HGLOBAL(g.0)).and_then(|g| {
            let p = GlobalLock(g) as *const u16;
            let t = (!p.is_null()).then(|| PCWSTR(p).to_string().unwrap_or_default());
            let _ = GlobalUnlock(g);
            t
        });
        let _ = CloseClipboard();
        t.unwrap_or_default()
    }
}

fn warnai(h: HWND, rgb: u32) {
    let c = COLORREF((rgb & 0xff) << 16 | (rgb & 0xff00) | (rgb >> 16 & 0xff));
    for a in [DWMWA_CAPTION_COLOR, DWMWA_BORDER_COLOR] {
        let _ = unsafe { DwmSetWindowAttribute(h, a, &c as *const _ as *const c_void, 4) };
    }
}
fn layar_penuh(h: HWND, nyala: bool) {
    unsafe {
        let lama = LAMA.with(|l| l.borrow_mut().take());
        match (nyala, lama) {
            (true, None) => {
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(h, &mut p);
                let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
                let g = GetWindowLongPtrW(h, GWL_STYLE);
                LAMA.with(|l| *l.borrow_mut() = Some((p, g)));
                SetWindowLongPtrW(h, GWL_STYLE, g & !(WS_CAPTION.0 as isize | WS_THICKFRAME.0 as isize));
                let r = i.rcMonitor;
                let _ = SetWindowPos(h, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_NOOWNERZORDER);
            }
            (false, Some((p, g))) => {
                SetWindowLongPtrW(h, GWL_STYLE, g);
                let _ = SetWindowPlacement(h, &p);
                let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER);
            }
            (_, l) => LAMA.with(|x| *x.borrow_mut() = l),
        }
    }
    dengan(|a| a.penuh = nyala);
    ukur(h)
}

/// Ukuran dan letak jendela terakhir, dipakai lagi waktu Halofy dibuka berikutnya.
fn letak() -> PathBuf {
    sistem().join("letak.txt")
}
fn simpan_letak(h: HWND) {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    match LAMA.with(|l| *l.borrow()) {
        Some((q, _)) => p = q,
        None if unsafe { GetWindowPlacement(h, &mut p) }.is_err() => return,
        None => {}
    }
    let (r, kecil) = (p.rcNormalPosition, p.showCmd == SW_SHOWMINIMIZED.0 as u32);
    let besar = p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || kecil && p.flags.contains(WPF_RESTORETOMAXIMIZED);
    let _ = simpan(&letak(), format!("{} {} {} {} {}", r.left, r.top, r.right, r.bottom, besar as u8));
}
fn pakai_letak(h: HWND) -> SHOW_WINDOW_CMD {
    if cfg!(feature = "uji") {
        return SW_SHOWNOACTIVATE;
    }
    let l: Vec<i32> = std::fs::read_to_string(letak()).unwrap_or_default().split_whitespace().filter_map(|x| x.parse().ok()).collect();
    let [a, b, c, d, besar] = l[..] else { return SW_SHOWMAXIMIZED };
    let r = RECT { left: a, top: b, right: c, bottom: d };
    // Layarnya bisa saja sudah dicabut.
    if c - a > 300 && d - b > 300 && !unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) }.is_invalid() {
        let p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, showCmd: SW_HIDE.0 as u32, rcNormalPosition: r, ..Default::default() };
        let _ = unsafe { SetWindowPlacement(h, &p) };
        if besar == 0 {
            return SW_SHOWNORMAL;
        }
    }
    SW_SHOWMAXIMIZED
}
/// Pilih satu gambar lewat jendela pilih berkas Windows. Dipanggil dari utas lain karena menunggu user.
pub fn pilih_gambar() -> Option<PathBuf> {
    #[cfg(feature = "uji")]
    if let Some(f) = std::env::var_os("HALO_UJI_GAMBAR") {
        return Some(f.into());
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        d.SetTitle(w!("Choose a photo")).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Images"), pszSpec: w!("*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.gif;*.heic") }]).ok()?;
        d.Show(utama()?).ok()?;
        let t = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let f = t.to_string().ok().map(PathBuf::from);
        windows::Win32::System::Com::CoTaskMemFree(Some(t.0 as *const c_void));
        f
    }
}
/// Tombol di garis judul.
pub fn tombol(t: &str) {
    let Some(h) = utama() else { return };
    unsafe {
        let _ = match t {
            "kecil" => PostMessageW(h, WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)),
            "keluar" => PostMessageW(h, KELUAR, WPARAM(0), LPARAM(0)),
            "besar" => PostMessageW(h, WM_SYSCOMMAND, WPARAM(if IsZoomed(h).as_bool() { SC_RESTORE } else { SC_MAXIMIZE } as usize), LPARAM(0)),
            _ => PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0)),
        };
    }
}

// ---------- gambar dan masukan ----------
/// Kerjakan sesuatu dengan aplikasinya. Pesan Windows yang datang di tengah pekerjaan lain dilewati.
fn dengan<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| {
        let mut a = a.try_borrow_mut().ok()?;
        let a = a.as_mut()?;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(a))).ok()
    })
}
/// Sama, lalu segera digambar ulang.
fn masukan(f: impl FnOnce(&mut App)) {
    dengan(f);
    segera()
}
fn segera() {
    SEBAGIAN.set(false);
    BERIKUT.set(Some(Instant::now()))
}
fn skala(h: HWND) -> f32 {
    unsafe { GetDpiForWindow(h).max(96) as f32 / 96.0 }
}
fn luas(h: HWND) -> (u32, u32) {
    let mut r = RECT::default();
    let _ = unsafe { GetClientRect(h, &mut r) };
    (r.right.max(1) as u32, r.bottom.max(1) as u32)
}
fn ukur(h: HWND) {
    let ((w, t), k) = (luas(h), skala(h));
    dengan(|a| {
        if (a.k.k - k).abs() > 0.01 {
            match Kanvas::baru(h, w, t, k, a.k.koleksi()) {
                Ok(b) => a.ganti_kanvas(b),
                Err(e) => catat(format!("kanvas: {e}")),
            }
        } else {
            a.k.ukuran(w, t)
        }
        (a.w, a.t) = (w as f32 / k, t as f32 / k);
        a.besar = unsafe { IsZoomed(h) }.as_bool()
    });
    lukis(h)
}
/// Seluruh jendela tertutup jendela lain, jadi tidak perlu digambar sering-sering.
fn tertutup(h: HWND) -> bool {
    let mut r = RECT::default();
    if unsafe { GetWindowRect(h, &mut r) }.is_err() {
        return false;
    }
    let (w, t) = (r.right - r.left, r.bottom - r.top);
    (0..25).all(|i| {
        let p = POINT { x: r.left + w * (2 * (i % 5) + 1) / 10, y: r.top + t * (2 * (i / 5) + 1) / 10 };
        unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONULL) }.is_invalid() || unsafe { WindowFromPoint(p) } != h
    })
}
fn lukis(h: HWND) {
    if !terlihat(h) {
        crate::suara::aktif_bar(false);
        return BERIKUT.set(None);
    }
    let mulai = Instant::now();
    TERAKHIR.set(Some(mulai));
    let sebagian = SEBAGIAN.replace(false);
    let r = dengan(|a| match if sebagian { a.gambar_sebagian() } else { a.gambar() } {
        Ok(gerak) => {
            let depan = di_depan() || cfg!(feature = "uji");
            // Beranda cukup 12 gambar per detik; lirik lebih halus; kalau tidak dilihat atau dijeda, lebih jarang lagi.
            let cuplik = a.mengisi || a.gerak_cuplik || !a.judul_jalan.is_empty();
            let nada = a.nada_bar() && depan;
            crate::suara::aktif_bar(nada);
            // Isi lainnya tetap 12 kali per detik; di antaranya hanya kotak lirik dan judulnya.
            SEBAGIAN.set(!gerak && !a.gerak_tinggi && (cuplik || nada) && depan && a.atas_kosong() && a.kapan_penuh.elapsed().as_millis() < 70);
            let n = if gerak { 8 } else if cuplik || a.gerak_tinggi { 16 } else if nada { 33 } else if !a.main { 160 } else if a.rumah { 83 } else { 33 };
            // Tepat waktu baris lirik di panel kanan berganti.
            let n = if n == 83 { a.lirik.berikut(a.posisi()).map_or(n, |t| (t.max(8.0) as u64).min(n)) } else { n };
            Some(if depan {
                n
            } else if tertutup(h) {
                1000
            } else {
                n.max(if a.rumah { 250 } else { 66 })
            })
        }
        Err(e) => {
            // Kartu grafis disetel ulang: kanvasnya dibuat lagi.
            catat(format!("gambar: {e}"));
            let ((w, t), k) = (luas(h), skala(h));
            match Kanvas::baru(h, w, t, k, a.k.koleksi()) {
                Ok(b) => a.ganti_kanvas(b),
                Err(e) => catat(format!("kanvas: {e}")),
            }
            Some(500)
        }
    });
    #[cfg(feature = "uji")]
    crate::data::irama(sebagian, mulai.elapsed());
    if let Some(n) = r.flatten() {
        BERIKUT.set(Some(mulai + Duration::from_millis(n)))
    }
}
/// Satu langkah putaran utama. Hasilnya berapa lama boleh tidur (milidetik).
fn langkah(h: HWND) -> u32 {
    MENUNGGU.store(false, Ordering::Release);
    if dengan(|a| a.urus()).unwrap_or(false) && BERIKUT.get().is_some() {
        segera()
    }
    let n = Instant::now();
    if BERIKUT.get().is_some_and(|b| b <= n) {
        lukis(h)
    }
    if let Some((main, ada, jaga)) = dengan(|a| (a.main, a.ada_lagu() && a.d.iklan == 0, a.main && a.ya("terjaga") && crate::soloist::di_sini())) {
        luar::segarkan_tombol(h, main, ada);
        luar::terjaga(jaga)
    }
    let n = Instant::now();
    let nanti = dengan(|a| a.nanti.iter().map(|x| x.0).min()).flatten();
    [BERIKUT.get(), nanti].into_iter().flatten().min().map_or(1000, |t| t.saturating_duration_since(n).as_millis().min(1000) as u32)
}

fn titik(h: HWND, l: LPARAM) -> (f32, f32) {
    let k = skala(h);
    ((l.0 as i16) as f32 / k, ((l.0 >> 16) as i16) as f32 / k)
}
fn tahan(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}

/// Munculkan jendelanya, dari taskbar maupun dari tray.
unsafe fn munculkan(h: HWND) {
    if let Some(c) = PERTAMA.take() {
        let _ = ShowWindow(h, c);
    } else if IsIconic(h).as_bool() {
        let _ = ShowWindow(h, SW_RESTORE);
    } else if !IsWindowVisible(h).as_bool() {
        let _ = ShowWindow(h, SW_SHOW);
    }
    if !SetForegroundWindow(h).as_bool() {
        // Windows kadang menahan jendela supaya tidak merebut layar: minimal terlihat paling atas.
        for z in [HWND_TOPMOST, HWND_NOTOPMOST] {
            let _ = SetWindowPos(h, z, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
    }
    segera()
}
fn sembunyikan(h: HWND) {
    if !cfg!(feature = "uji") {
        simpan_letak(h)
    }
    let _ = unsafe { ShowWindow(h, SW_HIDE) };
    BERIKUT.set(None)
}
/// Perintah dari `Halofy.exe next` dan sejenisnya. 1 = berhasil, 2 = ditolak dengan alasan.
unsafe fn dari_terminal(h: HWND, c: *const COPYDATASTRUCT) -> isize {
    if c.is_null() || (*c).dwData != luar::TANDA || (*c).lpData.is_null() || (*c).cbData > 4000 {
        return 0;
    }
    let t = String::from_utf8_lossy(std::slice::from_raw_parts((*c).lpData as *const u8, (*c).cbData as usize)).into_owned();
    let Some(r) = dengan(|a| a.perintah(&t)) else { return 0 };
    let (kode, t, muncul) = match r {
        Ok((t, muncul)) => (1, t, muncul),
        Err(e) => (2, e, false),
    };
    if !t.is_empty() {
        let _ = std::fs::write(luar::berkas_jawab(), t);
    }
    if muncul {
        let _ = PostMessageW(h, TAMPIL, WPARAM(0), LPARAM(0));
    }
    segera();
    kode
}

unsafe extern "system" fn proses(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == pesan_taskbar().0 && m != 0 {
        luar::pasang_tombol(h);
        return LRESULT(0);
    }
    if m == pesan_taskbar().1 && m != 0 {
        luar::baki_lagi(h);
        return LRESULT(0);
    }
    match m {
        WM_SIZE => {
            if w.0 as u32 == SIZE_MINIMIZED {
                BERIKUT.set(None)
            } else {
                ukur(h)
            }
        }
        // Garis judul bawaan Windows dihilangkan (digambar sendiri), tepi untuk mengubah ukuran tetap ada.
        WM_NCCALCSIZE if w.0 != 0 && LAMA.with(|l| l.borrow().is_none()) => {
            let r = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
            let atas = r.top;
            DefWindowProcW(h, m, w, l);
            r.top = atas;
            if IsZoomed(h).as_bool() {
                let k = GetDpiForWindow(h).max(96);
                r.top += GetSystemMetricsForDpi(SM_CYSIZEFRAME, k) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, k);
                // Taskbar yang sembunyi otomatis butuh sedikit celah di tepi bawah supaya masih bisa dimunculkan.
                let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
                if SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 & ABS_AUTOHIDE != 0 {
                    r.bottom -= 2
                }
            }
        }
        WM_NCHITTEST => {
            let r = DefWindowProcW(h, m, w, l);
            if r.0 != HTCLIENT as isize || LAMA.with(|l| l.borrow().is_some()) {
                return r;
            }
            let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
            let _ = ScreenToClient(h, &mut p);
            let k = skala(h);
            let (x, y) = (p.x as f32 / k, p.y as f32 / k);
            if y < 5.0 && !IsZoomed(h).as_bool() {
                return LRESULT(HTTOP as isize);
            }
            // Bagian atas yang kosong dipakai untuk memindahkan jendela.
            if dengan(|a| y < if a.rumah { 60.0 } else { 40.0 } && a.opsi.is_none() && a.dialog.is_none() && a.tarik.is_none() && !a.kena.iter().any(|e| e.q.isi(x, y))).unwrap_or(false) {
                return LRESULT(HTCAPTION as isize);
            }
            return r;
        }
        WM_ERASEBKGND if APP.with(|a| a.try_borrow().map_or(true, |a| a.is_some())) => return LRESULT(1),
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            let d = BeginPaint(h, &mut p);
            if APP.with(|a| a.try_borrow().map_or(true, |a| a.is_some())) {
                let _ = EndPaint(h, &p);
                segera()
            } else {
                // Layar pembuka: ikon di tengah.
                let ((lw, lt), u) = (luas(h), (96.0 * skala(h)) as i32);
                if let Ok(i) = GetModuleHandleW(None).and_then(|i| LoadImageW(HINSTANCE(i.0), PCWSTR(1 as *const u16), IMAGE_ICON, u, u, LR_SHARED)) {
                    let _ = DrawIconEx(d, (lw as i32 - u) / 2, (lt as i32 - u) / 2, HICON(i.0), u, u, 0, None, DI_NORMAL);
                }
                let _ = EndPaint(h, &p);
            }
        }
        // Selama jendela ditarik Windows memakai putarannya sendiri, jadi gambarnya dijalankan dari sini.
        WM_ENTERSIZEMOVE => drop(SetTimer(h, 1, 15, None)),
        WM_EXITSIZEMOVE => drop(KillTimer(h, 1)),
        WM_TIMER => {
            langkah(h);
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
            let (x, y) = titik(h, l);
            // Windows kadang mengirim gerakan kosong; bar lirik tidak boleh ikut muncul.
            if dengan(|a| (a.kursor.0 - x).abs() + (a.kursor.1 - y).abs() > 0.4).unwrap_or(false) {
                masukan(|a| a.gerak_kursor(x, y))
            }
        }
        // Waktu diuji, kursor laptop yang asli memang ada di tempat lain.
        WM_MOUSELEAVE if cfg!(feature = "uji") => {}
        WM_MOUSELEAVE => masukan(|a| {
            if a.tarik.is_none() && a.st.luncur.is_none() && a.seret.is_none() {
                a.kursor = (-1.0, -1.0)
            }
        }),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(h);
            let (x, y) = titik(h, l);
            masukan(|a| {
                (a.lkp.ctrl, a.lkp.shift) = (w.0 & 8 != 0, w.0 & 4 != 0);
                a.tekan_kiri(x, y, m == WM_LBUTTONDBLCLK)
            })
        }
        WM_LBUTTONUP => {
            let (x, y) = titik(h, l);
            masukan(|a| a.lepas_kiri(x, y));
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => drop(dengan(|a| a.batal_tekan())),
        WM_RBUTTONUP => {
            let (x, y) = titik(h, l);
            masukan(|a| a.tekan_kanan(x, y))
        }
        // Klik roda mouse: daftarnya meluncur mengikuti kursor.
        WM_MBUTTONDOWN => {
            let (x, y) = titik(h, l);
            masukan(|a| a.tekan_tengah(x, y))
        }
        WM_MBUTTONUP => masukan(|a| a.lepas_tengah()),
        // Tombol di gambar kecil taskbar.
        WM_COMMAND if w.0 >> 16 == 0x1800 => {
            if let Some(t) = luar::TOMBOL.get(w.0 & 0xffff) {
                masukan(|a| if *t == "toggle" { a.suruh(t) } else { a.ganti(t) })
            }
        }
        WM_COPYDATA => return LRESULT(dari_terminal(h, l.0 as *const COPYDATASTRUCT)),
        WM_SETTINGCHANGE => {
            luar::ganti_warna();
            masukan(|a| a.terapkan());
            return DefWindowProcW(h, m, w, l);
        }
        luar::KLIK_BAKI => match l.0 as u16 as u32 {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => munculkan(h),
            WM_RBUTTONUP => {
                let main = dengan(|a| a.main).unwrap_or(false);
                match luar::menu_baki(h, main, terlihat(h)) {
                    1 if terlihat(h) => sembunyikan(h),
                    1 => munculkan(h),
                    2 => masukan(|a| a.suruh("toggle")),
                    3 => masukan(|a| a.ganti("next")),
                    4 => masukan(|a| a.ganti("prev")),
                    5 => suruh(KELUAR, 0),
                    _ => {}
                }
            }
            _ => {}
        },
        // Tombol mundur dan maju di samping mouse.
        WM_XBUTTONUP => {
            let mundur = (w.0 >> 16) as u16 == 1;
            masukan(|a| {
                if mundur {
                    a.mundur_hal();
                } else {
                    a.maju_hal();
                }
            });
            return LRESULT(1);
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
            let _ = ScreenToClient(h, &mut p);
            let (k, d) = (skala(h), ((w.0 >> 16) as i16) as f32 / 120.0);
            let datar = m == WM_MOUSEHWHEEL || tahan(VK_SHIFT);
            masukan(|a| a.gulir(p.x as f32 / k, p.y as f32 / k, if m == WM_MOUSEHWHEEL { d } else { -d }, datar))
        }
        WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT => {
            let c = dengan(|a| a.rupa_kursor()).unwrap_or(1);
            SetCursor([None, Some(IDC_ARROW), Some(IDC_HAND), Some(IDC_IBEAM), Some(IDC_SIZENS)][c].and_then(|c| LoadCursorW(None, c).ok()).unwrap_or_default());
            return LRESULT(1);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let (c, s, alt) = (tahan(VK_CONTROL), tahan(VK_SHIFT), m == WM_SYSKEYDOWN);
            // Alat uji tidak bisa menahan tombol, jadi dikirim lewat kode tombolnya.
            #[cfg(feature = "uji")]
            let (c, s) = (c || w.0 >> 16 & 1 == 1, s || w.0 >> 17 & 1 == 1);
            let k = VIRTUAL_KEY(w.0 as u16);
            let mut pakai = false;
            masukan(|a| pakai = a.tombol_tekan(k, c, s, alt, l.0 >> 30 & 1 == 1));
            if alt && !pakai {
                return DefWindowProcW(h, m, w, l);
            }
        }
        WM_CHAR => masukan(|a| a.huruf(w.0 as u16)),
        WM_ACTIVATE => {
            if w.0 as u16 as u32 != WA_INACTIVE {
                masukan(|a| a.aktif())
            } else {
                dengan(|a| a.st.luncur = None);
            }
        }
        // Tombol X. Kalau disetel tinggal di tray, jendelanya cuma disembunyikan.
        WM_CLOSE if luar::ada_baki() => sembunyikan(h),
        WM_CLOSE | KELUAR => {
            luar::baki(h, false);
            luar::terjaga(false);
            if !cfg!(feature = "uji") {
                simpan_letak(h)
            }
            let _ = DestroyWindow(h);
        }
        // Windows dimatikan atau dimuat ulang: tidak ada WM_CLOSE, jadi letaknya disimpan di sini.
        WM_ENDSESSION if w.0 != 0 => {
            if !cfg!(feature = "uji") {
                simpan_letak(h)
            }
        }
        WM_GETMINMAXINFO => {
            let k = GetDpiForWindow(h).max(96) as i32;
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 780 * k / 96, y: 560 * k / 96 };
        }
        WM_DPICHANGED => {
            let r = *(l.0 as *const RECT);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            ukur(h)
        }
        TAMPIL => munculkan(h),
        WARNA => warnai(h, w.0 as u32),
        BANGUN => {}
        KABAR => {
            dengan(|a| a.kabar_spotify());
            if BERIKUT.get().is_some() {
                segera()
            }
        }
        PENUH => layar_penuh(h, w.0 != 0),
        WM_DESTROY => {
            UTAMA.store(0, Ordering::Relaxed);
            PostQuitMessage(0)
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

/// Buka jendela utama dan jalan terus sampai ditutup lewat tombol X.
pub fn jalankan(p: Arc<Pusat>) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let i = HINSTANCE(GetModuleHandleW(None)?.0);
        let ikon = LoadIconW(i, PCWSTR(1 as *const u16)).unwrap_or_default();
        let k = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(proses),
            hInstance: i,
            hIcon: ikon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: CreateSolidBrush(COLORREF(0x18_0c_12)),
            lpszClassName: KELAS,
            ..Default::default()
        };
        RegisterClassExW(&k);
        // Jendela uji ditaruh di luar layar supaya tidak mengganggu.
        let (x, gaya) = if cfg!(feature = "uji") { (-6000, WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) } else { (CW_USEDEFAULT, WINDOW_EX_STYLE(0)) };
        let h = CreateWindowExW(gaya, KELAS, &HSTRING::from(NAMA), WS_OVERLAPPEDWINDOW, x, if x < 0 { 0 } else { CW_USEDEFAULT }, 1360, 860, None, None, i, None)?;
        UTAMA.store(h.0 as isize, Ordering::Relaxed);
        // Jendela ini bukan layar penuh, jadi taskbar yang sembunyi otomatis tetap boleh muncul di atasnya.
        let _ = SetPropW(h, w!("NonRudeHWND"), HANDLE(1 as *mut c_void));
        let gelap = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &gelap as *const _ as *const c_void, 4);
        warnai(h, 0x12_0c_18);
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let c = pakai_letak(h);
        if DI_TRAY.load(Ordering::Relaxed) {
            PERTAMA.set(Some(c))
        } else {
            let _ = ShowWindow(h, c);
            let _ = UpdateWindow(h); // ikon pembuka langsung tampil
        }
        if !cfg!(feature = "uji") {
            if !DI_TRAY.load(Ordering::Relaxed) {
                let _ = SetForegroundWindow(h);
            }
            crate::hemat::pantau()
        }
        let ((lw, lt), s) = (luas(h), skala(h));
        let k = Kanvas::baru(h, lw, lt, s, None)?;
        let a = App::baru(p, k, lw as f32 / s, lt as f32 / s);
        APP.with(|x| *x.borrow_mut() = Some(a));
        ukur(h);
        let mut m = MSG::default();
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let t = langkah(h);
            MsgWaitForMultipleObjectsEx(None, t, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}

// ---------- Spotify ----------
fn proses_spotify() -> Vec<(u32, u32)> {
    let mut l = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return l };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(s, &mut e).is_ok();
        while ok {
            if PWSTR(e.szExeFile.as_mut_ptr()).to_string().is_ok_and(|n| n.eq_ignore_ascii_case("Spotify.exe")) {
                l.push((e.th32ProcessID, e.th32ParentProcessID))
            }
            ok = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    l
}
/// Nomor proses utama Spotify, kalau sedang terbuka.
pub fn spotify() -> Option<u32> {
    let l = proses_spotify();
    let semua: HashSet<u32> = l.iter().map(|x| x.0).collect();
    l.iter().find(|x| !semua.contains(&x.1)).map(|x| x.0)
}
/// Buka Spotify dalam keadaan dikecilkan. Kalau sudah terbuka, tidak disentuh.
pub fn nyalakan_spotify() {
    if spotify().is_some() {
        return;
    }
    if !cfg!(feature = "uji") {
        crate::hemat::setel()
    }
    buka_spotify(&["--minimized"]);
    std::thread::sleep(Duration::from_millis(500));
}
pub fn buka_spotify(a: &[&str]) {
    let f = [("LOCALAPPDATA", "Microsoft/WindowsApps/Spotify.exe"), ("APPDATA", "Spotify/Spotify.exe")]
        .iter()
        .filter_map(|(v, f)| std::env::var_os(v).map(|d| PathBuf::from(d).join(f)))
        .find(|f| f.symlink_metadata().is_ok());
    let Some(f) = f else { return catat("Spotify tidak ditemukan") };
    if let Err(e) = Command::new(f).args(a).spawn() {
        catat(format!("Spotify gagal dibuka: {e}"))
    }
}
pub fn semua_spotify() -> Vec<u32> {
    proses_spotify().iter().map(|x| x.0).collect()
}
