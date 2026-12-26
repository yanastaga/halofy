// Soloist: pemutar resmi Spotify tanpa tampilan, jadi lagu bisa jalan tanpa aplikasi Spotify dan tanpa mesin web.
// Programnya diunduh langsung dari Spotify, dinyalakan dan dimatikan bersama Halofy, dan disuruh lewat WebSocket di laptop ini saja.
use crate::data::{agen, catat, kini as jam_kini, kunci, sistem, Data};
use crate::penjaga::{asli, ikat, proses, PROGRAM, SUMBER};
use crate::pusat::Pusat;
use crate::{cover, jendela, masuk, spotify, web};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Nama yang muncul di daftar perangkat Spotify.
pub const ALAT: &str = "Halofy";
/// Soloist berhenti jalan 90 hari sesudah dibuat; diganti jauh sebelum itu.
const GANTI: i64 = 60;

// ---------- keadaan ----------
#[derive(Clone, Default)]
pub struct Keadaan {
    /// Soloist sudah tersambung ke akun.
    pub masuk: bool,
    /// Halofy yang sedang dipakai memutar, bukan HP atau alat lain.
    pub aktif: bool,
    pub main: bool,
    pub uri: String,
    /// Playlist atau album tempat lagu ini, dan namanya.
    pub asal: String,
    pub nama_asal: String,
    pub salah: String,
    /// Sudah ada kabar dari Soloist soal akunnya.
    pub tahu: bool,
    pub judul: String,
    artis: String,
    album: String,
    pub gambar: String,
    lama: i64,
    pos: i64,
    at: i64,
    /// Sedang dimuat: tetap dianggap jalan, tapi posisinya diam.
    muat: bool,
    acak: bool,
    ulang: u8,
    volume: u8,
}
static K: Mutex<Option<Keadaan>> = Mutex::new(None);
static NYALA: AtomicBool = AtomicBool::new(false);
/// Berganti tiap Soloist dinyalakan atau dimatikan, jadi utas yang lama tahu harus berhenti.
static JALAN: AtomicU32 = AtomicU32::new(0);
/// Cuma melihat-lihat dan mencari: akunnya tidak bisa memutar lagu, jadi Soloist tidak dinyalakan sama sekali.
static LIHAT: AtomicBool = AtomicBool::new(false);
pub const PREMIUM: &str = "Playing music here needs Spotify Premium. You can still browse and search.";
static HIDUP: AtomicBool = AtomicBool::new(false);
/// Nomor giliran penjaga terakhir, ditambah satu; 0 berarti belum pernah.
static PENJAGA: AtomicU32 = AtomicU32::new(0);
static PID: AtomicU32 = AtomicU32::new(0);
static PINTU: AtomicU32 = AtomicU32::new(0);
static BANGUN: Mutex<Option<Sender<String>>> = Mutex::new(None);
static NOMOR: Mutex<Option<String>> = Mutex::new(None);

/// Benar kalau Halofy memutar lagu sendiri, tanpa aplikasi Spotify.
pub fn nyala() -> bool {
    NYALA.load(Relaxed)
}
pub fn atur(y: bool) {
    NYALA.store(y, Relaxed);
    if let Some(t) = kunci(&BANGUN).as_ref() {
        let _ = t.send(String::new());
    }
}
pub fn melihat() -> bool {
    LIHAT.load(Relaxed)
}
pub fn atur_lihat(y: bool) {
    LIHAT.store(y, Relaxed)
}
pub fn keadaan() -> Keadaan {
    kunci(&K).clone().unwrap_or_default()
}
fn ubah(f: impl FnOnce(&mut Keadaan)) {
    f(kunci(&K).get_or_insert_with(Keadaan::default));
    if let Some(t) = kunci(&BANGUN).as_ref() {
        let _ = t.send(String::new());
    }
}
#[cfg(windows)]
pub fn pid() -> Option<u32> {
    Some(PID.load(Relaxed)).filter(|p| *p != 0)
}
fn rumah() -> PathBuf {
    let d = sistem().join("soloist");
    let _ = std::fs::create_dir_all(d.join("data"));
    d
}
fn program() -> PathBuf {
    rumah().join(PROGRAM)
}
pub fn terpasang() -> bool {
    program().is_file()
}
pub fn ada_kunci() -> bool {
    rumah().join("berkunci").is_file()
}
pub fn lupa_kunci() {
    let _ = std::fs::remove_file(rumah().join("berkunci"));
}
/// Dibaca sekali waktu program dibuka.
pub fn siapkan() {
    let s = std::fs::read_to_string(sistem().join("setelan.json")).unwrap_or_default();
    let v: Value = serde_json::from_str(&s).unwrap_or_default();
    // Di Mac dan Linux tidak ada pilihan lain.
    NYALA.store(v["mesin"] == "soloist" || !cfg!(windows), Relaxed);
    atur_lihat(v["lihat"] == true);
    if nyala() {
        mulai()
    }
}

// ---------- memasang ----------
/// Ambil satu berkas dari unduhannya: zip di Windows, tar.gz di Mac dan Linux.
#[cfg(unix)]
fn ambil_isi(b: &[u8], nama: &str) -> Option<Vec<u8>> {
    let mut t = vec![];
    flate2::read::GzDecoder::new(b).take(300_000_000).read_to_end(&mut t).ok()?;
    let teks = |b: &[u8]| String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or(&[])).trim().to_string();
    let mut i = 0;
    while let Some(k) = t.get(i..i + 512).filter(|k| k[0] != 0) {
        let n = usize::from_str_radix(&teks(&k[124..136]), 8).ok()?;
        // Berkas biasa saja; tautan dan folder dilewati.
        if [b'0', 0].contains(&k[156]) && teks(&k[..100]).rsplit('/').next() == Some(nama) {
            return t.get(i + 512..i + 512 + n).map(|x| x.to_vec());
        }
        i += 512 + n.div_ceil(512) * 512
    }
    None
}
#[cfg(windows)]
fn ambil_isi(b: &[u8], nama: &str) -> Option<Vec<u8>> {
    let u16_ = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize);
    let u32_ = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    let akhir = b.windows(4).rposition(|x| x == b"PK\x05\x06")?;
    let (n, mut i) = (u16_(akhir + 10)?, u32_(akhir + 16)?);
    for _ in 0..n {
        if b.get(i..i + 4)? != b"PK\x01\x02" {
            return None;
        }
        let (cara, padat, asli, pn, pe, pk, letak) = (u16_(i + 10)?, u32_(i + 20)?, u32_(i + 24)?, u16_(i + 28)?, u16_(i + 30)?, u16_(i + 32)?, u32_(i + 42)?);
        if b.get(i + 46..i + 46 + pn)? == nama.as_bytes() {
            let d = letak + 30 + u16_(letak + 26)? + u16_(letak + 28)?;
            let isi = b.get(d..d + padat)?;
            if asli > 200_000_000 {
                return None;
            }
            let mut o = Vec::with_capacity(asli);
            match cara {
                0 => o.extend_from_slice(isi),
                8 => drop(flate2::read::DeflateDecoder::new(isi).take(asli as u64).read_to_end(&mut o).ok()?),
                _ => return None,
            }
            return (o.len() == asli).then_some(o);
        }
        i += 46 + pn + pe + pk
    }
    None
}
/// Hari sejak 1970 dari tulisan 20261225.
fn hari(s: &str) -> Option<i64> {
    let n: i64 = s.parse().ok().filter(|_| s.len() == 8)?;
    let (y, m, d) = (n / 10_000, n / 100 % 100, n % 100);
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    Some(y * 365 + y / 4 - y / 100 + y / 400 + (m * 306 + 5) / 10 + d - 1 - 719_468)
}
/// Umur program dalam hari, dibaca dari `--version`: "soloist 2.1.1.15 build 1798200080 (20261225) ...".
fn umur(f: &Path) -> Option<i64> {
    let o = proses(f).arg("--version").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let t = String::from_utf8_lossy(&o.stdout).into_owned();
    let h = t.split('(').find_map(|x| hari(x.split(')').next()?))?;
    Some(jam_kini() / 86_400_000 - h)
}
/// Kenapa programnya tidak mau jalan. Di Linux biasanya ada pustaka yang belum terpasang.
fn sebab(f: &Path) -> String {
    match proses(f).arg("--version").stdin(Stdio::null()).output() {
        Err(e) => format!("tidak bisa dijalankan: {e}"),
        Ok(o) => {
            let t = String::from_utf8_lossy(&o.stderr).into_owned();
            if let Some(p) = t.split("shared libraries: ").nth(1).and_then(|x| x.split(':').next()) {
                return format!("!Spotify's player needs {p}, which isn't installed. Add it with your package manager, then try again.");
            }
            if t.contains("GLIBC") {
                return "!Spotify's player needs a newer version of your Linux system.".into();
            }
            format!("tidak bisa dijalankan ({}): {}", o.status, t.chars().take(300).collect::<String>())
        }
    }
}
/// Berapa detik yang lalu programnya diunduh.
fn diunduh() -> u64 {
    std::fs::metadata(program()).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).map_or(0, |t| t.as_secs())
}
/// Unduh dari server Spotify, periksa tanda tangannya, lalu pasang.
pub fn pasang() -> Result<(), String> {
    let gagal = |e: String| {
        catat(format!("pasang Soloist: {e}"));
        // Yang diawali tanda seru sudah ditulis untuk user.
        if let Some(t) = e.strip_prefix('!') {
            return t.into();
        }
        "The player couldn't be downloaded from Spotify. Try again.".to_string()
    };
    let r = agen().get(SUMBER).timeout(Duration::from_secs(300)).call().map_err(|e| gagal(e.kind().to_string()))?;
    let mut b = vec![];
    r.into_reader().take(120_000_000).read_to_end(&mut b).map_err(|e| gagal(e.to_string()))?;
    pasang_dari(&b).map_err(gagal)
}
fn pasang_dari(b: &[u8]) -> Result<(), String> {
    let isi = ambil_isi(b, PROGRAM).ok_or("unduhan rusak")?;
    let (baru, tujuan) = (rumah().join(format!("baru-{PROGRAM}")), program());
    std::fs::write(&baru, isi).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    std::fs::set_permissions(&baru, std::os::unix::fs::PermissionsExt::from_mode(0o700)).map_err(|e| e.to_string())?;
    let r = if !asli(&baru) {
        Err("tanda tangannya bukan dari Spotify".to_string())
    } else if umur(&baru).is_none() {
        Err(sebab(&baru))
    } else {
        std::fs::rename(&baru, &tujuan).map_err(|e| e.to_string())
    };
    if r.is_err() {
        let _ = std::fs::remove_file(&baru);
    }
    if let Some(l) = ambil_isi(b, "THIRD_PARTY_LICENSES.txt") {
        let _ = std::fs::write(rumah().join("THIRD_PARTY_LICENSES.txt"), l);
    }
    r
}
/// Kunci pribadi dari halaman Soloist. Disimpan oleh Soloist sendiri; Halofy tidak mencatatnya.
pub fn simpan_kunci(k: &str) -> Result<(), String> {
    if k.is_empty() || k.len() > 4096 || !k.bytes().all(|c| c.is_ascii_graphic()) {
        return Err("That key has characters that don't belong. Copy it again from Spotify's page.".into());
    }
    berhenti();
    let jalan = || -> std::io::Result<bool> {
        let mut p = proses(program()).args(["setup-api-key", "--data-dir"]).arg(rumah().join("data")).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        if let Some(mut i) = p.stdin.take() {
            i.write_all(format!("{k}\n").as_bytes())?
        }
        Ok(p.wait()?.success())
    };
    match jalan() {
        Ok(true) => {
            let _ = std::fs::write(rumah().join("berkunci"), "");
            Ok(())
        }
        r => {
            catat(format!("kunci Soloist ditolak: {:?}", r.err()));
            Err("The player didn't accept that key. Copy it again from Spotify's page.".into())
        }
    }
}
/// Lupakan akun dan kuncinya. Programnya ditinggal supaya tidak perlu diunduh lagi.
pub fn keluar() {
    berhenti();
    for f in ["data", "cache"] {
        let _ = std::fs::remove_dir_all(rumah().join(f));
    }
    let _ = std::fs::remove_file(rumah().join("berkunci"));
}

// ---------- menjalankan ----------
fn volume_lama() -> u8 {
    std::fs::read_to_string(rumah().join("volume")).ok().and_then(|x| x.trim().parse().ok()).filter(|v| *v <= 100).unwrap_or(70)
}
pub fn berhenti() {
    JALAN.fetch_add(1, Relaxed);
    for _ in 0..60 {
        if !HIDUP.load(Relaxed) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50))
    }
    *kunci(&K) = None;
}
/// Nyalakan Soloist dan jaga supaya tetap jalan.
pub fn mulai() {
    // Tanpa kunci, Soloist tidak akan bisa apa-apa.
    if melihat() || !ada_kunci() && !cfg!(feature = "uji") {
        return;
    }
    let no = JALAN.load(Relaxed);
    // Yang dicegah cuma dua kali dinyalakan. Yang lama masih menutup diri: yang baru menunggu gilirannya.
    if PENJAGA.swap(no + 1, Relaxed) == no + 1 {
        return;
    }
    std::thread::spawn(move || {
        static SATU: Mutex<()> = Mutex::new(());
        let _satu = kunci(&SATU);
        let batal = || JALAN.load(Relaxed) != no;
        if batal() {
            return;
        }
        HIDUP.store(true, Relaxed);
        let mut gagal = 0;
        while !batal() {
            let t = Instant::now();
            let r = std::panic::catch_unwind(|| sekali(&batal)).unwrap_or(Err(None));
            PID.store(0, Relaxed);
            PINTU.store(0, Relaxed);
            lupa_alat();
            if batal() {
                break;
            }
            if t.elapsed() > Duration::from_secs(120) {
                gagal = 0
            }
            gagal += 1;
            let kode = r.err().flatten();
            catat(format!("Soloist berhenti ({kode:?}), percobaan {gagal}"));
            if kode == Some(10) && diunduh() > 3600 {
                let _ = pasang(); // sudah lewat 90 hari
            }
            ubah(|k| {
                *k = Keadaan { salah: if gagal > 2 { "The player keeps stopping. Check your Soloist key, then try again.".into() } else { String::new() }, ..Default::default() }
            });
            let tunggu = [2, 10, 30, 120][gagal.min(4) - 1];
            for _ in 0..tunggu * 10 {
                if batal() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100))
            }
        }
        HIDUP.store(false, Relaxed)
    });
}
/// Satu kali jalan, sampai Soloist berhenti atau diminta berhenti. Galatnya berisi kode keluarnya.
fn sekali(batal: &dyn Fn() -> bool) -> Result<(), Option<i32>> {
    #[cfg(feature = "uji")]
    if let Some(p) = std::env::var("HALO_UJI_SOLOIST").ok().and_then(|p| p.parse().ok()) {
        PINTU.store(p, Relaxed);
        return dengar(p as u16, &mut || !batal()).map_err(|_| None);
    }
    // Yang terbaru dari Spotify pun bisa sudah tua, jadi paling sering diunduh sekali sehari.
    if !terpasang() || diunduh() > 86_400 && umur(&program()).is_none_or(|u| u >= GANTI) {
        let r = pasang();
        if !terpasang() {
            ubah(|k| k.salah = r.err().unwrap_or_default());
            return Err(None);
        }
    }
    let d = rumah();
    for f in ["ws.port", "ws.addr"] {
        let _ = std::fs::remove_file(d.join("data").join(f));
    }
    // Yang dicetak Soloist disimpan di laptop ini saja, ditimpa tiap kali dinyalakan.
    let log = std::fs::File::create(d.join("soloist.log")).map_err(|_| None)?;
    let mut p = proses(program())
        .args(["--device-name", ALAT, "--ws", "127.0.0.1:0", "--cache-size", "500", "--initial-volume", &volume_lama().to_string(), "--data-dir"])
        .arg(d.join("data"))
        .arg("--cache-dir")
        .arg(d.join("cache"))
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_or(Stdio::null(), Stdio::from))
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(|e| {
            catat(format!("Soloist gagal dibuka: {e}"));
            None
        })?;
    ikat(&p);
    PID.store(p.id(), Relaxed);
    let r = (|| {
        let mut pintu = 0u16;
        for _ in 0..200 {
            if batal() {
                return Ok(());
            }
            if let Ok(Some(k)) = p.try_wait() {
                return Err(k.code());
            }
            pintu = std::fs::read_to_string(d.join("data/ws.port")).ok().and_then(|x| x.trim().parse().ok()).unwrap_or(0);
            if pintu != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(100))
        }
        if pintu == 0 {
            return Err(None);
        }
        PINTU.store(pintu as u32, Relaxed);
        for _ in 0..3 {
            let _ = dengar(pintu, &mut || !batal() && matches!(p.try_wait(), Ok(None)));
            if batal() {
                return Ok(());
            }
            if let Ok(Some(k)) = p.try_wait() {
                return Err(k.code());
            }
            std::thread::sleep(Duration::from_millis(500))
        }
        Err(None)
    })();
    let _ = p.kill();
    let _ = p.wait();
    r
}

// ---------- WebSocket ----------
struct Kabel {
    s: TcpStream,
    b: Vec<u8>,
}
impl Kabel {
    fn buka(pintu: u16) -> std::io::Result<Self> {
        let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], pintu).into(), Duration::from_secs(3))?;
        s.set_nodelay(true)?;
        s.set_read_timeout(Some(Duration::from_millis(1500)))?;
        s.write_all(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{pintu}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n", masuk::base64(&masuk::acak(16), false)).as_bytes())?;
        let mut k = Kabel { s, b: vec![] };
        let t = Instant::now();
        loop {
            if let Some(i) = k.b.windows(4).position(|x| x == b"\r\n\r\n") {
                if !k.b.starts_with(b"HTTP/1.1 101") {
                    return Err(std::io::ErrorKind::ConnectionRefused.into());
                }
                k.b.drain(..i + 4);
                return Ok(k);
            }
            if t.elapsed() > Duration::from_secs(4) || k.b.len() > 16_384 {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            k.isap()?
        }
    }
    /// Baca apa yang ada. Tidak ada kabar selama 1,5 detik bukan kesalahan.
    fn isap(&mut self) -> std::io::Result<()> {
        let mut b = [0u8; 16_384];
        match self.s.read(&mut b) {
            Ok(0) => Err(std::io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                self.b.extend_from_slice(&b[..n]);
                Ok(())
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => Ok(()),
            Err(e) => Err(e),
        }
    }
    fn kirim(&mut self, jenis: u8, isi: &[u8]) -> std::io::Result<()> {
        let mut o = vec![0x80 | jenis];
        match isi.len() {
            n @ 0..=125 => o.push(0x80 | n as u8),
            n @ 126..=65_535 => {
                o.push(0x80 | 126);
                o.extend((n as u16).to_be_bytes())
            }
            n => {
                o.push(0x80 | 127);
                o.extend((n as u64).to_be_bytes())
            }
        }
        let m = masuk::acak(4);
        o.extend(&m);
        o.extend(isi.iter().enumerate().map(|(i, x)| x ^ m[i % 4]));
        self.s.write_all(&o)
    }
    /// Pesan berikutnya yang sudah lengkap, kalau ada.
    fn pesan(&mut self) -> std::io::Result<Option<Value>> {
        let mut teks = vec![];
        let mut i = 0;
        loop {
            let Some((akhir, jenis, awal, n)) = kepala(&self.b[i..]) else { return Ok(None) };
            if n > 16_000_000 {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            let isi = match self.b.get(i + awal..i + awal + n) {
                Some(x) => x.to_vec(),
                None => return Ok(None),
            };
            let habis = i + awal + n;
            match jenis {
                0..=2 => {
                    teks.extend(isi);
                    i = habis;
                    if akhir {
                        self.b.drain(..i);
                        return Ok(Some(serde_json::from_slice(&teks).unwrap_or(Value::Null)));
                    }
                }
                8 => return Err(std::io::ErrorKind::ConnectionAborted.into()),
                // Ping boleh datang di sela potongan pesan; dibuang dari penampung sesudah dijawab.
                _ => {
                    self.b.drain(i..habis);
                    if jenis == 9 {
                        self.kirim(10, &isi)?
                    }
                }
            }
        }
    }
}
/// (potongan terakhir, jenis, letak isi, panjang isi)
fn kepala(b: &[u8]) -> Option<(bool, u8, usize, usize)> {
    let (a, n) = (*b.first()?, *b.get(1)? as usize);
    let (awal, n) = match n & 127 {
        126 => (4, u16::from_be_bytes(b.get(2..4)?.try_into().ok()?) as usize),
        127 => (10, u64::from_be_bytes(b.get(2..10)?.try_into().ok()?) as usize),
        n => (2, n),
    };
    Some((a & 128 != 0, a & 15, awal, n))
}
fn dengar(pintu: u16, lanjut: &mut dyn FnMut() -> bool) -> std::io::Result<()> {
    let mut k = Kabel::buka(pintu)?;
    let mut selisih = i64::MAX;
    while lanjut() {
        while let Some(v) = k.pesan()? {
            let dulu = keadaan().masuk;
            olah(&v, &mut selisih);
            // Baru tersambung ke akun: minta keadaan lengkapnya, jangan menunggu dikabari.
            if !dulu && keadaan().masuk {
                k.kirim(1, br#"{"type":"command","command":"get_state"}"#)?
            }
        }
        k.isap()?
    }
    Ok(())
}
/// Suruh Soloist, lalu tunggu jawabannya. `harap` = jenis jawaban; kosong berarti cukup diterima.
fn tanya(v: &Value, harap: &str) -> Result<Value, String> {
    const PUTUS: &str = "The player isn't running. Wait a moment, then try again.";
    let p = PINTU.load(Relaxed) as u16;
    if p == 0 {
        return Err(PUTUS.into());
    }
    let mut v = v.clone();
    v["type"] = "command".into();
    let mut k = Kabel::buka(p).map_err(|_| PUTUS)?;
    k.kirim(1, v.to_string().as_bytes()).map_err(|_| PUTUS)?;
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(6) {
        while let Some(j) = k.pesan().map_err(|_| PUTUS)? {
            match j["type"].as_str().unwrap_or("") {
                "error" => {
                    let m = j["message"].as_str().unwrap_or("");
                    catat(format!("Soloist menolak {}: {m}", v["command"]));
                    return Err(if m.contains("authentication") { BELUM.into() } else { "The player couldn't do that. Try again.".into() });
                }
                "command_result" if harap.is_empty() && j["command"] == v["command"] => return Ok(j),
                x if !harap.is_empty() && x == harap => return Ok(j),
                _ => {}
            }
        }
        k.isap().map_err(|_| PUTUS)?
    }
    Err("The player isn't responding. Try again.".into())
}
const BELUM: &str = "Halofy isn't connected to Spotify yet. Choose Set up player in your profile menu.";
pub fn perintah(v: Value) -> Result<Value, String> {
    if melihat() {
        return Err(PREMIUM.into());
    }
    tanya(&v, "")
}
pub fn siap() -> Result<(), String> {
    if melihat() {
        return Err(PREMIUM.into());
    }
    let k = keadaan();
    if k.masuk {
        return Ok(());
    }
    Err(if !k.salah.is_empty() { k.salah } else if PINTU.load(Relaxed) == 0 { "The player is still starting. Try again in a moment.".into() } else { BELUM.into() })
}

// ---------- kabar dari Soloist ----------
fn nama(e: &Value) -> String {
    e["decorations"]["identity"]["name"].as_str().unwrap_or("").into()
}
fn gambar(e: &Value) -> String {
    let l = e["decorations"]["visual_identity"]["cover"].as_array().cloned().unwrap_or_default();
    ["xlarge", "large", "default", "small"].iter().find_map(|u| l.iter().find(|x| x["size"] == *u)).or(l.first()).and_then(|x| x["url"].as_str()).filter(|u| u.starts_with("https://") || cfg!(feature = "uji")).unwrap_or("").into()
}
/// Jam di kabar Soloist bisa sedikit beda dengan jam laptop; `selisih` = beda terkecil yang pernah terlihat.
fn posisi(k: &mut Keadaan, p: &Value, baru: bool, selisih: &mut i64) {
    let (Some(pos), at) = (p["position_ms"].as_f64(), p["timestamp_ms"].as_f64().unwrap_or(0.0) as i64) else { return };
    let kini = jam_kini();
    let beda = kini - at;
    if at > 0 && (baru || beda < 0) {
        *selisih = beda.min(*selisih)
    }
    let geser = if *selisih == i64::MAX { 0 } else { *selisih };
    if let Some(v) = p["speed"].as_f64() {
        k.muat = k.main && v == 0.0
    }
    k.pos = pos as i64;
    // Kecepatan 0 berarti posisinya tidak bergerak, jadi dihitung dari sekarang.
    k.at = if at == 0 || p["speed"].as_f64() == Some(0.0) { kini } else { (at + geser).min(kini) }
}
fn barang(k: &mut Keadaan, e: &Value) {
    let u = e["uri"].as_str().unwrap_or("");
    let d = &e["decorations"];
    k.uri = u.into();
    k.judul = nama(e);
    let induk = nama(&d["parent"]["entity"]);
    // Podcast dikenali dari artisnya yang kosong, sama seperti kabar dari aplikasi Spotify.
    k.artis = d["creators"].as_array().into_iter().flatten().map(|x| nama(&x["entity"])).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
    if e["entity_type"] == "episode" {
        k.artis.clear()
    }
    k.album = induk;
    k.gambar = gambar(e);
    k.lama = d["playback"]["duration_ms"].as_f64().unwrap_or(0.0) as i64
}
fn pilihan(k: &mut Keadaan, o: &Value) {
    if o.is_object() {
        k.acak = o["shuffle"] == true;
        k.ulang = match o["repeat"].as_str() {
            Some("track") => 2,
            Some("context") => 1,
            _ => 0,
        }
    }
}
/// Jam lagunya berhenti selama dimuat dan lanjut dari tempat yang sama, supaya liriknya tidak lari mendahului suaranya.
fn diam(k: &mut Keadaan, y: bool) {
    let kini = jam_kini();
    if std::mem::replace(&mut k.muat, y) != y {
        if y && k.main && k.at > 0 {
            k.pos += (kini - k.at).max(0)
        }
        k.at = kini
    }
}
fn status(k: &mut Keadaan, s: &str) {
    // Lagu yang masih dimuat tetap dianggap jalan supaya tombolnya tidak berkedip.
    k.main = s == "playing" || s == "buffering" && k.main;
    diam(k, s == "buffering")
}
fn simpan_volume(k: &mut Keadaan, v: &Value) {
    if let Some(v) = v.as_u64().map(|v| v.min(100) as u8) {
        if std::mem::replace(&mut k.volume, v) != v {
            let _ = std::fs::write(rumah().join("volume"), v.to_string());
        }
    }
}
fn asal(k: &mut Keadaan, e: &Value) {
    // Daftar lagu lepas diberi alamat buatan Spotify; itu bukan playlist sungguhan.
    k.asal = e["uri"].as_str().filter(|u| !u.starts_with("spotify:webapi:")).unwrap_or("").into();
    k.nama_asal = if k.asal.is_empty() { String::new() } else { nama(e) };
    if !k.asal.is_empty() {
        DARI_SUKA.store(false, Relaxed)
    } else if DARI_SUKA.load(Relaxed) {
        (k.asal, k.nama_asal) = (web::SUKA.into(), "Liked Songs".into())
    }
}
/// Liked Songs dikirim sebagai daftar lagu lepas, jadi asalnya harus diingat sendiri.
static DARI_SUKA: AtomicBool = AtomicBool::new(false);
pub fn dari_suka(y: bool) {
    DARI_SUKA.store(y, Relaxed)
}
/// Lagunya keluar dari laptop ini, bukan dari HP atau speaker lain.
pub fn di_sini() -> bool {
    !nyala() || keadaan().aktif
}
/// Asal lagunya berganti sejak terakhir ditanya, walau lagunya sama.
pub fn asal_baru() -> bool {
    static LALU: Mutex<String> = Mutex::new(String::new());
    let a = keadaan().asal;
    std::mem::replace(&mut *kunci(&LALU), a.clone()) != a
}
fn olah(v: &Value, selisih: &mut i64) {
    let j = v["type"].as_str().unwrap_or("");
    #[cfg(feature = "uji")]
    println!("soloist {j}");
    if !["auth_state", "playback_state", "position_sync", "volume_changed", "device_changed", "context_changed", "options_changed", "playback_changed"].contains(&j) {
        return;
    }
    ubah(|k| match j {
        "auth_state" => {
            if !std::mem::replace(&mut k.tahu, true) {
                k.volume = volume_lama()
            }
            k.masuk = v["logged_in"] == true;
            k.aktif = v["is_active"] == true;
            k.salah.clear()
        }
        "playback_state" => {
            barang(k, &v["item"]);
            asal(k, &v["context"]);
            pilihan(k, &v["options"]);
            simpan_volume(k, &v["volume"]);
            k.aktif = v["is_active"] == true;
            let s = v["status"].as_str().unwrap_or("");
            status(k, s);
            posisi(k, &v["position"], false, selisih);
            // Kadang kecepatannya sudah 1 padahal lagunya masih dimuat.
            if s == "buffering" && k.main && !k.muat {
                (k.muat, k.at) = (true, jam_kini())
            }
        }
        "position_sync" => posisi(k, &v["position"], true, selisih),
        "volume_changed" => simpan_volume(k, &v["volume"]),
        "device_changed" => k.aktif = v["is_active"] == true,
        "context_changed" => asal(k, &v["context"]),
        "options_changed" => pilihan(k, &v["options"]),
        _ => status(k, v["status"].as_str().unwrap_or("")),
    })
}

// ---------- dipakai web.rs ----------
pub fn nomor_alat() -> Option<String> {
    kunci(&NOMOR).clone()
}
pub fn lupa_alat() {
    *kunci(&NOMOR) = None
}
/// Nomor alat Halofy di akun ini; sesudah dinyalakan butuh beberapa detik sampai Spotify mengenalnya.
pub fn cari_alat() -> Result<String, String> {
    if melihat() {
        return Err(PREMIUM.into());
    }
    if let Some(n) = nomor_alat() {
        return Ok(n);
    }
    for i in 0..4 {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(1200))
        }
        if let Some(n) = web::cari_alat()? {
            *kunci(&NOMOR) = Some(n.clone());
            return Ok(n);
        }
    }
    Err("Spotify doesn't see Halofy on this account. Make sure you picked it while logged in to the same account.".into())
}
/// Lirik dan cover dua lagu berikutnya disiapkan di memori, jadi begitu diputar langsung tampil. Yang sudah siap tidak diunduh lagi.
pub fn siapkan_lanjut() {
    for (d, g) in sesudah() {
        std::thread::spawn(move || (cover::spotify(&g, false), cover::spotify(&g, true)).0.is_some());
        std::thread::spawn(move || drop(crate::lirik::find(&d)));
    }
}
fn sesudah() -> Vec<(Data, String)> {
    let v = tanya(&json!({"command": "get_queue", "limit": 2}), "queue_changed").unwrap_or_default();
    v["upcoming"]
        .as_array()
        .into_iter()
        .flatten()
        .take(2)
        .map(|x| {
            let mut k = Keadaan { masuk: true, ..Default::default() };
            barang(&mut k, &x["item"]);
            (k.data(0), k.gambar)
        })
        .filter(|(d, _)| !d.artist.is_empty() && d.end > 0)
        .collect()
}
/// Antrean dalam bentuk `queue list`.
pub fn antre() -> Result<Value, String> {
    let v = tanya(&json!({"command": "get_queue", "limit": 40}), "queue_changed")?;
    let l = v["upcoming"].as_array().cloned().unwrap_or_default();
    // Soloist cuma menamai beberapa lagu pertama; sisanya dilengkapi dari akun.
    let polos: Vec<&str> = l.iter().filter(|x| nama(&x["item"]).is_empty()).filter_map(|x| x["item"]["uri"].as_str()).filter(|u| u.starts_with("spotify:track:")).take(30).collect();
    let kenal = if polos.is_empty() { Value::Null } else { web::jalankan(&[&["lookup"][..], &polos].concat()).unwrap_or_default() };
    let o: Vec<Value> = l
        .iter()
        .map(|x| {
            let e = &x["item"];
            let mut k = Keadaan::default();
            barang(&mut k, e);
            if k.judul.is_empty() {
                if let Some(y) = kenal["entities"].as_array().into_iter().flatten().find(|y| y["uri"] == e["uri"]) {
                    return json!({"uri": e["uri"], "name": y["name"], "artists": y["contributors"], "album": y["parent"], "image": y["image_url"], "provider": x["source"]});
                }
            }
            json!({"uri": k.uri, "name": k.judul, "artist": k.artis, "album": {"name": k.album}, "image": k.gambar, "provider": x["source"]})
        })
        .collect();
    Ok(json!({"currently_playing": {"uri": keadaan().uri}, "next_tracks": o}))
}
pub fn kini() -> Value {
    let k = keadaan();
    json!({"currently_playing": {"uri": k.uri, "context_description": k.nama_asal}})
}
pub fn gambar_kini() -> String {
    keadaan().gambar
}
/// Volume yang berubah sejak terakhir ditanya, misalnya diatur dari HP.
pub fn volume_baru() -> Option<u8> {
    static LALU: AtomicU32 = AtomicU32::new(999);
    volume().filter(|v| LALU.swap(*v as u32, Relaxed) != *v as u32)
}
pub fn volume() -> Option<u8> {
    Some(keadaan()).filter(|k| k.masuk).map(|k| k.volume)
}

// ---------- pengganti pembaca Spotify ----------
impl Keadaan {
    fn data(&self, cover: i64) -> Data {
        if !self.masuk || self.judul.is_empty() {
            return Data::default();
        }
        Data {
            status: if self.main { "PLAYING" } else { "PAUSED" }.into(),
            artist: self.artis.clone(),
            title: self.judul.clone(),
            album: self.album.clone(),
            // Posisi 0 dari aplikasi Spotify berarti "belum bunyi"; kabar Soloist tidak begitu.
            pos: self.pos.max(1),
            at: self.at,
            muat: self.muat && self.main,
            end: self.lama,
            cover,
            lewat: true,
            geser: true,
            iklan: 0,
            acak: self.acak,
            ulang: self.ulang,
            putus: false,
        }
    }
}
fn tombol(c: &str) {
    let suruh = |v: Value| {
        if let Err(e) = perintah(v) {
            catat(format!("tombol {c}: {e}"))
        }
    };
    let ulang = |a: &str, x: bool, b: &str, y: bool| {
        suruh(json!({"command": a, "enabled": x}));
        suruh(json!({"command": b, "enabled": y}))
    };
    const S: &str = "set_repeat_track";
    const L: &str = "set_repeat_context";
    match c {
        "toggle" => suruh(json!({"command": if keadaan().main { "pause" } else { "play" }})),
        "jeda" => suruh(json!({"command": "pause"})),
        "next" => suruh(json!({"command": "skip_next"})),
        "prev" => suruh(json!({"command": "skip_prev"})),
        "acak 1" | "acak 0" => suruh(json!({"command": "set_shuffle", "enabled": c == "acak 1"})),
        "ulang 0" => ulang(S, false, L, false),
        "ulang 1" => ulang(S, false, L, true),
        "ulang 2" => ulang(L, false, S, true),
        _ => {
            if let Some(ms) = c.strip_prefix("seek ").and_then(|x| x.parse::<i64>().ok()) {
                suruh(json!({"command": "seek", "position_ms": ms.max(0)}))
            }
        }
    }
}
/// Cover beberapa lagu berikutnya diunduh duluan, supaya waktu dilompati langsung tampil.
fn siapkan_cover(u: &str) {
    std::thread::sleep(Duration::from_millis(500));
    if keadaan().gambar != u {
        return;
    }
    cover::spotify(u, true);
    let l = antre().unwrap_or_default();
    for x in l["next_tracks"].as_array().into_iter().flatten().take(3) {
        if keadaan().gambar != u {
            return;
        }
        if let Some(g) = x["image"].as_str().filter(|g| !g.is_empty()) {
            cover::spotify(g, false);
            cover::spotify(g, true);
        }
    }
}
/// Teruskan kabar Soloist ke jendela selama mode ini nyala.
pub fn putar(p: &Pusat, rx: &Receiver<String>) {
    type Cover = Arc<Mutex<Option<(String, Arc<Vec<u8>>)>>>;
    let tx = kunci(&p.tombol).clone();
    *kunci(&BANGUN) = Some(tx.clone());
    let (mut akhir, mut suara, mut ukur) = (None::<Data>, spotify::meter(), Instant::now());
    let cover: Cover = Arc::default();
    let (mut diminta, mut id) = (String::new(), 0);
    while nyala() {
        let k = keadaan();
        if k.gambar != diminta {
            (diminta, id) = (k.gambar.clone(), 0);
            let (u, c, tx) = (diminta.clone(), cover.clone(), tx.clone());
            if !u.is_empty() {
                std::thread::spawn(move || {
                    for i in 0..4 {
                        std::thread::sleep(Duration::from_secs(i * 3));
                        if keadaan().gambar != u {
                            return; // lagunya sudah ganti
                        }
                        if let Some(b) = cover::spotify(&u, false) {
                            *kunci(&c) = Some((u.clone(), b));
                            let _ = tx.send(String::new());
                            return siapkan_cover(&u);
                        }
                    }
                });
            }
        }
        if let Some((_, b)) = kunci(&cover).take_if(|x| x.0 == diminta) {
            id = jam_kini();
            *kunci(&p.kecil) = Some(b)
        }
        let d = k.data(id);
        if akhir.as_ref() != Some(&d) {
            akhir = Some(d.clone());
            p.terima(d)
        }
        p.detak();
        let dengar = k.main && p.dengar.load(Relaxed);
        if dengar {
            if ukur.elapsed().as_secs() >= 4 {
                (suara, ukur) = (spotify::meter(), Instant::now())
            }
            p.puncak.store(spotify::puncak(&suara).to_bits(), Relaxed)
        }
        match rx.recv_timeout(Duration::from_millis(if dengar { 25 } else if p.menahan() { 60 } else { 1000 })) {
            Ok(c) => {
                for c in std::iter::once(c).chain(rx.try_iter()).filter(|c| !c.is_empty()) {
                    tombol(&c)
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
    p.terima(Data::default());
    jendela::kabar()
}

#[cfg(test)]
mod tes {
    use super::*;
    #[test]
    fn tanggal_dan_kabel() {
        assert_eq!((hari("19700101"), hari("20261225"), hari("20240229"), hari("abc")), (Some(0), Some(20_812), Some(19_782), None));
        assert_eq!(kepala(&[0x81, 5]), Some((true, 1, 2, 5)));
        assert_eq!(kepala(&[0x01, 126, 1, 0]), Some((false, 1, 4, 256)));
        assert_eq!(kepala(&[0x81]), None);
    }
    #[test]
    fn jam_disamakan() {
        let (mut k, mut s) = (Keadaan::default(), i64::MAX);
        let kini = jam_kini();
        // Jam Soloist 3 detik lebih cepat: posisinya tidak boleh dianggap dari masa depan.
        posisi(&mut k, &json!({"position_ms": 1000, "timestamp_ms": kini + 3000, "speed": 1.0}), false, &mut s);
        assert!((k.at - kini).abs() < 50 && (s + 3000).abs() < 50);
        // Kabar lama waktu baru tersambung tetap memakai jamnya sendiri.
        let mut s = i64::MAX;
        posisi(&mut k, &json!({"position_ms": 1000, "timestamp_ms": kini - 60_000, "speed": 1.0}), false, &mut s);
        assert!((k.at - (kini - 60_000)).abs() < 5);
    }
    #[test]
    fn jam_berhenti_selama_dimuat() {
        let (mut k, mut s) = (Keadaan { main: true, ..Default::default() }, i64::MAX);
        let maju = |k: &Keadaan| if k.main && !k.muat { k.pos + jam_kini() - k.at } else { k.pos };
        let kini = jam_kini();
        posisi(&mut k, &json!({"position_ms": 20_000, "timestamp_ms": kini - 5000, "speed": 1.0}), true, &mut 0);
        assert!((maju(&k) - 25_000).abs() < 60);
        // Internet tersendat: posisinya diam di tempat, lalu lanjut dari situ.
        status(&mut k, "buffering");
        assert!(k.main && k.muat);
        let p = maju(&k);
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(maju(&k), p);
        status(&mut k, "playing");
        assert!(!k.muat && (maju(&k) - p).abs() < 40);
        // Kecepatan 0 di kabar posisi berarti sama.
        posisi(&mut k, &json!({"position_ms": 0, "timestamp_ms": kini, "speed": 0.0}), false, &mut s);
        assert!(k.muat && maju(&k) == 0);
        posisi(&mut k, &json!({"position_ms": 0, "timestamp_ms": jam_kini(), "speed": 1.0}), true, &mut s);
        assert!(!k.muat);
        // Dijeda bukan dimuat.
        status(&mut k, "paused");
        posisi(&mut k, &json!({"position_ms": 900, "timestamp_ms": kini, "speed": 0.0}), false, &mut s);
        assert!(!k.main && !k.muat)
    }
    /// Butuh berkas unduhan resminya: HALO_ZIP=<berkas zip>.
    #[test]
    fn unduhan_resmi() {
        let Some(f) = std::env::var_os("HALO_ZIP") else { return };
        let b = std::fs::read(f).unwrap();
        pasang_dari(&b).unwrap();
        assert!(asli(&program()) && umur(&program()).is_some_and(|u| (-1..90).contains(&u)));
        assert!(cfg!(target_os = "linux") || !asli(&std::env::current_exe().unwrap()));
        // Diubah satu huruf saja sudah ditolak. Di Linux Spotify tidak menandatangani programnya.
        let mut r = std::fs::read(program()).unwrap();
        r[100_000] ^= 1;
        let p = rumah().join("rusak.exe");
        std::fs::write(&p, r).unwrap();
        assert!(cfg!(target_os = "linux") || !asli(&p));
        let _ = std::fs::remove_file(p);
        assert!(simpan_kunci("kunci spasi").is_err() && simpan_kunci("bukan-kunci-sungguhan").is_ok() && ada_kunci());
        keluar();
        assert!(!ada_kunci() && terpasang());
        std::fs::remove_dir_all(rumah()).unwrap()
    }
}
