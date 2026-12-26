// Mengecek apakah laptop tersambung ke internet. Tanpa internet, lirik dan cover tidak bisa dicari.
use crate::pusat::Pusat;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

fn tersambung() -> bool {
    #[cfg(feature = "uji")]
    if std::env::var_os("LIRIK_PUTUS").is_some_and(|f| std::path::Path::new(&f).exists()) {
        return false;
    }
    #[cfg(windows)]
    let menurut_windows = {
        use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
        NetworkInformation::GetInternetConnectionProfile().and_then(|p| p.GetNetworkConnectivityLevel()).is_ok_and(|l| l == NetworkConnectivityLevel::InternetAccess)
    };
    #[cfg(unix)]
    let menurut_windows = false;
    // Windows kadang salah mengira tidak ada internet (misalnya saat memakai VPN), jadi dipastikan langsung.
    menurut_windows || ("lrclib.net", 443).to_socket_addrs().is_ok_and(|mut a| a.any(|a| TcpStream::connect_timeout(&a, Duration::from_secs(3)).is_ok()))
}
pub fn mulai(p: Arc<Pusat>) {
    std::thread::spawn(move || {
        #[cfg(windows)]
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let mut gagal = 1; // saat baru dibuka, satu kali gagal sudah cukup
        loop {
            gagal = if tersambung() { 0 } else { gagal + 1 };
            // Putus sekejap tidak dihitung.
            if gagal != 1 {
                p.jaringan(gagal > 1)
            }
            std::thread::sleep(Duration::from_secs(if gagal > 0 { 2 } else if cfg!(windows) { 4 } else { 15 }));
        }
    });
}
