// Hubungan dengan Mac dan Linux di luar jendela: tema, ikon tray, ikut menyala, dan perintah dari terminal.
use crate::data::{kunci, sistem};
#[cfg(unix)]
use crate::jendela::{self, Pesan};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Instant;

/// Keluaran satu perintah singkat; kosong kalau gagal.
fn tanya(f: &str, a: &[&str]) -> String {
    Command::new(f).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map_or(String::new(), |o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}
/// Jalankan tanpa menunggu. Benar kalau programnya ada.
fn jalan(f: &str, a: &[&str]) -> bool {
    match Command::new(f).args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(mut p) => {
            std::thread::spawn(move || p.wait());
            true
        }
        Err(_) => false,
    }
}
#[cfg(target_os = "linux")]
pub fn rumah_data() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| std::env::home_dir().unwrap_or_default().join(".local/share"))
}

// ---------- setelan sistem ----------
/// (tema terang, animasi dikurangi). Diingat sebentar, karena bertanya berarti menjalankan program lain.
fn setelan() -> (bool, bool) {
    static INGAT: Mutex<Option<(Instant, (bool, bool))>> = Mutex::new(None);
    let mut g = kunci(&INGAT);
    if let Some((t, v)) = *g {
        if t.elapsed().as_secs() < 20 {
            return v;
        }
    }
    let v = if cfg!(target_os = "macos") {
        (tanya("defaults", &["read", "-g", "AppleInterfaceStyle"]) != "Dark", tanya("defaults", &["read", "com.apple.universalaccess", "reduceMotion"]) == "1")
    } else if cfg!(target_os = "linux") {
        let g = |k: &str| tanya("gsettings", &["get", "org.gnome.desktop.interface", k]);
        let c = g("color-scheme");
        (!c.is_empty() && !c.contains("dark"), g("enable-animations") == "false")
    } else {
        (false, false)
    };
    *g = Some((Instant::now(), v));
    v
}
pub fn terang() -> bool {
    setelan().0
}
pub fn tenang() -> bool {
    setelan().1
}
/// Komputer tidak boleh tidur sendiri selama musiknya jalan. Layarnya tetap boleh mati.
pub fn terjaga(y: bool) {
    static P: Mutex<Option<Child>> = Mutex::new(None);
    let mut g = kunci(&P);
    if y == g.is_some() {
        return;
    }
    if let Some(mut p) = g.take() {
        let _ = p.kill();
        let _ = p.wait();
        return;
    }
    // Dua-duanya berhenti sendiri kalau Halofy hilang.
    let mut c = if cfg!(target_os = "macos") {
        let mut c = Command::new("caffeinate");
        c.args(["-i", "-w"]).arg(std::process::id().to_string());
        c
    } else if cfg!(target_os = "linux") {
        let mut c = Command::new("systemd-inhibit");
        c.args(["--what=sleep", "--who=Halofy", "--why=Music is playing", "--mode=block", "cat"]);
        c
    } else {
        return;
    };
    *g = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
}

// ---------- ikut menyala ----------
#[cfg(target_os = "linux")]
fn berkas_mulai() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| std::env::home_dir().unwrap_or_default().join(".config")).join("autostart/halofy.desktop")
}
#[cfg(target_os = "macos")]
fn berkas_mulai() -> PathBuf {
    std::env::home_dir().unwrap_or_default().join("Library/LaunchAgents/io.github.yanastaga.halofy.plist")
}
#[cfg(windows)]
fn berkas_mulai() -> PathBuf {
    sistem().join("mulai-uji.txt")
}
/// Alamat Halofy sendiri. Di dalam AppImage, yang dipakai berkas AppImage-nya.
fn program() -> PathBuf {
    std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok()).unwrap_or_default()
}
/// Isi berkas .desktop di Linux.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn lembar_menu(tambahan: &str) -> String {
    let p = program().display().to_string().replace('\\', "\\\\").replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$").replace('%', "%%");
    format!("[Desktop Entry]\nType=Application\nName=Halofy\nComment=A glass music player for Spotify Premium\nExec=\"{p}\"{tambahan}\nIcon=halofy\nTerminal=false\nCategories=AudioVideo;Audio;Player;\nStartupWMClass=halofy\n")
}
/// 0 = tidak, 1 = dengan jendelanya, 2 = di tray saja.
pub fn otomatis() -> usize {
    std::fs::read_to_string(berkas_mulai()).map_or(0, |t| 1 + t.contains("--di-tray") as usize)
}
pub fn atur_otomatis(i: usize) -> bool {
    let f = berkas_mulai();
    if i == 0 {
        let _ = std::fs::remove_file(&f);
        return !f.exists();
    }
    let isi = if cfg!(target_os = "macos") {
        let p = program().display().to_string().replace('&', "&amp;").replace('<', "&lt;");
        let t = if i == 2 { "<string>--di-tray</string>" } else { "" };
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>io.github.yanastaga.halofy</string><key>ProgramArguments</key><array><string>{p}</string>{t}</array><key>RunAtLoad</key><true/></dict></plist>\n")
    } else {
        lembar_menu(if i == 2 { " --di-tray" } else { "" })
    };
    f.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&f, isi)).is_ok()
}

// ---------- tray ----------
/// Yang bisa dipilih di menu tray.
#[cfg_attr(windows, allow(dead_code))]
pub const MENU: [(u8, &str); 5] = [(1, "Show or hide Halofy"), (2, "Play or pause"), (3, "Next"), (4, "Previous"), (5, "Quit")];
#[cfg(target_os = "linux")]
mod tray {
    use super::*;
    use ksni::blocking::{Handle, TrayMethods};
    use ksni::menu::{MenuItem, StandardItem};
    pub static BAKI: Mutex<Option<Handle<Baki>>> = Mutex::new(None);
    pub struct Baki;
    impl ksni::Tray for Baki {
        fn id(&self) -> String {
            "halofy".into()
        }
        fn title(&self) -> String {
            jendela::NAMA.into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            // Urutannya ARGB, warnanya tidak dikalikan kepekatan.
            let Ok(g) = image::load_from_memory(include_bytes!("../../ikon.png")) else { return vec![] };
            [22, 48].map(|u| {
                let g = g.resize_exact(u, u, image::imageops::FilterType::Triangle).into_rgba8();
                ksni::Icon { width: u as i32, height: u as i32, data: g.pixels().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect() }
            })
            .into()
        }
        fn activate(&mut self, _: i32, _: i32) {
            jendela::kirim(Pesan::Tampil)
        }
        fn menu(&self) -> Vec<MenuItem<Self>> {
            MENU.iter().map(|(i, n)| StandardItem { label: n.to_string(), activate: Box::new(|_| jendela::kirim(Pesan::Menu(*i))), ..Default::default() }.into()).collect()
        }
    }
    pub fn pasang(y: bool) {
        // Bertanya ke desktop bisa lama, jadi tidak di utas jendela.
        std::thread::spawn(move || {
            let mut g = kunci(&BAKI);
            if !y {
                if let Some(h) = g.take() {
                    h.shutdown().wait()
                }
            } else if g.is_none() {
                // Gagal berarti desktopnya tidak punya tempat ikon (GNOME tanpa ekstensi): tombol X tetap menutup Halofy.
                match Baki.spawn() {
                    Ok(h) => *g = Some(h),
                    Err(e) => crate::data::catat(format!("tray: {e}")),
                }
            }
        });
    }
    pub fn ada() -> bool {
        BAKI.try_lock().is_ok_and(|g| g.is_some())
    }
}
#[cfg(target_os = "macos")]
mod tray {
    use super::*;
    use std::cell::RefCell;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
    thread_local!(static BAKI: RefCell<Option<TrayIcon>> = const { RefCell::new(None) });
    /// Harus dari utas utama.
    pub fn pasang(y: bool) {
        BAKI.with(|b| {
            let mut b = b.borrow_mut();
            if y == b.is_some() {
                return;
            }
            *b = y.then(|| {
                MenuEvent::set_event_handler(Some(|e: MenuEvent| {
                    if let Ok(i) = e.id.0.parse() {
                        jendela::kirim(Pesan::Menu(i))
                    }
                }));
                let m = Menu::new();
                for (i, n) in MENU {
                    let _ = m.append(&MenuItem::with_id(i.to_string(), n, true, None));
                }
                let g = image::load_from_memory(include_bytes!("../../ikon.png")).ok()?.resize_exact(44, 44, image::imageops::FilterType::Triangle).into_rgba8();
                TrayIconBuilder::new().with_icon(Icon::from_rgba(g.into_raw(), 44, 44).ok()?).with_tooltip(jendela::NAMA).with_menu(Box::new(m)).build().ok()
            })
            .flatten()
        })
    }
    pub fn ada() -> bool {
        BAKI.with(|b| b.borrow().is_some())
    }
}
#[cfg(windows)]
mod tray {
    pub fn pasang(_: bool) {}
    pub fn ada() -> bool {
        false
    }
}
pub fn baki(y: bool) {
    if !cfg!(feature = "uji") {
        tray::pasang(y)
    }
}
pub fn ada_baki() -> bool {
    tray::ada()
}

// ---------- membuka program lain ----------
/// Buka halaman setelan suara.
pub fn setelan_suara() {
    if cfg!(target_os = "macos") {
        jalan("open", &["x-apple.systempreferences:com.apple.Sound-Settings.extension"]);
        return;
    }
    let ada = [("pavucontrol", &[][..]), ("pavucontrol-qt", &[]), ("gnome-control-center", &["sound"]), ("systemsettings", &["kcm_pulseaudio"]), ("cinnamon-settings", &["sound"])].iter().any(|(f, a)| jalan(f, a));
    if !ada {
        crate::data::catat("setelan suara tidak ditemukan")
    }
}
/// Buka aplikasi yang mengurus alamat ini. Benar kalau ada.
pub fn buka_aplikasi(u: &str) -> bool {
    let f = if cfg!(target_os = "macos") { "open" } else if cfg!(target_os = "linux") { "xdg-open" } else { return false };
    Command::new(f).arg(u).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}
/// Buka alamat web di browser. Selain http dan https ditolak.
pub fn buka_web(u: &str) {
    if (u.starts_with("https://") || u.starts_with("http://")) && !u.contains(|c: char| c.is_control() || c.is_whitespace() || c == '"') {
        let _ = if cfg!(target_os = "macos") { jalan("open", &[u]) } else if cfg!(windows) { jalan("rundll32", &["url.dll,FileProtocolHandler", u]) } else { jalan("xdg-open", &[u]) };
    }
}
/// Kabar penting sewaktu jendelanya belum atau tidak bisa dibuka.
pub fn pesan(t: &str) {
    eprintln!("{t}");
    if cfg!(target_os = "macos") {
        // Teksnya dikirim sebagai argumen, bukan disisipkan ke naskahnya.
        tanya("osascript", &["-e", "on run a", "-e", "display alert \"Halofy\" message (item 1 of a)", "-e", "end run", t]);
    } else if cfg!(target_os = "linux") && !Command::new("zenity").args(["--info", "--title=Halofy", "--no-markup", "--text", t]).status().is_ok_and(|s| s.success()) {
        jalan("notify-send", &["Halofy", t]);
    }
}
pub fn pilih_gambar() -> Option<PathBuf> {
    let t = if cfg!(target_os = "macos") {
        tanya("osascript", &["-e", "POSIX path of (choose file with prompt \"Choose a photo\" of type {\"public.image\"})"])
    } else {
        let t = tanya("zenity", &["--file-selection", "--title=Choose a photo", "--file-filter=Images | *.jpg *.jpeg *.png *.webp *.bmp *.gif"]);
        if t.is_empty() && !Command::new("zenity").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
            tanya("kdialog", &["--title", "Choose a photo", "--getopenfilename", ".", "Images (*.jpg *.jpeg *.png *.webp *.bmp *.gif)"])
        } else {
            t
        }
    };
    (!t.is_empty()).then(|| t.into())
}

// ---------- perintah dari terminal ----------
#[cfg(unix)]
mod pintu {
    use super::*;
    use std::io::{Read, Write};
    use std::net::Shutdown;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::mpsc::channel;
    use std::time::Duration;
    /// Foldernya cuma bisa dibuka pemilik akun komputer ini, jadi program milik orang lain tidak bisa menyuruh Halofy.
    fn alamat() -> PathBuf {
        sistem().join("halofy.sock")
    }
    /// Suruh Halofy yang sedang terbuka. None kalau tidak ada.
    pub fn suruh(t: &str) -> Option<(u8, String)> {
        let mut s = UnixStream::connect(alamat()).ok()?;
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let mut b = vec![];
        let _ = s.write_all(t.as_bytes()).and_then(|_| s.shutdown(Shutdown::Write)).and_then(|_| s.read_to_end(&mut b));
        Some((b.first().copied().unwrap_or(0), String::from_utf8_lossy(b.get(1..).unwrap_or(&[])).into_owned()))
    }
    fn layani(mut s: UnixStream) -> std::io::Result<()> {
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut t = String::new();
        (&s).take(4000).read_to_string(&mut t)?;
        let (k, j) = match t.as_str() {
            "\u{1}tampil" => {
                jendela::kirim(Pesan::Tampil);
                (1, String::new())
            }
            _ => {
                let (tx, rx) = channel();
                jendela::kirim(Pesan::Perintah(t, tx));
                rx.recv_timeout(Duration::from_secs(4)).unwrap_or_default()
            }
        };
        s.write_all(&[k])?;
        s.write_all(j.as_bytes())
    }
    pub fn buka() {
        let _ = std::fs::remove_file(alamat());
        match UnixListener::bind(alamat()) {
            Ok(l) => drop(std::thread::spawn(move || l.incoming().flatten().for_each(|s| drop(layani(s))))),
            Err(e) => crate::data::catat(format!("pintu perintah: {e}")),
        }
    }
}
/// Versi coba-coba di Windows tidak menerima perintah.
#[cfg(windows)]
mod pintu {
    pub fn suruh(_: &str) -> Option<(u8, String)> {
        None
    }
    pub fn buka() {}
}
/// Benar kalau belum ada Halofy lain. Kalau sudah ada, yang itu dimunculkan.
pub fn sendirian(diam: bool) -> bool {
    static KUNCI: Mutex<Option<std::fs::File>> = Mutex::new(None);
    let Ok(f) = std::fs::File::create(sistem().join("halofy.kunci")) else { return true };
    if matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)) {
        if !diam {
            pintu::suruh("\u{1}tampil");
        }
        return false;
    }
    *kunci(&KUNCI) = Some(f); // sengaja tidak pernah dilepas
    pintu::buka();
    true
}
/// `halofy next` dan sejenisnya: diteruskan ke Halofy yang sedang terbuka. None = bukan perintah, buka seperti biasa.
pub fn perintah(a: &[String]) -> Option<i32> {
    let satu = a.first()?;
    if ["--help", "help"].contains(&satu.as_str()) {
        println!("{}", crate::setara::BANTUAN);
        return Some(0);
    }
    // macOS menambahkan -psn_… kalau programnya dibuka dari Finder.
    if satu.starts_with('-') {
        return None;
    }
    let Some((r, t)) = pintu::suruh(&a.join("\n")) else {
        if crate::setara::tautan(satu).is_some() {
            return None; // dibuka dulu, lalu halamannya menyusul
        }
        println!("Halofy isn't running.");
        return Some(1);
    };
    if !t.is_empty() {
        println!("{t}")
    }
    if r != 1 && r != 2 {
        println!("Halofy didn't answer.")
    }
    Some(if r == 1 { 0 } else { 1 })
}
