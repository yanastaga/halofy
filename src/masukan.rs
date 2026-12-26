// Mouse dan keyboard: apa yang terjadi saat sesuatu ditekan, digeser, digulir, atau diketik.
use crate::app::*;
use crate::fitur::Bentuk;
use crate::jendela;
use crate::kanvas::kotak;
use crate::tampilan::{id, isian_id};
use std::time::Instant;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

impl App {
    pub fn aktif(&mut self) {
        self.wara = Instant::now();
        // Baru saja diperiksa: tidak perlu diulang.
        if self.periksa.elapsed().as_secs() >= 4 {
            self.periksa = Instant::now();
            self.kembali()
        }
    }
    pub fn gerak_kursor(&mut self, x: f32, y: f32) {
        self.kursor = (x, y);
        self.wara = Instant::now();
        if self.tarik.is_some() {
            return self.tarik_ke(x, y);
        }
        if let (Some((i, tx, ty)), None) = (self.tekan, &self.seret) {
            if (x - tx).abs() + (y - ty).abs() > 7.0 {
                self.seret = self.kena.iter().rev().find(|e| e.id == i).and_then(|e| e.seret.clone())
            }
        }
    }
    fn tarik_ke(&mut self, x: f32, y: f32) {
        let q = self.tarik_q;
        let z = ((x - q.x) / q.w.max(1.0)).clamp(0.0, 1.0);
        match self.tarik {
            Some(Tarik::Waktu) => self.geser = Some(z as f64 * self.len),
            Some(Tarik::Volume) => self.atur_volume(z),
            Some(Tarik::Bilah(i)) => {
                let g = self.gulir_mut(i);
                g.ke = ((y - q.y) / q.h.max(1.0) * (q.h + g.maks) - q.h / 2.0).clamp(0.0, g.maks.max(0.0))
            }
            None => {}
        }
    }
    pub fn tekan_kiri(&mut self, x: f32, y: f32, dua: bool) {
        self.kursor = (x, y);
        self.wara = Instant::now();
        self.fokus_id = 0;
        if self.st.luncur.take().is_some() {
            return;
        }
        let e = self.kena.iter().rev().find(|e| e.q.isi(x, y)).map(|e| (e.id, e.tarik, e.q));
        let i = e.map_or(0, |e| e.0);
        if dua {
            // Klik dua kali di kolom kiri: langsung diputar.
            if let Some(x) = self.st.sisi.iter().find(|s| s.0 == i && !s.1.folder()).map(|s| s.1.clone()) {
                return self.putar(&x, i, false, None);
            }
        }
        if let Some(o) = &self.opsi {
            let di = self.kena.iter().any(|e| e.id == id("opsi") && e.q.isi(x, y));
            if !di && o.pemilik != i {
                self.opsi = None;
                return;
            }
        }
        if i == id("cari") {
            self.fokus = Fokus::Cari;
            self.klik_isian(x);
            if dua {
                (self.cari.s, self.cari.k) = (0, self.cari.t.len())
            }
            return;
        }
        if let Some(f) = [Fokus::Nama, Fokus::Ket, Fokus::Saring, Fokus::Menu, Fokus::Sisi, Fokus::Atur].into_iter().find(|f| isian_id(*f) == i) {
            self.fokus = f;
            self.klik_isian(x);
            if dua {
                if let Some(i) = self.isian_mut() {
                    (i.s, i.k) = (0, i.t.len())
                }
            }
            return;
        }
        // Daftar pencarian terakhir menempel di kotak carinya, jadi belum boleh hilang sebelum tombolnya dilepas.
        let baru = self.kena.iter().any(|e| e.id == id("baru-dicari") && e.q.isi(x, y));
        if self.dialog.is_none() && !baru {
            self.fokus = Fokus::Tidak
        }
        if let Some((_, Some(t), q)) = e {
            (self.tarik, self.tarik_q) = (Some(t), q);
            return self.tarik_ke(x, y);
        }
        self.tekan = (i != 0).then_some((i, x, y))
    }
    pub fn lepas_kiri(&mut self, x: f32, y: f32) {
        self.kursor = (x, y);
        if let Some(t) = self.tarik.take() {
            if t == Tarik::Waktu {
                if let Some(p) = self.geser {
                    self.ke_waktu(p)
                }
            }
            return;
        }
        let t = self.tekan.take();
        if let Some(l) = self.seret.take() {
            // Dijatuhkan di kolom kiri: lagu ke playlist, playlist ke folder. Atau di daftar yang urutannya bisa diubah.
            if let Some(p) = self.sasaran.iter().find(|s| s.0.isi(x, y)).map(|s| s.1.clone()) {
                if l.putaran() && p.j() == "playlist" {
                    if self.lkp.pilih.len() > 1 && self.terpilih(&l) {
                        // Menyeret salah satu lagu yang dipilih membawa semuanya.
                        let m = self.pilihan_urut();
                        self.lepas_pilihan();
                        self.masukkan(m, &p)
                    } else {
                        self.masukkan(vec![l], &p)
                    }
                } else if l.j() == "album" {
                    if p.suka { self.kabari("Drop albums on a playlist you made") } else if p.j() == "playlist" { self.semua_ke(&l, &p) }
                } else if l.j() == "playlist" && p.folder() {
                    self.ke_folder(&l, &p.u, &p.n)
                } else if l.j() == "playlist" && !l.f.is_empty() && p.f.is_empty() {
                    self.ke_folder(&l, "root", "")
                }
            } else if l.putaran() {
                self.jatuhkan(&l, x, y);
            }
            return;
        }
        let Some((i, ..)) = t else { return };
        let f = self.kena.iter().rev().find(|e| e.q.isi(x, y)).filter(|e| e.id == i).and_then(|e| e.aksi.clone());
        if let Some(f) = f {
            f(self)
        }
    }
    pub fn batal_tekan(&mut self) {
        // Tangkapan mouse direbut (misalnya alt-tab): geseran yang belum dilepas dibatalkan.
        if self.tarik == Some(Tarik::Waktu) {
            self.geser = None
        }
        (self.tarik, self.tekan, self.seret) = (None, None, None)
    }
    pub fn tekan_kanan(&mut self, x: f32, y: f32) {
        self.kursor = (x, y);
        if self.st.luncur.take().is_some() || self.st.besar.take().is_some() {
            return;
        }
        if self.dialog.is_some() || self.tutup_opsi() {
            return;
        }
        let f = self.kena.iter().rev().filter(|e| e.q.isi(x, y)).take(2).find_map(|e| e.kanan.clone());
        if let Some(f) = f {
            f(self);
            if let Some(o) = self.opsi.as_mut().filter(|o| o.pemilik == 0) {
                (o.x, o.y, o.tt) = (x, y, 0.0)
            }
        }
    }
    pub fn gulir(&mut self, x: f32, y: f32, d: f32, datar: bool) {
        self.wara = Instant::now();
        if self.st.luncur.take().is_some() || self.dialog.is_some() || self.st.besar.is_some() {
            return;
        }
        let j = d * 108.0;
        if self.opsi.is_some() {
            if self.kena.iter().any(|e| e.id == id("opsi") && e.q.isi(x, y)) {
                if let Some(o) = &mut self.opsi {
                    o.g.geser(j)
                }
                return;
            }
            self.opsi = None
        }
        if self.kena.iter().any(|e| (e.id == id("volume") || e.id == id("Mute") || e.id == id("Unmute")) && e.q.isi(x, y)) {
            return self.atur_volume(self.volume - d * 0.05);
        }
        if !self.rumah {
            return self.lirik.gulir(j);
        }
        if self.d.putus || y < 60.0 || y > self.t - 96.0 {
            return;
        }
        if datar {
            if let Some(n) = self.jajar.iter().find(|r| r.0.isi(x, y)).map(|r| r.1) {
                if let Some(b) = self.h().bagian.get_mut(n) {
                    b.g.geser(j * 1.6)
                }
            }
            return;
        }
        let i = self.daerah(x);
        self.gulir_mut(i).geser(j)
    }
    /// 0 sembunyi, 1 panah, 2 tangan, 3 teks, 4 gulir.
    pub fn rupa_kursor(&self) -> usize {
        if self.diam() {
            return 0;
        }
        if self.st.luncur.is_some() {
            return 4;
        }
        let (x, y) = self.kursor;
        match self.kena.iter().rev().find(|e| e.q.isi(x, y)) {
            Some(e) if e.id == id("cari") || [Fokus::Nama, Fokus::Ket, Fokus::Saring, Fokus::Menu, Fokus::Sisi, Fokus::Atur].iter().any(|f| isian_id(*f) == e.id) => 3,
            Some(e) if e.aksi.is_some() && e.id != id("dialog-luar") || matches!(e.tarik, Some(Tarik::Waktu | Tarik::Volume)) => 2,
            _ => 1,
        }
    }

    // ---------- keyboard ----------
    pub fn isian_mut(&mut self) -> Option<&mut Isian> {
        match self.fokus {
            Fokus::Cari => Some(&mut self.cari),
            Fokus::Nama => self.dialog.as_mut().map(|d| &mut d.isian),
            Fokus::Ket => match self.dialog.as_mut().map(|d| &mut d.bentuk) {
                Some(Bentuk::Rincian(r)) => Some(&mut r.ket),
                _ => None,
            },
            Fokus::Saring => Some(&mut self.saring_lagu),
            Fokus::Menu => Some(&mut self.lkp.saring_menu),
            Fokus::Sisi => Some(&mut self.lkp.saring_sisi),
            Fokus::Atur => Some(&mut self.st.cari),
            Fokus::Tidak => None,
        }
    }
    fn diubah(&mut self) {
        self.st.lompat = 0;
        if self.fokus == Fokus::Cari {
            self.cari_ubah()
        } else if self.fokus == Fokus::Atur {
            self.h().g.ke = 0.0
        } else if self.fokus == Fokus::Menu {
            self.segarkan_ceklis()
        } else if self.fokus == Fokus::Sisi {
            self.sisi = Gulir::default()
        }
    }
    pub fn huruf(&mut self, c: u16) {
        if std::mem::take(&mut self.telan) || c < 32 || c == 127 {
            return;
        }
        // Emoji datang dalam dua potong.
        let t = if (0xd800..0xdc00).contains(&c) {
            self.potong_huruf = c;
            return;
        } else if (0xdc00..0xe000).contains(&c) {
            String::from_utf16(&[self.potong_huruf, c]).unwrap_or_default()
        } else {
            String::from_utf16(&[c]).unwrap_or_default()
        };
        if let Some(i) = self.isian_mut() {
            i.ketik(&t);
            self.diubah()
        }
    }
    /// Benar kalau tombolnya dipakai.
    pub fn tombol_tekan(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool, alt: bool, ulang: bool) -> bool {
        self.wara = Instant::now();
        self.telan = false;
        if alt {
            if shift && k == VK_B && !self.uri.is_empty() && self.uri.contains(":track:") {
                if !ulang {
                    let u = self.uri.clone();
                    self.sukai(&u)
                }
                return true;
            }
            match k {
                VK_LEFT => self.mundur_hal(),
                VK_RIGHT => self.maju_hal(),
                _ => return false,
            };
            return true;
        }
        if k == VK_ESCAPE {
            self.telan = true;
            self.mundur();
            return true;
        }
        if self.isian_mut().is_some() {
            return self.tombol_isian(k, ctrl, shift);
        }
        if self.dialog.is_some() {
            // Pertanyaan ya atau tidak: Enter untuk setuju, tombol lain tidak berpengaruh.
            if k == VK_RETURN && !ulang {
                self.telan = true;
                self.dialog_simpan()
            }
            return true;
        }
        if k == VK_TAB {
            self.pindah_fokus(if shift { -1 } else { 1 });
            return true;
        }
        if self.fokus_id != 0 && (k == VK_RETURN || k == VK_SPACE) {
            self.telan = true;
            let f = self.kena.iter().rev().find(|e| e.id == self.fokus_id).and_then(|e| e.aksi.clone());
            if let Some(f) = f {
                f(self);
                return true;
            }
        }
        if self.opsi.is_some() && (k == VK_DOWN || k == VK_UP) {
            self.pindah_fokus(if k == VK_UP { -1 } else { 1 });
            return true;
        }
        match k {
            VK_RETURN if self.putar_baris() => self.telan = true,
            VK_LEFT | VK_RIGHT if shift && !ctrl && self.ada_lagu() => self.ke_waktu(self.mentah() + if k == VK_LEFT { -10_000.0 } else { 10_000.0 }),
            VK_UP | VK_DOWN if !ctrl && self.rumah && self.pindah_baris(if k == VK_UP { -1 } else { 1 }, shift) => {}
            VK_A | VK_B if ctrl && shift => {
                if !ulang {
                    self.ke_kini(k == VK_B)
                }
            }
            VK_B if ctrl => {
                self.lebar = !self.lebar;
                self.simpan_setelan()
            }
            VK_H if ctrl => self.ke_awal(),
            VK_L if ctrl => self.ke_suka(),
            VK_C if ctrl && self.rumah => self.salin_banyak(false),
            VK_X if ctrl && self.rumah => self.salin_banyak(true),
            VK_V if ctrl && !ulang => self.tempel_banyak(),
            VK_M if ctrl => jendela::tombol("kecil"),
            VK_Q if ctrl && !ulang => jendela::tombol("keluar"),
            VK_OEM_COMMA if ctrl => self.buka_setelan(),
            VK_N if shift && !ctrl && self.rumah && !ulang && self.antre_pilihan(true) => {}
            VK_Q if shift && !ctrl && self.rumah && !ulang && self.antre_pilihan(false) => {}
            VK_K if ctrl && !ulang => {
                self.telan = true;
                self.buka_lompat()
            }
            VK_SPACE => self.suruh("toggle"),
            VK_LEFT | VK_RIGHT if ctrl => {
                if !ulang {
                    self.ganti(if k == VK_LEFT { "prev" } else { "next" })
                }
            }
            VK_UP | VK_DOWN if ctrl => self.atur_volume(self.volume + if k == VK_UP { 0.05 } else { -0.05 }),
            VK_DELETE if self.rumah && !self.lkp.pilih.is_empty() => self.buang_banyak(),
            VK_OEM_2 if (shift || ctrl) && !ulang => {
                self.telan = true;
                self.bantuan()
            }
            VK_A if ctrl && self.rumah => self.pilih_semua(),
            VK_N if ctrl && !ulang => {
                self.telan = true;
                self.buat_baru(vec![])
            }
            VK_LEFT | VK_RIGHT if self.ada_lagu() && !self.rumah => {
                let d = if k == VK_LEFT { -5000.0 } else { 5000.0 };
                self.ke_waktu(self.mentah() + d)
            }
            VK_DOWN | VK_UP | VK_NEXT | VK_PRIOR | VK_HOME | VK_END if self.rumah => {
                let t = self.t;
                self.h().g.geser(match k {
                    VK_DOWN => 90.0,
                    VK_UP => -90.0,
                    VK_NEXT => t * 0.7,
                    VK_PRIOR => -t * 0.7,
                    VK_HOME => -1e9,
                    _ => 1e9,
                })
            }
            VK_F11 => self.layar_penuh(),
            _ if !ctrl && !ulang && (k == VK_C || k == VK_OEM_2) => {
                self.rumah = true;
                self.fokus = Fokus::Cari;
                (self.cari.s, self.cari.k) = (0, self.cari.t.len());
                self.telan = true
            }
            VK_F if ctrl && self.rumah && self.h().k == K::Isi && self.h().x.j() == "playlist" => {
                self.telan = true;
                self.h().g.ke = 0.0;
                self.buka_saring(true)
            }
            _ if ctrl || ulang => return false,
            VK_N => self.ganti("next"),
            VK_P => self.ganti("prev"),
            VK_F => self.layar_penuh(),
            VK_M => self.bisukan(),
            VK_B if self.uri.contains(":track:") => {
                let u = self.uri.clone();
                self.sukai(&u)
            }
            VK_S => self.acak_kini(),
            VK_R => self.ulang_kini(),
            VK_Q => {
                self.rumah = true;
                let tutup = self.panel && self.panel_antre && !self.lkp.riwayat;
                self.lkp.riwayat = false;
                self.atur_panel(!tutup, true)
            }
            VK_A => {
                let i = id("Add to playlist");
                if let Some(q) = self.kena.iter().find(|e| e.id == i).map(|e| e.q) {
                    self.ceklis_kini(q, i)
                }
            }
            VK_L => {
                if self.rumah {
                    self.buka_lirik()
                } else {
                    self.rumah = true
                }
            }
            _ => return false,
        }
        true
    }
    fn tombol_isian(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let nama = matches!(self.fokus, Fokus::Nama | Fokus::Ket);
        let saring = matches!(self.fokus, Fokus::Saring | Fokus::Menu | Fokus::Sisi | Fokus::Atur);
        if (k == VK_UP || k == VK_DOWN) && self.dialog.as_ref().is_some_and(|d| matches!(d.bentuk, Bentuk::Lompat)) {
            self.lompat_geser(if k == VK_UP { -1 } else { 1 });
            return true;
        }
        // Dari kotak cari pun tombol pintas untuk pindah halaman tetap jalan.
        if ctrl && !matches!(self.fokus, Fokus::Nama | Fokus::Ket) && [VK_K, VK_H, VK_L, VK_Q, VK_OEM_COMMA].contains(&k) {
            self.fokus = Fokus::Tidak;
            return self.tombol_tekan(k, ctrl, shift, false, false);
        }
        let rincian = self.dialog.as_ref().is_some_and(|d| matches!(d.bentuk, Bentuk::Rincian(_)));
        let Some(i) = self.isian_mut() else { return false };
        match k {
            VK_BACK | VK_DELETE => {
                i.hapus(k == VK_DELETE, ctrl);
                self.telan = k == VK_BACK && ctrl;
                self.diubah()
            }
            VK_LEFT | VK_RIGHT => {
                let (a, b) = i.pilih();
                let n = if a != b && !shift { if k == VK_LEFT { a } else { b } } else { i.ke(if k == VK_LEFT { -1 } else { 1 }, ctrl) };
                i.pindah(n, shift)
            }
            VK_HOME => i.pindah(0, shift),
            VK_END => i.pindah(usize::MAX, shift),
            VK_RETURN if nama => self.dialog_simpan(),
            VK_RETURN if saring => self.fokus = Fokus::Tidak,
            VK_RETURN => self.cari_lagu(None),
            VK_TAB => {
                self.fokus = match self.fokus {
                    Fokus::Nama if rincian => Fokus::Ket,
                    Fokus::Nama | Fokus::Ket => Fokus::Nama,
                    _ => Fokus::Tidak,
                }
            }
            VK_A if ctrl => (i.s, i.k) = (0, i.t.len()),
            VK_C | VK_X if ctrl => {
                let t = i.terpilih();
                if !t.is_empty() {
                    if k == VK_X {
                        i.ketik("");
                        self.diubah()
                    }
                    jendela::salin(&t);
                }
            }
            VK_V if ctrl => {
                i.ketik(&jendela::tempel());
                self.diubah()
            }
            _ => return false,
        }
        true
    }
    /// Tab: pindah ke tombol berikutnya yang terlihat.
    fn pindah_fokus(&mut self, d: i32) {
        let batas = self.opsi.is_some().then(|| self.kena.iter().find(|e| e.id == id("opsi")).map(|e| e.q)).flatten().unwrap_or(kotak(0.0, 0.0, self.w, self.t));
        let mut l: Vec<u64> = vec![];
        for e in self.kena.iter().filter(|e| e.aksi.is_some() && e.q.w > 4.0 && e.q.h > 12.0 && batas.isi(e.q.x + e.q.w / 2.0, e.q.y + e.q.h / 2.0)) {
            if !l.contains(&e.id) {
                l.push(e.id)
            }
        }
        if self.opsi.is_some() {
            // Cuma pilihan di dalam menunya.
            let semua: Vec<u64> = (0..60).map(|i| id(("opsi", i as usize))).collect();
            l.retain(|x| semua.contains(x))
        }
        if l.is_empty() {
            return;
        }
        let n = l.len() as i32;
        let i = l.iter().position(|x| *x == self.fokus_id).map_or(if d > 0 { 0 } else { n - 1 }, |i| (i as i32 + d).rem_euclid(n));
        self.fokus_id = l[i as usize]
    }
}
