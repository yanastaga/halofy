// Membaca lagu yang diputar aplikasi Spotify lewat Windows, dan meneruskan tombol dari jendela.
use crate::data::{catat, kini, kunci, Data};
use crate::pusat::Pusat;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{Error, Result};
use windows::Foundation::{AsyncStatus, EventRegistrationToken, TypedEventHandler};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Sesi, GlobalSystemMediaTransportControlsSessionManager as Manajer, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Media::MediaPlaybackAutoRepeatMode as Ulang;
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

/// Tunggu jawaban Windows, paling lama 4 detik, supaya Spotify yang macet tidak ikut memacetkan program ini.
macro_rules! tunggu {
    ($op:expr) => {{
        let op = $op?;
        let t = Instant::now();
        loop {
            if op.Status()? != AsyncStatus::Started {
                break op.GetResults();
            }
            if t.elapsed() > Duration::from_secs(4) {
                break Err(Error::from(E_FAIL));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }};
}

pub fn puncak(m: &Option<IAudioMeterInformation>) -> f32 {
    m.as_ref().and_then(|m| unsafe { m.GetPeakValue().ok() }).unwrap_or(0.0)
}
pub fn meter() -> Option<IAudioMeterInformation> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}
fn gambar(r: &IRandomAccessStreamReference) -> Result<Vec<u8>> {
    let s = tunggu!(r.OpenReadAsync())?;
    let n = s.Size()?.min(20_000_000) as u32;
    let d = DataReader::CreateDataReader(&s)?;
    let n = tunggu!(d.LoadAsync(n))?;
    let mut b = vec![0; n as usize];
    d.ReadBytes(&mut b)?;
    Ok(b)
}
fn sesi(m: &Manajer) -> Result<Option<Sesi>> {
    for s in m.GetSessions()? {
        if s.SourceAppUserModelId()?.to_string().to_lowercase().contains("spotify") {
            return Ok(Some(s));
        }
    }
    Ok(None)
}
/// Windows memberi tahu tiap ada yang berubah, jadi Spotify tidak perlu ditanyai terus-menerus.
struct Pantau(Sesi, [EventRegistrationToken; 3]);
impl Pantau {
    fn baru(s: &Sesi, tx: &Sender<String>) -> Result<Self> {
        let (a, b, c) = (tx.clone(), tx.clone(), tx.clone());
        Ok(Pantau(
            s.clone(),
            [
                s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = a.send(String::new());
                    Ok(())
                }))?,
                s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = b.send(String::new());
                    Ok(())
                }))?,
                s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = c.send(String::new());
                    Ok(())
                }))?,
            ],
        ))
    }
}
impl Drop for Pantau {
    fn drop(&mut self) {
        let _ = self.0.RemoveMediaPropertiesChanged(self.1[0]);
        let _ = self.0.RemovePlaybackInfoChanged(self.1[1]);
        let _ = self.0.RemoveTimelinePropertiesChanged(self.1[2]);
    }
}
fn perintah(s: &Sesi, c: &str) -> Result<()> {
    match c {
        "toggle" => tunggu!(s.TryTogglePlayPauseAsync())?,
        "jeda" => tunggu!(s.TryPauseAsync())?,
        "next" => tunggu!(s.TrySkipNextAsync())?,
        "prev" => tunggu!(s.TrySkipPreviousAsync())?,
        "acak 1" | "acak 0" => tunggu!(s.TryChangeShuffleActiveAsync(c == "acak 1"))?,
        "ulang 0" => tunggu!(s.TryChangeAutoRepeatModeAsync(Ulang::None))?,
        "ulang 1" => tunggu!(s.TryChangeAutoRepeatModeAsync(Ulang::List))?,
        "ulang 2" => tunggu!(s.TryChangeAutoRepeatModeAsync(Ulang::Track))?,
        _ => match c.strip_prefix("seek ").and_then(|x| x.parse::<i64>().ok()) {
            Some(ms) => tunggu!(s.TryChangePlaybackPositionAsync(ms * 10_000))?,
            None => false,
        },
    };
    Ok(())
}

#[derive(Default)]
struct Pembaca {
    sesi: Option<Sesi>,
    lagu: String,
    coba: usize,
    sejak: Option<Instant>,
    sidik: Option<md5::Digest>,
    cover: i64,
}
impl Pembaca {
    fn baca(&mut self, p: &Pusat) -> Result<Data> {
        let Some(s) = &self.sesi else { return Ok(Data::default()) };
        let (t, m, i) = (s.GetTimelineProperties()?, tunggu!(s.TryGetMediaPropertiesAsync())?, s.GetPlaybackInfo()?);
        let (artist, title) = (m.Artist()?.to_string(), m.Title()?.to_string());
        let k = format!("{artist} - {title}");
        if k != self.lagu {
            (self.lagu, self.coba, self.sejak) = (k, 0, Some(Instant::now()));
        }
        // Cover kadang datang belakangan setelah judul berganti, jadi dicek beberapa kali.
        const JEDA: [u128; 6] = [0, 150, 400, 900, 2000, 4000];
        if self.coba < JEDA.len() && self.sejak.is_some_and(|x| x.elapsed().as_millis() >= JEDA[self.coba]) {
            if let Ok(r) = m.Thumbnail() {
                self.coba += 1;
                if let Ok(b) = gambar(&r) {
                    let h = md5::compute(&b);
                    if !b.is_empty() && self.sidik != Some(h) {
                        self.sidik = Some(h);
                        self.cover = kini().max(self.cover + 1);
                        *kunci(&p.kecil) = Some(Arc::new(b));
                    }
                }
            }
        }
        let c = i.Controls()?;
        let ms = |x: i64| (x + 5000).div_euclid(10_000);
        Ok(Data {
            status: match i.PlaybackStatus()? {
                Status::Playing => "PLAYING",
                Status::Paused => "PAUSED",
                Status::Stopped => "STOPPED",
                Status::Changing => "CHANGING",
                Status::Opened => "OPENED",
                _ => "CLOSED",
            }
            .into(),
            artist,
            title,
            album: m.AlbumTitle()?.to_string(),
            pos: ms(t.Position()?.Duration),
            at: (t.LastUpdatedTime()?.UniversalTime - 116_444_736_000_000_000).div_euclid(10_000),
            end: ms(t.EndTime()?.Duration),
            cover: self.cover,
            lewat: c.IsNextEnabled()?,
            geser: c.IsPlaybackPositionEnabled()?,
            iklan: 0,
            acak: i.IsShuffleActive().and_then(|x| x.Value()).unwrap_or(false),
            ulang: i.AutoRepeatMode().and_then(|x| x.Value()).map_or(0, |x| if x == Ulang::Track { 2 } else { (x == Ulang::List) as u8 }),
            muat: false,
            putus: false,
        })
    }
}

fn putar(p: &Pusat, rx: &Receiver<String>) -> Result<()> {
    let m = tunggu!(Manajer::RequestAsync())?;
    let tx = kunci(&p.tombol).clone();
    let t2 = tx.clone();
    let _ = m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
        let _ = t2.send("sesi".into());
        Ok(())
    }));
    let lama = Duration::from_secs(3600);
    let dulu = Instant::now().checked_sub(lama).unwrap_or_else(Instant::now);
    let (mut b, mut suara, mut akhir) = (Pembaca::default(), meter(), None::<Data>);
    let mut pantau: Option<Pantau> = None;
    // Kapan sesinya dicari, kapan terakhir dibaca, kapan terakhir ada yang berubah, dan kapan pengukur suaranya dibuka.
    let (mut cari, mut baca, mut ubah, mut ukur) = (dulu, dulu, Instant::now(), Instant::now());
    let mut segera = true;
    loop {
        if crate::soloist::nyala() {
            return Ok(());
        }
        let main = akhir.as_ref().is_some_and(|d| d.status == "PLAYING");
        if cari.elapsed() > if b.sesi.is_none() { Duration::from_millis(400) } else { Duration::from_secs(10) } {
            cari = Instant::now();
            drop(pantau.take());
            b.sesi = sesi(&m)?;
            pantau = b.sesi.as_ref().and_then(|s| Pantau::baru(s, &tx).ok());
        }
        // Sesaat sesudah ada perubahan dibaca lebih sering, karena cover dan judul kadang datang terpisah.
        let sela = if pantau.is_none() && main { 50 } else if ubah.elapsed().as_secs() < 5 { 100 } else if b.sesi.is_none() { 400 } else { 1000 };
        if segera || baca.elapsed().as_millis() >= sela {
            (segera, baca) = (false, Instant::now());
            match b.baca(p) {
                Ok(d) => {
                    if akhir.as_ref() != Some(&d) {
                        // Posisi yang diperbarui sendiri oleh Spotify bukan perubahan yang perlu ditunggui.
                        if akhir.as_ref().is_none_or(|a| a.sidik() != d.sidik() || a.status != d.status || a.cover != d.cover) {
                            ubah = Instant::now()
                        }
                        akhir = Some(d.clone());
                        p.terima(d)
                    }
                }
                Err(_) => (b.sesi, pantau, cari) = (None, None, dulu),
            }
        }
        p.detak();
        let dengar = main && p.dengar.load(Relaxed);
        if dengar {
            if ukur.elapsed().as_secs() >= 4 {
                (suara, ukur) = (meter(), Instant::now())
            }
            p.puncak.store(puncak(&suara).to_bits(), Relaxed)
        }
        // Kabar dan perintah tombol langsung membangunkan, tidak menunggu jedanya habis.
        let jeda = if dengar { 25 } else if p.menahan() { 60 } else { sela.saturating_sub(baca.elapsed().as_millis()).max(5) as u64 };
        let mut c = match rx.recv_timeout(Duration::from_millis(jeda)) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        // Kabar yang datang beruntun cukup dibaca sekali.
        while let Some(x) = c {
            segera = true;
            match x.as_str() {
                "" => {}
                "sesi" => cari = dulu,
                x => {
                    if let Some(s) = &b.sesi {
                        let _ = perintah(s, x);
                    }
                    ubah = Instant::now()
                }
            }
            c = rx.try_recv().ok()
        }
    }
}
pub fn mulai(p: Arc<Pusat>, rx: Receiver<String>) {
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        loop {
            // Dua mesin suara: aplikasi Spotify, atau Soloist. Bergantinya langsung, tanpa membuka ulang program.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if crate::soloist::nyala() {
                    crate::soloist::putar(&p, &rx);
                    return Ok(());
                }
                putar(&p, &rx)
            }));
            match r {
                Ok(Ok(())) => continue,
                Ok(Err(e)) => catat(format!("pembaca Spotify berhenti ({e}), dinyalakan lagi")),
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}
