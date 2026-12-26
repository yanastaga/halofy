// Mac dan Linux. Berkas izinnya dijaga lewat izin folder (cuma pemilik akun komputer ini yang bisa membuka), seperti kunci SSH.
use sha2::Digest;
use std::io::Read;

pub fn acak(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    // Tanpa angka acak yang benar, login tidak boleh diteruskan.
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).expect("urandom");
    b
}
pub fn sha256(b: &[u8]) -> [u8; 32] {
    sha2::Sha256::digest(b).into()
}
pub fn kunci_akun(b: &[u8], _tutup: bool) -> Option<Vec<u8>> {
    Some(b.to_vec())
}
