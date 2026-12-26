// Merakit Halochord.exe: dikompilasi, ditempeli ikon dan versi, lalu ditaruh di folder utama.
// Pemakaian: cargo run --example rakit   (Halochord harus sedang tertutup)
use std::path::PathBuf;
use std::process::Command;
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
        taruh(16, 1, 0x409, &versi("Halochord", v))?;
        taruh(14, 1, 0, &grup)?;
        EndUpdateResourceW(h, false)
    }
}
fn main() {
    let rumah = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // Nama folder di laptop perakitnya tidak ikut tertulis di dalam program.
    let kargo = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".cargo")));
    let mut bendera = vec![format!("--remap-path-prefix={}=halochord", rumah.display())];
    bendera.extend(kargo.map(|k| format!("--remap-path-prefix={}=cargo", k.display())));
    let ok = Command::new(env!("CARGO")).env("CARGO_ENCODED_RUSTFLAGS", bendera.join("\x1f")).args(["build", "--release"]).current_dir(&rumah).status().is_ok_and(|s| s.success());
    if !ok {
        std::process::exit(1)
    }
    // Berkas contoh ini ada di <target>/<profil>/examples.
    let target = std::env::current_exe().unwrap().ancestors().nth(3).unwrap().to_path_buf();
    let jadi = target.join("release").join("jadi.exe");
    std::fs::copy(target.join("release").join("halochord.exe"), &jadi).unwrap();
    tempel(&jadi.display().to_string(), &std::fs::read(rumah.join("ikon.ico")).unwrap(), env!("CARGO_PKG_VERSION")).unwrap();
    let ke = std::env::args().nth(1).map_or(rumah.join("../Halochord.exe"), PathBuf::from);
    std::fs::copy(&jadi, &ke).unwrap();
    println!("Halochord {} -> {}", env!("CARGO_PKG_VERSION"), ke.display())
}
