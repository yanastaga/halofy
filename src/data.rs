// Data bersama: kabar dari Spotify, simpanan sementara, unduhan, dan catatan kesalahan.
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, PartialEq, Debug)]
pub struct Data {
    pub status: String,
    pub artist: String,
    pub title: String,
    pub album: String,
    pub pos: i64,
    pub at: i64,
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
        Data { status: "NONE".into(), artist: String::new(), title: String::new(), album: String::new(), pos: 0, at: 0, end: 0, cover: 0, lewat: false, geser: false, iklan: 0, acak: false, ulang: 0, putus: false }
    }
}
impl Data {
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

/// Folder tempat Halofy.exe berada; file .lrc sendiri bisa ditaruh di sini.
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
pub fn jam() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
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
        let mut b = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(8)).max_idle_connections_per_host(6).user_agent("halofy v4 (personal desktop music visualizer)");
        match native_tls::TlsConnector::new() {
            Ok(t) => b = b.tls_connector(Arc::new(t)),
            Err(e) => catat(format!("TLS: {e}")),
        }
        b.build()
    })
}
pub fn sandi(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
