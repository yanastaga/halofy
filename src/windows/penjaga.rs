use crate::data::kunci;
use std::ffi::OsStr;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::Mutex;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Security::Cryptography::{CertGetNameStringW, CERT_NAME_ATTR_TYPE};
use windows::Win32::Security::WinTrust::*;
use windows::Win32::System::JobObjects::*;

pub const SUMBER: &str = "https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip";
pub const PROGRAM: &str = "soloist.exe";

/// Dijalankan tanpa jendela hitam.
pub fn proses(f: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(f);
    c.creation_flags(0x0800_0000);
    c
}
/// Tanda tangan digitalnya sah menurut Windows, dan penandatangannya Spotify.
pub fn asli(f: &Path) -> bool {
    unsafe {
        let n = windows::core::HSTRING::from(f.as_os_str());
        let mut b = WINTRUST_FILE_INFO { cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(n.as_ptr()), ..Default::default() };
        let mut d = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut b },
            dwStateAction: WTD_STATEACTION_VERIFY,
            ..Default::default()
        };
        let mut g = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let sah = WinVerifyTrust(HWND(-1isize as *mut _), &mut g, &mut d as *mut _ as *mut _) == 0;
        let mut nama = String::new();
        if sah {
            let p = WTHelperProvDataFromStateData(d.hWVTStateData);
            let s = if p.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(p, 0, false, 0) };
            if !s.is_null() && (*s).csCertChain > 0 && !(*s).pasCertChain.is_null() {
                let mut t = [0u16; 128];
                // 2.5.4.10 = nama perusahaan di sertifikatnya.
                let oid = windows::core::s!("2.5.4.10");
                let k = CertGetNameStringW((*(*s).pasCertChain).pCert, CERT_NAME_ATTR_TYPE, 0, Some(oid.0 as *const _), Some(&mut t));
                nama = String::from_utf16_lossy(&t[..(k as usize).saturating_sub(1)])
            }
        }
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND(-1isize as *mut _), &mut g, &mut d as *mut _ as *mut _);
        nama == "Spotify AB"
    }
}
/// Wadah proses: kalau Halofy tertutup dengan cara apa pun, Soloist ikut berhenti.
pub fn ikat(p: &Child) {
    static WADAH: Mutex<isize> = Mutex::new(0);
    let mut g = kunci(&WADAH);
    unsafe {
        if *g == 0 {
            let Ok(j) = CreateJobObjectW(None, PCWSTR::null()) else { return };
            let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let _ = SetInformationJobObject(j, JobObjectExtendedLimitInformation, &i as *const _ as *const _, size_of_val(&i) as u32);
            *g = j.0 as isize
        }
        let _ = AssignProcessToJobObject(HANDLE(*g as *mut _), HANDLE(p.as_raw_handle()));
    }
}
