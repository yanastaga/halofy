// Yang berbeda di tiap sistem soal Soloist: dari mana diunduh, cara memastikan aslinya, dan cara mematikannya bersama Halofy.
#[cfg(windows)]
#[path = "windows/penjaga.rs"]
mod isi;
#[cfg(unix)]
#[path = "lintas/penjaga.rs"]
mod isi;
pub use isi::*;
