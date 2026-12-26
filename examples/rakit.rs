// Merakit Halofy untuk dibagikan.
// Windows: Halofy.exe yang sudah ditempeli ikon dan versi. Linux: Halofy.tar.gz. Mac: Halofy.app di dalam zip.
// Pemakaian: cargo run --example rakit -- <berkas hasil>   (Halofy harus sedang tertutup)
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
mod sistem {
    use windows::core::{Result, HSTRING, PCWSTR};
    use windows::Win32::System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW};

    fn rata(b: &mut Vec<u8>) {
        while b.len() % 4 != 0 {
            b.push(0)
        }
    }
    fn lebar(s: &str) -> Vec<u8> {
        s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }
    /// Satu blok keterangan versi menurut susunan Windows.
    fn blok(nama: &str, jenis: u16, isi: &[u8], panjang: usize, anak: &[Vec<u8>]) -> Vec<u8> {
        let mut b = vec![0, 0];
        b.extend((panjang as u16).to_le_bytes());
        b.extend(jenis.to_le_bytes());
        b.extend(lebar(nama));
        rata(&mut b);
        b.extend(isi);
        for a in anak {
            rata(&mut b);
            b.extend(a)
        }
        let n = (b.len() as u16).to_le_bytes();
        b[..2].copy_from_slice(&n);
        b
    }
    fn versi(nama: &str, v: &str) -> Vec<u8> {
        let n: Vec<u32> = v.split('.').map(|x| x.parse().unwrap_or(0)).collect();
        let (a, b) = (n[0] << 16 | n[1], n[2] << 16);
        let tetap: Vec<u8> = [0xFEEF04BD, 0x10000, a, b, a, b, 0x3F, 0, 0x40004, 1, 0, 0, 0u32].iter().flat_map(|x| x.to_le_bytes()).collect();
        let teks = |k: &str, v: &str| blok(k, 1, &lebar(v), v.len() + 1, &[]);
        let isi = [teks("FileDescription", nama), teks("ProductName", nama), teks("FileVersion", v), teks("ProductVersion", v), teks("OriginalFilename", &format!("{nama}.exe"))];
        blok("VS_VERSION_INFO", 0, &tetap, tetap.len(), &[blok("StringFileInfo", 1, &[], 0, &[blok("040904B0", 1, &[], 0, &isi)]), blok("VarFileInfo", 1, &[], 0, &[blok("Translation", 0, &[9, 4, 0xB0, 4], 4, &[])])])
    }
    fn tempel(exe: &str, ikon: &[u8], v: &str) -> Result<()> {
        let no = |i: usize| PCWSTR(i as *const u16);
        unsafe {
            let h = BeginUpdateResourceW(&HSTRING::from(exe), false)?;
            let taruh = |jenis: usize, id: usize, bahasa: u16, b: &[u8]| UpdateResourceW(h, no(jenis), no(id), bahasa, Some(b.as_ptr() as *const _), b.len() as u32);
            let mut grup = ikon[..6].to_vec();
            for i in 0..ikon[4] as usize {
                let e = &ikon[6 + i * 16..22 + i * 16];
                let angka = |o: usize| u32::from_le_bytes([e[o], e[o + 1], e[o + 2], e[o + 3]]) as usize;
                taruh(3, i + 1, 0, &ikon[angka(12)..angka(12) + angka(8)])?;
                grup.extend(&e[..12]);
                grup.extend((i as u16 + 1).to_le_bytes())
            }
            taruh(16, 1, 0x409, &versi("Halofy", v))?;
            taruh(14, 1, 0, &grup)?;
            EndUpdateResourceW(h, false)
        }
    }
    pub const HASIL: &str = "../Halofy.exe";
    pub fn bungkus(rumah: &std::path::Path, rilis: &std::path::Path, ke: &std::path::Path) {
        let jadi = rilis.join("jadi.exe");
        std::fs::copy(rilis.join("halofy.exe"), &jadi).unwrap();
        tempel(&jadi.display().to_string(), &std::fs::read(rumah.join("ikon.ico")).unwrap(), env!("CARGO_PKG_VERSION")).unwrap();
        std::fs::copy(&jadi, ke).unwrap();
    }
}
#[cfg(target_os = "linux")]
mod sistem {
    use std::path::Path;
    pub const HASIL: &str = "../Halofy.tar.gz";
    pub fn bungkus(rumah: &Path, rilis: &Path, ke: &Path) {
        let d = rilis.join("bungkus");
        let _ = std::fs::remove_dir_all(&d);
        let h = d.join("halofy");
        std::fs::create_dir_all(&h).unwrap();
        std::fs::copy(rilis.join("halofy"), h.join("halofy")).unwrap();
        for f in ["LICENSE", "README.md", "ikon.png"] {
            std::fs::copy(rumah.join(f), h.join(f)).unwrap();
        }
        super::jalankan("tar", &["--owner=0", "--group=0", "-czf", ke.to_str().unwrap(), "-C", d.to_str().unwrap(), "halofy"])
    }
}
#[cfg(target_os = "macos")]
mod sistem {
    use super::jalankan;
    use std::path::Path;
    pub const HASIL: &str = "../Halofy-mac.zip";
    pub fn bungkus(rumah: &Path, rilis: &Path, ke: &Path) {
        let app = rilis.join("Halofy.app");
        let _ = std::fs::remove_dir_all(&app);
        let (isi, ikon) = (app.join("Contents"), rilis.join("halofy.iconset"));
        for d in [isi.join("MacOS"), isi.join("Resources"), ikon.clone()] {
            std::fs::create_dir_all(d).unwrap()
        }
        std::fs::copy(rilis.join("halofy"), isi.join("MacOS/Halofy")).unwrap();
        std::fs::copy(rumah.join("LICENSE"), isi.join("Resources/LICENSE")).unwrap();
        for u in [16, 32, 128, 256] {
            for z in [1, 2] {
                let n = ikon.join(format!("icon_{u}x{u}{}.png", if z == 2 { "@2x" } else { "" }));
                let p = (u * z).to_string();
                jalankan("sips", &["-z", &p, &p, rumah.join("ikon.png").to_str().unwrap(), "--out", n.to_str().unwrap()])
            }
        }
        jalankan("iconutil", &["-c", "icns", ikon.to_str().unwrap(), "-o", isi.join("Resources/Halofy.icns").to_str().unwrap()]);
        let v = env!("CARGO_PKG_VERSION");
        let isian: String = [
            ("CFBundleName", "Halofy"),
            ("CFBundleDisplayName", "Halofy"),
            ("CFBundleIdentifier", "io.github.yanastaga.halofy"),
            ("CFBundleExecutable", "Halofy"),
            ("CFBundleIconFile", "Halofy"),
            ("CFBundlePackageType", "APPL"),
            ("CFBundleShortVersionString", v),
            ("CFBundleVersion", v),
            ("LSMinimumSystemVersion", "11.0"),
            ("LSApplicationCategoryType", "public.app-category.music"),
            ("NSLocalNetworkUsageDescription", "Halofy uses your local network so Spotify can find its player."),
        ]
        .iter()
        .map(|(k, v)| format!("<key>{k}</key><string>{v}</string>\n"))
        .collect();
        std::fs::write(isi.join("Info.plist"), format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n{isian}<key>NSHighResolutionCapable</key><true/>\n</dict></plist>\n")).unwrap();
        // Tanpa akun pengembang Apple tanda tangannya cuma "ad hoc": cukup supaya bisa dijalankan di Apple Silicon.
        jalankan("codesign", &["--force", "--sign", "-", app.to_str().unwrap()]);
        let _ = std::fs::remove_file(ke);
        jalankan("ditto", &["-c", "-k", "--keepParent", app.to_str().unwrap(), ke.to_str().unwrap()])
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn jalankan(p: &str, a: &[&str]) {
    if !Command::new(p).args(a).status().is_ok_and(|s| s.success()) {
        eprintln!("{p} gagal");
        std::process::exit(1)
    }
}
fn main() {
    let rumah = Path::new(env!("CARGO_MANIFEST_DIR"));
    // Nama folder di laptop perakitnya tidak ikut tertulis di dalam program.
    let kargo = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".cargo")));
    let mut bendera = vec![format!("--remap-path-prefix={}=halofy", rumah.display())];
    bendera.extend(kargo.map(|k| format!("--remap-path-prefix={}=cargo", k.display())));
    let ok = Command::new(env!("CARGO")).env("CARGO_ENCODED_RUSTFLAGS", bendera.join("\x1f")).args(["build", "--release"]).current_dir(rumah).status().is_ok_and(|s| s.success());
    if !ok {
        std::process::exit(1)
    }
    // Berkas contoh ini ada di <target>/<profil>/examples.
    let target = std::env::current_exe().unwrap().ancestors().nth(3).unwrap().to_path_buf();
    let ke = std::env::args().nth(1).map_or(rumah.join(sistem::HASIL), PathBuf::from);
    sistem::bungkus(rumah, &target.join("release"), &ke);
    println!("Halofy {} -> {}", env!("CARGO_PKG_VERSION"), ke.display())
}
