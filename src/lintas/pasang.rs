// Linux: Halofy didaftarkan ke menu aplikasi milik user ini. Mac: cukup ditaruh di folder Applications.
#[cfg(target_os = "linux")]
mod isi {
    use std::path::PathBuf;
    pub fn menu() -> PathBuf {
        super::super::luar::rumah_data().join("applications/halofy.desktop")
    }
    pub fn ikon() -> PathBuf {
        super::super::luar::rumah_data().join("icons/hicolor/256x256/apps/halofy.png")
    }
}
pub fn pasang() {
    #[cfg(target_os = "linux")]
    {
        let tulis = |f: std::path::PathBuf, b: &[u8]| f.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&f, b));
        let r = tulis(isi::ikon(), include_bytes!("../../ikon.png")).and_then(|_| tulis(isi::menu(), super::luar::lembar_menu("").as_bytes()));
        println!("{}", if r.is_ok() { "Halofy is in your app menu now." } else { "Halofy couldn't write to your app menu folder." })
    }
}
pub fn copot() {
    #[cfg(target_os = "linux")]
    {
        let _ = super::luar::atur_otomatis(0);
        for f in [isi::menu(), isi::ikon()] {
            let _ = std::fs::remove_file(f);
        }
        println!("Halofy is out of your app menu. Your settings are still in {}", crate::data::folder().display())
    }
}
