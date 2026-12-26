// Tombol play, next, dan previous di keyboard atau headset, juga kotak lagu di layar kunci Windows.
// Aplikasi Spotify mengurusnya sendiri; Soloist tidak, jadi waktu memakai Soloist Halochord yang mendaftar.
use crate::data::{catat, kunci, Data};
use crate::pusat::Pusat;
use crate::{jendela, soloist};
use std::cell::RefCell;
use std::sync::Arc;
use windows::core::{factory, Result, HSTRING};
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::{MediaPlaybackStatus as Status, MediaPlaybackType, SystemMediaTransportControls as Kendali, SystemMediaTransportControlsButton as Tombol, SystemMediaTransportControlsButtonPressedEventArgs as Ditekan};
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;

thread_local! {
    static KINI: RefCell<Option<(Kendali, String, Option<bool>)>> = const { RefCell::new(None) };
}
fn daftar(p: &Arc<Pusat>) -> Result<Kendali> {
    let h = jendela::utama().ok_or(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
    let s: Kendali = unsafe { factory::<Kendali, ISystemMediaTransportControlsInterop>()?.GetForWindow(h)? };
    s.SetIsPlayEnabled(true)?;
    s.SetIsPauseEnabled(true)?;
    s.SetIsNextEnabled(true)?;
    s.SetIsPreviousEnabled(true)?;
    let p = p.clone();
    s.ButtonPressed(&TypedEventHandler::<Kendali, Ditekan>::new(move |_, e| {
        let Some(e) = e else { return Ok(()) };
        let main = soloist::keadaan().main;
        let c = match e.Button()? {
            Tombol::Play if !main => "toggle",
            Tombol::Pause if main => "toggle",
            Tombol::Next => "next",
            Tombol::Previous => "prev",
            _ => return Ok(()),
        };
        let _ = kunci(&p.tombol).send(c.into());
        Ok(())
    }))?;
    Ok(s)
}
fn tampil(s: &Kendali, d: &Data) -> Result<()> {
    s.SetIsEnabled(true)?;
    let u = s.DisplayUpdater()?;
    u.SetType(MediaPlaybackType::Music)?;
    let m = u.MusicProperties()?;
    m.SetTitle(&HSTRING::from(&d.title))?;
    m.SetArtist(&HSTRING::from(if d.artist.is_empty() { &d.album } else { &d.artist }))?;
    if let Ok(g) = Uri::CreateUri(&HSTRING::from(soloist::gambar_kini())).and_then(|u| RandomAccessStreamReference::CreateFromUri(&u)) {
        u.SetThumbnail(&g)?
    }
    u.Update()
}
/// Dipanggil dari utas jendela tiap ada kabar lagu.
pub fn kabari(p: &Arc<Pusat>, d: &Data) {
    if cfg!(feature = "uji") && std::env::var_os("HALO_UJI_MEDIA").is_none() {
        return;
    }
    KINI.with(|k| {
        let mut k = k.borrow_mut();
        if !soloist::nyala() {
            if let Some((s, ..)) = k.take() {
                let _ = s.SetIsEnabled(false);
            }
            return;
        }
        if d.title.is_empty() {
            // Tidak ada lagu lagi: kotak lagunya di layar kunci ikut hilang.
            if let Some((s, lagu, main)) = k.as_mut().filter(|k| !k.1.is_empty()) {
                let _ = s.SetIsEnabled(false);
                (*lagu, *main) = (String::new(), None)
            }
            return;
        }
        if k.is_none() {
            match daftar(p) {
                Ok(s) => *k = Some((s, String::new(), None)),
                Err(e) => return catat(format!("tombol media: {e}")),
            }
        }
        let Some((s, lagu, main)) = k.as_mut() else { return };
        let (n, m) = (d.nama(), d.status == "PLAYING");
        if *lagu != n && tampil(s, d).is_ok() {
            *lagu = n
        }
        if *main != Some(m) && s.SetPlaybackStatus(if m { Status::Playing } else { Status::Paused }).is_ok() {
            *main = Some(m)
        }
    })
}
