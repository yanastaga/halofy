// Membuka dan membuat berkas gambar lewat WIC bawaan Windows.
use crate::kanvas::Mentah;
use windows::core::Result;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

/// Buka gambar dan kecilkan sampai sisi pendeknya paling besar `maks`.
pub fn buka(b: &[u8], maks: u32) -> Result<Mentah> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(b)?;
        let g = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        g.GetSize(&mut w, &mut h)?;
        let z = (maks as f32 / w.min(h).max(1) as f32).min(1.0);
        let (w, h) = (((w as f32 * z).round() as u32).clamp(1, 4096), ((h as f32 * z).round() as u32).clamp(1, 4096));
        let k = f.CreateBitmapScaler()?;
        k.Initialize(&g, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&k, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut b = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut b)?;
        Ok(Mentah { w, h, b })
    }
}
/// Potong persegi di tengah, tegakkan, kecilkan, lalu simpan jadi JPEG.
pub fn persegi(b: &[u8], u: u32, ke: &std::path::Path) -> Result<Mentah> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = f.CreateStream()?;
        s.InitializeFromMemory(b)?;
        let g = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        g.GetSize(&mut w, &mut h)?;
        let n = w.min(h).max(1);
        let p = f.CreateBitmapClipper()?;
        p.Initialize(&g, &WICRect { X: ((w - n) / 2) as i32, Y: ((h - n) / 2) as i32, Width: n as i32, Height: n as i32 })?;
        let k = f.CreateBitmapScaler()?;
        k.Initialize(&p, u, u, WICBitmapInterpolationModeFant)?;
        // Arah kamera ada di keterangan EXIF nomor 274.
        let arah = g.GetMetadataQueryReader().ok().and_then(|m| {
            let mut v = windows::core::PROPVARIANT::default();
            m.GetMetadataByName(windows::core::w!("/app1/ifd/{ushort=274}"), &mut v).ok()?;
            u16::try_from(&v).ok()
        });
        let r = f.CreateBitmapFlipRotator()?;
        let penuh = f.CreateBitmapFromSource(&k, WICBitmapCacheOnLoad)?;
        r.Initialize(&penuh, match arah {
            Some(3) => WICBitmapTransformRotate180,
            Some(6) => WICBitmapTransformRotate90,
            Some(8) => WICBitmapTransformRotate270,
            _ => WICBitmapTransformRotate0,
        })?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&r, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut b = vec![0u8; (u * u * 4) as usize];
        c.CopyPixels(std::ptr::null(), u * 4, &mut b)?;
        // JPEG tidak punya bagian tembus pandang: bagian itu jadi putih.
        let rgb: Vec<u8> = b.chunks_exact(4).flat_map(|p| [0, 1, 2].map(|i| (p[i] as u16 + 255 - p[3] as u16).min(255) as u8)).collect();
        let o = f.CreateStream()?;
        o.InitializeFromFilename(&windows::core::HSTRING::from(ke), 0x4000_0000)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        e.Initialize(&o, WICBitmapEncoderNoCache)?;
        let mut q = None;
        let mut l = None;
        e.CreateNewFrame(&mut l, &mut q)?;
        let l = l.ok_or(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))?;
        l.Initialize(q.as_ref())?;
        l.SetSize(u, u)?;
        let mut j = GUID_WICPixelFormat24bppBGR;
        l.SetPixelFormat(&mut j)?;
        l.WritePixels(u, u * 3, &rgb)?;
        l.Commit()?;
        e.Commit()?;
        Ok(Mentah { w: u, h: u, b })
    }
}
