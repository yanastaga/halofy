// Tombol play, next, dan previous di keyboard atau headset, juga kotak lagu di layar kunci.
// Linux lewat MPRIS (D-Bus), Mac lewat pusat Now Playing.
use crate::data::Data;
use crate::pusat::Pusat;
use std::sync::Arc;

#[cfg(target_os = "linux")]
mod isi {
    use super::*;
    use crate::data::{catat, kini, kunci};
    use crate::soloist;
    use std::collections::HashMap;
    use std::sync::mpsc::{channel, Sender};
    use std::sync::Mutex;
    use zbus::zvariant::{ObjectPath, OwnedValue, Value};

    const JALUR: &str = "/org/mpris/MediaPlayer2";
    struct Akar;
    #[zbus::interface(name = "org.mpris.MediaPlayer2")]
    impl Akar {
        fn raise(&self) {
            crate::jendela::tampilkan()
        }
        fn quit(&self) {
            crate::jendela::tombol("keluar")
        }
        #[zbus(property)]
        fn can_quit(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_raise(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn has_track_list(&self) -> bool {
            false
        }
        #[zbus(property)]
        fn identity(&self) -> &str {
            crate::jendela::NAMA
        }
        #[zbus(property)]
        fn desktop_entry(&self) -> &str {
            "halofy"
        }
        #[zbus(property)]
        fn supported_uri_schemes(&self) -> Vec<String> {
            vec![]
        }
        #[zbus(property)]
        fn supported_mime_types(&self) -> Vec<String> {
            vec![]
        }
    }
    struct Pemutar {
        p: Arc<Pusat>,
        d: Data,
    }
    impl Pemutar {
        fn suruh(&self, c: String) {
            let _ = kunci(&self.p.tombol).send(c);
        }
        fn kini(&self) -> i64 {
            self.d.pos + if self.d.status == "PLAYING" { kini() - self.d.at } else { 0 }
        }
        fn ke(&self, us: i64) {
            self.suruh(format!("seek {}", (us / 1000).clamp(0, self.d.end.max(0))))
        }
    }
    #[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
    impl Pemutar {
        fn next(&self) {
            self.suruh("next".into())
        }
        fn previous(&self) {
            self.suruh("prev".into())
        }
        fn play_pause(&self) {
            self.suruh("toggle".into())
        }
        fn play(&self) {
            if !soloist::keadaan().main {
                self.suruh("toggle".into())
            }
        }
        fn pause(&self) {
            if soloist::keadaan().main {
                self.suruh("toggle".into())
            }
        }
        fn stop(&self) {
            self.pause()
        }
        fn seek(&self, us: i64) {
            self.ke(self.kini() * 1000 + us)
        }
        fn set_position(&self, _lagu: ObjectPath<'_>, us: i64) {
            self.ke(us)
        }
        #[zbus(property)]
        fn playback_status(&self) -> &str {
            match self.d.status.as_str() {
                "PLAYING" => "Playing",
                "PAUSED" => "Paused",
                _ => "Stopped",
            }
        }
        #[zbus(property)]
        fn metadata(&self) -> HashMap<String, OwnedValue> {
            let d = &self.d;
            let mut m: HashMap<String, OwnedValue> = HashMap::new();
            let mut isi = |k: &str, v: Value<'_>| {
                if let Ok(v) = v.try_to_owned() {
                    m.insert(k.into(), v);
                }
            };
            let lagu = ObjectPath::try_from(if d.title.is_empty() { "/org/mpris/MediaPlayer2/TrackList/NoTrack" } else { "/io/github/yanastaga/halofy/track" });
            if let Ok(l) = lagu {
                isi("mpris:trackid", Value::from(l))
            }
            if !d.title.is_empty() {
                isi("xesam:title", Value::from(d.title.as_str()));
                isi("xesam:artist", Value::from(vec![d.artist.clone()]));
                isi("xesam:album", Value::from(d.album.as_str()));
                isi("mpris:length", Value::from(d.end * 1000));
                isi("mpris:artUrl", Value::from(soloist::gambar_kini()))
            }
            m
        }
        #[zbus(property)]
        fn position(&self) -> i64 {
            self.kini() * 1000
        }
        #[zbus(property)]
        fn rate(&self) -> f64 {
            1.0
        }
        #[zbus(property)]
        fn minimum_rate(&self) -> f64 {
            1.0
        }
        #[zbus(property)]
        fn maximum_rate(&self) -> f64 {
            1.0
        }
        #[zbus(property)]
        fn volume(&self) -> f64 {
            soloist::volume().map_or(1.0, |v| v as f64 / 100.0)
        }
        #[zbus(property)]
        fn can_go_next(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_go_previous(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_play(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_pause(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_seek(&self) -> bool {
            true
        }
        #[zbus(property)]
        fn can_control(&self) -> bool {
            true
        }
    }
    fn jalan(p: Arc<Pusat>, d: Data, rx: std::sync::mpsc::Receiver<Data>) -> zbus::Result<()> {
        let c = zbus::blocking::connection::Builder::session()?.name("org.mpris.MediaPlayer2.halofy")?.serve_at(JALUR, Akar)?.serve_at(JALUR, Pemutar { p, d })?.build()?;
        let i = c.object_server().interface::<_, Pemutar>(JALUR)?;
        while let Ok(d) = rx.recv() {
            let (lagu, main) = {
                let mut g = i.get_mut();
                let r = (g.d.nama() != d.nama(), g.d.status != d.status);
                g.d = d;
                r
            };
            let g = i.get();
            if lagu {
                zbus::block_on(g.metadata_changed(i.signal_emitter()))?
            }
            if main {
                zbus::block_on(g.playback_status_changed(i.signal_emitter()))?
            }
        }
        Ok(())
    }
    pub fn kabari(p: &Arc<Pusat>, d: &Data) {
        static K: Mutex<Option<Sender<Data>>> = Mutex::new(None);
        let mut g = kunci(&K);
        if let Some(t) = g.as_ref() {
            let _ = t.send(d.clone());
        } else if !d.title.is_empty() {
            let (tx, rx) = channel();
            let (p, d) = (p.clone(), d.clone());
            std::thread::spawn(move || {
                if let Err(e) = jalan(p, d, rx) {
                    catat(format!("tombol media: {e}"))
                }
            });
            *g = Some(tx)
        }
    }
}
#[cfg(target_os = "macos")]
use crate::mac::media as isi;
#[cfg(windows)]
mod isi {
    pub fn kabari(_: &std::sync::Arc<super::Pusat>, _: &super::Data) {}
}
/// Dipanggil dari utas jendela tiap ada kabar lagu.
pub fn kabari(p: &Arc<Pusat>, d: &Data) {
    if !cfg!(feature = "uji") || std::env::var_os("HALO_UJI_MEDIA").is_some() {
        isi::kabari(p, d)
    }
}
