// Mencari lirik lagu yang sedang diputar: file .lrc di folder utama dulu, lalu LRCLIB (lrclib.net).
use crate::data::{agen, folder, kini, sandi, Data, Simpanan};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{mpsc, LazyLock};
use std::time::Duration;
use unicode_normalization::UnicodeNormalization;

macro_rules! re {
    ($n:ident, $s:expr) => {
        static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap());
    };
}
re!(TANDA, r"\p{M}");
re!(BUKAN_HURUF, r"[^\p{L}\p{N}]+");
re!(HURUF, r"^[\p{L}\p{N}]");
re!(EMBEL, r"(?i)\s*[(\[][^)\]]*(?-u:\b)(feat|ft|with|remaster(ed)?|explicit|deluxe|bonus|from)(?-u:\b)[^)\]]*[)\]]");
re!(EMBEL2, r"(?i)\s+-\s+[^-]*(?-u:\b)(remaster(ed)?|version|edit|mono|stereo|bonus|from)(?-u:\b).*$");
re!(BARIS, r"^\s*\[([0-9]+):([0-9]+(?:\.[0-9]+)?)\]\s*([^\r]*)");
re!(ARTIS, r"\s*[,;]\s*");
re!(FITUR, r"(?i)[(\[]\s*(?:feat|ft|with)\.?\s+([^)\]]+)");
re!(DAN, r"(?i)\s*(?:,|&|(?-u:\b)and(?-u:\b))\s*");

pub fn norm(s: &str) -> String {
    let a: String = s.nfkd().collect();
    let b = TANDA.replace_all(&a, "").to_lowercase().replace('&', "and");
    BUKAN_HURUF.replace_all(&b, " ").trim().to_string()
}
/// Buang embel-embel yang bikin judul nggak ketemu: (feat. X), - Remastered 2011, dan sejenisnya.
pub fn clean(t: &str) -> String {
    let a = EMBEL.replace_all(t, "").into_owned();
    let b = EMBEL2.replace(&a, "").trim().to_string();
    if b.is_empty() { t.to_string() } else { b }
}
pub fn artis_utama(s: &Data) -> &str {
    ARTIS.split(&s.artist).next().unwrap_or("")
}

fn api() -> String {
    #[cfg(feature = "uji")]
    if let Ok(a) = std::env::var("LIRIK_API") {
        return a;
    }
    "https://lrclib.net/api/".into()
}
/// Kalau tiga detik belum dijawab, permintaan yang sama dikirim sekali lagi lewat sambungan lain; yang dipakai yang lebih dulu berhasil.
fn minta(u: String) -> Result<ureq::Response, Box<ureq::Error>> {
    let (k, t) = mpsc::channel();
    let kirim = |k: mpsc::Sender<_>, u: String| drop(std::thread::spawn(move || k.send(agen().get(&u).timeout(Duration::from_secs(12)).call().map_err(Box::new))));
    kirim(k.clone(), u.clone());
    match t.recv_timeout(Duration::from_secs(3)) {
        Ok(Err(e)) if matches!(*e, ureq::Error::Transport(_)) => {}
        Ok(r) => return r,
        Err(_) => {}
    }
    kirim(k, u);
    let mut r = t.recv();
    if matches!(&r, Ok(Err(e)) if matches!(**e, ureq::Error::Transport(_))) {
        r = t.recv().or(r)
    }
    r.expect("jawaban")
}
static TUNGGU: AtomicI64 = AtomicI64::new(0);
fn ask(url: &str) -> Result<Value, String> {
    if kini() < TUNGGU.load(Ordering::Relaxed) {
        return Err("menunggu giliran LRCLIB".into());
    }
    match minta(api() + url) {
        Ok(r) => serde_json::from_reader(r.into_reader()).map_err(|e| e.to_string()),
        Err(e) => match *e {
        ureq::Error::Status(404, _) => Ok(Value::Null),
        ureq::Error::Status(c, r) => {
            if c == 429 || c == 503 {
                let s = r.header("retry-after").and_then(|x| x.trim().parse::<i64>().ok()).filter(|x| *x > 0).unwrap_or(5);
                TUNGGU.store(kini() + s * 1300, Ordering::Relaxed);
            }
            Err(format!("LRCLIB {c}"))
        }
        e => Err(e.to_string()),
        },
    }
}

type Kata = (i64, String);
struct Baris {
    t: i64,
    end: Option<i64>,
    w: Vec<Kata>,
}
#[derive(Clone, PartialEq)]
struct Lrc {
    t: i64,
    s: String,
}
fn bulat(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}
fn med(mut a: Vec<i64>) -> Option<i64> {
    a.sort_unstable();
    a.get(a.len() / 2).copied()
}
fn teks<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn stamp(ms: i64) -> String {
    format!("[{:02}:{:02}.{:03}]", ms / 60000, ms / 1000 % 60, ms % 1000)
}
fn read_lrc(t: &str) -> Vec<Lrc> {
    t.split('\n')
        .filter_map(|l| {
            let m = BARIS.captures(l)?;
            if m[3].trim().is_empty() {
                return None;
            }
            let (a, b): (f64, f64) = (m[1].parse().ok()?, m[2].parse().ok()?);
            Some(Lrc { t: bulat((a * 60.0 + b) * 1000.0), s: norm(&m[3]) })
        })
        .collect()
}
/// Beda waktu dua versi lirik (nilai tengah dari baris yang teksnya sama), dalam milidetik.
fn shift(a: &[Lrc], b: &[Lrc]) -> Option<i64> {
    let mut m = HashMap::new();
    for x in a {
        m.entry(x.s.as_str()).or_insert(x.t);
    }
    let (mut seen, mut o) = (HashSet::new(), vec![]);
    for x in b {
        if let Some(t) = m.get(x.s.as_str()) {
            if seen.insert(x.s.as_str()) {
                o.push(x.t - t);
            }
        }
    }
    if o.len() as f64 >= (a.len() as f64 / 3.0).min(5.0) { med(o) } else { None }
}
fn huruf(s: &str) -> bool {
    HURUF.is_match(s)
}
/// Kurung suara latar kadang menempel ke kata sebelah: "(woah)kata" jadi "(woah) kata".
fn renggang(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for (i, c) in s.char_indices() {
        o.push(c);
        let sisa = &s[i + c.len_utf8()..];
        if c == ')' && (sisa.starts_with('(') || huruf(sisa)) || sisa.starts_with('(') && (",.!?".contains(c) || huruf(&s[i..])) {
            o.push(' ');
        }
    }
    o
}
fn unq(s: &str) -> String {
    let s = s.trim();
    let dalam = |s: &str| {
        let mut c = s.chars();
        c.next();
        c.next_back();
        c.as_str().to_string()
    };
    match s.chars().next() {
        Some('\'') => dalam(s).replace("''", "'"),
        Some('"') => serde_json::from_str::<String>(s).unwrap_or_else(|_| dalam(s)),
        _ => s.to_string(),
    }
}
fn angka(l: &str, awal: &str) -> Option<i64> {
    let s = l.strip_prefix(awal)?.trim_start();
    s[..s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len())].parse().ok()
}
/// Lyricsfile berisi waktu asli tiap baris dan tiap kata.
fn read_file(y: &str) -> Vec<Baris> {
    struct Mentah {
        t: Option<i64>,
        end: Option<i64>,
        p: Vec<Kata>,
    }
    let (mut out, mut tok): (Vec<Mentah>, Option<String>) = (vec![], None);
    for l in y.split('\n') {
        if l.starts_with("- text:") {
            out.push(Mentah { t: None, end: None, p: vec![] });
            tok = None;
            continue;
        }
        let Some(line) = out.last_mut() else { continue };
        if let Some(n) = angka(l, "  start_ms:") {
            line.t = Some(n)
        } else if let Some(n) = angka(l, "  end_ms:") {
            line.end = Some(n)
        } else if let Some(s) = l.strip_prefix("  - text:") {
            tok = Some(unq(s))
        } else if let Some(n) = angka(l, "    start_ms:") {
            if let Some(s) = tok.take() {
                line.p.push((n, s))
            }
        }
    }
    let mut o: Vec<Baris> = out
        .into_iter()
        .filter_map(|o| {
            // suku kata digabung lagi jadi kata utuh
            let (mut w, mut open): (Vec<Kata>, bool) = (vec![], false);
            for (t, s) in &o.p {
                let s = renggang(s);
                let mut sisa = s.as_str();
                while let Some(c) = sisa.chars().next() {
                    let spasi = c.is_whitespace();
                    let n = sisa.find(|c: char| c.is_whitespace() != spasi).unwrap_or(sisa.len());
                    let (p, r) = sisa.split_at(n);
                    sisa = r;
                    if spasi {
                        open = false;
                        continue;
                    }
                    match w.last_mut() {
                        Some(a) if open && !p.starts_with('(') && !(a.1.ends_with(')') && huruf(p)) => a.1.push_str(p),
                        _ => w.push((*t, p.to_string())),
                    }
                    open = true;
                }
            }
            if w.is_empty() { None } else { Some(Baris { t: o.t?, end: o.end, w }) }
        })
        .collect();
    o.sort_by_key(|b| b.t);
    o
}
fn kalimat(o: &Baris) -> String {
    o.w.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(" ")
}
/// Versi yang beda-beda saja: satu file sering disalin ke banyak catatan, dan salinannya tidak menambah bukti.
fn unik(l: &[Vec<Lrc>]) -> Vec<Vec<Lrc>> {
    let mut o: Vec<Vec<Lrc>> = vec![];
    for a in l.iter().filter(|a| !a.is_empty()) {
        match o.iter_mut().find(|b| b.len() == a.len() && b.iter().zip(a).all(|(x, y)| x.t == y.t)) {
            Some(b) => *b = a.clone(),
            None => o.push(a.clone()),
        }
    }
    o
}
/// Baris yang waktunya jauh dari kesepakatan minimal tiga versi lain ditarik ke sana. Akhir barisnya tetap.
fn luruskan(l: &mut [Baris], u: &[Vec<Lrc>]) {
    for i in 0..l.len() {
        let (s, t0) = (norm(&kalimat(&l[i])), l[i].w[0].0);
        let c: Vec<i64> = u.iter().filter_map(|a| a.iter().filter(|x| x.s == s).map(|x| x.t).min_by_key(|t| (t - t0).abs())).collect();
        if c.len() < 3 {
            continue;
        }
        let m = med(c.clone()).unwrap_or(t0);
        let d = t0 - m;
        if med(c.iter().map(|x| (x - m).abs()).collect()).unwrap_or(0) >= 120 || d.abs() <= 350 || d.abs() > 4000 {
            continue;
        }
        if i > 0 && m <= l[i - 1].t + 200 || l.get(i + 1).is_some_and(|n| m >= n.t - 200) {
            continue;
        }
        let o = &mut l[i];
        if d > 0 {
            let e = (o.w[o.w.len() - 1].0 + 200).max(o.end.unwrap_or(0));
            let a = m + 80;
            let k = (e - a) as f64 / (e - t0) as f64;
            for x in &mut o.w {
                x.0 = bulat(a as f64 + (x.0 - t0) as f64 * k)
            }
        } else {
            let a = (m - 120) as f64;
            for x in &mut o.w {
                x.0 = bulat((x.0 as f64).max(a + (x.0 - t0) as f64 * 0.5))
            }
        }
        o.t = o.w[0].0;
    }
}
/// Untuk lirik tanpa waktu per kata: baris yang menyimpang ditarik kalau minimal dua versi lain sepakat waktunya.
fn luruskan_baris(t: &str, peers: &[Vec<Lrc>]) -> String {
    let l = read_lrc(t);
    let lain: Vec<Vec<Lrc>> = unik(peers).into_iter().filter(|p| !(p.len() == l.len() && p.iter().zip(&l).all(|(x, y)| x.t == y.t))).collect();
    if lain.len() < 2 || t.lines().filter(|b| BARIS.is_match(b)).count() != l.len() {
        return t.into();
    }
    let mut akhir = -1;
    let mut i = 0;
    let o: Vec<String> = t
        .lines()
        .map(|b| {
            let Some(m) = BARIS.captures(b) else { return b.to_string() };
            let (t0, s) = (l[i].t, &l[i].s);
            let mut c: Vec<i64> = if s.is_empty() { vec![] } else { lain.iter().filter_map(|p| p.iter().filter(|x| x.s == *s).map(|x| x.t).min_by_key(|t| (t - t0).abs()).filter(|t| (t - t0).abs() < 4000)).collect() };
            c.sort_unstable();
            let sepakat = c.len() >= 2 && c.len() * 2 > lain.len() && c[c.len() - 1] - c[0] <= 400;
            let baru = med(c).unwrap_or(t0);
            let batas = l.get(i + 1).map_or(i64::MAX, |n| n.t - 200);
            let t = if sepakat && (baru - t0).abs() > 600 && baru > akhir + 200 && baru < batas { baru } else { t0.max(akhir + 1) };
            akhir = t;
            i += 1;
            format!("{} {}", stamp(t), &m[3])
        })
        .collect();
    o.join("\n")
}
/// Kata yang waktunya nyaris berhimpit diberi jarak, selama masih muat sebelum kata berikutnya.
fn renggangkan(w: &mut [Kata], end: Option<i64>) {
    let mut i = 0;
    while i < w.len() {
        let mut j = i;
        while j + 1 < w.len() && w[j + 1].0 - w[j].0 < 70 {
            j += 1
        }
        if j > i {
            let a = w[i].0;
            let b = if j + 1 < w.len() { w[j + 1].0 } else { end.unwrap_or(0).max(w[j].0 + 120) };
            let g = ((b - a) as f64 / (j - i + 1) as f64).min(110.0);
            for k in i + 1..=j {
                w[k].0 = bulat((w[k].0 as f64).max(a as f64 + g * (k - i) as f64))
            }
        }
        i = j + 1;
    }
}
fn kata(h: &Value) -> bool {
    h["hasWordSync"].as_bool().unwrap_or(false)
}
fn durasi(h: &Value) -> f64 {
    h["duration"].as_f64().unwrap_or(0.0)
}
/// Susun hasil untuk halaman. Waktu per kata dipakai kalau ada dan tidak bertentangan dengan versi lirik lainnya.
fn build(hit: &Value, peers: &[Vec<Lrc>]) -> Value {
    let mut l = if kata(hit) { read_file(teks(hit, "lyricsfile")) } else { vec![] };
    let lrc = read_lrc(teks(hit, "syncedLyrics"));
    if l.len() as f64 >= (lrc.len() as f64 * 0.6).max(3.0) {
        let mut semua = vec![lrc.clone()];
        semua.extend_from_slice(peers);
        let u = unik(&semua);
        let own: Vec<Lrc> = l.iter().map(|o| Lrc { t: o.t, s: norm(&kalimat(o)) }).collect();
        let beda: Vec<i64> = u.iter().filter_map(|p| shift(&own, p)).collect();
        let lawan = beda.iter().filter(|d| d.abs() >= 700).count();
        let akhir = l[l.len() - 1].t;
        // Cuma satu versi yang menentang dan versi itu habis jauh sebelum lagunya selesai: yang salah versi itu, bukan waktu per katanya.
        let pendek = lawan == 1 && beda.len() == 1 && akhir as f64 <= durasi(hit) * 1000.0 && lrc.last().is_some_and(|x| akhir - x.t > 10000);
        if lawan * 2 <= beda.len() && med(beda.clone()).is_none_or(|m| m.abs() < 700) || pendek {
            if !pendek {
                luruskan(&mut l, &u)
            }
            for o in &mut l {
                renggangkan(&mut o.w, o.end)
            }
            let (mut out, mut words, mut last) = (vec![], BTreeMap::new(), -1);
            for (i, o) in l.iter().enumerate() {
                let t = o.t.max(last + 1);
                last = t;
                out.push(format!("{} {}", stamp(t), kalimat(o)));
                words.insert(t, o.w.iter().map(|(a, b)| json!([a.max(&t), b])).collect::<Vec<_>>());
                if let Some(e) = o.end {
                    if e >= t && l.get(i + 1).is_none_or(|n| n.t - e > 3000) {
                        last = e + 500;
                        out.push(stamp(last))
                    }
                }
            }
            let words: serde_json::Map<String, Value> = words.into_iter().map(|(k, v)| (k.to_string(), v.into())).collect();
            return json!({"status":"ok","lrc":out.join("\n"),"words":words});
        }
    }
    json!({"status":"ok","lrc":renggang(&luruskan_baris(teks(hit, "syncedLyrics"), peers)),"words":{}})
}

struct Pilihan {
    x: Value,
    peers: Vec<Vec<Lrc>>,
}
fn pick(list: &Value, s: &Data) -> Option<Pilihan> {
    let (t, a, sec) = (norm(&clean(&s.title)), norm(&s.artist), s.end as f64 / 1000.0);
    let awal = |x: &str| x.split(' ').next().unwrap_or("").to_string();
    let ok: Vec<&Value> = list
        .as_array()?
        .iter()
        .filter(|x| {
            let (xt, xa) = (norm(&clean(teks(x, "trackName"))), norm(teks(x, "artistName")));
            !xt.is_empty() && (xt.contains(&t) || t.contains(&xt)) && (xa.contains(&a) || a.contains(&xa) || awal(&xa) == awal(&a)) && (sec == 0.0 || (durasi(x) - sec).abs() <= 3.0)
        })
        .collect();
    let lrc: Vec<Vec<Lrc>> = ok.iter().map(|x| read_lrc(teks(x, "syncedLyrics"))).collect();
    // Tiap versi dibandingkan: yang waktunya disepakati paling banyak versi lain didahulukan, yang menyimpang sendirian ditinggal.
    let u = unik(&lrc);
    let agree: Vec<usize> = lrc.iter().map(|a| if a.is_empty() { 0 } else { u.iter().filter(|b| shift(a, b).is_some_and(|d| d.abs() <= 350)).count() }).collect();
    let top = agree.iter().copied().max().unwrap_or(1).max(1) as f64;
    let nilai = |i: usize| {
        let x = ok[i];
        (1.0 - agree[i] as f64 / top) * 12.0
            + if teks(x, "syncedLyrics").is_empty() { 100.0 } else { 0.0 }
            + if kata(x) { 0.0 } else { 4.0 }
            + if norm(&clean(teks(x, "trackName"))) == t { 0.0 } else { 6.0 }
            + (durasi(x) - sec).abs()
    };
    let b = (0..ok.len()).min_by(|p, q| nilai(*p).total_cmp(&nilai(*q)))?;
    Some(Pilihan { x: ok[b].clone(), peers: lrc.into_iter().filter(|a| !a.is_empty()).collect() })
}
/// Lagu kolaborasi sering tercatat atas nama artis fiturnya, dan kadang cuma versi itu yang punya waktu per kata.
fn fitur(s: &Data) -> Vec<String> {
    let mut a: Vec<String> = ARTIS.split(&s.artist).skip(1).map(String::from).collect();
    if let Some(m) = FITUR.captures(&s.title) {
        a.extend(DAN.split(&m[1]).map(String::from))
    }
    let mut o: Vec<String> = vec![];
    for x in a {
        let x = x.trim().to_string();
        if !x.is_empty() && !o.contains(&x) && o.len() < 2 {
            o.push(x)
        }
    }
    o
}
/// Pencarian jalan di latar, hasilnya diambil belakangan kalau dibutuhkan.
fn latar(url: String) -> mpsc::Receiver<Result<Value, String>> {
    let (k, t) = mpsc::channel();
    std::thread::spawn(move || k.send(ask(&url)));
    t
}
fn cari(judul: &str, artis: &str) -> String {
    format!("search?track_name={}&artist_name={}", sandi(judul), sandi(artis))
}
fn online(s: &Data) -> Result<Value, String> {
    let (title, first) = (clean(&s.title), artis_utama(s));
    let mut o = format!("get?track_name={}&artist_name={}", sandi(&s.title), sandi(&s.artist));
    if !s.album.is_empty() {
        o += &format!("&album_name={}", sandi(&s.album))
    }
    if s.end > 0 {
        o += &format!("&duration={}", bulat(s.end as f64 / 1000.0))
    }
    // Semua pencarian jalan barengan supaya tidak saling menunggu.
    let lain: Vec<_> = fitur(s).iter().map(|a| latar(cari(&title, a))).collect();
    let exact = latar(o);
    let synced = |h: &Option<Pilihan>| h.as_ref().is_some_and(|h| !teks(&h.x, "syncedLyrics").is_empty());
    let instrumental = |h: &Pilihan| h.x["instrumental"].as_bool().unwrap_or(false);
    let ketemu = ask(&cari(&title, first));
    let mut hit = ketemu.as_ref().ok().and_then(|l| pick(l, s));
    if !synced(&hit) {
        let g = exact.recv().map_err(|e| e.to_string())??;
        if g.is_object() && (!teks(&g, "syncedLyrics").is_empty() || hit.is_none()) {
            hit = Some(Pilihan { x: g, peers: vec![] })
        }
    }
    // Pencariannya gagal tapi catatan persisnya ada: cukup itu dulu.
    if !synced(&hit) {
        ketemu?;
    }
    if !synced(&hit) && !hit.as_ref().is_some_and(instrumental) {
        hit = pick(&ask(&format!("search?q={}", sandi(&format!("{title} {first}"))))?, s).or(hit)
    }
    let Some(h) = hit else { return Ok(json!({"status":"none"})) };
    if teks(&h.x, "syncedLyrics").is_empty() {
        return Ok(json!({"status": if instrumental(&h) { "instrumental" } else { "plain" }}));
    }
    if !kata(&h.x) {
        // dipakai hanya kalau judul, durasi, dan waktu barisnya cocok
        let (dasar, t) = (read_lrc(teks(&h.x, "syncedLyrics")), norm(&title));
        for l in lain {
            let Ok(Ok(Value::Array(l))) = l.recv() else { continue };
            if let Some(v) = l.iter().find(|x| kata(x) && norm(&clean(teks(x, "trackName"))) == t && (durasi(x) - durasi(&h.x)).abs() <= 3.0 && shift(&dasar, &read_lrc(teks(x, "syncedLyrics"))).is_some_and(|d| d.abs() <= 350)) {
                return Ok(build(v, &[dasar]));
            }
        }
    }
    Ok(build(&h.x, &h.peers))
}

pub fn find(s: &Data) -> Value {
    static CACHE: LazyLock<Simpanan<Value>> = LazyLock::new(|| Simpanan::baru(200));
    let aman = |s: &str| s.chars().filter(|c| !"<>:\"/\\|?*".contains(*c) && *c >= ' ').collect::<String>().trim().to_string();
    let key = s.nama();
    let mut o = if s.title.is_empty() {
        json!({"status":"none"})
    } else if let Ok(b) = std::fs::read(folder().join(format!("{} - {}.lrc", aman(&s.artist), aman(&s.title)))) {
        json!({"status":"ok","lrc":String::from_utf8_lossy(&b),"words":{}})
    } else {
        // durasi dari Spotify suka bergeser 1 ms di awal lagu
        CACHE.ambil(&format!("{key}|{}", bulat(s.end as f64 / 2000.0)), || online(s)).unwrap_or_else(|e| json!({"status":"error","why":e}))
    };
    o["key"] = key.into();
    o
}

#[cfg(test)]
mod tes {
    use super::*;
    #[test]
    fn baris_menyimpang_diluruskan() {
        let v = |t: [i64; 4]| t.iter().zip(["satu dua", "tiga empat", "lima enam", "tujuh"]).map(|(t, s)| Lrc { t: *t, s: s.into() }).collect::<Vec<_>>();
        let t = "[ar: x]\n[00:10.00] Satu dua\n[00:15.00] Tiga empat\n[00:20.00] Lima enam\n[00:25.00] Tujuh";
        let l = |p: &[Vec<Lrc>]| read_lrc(&luruskan_baris(t, p)).iter().map(|b| b.t).collect::<Vec<_>>();
        let sama = vec![10_000, 15_000, 20_000, 25_000];
        // Dua versi lain sepakat: baris kedua ditarik, sisanya tetap.
        assert_eq!(l(&[v([10_000, 15_000, 20_000, 25_000]), v([10_100, 13_900, 20_100, 25_050]), v([9_950, 14_000, 19_900, 25_100])]), [10_000, 14_000, 20_000, 25_000]);
        // Cuma satu yang beda, atau dua yang saling bertentangan: tidak diubah.
        assert_eq!(l(&[v([10_100, 13_900, 20_100, 25_050])]), sama);
        assert_eq!(l(&[v([10_100, 13_900, 20_100, 25_050]), v([10_000, 16_200, 20_000, 25_100])]), sama)
    }
    /// Membandingkan lirik yang dipakai dengan semua versi lain di sumbernya. HALO_LIRIK=<berkas berisi artis|judul|album|milidetik per baris>.
    /// Teks liriknya sengaja tidak dicetak.
    #[test]
    fn ketepatan() {
        let Some(f) = std::env::var_os("HALO_LIRIK") else { return };
        let daftar = std::fs::read_to_string(f).unwrap();
        for b in daftar.lines().filter(|b| b.contains('|')) {
            let k: Vec<&str> = b.split('|').collect();
            let d = Data { artist: k[0].into(), title: k[1].into(), album: k[2].into(), end: k[3].trim().parse().unwrap(), ..Default::default() };
            let mulai = std::time::Instant::now();
            let v = find(&d);
            let lama = mulai.elapsed().as_millis();
            let l = crate::lirikan::urai(teks(&v, "lrc"), &v["words"]);
            let punya: Vec<Lrc> = l.iter().filter(|b| !b.s.is_empty()).map(|b| Lrc { t: b.t as i64, s: norm(&b.s) }).collect();
            let semua = ask(&cari(&clean(&d.title), artis_utama(&d))).unwrap_or_default();
            let lain: Vec<Vec<Lrc>> = semua.as_array().into_iter().flatten().filter(|x| (durasi(x) - d.end as f64 / 1000.0).abs() <= 3.0).map(|x| read_lrc(teks(x, "syncedLyrics"))).filter(|x| !x.is_empty()).collect();
            let u = unik(&lain);
            let geser: Vec<i64> = u.iter().filter_map(|x| shift(&punya, x)).collect();
            let setuju = geser.iter().filter(|x| x.abs() <= 350).count();
            // Tiap baris terhadap baris terdekat yang teksnya sama di versi lain.
            let beda: Vec<i64> = punya.iter().filter_map(|a| med(u.iter().filter_map(|x| x.iter().filter(|b| b.s == a.s).map(|b| b.t - a.t).min_by_key(|d| d.abs()).filter(|d| d.abs() < 5000)).collect())).collect();
            let jauh = beda.iter().filter(|x| x.abs() > 700).collect::<Vec<_>>();
            println!("{:<34} {:<6} kata={:<5} baris={:<3} versi={:<2} setuju={:<2} geser={:<6} terbanding={:<3} meleset={jauh:?} unduh={lama}ms", k[1].chars().take(34).collect::<String>(), teks(&v, "status"), v["words"].as_object().is_some_and(|w| !w.is_empty()), punya.len(), u.len(), setuju, med(geser).map_or("-".into(), |x| x.to_string()), beda.len());
            // Sumbernya membatasi permintaan beruntun.
            std::thread::sleep(Duration::from_secs(5))
        }
    }
}
