// Penghubung: kabar dari Spotify diteruskan ke jendela dan island.
use crate::data::{jam, kini, kunci, sistem, Data};
use crate::iklan::{Iklan, Putusan};
use crate::{cover, jendela, lirik};
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub struct Pusat {
    pub data: Mutex<Data>,
    pub kecil: Mutex<Option<Arc<Vec<u8>>>>,
    pub tombol: Mutex<Sender<String>>,
    /// Keras suara laptop saat ini, dipakai latar lirik; cuma dibaca selama layar lirik terbuka.
    pub puncak: AtomicU32,
    pub dengar: AtomicBool,
    /// Kecepatan podcast, supaya garis waktu di island ikut benar.
    pub laju: AtomicU32,
    iklan: Mutex<Iklan>,
    /// Lagu yang lirik dan covernya sudah dicari.
    lagu: Mutex<String>,
}

impl Pusat {
    pub fn baru(tombol: Sender<String>) -> Arc<Self> {
        Arc::new(Pusat { data: Mutex::default(), kecil: Mutex::default(), tombol: Mutex::new(tombol), puncak: AtomicU32::default(), dengar: AtomicBool::default(), laju: AtomicU32::new(1f32.to_bits()), iklan: Mutex::default(), lagu: Mutex::default() })
    }

    // ---------- kabar dari Spotify ----------
    pub fn terima(&self, d: Data) {
        let p = kunci(&self.iklan).terima(d, kini());
        self.olah(p)
    }
    pub fn detak(&self) {
        let p = kunci(&self.iklan).detak(kini());
        self.olah(p)
    }
    /// Ada kabar yang masih ditahan pengenal iklan, jadi perlu didetak lagi.
    pub fn menahan(&self) -> bool {
        kunci(&self.iklan).menahan()
    }
    fn olah(&self, p: Option<Putusan>) {
        let Some(Putusan { data: mut d, iklan_baru }) = p else { return };
        {
            let mut g = kunci(&self.data);
            d.putus = g.putus;
            *g = d.clone();
        }
        if iklan_baru {
            catat_iklan(&d)
        }
        let nama = if d.title.is_empty() || d.iklan > 0 || d.putus { String::new() } else { d.nama() };
        let cari = {
            let mut l = kunci(&self.lagu);
            let baru = nama != *l && !nama.is_empty();
            *l = nama;
            baru
        };
        jendela::kabar();
        if cari {
            // Lagu berganti: lirik dan cover besar langsung dicari, tidak menunggu jendela meminta.
            let e = d.clone();
            std::thread::spawn(move || {
                lirik::find(&e);
                // Lirik dua lagu berikutnya disiapkan juga, jadi waktu di-skip langsung ada.
                if crate::soloist::nyala() {
                    std::thread::sleep(std::time::Duration::from_millis(1200));
                    crate::soloist::siapkan_lanjut()
                }
            });
            if !crate::soloist::nyala() {
                std::thread::spawn(move || cover::art(&d, 0).is_ok());
            }
        }
    }
    /// Internet putus atau tersambung lagi. Saat tersambung, jendela melanjutkan lagu yang sedang diputar.
    pub fn jaringan(&self, putus: bool) {
        if std::mem::replace(&mut kunci(&self.data).putus, putus) != putus {
            jendela::kabar()
        }
    }
}

/// Data mentah iklan disimpan di laptop ini saja, supaya pengenalnya bisa dibetulkan kalau meleset.
fn catat_iklan(d: &Data) {
    let f = sistem().join("catatan-iklan.txt");
    let t = std::fs::read_to_string(&f).unwrap_or_default();
    let mut l: Vec<&str> = t.lines().filter(|x| !x.is_empty()).collect();
    let b = format!("{} {} lewat={} geser={}", jam(), d.json(), d.lewat, d.geser);
    l.push(&b);
    let _ = std::fs::write(&f, l[l.len().saturating_sub(60)..].join("\n") + "\n");
}
