// Data Spotify langsung dari akun lewat Web API resmi, dipakai kalau Halofy jalan tanpa aplikasi Spotify.
use crate::data::{agen, catat, kunci, sandi};
use crate::pusat::Pusat;
use crate::{masuk, soloist};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const SUKA: &str = "spotify:playlist:LikedSongsHalochord000";
const BAGI: &str = "Spotify doesn't let other apps open this playlist. You can still play it.";

static HENTI: Mutex<Option<Instant>> = Mutex::new(None);
fn tertahan() -> Option<String> {
    let mut g = kunci(&HENTI);
    let s = (*g)?.saturating_duration_since(Instant::now());
    if s.is_zero() {
        *g = None;
        return None;
    }
    Some(format!("Spotify is limiting requests for now. Try again in {}.", crate::app::banyak((s.as_secs() / 60 + 1) as usize, "minute")))
}
enum Isi<'a> {
    Kosong,
    Json(&'a Value),
    Jpeg(&'a str),
}
fn kirim(cara: &str, jalur: &str, isi: Isi) -> Result<Value, (u16, String)> {
    if let Some(e) = tertahan() {
        return Err((429, e));
    }
    let u = format!("{}/v1/{jalur}", masuk::server("https://api.spotify.com"));
    let (mut tolak, mut coba) = (String::new(), 0);
    loop {
        let k = masuk::izin(&tolak).map_err(|e| (401, e))?;
        let r = agen().request(cara, &u).timeout(Duration::from_secs(20)).set("Authorization", &format!("Bearer {k}"));
        let r = match &isi {
            Isi::Json(v) => r.set("Content-Type", "application/json").send_string(&v.to_string()),
            Isi::Jpeg(t) => r.set("Content-Type", "image/jpeg").send_string(t),
            Isi::Kosong if cara == "GET" => r.call(),
            Isi::Kosong => r.set("Content-Length", "0").send_bytes(&[]),
        };
        let nama = jalur.split('?').next().unwrap_or("");
        return match r {
            Ok(r) => Ok(r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)),
            Err(ureq::Error::Status(401, _)) if tolak.is_empty() => {
                tolak = k;
                continue;
            }
            Err(ureq::Error::Status(429, r)) => {
                let s = r.header("Retry-After").and_then(|x| x.parse::<u64>().ok()).unwrap_or(5);
                let v: Value = r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                let jatah = v["error"]["reason"] == "QUOTA_EXCEEDED";
                if !jatah && s <= 6 && coba < 3 {
                    coba += 1;
                    std::thread::sleep(Duration::from_millis(s * 1000 + 200));
                    continue;
                }
                catat(format!("Spotify membatasi {nama}: tunggu {s} detik, jatah={jatah}"));
                *kunci(&HENTI) = Some(Instant::now() + Duration::from_secs(s.clamp(5, 86_400)));
                Err((429, tertahan().unwrap_or_default()))
            }
            Err(ureq::Error::Status(k @ 500..=599, _)) if cara == "GET" && coba < 2 => {
                coba += 1;
                let _ = k;
                std::thread::sleep(Duration::from_millis(600));
                continue;
            }
            Err(ureq::Error::Status(k, r)) => {
                let v: Value = r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                let (m, a) = (v["error"]["message"].as_str().unwrap_or(""), v["error"]["reason"].as_str().unwrap_or(""));
                catat(format!("Spotify {cara} {nama}: {k} {m} {a}"));
                Err((
                    k,
                    match k {
                        401 => masuk::ULANG,
                        403 if a == "PREMIUM_REQUIRED" || m.to_lowercase().contains("premium") => "Playing music here needs Spotify Premium.",
                        403 if m.to_lowercase().contains("scope") => masuk::ULANG,
                        403 => "Spotify didn't allow that. Check that this account was added to your app in the Spotify dashboard.",
                        404 if jalur.starts_with("me/player") => "Halofy isn't connected to Spotify yet. Choose Set up player in your profile menu.",
                        404 => "Spotify couldn't find that.",
                        _ => "Spotify didn't accept that. Try again.",
                    }
                    .into(),
                ))
            }
            Err(e) => {
                catat(format!("Spotify {cara} {nama}: {}", e.kind()));
                Err((0, "Couldn't reach Spotify. Check your internet connection.".into()))
            }
        };
    }
}
fn ambil(jalur: &str) -> Result<Value, String> {
    kirim("GET", jalur, Isi::Kosong).map_err(|e| e.1)
}
fn suruh(cara: &str, jalur: &str, v: Option<Value>) -> Result<Value, String> {
    kirim(cara, jalur, v.as_ref().map_or(Isi::Kosong, Isi::Json)).map_err(|e| e.1)
}

fn t<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn daftar(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |a| a)
}
fn nomor(u: &str) -> &str {
    u.rsplit(':').next().unwrap_or("")
}
fn jenis(u: &str) -> &str {
    u.split(':').nth(1).unwrap_or("")
}
fn gambar(v: &Value) -> &str {
    let l = daftar(v);
    let w = |x: &Value| x["width"].as_u64().unwrap_or(640);
    l.iter().filter(|x| w(x) >= 200).min_by_key(|x| w(x)).or(l.first()).map_or("", |x| t(x, "url"))
}
static RILIS: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
pub fn rilis(u: &str) -> &'static str {
    kunci(&RILIS).as_ref().and_then(|m| m.get(u).copied()).unwrap_or("Album")
}
pub fn ingat_rilis(u: &str, j: &str) {
    let n = match j.to_ascii_lowercase().as_str() {
        "ep" => "EP",
        "single" => "Single",
        "compilation" => "Compilation",
        "album" => "Album",
        _ => return,
    };
    kunci(&RILIS).get_or_insert_with(HashMap::new).insert(u.into(), n);
}
/// Spotify menandai EP sebagai "single", jadi dibedakan dari jumlah lagunya.
fn jenis_rilis(j: &str, lagu: u64) -> &'static str {
    match j {
        "ep" => "EP",
        "single" if lagu > 3 => "EP",
        "single" => "Single",
        "compilation" => "Compilation",
        _ => "Album",
    }
}
static KENAL: Mutex<Option<HashMap<String, Value>>> = Mutex::new(None);
fn kenal(u: &str) -> Option<Value> {
    kunci(&KENAL).as_ref()?.get(u).cloned()
}
fn ingat(u: &str, v: Value) {
    let mut g = kunci(&KENAL);
    let m = g.get_or_insert_with(HashMap::new);
    if m.len() > 6000 {
        m.clear()
    }
    m.insert(u.into(), v);
}
pub fn lupa(u: &str) {
    if let Some(m) = kunci(&KENAL).as_mut() {
        m.remove(u);
    }
    kunci(&META).retain(|x| x.1 != u)
}
fn kenalkan(v: &Value) -> Value {
    let u = t(v, "uri");
    let j = jenis(u);
    let induk = if j == "episode" { &v["show"] } else { &v["album"] };
    let g = match gambar(&v["images"]) {
        "" => gambar(&induk["images"]),
        g => g,
    };
    let mut m = vec![];
    let mut isi = |k: &str, x: Value| {
        if !x.is_null() && x != "" {
            m.push(json!({"field": k, "value": x}))
        }
    };
    isi("duration", v["duration_ms"].as_u64().map_or(Value::Null, |d| d.to_string().into()));
    isi("content_ratings", if v["explicit"] == true { json!(["EXPLICIT"]) } else { Value::Null });
    isi("release_date", [&v["release_date"], &induk["release_date"]].into_iter().find(|x| x.is_string()).cloned().unwrap_or_default());
    let r = &v["resume_point"];
    let sampai = r["resume_position_ms"].as_u64().unwrap_or(0);
    if r["fully_played"] == true {
        isi("progress", "Played".into())
    } else if sampai > 0 {
        isi("progress", format!("{} min left", v["duration_ms"].as_u64().unwrap_or(0).saturating_sub(sampai).div_ceil(60_000)).into())
    }
    isi("genres", daftar(&v["genres"]).iter().filter_map(|x| x.as_str()).take(3).collect::<Vec<_>>().join(", ").into());
    let orang: Vec<Value> = daftar(&v["artists"]).iter().map(|a| json!({"uri": a["uri"], "name": a["name"]})).collect();
    let rilis = |v: &Value| if t(v, "album_type").is_empty() { "" } else { jenis_rilis(t(v, "album_type"), v["total_tracks"].as_u64().unwrap_or(0)) };
    let tipe = if j == "album" { rilis(v) } else { "" };
    ingat_rilis(u, tipe);
    ingat_rilis(t(induk, "uri"), rilis(induk));
    json!({"uri": u, "type": tipe, "name": t(v, "name"), "image_url": g, "description": t(v, "description"), "contributors": orang, "metadata": m,
        "parent": if induk.is_object() { json!({"uri": induk["uri"], "name": induk["name"]}) } else { Value::Null }})
}
fn baris(v: &Value, album: Option<&Value>) -> Option<Value> {
    let mut v = v.clone();
    if let (Some(a), true) = (album, v["album"].is_null()) {
        v["album"] = a.clone()
    }
    let u = t(&v, "uri").to_string();
    if u.is_empty() {
        return None;
    }
    let e = kenalkan(&v);
    let mut o = json!({"uri": u, "name": t(&v, "name"), "image": e["image_url"], "type": jenis(&u)});
    match jenis(&u) {
        "track" | "album" => o["artists"] = v["artists"].clone(),
        "playlist" => o["author"] = v["owner"]["display_name"].clone(),
        "show" => o["author"] = v["publisher"].clone(),
        "episode" => o["show_name"] = v["show"]["name"].clone(),
        _ => {}
    }
    if jenis(&u) == "track" && v["album"].is_object() {
        o["album"] = json!({"name": v["album"]["name"]})
    }
    if e["image_url"] != "" {
        ingat(&u, e)
    }
    Some(o)
}
fn banyak(v: &Value) -> Vec<Value> {
    daftar(v).iter().filter_map(|x| baris(x, None)).collect()
}

fn pilihan<'a>(a: &[&'a str], k: &str) -> Option<&'a str> {
    a.iter().position(|x| *x == k).and_then(|i| a.get(i + 1)).copied()
}
fn angka(a: &[&str], k: &str, lain: usize) -> usize {
    pilihan(a, k).and_then(|x| x.parse().ok()).unwrap_or(lain)
}
pub fn jalankan(a: &[&str]) -> Result<Value, String> {
    match a {
        ["me", ..] => aku(),
        ["search", q, ..] => cari(q, pilihan(a, "--type").unwrap_or(""), angka(a, "--offset", 0)),
        ["lookup", ..] => lihat(&a[1..].iter().take_while(|x| !x.starts_with("--")).copied().collect::<Vec<_>>()),
        ["artist", "albums", u, ..] => album_artis(u, angka(a, "--offset", 0), angka(a, "--limit", 60)),
        ["playlist", "get", u, ..] if a.contains(&"--no-tracks") => meta(u),
        ["playlist", "get", u, ..] => isi(u, angka(a, "--offset", 0), angka(a, "--limit", 100)),
        ["playlist", "add", u, l] => tambah(u, &[l], None),
        ["playlist", "remove", u, "--positions", n] => buang(u, n.parse().unwrap_or(usize::MAX)),
        ["library", "list", ..] => koleksi(),
        ["library", "contains", l @ ..] => tersimpan(l),
        ["library", x @ ("add" | "remove"), l @ ..] => {
            let r = suruh(if *x == "add" { "PUT" } else { "DELETE" }, &format!("me/library?uris={}", sandi(&l.join(","))), None);
            l.iter().for_each(|u| lupa(u));
            r
        }
        ["queue", "list"] => soloist::antre(),
        ["queue", "add", u] => soloist::perintah(json!({"command": "add_to_queue", "uri": u})),
        ["now-playing"] => Ok(soloist::kini()),
        ["devices", "list"] => alat(),
        ["devices", "transfer", n] => {
            if soloist::nomor_alat().as_deref() == Some(n) {
                return soloist::perintah(json!({"command": "activate"}));
            }
            suruh("PUT", "me/player", Some(json!({"device_ids": [n], "play": true})))
        }
        ["volume", v] => soloist::perintah(json!({"command": "set_volume", "volume": (v.parse::<f32>().unwrap_or(0.5) * 100.0).round() as u8})),
        _ => Err("This needs the Spotify app, so it isn't available here.".into()),
    }
}
static A: Mutex<Option<(String, Value)>> = Mutex::new(None);
pub fn mulai_lagi() {
    *kunci(&A) = None;
    *kunci(&KENAL) = None;
    *kunci(&HENTI) = None;
    kunci(&META).clear()
}
fn aku() -> Result<Value, String> {
    let k = masuk::klien();
    if let Some((_, v)) = kunci(&A).as_ref().filter(|x| x.0 == k && masuk::ada()) {
        return Ok(v.clone());
    }
    let v = ambil("me")?;
    let o = json!({"username": v["id"], "display_name": v["display_name"], "product": v["product"].as_str().unwrap_or("premium"), "foto": gambar(&v["images"])});
    *kunci(&A) = Some((k, o.clone()));
    Ok(o)
}
fn cari(q: &str, j: &str, awal: usize) -> Result<Value, String> {
    let q = sandi(q);
    let minta = |m: usize| ambil(&format!("search?q={q}&type={}&limit=10&offset={m}", if j.is_empty() { "track,artist,album,playlist,show,episode" } else { j }));
    let mut l = vec![minta(awal)?];
    if !j.is_empty() && daftar(&l[0][format!("{j}s")]["items"]).len() == 10 {
        l.extend(minta(awal + 10))
    }
    let mut o = Map::new();
    for k in ["tracks", "artists", "albums", "playlists", "shows", "episodes"] {
        o.insert(k.into(), l.iter().flat_map(|v| banyak(&v[k]["items"])).collect());
    }
    Ok(o.into())
}
fn album_artis(u: &str, awal: usize, maks: usize) -> Result<Value, String> {
    let id = nomor(u);
    let maks = maks.clamp(1, 100);
    let (mut l, mut semua, mut ke) = (vec![], usize::MAX, awal);
    while l.len() < maks && ke < semua {
        let p = (maks - l.len()).min(10);
        match kirim("GET", &format!("artists/{id}/albums?include_groups=album,single,compilation&limit={p}&offset={ke}"), Isi::Kosong) {
            Ok(v) => {
                semua = v["total"].as_u64().unwrap_or(0) as usize;
                let x = daftar(&v["items"]);
                if x.is_empty() {
                    break;
                }
                ke += x.len();
                l.extend_from_slice(x);
            }
            Err(_) if !l.is_empty() => break,
            Err(e) => return Err(e.1),
        }
    }
    let mut o: Vec<Value> = vec![];
    for x in &l {
        if let Some(b) = baris(x, None) {
            if !o.iter().any(|y| y["uri"] == b["uri"]) {
                o.push(b);
            }
        }
    }
    Ok(json!({"albums": o, "total": if semua == usize::MAX { o.len() } else { semua }}))
}
/// Keterangan beberapa alamat. Yang sudah dikenal tidak ditanyakan lagi, karena tiap barang mengurangi jatah.
fn lihat(l: &[&str]) -> Result<Value, String> {
    if let [u] = l {
        if u.starts_with("spotify:user:") {
            return Ok(json!({"entities": [{"uri": u, "image_url": aku()?["foto"]}]}));
        }
    }
    let mut minta: HashMap<&str, Vec<&str>> = HashMap::new();
    // Episode dari daftar tidak membawa nama podcastnya, jadi yang ditanyakan sendirian diambil lagi.
    let tahu = |u: &str| kenal(u).is_some_and(|e| l.len() > 1 || jenis(u) != "episode" || e["parent"].is_object());
    for u in l.iter().filter(|u| !tahu(u) && **u != SUKA) {
        minta.entry(jenis(u)).or_default().push(nomor(u))
    }
    for (j, id) in minta {
        if j == "playlist" {
            for i in id {
                meta(&format!("spotify:playlist:{i}"))?;
            }
            continue;
        }
        for c in id.chunks(if j == "album" { 20 } else { 50 }) {
            let v = ambil(&format!("{j}s?ids={}", c.join(",")))?;
            banyak(&v[format!("{j}s")]);
        }
    }
    Ok(json!({ "entities": l.iter().filter_map(|u| kenal(u)).collect::<Vec<_>>() }))
}

static META: Mutex<Vec<(Instant, String, Value)>> = Mutex::new(Vec::new());
fn meta(u: &str) -> Result<Value, String> {
    if u == SUKA {
        return Ok(json!({"uri": SUKA, "name": "Liked Songs", "is_owned": true, "is_public": false, "owner": "", "description": ""}));
    }
    if let Some(x) = kunci(&META).iter().find(|x| x.1 == u && x.0.elapsed().as_secs() < 30) {
        return Ok(x.2.clone());
    }
    let v = kirim("GET", &format!("playlists/{}?fields=uri,name,description,public,images,owner(id,display_name)", nomor(u)), Isi::Kosong).map_err(|e| if e.0 == 404 { BAGI.into() } else { e.1 })?;
    let id = aku()?["username"].clone();
    let mut e = v.clone();
    e["uri"] = u.into();
    ingat(u, kenalkan(&e));
    let nama = Some(t(&v["owner"], "display_name")).filter(|x| !x.is_empty()).unwrap_or(t(&v["owner"], "id"));
    let o = json!({"uri": u, "name": v["name"], "is_owned": v["owner"]["id"] == id, "is_public": v["public"], "owner": nama, "description": v["description"]});
    let mut g = kunci(&META);
    g.retain(|x| x.1 != u && x.0.elapsed().as_secs() < 30);
    g.push((Instant::now(), u.into(), o.clone()));
    Ok(o)
}
fn halaman(jalur: &str, m: usize, n: usize, maks: usize) -> Result<(Vec<Value>, usize), (u16, String)> {
    let (mut l, mut semua) = (vec![], usize::MAX);
    while l.len() < n && m + l.len() < semua {
        let p = (n - l.len()).min(maks);
        let v = kirim("GET", &format!("{jalur}{}limit={p}&offset={}", if jalur.contains('?') { '&' } else { '?' }, m + l.len()), Isi::Kosong)?;
        semua = v["total"].as_u64().unwrap_or(0) as usize;
        let x = daftar(&v["items"]);
        if x.is_empty() {
            break;
        }
        l.extend_from_slice(x)
    }
    Ok((l, if semua == usize::MAX { 0 } else { semua }))
}
fn isi(u: &str, m: usize, n: usize) -> Result<Value, String> {
    let u = if u.ends_with(":collection") { SUKA } else { u };
    let id = nomor(u);
    let nomori = |l: Vec<Value>, f: &dyn Fn(&Value) -> Option<Value>| -> Vec<Value> {
        l.iter().enumerate().filter_map(|(i, x)| {
            let mut b = f(x)?;
            b["position"] = (m + i).into();
            Some(b)
        }).collect()
    };
    let apa = |x: &Value| {
        let mut b = baris(if x["item"].is_object() { &x["item"] } else { &x["track"] }, None)?;
        b["added_at"] = x["added_at"].clone();
        Some(b)
    };
    match jenis(u) {
        "playlist" if u == SUKA => {
            let (l, semua) = halaman("me/tracks", m, n, 50).map_err(|e| e.1)?;
            let mut o = meta(u)?;
            (o["tracks"], o["track_count"]) = (nomori(l, &apa).into(), semua.into());
            Ok(o)
        }
        "playlist" => {
            let j = format!("playlists/{id}/items?additional_types=track,episode");
            let (o, l) = std::thread::scope(|s| {
                let o = s.spawn(|| meta(u));
                let l = halaman(&j, m, n, 100);
                (o.join().unwrap_or(Err("Spotify isn't responding. Try again.".into())), l)
            });
            let ((l, semua), mut o) = (l.map_err(|e| if e.0 == 404 || e.0 == 403 { BAGI.into() } else { e.1 })?, o?);
            (o["tracks"], o["track_count"]) = (nomori(l, &apa).into(), semua.into());
            Ok(o)
        }
        "album" => {
            let v = ambil(&format!("albums/{id}"))?;
            let mut a = v.clone();
            if let Some(o) = a.as_object_mut() {
                o.remove("tracks");
            }
            baris(&a, None);
            let semua = v["tracks"]["total"].as_u64().unwrap_or(0) as usize;
            let mut l: Vec<Value> = if m == 0 { daftar(&v["tracks"]["items"]).to_vec() } else { vec![] };
            if l.len() < n && m + l.len() < semua {
                l.extend(halaman(&format!("albums/{id}/tracks"), m + l.len(), n - l.len(), 50).map_err(|e| e.1)?.0)
            }
            l.truncate(n);
            Ok(json!({"uri": u, "name": v["name"], "track_count": semua, "tracks": nomori(l, &|x| baris(x, Some(&a)))}))
        }
        "show" => {
            let (l, semua) = halaman(&format!("shows/{id}/episodes"), m, n, 50).map_err(|e| e.1)?;
            Ok(json!({"uri": u, "name": "", "track_count": semua, "tracks": nomori(l, &|x| baris(x, None))}))
        }
        _ => Err("There are no songs to show here.".into()),
    }
}
fn koleksi() -> Result<Value, String> {
    let r = std::thread::scope(|s| {
        [("me/playlists", 50), ("me/albums", 50), ("me/shows", 50)].map(|(j, n)| s.spawn(move || halaman(j, 0, 500, n).map_err(|e| e.1))).map(|x| x.join().unwrap_or(Err("Spotify isn't responding. Try again.".into())))
    });
    let [p, a, s] = r;
    let p = p?.0;
    let id = aku()?["username"].clone();
    *kunci(&VERSI) = p
        .iter()
        .map(|x| {
            let v = Some(t(x, "snapshot_id")).filter(|v| !v.is_empty()).map_or_else(|| format!("#{}", x["items"]["total"]), String::from);
            (t(x, "uri").to_string(), v, x["owner"]["id"] == id || x["collaborative"] == true)
        })
        .collect();
    let mut l: Vec<Value> = p.iter().filter_map(|x| baris(x, None)).collect();
    let bertanggal = |x: &Value, k: &str| {
        let mut b = baris(&x[k], None)?;
        b["added_at"] = x["added_at"].clone();
        Some(b)
    };
    l.extend(a.map(|a| a.0.iter().filter_map(|x| bertanggal(x, "album")).collect()).unwrap_or_else(|_| vec![]));
    let mut v = ambil("me/following?type=artist&limit=50").unwrap_or_default();
    for _ in 0..10 {
        l.extend(banyak(&v["artists"]["items"]));
        let Some(k) = v["artists"]["cursors"]["after"].as_str().map(String::from) else { break };
        v = ambil(&format!("me/following?type=artist&limit=50&after={}", sandi(&k))).unwrap_or_default()
    }
    l.extend(s.map(|a| a.0.iter().filter_map(|x| bertanggal(x, "show")).collect()).unwrap_or_else(|_| vec![]));
    Ok(json!({"items": l, "has_more": false}))
}
fn tersimpan(l: &[&str]) -> Result<Value, String> {
    let k: Vec<&str> = l.iter().copied().filter(|u| *u != SUKA).take(40).collect();
    let mut o = Map::new();
    if !k.is_empty() {
        let v = ambil(&format!("me/library/contains?uris={}", sandi(&k.join(","))))?;
        o.extend(k.iter().zip(daftar(&v)).map(|(u, y)| (u.to_string(), y.clone())))
    }
    if l.contains(&SUKA) {
        o.insert(SUKA.into(), true.into());
    }
    Ok(json!({ "contains": o }))
}
fn alat() -> Result<Value, String> {
    let v = ambil("me/player/devices")?;
    let ini = soloist::nomor_alat();
    let l: Vec<Value> = daftar(&v["devices"])
        .iter()
        .filter(|d| d["is_restricted"] != true || t(d, "id") == ini.as_deref().unwrap_or("-"))
        .map(|d| json!({"device_id": d["id"], "name": d["name"], "device_type": d["type"], "is_self": ini.is_some() && d["id"].as_str() == ini.as_deref(), "is_active": d["is_active"], "volume": d["volume_percent"]}))
        .collect();
    Ok(json!({ "devices": l }))
}
pub fn cari_alat() -> Result<Option<String>, String> {
    let v = ambil("me/player/devices")?;
    Ok(daftar(&v["devices"]).iter().find(|d| t(d, "name") == soloist::ALAT).map(|d| t(d, "id").to_string()).filter(|x| !x.is_empty()))
}

fn tambah(u: &str, l: &[&str], ke: Option<usize>) -> Result<Value, String> {
    let mut v = json!({ "uris": l });
    if let Some(k) = ke {
        v["position"] = k.into()
    }
    lupa(u);
    suruh("POST", &format!("playlists/{}/items", nomor(u)), Some(v))
}
fn alamat_di(u: &str, m: usize) -> Result<String, String> {
    let v = ambil(&format!("playlists/{}/items?limit=1&offset={m}&additional_types=track,episode", nomor(u)))?;
    let x = &v["items"][0];
    Ok(t(if x["item"].is_object() { &x["item"] } else { &x["track"] }, "uri").into())
}
pub fn susun(u: &str, l: &str, dari: Option<usize>, ke: usize) -> Result<String, String> {
    match dari {
        None => tambah(u, &[l], Some(ke))?,
        Some(d) => {
            if alamat_di(u, d)? != l {
                return Err("This playlist just changed. Open it again first.".into());
            }
            suruh("PUT", &format!("playlists/{}/items", nomor(u)), Some(json!({"range_start": d, "insert_before": ke, "range_length": 1})))?
        }
    };
    Ok("{}".into())
}
/// Pindahan (awal, tujuan, panjang) yang dijalankan berurutan supaya semua nomor di `p` berkumpul di depan `ke`.
pub fn langkah_pindah(p: &[usize], ke: usize, maks: usize) -> Vec<(usize, usize, usize)> {
    let mut blok: Vec<(usize, usize)> = vec![];
    for &x in p {
        match blok.last_mut() {
            Some((a, n)) if *a + *n == x && x != ke && *n < maks => *n += 1,
            _ => blok.push((x, 1)),
        }
    }
    let (atas, bawah): (Vec<_>, Vec<_>) = blok.into_iter().partition(|b| b.0 < ke);
    let (mut a, mut b) = (ke, ke);
    let mut o = vec![];
    for (i, n) in atas.into_iter().rev() {
        o.push((i, a, n));
        a -= n
    }
    for (i, n) in bawah {
        o.push((i, b, n));
        b += n
    }
    o.retain(|(i, k, n)| i != k && i + n != *k);
    o
}
pub fn pindah_banyak(u: &str, p: &[usize], ke: usize) -> Result<(), String> {
    for (i, k, n) in langkah_pindah(p, ke, 100) {
        suruh("PUT", &format!("playlists/{}/items", nomor(u)), Some(json!({"range_start": i, "insert_before": k, "range_length": n})))?;
    }
    Ok(())
}
static VERSI: Mutex<Vec<(String, String, bool)>> = Mutex::new(vec![]);
pub fn versi(u: &str) -> Option<(String, bool)> {
    kunci(&VERSI).iter().find(|x| x.0 == u).map(|x| (x.1.clone(), x.2))
}
pub fn lupa_versi(u: &str) {
    if let Some(x) = kunci(&VERSI).iter_mut().find(|x| x.0 == u) {
        x.1.clear()
    }
}
pub fn alamat_semua(u: &str) -> Result<Vec<String>, String> {
    if u == SUKA || u.ends_with(":collection") {
        return crate::cari::lagu_suka();
    }
    let (l, _) = halaman(&format!("playlists/{}/items?additional_types=track,episode&fields=total,items(item(uri),track(uri))", nomor(u)), 0, 11_000, 100).map_err(|e| e.1)?;
    Ok(l.iter().map(|x| t(if x["item"].is_object() { &x["item"] } else { &x["track"] }, "uri").to_string()).collect())
}
fn kembaran(l: &[String], n: &[usize]) -> Vec<(usize, String)> {
    let sisa = l.iter().enumerate().filter(|(i, _)| !n.contains(i)).map(|x| x.1);
    sisa.enumerate().filter(|(_, x)| n.iter().any(|i| l[*i] == **x)).map(|(i, x)| (i, x.clone())).collect()
}
fn buang(u: &str, n: usize) -> Result<Value, String> {
    let l = alamat_semua(u)?;
    buang_banyak(u, &l, &[n])
}
pub fn buang_banyak(u: &str, l: &[String], n: &[usize]) -> Result<Value, String> {
    if n.iter().any(|i| l.get(*i).is_none_or(|x| x.is_empty())) {
        return Err("This playlist just changed. Open it again first.".into());
    }
    let mut x: Vec<&String> = n.iter().map(|i| &l[*i]).collect();
    x.sort();
    x.dedup();
    for c in x.chunks(100) {
        suruh("DELETE", &format!("playlists/{}/items", nomor(u)), Some(json!({"items": c.iter().map(|x| json!({ "uri": x })).collect::<Vec<_>>()})))?;
    }
    for (p, x) in kembaran(l, n) {
        tambah(u, &[&x], Some(p))?;
    }
    lupa(u);
    Ok(Value::Null)
}
fn sampul(u: &str, f: &str) -> Result<(), String> {
    let b = std::fs::read(f).map_err(|_| "Couldn't open that image.".to_string())?;
    kirim("PUT", &format!("playlists/{}/images", nomor(u)), Isi::Jpeg(&masuk::base64(&b, false))).map(drop).map_err(|e| e.1)
}
fn satu(o: &Value) -> Result<Value, String> {
    let mut d = json!({"name": o["name"], "public": o["public"], "description": o["description"]});
    let kosong = t(o, "description").is_empty();
    match t(o, "op") {
        "playlist_create" => {
            if kosong {
                d.as_object_mut().map(|d| d.remove("description"));
            }
            let v = suruh("POST", "me/playlists", Some(d))?;
            if let Some(f) = o["image_file"].as_str() {
                sampul(t(&v, "uri"), f)?
            }
            Ok(json!({"uri": v["uri"]}))
        }
        "playlist_update" => {
            let u = t(o, "playlist_uri");
            let j = format!("playlists/{}", nomor(u));
            lupa(u);
            match kirim("PUT", &j, Isi::Json(&d)) {
                Err((400, _)) if kosong => {
                    d.as_object_mut().map(|d| d.remove("description"));
                    suruh("PUT", &j, Some(d))?
                }
                r => r.map_err(|e| e.1)?,
            };
            if let Some(f) = o["image_file"].as_str() {
                sampul(u, f)?
            }
            lupa(u);
            Ok(json!({ "uri": u }))
        }
        "playlist_add" => {
            let l: Vec<&str> = daftar(&o["track_uris"]).iter().filter_map(|x| x.as_str()).collect();
            tambah(t(o, "playlist_uri"), &l, o["position"].as_u64().map(|x| x as usize))
        }
        _ => Err("Folders need the Spotify app, so they aren't available here.".into()),
    }
}
pub fn rombongan(ops: &Value) -> Result<Vec<Value>, String> {
    daftar(ops).iter().map(satu).collect()
}

pub fn beranda() -> Result<Value, String> {
    let r = std::thread::scope(|s| {
        ["me/top/tracks?limit=50&time_range=short_term", "me/top/artists?limit=20&time_range=medium_term", "me/player/recently-played?limit=50"].map(|j| s.spawn(move || ambil(j))).map(|x| x.join().unwrap_or(Err("Spotify isn't responding. Try again.".into())))
    });
    let [lagu, artis, baru] = r;
    let (lagu, artis, baru) = (lagu?, artis.unwrap_or_default(), baru.unwrap_or_default());
    let baris_unik = |l: Vec<Value>, n: usize| {
        let mut o: Vec<Value> = vec![];
        for x in l {
            if o.len() < n && !o.iter().any(|y| y["uri"] == x["uri"]) {
                o.push(x)
            }
        }
        o
    };
    let album = |l: &mut dyn Iterator<Item = &Value>| baris_unik(l.filter_map(|x| baris(&x["album"], None)).collect(), 18);
    let sering = album(&mut daftar(&lagu["items"]).iter());
    let terakhir = album(&mut daftar(&baru["items"]).iter().map(|x| &x["track"]));
    Ok(json!({"lagu": baris_unik(banyak(&lagu["items"]), 18), "sering": sering, "artis": banyak(&artis["items"]), "terakhir": terakhir}))
}

fn main(v: Value) -> Result<(), String> {
    let id = soloist::cari_alat()?;
    let r = suruh("PUT", &format!("me/player/play?device_id={}", sandi(&id)), Some(v.clone()));
    if r.is_err() {
        // Alatnya bisa berganti nomor sesudah Soloist dinyalakan ulang.
        soloist::lupa_alat();
        let id = soloist::cari_alat()?;
        return suruh("PUT", &format!("me/player/play?device_id={}", sandi(&id)), Some(v)).map(drop);
    }
    Ok(())
}
/// Liked Songs tidak bisa dimuat Soloist sebagai satu playlist, jadi lagunya dikirim sebagai daftar.
fn suka(mulai: Option<&str>) -> Result<(), String> {
    let l = crate::cari::lagu_suka()?;
    let l: Vec<&String> = l.iter().filter(|x| x.starts_with("spotify:track:")).collect();
    if l.is_empty() {
        return Err("There are no songs to play.".into());
    }
    let i = mulai.and_then(|u| l.iter().position(|x| *x == u)).unwrap_or(0);
    let awal = i.saturating_sub(100).min(l.len().saturating_sub(500));
    let l = &l[awal..l.len().min(awal + 500)];
    main(json!({ "uris": l, "offset": {"position": i - awal} }))
}
/// `sebaris` = lagu lain di daftar tempat lagu itu diklik. Dikirim sekaligus: lagu yang dititip ke antrean lalu dilompati bisa kalah cepat, sehingga yang terputar lagu lain.
pub fn putar(_: &Pusat, u: &str, dari_antrean: bool, dari: &str, sebaris: &[String]) -> Result<(), String> {
    soloist::siap()?;
    if !dari_antrean {
        soloist::dari_suka(u == SUKA || dari == SUKA)
    }
    if u == SUKA {
        return suka(None);
    }
    let langsung = || soloist::perintah(json!({"command": "play", "uri": u})).map(drop);
    if jenis(u) != "track" && jenis(u) != "episode" {
        return langsung();
    }
    if dari_antrean {
        let v = soloist::antre()?;
        let i = daftar(&v["next_tracks"]).iter().position(|x| t(x, "uri") == u).ok_or("The queue just changed. Try again.")?;
        if i < 12 {
            for _ in 0..=i {
                soloist::perintah(json!({"command": "skip_next"}))?;
            }
            return Ok(());
        }
        return langsung();
    }
    if dari == SUKA {
        return suka(Some(u));
    }
    if !dari.is_empty() && ["playlist", "album"].contains(&jenis(dari)) {
        return main(json!({"context_uri": dari, "offset": {"uri": u}}));
    }
    if let Some(i) = sebaris.iter().position(|x| x == u) {
        return main(json!({"uris": sebaris, "offset": {"position": i}}));
    }
    langsung()
}

#[cfg(test)]
mod tes {
    use super::*;
    #[test]
    fn kembaran_kembali() {
        let l: Vec<String> = "abacada".chars().map(String::from).collect();
        for n in 0..l.len() {
            let mut h = l.clone();
            h.retain(|x| *x != l[n]);
            kembaran(&l, &[n]).into_iter().for_each(|(p, x)| h.insert(p, x));
            let mut harap = l.clone();
            harap.remove(n);
            assert_eq!(h, harap, "{n}");
        }
        let mut h: Vec<String> = "ccd".chars().filter(|c| *c == 'd').map(String::from).collect();
        kembaran(&l, &[0, 1, 3]).into_iter().for_each(|(p, x)| h.insert(p, x));
        assert_eq!(h.concat(), "aada");
    }
    #[test]
    fn pindah_banyak_benar() {
        const N: usize = 9;
        for pilih in 1u32..1 << N {
            let p: Vec<usize> = (0..N).filter(|i| pilih >> i & 1 == 1).collect();
            for ke in 0..=N {
                let sisa = |a: std::ops::Range<usize>| a.filter(|i| !p.contains(i)).collect::<Vec<_>>();
                let harap = [sisa(0..ke), p.clone(), sisa(ke..N)].concat();
                for maks in [1, 2, 100] {
                    let mut l: Vec<usize> = (0..N).collect();
                    for (i, k, n) in langkah_pindah(&p, ke, maks) {
                        let b: Vec<usize> = l.drain(i..i + n).collect();
                        let k = if k > i { k - n } else { k };
                        l.splice(k..k, b);
                    }
                    assert_eq!(l, harap, "{p:?} ke {ke} maks {maks}");
                }
            }
        }
    }
    #[test]
    fn ep_bukan_album() {
        for (i, (j, n, harap)) in [("single", 6, "EP"), ("ep", 2, "EP"), ("single", 3, "Single"), ("album", 6, "Album"), ("compilation", 20, "Compilation")].into_iter().enumerate() {
            let a = json!({"uri": format!("spotify:album:ep{i}"), "name": "R", "album_type": j, "total_tracks": n});
            assert_eq!(rilis(t(&a, "uri")), "Album");
            baris(&json!({"uri": "spotify:track:ep", "name": "L", "album": a}), None);
            assert_eq!(rilis(t(&a, "uri")), harap);
            assert_eq!(t(&kenalkan(&a), "type"), harap);
        }
    }
    #[test]
    fn bentuk_sama() {
        let v = json!({"uri": "spotify:track:1", "name": "L", "duration_ms": 5, "explicit": true, "artists": [{"name": "A", "uri": "spotify:artist:1"}],
            "album": {"uri": "spotify:album:1", "name": "M", "release_date": "2020", "images": [{"url": "b", "width": 640}, {"url": "s", "width": 300}, {"url": "k", "width": 64}]}});
        let b = baris(&v, None).unwrap();
        assert_eq!((t(&b, "image"), t(&b["album"], "name"), t(&b["artists"][0], "name")), ("s", "M", "A"));
        let e = kenal("spotify:track:1").unwrap();
        assert_eq!((t(&e["parent"], "uri"), e["metadata"][0]["value"].as_str()), ("spotify:album:1", Some("5")));
        assert!(baris(&Value::Null, None).is_none());
    }
}
