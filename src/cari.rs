// Cari dan pilih lagu lewat spotify_cli, alat perintah resmi yang ikut terpasang bersama aplikasi Spotify.
// Semuanya memakai akun yang sudah masuk di Spotify; program ini tidak pernah melihat sandi atau kuncinya.
use crate::data::{catat, simpan, sistem, Simpanan};
use crate::pusat::Pusat;
use crate::{soloist, web};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

fn alat() -> Option<PathBuf> {
    #[cfg(feature = "uji")]
    if let Some(f) = std::env::var_os("LIRIK_CLI") {
        return Some(f.into());
    }
    [("LOCALAPPDATA", "Microsoft/WindowsApps/spotify_cli.exe"), ("APPDATA", "Spotify/spotify_cli.exe")]
        .iter()
        .filter_map(|(v, f)| std::env::var_os(v).map(|d| PathBuf::from(d).join(f)))
        .find(|f| f.symlink_metadata().is_ok()) // berkas dari Store berupa pintasan khusus, jadi exists() bisa meleset
}
fn cli(a: &[&str]) -> Result<Value, String> {
    if soloist::nyala() {
        return web::jalankan(a);
    }
    cli_teks(a).map(|t| serde_json::from_str(&t).unwrap_or(Value::Null))
}
/// Jalankan satu perintah tanpa jendela, dengan batas waktu.
fn cli_teks(a: &[&str]) -> Result<String, String> {
    if soloist::nyala() {
        return web::jalankan(a).map(|v| v.to_string());
    }
    let (ok, t) = jalankan(a, None, 12)?;
    if !ok {
        return Err(if crate::jendela::spotify().is_none() { "Open Spotify first to search for music." } else { "Spotify isn't responding. Try again." }.into());
    }
    Ok(t)
}
/// Beberapa perubahan sekaligus, berurutan, dan berhenti kalau ada yang gagal. Isinya dikirim sebagai JSON, jadi nama dan keterangan boleh berisi apa saja.
fn rombongan(ops: Value) -> Result<Vec<Value>, String> {
    if soloist::nyala() {
        return web::rombongan(&ops);
    }
    let (_, t) = jalankan(&["library", "batch", "--stop-on-error"], Some(json!({ "ops": ops }).to_string()), 45)?;
    let l: Vec<Value> = t.lines().filter_map(|l| serde_json::from_str(l).ok()).filter(|v: &Value| v["index"].is_u64()).collect();
    if l.is_empty() || l.iter().any(|v| v["ok"] != true) {
        catat(format!("perubahan ditolak: {}", l.iter().find(|v| v["ok"] != true).map_or(String::new(), |v| format!("{} {}", v["op"], v["error"]))));
        return Err(if crate::jendela::spotify().is_none() { "Open Spotify first, then try again." } else { "Spotify didn't accept the change. Try again." }.into());
    }
    Ok(l.into_iter().map(|v| v["result"].clone()).collect())
}
fn jalankan(a: &[&str], masuk: Option<String>, batas: u64) -> Result<(bool, String), String> {
    let f = alat().ok_or("Search needs the latest version of the Spotify app.")?;
    const TANPA_JENDELA: u32 = 0x0800_0000;
    // Pipa buatan sendiri (bukan Stdio::piped), karena yang bawaan dibuka asinkron dan bisa menghentikan seluruh program kalau bacaannya meleset.
    let (mut o, tulis) = std::io::pipe().map_err(|e| e.to_string())?;
    let (dari, ke) = std::io::pipe().map_err(|e| e.to_string())?;
    let mut p = Command::new(f)
        .args(a)
        .args(["--format", "json"])
        .stdin(if masuk.is_some() { Stdio::from(dari) } else { Stdio::null() })
        .stdout(tulis)
        .stderr(Stdio::null())
        .creation_flags(TANPA_JENDELA)
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut ke = ke;
    if let Some(t) = masuk {
        let _ = ke.write_all(t.as_bytes());
    }
    drop(ke);
    let baca = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = o.read_to_end(&mut b);
        b
    });
    let t = Instant::now();
    let kode = loop {
        match p.try_wait() {
            Ok(Some(k)) => break k,
            Ok(None) if t.elapsed() < Duration::from_secs(batas) => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = p.kill();
                let _ = p.wait();
                return Err("Spotify isn't responding. Try again.".into());
            }
        }
    };
    let b = baca.join().unwrap_or_default();
    Ok((kode.success(), String::from_utf8_lossy(&b).into_owned()))
}

fn t<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn daftar(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |a| a)
}
pub fn sah(u: &str) -> bool {
    let b: Vec<&str> = u.split(':').collect();
    b.len() == 3 && b[0] == "spotify" && ["track", "album", "playlist", "artist", "show", "episode"].contains(&b[1]) && b[2].len() == 22 && b[2].bytes().all(|c| c.is_ascii_alphanumeric())
}
/// Folder playlist: spotify:user:<akun>:folder:<nomor>.
pub fn sah_folder(u: &str) -> bool {
    let b: Vec<&str> = u.split(':').collect();
    b.len() == 5 && b[0] == "spotify" && b[1] == "user" && b[3] == "folder" && !b[4].is_empty() && b[4].bytes().all(|c| c.is_ascii_alphanumeric()) && b[2].bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.%".contains(&c))
}
/// Alamat gambar ukuran sekitar 300, cukup untuk daftar. Hanya dari server gambar Spotify.
fn gambar(s: &str) -> String {
    gambar_asli(s).replace("ab6761610000f178", "ab67616100005174").replace("ab6765630000f68d", "ab67656300005f1f")
}
/// Versi besar, untuk panel kanan dan kepala halaman.
pub fn gambar_besar(s: &str) -> String {
    gambar(s).replace("ab67616d00001e02", "ab67616d0000b273").replace("ab67616100005174", "ab6761610000e5eb")
}
fn gambar_asli(s: &str) -> String {
    #[cfg(feature = "uji")]
    if s.starts_with("http://127.0.0.1:") {
        return s.into();
    }
    let id = s.rsplit([':', '/']).next().unwrap_or("");
    if s.starts_with("https://") {
        let rumah = s[8..].split('/').next().unwrap_or("");
        let boleh = [".scdn.co", ".spotifycdn.com"].iter().any(|x| rumah.ends_with(x));
        return if boleh { s.replace("ab67616d00004851", "ab67616d00001e02") } else { String::new() };
    }
    if s.starts_with("spotify:image:") && id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return format!("https://i.scdn.co/image/{}", id.replace("ab67616d00004851", "ab67616d00001e02"));
    }
    if s.starts_with("spotify:mosaic:") {
        return s.split(':').nth(2).filter(|x| x.bytes().all(|c| c.is_ascii_hexdigit())).map_or(String::new(), |x| format!("https://i.scdn.co/image/{x}"));
    }
    String::new()
}
fn nama(v: &Value) -> String {
    daftar(v).iter().filter_map(|x| x.as_str().or(x["name"].as_str())).collect::<Vec<_>>().join(", ")
}
/// Satu baris untuk halaman: u = alamat Spotify, n = nama, a = artis atau pemilik, g = gambar.
fn butir(v: &Value) -> Option<Value> {
    let (u, n) = (t(v, "uri"), t(v, "name"));
    if !sah(u) || n.is_empty() {
        return None;
    }
    let mut a = nama(&v["artists"]);
    for k in ["artist", "author", "show_name"] {
        if a.is_empty() {
            a = t(v, k).into()
        }
    }
    let mut o = json!({"u": u, "n": n, "a": a, "g": gambar(t(v, "image"))});
    if let Some(m) = v["album"].as_str().or(v["album"]["name"].as_str()) {
        o["m"] = m.into()
    }
    if let Some(x) = v["added_at"].as_str().filter(|x| x.len() >= 10) {
        o["t"] = x[..10].into() // tanggal masuk playlist, cuma ada lewat Web API
    }
    if let Some(p) = v["position"].as_u64() {
        o["p"] = p.into() // nomor urut di playlist, dipakai saat menghapus
    }
    Some(o)
}
fn butiran(v: &Value) -> Vec<Value> {
    daftar(v).iter().filter_map(butir).collect()
}

/// Akun yang sedang masuk di Spotify. Diperiksa ulang tiap menit, jadi Halofy ikut kalau akunnya diganti di Spotify.
#[derive(Clone, Default)]
struct Akun {
    id: String,
    nama: String,
    paket: String,
    foto: String,
}
static AKUN: Mutex<Option<(Instant, Akun)>> = Mutex::new(None);
/// Akun terakhir yang dikenal, walau AKUN sedang dikosongkan.
static AKUN_LALU: Mutex<String> = Mutex::new(String::new());
fn akun() -> Result<Akun, String> {
    let a = akun_kini()?;
    let lalu = std::mem::replace(&mut *crate::data::kunci(&AKUN_LALU), a.id.clone());
    if !lalu.is_empty() && lalu != a.id {
        // Akunnya diganti di aplikasi Spotify: yang diingat dari akun lama tidak boleh ikut.
        lupakan_akun()
    }
    Ok(a)
}
fn akun_kini() -> Result<Akun, String> {
    let mut g = crate::data::kunci(&AKUN);
    if let Some((w, a)) = g.as_ref() {
        if w.elapsed() < Duration::from_secs(60) {
            return Ok(a.clone());
        }
    }
    let v = cli(&["me"])?;
    let id = t(&v, "username").to_string();
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-%".contains(&c)) {
        return Err("Log in to Spotify first.".into());
    }
    let lama = g.take().map(|x| x.1).filter(|a| a.id == id);
    let foto = match lama {
        Some(a) if !a.foto.is_empty() => a.foto,
        _ => cli(&["lookup", &format!("spotify:user:{id}")]).map(|v| gambar(t(&v["entities"][0], "image_url")).replace("ab67757000003b82", "ab6775700000ee85")).unwrap_or_default(),
    };
    let a = Akun { nama: Some(t(&v, "display_name")).filter(|n| !n.is_empty()).unwrap_or(&id).into(), id, paket: t(&v, "product").into(), foto };
    *g = Some((Instant::now(), a.clone()));
    Ok(a)
}
pub fn profil() -> String {
    jawab(akun().map(|a| json!({"id": a.id, "n": a.nama, "paket": a.paket, "g": a.foto}).to_string()))
}

// ---- Liked Songs
// `library contains` menjawab "ya" juga untuk lagu yang cuma ada di playlist, jadi yang benar-benar disukai
// dibaca langsung dari isi Liked Songs.
struct Suka {
    kapan: Instant,
    id: String,
    /// Alamat Liked Songs sebagai playlist.
    alamat: String,
    lagu: Vec<String>,
}
static SUKA: Mutex<Option<Suka>> = Mutex::new(None);
fn disukai<T>(f: impl FnOnce(&Suka) -> T) -> Result<T, String> {
    let id = akun()?.id;
    let mut g = crate::data::kunci(&SUKA);
    // Lewat Web API jatahnya terbatas: dibaca ulang lebih jarang, dan semuanya cuma kalau bagian atasnya berubah.
    let sabar = if soloist::nyala() { 180 } else { 20 };
    if let Some(s) = g.as_ref().filter(|s| s.id == id && s.kapan.elapsed() < Duration::from_secs(sabar)) {
        return Ok(f(s));
    }
    let u = format!("spotify:user:{id}:collection");
    // Kalau jumlah dan bagian atasnya masih sama, sisanya tidak perlu dibaca ulang.
    let mut awal = None;
    if let Some(s) = g.as_mut().filter(|s| s.id == id && (s.alamat == web::SUKA) == soloist::nyala()) {
        let v = cli(&["playlist", "get", &u, "--limit", if soloist::nyala() { "50" } else { "100" }, "--offset", "0"])?;
        let l = daftar(&v["tracks"]);
        if v["track_count"].as_u64() == Some(s.lagu.len() as u64) && l.iter().zip(&s.lagu).all(|(x, y)| t(x, "uri") == y) {
            s.kapan = Instant::now();
            return Ok(f(s));
        }
        awal = Some(v)
    }
    let (mut lagu, mut alamat) = (vec![], String::new());
    loop {
        let v = match awal.take() {
            Some(v) => v,
            None => cli(&["playlist", "get", &u, "--limit", "100", "--offset", &lagu.len().to_string()])?,
        };
        alamat = Some(t(&v, "uri")).filter(|x| sah(x)).map_or(alamat, String::from);
        let l = daftar(&v["tracks"]);
        lagu.extend(l.iter().map(|x| t(x, "uri").to_string()));
        if l.is_empty() || lagu.len() as u64 >= v["track_count"].as_u64().unwrap_or(0) || lagu.len() >= 10_000 {
            break;
        }
    }
    terapkan(&mut lagu);
    let s = Suka { kapan: Instant::now(), id, alamat, lagu };
    let r = f(&s);
    *g = Some(s);
    Ok(r)
}
pub fn lagu_suka() -> Result<Vec<String>, String> {
    disukai(|s| s.lagu.clone())
}
// ---- isi playlist sendiri, untuk tanda ceklis
struct IsiPl {
    u: String,
    versi: String,
    /// Boleh diubah: milik sendiri, atau playlist bersama.
    boleh: bool,
    lagu: Vec<String>,
}
static ISI: Mutex<Option<(String, Vec<IsiPl>)>> = Mutex::new(None);
fn berkas_isi() -> PathBuf {
    sistem().join("isi-playlist.json")
}
/// Lagu apa saja yang ada di playlist sendiri. Playlist yang versinya belum berubah tidak dibaca ulang.
pub fn isi_sendiri(l: Vec<String>) -> String {
    static SATU: Mutex<()> = Mutex::new(());
    let _satu = SATU.lock();
    jawab(akun().map(|a| {
        let web = soloist::nyala();
        let mut lama = match crate::data::kunci(&ISI).take() {
            Some((id, l)) if id == a.id => l,
            _ => {
                let v: Value = std::fs::read_to_string(berkas_isi()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                let v = if v["id"] == json!(a.id) { v["pl"].clone() } else { Value::Null };
                daftar(&v).iter().map(|x| IsiPl { u: t(x, "u").into(), versi: t(x, "v").into(), boleh: true, lagu: daftar(&x["l"]).iter().filter_map(|y| y.as_str().map(String::from)).collect() }).collect()
            }
        };
        let l: Vec<String> = l.into_iter().filter(|u| u.starts_with("spotify:playlist:") && sah(u)).take(300).collect();
        let baru: Mutex<Vec<(usize, IsiPl)>> = Mutex::new(vec![]);
        let ke = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| loop {
                    let i = ke.fetch_add(1, Ordering::Relaxed);
                    let Some(u) = l.get(i) else { break };
                    let ada = lama.iter().find(|x| x.u == *u);
                    if let Ok(Some(x)) = baca_isi(u, ada, web) {
                        crate::data::kunci(&baru).push((i, x))
                    }
                });
            }
        });
        for (_, x) in baru.into_inner().unwrap_or_default() {
            lama.retain(|y| y.u != x.u);
            lama.push(x)
        }
        lama.retain(|x| l.contains(&x.u));
        let pl: Vec<Value> = lama.iter().filter(|x| x.boleh).map(|x| json!({"u": x.u, "v": x.versi, "l": x.lagu})).collect();
        let o = json!({"id": a.id, "pl": pl}).to_string();
        let _ = simpan(&berkas_isi(), &o);
        *crate::data::kunci(&ISI) = Some((a.id, lama));
        o
    }))
}
/// None = yang lama masih berlaku.
fn baca_isi(u: &str, lama: Option<&IsiPl>, web: bool) -> Result<Option<IsiPl>, String> {
    if lama.is_some_and(|x| !x.boleh) {
        return Ok(None);
    }
    let baru = |versi: &str, boleh, lagu| Ok(Some(IsiPl { u: u.into(), versi: versi.into(), boleh, lagu }));
    let sama = |v: &str| !v.is_empty() && lama.is_some_and(|x| x.versi == v);
    if web {
        let Some((v, boleh)) = web::versi(u) else { return Ok(None) };
        return if !boleh { baru(&v, false, vec![]) } else if sama(&v) { Ok(None) } else { baru(&v, true, web::alamat_semua(u)?) };
    }
    let v = cli(&["playlist", "get", u, "--limit", "100", "--offset", "0"])?;
    if v["is_owned"] != true && v["collaborative"] != true {
        return baru("", false, vec![]);
    }
    let s = t(&v, "snapshot_id");
    if sama(s) {
        return Ok(None);
    }
    let mut l: Vec<String> = daftar(&v["tracks"]).iter().map(|x| t(x, "uri").to_string()).collect();
    if (l.len() as u64) < v["track_count"].as_u64().unwrap_or(0) {
        l = isi_alamat(u, 11_000)?
    }
    baru(s, true, l)
}

/// Akun atau mesin suaranya diganti: semua yang diingat dibuang.
pub fn mulai_lagi() {
    *crate::data::kunci(&AKUN) = None;
    web::mulai_lagi();
    lupakan_akun()
}
fn lupakan_akun() {
    *crate::data::kunci(&ISI) = None;
    *crate::data::kunci(&SUKA) = None;
    crate::data::kunci(&BARU).clear();
    lupa()
}
/// Perubahan yang baru saja dikirim. Isi Liked Songs dari Spotify telat sebentar, jadi yang ini didahulukan dulu.
static BARU: Mutex<Vec<(Instant, String, bool)>> = Mutex::new(Vec::new());
fn ingat_suka(u: &str, y: bool) {
    let mut b = crate::data::kunci(&BARU);
    b.retain(|x| x.1 != u);
    b.push((Instant::now(), u.into(), y));
    drop(b);
    if let Some(s) = crate::data::kunci(&SUKA).as_mut() {
        terapkan(&mut s.lagu)
    }
}
fn terapkan(l: &mut Vec<String>) {
    let mut b = crate::data::kunci(&BARU);
    b.retain(|x| x.0.elapsed() < Duration::from_secs(30));
    for (_, u, y) in b.iter() {
        match l.iter().position(|x| x == u) {
            Some(i) if !y => drop(l.remove(i)),
            None if *y => l.insert(0, u.clone()),
            _ => {}
        }
    }
}
/// Alamat yang dipakai untuk memutar: Liked Songs punya alamat sendiri.
fn alamat_putar(u: &str) -> String {
    if u.starts_with("spotify:playlist:") {
        if let Ok(Some(x)) = disukai(|s| (s.alamat == u).then(|| format!("spotify:user:{}:collection", s.id))) {
            return x;
        }
    }
    u.into()
}

fn simpanan() -> &'static Simpanan<String> {
    static S: OnceLock<Simpanan<String>> = OnceLock::new();
    S.get_or_init(|| Simpanan::baru(240))
}
fn jawab(r: Result<String, String>) -> String {
    r.unwrap_or_else(|e| json!({ "salah": e }).to_string())
}
pub fn cari(q: &str, jenis: &str) -> String {
    let q: String = q.trim().trim_start_matches('-').chars().filter(|c| !c.is_control()).take(120).collect();
    if q.trim().is_empty() {
        return "{}".into();
    }
    let jenis = if ["track", "album", "artist", "playlist", "show", "episode"].contains(&jenis) { jenis } else { "" };
    jawab(simpanan().ambil(&format!("cari {jenis} {}", q.to_lowercase()), || {
        let mut a = vec!["search", &q, "--limit", if jenis.is_empty() { "20" } else { "30" }];
        if !jenis.is_empty() {
            a.extend(["--type", jenis])
        }
        let v = cli(&a)?;
        Ok(json!({"lagu": butiran(&v["tracks"]), "artis": butiran(&v["artists"]), "album": butiran(&v["albums"]), "playlist": butiran(&v["playlists"]), "podcast": butiran(&v["shows"]), "episode": butiran(&v["episodes"])}).to_string())
    }))
}
pub fn antrean() -> String {
    jawab(cli(&["queue", "list"]).map(|v| {
        // i = urutan di antrean, q = ditambahkan sendiri oleh user (bukan lanjutan playlist)
        let l: Vec<Value> = daftar(&v["next_tracks"])
            .iter()
            .enumerate()
            .filter_map(|(i, x)| {
                let mut o = butir(x)?;
                o["i"] = i.into();
                o["q"] = (t(x, "provider") == "queue").into();
                Some(o)
            })
            .collect();
        json!({ "lagu": l }).to_string()
    }))
}
const SAMPUL_SUKA: &str = "https://misc.scdn.co/liked-songs/liked-songs-300.png";
/// Isi Your Library. Playlist di dalam folder ditaruh tepat di bawah foldernya: f = folder induk, lap = kedalamannya.
fn koleksi() -> Result<Vec<Value>, String> {
    let mut semua: Vec<Value> = vec![];
    while semua.len() < 1000 {
        let v = cli(&["library", "list", "--limit", "50", "--offset", &semua.len().to_string()])?;
        let l = daftar(&v["items"]);
        semua.extend_from_slice(l);
        if l.is_empty() || v["has_more"] != true {
            break;
        }
    }
    let folder = if semua.iter().any(|x| t(x, "type") == "folder") { cli(&["folder", "list", "--recursive"])? } else { Value::Null };
    let folder = daftar(&folder["items"]);
    let satu = |x: &Value, f: &str, lap: u64| {
        let mut o = if t(x, "type") == "folder" && sah_folder(t(x, "uri")) { json!({"u": t(x, "uri"), "n": t(x, "name"), "a": "", "g": ""}) } else { butir(x)? };
        o["f"] = f.into();
        o["lap"] = lap.into();
        Some(o)
    };
    let mut o = vec![];
    for x in &semua {
        o.extend(satu(x, "", 0));
        if t(x, "type") == "folder" {
            let Some(i) = folder.iter().position(|y| y["uri"] == x["uri"]) else { continue };
            let d = |y: &Value| y["depth"].as_u64().unwrap_or(1);
            let d0 = d(&folder[i]);
            o.extend(folder[i + 1..].iter().take_while(|y| d(y) > d0).filter_map(|y| satu(y, t(y, "parent_uri"), d(y) - d0)))
        }
    }
    Ok(o)
}
pub fn pustaka() -> String {
    jawab(koleksi().map(|mut l| {
        // Liked Songs cuma ada kalau memang ada lagu yang disukai, sama seperti di Spotify.
        if let Ok(Some(x)) = disukai(|s| (!s.lagu.is_empty() && sah(&s.alamat)).then(|| json!({"u": s.alamat, "n": "Liked Songs", "a": "", "g": SAMPUL_SUKA, "suka": s.lagu.len()}))) {
            l.retain(|y| y["u"] != x["u"]);
            l.insert(0, x)
        }
        json!({ "isi": l }).to_string()
    }))
}
/// Isi playlist atau album, 100 lagu sekali ambil.
pub fn isi(u: &str, mulai: usize) -> String {
    if !sah(u) {
        return "{}".into();
    }
    jawab(cli(&["playlist", "get", u, "--limit", "100", "--offset", &mulai.to_string()]).map(|v| json!({"n": t(&v, "name"), "jumlah": v["track_count"], "suka": t(&v, "name") == "Liked Songs" && disukai(|s| s.alamat == t(&v, "uri")).unwrap_or(false), "punya": v["is_owned"], "publik": v["is_public"], "pemilik": t(&v, "owner"), "ket": t(&v, "description"), "lagu": butiran(&v["tracks"])}).to_string()))
}
/// Gambar dan durasi untuk daftar yang datang tanpa gambar (antrean, isi playlist, pustaka).
pub fn rincian(u: &str) -> String {
    let mut l: Vec<&str> = u.split(',').filter(|x| sah(x)).take(50).collect();
    l.dedup();
    if l.is_empty() {
        return "{}".into();
    }
    jawab(simpanan().ambil(&format!("rinci {}", l.join(",")), || {
        let mut a = vec!["lookup"];
        a.extend(&l);
        a.extend(["--fields", "duration,content_ratings,total_plays,release_date"]);
        let v = cli(&a)?;
        let o: serde_json::Map<String, Value> = daftar(&v["entities"])
            .iter()
            .map(|e| {
                let m = |k: &str| daftar(&e["metadata"]).iter().find(|m| t(m, "field") == k).map_or(Value::Null, |m| m["value"].clone());
                let d = m("duration").as_str().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
                (t(e, "uri").to_string(), json!({"g": gambar(t(e, "image_url")), "d": d, "e": m("content_ratings").to_string().contains("EXPLICIT"), "m": t(&e["parent"], "name"),
                    "n": m("total_plays").as_str().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0), "r": m("release_date"), "j": t(e, "type")}))
            })
            .collect();
        Ok(Value::Object(o).to_string())
    }))
}

fn bersih(q: &str) -> String {
    q.trim().trim_start_matches('-').chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().to_string()
}
/// Keterangan lengkap satu lagu, album, artis, atau podcast untuk panel kanan dan kepala halaman.
pub fn info(u: &str) -> String {
    if !sah(u) {
        return "{}".into();
    }
    jawab(simpanan().ambil(&format!("info {u}"), || {
        let v = cli(&["lookup", u, "--fields", "duration,genres,monthly_listeners,total_plays,release_date,bpm,key,mode,copyright,content_ratings"])?;
        let e = daftar(&v["entities"]).first().cloned().ok_or("No details available.")?;
        let m: serde_json::Map<String, Value> = daftar(&e["metadata"]).iter().map(|x| (t(x, "field").to_string(), x["value"].clone())).collect();
        let a: Vec<Value> = daftar(&e["contributors"]).iter().filter(|x| sah(t(x, "uri"))).map(|x| json!({"u": t(x, "uri"), "n": t(x, "name")})).collect();
        let al = &e["parent"];
        Ok(json!({"u": u, "n": t(&e, "name"), "g": gambar_besar(t(&e, "image_url")), "d": t(&e, "description"), "a": a, "m": m,
            "al": if sah(t(al, "uri")) { json!({"u": t(al, "uri"), "n": t(al, "name")}) } else { Value::Null }})
        .to_string())
    }))
}
/// Lagu yang disukai dari satu artis, paling baru di atas.
pub fn suka_artis(n: &str) -> String {
    // Kuncinya dari isi Liked Songs, bukan jumlahnya: satu masuk dan satu keluar tetap dianggap berubah.
    jawab(simpanan().ambil(&format!("suka-artis {n} {:x}", md5::compute(disukai(|s| s.lagu.join(",")).unwrap_or_default())), || {
        let u = if soloist::nyala() { web::SUKA.into() } else { format!("spotify:user:{}:collection", akun()?.id) };
        let mut l: Vec<Value> = vec![];
        for i in (0..2000).step_by(100) {
            let v = cli(&["playlist", "get", &u, "--limit", "100", "--offset", &i.to_string()])?;
            let s = daftar(&v["tracks"]);
            l.extend(s.iter().filter(|x| nama_ada(&x["artists"], n)).filter_map(butir).map(|mut x| {
                x.as_object_mut().map(|x| x.remove("p"));
                x
            }));
            if s.is_empty() || i + 100 >= v["track_count"].as_u64().unwrap_or(0) as usize {
                break;
            }
        }
        Ok(json!({ "lagu": l }).to_string())
    }))
}
/// Album yang baru terbit dari artis yang sering didengar. Dihitung paling banyak dua kali sehari.
pub fn rilis(artis: &[String]) -> String {
    let id = match akun() {
        Ok(a) => a.id,
        Err(e) => return json!({ "salah": e }).to_string(),
    };
    let f = sistem().join("rilis.json");
    let (kini, kunci) = (crate::data::kini() / 1000, artis.join("|"));
    let lama: Value = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if lama["id"] == json!(id) && lama["artis"] == json!(kunci) && kini - lama["w"].as_i64().unwrap_or(0) < 43_200 {
        return json!({ "l": lama["l"] }).to_string();
    }
    let ke = AtomicUsize::new(0);
    let l: Mutex<Vec<(usize, Value)>> = Mutex::new(vec![]);
    let maks = if soloist::nyala() { 4 } else { 8 };
    std::thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| loop {
                let i = ke.fetch_add(1, Ordering::Relaxed);
                let Some(a) = artis.get(i).filter(|_| i < maks) else { break };
                let v: Value = serde_json::from_str(&cari(a, "album")).unwrap_or_default();
                let punya = daftar(&v["album"]).iter().filter(|x| t(x, "a").split(", ").any(|n| n.eq_ignore_ascii_case(a))).cloned();
                crate::data::kunci(&l).extend(punya.map(|x| (i, x)))
            });
        }
    });
    let l = l.into_inner().unwrap_or_default();
    let u: Vec<&str> = l.iter().map(|x| t(&x.1, "u")).collect();
    let mut o: Vec<(i64, Value)> = vec![];
    for c in u.chunks(50) {
        let r: Value = serde_json::from_str(&rincian(&c.join(","))).unwrap_or_default();
        for (_, x) in l.iter().filter(|x| c.contains(&t(&x.1, "u"))) {
            let umur = kini / 86_400 - crate::data::hari(t(&r[t(x, "u")], "r")).unwrap_or(0);
            if (-1..=120).contains(&umur) && !o.iter().any(|y| y.1["u"] == x["u"] || y.1["n"] == x["n"] && y.1["a"] == x["a"]) {
                o.push((umur, x.clone()))
            }
        }
    }
    o.sort_by_key(|x| x.0);
    let l: Vec<Value> = o.into_iter().take(20).map(|x| x.1).collect();
    if !u.is_empty() {
        let _ = simpan(&f, json!({"id": id, "artis": kunci, "w": kini, "l": l}).to_string());
    }
    json!({ "l": l }).to_string()
}
/// Episode terbaru dari podcast yang diikuti, paling lama sebulan.
pub fn episode_baru(l: &[String]) -> String {
    let o: Vec<Value> = std::thread::scope(|s| {
        l.iter().filter(|u| sah(u)).take(8).map(|u| s.spawn(move || {
            let v = cli(&["playlist", "get", u, "--limit", "2", "--offset", "0"]).ok()?;
            let mut x = daftar(&v["tracks"]).iter().find_map(butir)?;
            x.as_object_mut().map(|x| x.remove("p"));
            let r: Value = serde_json::from_str(&rincian(t(&x, "u"))).unwrap_or_default();
            let r = &r[t(&x, "u")];
            let umur = crate::data::kini() / 86_400_000 - crate::data::hari(t(r, "r"))?;
            if t(&x, "g").is_empty() {
                x["g"] = r["g"].clone()
            }
            (umur <= 30).then_some((umur, x))
        })).collect::<Vec<_>>().into_iter().filter_map(|x| x.join().ok().flatten()).collect::<Vec<_>>()
    }).into_iter().map(|x| x.1).collect();
    json!({ "l": o }).to_string()
}
/// Semua lagu yang ada di Liked Songs.
pub fn semua_suka() -> String {
    jawab(disukai(|s| json!(s.lagu).to_string()))
}
/// Mana saja yang sudah tersimpan di koleksi user.
pub fn tersimpan(u: &str) -> String {
    let l: Vec<&str> = u.split(',').filter(|x| sah(x)).take(20).collect();
    if l.is_empty() {
        return "{}".into();
    }
    let (lagu, lain): (Vec<&str>, Vec<&str>) = l.into_iter().partition(|x| x.starts_with("spotify:track:"));
    let mut o = serde_json::Map::new();
    let r = (|| {
        if !lain.is_empty() {
            let mut a = vec!["library", "contains"];
            a.extend(&lain);
            o.extend(cli(&a)?["contains"].as_object().cloned().unwrap_or_default())
        }
        if !lagu.is_empty() {
            disukai(|s| o.extend(lagu.iter().map(|x| (x.to_string(), s.lagu.iter().any(|y| y == x).into()))))?
        }
        Ok(())
    })();
    jawab(r.map(|_| Value::Object(o).to_string()))
}
/// Keterangan playlist tanpa isinya: punya sendiri atau bukan, keterangan, dan terbuka untuk umum atau tidak.
pub fn tentang(u: &str) -> String {
    if !sah(u) {
        return "{}".into();
    }
    jawab(cli(&["playlist", "get", u, "--no-tracks"]).map(|v| json!({"n": t(&v, "name"), "ket": t(&v, "description"), "punya": v["is_owned"], "publik": v["is_public"]}).to_string()))
}
/// Alamat gambar yang terbaru, tanpa simpanan.
pub fn gambar_baru(u: &str) -> String {
    if !sah(u) {
        return "{}".into();
    }
    jawab(cli(&["lookup", u]).map(|v| json!({"g": gambar_besar(t(&v["entities"][0], "image_url"))}).to_string()))
}
/// Sampul atau nama playlist berubah: yang tersimpan sudah usang.
pub fn lupa() {
    simpanan().kosongkan()
}
/// Buat playlist baru (u kosong) atau ubah yang sudah ada.
pub fn simpan_playlist(u: &str, nama: &str, ket: &str, publik: bool, gambar: Option<&std::path::Path>) -> String {
    let rapi = |s: &str, n: usize| s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_string();
    let mut o = json!({"name": rapi(nama, 100), "description": rapi(ket, 300), "public": publik});
    if let Some(g) = gambar {
        o["image_file"] = g.to_string_lossy().into()
    }
    o["op"] = if u.is_empty() { "playlist_create" } else { "playlist_update" }.into();
    if !u.is_empty() {
        if !sah(u) || !u.starts_with("spotify:playlist:") {
            return json!({"salah": "Unknown playlist."}).to_string();
        }
        o["playlist_uri"] = u.into()
    }
    jawab(rombongan(json!([o])).map(|l| json!({"u": t(&l[0], "uri"), "n": rapi(nama, 100)}).to_string()))
}
/// Isi satu playlist apa adanya, supaya nomor urutnya cocok (termasuk berkas dari laptop sendiri).
fn isi_alamat(u: &str, maks: usize) -> Result<Vec<String>, String> {
    if soloist::nyala() {
        return web::alamat_semua(u);
    }
    let mut l: Vec<String> = vec![];
    while l.len() < maks {
        let v = cli(&["playlist", "get", u, "--limit", "100", "--offset", &l.len().to_string()])?;
        let s = daftar(&v["tracks"]);
        l.extend(s.iter().map(|x| t(x, "uri").to_string()));
        if s.is_empty() || l.len() as u64 >= v["track_count"].as_u64().unwrap_or(0) {
            break;
        }
    }
    Ok(l)
}
fn buang_nomor(u: &str, l: &[String], n: &[usize]) -> Result<String, String> {
    if n.is_empty() {
        return Ok("{}".into());
    }
    if soloist::nyala() {
        return web::buang_banyak(u, l, n).map(|_| "{}".into());
    }
    rombongan(json!([{"op": "playlist_remove", "playlist_uri": u, "positions": n}])).map(|_| "{}".into())
}

// ---- radio dan saran lagu
/// Radio buatan Spotify untuk satu artis.
fn radio_artis(a: &str) -> Option<Value> {
    let q = bersih(a);
    let nama = format!("{q} Radio");
    let v = cli(&["search", &q, "--type", "artist", "--limit", "3"]).ok()?;
    pribadi(&v["top_recommendations"], &nama).or_else(|| pribadi(&cli(&["search", &nama, "--type", "playlist", "--limit", "10"]).ok()?, &nama))
}
/// Radio untuk satu lagu atau artis. Radio lagu dipastikan dulu: lagu itu ada di urutan teratasnya.
pub fn radio(u: &str, n: &str) -> String {
    if !sah(u) || soloist::nyala() {
        return json!({"salah": "Radio needs the Spotify app."}).to_string();
    }
    jawab(simpanan().ambil(&format!("radio {u}"), || {
        if !u.starts_with("spotify:track:") {
            return radio_artis(n).map(|x| json!({ "x": x, "artis": true }).to_string()).ok_or("Spotify has no radio for this artist yet.".into());
        }
        let nama = format!("{} Radio", bersih(n));
        let v = cli(&["search", &nama, "--type", "playlist", "--limit", "10"])?;
        let i: Value = serde_json::from_str(&info(u)).unwrap_or_default();
        let artis = t(&i["a"][0], "n").to_string();
        for x in daftar(&v["playlists"]).iter().filter(|x| t(x, "author") == "Spotify" && t(x, "name").trim().eq_ignore_ascii_case(&nama)).take(5) {
            let Ok(p) = cli(&["playlist", "get", t(x, "uri"), "--limit", "5"]) else { continue };
            let cocok = |y: &Value| t(y, "uri") == u || t(y, "name").eq_ignore_ascii_case(n) && !artis.is_empty() && nama_ada(&y["artists"], &artis);
            if daftar(&p["tracks"]).iter().any(cocok) {
                if let Some(b) = butir(x) {
                    return Ok(json!({"x": b, "artis": false}).to_string());
                }
            }
        }
        radio_artis(&artis).map(|x| json!({"x": x, "artis": true}).to_string()).ok_or("Spotify has no radio for this song yet.".into())
    }))
}
fn nama_ada(v: &Value, n: &str) -> bool {
    daftar(v).iter().any(|x| x.as_str().or(x["name"].as_str()).is_some_and(|a| a.eq_ignore_ascii_case(n)))
}
/// Lagu yang mungkin cocok untuk satu playlist, dari radio artis yang sering ada di sana. `ke` = giliran keberapa.
pub fn saran(artis: Vec<String>, sudah: Vec<String>, ke: usize) -> String {
    let web = soloist::nyala();
    let ada: std::collections::HashSet<&str> = sudah.iter().map(String::as_str).collect();
    let mut l: Vec<Vec<Value>> = vec![];
    let mut galat = None;
    for i in 0..artis.len().min(2) {
        let a = &artis[(ke * 2 + i) % artis.len()];
        let r = simpanan().ambil(&format!("saran {a}"), || {
            let v = if web {
                cli(&["search", &format!("artist:\"{}\"", bersih(a)), "--type", "track", "--limit", "30"])?["tracks"].clone()
            } else {
                let r = radio_artis(a).ok_or("no radio")?;
                cli(&["playlist", "get", t(&r, "u"), "--limit", "100"])?["tracks"].clone()
            };
            Ok(json!(butiran(&v)).to_string())
        });
        match r {
            Ok(s) => l.push(serde_json::from_str::<Vec<Value>>(&s).unwrap_or_default()),
            Err(e) => galat = Some(e),
        }
    }
    if let (true, Some(_)) = (l.is_empty(), galat) {
        return json!({"salah": "Couldn't find recommendations right now."}).to_string();
    }
    let mut o: Vec<Value> = vec![];
    let banyak = l.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..banyak {
        for d in &l {
            // Giliran berikutnya mulai dari lagu yang lain.
            let Some(x) = (!d.is_empty() && i < d.len()).then(|| &d[(i + ke * 7) % d.len()]) else { continue };
            let u = t(x, "u");
            if u.starts_with("spotify:track:") && !ada.contains(u) && !o.iter().any(|y| y["u"] == x["u"] || y["n"] == x["n"] && y["a"] == x["a"]) && o.len() < 10 {
                let mut x = x.clone();
                x.as_object_mut().map(|x| x.remove("p"));
                o.push(x)
            }
        }
    }
    json!({ "lagu": o }).to_string()
}
/// Satu lagu untuk diselipkan smart shuffle: dari artis lagu yang jalan, tapi belum ada di playlistnya.
pub fn sisipan(asal: &str, artis: Vec<String>, mut sudah: Vec<String>) -> String {
    if sah(asal) && !asal.contains(":artist:") {
        let l = simpanan().ambil(&format!("isi-alamat {asal}"), || isi_alamat(asal, 2000).map(|l| json!(l).to_string()));
        sudah.extend(l.ok().and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok()).unwrap_or_default())
    }
    let ke = jam() as usize / 60 % 5;
    let v: Value = serde_json::from_str(&saran(artis, sudah, ke)).unwrap_or_default();
    match v["lagu"][0]["u"].as_str() {
        Some(x) => json!({ "u": x }).to_string(),
        None => json!({"salah": v["salah"].as_str().unwrap_or("No recommendations for this song yet.")}).to_string(),
    }
}
/// Alamat semua lagu di album atau playlist.
pub fn alamat_isi(u: &str) -> String {
    if !sah(u) {
        return "{}".into();
    }
    jawab(alamat_lagu(u, 10_000).map(|l| json!({ "l": l }).to_string()))
}
/// Semua lagu di satu playlist atau album, paling banyak `maks`.
fn alamat_lagu(u: &str, maks: usize) -> Result<Vec<String>, String> {
    let mut l = vec![];
    for i in (0..maks).step_by(100) {
        let v = cli(&["playlist", "get", u, "--limit", "100", "--offset", &i.to_string()])?;
        l.extend(daftar(&v["tracks"]).iter().map(|x| t(x, "uri").to_string()).filter(|x| sah(x)));
        if i + 100 >= v["track_count"].as_u64().unwrap_or(0) as usize {
            break;
        }
    }
    l.truncate(maks);
    if l.is_empty() { Err("There are no songs to add.".into()) } else { Ok(l) }
}
const BERUBAH: &str = "This playlist just changed. Open it again first.";
const JAUH: &str = "In long playlists, songs can only move within 100 songs of the top or bottom.";
/// Menaruh satu lagu sebelum nomor `ke` di playlist berisi `n` lagu; `dari` = nomor lamanya kalau dipindah.
/// Alat Spotify cuma bisa menambah di paling atas atau paling bawah, jadi lagu di antara tempat baru dan ujung terdekat ikut disusun ulang.
/// Hasilnya: ditambah di atas atau tidak, isi tambahannya (None = lagu yang dipindah), dan nomor lama yang dibuang sesudahnya.
fn rencana(n: usize, dari: Option<usize>, ke: usize) -> (bool, Vec<Option<usize>>, Vec<usize>) {
    let ke = ke.min(n);
    let mut atas: Vec<_> = (0..ke).filter(|p| Some(*p) != dari).map(Some).collect();
    let mut bawah: Vec<_> = (ke..n).filter(|p| Some(*p) != dari).map(Some).collect();
    let di_atas = atas.len() < bawah.len();
    let blok = if di_atas {
        atas.push(None);
        atas
    } else {
        bawah.insert(0, None);
        bawah
    };
    let geser = if di_atas { blok.len() } else { 0 };
    let mut buang: Vec<usize> = blok.iter().flatten().copied().chain(dari).map(|p| p + geser).collect();
    buang.sort();
    (di_atas, blok, buang)
}
/// Jalankan rencana di atas. Yang lama baru dibuang sesudah yang baru terbukti masuk semua, jadi lagunya tidak bisa hilang.
fn susun(u: &str, l: &str, dari: Option<usize>, ke: usize) -> Result<String, String> {
    if soloist::nyala() {
        return web::susun(u, l, dari, ke);
    }
    let baca = |mulai: usize, n: usize| -> Result<(Vec<String>, usize), String> {
        let v = cli(&["playlist", "get", u, "--limit", &n.max(1).to_string(), "--offset", &mulai.to_string()])?;
        let mut s: Vec<String> = daftar(&v["tracks"]).iter().map(|x| t(x, "uri").to_string()).collect();
        s.truncate(n);
        Ok((s, v["track_count"].as_u64().unwrap_or(0) as usize))
    };
    let (s, n) = baca(dari.unwrap_or(0), 1)?;
    if dari.is_some() && s.first().map(String::as_str) != Some(l) {
        return Err(BERUBAH.into());
    }
    let (atas, blok, buang) = rencana(n, dari, ke);
    if blok.len() > 100 {
        return Err(JAUH.into());
    }
    let (a, b) = (blok.iter().flatten().min().copied().unwrap_or(0), blok.iter().flatten().max().map_or(0, |b| b + 1));
    let mut lama = vec![];
    // Bisa 101 baris kalau lagu yang dipindah ada di tengah potongan itu.
    while a + lama.len() < b {
        let (s, _) = baca(a + lama.len(), (b - a - lama.len()).min(100))?;
        if s.is_empty() {
            return Err(BERUBAH.into());
        }
        lama.extend(s)
    }
    let baru: Vec<&str> = blok.iter().map(|p| p.map_or(l, |p| &lama[p - a])).collect();
    if !baru.iter().all(|x| sah(x)) {
        return Err("Songs from your own files can't be moved here.".into());
    }
    let mut tambah = json!({"op": "playlist_add", "playlist_uri": u, "track_uris": baru});
    if atas {
        tambah["position"] = json!(0)
    }
    rombongan(json!([tambah]))?;
    let (s, kini) = baca(if atas { 0 } else { n }, baru.len())?;
    if kini != n + baru.len() || s != baru {
        catat(format!("urutan tidak cocok: {n} + {} jadi {kini}", baru.len()));
        return Err("Spotify didn't finish the move. Check this playlist for duplicates.".into());
    }
    if buang.is_empty() {
        return Ok("{}".into());
    }
    if let Err(e) = rombongan(json!([{"op": "playlist_remove", "playlist_uri": u, "positions": buang}])) {
        // Kembalikan seperti semula: buang yang barusan ditambah.
        let awal = if atas { 0 } else { n };
        let _ = rombongan(json!([{"op": "playlist_remove", "playlist_uri": u, "positions": (awal..awal + baru.len()).collect::<Vec<_>>()}]));
        return Err(e);
    }
    Ok("{}".into())
}
/// Dengar bareng (Jam) yang sedang berjalan.
fn jam_bareng() -> Value {
    let Ok(v) = cli(&["jam", "status"]) else { return Value::Null };
    let kunci = t(&v, "join_token");
    let kunci = if kunci.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c)) { kunci } else { "" };
    json!({"aktif": v["active"], "tuan": v["is_session_owner"], "kunci": kunci, "orang": daftar(&v["members"]).iter().map(|m| t(m, "display_name")).collect::<Vec<_>>()})
}
pub fn perangkat() -> String {
    let jam = std::thread::spawn(jam_bareng);
    jawab(cli(&["devices", "list"]).map(|v| {
        let l: Vec<Value> = daftar(&v["devices"]).iter().map(|d| json!({"id": t(d, "device_id"), "n": t(d, "name"), "j": t(d, "device_type"), "ini": d["is_self"], "aktif": d["is_active"]})).collect();
        json!({ "alat": l, "jam": jam.join().unwrap_or(Value::Null) }).to_string()
    }))
}
/// Playlist buatan Spotify khusus untuk akun ini (Daily Mix, Discover Weekly, dan sejenisnya).
fn pribadi(v: &Value, nama: &str) -> Option<Value> {
    daftar(&v["playlists"])
        .iter()
        .find(|x| {
            let id = t(x, "uri").rsplit(':').next().unwrap_or("");
            t(x, "author") == "Spotify" && (id.starts_with("37i9dQZF1E") || id.starts_with("37i9dQZEVX")) && t(x, "name").trim().eq_ignore_ascii_case(nama)
        })
        .and_then(butir)
}
fn jam() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
/// Log out: simpanan beranda akunnya dibuang.
pub fn lupakan_beranda() {
    let _ = std::fs::remove_file(sistem().join("beranda-akun.json"));
    let _ = std::fs::remove_file(berkas_isi());
    let _ = std::fs::remove_file(sistem().join("rilis.json"));
}
/// Isi beranda: playlist pribadi, mix, artis, radio, dan podcast. a = artis yang paling sering ada di playlist user, dipisah |.
/// Hasilnya disimpan 6 jam supaya beranda langsung penuh waktu dibuka lagi.
pub fn beranda(a: &str) -> String {
    static SATU: Mutex<()> = Mutex::new(());
    let _satu = SATU.lock();
    let web = soloist::nyala();
    let artis: Vec<String> = a.split('|').map(bersih).filter(|x| !x.is_empty() && !web).take(8).collect();
    let id = akun().map(|a| a.id).unwrap_or_default();
    let f = sistem().join(if web { "beranda-akun.json" } else { "beranda.json" });
    let lama: Value = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let lama = if lama["id"] == json!(id) { lama } else { Value::Null }; // akun lain, isinya juga lain
    if lama["a"] == json!(artis) && jam().saturating_sub(lama["w"].as_u64().unwrap_or(0)) < 6 * 3600 {
        return lama["isi"].to_string();
    }
    if web {
        return match web::beranda() {
            Ok(v) => {
                let o = json!({"untuk": butiran(&v["lagu"]), "mix": butiran(&v["sering"]), "artis": butiran(&v["artis"]), "radio": butiran(&v["terakhir"]), "podcast": []});
                let _ = simpan(&f, json!({"w": jam(), "id": id, "a": artis, "isi": o}).to_string());
                o.to_string()
            }
            Err(_) if lama["isi"].is_object() => lama["isi"].to_string(),
            Err(e) => json!({ "salah": e }).to_string(),
        };
    }
    // (kelompok, kata cari, jenis, jumlah)
    let mut l: Vec<(&str, String, &str, &str)> = vec![("harian", "Daily Mix".into(), "playlist", "10")];
    l.extend(["Discover Weekly", "Release Radar", "On Repeat", "Repeat Rewind"].map(|n| ("untuk", n.to_string(), "playlist", "4")));
    l.extend(artis.iter().take(6).map(|n| ("mix", format!("{n} Mix"), "playlist", "5")));
    l.extend(["Hip Hop Mix", "R&B Mix", "Chill Mix", "Pop Mix", "Moody Mix", "Happy Mix"].map(|n| ("mix", n.to_string(), "playlist", "8")));
    l.extend(artis.iter().map(|n| ("artis", n.clone(), "artist", "1")));
    l.push(("podcast", "podcast indonesia".into(), "show", "14"));
    let hasil = Mutex::new(vec![Value::Null; l.len()]);
    // Yang gagal dicoba sekali lagi, dengan lebih pelan.
    for banyak in [5, 2] {
        let ke = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..banyak {
                s.spawn(|| loop {
                    let i = ke.fetch_add(1, Ordering::Relaxed);
                    let Some((_, q, j, n)) = l.get(i) else { break };
                    if !crate::data::kunci(&hasil)[i].is_null() {
                        continue;
                    }
                    if let Ok(v) = cli(&["search", q, "--type", j, "--limit", n]) {
                        crate::data::kunci(&hasil)[i] = v
                    }
                });
            }
        });
        if crate::data::kunci(&hasil).iter().all(|v| !v.is_null()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
    let hasil = hasil.into_inner().unwrap_or_default();
    let mut o = json!({"untuk": [], "mix": [], "artis": [], "radio": [], "podcast": []});
    let mut taruh = |k: &str, v: Option<Value>| {
        if let (Some(v), Some(l)) = (v, o[k].as_array_mut()) {
            if !l.iter().any(|x| x["u"] == v["u"]) {
                l.push(v)
            }
        }
    };
    for ((k, q, ..), v) in l.iter().zip(&hasil) {
        match *k {
            "harian" => (1..=6).for_each(|i| taruh("untuk", pribadi(v, &format!("Daily Mix {i}")))),
            "artis" => {
                taruh("artis", daftar(&v["artists"]).first().filter(|x| t(x, "name").eq_ignore_ascii_case(q)).and_then(butir));
                let r = json!({"playlists": v["top_recommendations"]["playlists"]});
                taruh("radio", pribadi(&r, &format!("{q} Radio")))
            }
            "podcast" => butiran(&v["shows"]).into_iter().for_each(|x| taruh("podcast", Some(x))),
            k => taruh(k, pribadi(v, q)),
        }
    }
    if o["untuk"].as_array().is_none_or(|x| x.is_empty()) {
        // Spotify belum siap: pakai yang lama kalau ada.
        return if lama["isi"].is_object() { lama["isi"].to_string() } else { json!({"salah": "Spotify isn't ready yet."}).to_string() };
    }
    // Masih ada yang gagal: bagian yang kosong diisi dari simpanan lama, dan dimuat lagi 5 menit kemudian.
    let kurang = hasil.iter().any(|v| v.is_null());
    if kurang {
        for k in ["mix", "artis", "radio", "podcast"] {
            if o[k].as_array().is_none_or(|x| x.is_empty()) && lama["isi"][k].is_array() {
                o[k] = lama["isi"][k].clone()
            }
        }
    }
    let w = if kurang { jam().saturating_sub(6 * 3600 - 280) } else { jam() };
    let _ = simpan(&f, json!({"w": w, "id": id, "a": artis, "isi": o}).to_string());
    if kurang {
        o["kurang"] = json!(true)
    }
    o.to_string()
}
/// Lagu yang sedang diputar: alamatnya, dan apakah ada di Liked Songs.
pub fn sekarang() -> String {
    jawab(cli(&["now-playing"]).and_then(|v| {
        let k = &v["currently_playing"];
        let u = t(k, "uri");
        if !sah(u) {
            return Ok("{}".into());
        }
        // Kalau daftar sukanya belum bisa dibaca, hatinya dibiarkan kosong; jangan pernah menebak.
        let suka = disukai(|s| s.lagu.iter().any(|x| x == u)).unwrap_or(false);
        Ok(json!({"u": u, "n": t(k, "name"), "suka": suka, "dari": t(k, "context_description")}).to_string())
    }))
}
pub fn volume() -> String {
    if soloist::nyala() {
        return json!({"v": soloist::volume()}).to_string();
    }
    jawab(cli(&["devices", "list"]).map(|v| {
        let d = daftar(&v["devices"]);
        let a = d.iter().find(|x| x["is_active"] == true).or_else(|| d.iter().find(|x| x["is_self"] == true));
        json!({"v": a.map(|x| x["volume"].clone())}).to_string()
    }))
}
/// Perubahan yang langsung masuk ke akun Spotify: playlist, suka, antrean, volume.
/// u = playlist, l = lagu, n = nama atau nilai, i = nomor urut.
pub fn atur(a: &str, u: &str, l: &str, n: &str, i: usize) -> String {
    let (pl, lagu, episode) = (sah(u) && u.starts_with("spotify:playlist:"), sah(l) && l.starts_with("spotify:track:"), sah(l) && l.starts_with("spotify:episode:"));
    let nama: String = n.trim().trim_start_matches('-').chars().filter(|c| !c.is_control()).take(100).collect();
    let no = i.to_string();
    let salah = |e: &str| Err(e.to_string());
    let r = jawab(match a {
        // n = letaknya di playlist; kosong berarti paling bawah.
        "tambah" if pl && (lagu || episode) => match n.parse::<usize>() {
            Ok(ke) => match susun(u, l, None, ke) {
                // Terlalu jauh dari ujung: taruh paling bawah saja daripada tidak masuk.
                Err(e) if e == JAUH => ubah(&["playlist", "add", u, l]),
                r => r,
            },
            Err(_) => ubah(&["playlist", "add", u, l]),
        },
        // Pindahkan lagu nomor i ke sebelum nomor n.
        "urutkan" if pl && (lagu || episode) => match n.parse::<usize>() {
            Ok(ke) => susun(u, l, Some(i), ke),
            Err(_) => salah("This playlist just changed. Open it again first."),
        },
        // Semua lagu dari u: ke playlist l, atau ke antrean.
        "antresemua" if sah(u) => alamat_lagu(u, 50).and_then(|s| {
            for x in &s {
                ubah(&["queue", "add", x])?;
            }
            Ok(json!({ "jumlah": s.len() }).to_string())
        }),
        // l = beberapa lagu, dipisah koma.
        "tambahbanyak" if pl => {
            let s: Vec<&str> = l.split(',').filter(|x| sah(x)).collect();
            let ops: Vec<Value> = s.chunks(100).map(|c| json!({"op": "playlist_add", "playlist_uri": u, "track_uris": c})).collect();
            if ops.is_empty() { salah("These songs can't be added.") } else { rombongan(ops.into()).map(|_| json!({ "jumlah": s.len() }).to_string()) }
        }
        // Buang lagu itu dari playlist, di mana pun letaknya.
        "cabut" if pl => isi_alamat(u, 11_000).and_then(|s| {
            let n: Vec<usize> = s.iter().enumerate().filter(|x| l.split(',').any(|y| y == x.1)).map(|x| x.0).collect();
            buang_nomor(u, &s, &n)
        }),
        // n = nomor urutnya, sejajar dengan l.
        "buangbanyak" if pl => isi_alamat(u, 11_000).and_then(|s| {
            let mut p: Vec<usize> = n.split(',').filter_map(|x| x.parse().ok()).collect();
            if p.is_empty() || p.len() != l.split(',').count() || p.iter().zip(l.split(',')).any(|(p, y)| s.get(*p).map(String::as_str) != Some(y)) {
                return Err(BERUBAH.into());
            }
            p.sort();
            buang_nomor(u, &s, &p)
        }),
        // Diputar sesudah lagu ini, urutannya tetap.
        "berikutbanyak" => l.split(',').filter(|x| sah(x)).take(50).collect::<Vec<_>>().into_iter().rev().try_for_each(|x| depan(x, false)).map(|_| "{}".into()),
        "antrebanyak" => l.split(',').filter(|x| sah(x)).take(100).try_for_each(|x| ubah(&["queue", "add", x]).map(drop)).map(|_| "{}".into()),
        // Kosongkan yang ditambahkan sendiri; lanjutan playlistnya tidak tersentuh.
        "antrebersih" => cli(&["queue", "list"]).and_then(|v| {
            let l = daftar(&v["next_tracks"]);
            for i in (0..l.len()).rev().filter(|i| t(&l[*i], "provider") == "queue") {
                ubah(&["queue", "remove", &i.to_string()])?;
            }
            Ok("{}".into())
        }),
        "sukabanyak" => {
            let s: Vec<&str> = l.split(',').filter(|x| sah(x)).collect();
            let r = s.chunks(40).try_for_each(|c| {
                let mut a = vec!["library", if n == "1" { "add" } else { "remove" }];
                a.extend(c);
                ubah(&a).map(drop)
            });
            if r.is_ok() {
                s.iter().rev().for_each(|x| ingat_suka(x, n == "1"))
            }
            r.map(|_| "{}".into())
        }
        "hapuspl" if pl => ubah(&["library", "remove", u]),
        // Folder: u = foldernya (kosong atau "root" = paling luar), l = playlist yang dipindah.
        "folderbaru" if !nama.is_empty() => rombongan(json!([{"op": "folder_create", "name": nama}])).and_then(|r| {
            let f = t(&r[0], "uri").to_string();
            if sah(l) && sah_folder(&f) {
                rombongan(json!([{"op": "folder_move", "uris": [l], "destination_folder_uri": f}]))?;
            }
            Ok(json!({ "u": f }).to_string())
        }),
        "foldernama" if sah_folder(u) && !nama.is_empty() => rombongan(json!([{"op": "folder_rename", "folder_uri": u, "name": nama}])).map(|_| "{}".into()),
        "folderhapus" if sah_folder(u) => rombongan(json!([{"op": "folder_remove", "folder_uri": u, "keep_contents": true}])).map(|_| "{}".into()),
        "folderpindah" if sah(l) && (sah_folder(u) || u == "root") => rombongan(json!([{"op": "folder_move", "uris": [l], "destination_folder_uri": u}])).map(|_| "{}".into()),
        "laju" if n.parse::<f32>().is_ok_and(|x| (0.5..=2.0).contains(&x)) => ubah(&["speed", n]),
        "jam" if ["create", "leave", "end"].contains(&n) => ubah(&["jam", n]),
        "buang" if pl && (lagu || episode) => {
            // Pastikan nomor itu memang lagu yang dimaksud; playlist bisa saja baru diubah dari tempat lain.
            match cli(&["playlist", "get", u, "--limit", "1", "--offset", &no]) {
                Ok(v) if t(&v["tracks"][0], "uri") == l => ubah(&["playlist", "remove", u, "--positions", &no]),
                Ok(_) => salah("This playlist just changed. Open it again first."),
                Err(e) => Err(e),
            }
        }
        "suka" if sah(l) => {
            let r = ubah(&["library", if n == "1" { "add" } else { "remove" }, l]);
            if r.is_ok() && lagu {
                ingat_suka(l, n == "1")
            }
            r
        }
        // Buka profil atau halaman lain di aplikasi Spotify, misalnya untuk ganti akun.
        "spotify" => akun().and_then(|a| ubah(&["navigate", &format!("spotify:user:{}", a.id)])),
        "antre" if lagu || episode => ubah(&["queue", "add", l]),
        "berikut" if lagu => depan(l, false).map(|_| "{}".into()),
        // antrepindah: n = urutan barunya.
        "antrebuang" | "antrenaik" | "antrepindah" if sah(l) => match cli(&["queue", "list"]) {
            Ok(v) if t(&v["next_tracks"][i], "uri") == l => {
                let ke = n.parse::<usize>().unwrap_or(0).to_string();
                ubah(&if a == "antrebuang" { vec!["queue", "remove", &no] } else { vec!["queue", "move", &no, &ke] })
            }
            Ok(_) => salah("The queue just changed. Try again."),
            Err(e) => Err(e),
        },
        "pindahalat" if !n.is_empty() && n.len() < 80 && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') && !n.starts_with('-') => ubah(&["devices", "transfer", n]),
        "volume" if i <= 100 => ubah(&["volume", &format!("{:.2}", i as f32 / 100.0)]),
        _ => salah("Unknown command."),
    });
    web::lupa_versi(u);
    web::lupa_versi(l);
    r
}
fn ubah(a: &[&str]) -> Result<String, String> {
    cli_teks(a).map(|_| "{}".into())
}

/// Putar pilihan user di Spotify. Lagu diselipkan paling depan di antrean lalu dilompati ke situ,
/// jadi playlist yang tadi jalan tetap lanjut sesudahnya. Kalau lagunya dipilih dari playlist lain (`dari`),
/// sesudahnya yang lanjut playlist itu.
pub fn putar(p: &Pusat, u: &str, dari_antrean: bool, dari: &str) -> String {
    if !sah(u) {
        return json!({"salah": "Unknown song."}).to_string();
    }
    let d = crate::data::kunci(&p.data).clone();
    if d.iklan > 0 {
        return json!({"salah": "Wait for the ad to finish first."}).to_string();
    }
    if soloist::nyala() {
        let r = web::putar(p, u, dari_antrean, if sah(dari) { dari } else { "" });
        if let Err(e) = &r {
            catat(format!("gagal memutar: {e}"))
        }
        return jawab(r.map(|_| "{}".into()));
    }
    let (tujuan, asal) = (alamat_putar(u), if sah(dari) { alamat_putar(dari) } else { String::new() });
    let langsung = || cli(&["play", &tujuan]).map(drop);
    let kosong = d.status == "NONE" || d.title.is_empty();
    let r = if !u.starts_with("spotify:track:") {
        langsung()
    } else if sah(dari) && !dari.starts_with("spotify:track:") {
        pindah(u, &asal).or_else(|_| langsung())
    } else if kosong {
        langsung()
    } else {
        selipkan(p, u, dari_antrean, d.status == "PLAYING").or_else(|_| langsung())
    };
    if let Err(e) = &r {
        catat(format!("gagal memutar: {e}"))
    }
    jawab(r.map(|_| "{}".into()))
}
/// Letakkan lagu di urutan pertama antrean.
fn depan(u: &str, dari_antrean: bool) -> Result<(), String> {
    if !dari_antrean {
        cli(&["queue", "add", u])?;
    }
    let v = cli(&["queue", "list"])?;
    let l = daftar(&v["next_tracks"]);
    // Kalau ditambahkan barusan, letaknya di ujung bagian "queue"; kalau dipilih dari antrean, yang paling dekat.
    let i = if dari_antrean { l.iter().position(|x| t(x, "uri") == u) } else { l.iter().rposition(|x| t(x, "uri") == u && t(x, "provider") == "queue") };
    let i = i.ok_or("not in the queue")?;
    if i > 0 {
        cli(&["queue", "move", &i.to_string(), "0"])?;
    }
    Ok(())
}
fn selipkan(p: &Pusat, u: &str, dari_antrean: bool, jalan: bool) -> Result<(), String> {
    depan(u, dari_antrean)?;
    if jalan {
        let _ = crate::data::kunci(&p.tombol).send("next".into()); // lewat Windows, lebih cepat daripada spotify_cli
        return Ok(());
    }
    cli(&["next"])?;
    cli(&["play"]).map(drop)
}
/// Ganti ke playlist atau album lain, tapi mulai dari lagu yang dipilih.
/// spotify_cli tidak bisa memulai dari tengah, jadi playlistnya dijalankan lalu dilompati selagi suaranya dibisukan sekejap.
fn pindah(u: &str, dari: &str) -> Result<(), String> {
    let _senyap = crate::suara::Senyap::baru();
    cli(&["play", dari])?;
    let main = |u: &str| cli(&["queue", "list"]).is_ok_and(|v| t(&v["currently_playing"], "uri") == u);
    let v = cli(&["queue", "list"])?;
    if t(&v["currently_playing"], "uri") == u {
        return Ok(()); // kebetulan lagu pertama
    }
    if daftar(&v["next_tracks"]).iter().any(|x| t(x, "provider") == "queue") {
        depan(u, false)?;
    } else {
        cli(&["queue", "add", u])?;
    }
    for _ in 0..6 {
        // Sesaat setelah ganti playlist, Spotify menolak dilompati; dicoba lagi. Kalau sudah diterima, cukup ditunggu.
        if cli(&["next"]).is_ok() {
            return if (0..4).any(|_| main(u)) { Ok(()) } else { Err("the song didn't change".into()) };
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("the song didn't change".into())
}
#[cfg(test)]
mod uji_cari {
    /// Semua kemungkinan pemindahan di playlist kecil harus berakhir dengan urutan yang benar.
    #[test]
    fn urutan_benar() {
        for n in 0..9usize {
            for ke in 0..=n {
                for dari in std::iter::once(None).chain((0..n).map(Some)) {
                    let mut harap: Vec<usize> = (0..n).filter(|p| Some(*p) != dari).collect();
                    let x = dari.unwrap_or(99);
                    harap.insert(ke - dari.is_some_and(|d| d < ke) as usize, x);
                    let (atas, blok, buang) = super::rencana(n, dari, ke);
                    let mut l: Vec<usize> = (0..n).collect();
                    let b: Vec<usize> = blok.iter().map(|p| p.unwrap_or(x)).collect();
                    if atas { l.splice(0..0, b); } else { l.extend(b) }
                    let l: Vec<usize> = l.into_iter().enumerate().filter(|(i, _)| !buang.contains(i)).map(|(_, y)| y).collect();
                    assert_eq!(l, harap, "n {n} dari {dari:?} ke {ke}");
                }
            }
        }
    }
}
