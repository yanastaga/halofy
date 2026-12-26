// Hubungan dengan Windows di luar jendela: tombol di taskbar, ikon tray, ikut menyala bersama Windows, dan perintah dari terminal.
use crate::data::{catat, sistem};
use crate::jendela::{self, NAMA};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
#[cfg(feature = "uji")]
use std::sync::atomic::{AtomicU8, Ordering};
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// ---------- setelan Windows ----------
fn angka(k: PCWSTR, n: PCWSTR) -> Option<u32> {
    let (mut v, mut u) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, k, n, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut u)) }.is_ok().then_some(v)
}
const TEMA: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
/// Aplikasi memakai tema terang.
pub fn terang() -> bool {
    angka(TEMA, w!("AppsUseLightTheme")) == Some(1)
}
/// Efek animasi Windows dimatikan.
pub fn tenang() -> bool {
    let mut y = BOOL(1);
    let r = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut y as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    r.is_ok() && !y.as_bool()
}
/// Laptop tidak boleh tidur sendiri selama musiknya jalan. Layarnya tetap boleh mati.
pub fn terjaga(y: bool) {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(f: u32) -> u32;
    }
    thread_local!(static KINI: Cell<bool> = const { Cell::new(false) });
    if KINI.replace(y) != y {
        unsafe { SetThreadExecutionState(0x8000_0000 | y as u32) };
    }
}

// ---------- ikut menyala bersama Windows ----------
const MULAI: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const SETUJU: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
#[cfg(feature = "uji")]
static TIRUAN: AtomicU8 = AtomicU8::new(0);
/// 0 = tidak, 1 = dengan jendelanya, 2 = di tray saja. Dibaca langsung dari Windows, jadi kalau dimatikan di Task Manager di sini juga mati.
pub fn otomatis() -> usize {
    #[cfg(feature = "uji")]
    return TIRUAN.load(Ordering::Relaxed) as usize;
    #[cfg(not(feature = "uji"))]
    baca_otomatis(w!("Halofy"))
}
#[cfg(not(feature = "uji"))]
fn baca_otomatis(nama: PCWSTR) -> usize {
    unsafe {
        let (mut b, mut n) = ([0u16; 600], 1200u32);
        if RegGetValueW(HKEY_CURRENT_USER, MULAI, nama, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut _), Some(&mut n)).is_err() {
            return 0;
        }
        let (mut s, mut m) = ([0u8; 32], 32u32);
        if RegGetValueW(HKEY_CURRENT_USER, SETUJU, nama, RRF_RT_REG_BINARY, None, Some(s.as_mut_ptr() as *mut _), Some(&mut m)).is_ok() && s[0] & 1 == 1 {
            return 0;
        }
        1 + String::from_utf16_lossy(&b).contains("--di-tray") as usize
    }
}
/// Kalau dulu menyala otomatis dengan nama lama, sekarang juga.
pub fn warisi_otomatis() {
    #[cfg(not(feature = "uji"))]
    unsafe {
        let lama = w!("Halochord");
        let i = baca_otomatis(lama);
        if i > 0 && otomatis() == 0 && !atur_otomatis(i) {
            return;
        }
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, MULAI, lama);
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, SETUJU, lama);
    }
}
pub fn atur_otomatis(i: usize) -> bool {
    #[cfg(feature = "uji")]
    {
        let _ = (MULAI, SETUJU);
        println!("mulai otomatis {i}");
        TIRUAN.store(i as u8, Ordering::Relaxed);
        true
    }
    #[cfg(not(feature = "uji"))]
    unsafe {
        if i == 0 {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, MULAI, w!("Halofy"));
            return otomatis() == 0;
        }
        let Ok(e) = std::env::current_exe() else { return false };
        let b: Vec<u16> = format!("\"{}\"{}", e.display(), if i == 2 { " --di-tray" } else { "" }).encode_utf16().chain([0]).collect();
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, SETUJU, w!("Halofy"));
        RegSetKeyValueW(HKEY_CURRENT_USER, MULAI, w!("Halofy"), REG_SZ.0, Some(b.as_ptr() as *const _), b.len() as u32 * 2).is_ok()
    }
}

// ---------- tombol di gambar kecil taskbar ----------
thread_local! {
    static TB: RefCell<Option<ITaskbarList3>> = const { RefCell::new(None) };
    static LAMA: Cell<Option<(bool, bool)>> = const { Cell::new(None) };
    static IKON: RefCell<Option<[HICON; 4]>> = const { RefCell::new(None) };
    static BAKI: Cell<bool> = const { Cell::new(false) };
}
/// Gambar tombolnya dibuat sendiri: 0 mundur, 1 putar, 2 jeda, 3 maju.
fn ikon(i: usize, u: i32, putih: bool) -> Result<HICON> {
    let segi = |x: f32, y: f32, a: f32, b: f32| x >= a && x <= b && (y - 0.5).abs() <= 0.34 * (1.0 - (x - a) / (b - a));
    let di = |x: f32, y: f32| match i {
        0 => segi(1.0 - x, y, 0.2, 0.7) || (0.18..0.29).contains(&x) && (y - 0.5).abs() < 0.32,
        1 => segi(x, y, 0.24, 0.84),
        2 => (y - 0.5).abs() < 0.32 && ((0.24..0.42).contains(&x) || (0.58..0.76).contains(&x)),
        _ => segi(x, y, 0.2, 0.7) || (0.71..0.82).contains(&x) && (y - 0.5).abs() < 0.32,
    };
    let c = if putih { 255u32 } else { 24 };
    let b: Vec<u32> = (0..u * u).map(|p| {
        let n = (0..16).filter(|s| di(((p % u) as f32 + (s % 4) as f32 / 4.0 + 0.125) / u as f32, ((p / u) as f32 + (s / 4) as f32 / 4.0 + 0.125) / u as f32)).count() as u32;
        (n * 255 / 16) << 24 | c << 16 | c << 8 | c
    }).collect();
    unsafe {
        let warna = CreateBitmap(u, u, 1, 32, Some(b.as_ptr() as *const _));
        let topeng = CreateBitmap(u, u, 1, 1, None);
        let r = CreateIconIndirect(&ICONINFO { fIcon: BOOL(1), xHotspot: 0, yHotspot: 0, hbmMask: topeng, hbmColor: warna });
        let _ = DeleteObject(warna);
        let _ = DeleteObject(topeng);
        r
    }
}
fn tombol(main: bool, ada: bool) -> [THUMBBUTTON; 3] {
    let ik = IKON.with(|i| *i.borrow_mut().get_or_insert_with(|| {
        let (u, p) = (unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16), angka(TEMA, w!("SystemUsesLightTheme")) != Some(1));
        std::array::from_fn(|i| ikon(i, u, p).unwrap_or_default())
    }));
    [(0, "Previous", ik[0]), (1, if main { "Pause" } else { "Play" }, ik[1 + main as usize]), (2, "Next", ik[3])].map(|(i, n, h)| {
        let mut t = THUMBBUTTON { dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS, iId: i, iBitmap: 0, hIcon: h, szTip: [0; 260], dwFlags: if ada { THBF_ENABLED } else { THBF_DISABLED } };
        n.encode_utf16().enumerate().for_each(|(i, c)| t.szTip[i] = c);
        t
    })
}
/// Dipanggil waktu tombol taskbar jendelanya (kembali) dibuat.
pub fn pasang_tombol(h: HWND) {
    let r = (|| unsafe {
        let t: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        t.HrInit()?;
        t.ThumbBarAddButtons(h, &tombol(false, false))?;
        Ok::<_, windows::core::Error>(t)
    })();
    match r {
        Ok(t) => TB.with(|x| *x.borrow_mut() = Some(t)),
        Err(e) => catat(format!("tombol taskbar: {e}")),
    }
    LAMA.set(None)
}
pub fn segarkan_tombol(h: HWND, main: bool, ada: bool) {
    if TB.with(|t| t.borrow().is_none()) || LAMA.replace(Some((main, ada))) == Some((main, ada)) {
        return;
    }
    let _ = TB.with(|t| t.borrow().as_ref().map(|t| unsafe { t.ThumbBarUpdateButtons(h, &tombol(main, ada)) }));
}
/// Warna taskbar berubah: gambar tombolnya dibuat lagi.
pub fn ganti_warna() {
    for i in IKON.with(|i| i.borrow_mut().take()).into_iter().flatten() {
        let _ = unsafe { DestroyIcon(i) };
    }
    LAMA.set(None)
}

// ---------- tray ----------
pub const KLIK_BAKI: u32 = WM_APP + 6;
fn data_baki(h: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() }
}
pub fn baki(y: bool) {
    let Some(h) = jendela::utama() else { return };
    let mut d = data_baki(h);
    if !y {
        if BAKI.replace(false) {
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &d) };
        }
        return;
    }
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = KLIK_BAKI;
    NAMA.encode_utf16().enumerate().for_each(|(i, c)| d.szTip[i] = c);
    unsafe {
        let u = GetSystemMetrics(SM_CXSMICON);
        if let Ok(i) = GetModuleHandleW(None).and_then(|i| LoadImageW(HINSTANCE(i.0), PCWSTR(1 as *const u16), IMAGE_ICON, u, u, LR_SHARED)) {
            d.hIcon = HICON(i.0)
        }
        BAKI.set(Shell_NotifyIconW(if BAKI.get() { NIM_MODIFY } else { NIM_ADD }, &d).as_bool())
    }
}
/// Explorer dibuka ulang: ikonnya hilang, jadi dipasang lagi.
pub fn baki_lagi() {
    if BAKI.replace(false) {
        baki(true)
    }
}
pub fn ada_baki() -> bool {
    BAKI.get()
}
/// Menu klik kanan di tray. Hasilnya nomor pilihannya, 0 kalau dibatalkan.
pub fn menu_baki(h: HWND, main: bool, terlihat: bool) -> i32 {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        for (i, n) in [(1, if terlihat { "Hide Halofy" } else { "Show Halofy" }), (0, ""), (2, if main { "Pause" } else { "Play" }), (3, "Next"), (4, "Previous"), (0, ""), (5, "Quit")] {
            let _ = AppendMenuW(m, if i == 0 { MF_SEPARATOR } else { MF_STRING }, i, &HSTRING::from(n));
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(h); // supaya menunya tertutup kalau diklik di tempat lain
        let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, h, None);
        let _ = DestroyMenu(m);
        r.0
    }
}
/// Buka halaman setelan suara Windows.
pub fn setelan_suara() {
    unsafe { ShellExecuteW(None, w!("open"), w!("ms-settings:apps-volume"), None, None, SW_SHOWNORMAL) };
}
/// Buka alamat web di browser. Selain http dan https ditolak.
pub fn buka_web(u: &str) {
    if (u.starts_with("https://") || u.starts_with("http://")) && !u.contains(|c: char| c.is_control() || c.is_whitespace() || c == '"') {
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(u), None, None, SW_SHOWNORMAL) };
    }
}

// ---------- perintah dari terminal ----------
pub const TANDA: usize = 0x4841_4c4f;
pub fn berkas_jawab() -> PathBuf {
    sistem().join("jawab.txt")
}
/// `Halofy.exe next` dan sejenisnya: diteruskan ke Halofy yang sedang terbuka. None = bukan perintah, buka seperti biasa.
pub fn perintah(a: &[String]) -> Option<i32> {
    let satu = a.first()?;
    let tautan = crate::setara::tautan(satu);
    if satu.starts_with("--") && satu != "--help" {
        return None;
    }
    let h = jendela::cari_jendela();
    if tautan.is_some() && h.is_none() {
        return None; // dibuka dulu, lalu halamannya menyusul
    }
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    let tulis = |t: &str| {
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), "{t}");
    };
    if ["--help", "help"].contains(&satu.as_str()) {
        tulis(crate::setara::BANTUAN);
        return Some(0);
    }
    let Some(h) = h else {
        tulis("Halofy isn't running.");
        return Some(1);
    };
    let _ = std::fs::remove_file(berkas_jawab());
    let t = a.join("\n");
    let c = COPYDATASTRUCT { dwData: TANDA, cbData: t.len() as u32, lpData: t.as_ptr() as *mut _ };
    let mut r = 0usize;
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 4000, Some(&mut r))
    };
    // Baris pertama jawabannya kode: 1 = berhasil, 2 = ditolak dengan alasan.
    let mut jawab = None;
    for _ in 0..if r == 1 { 210 } else { 0 } {
        std::thread::sleep(std::time::Duration::from_millis(20));
        if let Ok(t) = std::fs::read_to_string(berkas_jawab()) {
            let _ = std::fs::remove_file(berkas_jawab());
            jawab = t.split_once('\n').map(|(k, t)| (k == "1", k == "2", t.to_string()));
            break;
        }
    }
    let (ok, tolak, t) = jawab.unwrap_or_default();
    if !t.is_empty() {
        tulis(&t)
    } else if !ok && !tolak {
        tulis("Halofy didn't answer.")
    }
    Some(if ok { 0 } else { 1 })
}
