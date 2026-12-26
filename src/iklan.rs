// Mengenali iklan Spotify (akun gratis). Data dari Windows tidak punya tanda "ini iklan", jadi dilihat dari yang dikunci Spotify:
// saat iklan, posisi tidak bisa digeser dan lagu tidak bisa dilewati. Lagu dan podcast yang diputar sendiri selalu bisa digeser.
use crate::data::Data;

const TUNGGU: i64 = 700;
const MAKS: i64 = 120_000;

#[derive(Default)]
pub struct Iklan {
    n: u32,
    kunci: String,
    aktif: bool,
    pos: i64,
    tunda: Option<(String, i64, Data)>,
}

pub struct Putusan {
    pub data: Data,
    pub iklan_baru: bool,
}

impl Iklan {
    fn putus(&mut self, mut d: Data, ya: bool) -> Option<Putusan> {
        self.tunda = None;
        let k = d.sidik();
        let mut baru = false;
        if ya {
            if !self.aktif {
                self.n = 0;
            }
            if !self.aktif || k != self.kunci || d.pos + 3000 < self.pos {
                self.n += 1;
                baru = true;
            }
        }
        if d.status == "NONE" {
            *self = Iklan::default();
        } else {
            self.aktif = ya;
            self.kunci = k;
            self.pos = d.pos;
        }
        d.iklan = if ya { self.n } else { 0 };
        Some(Putusan { data: d, iklan_baru: baru })
    }

    /// Kabar baru dari Spotify. Kosong = belum pasti, tampilan lama ditahan dulu.
    pub fn terima(&mut self, d: Data, kini: i64) -> Option<Putusan> {
        if d.status == "NONE" || d.title.is_empty() {
            return self.putus(d, false);
        }
        if ["advertisement", "iklan", "spotify free"].contains(&d.title.trim().to_lowercase().as_str()) {
            return self.putus(d, true);
        }
        let (k, main) = (d.sidik(), d.status == "PLAYING");
        if !main && k == self.kunci {
            let ya = self.aktif;
            return self.putus(d, ya); // dijeda: tetap seperti sebelumnya
        }
        if !(main && !d.geser && (!d.lewat || d.album.is_empty()) && d.end <= MAKS) {
            return self.putus(d, false);
        }
        if self.aktif && k == self.kunci {
            return self.putus(d, true);
        }
        // Saat berganti lagu kuncinya bisa berkedip sebentar, jadi baru dianggap iklan kalau bertahan.
        let sejak = match &self.tunda {
            Some((t, s, _)) if *t == k => *s,
            _ => kini,
        };
        self.tunda = Some((k, sejak, d));
        None
    }

    pub fn menahan(&self) -> bool {
        self.tunda.is_some()
    }
    /// Dipanggil terus-menerus: memutuskan yang masih ditahan.
    pub fn detak(&mut self, kini: i64) -> Option<Putusan> {
        if kini - self.tunda.as_ref()?.1 < TUNGGU {
            return None;
        }
        let d = self.tunda.take()?.2;
        self.putus(d, true)
    }
}

#[cfg(test)]
mod tes {
    use super::*;

    fn lagu(t: &str) -> Data {
        Data { status: "PLAYING".into(), artist: "A".into(), title: t.into(), album: "Alb".into(), end: 200_000, lewat: true, geser: true, ..Data::default() }
    }
    fn ikl(t: &str) -> Data {
        Data { lewat: false, geser: false, album: String::new(), end: 30_000, ..lagu(t) }
    }
    fn jalan(l: Vec<(Data, i64)>) -> String {
        let (mut m, mut o, mut t) = (Iklan::default(), vec![], 0);
        let mut catat = |p: Option<Putusan>| {
            if let Some(p) = p {
                o.push(format!("{}{}", if p.data.title.is_empty() { "-" } else { &p.data.title }, if p.data.iklan > 0 { format!("[{}]", p.data.iklan) } else { String::new() }))
            }
        };
        for (d, w) in l {
            catat(m.terima(d, t));
            for _ in 0..w / 50 {
                t += 50;
                catat(m.detak(t));
            }
        }
        o.join(" > ")
    }

    #[test]
    fn skenario() {
        assert_eq!(jalan(vec![(lagu("L1"), 50), (ikl("X"), 900), (ikl("Y"), 900), (ikl("Z"), 900), (lagu("L2"), 50)]), "L1 > X[1] > Y[2] > Z[3] > L2");
        let ad = |pos| Data { pos, ..ikl("Advertisement") };
        assert_eq!(jalan(vec![(lagu("L1"), 50), (ad(0), 50), (ad(25_000), 50), (ad(0), 50), (lagu("L2"), 50)]), "L1 > Advertisement[1] > Advertisement[1] > Advertisement[2] > L2");
        assert_eq!(jalan(vec![(lagu("L1"), 50), (Data { end: 100_000, lewat: false, geser: false, ..lagu("L2") }, 300), (Data { end: 100_000, ..lagu("L2") }, 900)]), "L1 > L2");
        assert_eq!(jalan(vec![(lagu("L1"), 50), (Data { lewat: false, end: 60_000, ..lagu("Pendek") }, 900)]), "L1 > Pendek");
        assert_eq!(jalan(vec![(Data { end: 3_000_000, ..lagu("Lentera Malam") }, 900)]), "Lentera Malam");
        assert_eq!(jalan(vec![(Data { end: 3_000_000, ..ikl("Lentera Malam") }, 900)]), "Lentera Malam");
        assert_eq!(jalan(vec![(lagu("L1"), 50), (ikl("X"), 900), (Data { status: "PAUSED".into(), pos: 9000, ..ikl("X") }, 50), (Data { pos: 9000, ..ikl("X") }, 50), (lagu("L2"), 50)]), "L1 > X[1] > X[1] > X[1] > L2");
        assert_eq!(jalan(vec![(ikl("X"), 900), (Data::default(), 50), (lagu("L1"), 50), (ikl("Y"), 900)]), "X[1] > - > L1 > Y[1]");
        assert_eq!(jalan(vec![(Data { end: 100_000, ..lagu("L1") }, 50), (Data { status: "PAUSED".into(), lewat: false, geser: false, end: 100_000, ..lagu("L1") }, 900)]), "L1 > L1");
    }
}
