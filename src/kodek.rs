// Membuka dan membuat berkas gambar dengan pustaka Rust murni (JPEG, PNG, WebP, GIF, BMP).
use crate::kanvas::Mentah;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader};
use std::io::Cursor;

type Hasil<T> = std::result::Result<T, String>;
fn baca(b: &[u8]) -> Hasil<DynamicImage> {
    let mut r = ImageReader::new(Cursor::new(b)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut l = image::Limits::default();
    (l.max_image_width, l.max_image_height, l.max_alloc) = (Some(16_000), Some(16_000), Some(400_000_000));
    r.limits(l);
    let mut d = r.into_decoder().map_err(|e| e.to_string())?;
    let arah = d.orientation().ok();
    let mut g = DynamicImage::from_decoder(d).map_err(|e| e.to_string())?;
    if let Some(a) = arah {
        g.apply_orientation(a)
    }
    Ok(g)
}
/// BGRA dengan warna yang sudah dikalikan kepekatannya.
fn mentah(g: DynamicImage) -> Mentah {
    let g = g.into_rgba8();
    let (w, h) = g.dimensions();
    let mut b = g.into_raw();
    for p in b.chunks_exact_mut(4) {
        let a = p[3] as u16;
        let k = |v: u8| ((v as u16 * a + 127) / 255) as u8;
        (p[0], p[1], p[2]) = (k(p[2]), k(p[1]), k(p[0]))
    }
    Mentah { w, h, b }
}
/// Buka gambar dan kecilkan sampai sisi pendeknya paling besar `maks`.
pub fn buka(b: &[u8], maks: u32) -> Hasil<Mentah> {
    let g = baca(b)?;
    let z = (maks as f32 / g.width().min(g.height()).max(1) as f32).min(1.0);
    let u = |v: u32| ((v as f32 * z).round() as u32).clamp(1, 4096);
    Ok(mentah(if z < 1.0 { g.resize_exact(u(g.width()), u(g.height()), FilterType::Triangle) } else { g }))
}
/// Potong persegi di tengah, tegakkan, kecilkan, lalu simpan jadi JPEG.
pub fn persegi(b: &[u8], u: u32, ke: &std::path::Path) -> Hasil<Mentah> {
    let m = mentah(baca(b)?.resize_to_fill(u, u, FilterType::Triangle));
    // JPEG tidak punya bagian tembus pandang: bagian itu jadi putih.
    let rgb: Vec<u8> = m.b.chunks_exact(4).flat_map(|p| [2, 1, 0].map(|i| (p[i] as u16 + 255 - p[3] as u16).min(255) as u8)).collect();
    let mut o = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, 88).encode(&rgb, u, u, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    std::fs::write(ke, o).map_err(|e| e.to_string())?;
    Ok(m)
}
