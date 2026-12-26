// Halaman Settings, lompat cepat (Ctrl+K), salin dan tempel tautan lagu, gerak di daftar lewat keyboard, gulir otomatis, dan perintah dari terminal.
use crate::app::*;
use crate::data::{sistem, SISTEM};
use crate::fitur::Bentuk;
use crate::kanvas::*;
use crate::tampilan::{id, isian_id, redup};
use crate::{cari, gambar, ikon, jendela, luar, soloist, suara};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Instant;

/// Gulir otomatis dengan klik roda mouse: titik awalnya dan daftar yang digerakkan.
pub struct Luncur {
    x: f32,
    y: f32,
    ke: u8,
    sejak: Instant,
    jauh: bool,
}
pub struct Besar {
    pub b: Option<Bitmap>,
    pub sejak: Instant,
    u: String,
}
#[derive(Default)]
pub struct Setara {
    pub terang: bool,
    pub tenang: bool,
    pub padat: bool,
    pub nada: usize,
    pub otomatis: usize,
    pub luncur: Option<Luncur>,
    pub besar: Option<Besar>,
    /// Kotak cari di halaman Settings.
    pub cari: Isian,
    /// Ukuran simpanan cover di laptop.
    pub cover: Option<(usize, u64)>,
    /// Baris lagu yang sedang ditunjuk lewat keyboard (mulai dari 0), dan apakah garisnya ditampilkan.
    pub baris: Option<usize>,
    pub garis: bool,
    /// Letak daftar lagu di halaman: awalnya, tinggi tiap baris, dan tinggi layarnya.
    pub tabel: (f32, f32, f32),
    /// Lagu yang ditunjuk begitu albumnya terbuka.
    pub tuju: Option<String>,
    pub lompat: usize,
    /// Baris di kolom kiri, untuk klik dua kali.
    pub sisi: Vec<(u64, Isi)>,
    pub rilis: Vec<Isi>,
    pub episode: Vec<Isi>,
    pub utama: [f32; 3],
}
/// Setelan yang perlu diketahui sebelum jendelanya ada.
pub fn tersimpan(k: &str) -> bool {
    std::fs::read_to_string(sistem().join("setelan.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).is_some_and(|v| v[k] == true)
}
/// Tautan Spotify (open.spotify.com atau spotify:...) jadi alamat lagu, album, dan seterusnya.
pub fn tautan(t: &str) -> Option<String> {
    let t = t.trim();
    let l: Vec<&str> = if let Some(s) = t.strip_prefix("spotify:") {
        s.split(':').collect()
    } else {
        let s = t.strip_prefix("https://").or(t.strip_prefix("http://")).unwrap_or(t).strip_prefix("open.spotify.com/")?;
        s.split(['?', '#']).next()?.split('/').filter(|x| !x.starts_with("intl-") && *x != "embed").collect()
    };
    let [j, i] = l[..] else { return None };
    let u = format!("spotify:{j}:{i}");
    (["track", "album", "artist", "playlist", "show", "episode"].contains(&j) && i.len() == 22 && i.bytes().all(|c| c.is_ascii_alphanumeric()) && cari::sah(&u)).then_some(u)
}
pub fn alamat_web(u: &str) -> String {
    format!("https://open.spotify.com/{}", u.split(':').skip(1).collect::<Vec<_>>().join("/"))
}
/// Keterangan playlist dipecah: tulisan biasa, dan tulisan yang bisa diklik beserta tujuannya. Kosong kalau tidak ada tautannya.
pub fn potongan(t: &str) -> Vec<(String, Option<String>)> {
    static R: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    let Some(r) = R.get_or_init(|| regex::Regex::new(r#"(?is)<a\s[^>]*?href\s*=\s*["']?([^"'>\s]+)["']?[^>]*>(.*?)</a>"#).ok()) else { return vec![] };
    let (mut o, mut i) = (vec![], 0);
    for c in r.captures_iter(t) {
        let (Some(m), Some(h), Some(n)) = (c.get(0), c.get(1), c.get(2)) else { continue };
        o.push((polos_utuh(&t[i..m.start()]), None));
        let h = polos(h.as_str());
        o.push((polos_utuh(n.as_str()), tautan(&h).or((h.starts_with("https://") || h.starts_with("http://")).then_some(h))));
        i = m.end()
    }
    if i > 0 {
        o.push((polos_utuh(&t[i..]), None))
    }
    o.retain(|x| !x.0.is_empty());
    o
}

enum Kendali {
    Geser(bool, Rc<dyn Fn(&mut App, bool)>),
    Pilihan(usize, &'static [&'static str], Rc<dyn Fn(&mut App, usize)>),
    Tombol(&'static str, Aksi),
    Kosong,
}
const IKUT: &str = if cfg!(windows) { "Match Windows" } else if cfg!(target_os = "macos") { "Match macOS" } else { "Match system" };
struct Setel {
    n: String,
    k: String,
    c: Kendali,
}
fn setel(n: &str, k: impl Into<String>, c: Kendali) -> Setel {
    Setel { n: n.into(), k: k.into(), c }
}
struct Tuju {
    d: &'static str,
    n: String,
    k: String,
    x: Option<Isi>,
    f: Aksi,
}

pub const BANTUAN: &str = "Halofy is controlled with:
  play-pause, play, pause, next, previous
  seek <seconds>, seek -- -15, seek-to <seconds>
  volume <0-100>, volume-up [n], volume-down [n], mute
  shuffle [on|off|smart], repeat [off|context|track], like
  play-uri <link>, play-search [--kind artist|album|playlist] <words>
  now-playing [--raw], show, or a Spotify link to open it";
impl App {
    // ---------- setelan ----------
    pub fn ya(&self, k: &str) -> bool {
        // Yang satu ini menyala sejak awal: tanpa itu lagunya berhenti begitu layar mati.
        self.setelan[k].as_bool().unwrap_or(k == "terjaga")
    }
    /// Baca lagi setelan yang memengaruhi tampilan, termasuk yang mengikuti Windows.
    pub fn terapkan(&mut self) {
        let lama = self.st.terang;
        self.st.terang = match self.setelan["tema"].as_u64() {
            Some(1) => true,
            Some(2) => luar::terang(),
            _ => false,
        };
        self.st.tenang = match self.setelan["tenang"].as_u64() {
            Some(1) => true,
            Some(2) => false,
            _ => luar::tenang(),
        };
        self.st.padat = self.ya("padat");
        self.st.nada = (self.setelan["nada_bar"].as_u64().unwrap_or(0) as usize).min(2);
        if lama != self.st.terang {
            self.warna_tepi()
        }
    }
    pub fn warna_tepi(&self) {
        let c = self.st.utama.map(|v| if self.st.terang { 0.8 + v * 0.18 } else { v * 0.36 + 8.0 / 255.0 });
        jendela::warna(c.iter().fold(0, |a, v| a << 8 | (v * 255.0) as u32))
    }
    fn atur_setelan(&mut self, k: &'static str, v: impl Into<Value>) {
        self.setelan[k] = v.into();
        self.simpan_setelan();
        self.terapkan()
    }
    pub fn buka_setelan(&mut self) {
        self.st.otomatis = luar::otomatis();
        self.ukur_cover();
        if self.h().k == K::Setelan {
            return self.rumah = true;
        }
        self.st.cari = Isian::default();
        self.pindah(Halaman { k: K::Setelan, judul: "Settings".into(), ..Default::default() });
    }
    fn ukur_cover(&mut self) {
        self.kerja(|| {
            let l = std::fs::read_dir(sistem().join("simpanan")).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).filter(|m| m.is_file());
            l.fold((0, 0), |a, m| (a.0 + 1, a.1 + m.len()))
        }, |a, n| a.st.cover = Some(n))
    }
    /// Baris-baris beranda yang bisa disembunyikan.
    fn rak(&self) -> Vec<&'static str> {
        let mut l = vec!["Jump back in", "New releases from your artists", "New podcast episodes"];
        l.extend(if soloist::nyala() { ["Albums you keep coming back to", "Your top songs this month", "Albums you played recently"] } else { ["Your top mixes", "Made for you", "Radio from your artists"] });
        l.extend(["Recently played", "Your favorite artists", "Podcasts"]);
        l
    }
    pub fn rak_tampil(&self, n: &str) -> bool {
        !self.setelan["rak"].as_array().is_some_and(|l| l.iter().any(|x| x == n))
    }
    fn semua_setelan(&self) -> Vec<(&'static str, Vec<Setel>)> {
        let geser = |k: &'static str| Kendali::Geser(self.ya(k), Rc::new(move |a: &mut App, y| a.atur_setelan(k, y)));
        let satu = |k: &'static str, l: &'static [&'static str]| Kendali::Pilihan((self.setelan[k].as_u64().unwrap_or(0) as usize).min(l.len() - 1), l, Rc::new(move |a: &mut App, i| a.atur_setelan(k, i)));
        let tombol = |t: &'static str, f: fn(&mut App)| Kendali::Tombol(t, Rc::new(f));
        let rupa = vec![
            setel("Theme", "The lyrics screen always stays dark.", satu("tema", &["Dark", "Light", IKUT])),
            setel("Compact track list", "One line per song, without covers.", geser("padat")),
            setel("Reduce motion", "Fewer animations and a still background.", satu("tenang", &[IKUT, "On", "Off"])),
            setel("Sound in the player bar", if cfg!(target_os = "macos") { "Drawn behind the controls. On a Mac it moves gently, not with the actual sound." } else { "Drawn behind the controls. Uses a bit more power." }, satu("nada_bar", &["Off", "Bars", "Wave"])),
        ];
        let rak = self.rak().into_iter().map(|n| {
            setel(n, "", Kendali::Geser(self.rak_tampil(n), Rc::new(move |a: &mut App, y| {
                let mut l = a.setelan["rak"].as_array().cloned().unwrap_or_default();
                l.retain(|x| x != n);
                if !y {
                    l.push(n.into())
                }
                a.atur_setelan("rak", l)
            })))
        }).collect();
        let mut main = vec![
            setel("Keep the computer awake while music plays", "The screen can still turn off.", geser("terjaga")),
            setel("Volume per app and output device", "Opens the sound settings of your computer.", tombol("Open", |_| luar::setelan_suara())),
        ];
        if !soloist::nyala() {
            let y = crate::hemat::nyala();
            main.push(setel("Hide Spotify in the background", "Spotify leaves the taskbar while it's minimized.", Kendali::Geser(y, Rc::new(|a: &mut App, y| {
                a.atur_setelan("hemat", y);
                crate::hemat::atur(y)
            }))))
        }
        let mulai = vec![
            setel(if cfg!(windows) { "Open Halofy when Windows starts" } else { "Open Halofy when you log in" }, "In the tray, it stays out of sight until you click its icon.", Kendali::Pilihan(self.st.otomatis, &["Off", "Window", "In the tray"], Rc::new(|a: &mut App, i| {
                if !luar::atur_otomatis(i) {
                    return a.kabari(format!("{SISTEM} didn't allow this change"));
                }
                a.st.otomatis = i;
                if i == 2 && !a.ya("baki") {
                    a.atur_baki(true)
                }
            }))),
            setel("Keep running in the tray", "Closing the window hides Halofy instead of quitting. Quit with Ctrl + Q.", Kendali::Geser(self.ya("baki"), Rc::new(|a: &mut App, y| {
                a.atur_baki(y);
                if !y && a.st.otomatis == 2 && luar::atur_otomatis(1) {
                    a.st.otomatis = 1 // tanpa ikon di tray, jendelanya harus terlihat
                }
            }))),
        ];
        let n = |k: &str| self.setelan[k].as_array().map_or(0, |l| l.len());
        let cover = match self.st.cover {
            Some((n, b)) => format!("{}, {:.1} MB", banyak(n, "cover"), b as f64 / 1_048_576.0),
            None => "Counting...".into(),
        };
        let simpan = vec![
            setel("Saved covers", cover, tombol("Clear", |a| {
                a.kerja(|| {
                    for f in std::fs::read_dir(sistem().join("simpanan")).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "jpg")) {
                        let _ = std::fs::remove_file(f);
                    }
                }, |a, _| {
                    a.ukur_cover();
                    a.kabari("Saved covers cleared")
                })
            })),
            setel("Listening history", format!("{} on this computer.", banyak(n("riwayat"), "item")), tombol("Clear", |a| {
                a.buka_dialog("Clear listening history?", "", Bentuk::Tanya("Recently played starts over. This can't be undone.".into(), "Clear"), |a, _| {
                    a.setelan["riwayat"] = Value::Null;
                    a.simpan_setelan();
                    a.kabari("Listening history cleared")
                })
            })),
            setel("Recent searches", banyak(n("dicari"), "item"), tombol("Clear", |a| {
                a.setelan["dicari"] = Value::Null;
                a.simpan_setelan()
            })),
        ];
        let tentang = vec![
            setel("Keyboard shortcuts", "", tombol("View", |a| a.bantuan())),
            setel(&format!("Halofy {}", env!("CARGO_PKG_VERSION")), if soloist::melihat() { "Browsing only. Playing music needs Spotify Premium." } else if soloist::nyala() { "Music plays through Spotify's Soloist player." } else { "Music plays through the Spotify app on this computer." }, Kendali::Kosong),
        ];
        vec![("Appearance", rupa), ("Playback", main), ("Startup", mulai), ("Shown on Home", rak), ("Storage", simpan), ("Help", tentang)]
    }
    fn atur_baki(&mut self, y: bool) {
        self.atur_setelan("baki", y);
        jendela::baki(y)
    }
    pub fn hal_setelan(&mut self, x: f32, mut y: f32, w: f32) -> f32 {
        let w = w.min(860.0);
        self.k.tulis("Settings", gaya(28.0, 800), x, y + 2.0, w - 230.0, putih(1.0));
        self.kotak_cari(kotak(x + w - 220.0, y + 3.0, 220.0, 36.0), Fokus::Atur, "Search settings");
        y += 58.0;
        let q = self.st.cari.teks().trim().to_lowercase();
        let mut ada = false;
        for (judul, l) in self.semua_setelan() {
            let l: Vec<Setel> = l.into_iter().filter(|s| q.is_empty() || [&s.n.to_lowercase(), &s.k.to_lowercase(), &judul.to_lowercase()].iter().any(|t| t.contains(&q))).collect();
            if l.is_empty() {
                continue;
            }
            ada = true;
            self.k.tulis(judul, gaya(17.0, 800), x, y, w, putih(0.9));
            y += 32.0;
            // Jendela sempit: deretan pilihannya turun ke bawah tulisannya.
            let turun = |s: &Setel| w < 640.0 && matches!(s.c, Kendali::Pilihan(..));
            let tb = |s: &Setel| if s.k.is_empty() { 50.0 } else if turun(s) { 108.0 } else { 66.0 };
            let b = kotak(x, y, w, l.iter().map(tb).sum::<f32>());
            self.k.kaca_kecil(b, 18.0, -0.06);
            for (i, s) in l.iter().enumerate() {
                let r = kotak(x, y, w, tb(s));
                if i > 0 {
                    self.k.bulat(kotak(x + 20.0, y, w - 40.0, 1.0), 0.0, putih(0.08))
                }
                let mut kiri = self.kendali(s, if turun(s) { kotak(r.x, r.y + 48.0, r.w, 60.0) } else { r });
                if turun(s) {
                    kiri = r.kanan()
                }
                let tw = kiri - x - 36.0;
                if s.k.is_empty() {
                    self.k.tulis(&s.n, gaya(15.0, 600), x + 20.0, y + 14.5, tw, putih(1.0));
                } else {
                    self.k.tulis(&s.n, gaya(15.0, 600), x + 20.0, y + 12.5, tw, putih(1.0));
                    self.k.tulis(&s.k, gaya(13.0, 500), x + 20.0, y + 34.5, tw, redup());
                }
                y += r.h
            }
            y += 26.0
        }
        if !ada {
            self.k.tulis("No settings match your search.", gaya(15.0, 500).tengah(), x, y + 26.0, w, redup());
            y += 80.0
        }
        y
    }
    /// Tombolnya di sebelah kanan baris. Mengembalikan tepi kirinya.
    fn kendali(&mut self, s: &Setel, r: Kotak) -> f32 {
        let (kanan, cy) = (r.kanan() - 18.0, r.y + r.h / 2.0);
        match &s.c {
            Kendali::Geser(on, f) => {
                let (on, f, i) = (*on, f.clone(), id(("setel", &s.n)));
                let g = self.tekan(kotak(r.x + 6.0, r.y + 4.0, r.w - 12.0, r.h - 8.0), i, "", move |a| f(a, !on));
                self.k.bulat(kotak(r.x + 6.0, r.y + 4.0, r.w - 12.0, r.h - 8.0), 13.0, putih(0.05 * g));
                self.sakelar(kanan - 44.0, cy - 12.0, on, g, i);
                kanan - 44.0
            }
            Kendali::Pilihan(kini, l, f) => {
                let g = gaya(13.5, 700);
                let lb: Vec<f32> = l.iter().map(|t| self.k.lebar(t, g) + 26.0).collect();
                let t = lb.iter().sum::<f32>() + 6.0;
                let alas = kotak(kanan - t, cy - 17.0, t, 34.0);
                self.k.bulat(alas, 17.0, putih(0.09));
                let mut x = alas.x + 3.0;
                for (i, (n, w)) in l.iter().zip(&lb).enumerate() {
                    let (b, f) = (kotak(x, alas.y + 3.0, *w, 28.0), f.clone());
                    let g2 = self.tekan(b, id(("setel", &s.n, i)), "", move |a| f(a, i));
                    let on = i == *kini;
                    self.k.bulat(b, 14.0, putih(if on { 1.0 } else { 0.12 * g2 }));
                    self.teks_tengah(n, g, b, if on { gelap() } else { putih(0.85) });
                    x += w
                }
                alas.x
            }
            Kendali::Tombol(t, f) => {
                let g = gaya(13.5, 700);
                let w = self.k.lebar(t, g) + 32.0;
                let (b, f) = (kotak(kanan - w, cy - 17.0, w, 34.0), f.clone());
                let g2 = self.tekan(b, id(("setel", &s.n)), "", move |a| f(a));
                self.k.bingkai(b, 17.0, putih(0.4 + 0.6 * g2), 1.2);
                self.teks_tengah(t, g, b, putih(1.0));
                b.x
            }
            Kendali::Kosong => kanan,
        }
    }
    /// Tombol geser nyala atau mati.
    pub fn sakelar(&mut self, x: f32, y: f32, on: bool, s: f32, i: u64) {
        let z = self.gerakkan(id(("sakelar", i)), on as u8 as f32, 18.0);
        let g = kotak(x, y, 42.0, 24.0);
        self.k.bulat(g, 12.0, if on { hijau() } else { putih(0.2 + 0.08 * s) });
        self.k.bulat(kotak(g.x + 3.0 + 18.0 * z, g.y + 3.0, 18.0, 18.0), 9.0, if on { gelap() } else { asli(1.0) })
    }

    // ---------- suara di bar bawah ----------
    pub fn nada_bar(&self) -> bool {
        self.st.nada > 0 && self.main && self.rumah && self.d.iklan == 0 && self.atas_kosong()
    }
    pub fn nada_gambar(&mut self, q: Kotak) {
        if self.st.nada == 0 || !self.main {
            return;
        }
        let d = kotak(q.x + 20.0, q.y + 6.0, q.w - 40.0, q.h - 12.0);
        if self.st.nada == 1 {
            // Bas di tengah, nada tinggi ke tepi, kiri dan kanan sama.
            let (p, n) = (suara::pita(), suara::PITA as f32);
            let l = d.w / 2.0 / n;
            for (i, v) in p.iter().enumerate() {
                let h = d.h * v;
                if h < 1.5 {
                    continue; // sunyi
                }
                for x in [d.x + d.w / 2.0 + i as f32 * l, d.x + d.w / 2.0 - (i + 1) as f32 * l] {
                    self.k.bulat(kotak(x + l * 0.2, q.bawah() - 5.0 - h, l * 0.6, h), l * 0.3, putih(0.085))
                }
            }
        } else {
            let g = suara::gelombang();
            let titik = |i: usize| {
                let z = i as f32 / (g.len() - 1) as f32;
                (d.x + d.w * z, d.y + d.h / 2.0 + g[i] * d.h * 0.46 * (z * std::f32::consts::PI).sin().sqrt())
            };
            // Tiap dua titik diisi lengkung halus supaya tidak patah-patah.
            let t: Vec<_> = (0..g.len()).map(titik).collect();
            let l: Vec<_> = (0..(t.len() - 1) * 4 + 1)
                .map(|j| {
                    let (i, z) = (j / 4, (j % 4) as f32 / 4.0);
                    let (a, b) = (t[i], t[(i + 1).min(t.len() - 1)]);
                    (a.0 + (b.0 - a.0) * z, a.1 + (b.1 - a.1) * z * z * (3.0 - 2.0 * z))
                })
                .collect();
            self.k.garis_sambung(&l, putih(0.2), 1.6)
        }
    }

    // ---------- gulir otomatis ----------
    pub fn tekan_tengah(&mut self, x: f32, y: f32) {
        self.kursor = (x, y);
        if self.st.luncur.take().is_some() || !self.rumah || self.d.putus || self.dialog.is_some() || self.opsi.is_some() || y < 60.0 || y > self.t - 96.0 {
            return;
        }
        let ke = self.daerah(x);
        if self.gulir_mut(ke).maks > 1.0 {
            self.st.luncur = Some(Luncur { x, y, ke, sejak: Instant::now(), jauh: false })
        }
    }
    /// Klik lalu lepas: terus meluncur sampai diklik lagi. Ditahan sambil digeser: berhenti begitu dilepas.
    pub fn lepas_tengah(&mut self) {
        if self.st.luncur.as_ref().is_some_and(|l| l.jauh || l.sejak.elapsed().as_millis() > 400) {
            self.st.luncur = None
        }
    }
    /// Daftar mana yang ada di bawah kursor: kolom kiri, tengah, atau panel kanan.
    pub fn daerah(&self, x: f32) -> u8 {
        if x < 10.0 + 72.0 + 190.0 * self.lebar_n {
            0
        } else if self.panel_n > 0.5 && x > self.w - 322.0 {
            if self.panel_antre { 3 } else { 2 }
        } else {
            1
        }
    }
    pub fn luncur_langkah(&mut self) {
        let Some(l) = &mut self.st.luncur else { return };
        let d = self.kursor.1 - l.y;
        let laju = (d.abs() - 12.0).max(0.0) * d.signum();
        l.jauh |= laju != 0.0;
        let ke = l.ke;
        let v = laju * (3.0 + laju.abs() * 0.03) * self.dt_asli;
        let g = self.gulir_mut(ke);
        g.ke = (g.ke + v).clamp(0.0, g.maks.max(0.0));
        g.y = g.ke;
        self.gerak = true
    }
    pub fn luncur_gambar(&mut self) {
        let Some((x, y)) = self.st.luncur.as_ref().map(|l| (l.x, l.y)) else { return };
        let q = kotak(x - 17.0, y - 17.0, 34.0, 34.0);
        self.k.bayang(q, 17.0, 8.0, 0.35);
        self.k.bulat(q, 17.0, muka(46, 38, 57, 0.95));
        self.k.tepi(q, 17.0, 0.9);
        self.k.bulat(kotak(x - 2.0, y - 2.0, 4.0, 4.0), 2.0, putih(0.9));
        for a in [-1.0f32, 1.0] {
            self.k.garis((x - 4.0, y + a * 7.0), (x, y + a * 11.0), putih(0.9), 1.7);
            self.k.garis((x, y + a * 11.0), (x + 4.0, y + a * 7.0), putih(0.9), 1.7)
        }
    }

    // ---------- cover diperbesar ----------
    pub fn buka_besar(&mut self, g: &str) {
        if g.is_empty() {
            return;
        }
        let (u, u2) = (g.to_string(), cari::gambar_besar(g));
        self.st.besar = Some(Besar { b: None, sejak: Instant::now(), u: u.clone() });
        self.kerja(move || gambar::besar(&u2), move |a, m| {
            let b = m.and_then(|m| a.k.jadikan(&m)).or_else(|| a.g.ambil(&u, true).map(|b| b.0));
            if let Some(s) = a.st.besar.as_mut().filter(|s| s.u == u) {
                (s.b, s.sejak) = (b, Instant::now())
            }
        })
    }
    pub fn besar_gambar(&mut self) {
        let Some((b, n)) = self.st.besar.as_ref().map(|b| (b.b.clone(), b.sejak.elapsed().as_secs_f32())) else { return };
        let penuh = kotak(0.0, 0.0, self.w, self.t);
        self.catat_kena(penuh, id("cover-besar"), "", Some(Rc::new(|a: &mut App| a.st.besar = None)));
        self.k.bulat(penuh, 0.0, warna(8, 5, 12, 0.72));
        let Some(b) = b else {
            self.gerak = true;
            return;
        };
        let a = if self.st.tenang { 1.0 } else { (n / 0.18).min(1.0) };
        self.gerak |= a < 1.0;
        let u = (self.w.min(self.t) * 0.8).min(720.0) * (0.96 + 0.04 * a);
        let q = kotak((self.w - u) / 2.0, (self.t - u) / 2.0, u, u);
        self.k.bayang(q, 22.0, 34.0, 0.5 * a);
        self.k.gambar(&b, q, 22.0, a)
    }

    // ---------- tautan: salin, tempel, buka ----------
    pub fn buka_tautan(&mut self, u: &str) {
        self.rumah = true;
        let x = Item { u: u.into(), ..Default::default() };
        if !x.putaran() {
            return self.buka(&Rc::new(x));
        }
        // Lagu: buka albumnya, lalu tunjuk lagunya.
        let (u, u2) = (u.to_string(), u.to_string());
        self.kabari("Opening the link...");
        self.tanya(move || cari::info(&u), move |a, v| {
            let y = Item { g: teks(&v, "g"), ..(*Item::dari(&v["al"])).clone() };
            if y.u.is_empty() {
                return a.kabari(salah(&v).unwrap_or("Couldn't open that link".into()));
            }
            a.kabar = None;
            a.st.tuju = Some(u2);
            a.buka(&Rc::new(y))
        })
    }
    /// Lagu yang dimaksud perintah keyboard: yang dipilih, atau baris yang ditunjuk.
    fn yang_ditunjuk(&mut self) -> Vec<Isi> {
        let l = self.pilihan_urut();
        if !l.is_empty() || !self.st.garis {
            return l;
        }
        let d = self.daftar_kini();
        self.st.baris.and_then(|i| d.get(i).cloned()).into_iter().collect()
    }
    pub fn salin_banyak(&mut self, potong: bool) {
        let l = self.yang_ditunjuk();
        if l.is_empty() {
            return;
        }
        let t: Vec<String> = l.iter().map(|x| alamat_web(&x.u)).collect();
        if !jendela::salin(&t.join("\r\n")) {
            return self.kabari("Couldn't copy the links");
        }
        if potong && self.h().punya {
            self.lkp.pilih = l;
            return self.buang_banyak();
        }
        self.kabari(if t.len() == 1 { "Link copied to clipboard".into() } else { format!("{} links copied", t.len()) })
    }
    pub fn tempel_banyak(&mut self) {
        let t = jendela::tempel();
        let l: Vec<String> = t.split_whitespace().take(500).filter_map(tautan).collect();
        let lagu: Vec<Isi> = l.iter().filter(|u| u.contains(":track:") || u.contains(":episode:")).map(|u| Rc::new(Item { u: u.clone(), ..Default::default() })).collect();
        let h = self.h();
        if h.k == K::Isi && (h.punya || h.suka) && !lagu.is_empty() {
            let pl = Rc::new(Item { n: h.judul.clone(), suka: h.suka, ..(*h.x).clone() });
            return self.masukkan(lagu, &pl);
        }
        match l.first() {
            Some(u) => self.buka_tautan(&u.clone()),
            None => self.kabari("There's no Spotify link on your clipboard"),
        }
    }
    /// Masukkan lagu ke playlist. Kalau ada yang sudah di sana, tanya dulu.
    pub fn masukkan(&mut self, l: Vec<Isi>, pl: &Isi) {
        if pl.suka {
            return self.suka_banyak(l, true);
        }
        let baru: Vec<Isi> = l.iter().filter(|x| !self.di_dalam(pl, x)).cloned().collect();
        let (n, ada) = (l.len(), l.len() - baru.len());
        if ada == 0 {
            return self.ubah_isi(l, pl, true);
        }
        self.kabar = None;
        let t = match (n, ada) {
            (1, _) if !l[0].n.is_empty() => format!("{} is already in {}.", l[0].n, pl.n),
            (1, _) => format!("This song is already in {}.", pl.n),
            _ if ada == n => format!("All {n} songs are already in {}.", pl.n),
            _ => format!("{ada} of these {n} songs {} already in {}.", if ada == 1 { "is" } else { "are" }, pl.n),
        };
        let (p1, p2) = (pl.clone(), pl.clone());
        let semua = move |a: &mut App| a.ubah_isi(l.clone(), &p1, true);
        if baru.is_empty() {
            self.buka_dialog("Already added", "", Bentuk::Ada(t, "Add anyway", None), move |a, _| semua(a))
        } else {
            self.buka_dialog("Some are already added", "", Bentuk::Ada(t, "Add new ones", Some(("Add all", Rc::new(semua)))), move |a, _| a.ubah_isi(baru.clone(), &p2, true))
        }
    }
    /// Pilihan "Copy details" di menu lagu.
    pub fn menu_salin(&self, x: &Isi) -> Vec<Pilih> {
        let satu = |t: &str, s: String| pilihan(t, move |a| a.kabari(if jendela::salin(&s) { "Copied to clipboard" } else { "Couldn't copy that" }));
        vec![judul("Copy details"), satu("Title", x.n.clone()), satu("Artists", x.a.clone()), satu("Artist - Title", format!("{} - {}", x.a, x.n)), satu("Link", alamat_web(&x.u))]
    }

    // ---------- daftar lagu lewat keyboard ----------
    pub fn ganti_hal(&mut self) {
        (self.st.baris, self.st.garis) = (None, false);
        self.st.luncur = None
    }
    /// Panah atas dan bawah berpindah lagu kalau ada lagu yang sedang ditunjuk atau dipilih.
    pub fn pindah_baris(&mut self, d: i32, shift: bool) -> bool {
        if self.h().k != K::Isi {
            return false;
        }
        let l = self.daftar_kini();
        let lama = self.st.baris.or_else(|| self.lkp.pilih.last().and_then(|x| l.iter().position(|y| y.u == x.u && y.p == x.p)));
        let Some(lama) = lama.filter(|i| *i < l.len()) else { return false };
        let baru = (lama as i32 + d).clamp(0, l.len() as i32 - 1) as usize;
        if shift {
            let j = *self.lkp.jangkar.get_or_insert(lama + 1) - 1;
            self.lkp.pilih = l[j.min(baru).min(l.len() - 1)..=j.max(baru).min(l.len() - 1)].to_vec()
        } else {
            self.lepas_pilihan();
        }
        (self.st.baris, self.st.garis) = (Some(baru), true);
        self.fokus_id = 0;
        self.lihat_baris(baru);
        true
    }
    pub fn lihat_baris(&mut self, i: usize) {
        let (y0, tb, h) = self.st.tabel;
        let y = y0 + i as f32 * tb;
        let g = &mut self.h().g;
        if y < g.ke + 60.0 {
            g.ke = (y - 60.0).max(0.0)
        } else if y + tb > g.ke + h - 60.0 {
            g.ke = y + tb - h + 60.0
        }
        g.maks = g.maks.max(g.ke)
    }
    pub fn putar_baris(&mut self) -> bool {
        let l = self.daftar_kini();
        let Some(x) = self.st.baris.filter(|_| self.st.garis && self.rumah).and_then(|i| l.get(i).cloned()) else { return false };
        let h = self.h();
        let dari = Rc::new(Item { n: h.judul.clone(), ..(*h.x).clone() });
        self.putar(&x, id("baris"), false, Some(dari));
        true
    }
    pub fn antre_pilihan(&mut self, berikut: bool) -> bool {
        let l = self.yang_ditunjuk();
        if l.is_empty() {
            return false;
        }
        if berikut && !soloist::nyala() { self.berikut_banyak(&l) } else { self.antre_banyak(&l) }
        true
    }

    // ---------- baris tambahan di beranda ----------
    pub fn muat_rak(&mut self) {
        let artis: Vec<String> = self.setelan["artis"]["l"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
        if !artis.is_empty() && self.rak_tampil("New releases from your artists") {
            self.tanya_akun(move || cari::rilis(&artis), |a, v| a.st.rilis = butir(&v["l"]))
        }
        let l: Vec<String> = self.pustaka.iter().filter(|x| x.j() == "show").map(|x| x.u.clone()).collect();
        if !l.is_empty() && self.rak_tampil("New podcast episodes") {
            self.tanya_akun(move || cari::episode_baru(&l), |a, v| a.st.episode = butir(&v["l"]))
        }
    }
    pub fn lanjutkan(&self) -> Vec<Isi> {
        self.riwayat().into_iter().filter(|x| !x.putaran()).take(14).map(|x| self.pustaka.iter().find(|p| p.u == x.u).cloned().unwrap_or(x)).collect()
    }
    pub fn ke_suka(&mut self) {
        match self.pustaka.iter().find(|x| x.suka).cloned() {
            Some(x) => self.buka(&x),
            None => self.kabari("Songs you like will show up in Liked Songs"),
        }
    }
    /// Buka artis atau album dari lagu yang sedang jalan.
    pub fn ke_kini(&mut self, album: bool) {
        if self.uri.is_empty() {
            return;
        }
        if album {
            let x = self.lagu_kini();
            return self.ke_album(&x);
        }
        let u = self.uri.clone();
        self.tanya(move || cari::info(&u), |a, v| match butir(&v["a"]).first() {
            Some(x) => a.buka(x),
            None => a.kabari("Couldn't find the artist"),
        })
    }

    // ---------- lompat cepat ----------
    pub fn buka_lompat(&mut self) {
        self.rumah = true;
        self.st.lompat = 0;
        self.buka_dialog("", "", Bentuk::Lompat, |_, _| {})
    }
    fn tujuan(&self) -> Vec<Tuju> {
        let ketik = self.dialog.as_ref().map_or(String::new(), |d| d.isian.teks());
        let q = ketik.trim().to_lowercase();
        let mut o: Vec<Tuju> = vec![];
        if let Some(u) = tautan(&ketik) {
            return vec![Tuju { d: ikon::MAJU, n: "Open this link".into(), k: String::new(), x: None, f: Rc::new(move |a: &mut App| a.buka_tautan(&u)) }];
        }
        let hal: [(&str, &'static str, fn(&mut App)); 5] = [
            ("Home", ikon::RUMAH, |a| a.ke_awal()),
            ("Liked Songs", ikon::HATI, |a| a.ke_suka()),
            ("Browse", ikon::KISI, |a| a.ke_jelajah()),
            ("Settings", ikon::URUT, |a| a.buka_setelan()),
            ("Keyboard shortcuts", ikon::PANEL, |a| a.bantuan()),
        ];
        for (n, d, f) in hal.into_iter().filter(|x| if q.is_empty() { x.0 != "Keyboard shortcuts" } else { x.0.to_lowercase().contains(&q) }) {
            o.push(Tuju { d, n: n.into(), k: String::new(), x: None, f: Rc::new(f) })
        }
        let mut sudah = HashSet::new();
        let r = self.riwayat();
        let mut l: Vec<Isi> = if q.is_empty() { self.baru_dicari().into_iter().chain(r.into_iter().filter(|x| !x.putaran())).collect() } else { self.pustaka.iter().cloned().chain(self.baru_dicari()).chain(r).filter(|x| x.n.to_lowercase().contains(&q)).collect() };
        sudah.extend(self.pustaka.iter().filter(|x| x.suka).map(|x| x.u.clone()));
        l.retain(|x| !x.suka && !x.folder() && sudah.insert(x.u.clone()));
        l.sort_by_key(|x| !q.is_empty() && !x.n.to_lowercase().starts_with(&q));
        for x in l.into_iter().take(8 - o.len().min(8)) {
            let k = if x.a.is_empty() || x.j() == "artist" { x.nama_jenis().into() } else { format!("{} • {}", x.nama_jenis(), x.a) };
            let y = x.clone();
            o.push(Tuju { d: ikon::MAJU, n: x.n.clone(), k, x: Some(x), f: Rc::new(move |a: &mut App| if y.putaran() { a.putar(&y, id("lompat"), false, None) } else { a.buka(&y) }) })
        }
        if !q.is_empty() {
            let t = ketik.trim().to_string();
            o.push(Tuju { d: ikon::CARI, n: format!("Search for \"{t}\""), k: String::new(), x: None, f: Rc::new(move |a: &mut App| {
                a.cari = Isian::baru(&t);
                a.cari_lagu(None)
            }) })
        }
        o
    }
    pub fn lompat_geser(&mut self, d: i32) {
        let n = self.tujuan().len().max(1) as i32;
        self.st.lompat = (self.st.lompat as i32 + d).rem_euclid(n) as usize
    }
    pub fn lompat_pilih(&mut self) {
        let l = self.tujuan();
        let f = l.get(self.st.lompat.min(l.len().saturating_sub(1))).map(|x| x.f.clone());
        self.dialog = None;
        self.fokus = Fokus::Tidak;
        if let Some(f) = f {
            f(self)
        }
    }
    pub fn lompat_gambar(&mut self) {
        let l = self.tujuan();
        self.st.lompat = self.st.lompat.min(l.len().saturating_sub(1));
        let penuh = kotak(0.0, 0.0, self.w, self.t);
        self.catat_kena(penuh, id("dialog-luar"), "", Some(Rc::new(|a: &mut App| a.mundur())));
        self.k.bulat(penuh, 0.0, warna(8, 5, 12, 0.45));
        let w = 560.0f32.min(self.w - 32.0);
        let q = kotak((self.w - w) / 2.0, (self.t * 0.14).max(20.0), w, 74.0 + l.len() as f32 * 50.0 + 10.0);
        let q = kotak(q.x, q.y, q.w, q.h.min(self.t - q.y - 16.0));
        self.catat_kena(q, id("dialog"), "", None);
        self.k.bayang(q, 24.0, 30.0, 0.5);
        self.k.bulat(q, 24.0, muka(37, 29, 46, 0.99));
        self.k.tepi(q, 24.0, 1.0);
        let c = kotak(q.x + 12.0, q.y + 12.0, q.w - 24.0, 50.0);
        self.catat_kena(c, isian_id(Fokus::Nama), "", Some(Rc::new(|_| {})));
        self.k.ikon(ikon::CARI, c.x + 20.0, c.y + 25.0, 20.0, putih(0.85));
        self.isian(kotak(c.x + 44.0, c.y, c.w - 60.0, c.h), Fokus::Nama, "Go to a page, playlist, or recent search", 16.5);
        self.k.bulat(kotak(q.x + 18.0, q.y + 66.0, q.w - 36.0, 1.0), 0.0, putih(0.1));
        self.batas = q;
        self.k.potong_mulai(q.dalam(1.0));
        for (i, t) in l.iter().enumerate() {
            let b = kotak(q.x + 8.0, q.y + 74.0 + i as f32 * 50.0, q.w - 16.0, 48.0);
            let f = t.f.clone();
            let s = self.tekan(b, id(("lompat", i)), "", move |a| {
                a.dialog = None;
                a.fokus = Fokus::Tidak;
                f(a)
            });
            self.k.bulat(b, 13.0, putih(if i == self.st.lompat { 0.15 } else { 0.08 * s }));
            let g = kotak(b.x + 8.0, b.y + 5.0, 38.0, 38.0);
            match &t.x {
                Some(x) => {
                    let r = self.rinci(x);
                    self.gambar_url(&r.g, g, if x.j() == "artist" { 19.0 } else { 7.0 })
                }
                None => {
                    self.k.bulat(g, 9.0, putih(0.09));
                    self.k.ikon(t.d, g.x + 19.0, g.y + 19.0, 19.0, putih(0.9))
                }
            }
            if t.k.is_empty() {
                self.k.tulis(&t.n, gaya(15.0, 700), b.x + 58.0, b.y + 13.5, b.w - 72.0, putih(1.0));
            } else {
                self.k.tulis(&t.n, gaya(15.0, 700), b.x + 58.0, b.y + 5.0, b.w - 72.0, putih(1.0));
                self.k.tulis(&t.k, gaya(13.0, 500), b.x + 58.0, b.y + 25.0, b.w - 72.0, redup());
            }
        }
        self.k.potong_usai();
        self.batas = penuh
    }

    // ---------- perintah dari terminal ----------
    /// Hasilnya tulisan jawabannya, dan perlu tidaknya jendela dimunculkan.
    pub fn perintah(&mut self, t: &str) -> Result<(String, bool), String> {
        let a: Vec<&str> = t.split('\n').map(str::trim).filter(|x| !x.is_empty() && *x != "--").collect();
        let c = *a.first().ok_or("Nothing to do.")?;
        if let Some(u) = tautan(c) {
            self.buka_tautan(&u);
            return Ok((String::new(), true));
        }
        let ada = if self.ada_lagu() { Ok(()) } else { Err("Nothing is playing.".to_string()) };
        let angka = |d: Option<f64>| match a.get(1) {
            Some(x) => x.trim_start_matches('+').parse::<f64>().ok().filter(|x| x.is_finite()),
            None => d,
        }
        .ok_or_else(|| format!("{c} needs a number."));
        let nyala = |kini: bool| match a.get(1).copied() {
            Some("on") => Ok(true),
            Some("off") => Ok(false),
            None => Ok(!kini),
            Some(x) => Err(format!("Use on or off, not {x}.")),
        };
        match c {
            "play-pause" => self.suruh("toggle"),
            "play" => {
                if !self.main {
                    self.suruh("toggle")
                }
            }
            "pause" => self.suruh("jeda"),
            "next" | "previous" => {
                ada?;
                self.ganti(if c == "next" { "next" } else { "prev" })
            }
            "seek" => {
                ada?;
                let d = angka(None)?;
                self.ke_waktu(self.mentah() + d * 1000.0)
            }
            "seek-to" => {
                ada?;
                let d = angka(None)?;
                self.ke_waktu(d * 1000.0)
            }
            "volume" if a.len() == 1 => return Ok((format!("{}", (self.volume * 100.0).round()), false)),
            "volume" => {
                let v = angka(None)?;
                self.atur_volume(v as f32 / 100.0)
            }
            "volume-up" | "volume-down" => {
                let v = angka(Some(5.0))? as f32 / 100.0;
                self.atur_volume(self.volume + if c == "volume-up" { v } else { -v })
            }
            "mute" => self.bisukan(),
            "shuffle" => {
                let m = if a.get(1) == Some(&"smart") { 2 } else { nyala(self.d.acak)? as usize };
                self.atur_acak(m)
            }
            "repeat" => {
                let i = match a.get(1).copied() {
                    Some("off") => 0,
                    Some("context") => 1,
                    Some("track") => 2,
                    None => (self.d.ulang.min(2) + 1) % 3,
                    Some(x) => return Err(format!("Use off, context, or track, not {x}.")),
                };
                self.suruh(["ulang 0", "ulang 1", "ulang 2"][i as usize])
            }
            "like" => {
                if !self.uri.contains(":track:") {
                    return Err("No song is playing.".into());
                }
                let u = self.uri.clone();
                self.sukai(&u)
            }
            "play-uri" => {
                let u = a.get(1).and_then(|x| tautan(x)).ok_or("That isn't a Spotify link.")?;
                self.putar(&Item { u, ..Default::default() }, id("perintah"), false, None)
            }
            "play-search" => {
                let (jenis, kata) = match a.get(1..) {
                    Some(["--kind", j, k @ ..]) => (*j, k.join(" ")),
                    Some(k) => ("track", k.join(" ")),
                    None => ("track", String::new()),
                };
                let (j, k) = *[("track", "lagu"), ("artist", "artis"), ("album", "album"), ("playlist", "playlist")].iter().find(|x| x.0 == jenis).ok_or("The kind can be track, artist, album, or playlist.")?;
                if kata.is_empty() {
                    return Err("Tell me what to search for.".into());
                }
                self.tanya(move || cari::cari(&kata, j), move |a, v| {
                    if let Some(x) = butir(&v[k]).first() {
                        a.putar(x, id("perintah"), false, None)
                    }
                })
            }
            "now-playing" => {
                if a.get(1) == Some(&"--raw") {
                    let ulang = ["off", "context", "track"][self.d.ulang.min(2) as usize];
                    let v = json!({"title": self.d.title, "artist": self.d.artist, "uri": self.uri, "from": self.dari, "playing": self.main, "position_ms": self.posisi() as i64, "duration_ms": self.len as i64, "volume": (self.volume * 100.0).round() as i64, "shuffle": self.d.acak, "repeat": ulang, "liked": self.hati});
                    return Ok((v.to_string(), false));
                }
                ada?;
                let artis = if self.d.artist.is_empty() { String::new() } else { format!("{} - ", self.d.artist) };
                return Ok((format!("{artis}{}\n{} {} / {}", self.d.title, if self.main { "Playing" } else { "Paused" }, menit(self.posisi()), menit(self.len)), false));
            }
            "show" => return Ok((String::new(), true)),
            _ => return Err(format!("Unknown command: {c}. Try --help.")),
        }
        Ok((String::new(), false))
    }
}

#[cfg(test)]
mod uji {
    use super::*;
    #[test]
    fn tautan_dikenali() {
        let u = Some("spotify:track:4uLU6hMCjMI75M1A2tKUQC".to_string());
        for t in ["https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=abc", "open.spotify.com/intl-id/track/4uLU6hMCjMI75M1A2tKUQC", " spotify:track:4uLU6hMCjMI75M1A2tKUQC "] {
            assert_eq!(tautan(t), u)
        }
        for t in ["https://contoh.com/track/4uLU6hMCjMI75M1A2tKUQC", "https://open.spotify.com.jahat.com/track/4uLU6hMCjMI75M1A2tKUQC", "spotify:user:aku", "halo", "https://open.spotify.com/track/../x"] {
            assert_eq!(tautan(t), None)
        }
        assert_eq!(alamat_web("spotify:album:abc"), "https://open.spotify.com/album/abc")
    }
    #[test]
    fn keterangan_dipecah() {
        let l = potongan(r#"Mix by <a href="spotify:playlist:37i9dQZF1DXcBWIGoYBM5M">Hits</a> &amp; <a href=https://a.b/c>web</a>."#);
        assert_eq!(l, vec![("Mix by ".into(), None), ("Hits".into(), Some("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M".into())), (" & ".into(), None), ("web".into(), Some("https://a.b/c".into())), (".".into(), None)]);
        assert!(potongan("biasa saja").is_empty());
        assert_eq!(potongan(r#"<a href="file:///c:/x">x</a>"#)[0].1, None)
    }
    #[test]
    fn hari_dihitung() {
        assert_eq!(crate::data::hari("1970-01-01"), Some(0));
        assert_eq!(crate::data::hari("2026-12-9"), Some(20_796));
        assert_eq!(crate::data::hari("2000"), Some(10_957));
        assert_eq!(crate::data::hari("lama"), None)
    }
}
