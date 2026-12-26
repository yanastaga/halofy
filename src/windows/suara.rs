// Mendengar suara satu program saja (Soloist atau Spotify) lewat WASAPI.
use super::HZ;
use crate::jendela;
use std::sync::mpsc;
use std::time::Duration;
use windows::core::{implement, Interface, Result, PROPVARIANT};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

pub fn siapkan() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}
pub struct Aliran(IAudioClient, IAudioCaptureClient);
/// None kalau programnya belum jalan.
pub fn buka() -> Option<std::result::Result<Aliran, String>> {
    let p = if crate::soloist::nyala() { crate::soloist::pid() } else { jendela::spotify() }?;
    Some(sambung(p).map(|(c, t)| Aliran(c, t)).map_err(|e| e.to_string()))
}
impl Aliran {
    /// Tambahkan suara baru ke ujung `x`. Hasilnya benar kalau memang ada yang baru.
    pub fn ambil(&mut self, x: &mut Vec<f32>) -> std::result::Result<bool, String> {
        let t = &self.1;
        let mut baru = false;
        let mut f = || -> Result<()> {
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
            Ok(())
        };
        f().map_err(|e| e.to_string())?;
        Ok(baru)
    }
}
impl Drop for Aliran {
    fn drop(&mut self) {
        let _ = unsafe { self.0.Stop() };
    }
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
