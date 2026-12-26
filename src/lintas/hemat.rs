// Di Mac dan Linux lagunya selalu diputar Soloist, jadi tidak ada jendela Spotify yang perlu diurus.
pub fn nyala() -> bool {
    false
}
pub fn siapkan() {}
pub fn atur(_: bool) {}
pub fn buka() {}
pub fn kembalikan() {}
/// Buka aplikasi Spotify kalau ada; kalau tidak, pemutarnya di web.
pub fn tampilkan() {
    if !super::luar::buka_aplikasi("spotify:") {
        super::luar::buka_web("https://open.spotify.com")
    }
}
