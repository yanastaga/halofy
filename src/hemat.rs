// Spotify sebagai mesin suara di belakang layar: jendelanya disembunyikan, akselerasi grafisnya dimatikan.
// Lagunya tetap diputar Spotify. Semuanya bisa dimatikan lewat menu profil.
use crate::data::{catat, sistem};
use crate::jendela;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::time::Duration;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

static NYALA: AtomicBool = AtomicBool::new(true);
/// Jendela Spotify yang sedang disembunyikan program ini.
static SEMBUNYI: AtomicIsize = AtomicIsize::new(0);
const SETELAN: [(&str, &str); 2] = [("ui.hardware_acceleration", "false"), ("ui.minimize_to_tray", "true")];

pub fn nyala() -> bool {
    NYALA.load(Relaxed)
}
/// Dibaca sekali waktu program dibuka.
pub fn siapkan() {
    let s = std::fs::read_to_string(sistem().join("setelan.json")).unwrap_or_default();
    NYALA.store(serde_json::from_str::<serde_json::Value>(&s).map_or(true, |v| v["hemat"] != false), Relaxed)
}

// ---------- setelan Spotify ----------
/// Isi baru berkas setelan. Baris lain, termasuk urutan dan isinya, tidak disentuh.
fn ganti(b: &[u8], nyala: bool) -> Vec<u8> {
    let mut o = vec![];
    for l in b.split_inclusive(|c| *c == b'\n') {
        let milik = |x: &(&str, &str)| {
            let k = format!("{}=", x.0);
            // Saat dimatikan hanya nilai yang dipasang program ini yang dibuang.
            l.starts_with(k.as_bytes()) && (nyala || l[k.len()..].trim_ascii() == x.1.as_bytes())
        };
        if !SETELAN.iter().any(milik) {
            o.extend_from_slice(l)
        }
    }
    if nyala {
        if !o.is_empty() && !o.ends_with(b"\n") {
            o.push(b'\n')
        }
        for (k, v) in SETELAN {
            o.extend_from_slice(format!("{k}={v}\n").as_bytes())
        }
    }
    o
}
fn sama(a: &[u8], b: &[u8]) -> bool {
    let u = |x: &[u8]| {
        let mut l: Vec<Vec<u8>> = x.split(|c| *c == b'\n').map(|l| l.trim_ascii().to_vec()).filter(|l| !l.is_empty()).collect();
        l.sort();
        l
    };
    u(a) == u(b)
}
fn tulis(f: &Path) -> std::io::Result<()> {
    let b = std::fs::read(f)?;
    let n = ganti(&b, nyala());
    if sama(&b, &n) {
        return Ok(());
    }
    // Ditulis ke berkas sementara dulu, jadi setelan aslinya tidak pernah setengah jadi.
    let s = f.with_extension("halochord");
    std::fs::write(&s, n)?;
    std::fs::rename(&s, f).inspect_err(|_| drop(std::fs::remove_file(&s)))
}
/// Spotify menimpa setelannya waktu ditutup, jadi ini hanya boleh dipanggil selama Spotify tidak jalan.
pub fn setel() {
    for (v, f) in [("LOCALAPPDATA", "Packages/SpotifyAB.SpotifyMusic_zpdnekdrzrea0/LocalState/Spotify/prefs"), ("APPDATA", "Spotify/prefs")] {
        let Some(f) = std::env::var_os(v).map(|d| PathBuf::from(d).join(f)).filter(|f| f.is_file()) else { continue };
        if let Err(e) = tulis(&f) {
            catat(format!("setelan Spotify: {e}"))
        }
    }
}

// ---------- jendela Spotify ----------
fn kelas(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
fn milik_spotify(h: HWND, p: &[u32]) -> bool {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut id)) };
    p.contains(&id) && kelas(h) == "Chrome_WidgetWin_1" && unsafe { GetWindowTextLengthW(h) } > 0 && unsafe { GetWindow(h, GW_OWNER) }.map_or(true, |o| o.is_invalid())
}
unsafe extern "system" fn tampung(h: HWND, l: LPARAM) -> BOOL {
    (*(l.0 as *mut Vec<HWND>)).push(h);
    BOOL(1)
}
fn cari() -> Vec<HWND> {
    let p = jendela::semua_spotify();
    let mut l: Vec<HWND> = vec![];
    if !p.is_empty() {
        let _ = unsafe { EnumWindows(Some(tampung), LPARAM(&mut l as *mut _ as isize)) };
    }
    l.retain(|h| milik_spotify(*h, &p));
    l
}
/// Sembunyikan jendela Spotify yang sedang dikecilkan. Yang sedang dibuka user tidak diganggu.
fn rapikan() -> bool {
    let mut ada = false;
    for h in cari() {
        unsafe {
            if nyala() && !crate::soloist::nyala() && IsWindowVisible(h).as_bool() && IsIconic(h).as_bool() {
                let _ = ShowWindowAsync(h, SW_HIDE);
                SEMBUNYI.store(h.0 as isize, Relaxed);
                ada = true
            }
        }
    }
    ada
}
fn tersembunyi() -> Option<HWND> {
    let h = HWND(SEMBUNYI.load(Relaxed) as *mut _);
    (!h.is_invalid() && unsafe { IsWindow(h) }.as_bool() && !unsafe { IsWindowVisible(h) }.as_bool() && milik_spotify(h, &jendela::semua_spotify())).then_some(h)
}
/// Munculkan jendela Spotify, atau buka kalau belum jalan.
pub fn tampilkan() {
    match tersembunyi().or_else(|| cari().into_iter().find(|h| unsafe { IsWindowVisible(*h) }.as_bool())) {
        Some(h) => unsafe {
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                let _ = ShowWindowAsync(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        },
        None => jendela::buka_spotify(&[]),
    }
}
/// Halochord ditutup: tombol Spotify dikembalikan ke taskbar supaya tetap bisa dibuka.
pub fn kembalikan() {
    if let Some(h) = tersembunyi() {
        let _ = unsafe { ShowWindow(h, SW_SHOWMINNOACTIVE) };
    }
    SEMBUNYI.store(0, Relaxed)
}
pub fn atur(y: bool) {
    NYALA.store(y, Relaxed);
    if y {
        std::thread::spawn(rapikan);
    } else {
        kembalikan()
    }
}
/// Nyalakan aplikasi Spotify di belakang layar.
pub fn buka() {
    std::thread::spawn(|| {
        jendela::nyalakan_spotify();
        if !cfg!(feature = "uji") {
            tunggu()
        }
    });
}
/// Spotify baru dinyalakan: tunggu jendelanya muncul dalam keadaan kecil, lalu sembunyikan.
fn tunggu() {
    for _ in 0..50 {
        if rapikan() {
            return;
        }
        std::thread::sleep(Duration::from_millis(500))
    }
}
unsafe extern "system" fn dikecilkan(_: HWINEVENTHOOK, _: u32, h: HWND, o: i32, _: i32, _: u32, _: u32) {
    if o == 0 && nyala() && kelas(h) == "Chrome_WidgetWin_1" {
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(350)); // biar gerakan mengecilnya selesai
            rapikan()
        });
    }
}
/// Dipanggil dari utas jendela: Windows memberi tahu tiap ada jendela yang dikecilkan, jadi tidak perlu memeriksa terus.
pub fn pantau() {
    unsafe { SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZESTART, None, Some(dikecilkan), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
}

#[cfg(test)]
mod tes {
    use super::*;
    #[test]
    fn baris_lain_utuh() {
        let a = b"app.x=\"1\"\r\nui.hardware_acceleration=true\nautologin=\xff\xfe\nz=2";
        let b = ganti(a, true);
        assert_eq!(b, b"app.x=\"1\"\r\nautologin=\xff\xfe\nz=2\nui.hardware_acceleration=false\nui.minimize_to_tray=true\n");
        assert!(sama(&ganti(&b, true), &b));
        assert_eq!(ganti(&b, false), b"app.x=\"1\"\r\nautologin=\xff\xfe\nz=2\n");
        assert_eq!(ganti(a, false), a);
    }
}
