// Mendaftarkan Halofy ke Windows (menu Start dan daftar aplikasi terpasang), dan mencabutnya lagi.
use crate::data::{catat, folder};
use crate::jendela::{pesan, tutup_yang_terbuka, NAMA};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT};

const DAFTAR: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Halofy");

fn pintasan() -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(PathBuf::from(s?).join("Halofy.lnk"))
    }
}
fn daftarkan() -> Result<()> {
    let rumah = folder();
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_win32())?;
    let besar = std::fs::metadata(&exe).map_or(0, |m| m.len() / 1024) as u32;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe.as_os_str()))?;
        l.SetWorkingDirectory(&HSTRING::from(rumah.as_os_str()))?;
        l.SetDescription(&HSTRING::from(NAMA))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(pintasan()?.as_os_str()), true)?;
        let mut k = HKEY::default();
        RegCreateKeyExW(HKEY_CURRENT_USER, DAFTAR, 0, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut k, None).ok()?;
        let e = exe.display().to_string();
        for (n, v) in [
            (w!("DisplayName"), NAMA.to_string()),
            (w!("DisplayIcon"), e.clone()),
            (w!("InstallLocation"), rumah.display().to_string()),
            (w!("Publisher"), NAMA.into()),
            (w!("DisplayVersion"), env!("CARGO_PKG_VERSION").into()),
            (w!("UninstallString"), format!("\"{e}\" --copot")),
        ] {
            let b: Vec<u8> = v.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            RegSetValueExW(k, n, 0, REG_SZ, Some(&b)).ok()?
        }
        for (n, v) in [(w!("NoModify"), 1u32), (w!("NoRepair"), 1), (w!("EstimatedSize"), besar)] {
            RegSetValueExW(k, n, 0, REG_DWORD, Some(&v.to_le_bytes())).ok()?
        }
        RegCloseKey(k).ok()
    }
}
/// Sampai versi 4.4.1 namanya Halochord. Daftarnya di Windows dan nyala otomatisnya dipindah ke nama baru; aplikasinya sendiri tidak disentuh.
fn pindah_nama() {
    if let Ok(p) = pintasan() {
        let _ = std::fs::remove_file(p.with_file_name("Halochord.lnk"));
    }
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Halochord")) };
    crate::luar::warisi_otomatis()
}
pub fn pasang() {
    pindah_nama();
    match daftarkan() {
        Ok(()) => catat(format!("terpasang {}", env!("CARGO_PKG_VERSION"))),
        Err(e) => {
            catat(format!("pasang: {e}"));
            pesan("Halofy couldn't be added to the Start menu.")
        }
    }
}
/// Dijalankan dari daftar aplikasi Windows. Kode di folder sumber sengaja ditinggal.
pub fn copot() {
    tutup_yang_terbuka();
    if let Ok(p) = pintasan() {
        let _ = std::fs::remove_file(p);
    }
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, DAFTAR) };
    crate::luar::atur_otomatis(0);
    let _ = std::fs::remove_dir_all(folder().join("sistem"));
    pesan("Halofy has been uninstalled.");
    // Program yang sedang jalan tidak bisa menghapus dirinya sendiri, jadi dihapus sesaat setelah selesai.
    if let Ok(e) = std::env::current_exe() {
        let _ = Command::new("cmd").raw_arg(format!("/c ping -n 3 127.0.0.1 >nul & del /q \"{}\"", e.display())).creation_flags(0x0800_0000).spawn();
    }
}
