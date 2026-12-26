// Login akun Spotify lewat browser, dengan cara resmi (Authorization Code + PKCE).
// Sandinya diketik di situs Spotify sendiri; yang sampai ke sini cuma izin yang bisa dicabut kapan saja.
use crate::data::{agen, catat, kini, kunci, sandi, simpan, sistem};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

/// Alamat yang harus didaftarkan user di dashboard Spotify.
pub const ALAMAT: &str = "http://127.0.0.1:8989/login";
const IZIN: &str = "user-read-private user-library-read user-library-modify user-follow-read user-follow-modify user-top-read user-read-recently-played user-read-playback-state user-modify-playback-state user-read-playback-position playlist-read-private playlist-read-collaborative playlist-modify-public playlist-modify-private ugc-image-upload";
pub const ULANG: &str = "Log in to Spotify again from your profile menu.";

/// Alamat server Spotify. Saat diuji boleh diarahkan ke server tiruan di laptop ini.
pub fn server(asli: &str) -> String {
    #[cfg(feature = "uji")]
    if let Ok(u) = std::env::var("HALO_UJI_API") {
        return u;
    }
    asli.into()
}
pub fn buka(u: &str) {
    #[cfg(feature = "uji")]
    return println!("buka {u}");
    #[cfg(not(feature = "uji"))]
    unsafe {
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        ShellExecuteW(None, PCWSTR::null(), &windows::core::HSTRING::from(u), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

// ---------- alat kecil ----------
pub fn acak(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    let _ = unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    b
}
pub fn base64(b: &[u8], url: bool) -> String {
    let a: &[u8; 64] = if url { b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_" } else { b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/" };
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                o.push(a[(n >> (18 - 6 * i)) as usize & 63] as char)
            } else if !url {
                o.push('=')
            }
        }
    }
    o
}
fn sha256(b: &[u8]) -> [u8; 32] {
    let mut o = [0u8; 32];
    let _ = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o) };
    o
}
/// Dikunci dengan akun Windows ini, jadi berkasnya tidak berguna kalau disalin ke laptop lain.
fn kunci_windows(b: &[u8], tutup: bool) -> Option<Vec<u8>> {
    unsafe {
        let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
        let mut o = CRYPT_INTEGER_BLOB::default();
        if tutup {
            CryptProtectData(&i, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()?
        } else {
            CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()?
        }
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(o.pbData as *mut _));
        Some(v)
    }
}

// ---------- izin yang tersimpan ----------
#[derive(Default, Clone)]
struct Izin {
    klien: String,
    segar: String,
    pakai: String,
    habis: i64,
}
static IZINKU: Mutex<Option<Izin>> = Mutex::new(None);
/// Penyegaran izin cukup satu dalam satu waktu. Dipisah dari IZINKU supaya menu tidak ikut menunggu internet.
static MENYEGARKAN: Mutex<()> = Mutex::new(());
fn berkas() -> PathBuf {
    sistem().join("akun.dat")
}
fn baca() -> Izin {
    let v: Value = std::fs::read(berkas()).ok().and_then(|b| kunci_windows(&b, false)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    Izin { klien: t("klien"), segar: t("segar"), ..Default::default() }
}
fn tulis(i: &Izin) {
    let r = kunci_windows(json!({"klien": i.klien, "segar": i.segar}).to_string().as_bytes(), true).ok_or(String::from("enkripsi gagal")).and_then(|b| simpan(&berkas(), b).map_err(|e| e.to_string()));
    if let Err(e) = r {
        catat(format!("akun tidak tersimpan: {e}"))
    }
}
/// Client ID terakhir, supaya tidak perlu ditempel ulang waktu masa izinnya habis.
pub fn klien() -> String {
    kunci(&IZINKU).get_or_insert_with(baca).klien.clone()
}
pub fn ada() -> bool {
    !kunci(&IZINKU).get_or_insert_with(baca).segar.is_empty()
}
pub fn keluar() {
    NOMOR.fetch_add(1, Relaxed);
    let mut g = kunci(&IZINKU);
    let _ = std::fs::remove_file(berkas());
    *g = Some(Izin::default())
}

/// Tukar kode atau izin lama dengan izin baru.
fn tukar(f: &[(&str, &str)]) -> Result<Value, (String, bool)> {
    match agen().post(&format!("{}/api/token", server("https://accounts.spotify.com"))).timeout(Duration::from_secs(20)).send_form(f) {
        Ok(r) => r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or(("Spotify sent an unexpected answer. Try again.".into(), false)),
        Err(ureq::Error::Status(k, r)) => {
            let v: Value = r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let e = v["error"].as_str().unwrap_or("");
            catat(format!("login Spotify: {k} {e}"));
            Err(match e {
                "invalid_client" => ("Spotify doesn't recognize that Client ID. Check it in the dashboard.".into(), false),
                "invalid_grant" => (ULANG.into(), true),
                _ => ("Spotify couldn't log you in right now. Try again.".into(), false),
            })
        }
        Err(e) => {
            catat(format!("login Spotify: {}", e.kind()));
            Err(("Couldn't reach Spotify. Check your internet connection.".into(), false))
        }
    }
}
fn terapkan(i: &mut Izin, v: &Value) -> bool {
    let Some(p) = v["access_token"].as_str() else { return false };
    i.pakai = p.into();
    i.habis = kini() + v["expires_in"].as_i64().unwrap_or(3600) * 1000 - 90_000;
    // Kalau dapat izin penyegar baru, yang lama langsung tidak berlaku.
    if let Some(s) = v["refresh_token"].as_str() {
        i.segar = s.into()
    }
    true
}
/// Izin yang masih berlaku. `tolak` = izin yang barusan ditolak Spotify, jadi harus diganti.
pub fn izin(tolak: &str) -> Result<String, String> {
    let ada = || {
        let i = kunci(&IZINKU).get_or_insert_with(baca).clone();
        if i.segar.is_empty() {
            return Err(ULANG.to_string());
        }
        let y = !i.pakai.is_empty() && i.pakai != tolak && kini() < i.habis;
        Ok((i, y))
    };
    if let (i, true) = ada()? {
        return Ok(i.pakai);
    }
    let _satu = kunci(&MENYEGARKAN);
    let (mut i, y) = ada()?; // bisa saja baru disegarkan sementara menunggu giliran
    if y {
        return Ok(i.pakai);
    }
    let lama = i.segar.clone();
    let r = tukar(&[("grant_type", "refresh_token"), ("refresh_token", &lama), ("client_id", &i.klien)]);
    let mut g = kunci(&IZINKU);
    // Sementara menunggu, user bisa saja keluar atau login dengan akun lain; jawaban ini sudah tidak dipakai.
    if g.as_ref().is_none_or(|k| k.segar != lama) {
        return Err(ULANG.into());
    }
    match r {
        Ok(v) if terapkan(&mut i, &v) => {
            tulis(&i);
            let p = i.pakai.clone();
            *g = Some(i);
            Ok(p)
        }
        Ok(_) => Err("Spotify sent an unexpected answer. Try again.".into()),
        Err((e, cabut)) => {
            if cabut {
                (i.segar, i.pakai) = (String::new(), String::new());
                tulis(&i);
                *g = Some(i)
            }
            Err(e)
        }
    }
}

// ---------- login lewat browser ----------
static NOMOR: AtomicU32 = AtomicU32::new(0);
pub fn batal() {
    NOMOR.fetch_add(1, Relaxed);
}
pub fn sah_klien(k: &str) -> bool {
    k.len() == 32 && k.bytes().all(|c| c.is_ascii_hexdigit())
}
fn halaman(ok: bool) -> String {
    let (j, k) = if ok { ("You're logged in", "Go back to Halochord to finish setting up. You can close this tab.") } else { ("Login didn't finish", "Go back to Halochord and try again.") };
    let isi = format!("<!doctype html><meta charset=utf-8><title>Halochord</title><body style=\"margin:0;height:100vh;display:grid;place-items:center;background:#120c18;color:#fff;font:16px system-ui;text-align:center\"><div><h1 style=\"font-size:30px;margin:0 0 10px\">{j}</h1><p style=\"margin:0;opacity:.75\">{k}</p></div>");
    format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{isi}", isi.len())
}
/// Isi alamat balik: (kode, state, salah).
fn urai(baris: &str) -> Option<(String, String, String)> {
    let u = baris.strip_prefix("GET /login?")?.split(' ').next()?;
    let ambil = |k: &str| u.split('&').find_map(|x| x.strip_prefix(k)?.strip_prefix('=')).unwrap_or("").to_string();
    Some((ambil("code"), ambil("state"), ambil("error")))
}
/// Buka halaman login Spotify dan tunggu user selesai, paling lama 10 menit.
pub fn masuk(klien: &str) -> Result<(), String> {
    if !sah_klien(klien) {
        return Err("That doesn't look like a Client ID. It has 32 letters and numbers.".into());
    }
    let no = NOMOR.fetch_add(1, Relaxed) + 1;
    // Spotify membolehkan nomor pintu lain selama alamatnya 127.0.0.1 dan ujungnya sama.
    let l = TcpListener::bind("127.0.0.1:8989").or_else(|_| TcpListener::bind("127.0.0.1:0")).map_err(|_| "Halochord couldn't wait for Spotify's answer. Restart your laptop and try again.".to_string())?;
    let _ = l.set_nonblocking(true);
    let balik = format!("http://127.0.0.1:{}/login", l.local_addr().map_or(8989, |a| a.port()));
    let (rahasia, state) = (base64(&acak(48), true), base64(&acak(18), true));
    let sidik = base64(&sha256(rahasia.as_bytes()), true);
    buka(&format!(
        "{}/authorize?client_id={klien}&response_type=code&redirect_uri={}&state={state}&scope={}&code_challenge_method=S256&code_challenge={sidik}",
        server("https://accounts.spotify.com"),
        sandi(&balik),
        sandi(IZIN)
    ));
    let mulai = Instant::now();
    while mulai.elapsed() < Duration::from_secs(600) {
        if NOMOR.load(Relaxed) != no {
            return Err(String::new());
        }
        let Ok((mut s, _)) = l.accept() else {
            std::thread::sleep(Duration::from_millis(120));
            continue;
        };
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
        let mut b = [0u8; 8192];
        let n = s.read(&mut b).unwrap_or(0);
        let t = String::from_utf8_lossy(&b[..n]).into_owned();
        let Some((kode, st, salah)) = urai(&t) else {
            let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            continue;
        };
        // Jawaban yang bukan dari permintaan ini diabaikan.
        if st != state {
            let _ = s.write_all(halaman(false).as_bytes());
            continue;
        }
        if !salah.is_empty() || kode.is_empty() {
            let _ = s.write_all(halaman(false).as_bytes());
            return Err(if salah == "access_denied" { "You didn't allow access, so nothing was connected.".into() } else { "Spotify couldn't log you in. Check the Client ID and the redirect address.".into() });
        }
        let r = tukar(&[("grant_type", "authorization_code"), ("code", &kode), ("redirect_uri", &balik), ("client_id", klien), ("code_verifier", &rahasia)]);
        let mut i = Izin { klien: klien.into(), ..Default::default() };
        let ok = match &r {
            Ok(v) => terapkan(&mut i, v) && !i.segar.is_empty(),
            Err(_) => false,
        };
        let _ = s.write_all(halaman(ok).as_bytes());
        if ok {
            let mut g = kunci(&IZINKU);
            tulis(&i);
            *g = Some(i);
            return Ok(());
        }
        return Err(r.err().map_or("Spotify sent an unexpected answer. Try again.".into(), |e| if e.1 { "That login expired. Try again.".into() } else { e.0 }));
    }
    Err("Login took too long. Try again.".into())
}

#[cfg(test)]
mod tes {
    use super::*;
    #[test]
    fn sandi_pkce() {
        // Contoh resmi dari RFC 7636.
        assert_eq!(base64(&sha256(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), true), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!((base64(b"ab", false), base64(b"a", false), base64(b"abc", false)), ("YWI=".into(), "YQ==".into(), "YWJj".into()));
        assert_ne!(acak(16), acak(16));
        let r = b"rahasia";
        let k = kunci_windows(r, true).unwrap();
        assert!(!k.windows(7).any(|w| w == r) && kunci_windows(&k, false).unwrap() == r);
        assert_eq!(urai("GET /login?code=A1&state=B2 HTTP/1.1\r\n"), Some(("A1".into(), "B2".into(), String::new())));
        assert_eq!(urai("GET /favicon.ico HTTP/1.1"), None);
    }
}
