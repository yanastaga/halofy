// Angka acak, sidik SHA-256, dan penyimpanan izin akun, memakai alat keamanan bawaan tiap sistem.
#[cfg(windows)]
#[path = "windows/brankas.rs"]
mod isi;
#[cfg(unix)]
#[path = "unix/brankas.rs"]
mod isi;
pub use isi::*;
