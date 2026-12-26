use crate::data::kunci;
use std::ffi::OsStr;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const SUMBER: &str = "https://soloist-builds.spotifycdn.com/soloist_release_osx_arm64.tar.gz";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const SUMBER: &str = "https://soloist-builds.spotifycdn.com/soloist_release_x86_64.tar.gz";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const SUMBER: &str = "https://soloist-builds.spotifycdn.com/soloist_release_arm64.tar.gz";
#[cfg(not(any(all(target_os = "macos", target_arch = "aarch64"), all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))))]
compile_error!("Spotify doesn't make Soloist for this computer, so Halofy couldn't play anything on it.");
pub const PROGRAM: &str = "soloist";

/// Di Linux, program yang dijalankan ikut berhenti begitu Halofy hilang dengan cara apa pun.
pub fn proses(f: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(f);
    #[cfg(target_os = "linux")]
    unsafe {
        use std::os::unix::process::CommandExt;
        let induk = std::process::id();
        c.pre_exec(move || {
            // Kalau Halofy keburu hilang di sela ini, sinyalnya tidak akan pernah datang.
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 || libc::getppid() as u32 != induk {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    c
}
/// Di Mac: tanda tangannya sah menurut Apple dan milik Spotify (nomor tim 2FNC3A47ZF).
#[cfg(target_os = "macos")]
pub fn asli(f: &Path) -> bool {
    Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", "-R=anchor apple generic and certificate leaf[subject.OU] = \"2FNC3A47ZF\""])
        .arg(f)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
/// Di Linux Spotify tidak menandatangani programnya; jaminannya alamat unduhan resminya lewat HTTPS. Di sini cukup dipastikan memang program.
#[cfg(target_os = "linux")]
pub fn asli(f: &Path) -> bool {
    use std::io::Read;
    let mut b = [0u8; 4];
    std::fs::File::open(f).and_then(|mut f| f.read_exact(&mut b)).is_ok() && &b == b"\x7fELF"
}
/// Mac tidak punya cara bawaan untuk itu, jadi ada penjaga kecil yang tidur sampai pipa dari Halofy putus, lalu mematikan Soloist.
pub fn ikat(p: &Child) {
    static PENJAGA: Mutex<Option<Child>> = Mutex::new(None);
    if cfg!(target_os = "linux") {
        return;
    }
    let mut g = kunci(&PENJAGA);
    if let Some(mut l) = g.take() {
        let _ = l.kill(); // yang lama dimatikan dulu, supaya tidak mematikan nomor proses yang sudah dipakai program lain
        let _ = l.wait();
    }
    *g = Command::new("/bin/sh").args(["-c", "read _; kill \"$0\" 2>/dev/null"]).arg(p.id().to_string()).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
}
