// Data bersama: kabar dari Spotify, simpanan sementara, unduhan, dan catatan kesalahan.
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
#[cfg(feature = "uji")]
use std::time::Instant;

#[derive(Clone, PartialEq, Debug)]
pub struct Data {
    pub status: String,
    pub artist: String,
    pub title: String,
    pub album: String,
    pub pos: i64,
    pub at: i64,
    /// Lagunya masih dimuat, jadi posisinya belum bergerak walau tidak dijeda.
    pub muat: bool,
    pub end: i64,
    pub cover: i64,
    pub lewat: bool,
    pub geser: bool,
    pub iklan: u32,
    pub acak: bool,
    /// 0 mati, 1 ulangi playlist, 2 ulangi satu lagu.
    pub ulang: u8,
    /// Laptop tidak tersambung ke internet: halaman cuma menampilkan beranda.
    pub putus: bool,
}
impl Default for Data {
    fn default() -> Self {
        Data { status: "NONE".into(), artist: String::new(), title: String::new(), album: String::new(), pos: 0, at: 0, muat: false, end: 0, cover: 0, lewat: false, geser: false, iklan: 0, acak: false, ulang: 0, putus: false }
    }
}
impl Data {
    /// Benar kalau posisinya sedang berjalan.
    pub fn maju(&self) -> bool {
        self.status == "PLAYING" && !self.muat
    }
    pub fn sidik(&self) -> String {
        format!("{}|{}|{}", self.artist, self.title, self.end)
    }
    pub fn nama(&self) -> String {
        format!("{} - {}", self.artist, self.title)
    }
    pub fn json(&self) -> String {
        if self.putus {
            return r#"{"type":"state","status":"NONE","putus":true}"#.into();
        }
        if self.status == "NONE" {
            return r#"{"type":"state","status":"NONE"}"#.into();
        }
        let mut o = serde_json::json!({"type":"state","status":self.status,"artist":self.artist,"title":self.title,"album":self.album,"pos":self.pos,"at":self.at,"end":self.end,"cover":self.cover,"acak":self.acak,"ulang":self.ulang});
        if self.iklan > 0 {
            o["iklan"] = self.iklan.into();
        }
        o.to_string()
    }
}

pub fn kini() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
/// Tanggal "2026-12-9" jadi nomor hari sejak 1970. Yang cuma tahunnya dianggap 1 Januari.
pub fn hari(s: &str) -> Option<i64> {
    let l: Vec<i64> = s.split('-').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let (y, m, d) = (*l.first()?, l.get(1).copied().unwrap_or(1), l.get(2).copied().unwrap_or(1));
    let y = if m <= 2 { y - 1 } else { y };
    let (era, h) = (y.div_euclid(400), (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1);
    let e = y - era * 400;
    Some(era * 146_097 + e * 365 + e / 4 - e / 100 + h - 719_468)
}
/// Kunci yang tetap bisa dipakai walau ada utas yang gagal di tengah jalan.
pub fn kunci<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Nama sistemnya, untuk tulisan di setelan.
pub const SISTEM: &str = if cfg!(windows) { "Windows" } else if cfg!(target_os = "macos") { "macOS" } else { "your system" };
/// Folder rumah Halofy; file .lrc sendiri bisa ditaruh di sini. Di Windows sefolder dengan Halofy.exe, di Mac dan Linux di folder data user.
#[cfg(unix)]
pub fn folder() -> PathBuf {
    use std::os::unix::fs::DirBuilderExt;
    static F: OnceLock<PathBuf> = OnceLock::new();
    F.get_or_init(|| {
        let rumah = std::env::home_dir().unwrap_or_default();
        let d = if cfg!(target_os = "macos") { rumah.join("Library/Application Support/Halofy") } else { std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| rumah.join(".local/share")).join("halofy") };
        // Izin akun Spotify disimpan di sini, jadi pemilik akun lain di komputer ini tidak boleh membacanya.
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&d);
        let _ = std::fs::set_permissions(&d, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        d
    })
    .clone()
}
#[cfg(windows)]
pub fn folder() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default()
}
/// Folder simpanan cover dan catatan.
pub fn sistem() -> PathBuf {
    let d = folder().join("sistem");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Tulis berkas sampai utuh dulu, baru menggantikan yang lama. Laptop mati di tengah jalan tidak merusak isinya.
pub fn simpan(f: &std::path::Path, b: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::io::Write;
    static SATU: Mutex<()> = Mutex::new(());
    let _satu = kunci(&SATU);
    let mut n = f.as_os_str().to_owned();
    n.push(".baru");
    let n = PathBuf::from(n);
    let r = std::fs::File::create(&n).and_then(|mut x| x.write_all(b.as_ref()).and_then(|_| x.sync_all())).and_then(|_| std::fs::rename(&n, f));
    r.inspect_err(|_| drop(std::fs::remove_file(&n)))
}
/// Jam dan tanggal di laptop ini. Hari 0 = Minggu.
pub struct Waktu {
    pub tahun: u16,
    pub bulan: u16,
    pub tgl: u16,
    pub hari: u16,
    pub jam: u16,
    pub menit: u16,
    pub detik: u16,
}
#[cfg(windows)]
pub fn waktu() -> Waktu {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Waktu { tahun: t.wYear, bulan: t.wMonth, tgl: t.wDay, hari: t.wDayOfWeek, jam: t.wHour, menit: t.wMinute, detik: t.wSecond }
}
#[cfg(unix)]
pub fn waktu() -> Waktu {
    let (n, mut t) = ((kini() / 1000) as libc::time_t, unsafe { std::mem::zeroed::<libc::tm>() });
    unsafe { libc::localtime_r(&n, &mut t) };
    Waktu { tahun: (t.tm_year + 1900) as u16, bulan: t.tm_mon as u16 + 1, tgl: t.tm_mday as u16, hari: t.tm_wday as u16, jam: t.tm_hour as u16, menit: t.tm_min as u16, detik: t.tm_sec as u16 }
}
pub fn jam() -> String {
    let t = waktu();
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.tahun, t.bulan, t.tgl, t.jam, t.menit, t.detik)
}
pub fn catat(e: impl std::fmt::Display) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(sistem().join("error.log")) {
        let _ = writeln!(f, "{} {e}", jam());
    }
}

type Isi<V> = Arc<OnceLock<Result<V, String>>>;
/// Simpanan: permintaan kedua untuk hal yang sama menunggu yang pertama. Yang gagal tidak disimpan.
pub struct Simpanan<V> {
    isi: Mutex<(HashMap<String, Isi<V>>, VecDeque<String>)>,
    maks: usize,
}
impl<V: Clone> Simpanan<V> {
    pub fn baru(maks: usize) -> Self {
        Simpanan { isi: Mutex::new((HashMap::new(), VecDeque::new())), maks }
    }
    pub fn ambil(&self, k: &str, f: impl FnOnce() -> Result<V, String>) -> Result<V, String> {
        let s = {
            let mut g = kunci(&self.isi);
            if let Some(s) = g.0.get(k) {
                s.clone()
            } else {
                while g.1.len() >= self.maks {
                    if let Some(t) = g.1.pop_front() {
                        g.0.remove(&t);
                    }
                }
                let s: Isi<V> = Arc::default();
                g.0.insert(k.into(), s.clone());
                g.1.push_back(k.into());
                s
            }
        };
        let r = s.get_or_init(f).clone();
        if r.is_err() {
            self.buang(k, &s);
        }
        r
    }
    /// Yang sudah jadi saja; tidak menunggu dan tidak membuat baru.
    pub fn lihat(&self, k: &str) -> Option<V> {
        kunci(&self.isi).0.get(k)?.get()?.clone().ok()
    }
    fn buang(&self, k: &str, s: &Isi<V>) {
        let mut g = kunci(&self.isi);
        if g.0.get(k).is_some_and(|x| Arc::ptr_eq(x, s)) {
            g.0.remove(k);
            g.1.retain(|x| x != k);
        }
    }
    pub fn kosongkan(&self) {
        let mut g = kunci(&self.isi);
        g.0.clear();
        g.1.clear()
    }
    pub fn lupakan(&self, k: &str) {
        let mut g = kunci(&self.isi);
        g.0.remove(k);
        g.1.retain(|x| x != k);
    }
}

/// Pengunduh. Yang dikirim ke luar cuma judul dan artis, dengan nama program yang umum.
pub fn agen() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        let b = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(8)).max_idle_connections_per_host(6).user_agent("halofy v4 (personal desktop music visualizer)");
        // Di Linux dipakai rustls, supaya tidak bergantung versi OpenSSL tiap distro.
        #[cfg(not(target_os = "linux"))]
        match native_tls::TlsConnector::new() {
            Ok(t) => return b.tls_connector(Arc::new(t)).build(),
            Err(e) => catat(format!("TLS: {e}")),
        }
        b.build()
    })
}
pub fn sandi(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Hanya untuk pengujian: berapa gambar per detik dan berapa lama membuatnya.
#[cfg(feature = "uji")]
pub fn irama(sebagian: bool, d: std::time::Duration) {
    static N: Mutex<Option<(Instant, [u32; 2], [f32; 2])>> = Mutex::new(None);
    if std::env::var_os("HALO_UJI_IRAMA").is_none() {
        return;
    }
    let mut g = kunci(&N);
    let (t, n, w) = g.get_or_insert((Instant::now(), [0; 2], [0.0; 2]));
    n[sebagian as usize] += 1;
    w[sebagian as usize] += d.as_secs_f32() * 1000.0;
    if t.elapsed().as_secs() >= 2 {
        let s = t.elapsed().as_secs_f32();
        println!("irama: penuh {:.0}/dtk {:.2} ms, sebagian {:.0}/dtk {:.2} ms", n[0] as f32 / s, w[0] / n[0].max(1) as f32, n[1] as f32 / s, w[1] / n[1].max(1) as f32);
        *g = None
    }
}
