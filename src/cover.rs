// Mencari cover versi besar di iTunes dan Deezer barengan; yang menjawab duluan dipakai duluan. Halaman yang memastikan gambarnya sama dengan cover dari Spotify.
use crate::data::{agen, kunci, sandi, sistem, Data, Simpanan};
use crate::lirik::{artis_utama, clean, norm};
use regex::Regex;
use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::Duration;

pub struct Gambar {
    pub isi: Vec<u8>,
}
#[derive(Clone)]
struct Item {
    url: String,
    pas: bool,
}
struct Calon {
    artist: String,
    title: String,
    album: String,
    url: String,
}

fn get(u: &str) -> Result<ureq::Response, String> {
    agen().get(u).timeout(Duration::from_secs(8)).call().map_err(|e| e.to_string())
}
static SINGLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i) - (single|ep)$").unwrap());
static EDISI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(edition|version|explicit)(?-u:\b)").unwrap());
/// Nama album dibandingkan lengkap dengan edisinya: versi biasa dan Deluxe sering bergambar hampir sama tapi bukan cover yang sama.
fn edisi(a: &str) -> String {
    EDISI.replace_all(&norm(&SINGLE.replace(a, "")), "").split_whitespace().collect::<Vec<_>>().join(" ")
}
fn rank(list: Vec<Calon>, s: &Data) -> Vec<Item> {
    let (ed, t, al) = (edisi(&s.album), norm(&clean(&s.title)), norm(&clean(&s.album)));
    let artis = norm(&s.artist);
    let a = artis.split(' ').next().unwrap_or("");
    let mut l: Vec<(i32, Item)> = list
        .into_iter()
        .filter(|x| !x.url.is_empty() && norm(&x.artist).contains(a))
        .map(|x| {
            let pas = !ed.is_empty() && edisi(&x.album) == ed;
            let xa = norm(&clean(&SINGLE.replace(&x.album, "")));
            let n = if pas { -4 } else { 0 } + if xa == al { 0 } else if xa.contains(&al) || al.contains(&xa) { 1 } else { 3 } + if norm(&clean(&x.title)) == t { 0 } else { 2 };
            (n, Item { url: x.url, pas })
        })
        .collect();
    l.sort_by_key(|x| x.0);
    let mut o: Vec<Item> = vec![];
    for (_, x) in l {
        if o.len() < 4 && !o.iter().any(|y| y.url == x.url) {
            o.push(x)
        }
    }
    o
}
fn load(u: &str) -> Result<Arc<Gambar>, String> {
    static FILES: LazyLock<Simpanan<Arc<Gambar>>> = LazyLock::new(|| Simpanan::baru(24));
    let host = u.strip_prefix("https://").and_then(|x| x.split('/').next()).unwrap_or("");
    if !host.ends_with(".mzstatic.com") && !host.ends_with(".dzcdn.net") {
        return Err("alamat cover tidak dikenal".into());
    }
    FILES.ambil(u, || {
        let r = get(u)?;
        let mut isi = vec![];
        r.into_reader().take(20_000_000).read_to_end(&mut isi).map_err(|e| e.to_string())?;
        Ok(Arc::new(Gambar { isi }))
    })
}
/// Cover dari server Spotify. Yang diminta besar = ukuran aslinya, selain itu 640 titik.
fn alamat(u: &str, besar: bool) -> Option<String> {
    let id = u.strip_prefix("https://i.scdn.co/image/ab67616d").filter(|x| x.len() == 32 && x.bytes().all(|c| c.is_ascii_hexdigit()))?;
    Some(format!("https://i.scdn.co/image/ab67616d{}{}", if besar { "000082c1" } else { "0000b273" }, &id[8..]))
}
static SPOTIFY: LazyLock<Simpanan<Arc<Vec<u8>>>> = LazyLock::new(|| Simpanan::baru(14));
pub fn spotify(u: &str, besar: bool) -> Option<Arc<Vec<u8>>> {
    let u = match alamat(u, besar) {
        Some(x) => x,
        None if besar => return None,
        None => u.to_string(),
    };
    SPOTIFY.ambil(&u, || {
        let mut b = vec![];
        get(&u)?.into_reader().take(20_000_000).read_to_end(&mut b).map_err(|e| e.to_string())?;
        if b.is_empty() { Err("kosong".into()) } else { Ok(Arc::new(b)) }
    }).ok()
}
/// Sudah ada di memori, tanpa mengunduh.
pub fn siap(u: &str, besar: bool) -> Option<Arc<Vec<u8>>> {
    SPOTIFY.lihat(&alamat(u, besar)?)
}
fn itunes(q: &str) -> Result<Vec<Calon>, String> {
    let v: Value = serde_json::from_reader(get(&format!("https://itunes.apple.com/search?media=music&entity=song&limit=15&term={q}"))?.into_reader()).map_err(|e| e.to_string())?;
    let g = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
    Ok(v["results"].as_array().into_iter().flatten().map(|x| Calon { artist: g(x, "artistName"), title: g(x, "trackName"), album: g(x, "collectionName"), url: g(x, "artworkUrl100").replacen("100x100bb", "800x800bb", 1) }).collect())
}
fn deezer(q: &str) -> Result<Vec<Calon>, String> {
    let v: Value = serde_json::from_reader(get(&format!("https://api.deezer.com/search?limit=15&q={q}"))?.into_reader()).map_err(|e| e.to_string())?;
    let g = |x: &Value| x.as_str().unwrap_or("").to_string();
    Ok(v["data"].as_array().into_iter().flatten().map(|x| Calon { artist: g(&x["artist"]["name"]), title: g(&x["title"]), album: g(&x["album"]["title"]), url: g(&x["album"]["cover_xl"]).replacen("1000x1000", "800x800", 1) }).collect())
}

#[derive(Default)]
struct Hasil {
    items: Vec<Item>,
    sisa: Vec<Item>,
    selesai: u8,
}
type Cari = Arc<(Mutex<Hasil>, Condvar)>;
/// Dua sumber diadu sampai gambar pertamanya selesai terunduh; sisanya jadi cadangan di belakang.
fn search(s: &Data) -> Cari {
    let c: Cari = Arc::default();
    let q = sandi(&format!("{} {}", artis_utama(s), clean(&s.title)));
    for f in [itunes as fn(&str) -> Result<Vec<Calon>, String>, deezer] {
        let (c, q, s) = (c.clone(), q.clone(), s.clone());
        std::thread::spawn(move || {
            let l = std::panic::catch_unwind(|| rank(f(&q).unwrap_or_default(), &s)).unwrap_or_default();
            let mut dapat = None;
            if let Some(x) = l.first() {
                kunci(&c.0).sisa.extend_from_slice(&l[1..]);
                dapat = load(&x.url).ok().map(|_| x.clone());
            }
            let mut g = kunci(&c.0);
            g.items.extend(dapat);
            g.selesai += 1;
            if g.selesai == 2 {
                let r = std::mem::take(&mut g.sisa);
                g.items.extend(r)
            }
            c.1.notify_all();
        });
    }
    c
}
/// Gambar kandidat ke-i untuk lagu ini, atau kosong kalau sudah habis.
pub fn art(s: &Data, i: usize) -> Result<Option<(Arc<Gambar>, bool)>, String> {
    static LISTS: LazyLock<Simpanan<Cari>> = LazyLock::new(|| Simpanan::baru(200));
    if s.title.is_empty() {
        return Ok(None);
    }
    let k = format!("{}|{}|{}", s.artist, s.title, s.album);
    let c = LISTS.ambil(&k, || Ok(search(s)))?;
    let x = {
        let mut g = kunci(&c.0);
        while g.selesai < 2 && g.items.len() <= i {
            g = c.1.wait(g).unwrap_or_else(|e| e.into_inner())
        }
        if g.items.is_empty() {
            LISTS.lupakan(&k)
        }
        g.items.get(i).cloned()
    };
    x.map(|x| load(&x.url).map(|g| (g, x.pas))).transpose()
}

// Simpanan di laptop: cover yang sudah pernah cocok langsung tersedia. Namanya sidik jari dari cover Spotify.
const MAX: usize = 400;
fn file(kecil: &[u8]) -> PathBuf {
    sistem().join("simpanan").join(format!("{:x}.jpg", md5::compute(kecil)))
}
pub fn saved(kecil: &[u8]) -> Option<Vec<u8>> {
    std::fs::read(file(kecil)).ok()
}
pub fn save(kecil: &[u8], besar: &[u8]) -> std::io::Result<()> {
    let f = file(kecil);
    let dir = f.parent().map(PathBuf::from).unwrap_or_default();
    std::fs::create_dir_all(&dir)?;
    crate::data::simpan(&f, besar)?;
    let mut l: Vec<_> = std::fs::read_dir(&dir)?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "jpg")).filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if l.len() > MAX {
        l.sort();
        for (_, p) in &l[..l.len() - MAX] {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(())
}
