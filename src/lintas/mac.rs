// Yang cuma ada di Mac: tiga tombol jendela, sifat jendela island, kursor di seluruh layar, dan Now Playing.
use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEvent, NSScreen, NSStatusWindowLevel, NSToolbar, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowToolbarStyle};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

fn ns(w: &winit::window::Window) -> Option<Retained<NSWindow>> {
    let RawWindowHandle::AppKit(h) = w.window_handle().ok()?.as_raw() else { return None };
    unsafe { h.ns_view.cast::<NSView>().as_ref() }.window()
}
/// Dengan bilah alat kosong, tiga tombol bulatnya turun sejajar dengan isi garis judul Halofy.
pub fn rapikan_utama(w: &winit::window::Window) {
    if let (Some(n), Some(m)) = (ns(w), MainThreadMarker::new()) {
        n.setToolbar(Some(&NSToolbar::new(m)));
        n.setToolbarStyle(NSWindowToolbarStyle::Unified)
    }
}
/// Island ikut ke semua desktop, tapi tidak ke program yang memenuhi layar.
pub fn rapikan_pulau(w: &winit::window::Window) {
    if let Some(n) = ns(w) {
        n.setLevel(NSStatusWindowLevel);
        n.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::FullScreenNone)
    }
}
pub fn aktif() -> bool {
    MainThreadMarker::new().is_some_and(|m| NSApplication::sharedApplication(m).isActive())
}
pub fn sembunyi() {
    if let Some(m) = MainThreadMarker::new() {
        NSApplication::sharedApplication(m).hide(None)
    }
}
/// Letak kursor dari kiri atas layar utama, dan apakah tombolnya sedang ditekan.
pub fn tetikus() -> Option<(f32, f32, bool)> {
    let s = NSScreen::screens(MainThreadMarker::new()?).firstObject()?.frame();
    let p = NSEvent::mouseLocation();
    Some((p.x as f32, (s.size.height - p.y) as f32, NSEvent::pressedMouseButtons() != 0))
}
/// Tinggi bar menu di atas layar.
pub fn bar_menu() -> f32 {
    let Some(s) = MainThreadMarker::new().and_then(|m| NSScreen::screens(m).firstObject()) else { return 24.0 };
    let (f, v) = (s.frame(), s.visibleFrame());
    ((f.origin.y + f.size.height) - (v.origin.y + v.size.height)) as f32
}

pub mod media {
    use crate::data::{kini, kunci, Data};
    use crate::pusat::Pusat;
    use crate::soloist;
    use block2::RcBlock;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSMutableDictionary, NSNumber, NSString};
    use objc2_media_player::*;
    use std::cell::RefCell;
    use std::ptr::NonNull;
    use std::sync::Arc;

    thread_local!(static KINI: RefCell<Option<(String, String)>> = const { RefCell::new(None) });
    fn daftar(p: &Arc<Pusat>) {
        unsafe {
            let c = MPRemoteCommandCenter::sharedCommandCenter();
            let pasang = |k: &MPRemoteCommand, f: fn() -> Option<&'static str>| {
                let p = p.clone();
                let b = RcBlock::new(move |_: NonNull<MPRemoteCommandEvent>| {
                    if let Some(c) = f() {
                        let _ = kunci(&p.tombol).send(c.into());
                    }
                    MPRemoteCommandHandlerStatus::Success
                });
                k.addTargetWithHandler(&b);
            };
            pasang(&c.togglePlayPauseCommand(), || Some("toggle"));
            pasang(&c.playCommand(), || (!soloist::keadaan().main).then_some("toggle"));
            pasang(&c.pauseCommand(), || soloist::keadaan().main.then_some("toggle"));
            pasang(&c.nextTrackCommand(), || Some("next"));
            pasang(&c.previousTrackCommand(), || Some("prev"));
            let p = p.clone();
            let b = RcBlock::new(move |e: NonNull<MPRemoteCommandEvent>| {
                if let Some(e) = e.as_ref().downcast_ref::<MPChangePlaybackPositionCommandEvent>() {
                    let _ = kunci(&p.tombol).send(format!("seek {}", (e.positionTime() * 1000.0) as i64));
                }
                MPRemoteCommandHandlerStatus::Success
            });
            c.changePlaybackPositionCommand().addTargetWithHandler(&b);
        }
    }
    pub fn kabari(p: &Arc<Pusat>, d: &Data) {
        KINI.with(|k| {
            let mut k = k.borrow_mut();
            if k.is_none() {
                if d.title.is_empty() {
                    return;
                }
                daftar(p)
            }
            let baru = (format!("{}|{}|{}", d.nama(), d.pos, d.at), d.status.clone());
            if k.as_ref() == Some(&baru) {
                return;
            }
            *k = Some(baru);
            unsafe {
                let c = MPNowPlayingInfoCenter::defaultCenter();
                if d.title.is_empty() {
                    c.setNowPlayingInfo(None);
                    return c.setPlaybackState(MPNowPlayingPlaybackState::Stopped);
                }
                let main = d.status == "PLAYING";
                let pos = d.pos + if main { kini() - d.at } else { 0 };
                let m = NSMutableDictionary::<NSString, AnyObject>::new();
                let teks = |k: &NSString, v: &str| m.insert(k, NSString::from_str(v).as_ref());
                let angka = |k: &NSString, v: f64| m.insert(k, NSNumber::new_f64(v).as_ref());
                teks(MPMediaItemPropertyTitle, &d.title);
                teks(MPMediaItemPropertyArtist, &d.artist);
                teks(MPMediaItemPropertyAlbumTitle, &d.album);
                angka(MPMediaItemPropertyPlaybackDuration, d.end as f64 / 1000.0);
                angka(MPNowPlayingInfoPropertyElapsedPlaybackTime, pos as f64 / 1000.0);
                angka(MPNowPlayingInfoPropertyPlaybackRate, main as u8 as f64);
                c.setNowPlayingInfo(Some(&m));
                c.setPlaybackState(if main { MPNowPlayingPlaybackState::Playing } else { MPNowPlayingPlaybackState::Paused })
            }
        })
    }
}
