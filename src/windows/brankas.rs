// Lewat BCrypt dan DPAPI bawaan Windows.
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

pub fn acak(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    let _ = unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    b
}
pub fn sha256(b: &[u8]) -> [u8; 32] {
    let mut o = [0u8; 32];
    let _ = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o) };
    o
}
/// Dikunci dengan akun Windows ini, jadi berkasnya tidak berguna kalau disalin ke laptop lain.
pub fn kunci_akun(b: &[u8], tutup: bool) -> Option<Vec<u8>> {
    unsafe {
        let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
        let mut o = CRYPT_INTEGER_BLOB::default();
        if tutup {
            CryptProtectData(&i, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()?
        } else {
            CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o).ok()?
        }
        let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(o.pbData as *mut _));
        Some(v)
    }
}
