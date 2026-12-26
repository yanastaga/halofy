// Naik turunnya nada untuk Dynamic Island. Yang didengar cuma suara dari Spotify, langsung diolah di memori, tidak disimpan.
use crate::jendela;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::Duration;
use windows::core::{implement, Interface, Result, PROPVARIANT};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

pub const BATANG: usize = 5;
#[allow(clippy::declare_interior_mutable_const)]
const NOL: AtomicU32 = AtomicU32::new(0);
static NADA: [AtomicU32; BATANG] = [NOL; BATANG];
static AKTIF: AtomicBool = AtomicBool::new(false);
/// Untuk gambar suara di bar bawah: pita nada yang lebih rapat, dan bentuk gelombangnya.
static BAR: AtomicBool = AtomicBool::new(false);
pub const PITA: usize = 28;
pub const GEL: usize = 96;
static PT: [AtomicU32; PITA] = [NOL; PITA];
static GL: [AtomicU32; GEL] = [NOL; GEL];
pub fn pita() -> [f32; PITA] {
    #[cfg(feature = "uji")]
    if std::env::var("HALO_UJI_SUARA").is_ok_and(|x| x == "2") {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 100_000) as f32 / 300.0);
        return std::array::from_fn(|i| (0.75 - i as f32 * 0.02) * (0.5 + 0.5 * (t + i as f32 * 1.7).sin()));
    }
    std::array::from_fn(|i| f32::from_bits(PT[i].load(Relaxed)))
}
pub fn gelombang() -> [f32; GEL] {
    #[cfg(feature = "uji")]
    if std::env::var("HALO_UJI_SUARA").is_ok_and(|x| x == "2") {
        return std::array::from_fn(|i| (i as f32 * 0.5).sin() * 0.6 + (i as f32 * 1.3).sin() * 0.3);
    }
    std::array::from_fn(|i| f32::from_bits(GL[i].load(Relaxed)))
}
pub fn aktif_bar(y: bool) {
    BAR.store(y, Relaxed)
}
fn perlu() -> bool {
    AKTIF.load(Relaxed) || BAR.load(Relaxed)
}
/// Isi untuk bar bawah dari potongan suara terakhir.
fn isi_bar(x: &[f32], puncak: &mut [f32; PITA], keras: &mut f32, baru: bool) {
    let n = x.len();
    let m = if baru { urai(x) } else { vec![0.0; n / 2] };
    // Pita yang jauh lebih pelan dari yang lain dianggap sepi, bukan ikut dibesarkan.
    let dasar = m.iter().chain(puncak.iter()).fold(HENING, |a, b| a.max(*b)) * 0.04;
    for i in 0..PITA {
        // Dari 45 Hz sampai 12 kHz, jaraknya sama menurut telinga.
        let f = |i: usize| 45.0 * (12_000.0f32 / 45.0).powf(i as f32 / PITA as f32) * n as f32 / HZ as f32;
        let (a, b) = (f(i).floor().max(1.0) as usize, f(i + 1).ceil() as usize);
        let v = m[a.min(n / 2 - 1)..b.clamp(a + 1, n / 2)].iter().fold(0f32, |a, b| a.max(*b));
        puncak[i] = v.max(puncak[i] * 0.996).max(HENING);
        let v = (v / puncak[i].max(dasar)).powf(0.8);
        let l = f32::from_bits(PT[i].load(Relaxed));
        PT[i].store((l + (v - l) * if v > l { 0.65 } else { 0.22 }).to_bits(), Relaxed)
    }
    let k = x.iter().fold(HENING, |a, b| a.max(b.abs()));
    *keras = k.max(*keras * 0.99);
    for i in 0..GEL {
        let v = if baru { x[n - 1024 + i * 1024 / GEL] / *keras } else { 0.0 };
        let l = f32::from_bits(GL[i].load(Relaxed));
        GL[i].store((l + (v - l) * 0.6).to_bits(), Relaxed)
    }
}

/// Tinggi tiap batang, 0 sampai 1.
pub fn nada() -> [f32; BATANG] {
    #[cfg(feature = "uji")]
    if std::env::var("HALO_UJI_SUARA").is_ok_and(|x| x == "2") {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 100_000) as f32 / 170.0);
        return std::array::from_fn(|i| 0.5 + 0.28 * (t + i as f32 * 1.9).sin() + 0.2 * (t * 1.7 + i as f32).sin());
    }
    std::array::from_fn(|i| f32::from_bits(NADA[i].load(Relaxed)))
}
/// Suara cuma dibaca selama island terlihat.
pub fn aktif(y: bool) {
    AKTIF.store(y, Relaxed)
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Siap(mpsc::Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Siap_Impl {
    fn ActivateCompleted(&self, _: Option<&IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}
/// Isi PROPVARIANT jenis VT_BLOB.
#[repr(C)]
struct Blob {
    vt: u16,
    r: [u16; 3],
    n: u32,
    p: *const AUDIOCLIENT_ACTIVATION_PARAMS,
}
const HZ: usize = 44_100;
const N: usize = 1024;

fn sambung(pid: u32) -> Result<(IAudioClient, IAudioCaptureClient)> {
    unsafe {
        let a = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } },
        };
        let b = Blob { vt: 65, r: [0; 3], n: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, p: &a };
        let (tx, rx) = mpsc::channel();
        let s: IActivateAudioInterfaceCompletionHandler = Siap(tx).into();
        let o = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&b as *const Blob as *const PROPVARIANT), &s)?;
        let _ = rx.recv_timeout(Duration::from_secs(3));
        let (mut h, mut u) = (Default::default(), None);
        o.GetActivateResult(&mut h, &mut u)?;
        h.ok()?;
        let c: IAudioClient = u.ok_or(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?.cast()?;
        let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: HZ as u32, nAvgBytesPerSec: HZ as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, &f, None)?;
        let t = c.GetService()?;
        c.Start()?;
        Ok((c, t))
    }
}
/// Kekuatan tiap frekuensi (FFT biasa).
fn urai(x: &[f32]) -> Vec<f32> {
    let n = x.len();
    let bit = n.trailing_zeros();
    let (mut re, mut im) = (vec![0f32; n], vec![0f32; n]);
    for (i, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
        re[i.reverse_bits() >> (usize::BITS - bit)] = v * w;
    }
    let mut s = 2;
    while s <= n {
        let a = -std::f32::consts::TAU / s as f32;
        for k in 0..s / 2 {
            let (c, d) = ((a * k as f32).cos(), (a * k as f32).sin());
            for i in (k..n).step_by(s) {
                let j = i + s / 2;
                let (r, m) = (re[j] * c - im[j] * d, re[j] * d + im[j] * c);
                (re[j], im[j]) = (re[i] - r, im[i] - m);
                re[i] += r;
                im[i] += m;
            }
        }
        s *= 2;
    }
    (0..n / 2).map(|i| re[i].hypot(im[i]) * 2.0 / n as f32).collect()
}
/// Suara sepelan ini dianggap hening. Dibuat kecil supaya batangnya tetap bergerak walau volume Spotify rendah.
const HENING: f32 = 0.000_01;
/// Batas nada tiap batang, dari bas sampai simbal.
const BATAS: [f32; BATANG + 1] = [40.0, 130.0, 350.0, 1000.0, 3200.0, 10_000.0];
fn dengar(pid: u32) -> Result<()> {
    let (c, t) = sambung(pid)?;
    let (mut x, mut puncak, mut diam) = (vec![0f32; 2 * N], [HENING; BATANG], 0u32);
    let (mut pp, mut keras) = ([HENING; PITA], HENING);
    while perlu() {
        std::thread::sleep(Duration::from_millis(28));
        let mut baru = false;
        unsafe {
            while t.GetNextPacketSize()? > 0 {
                let (mut b, mut n, mut f) = (std::ptr::null_mut(), 0, 0);
                t.GetBuffer(&mut b, &mut n, &mut f, None, None)?;
                let sunyi = f & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                let s = std::slice::from_raw_parts(b as *const f32, if sunyi { 0 } else { n as usize * 2 });
                x.extend(s.chunks_exact(2).map(|s| (s[0] + s[1]) / 2.0));
                if sunyi {
                    x.resize(x.len() + n as usize, 0.0)
                }
                t.ReleaseBuffer(n)?;
                baru = true;
            }
        }
        if x.len() > 2 * N {
            x.drain(..x.len() - 2 * N);
        }
        diam = if baru { 0 } else { diam + 1 };
        if BAR.load(Relaxed) && (baru || diam > 3) {
            isi_bar(&x, &mut pp, &mut keras, baru)
        }
        if !AKTIF.load(Relaxed) {
            continue;
        }
        let m = if baru { urai(&x[N..]) } else { vec![0.0; N / 2] };
        for i in 0..BATANG {
            let (a, b) = ((BATAS[i] * N as f32 / HZ as f32).round().max(1.0) as usize, (BATAS[i + 1] * N as f32 / HZ as f32).round() as usize);
            let v = m[a..b.max(a + 1)].iter().fold(0f32, |a, b| a.max(*b));
            puncak[i] = v.max(puncak[i] * 0.995).max(HENING);
            let v = (v / puncak[i]).powf(0.75);
            let l = f32::from_bits(NADA[i].load(Relaxed));
            // Naik cepat, turun pelan. Kalau belum ada data baru, ditahan sebentar supaya tidak berkedip.
            let v = if v > l { l + (v - l) * 0.7 } else if diam > 0 && diam < 4 { l } else { l + (v - l) * 0.28 };
            NADA[i].store(v.to_bits(), Relaxed)
        }
    }
    let _ = unsafe { c.Stop() };
    Ok(())
}
pub fn mulai() {
    std::thread::spawn(|| {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut catat = false;
        loop {
            if perlu() {
                let p = if crate::soloist::nyala() { crate::soloist::pid() } else { jendela::spotify() };
                if let Some(Err(e)) = p.map(dengar) {
                    if !std::mem::replace(&mut catat, true) {
                        crate::data::catat(format!("suara untuk island tidak terbaca: {e}"))
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                NADA.iter().chain(&PT).chain(&GL).for_each(|n| n.store(0, Relaxed));
            }
            std::thread::sleep(Duration::from_millis(120));
        }
    });
}

/// Suara Spotify dibisukan sekejap selama perpindahan playlist, dan selalu dinyalakan lagi saat nilainya dilepas.
pub struct Senyap(Vec<ISimpleAudioVolume>);
impl Senyap {
    pub fn baru() -> Self {
        let mut l = vec![];
        let mut f = || -> Result<()> {
            let id = jendela::semua_spotify();
            unsafe {
                let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let m: IAudioSessionManager2 = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
                let s = m.GetSessionEnumerator()?;
                for i in 0..s.GetCount()? {
                    let c: IAudioSessionControl2 = s.GetSession(i)?.cast()?;
                    if id.contains(&c.GetProcessId()?) {
                        let v: ISimpleAudioVolume = c.cast()?;
                        if !v.GetMute()?.as_bool() {
                            l.push(v.clone());
                            v.SetMute(true, std::ptr::null())?;
                        }
                    }
                }
            }
            Ok(())
        };
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = f();
        Senyap(l)
    }
}
impl Drop for Senyap {
    fn drop(&mut self) {
        for v in &self.0 {
            let _ = unsafe { v.SetMute(false, std::ptr::null()) };
        }
    }
}

#[cfg(test)]
mod tes {
    use super::*;
    #[test]
    fn nada_jatuh_di_pitanya() {
        let (mut p, mut k) = ([HENING; PITA], HENING);
        let x: Vec<f32> = (0..2048).map(|i| 0.5 * (std::f32::consts::TAU * 440.0 * i as f32 / HZ as f32).sin()).collect();
        for _ in 0..12 {
            isi_bar(&x, &mut p, &mut k, true)
        }
        let v: Vec<f32> = PT.iter().map(|x| f32::from_bits(x.load(Relaxed))).collect();
        assert!(v[11] > 0.9 && v[2] < 0.35 && v[26] < 0.35, "{v:?}"); // 440 Hz ada di pita ke-11
        for _ in 0..60 {
            isi_bar(&vec![0.0; 2048], &mut p, &mut k, false)
        }
        assert!(PT.iter().chain(&GL).all(|x| f32::from_bits(x.load(Relaxed)).abs() < 0.01))
    }
}
