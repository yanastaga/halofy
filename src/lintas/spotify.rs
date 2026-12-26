// Di Mac dan Linux lagunya selalu lewat Soloist.
use crate::pusat::Pusat;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;

/// Keras suara tidak bisa dibaca di semua sistem ini, jadi latar liriknya bergerak pelan saja.
pub fn meter() {}
pub fn puncak(_: &()) -> f32 {
    let t = (crate::data::kini() % 1_000_000) as f32 / 1000.0;
    0.3 + 0.12 * (t * 2.1).sin() + 0.08 * (t * 3.7).sin()
}
pub fn mulai(p: Arc<Pusat>, rx: Receiver<String>) {
    std::thread::spawn(move || loop {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::soloist::putar(&p, &rx)));
        std::thread::sleep(Duration::from_millis(if r.is_ok() { 300 } else { 2000 }));
    });
}
