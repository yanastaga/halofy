// Urusan jendela yang cuma ada di Windows: pesan dari taskbar dan tray, papan klip, pilih berkas, dan proses Spotify di latar belakang.
use crate::data::{catat, kunci, simpan};
use crate::jendela::{kirim, Pesan, NAMA};
use crate::luar;
use std::collections::HashSet;
use std::ffi::c_void;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Nama kelas jendelanya. Tidak boleh berubah: dipakai Halofy lain untuk mengenali yang sedang terbuka.
pub const NAMA_KELAS: &str = if cfg!(feature = "uji") { "HalofyUji" } else { "HalofyUtama" };
const KELAS: PCWSTR = if cfg!(feature = "uji") { w!("HalofyUji") } else { w!("HalofyUtama") };
const TAMPIL: u32 = WM_APP + 1;
const KELUAR: u32 = WM_APP + 7;
static UTAMA: AtomicIsize = AtomicIsize::new(0);
/// Letak jendela terakhir, untuk disimpan kalau Windows tiba-tiba dimatikan.
pub static LETAK: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);

pub fn utama() -> Option<HWND> {
    let h = UTAMA.load(Ordering::Relaxed);
    (h != 0).then_some(HWND(h as *mut c_void))
}
/// Jendela Halofy yang sedang terbuka, milik proses mana pun.
pub fn cari_jendela() -> Option<HWND> {
    unsafe { FindWindowW(KELAS, None) }.ok()
}
/// Pesan dari Explorer: tombol taskbar baru dibuat, dan taskbar dibuka ulang.
fn pesan_taskbar() -> (u32, u32) {
    static P: OnceLock<(u32, u32)> = OnceLock::new();
    *P.get_or_init(|| unsafe { (RegisterWindowMessageW(w!("TaskbarButtonCreated")), RegisterWindowMessageW(w!("TaskbarCreated"))) })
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

/// Pilih satu gambar lewat jendela pilih berkas Windows. Dipanggil dari utas lain karena menunggu user.
pub fn berkas_gambar() -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        d.SetTitle(w!("Choose a photo")).ok()?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Images"), pszSpec: w!("*.jpg;*.jpeg;*.png;*.webp;*.bmp;*.gif") }]).ok()?;
        d.Show(utama()?).ok()?;
        let t = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let f = t.to_string().ok().map(PathBuf::from);
        windows::Win32::System::Com::CoTaskMemFree(Some(t.0 as *const c_void));
        f
    }
}

/// Warna garis tepi jendela mengikuti latar (0xRRGGBB).
pub fn warna(rgb: u32) {
    let Some(h) = utama() else { return };
    let c = COLORREF((rgb & 0xff) << 16 | (rgb & 0xff00) | (rgb >> 16 & 0xff));
    for a in [DWMWA_CAPTION_COLOR, DWMWA_BORDER_COLOR] {
        let _ = unsafe { DwmSetWindowAttribute(h, a, &c as *const _ as *const c_void, 4) };
    }
}
/// Titipkan pesan khas Windows di jendela yang baru dibuat.
pub fn titip(h: isize) {
    UTAMA.store(h, Ordering::Relaxed);
    let h = HWND(h as *mut c_void);
    unsafe {
        let _ = SetWindowSubclass(h, Some(proses), 1, 0);
        // Jendela ini bukan layar penuh, jadi taskbar yang sembunyi otomatis tetap boleh muncul di atasnya.
        let _ = SetPropW(h, w!("NonRudeHWND"), HANDLE(1 as *mut c_void));
        let gelap = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &gelap as *const _ as *const c_void, 4);
        // Ikon besar dan kecilnya dari dalam program, jadi tajam di semua ukuran.
        if let Ok(i) = GetModuleHandleW(None) {
            for (jenis, u) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
                let u = GetSystemMetrics(u);
                if let Ok(g) = LoadImageW(HINSTANCE(i.0), PCWSTR(1 as *const u16), IMAGE_ICON, u, u, LR_SHARED) {
                    SendMessageW(h, WM_SETICON, WPARAM(jenis as usize), LPARAM(g.0 as isize));
                }
            }
        }
    }
    warna(0x12_0c_18)
}
pub fn lepas() {
    UTAMA.store(0, Ordering::Relaxed)
}
/// Munculkan paling atas walau Windows menahan jendelanya supaya tidak merebut layar.
pub fn ke_depan() {
    let Some(h) = utama() else { return };
    unsafe {
        if !SetForegroundWindow(h).as_bool() {
            for z in [HWND_TOPMOST, HWND_NOTOPMOST] {
                let _ = SetWindowPos(h, z, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            }
        }
    }
}
/// Perintah dari `Halofy.exe next` dan sejenisnya. Jawabannya ditulis ke berkas sesudah dikerjakan jendela utama.
unsafe fn dari_terminal(c: *const COPYDATASTRUCT) -> isize {
    if c.is_null() || (*c).dwData != luar::TANDA || (*c).lpData.is_null() || (*c).cbData > 4000 {
        return 0;
    }
    let t = String::from_utf8_lossy(std::slice::from_raw_parts((*c).lpData as *const u8, (*c).cbData as usize)).into_owned();
    let (tx, rx) = std::sync::mpsc::channel();
    kirim(Pesan::Perintah(t, tx));
    std::thread::spawn(move || {
        if let Ok((kode, t)) = rx.recv_timeout(Duration::from_secs(4)) {
            let _ = simpan(&luar::berkas_jawab(), format!("{kode}\n{t}"));
        }
    });
    1
}
unsafe extern "system" fn proses(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    static TERLIHAT: AtomicBool = AtomicBool::new(true);
    if m == pesan_taskbar().0 && m != 0 {
        luar::pasang_tombol(h);
        return LRESULT(0);
    }
    if m == pesan_taskbar().1 && m != 0 {
        luar::baki_lagi();
        return LRESULT(0);
    }
    match m {
        // Taskbar yang sembunyi otomatis butuh sedikit celah di tepi bawah supaya masih bisa dimunculkan.
        WM_NCCALCSIZE if w.0 != 0 && IsZoomed(h).as_bool() => {
            let r = DefSubclassProc(h, m, w, l);
            let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
            if SHAppBarMessage(ABM_GETSTATE, &mut d) as u32 & ABS_AUTOHIDE != 0 {
                (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0].bottom -= 2
            }
            return r;
        }
        // Selama jendela ditarik Windows memakai putarannya sendiri, jadi gambarnya dijalankan dari sini.
        WM_ENTERSIZEMOVE => drop(SetTimer(h, 1, 15, None)),
        WM_EXITSIZEMOVE => drop(KillTimer(h, 1)),
        WM_TIMER if w.0 == 1 => {
            kirim(Pesan::Detak);
            return LRESULT(0);
        }
        // Tombol di gambar kecil taskbar.
        WM_COMMAND if w.0 >> 16 == 0x1800 => {
            kirim(Pesan::Menu([4, 2, 3].get(w.0 & 0xffff).copied().unwrap_or(0)));
            return LRESULT(0);
        }
        WM_COPYDATA => return LRESULT(dari_terminal(l.0 as *const COPYDATASTRUCT)),
        WM_SETTINGCHANGE => {
            luar::ganti_warna();
            kirim(Pesan::Tema)
        }
        luar::KLIK_BAKI => {
            // Klik di tray membuat jendelanya tidak lagi di depan, jadi keadaannya dilihat di sini.
            TERLIHAT.store(IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool(), Ordering::Relaxed);
            match l.0 as u16 as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => kirim(Pesan::Tampil),
                WM_RBUTTONUP => {
                    let y = TERLIHAT.load(Ordering::Relaxed);
                    match luar::menu_baki(h, crate::soloist::keadaan().main, y) {
                        1 if !y => kirim(Pesan::Tampil),
                        n @ 1..=5 => kirim(Pesan::Menu(n as u8)),
                        _ => {}
                    }
                }
                _ => {}
            }
            return LRESULT(0);
        }
        TAMPIL => {
            kirim(Pesan::Tampil);
            return LRESULT(0);
        }
        KELUAR => {
            kirim(Pesan::Menu(5));
            return LRESULT(0);
        }
        // Windows dimatikan atau dimuat ulang: programnya tidak sempat ditutup baik-baik, jadi letaknya disimpan di sini.
        WM_ENDSESSION if w.0 != 0 && !cfg!(feature = "uji") => {
            if let Some((f, t)) = kunci(&LETAK).as_ref() {
                let _ = simpan(f, t);
            }
        }
        _ => {}
    }
    DefSubclassProc(h, m, w, l)
}
/// Ada game, video, atau presentasi yang memenuhi layar.
pub fn layar_penuh() -> bool {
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
