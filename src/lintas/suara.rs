// Suara untuk batang nada. Linux: didengar dari keluaran suara lewat `parec` (ada di hampir semua distro). Kalau tidak ada, dan di Mac,
// sistemnya tidak menyediakan cara tanpa izin merekam layar, jadi batangnya digerakkan irama buatan yang pelan selama lagunya jalan.
use super::HZ;
use std::time::Instant;
#[cfg(target_os = "linux")]
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::mpsc::{channel, Receiver},
};

pub fn siapkan() {}
pub enum Aliran {
    #[cfg(target_os = "linux")]
    Asli(Child, Receiver<Vec<f32>>),
    Buatan(Instant, u64),
}
#[cfg(target_os = "linux")]
fn asli() -> Option<Aliran> {
    let mut p = Command::new("parec").args(["--device=@DEFAULT_MONITOR@", "--format=float32le", "--channels=2", "--latency-msec=30", "--client-name=Halofy"]).arg(format!("--rate={HZ}")).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut o = p.stdout.take()?;
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let (mut b, mut n) = ([0u8; 8192], 0);
        while let Ok(k) = o.read(&mut b[n..]) {
            if k == 0 {
                break;
            }
            n += k;
            let utuh = n / 8 * 8;
            let v = |c: &[u8]| f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            if tx.send(b[..utuh].chunks_exact(8).map(|c| (v(c) + v(&c[4..])) / 2.0).collect()).is_err() {
                break;
            }
            b.copy_within(utuh..n, 0);
            n -= utuh
        }
    });
    Some(Aliran::Asli(p, rx))
}
/// Selalu ada hasilnya; bentuknya sama dengan versi Windows, yang menunggu programnya jalan dulu.
pub fn buka() -> Option<Result<Aliran, String>> {
    #[cfg(target_os = "linux")]
    if let Some(a) = asli() {
        return Some(Ok(a));
    }
    Some(Ok(Aliran::Buatan(Instant::now(), 0)))
}
impl Aliran {
    /// Tambahkan suara baru ke ujung `x`. Hasilnya benar kalau memang ada yang baru.
    pub fn ambil(&mut self, x: &mut Vec<f32>) -> Result<bool, String> {
        match self {
            #[cfg(target_os = "linux")]
            Aliran::Asli(p, rx) => {
                let mut baru = false;
                for b in rx.try_iter() {
                    x.extend(b);
                    baru = true
                }
                if !baru && matches!(p.try_wait(), Ok(Some(_))) {
                    *self = Aliran::Buatan(Instant::now(), 0) // tidak ada PulseAudio atau PipeWire
                }
                Ok(baru)
            }
            Aliran::Buatan(t0, n) => {
                let ke = (t0.elapsed().as_secs_f64() * HZ as f64) as u64;
                let dari = (*n).max(ke.saturating_sub(4096));
                let main = crate::soloist::keadaan().main;
                x.extend((dari..ke).map(|i| if main { buatan(i as f64 / HZ as f64) } else { 0.0 }));
                *n = ke;
                Ok(main && ke > dari)
            }
        }
    }
}
/// Beberapa nada yang mengeras dan memelan sendiri-sendiri.
fn buatan(t: f64) -> f32 {
    [(72.0, 1.9, 0.5), (210.0, 1.3, 0.3), (640.0, 2.3, 0.2), (1900.0, 1.7, 0.14), (5400.0, 2.9, 0.08)]
        .iter()
        .enumerate()
        .map(|(i, (f, laju, a))| {
            let k = 0.55 + 0.45 * (t * laju + i as f64 * 1.9).sin() * (t * 0.37 + i as f64).cos();
            a * k * (t * f * std::f64::consts::TAU).sin()
        })
        .sum::<f64>() as f32
}
#[cfg(target_os = "linux")]
impl Drop for Aliran {
    fn drop(&mut self) {
        if let Aliran::Asli(p, _) = self {
            let _ = p.kill();
            let _ = p.wait();
        }
    }
}
/// Hanya dipakai aplikasi Spotify di Windows.
pub struct Senyap;
impl Senyap {
    pub fn baru() -> Self {
        Senyap
    }
}
