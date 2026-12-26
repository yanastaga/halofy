// Membuat jendela yang bisa digambari OpenGL.
use crate::kanvas::Layar;
use femtovg::renderer::OpenGl;
use glutin::config::{Config, ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext, PossiblyCurrentGlContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use glutin_winit::DisplayBuilder;
use raw_window_handle::HasWindowHandle;
use std::num::NonZeroU32;
use std::rc::Rc;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

pub struct LayarGl {
    ctx: PossiblyCurrentContext,
    muka: Surface<WindowSurface>,
    // Jendelanya harus hidup selama permukaannya masih dipakai.
    _win: Rc<Window>,
}
impl Layar for LayarGl {
    fn pakai(&self) {
        if !self.ctx.is_current() || !self.muka.is_current(&self.ctx) {
            let _ = self.ctx.make_current(&self.muka);
        }
    }
    fn ukuran(&self, w: u32, t: u32) {
        if let (Some(w), Some(t)) = (NonZeroU32::new(w), NonZeroU32::new(t)) {
            self.muka.resize(&self.ctx, w, t)
        }
    }
    fn tukar(&self) {
        let _ = self.muka.swap_buffers(&self.ctx);
    }
}
fn pilih(l: Box<dyn Iterator<Item = Config> + '_>, bening: bool) -> Option<Config> {
    l.min_by_key(|c| ((bening && c.supports_transparency() != Some(true)) as u32, c.num_samples(), (c.alpha_size() != 8) as u32))
}
pub fn buat(el: &ActiveEventLoop, attr: WindowAttributes, bening: bool) -> Result<(Rc<Window>, LayarGl, OpenGl), String> {
    let cetak = |e: &dyn std::fmt::Display| format!("OpenGL: {e}");
    // Mac hanya membuat permukaannya tembus pandang kalau diminta di sini; di Linux permintaan yang sama bisa menolak semua pilihan.
    let t = ConfigTemplateBuilder::new().with_alpha_size(if bening { 8 } else { 0 }).with_transparency(bening && cfg!(target_os = "macos"));
    let (win, cfg) = DisplayBuilder::new().with_window_attributes(Some(attr.with_transparent(bening))).build(el, t, |l| pilih(l, bening).expect("OpenGL")).map_err(|e| cetak(&e))?;
    let win = Rc::new(win.ok_or("OpenGL")?);
    let h = win.window_handle().map_err(|e| cetak(&e))?.as_raw();
    let d = cfg.display();
    let cara = [ContextAttributesBuilder::new().build(Some(h)), ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(None)).build(Some(h)), ContextAttributesBuilder::new().with_context_api(ContextApi::OpenGl(Some(Version::new(2, 1)))).build(Some(h))];
    let ctx = cara.iter().find_map(|a| unsafe { d.create_context(&cfg, a) }.ok()).ok_or("OpenGL isn't available")?;
    let u = win.inner_size();
    let n = |v: u32| NonZeroU32::new(v.max(1)).unwrap_or(NonZeroU32::MIN);
    let muka = unsafe { d.create_window_surface(&cfg, &SurfaceAttributesBuilder::<WindowSurface>::new().build(h, n(u.width), n(u.height))) }.map_err(|e| cetak(&e))?;
    let ctx = ctx.make_current(&muka).map_err(|e| cetak(&e))?;
    // Waktunya diatur sendiri, jadi tidak perlu menunggu layar.
    let _ = muka.set_swap_interval(&ctx, SwapInterval::DontWait);
    let gl = unsafe { OpenGl::new_from_function_cstr(|s| d.get_proc_address(s)) }.map_err(|e| format!("OpenGL: {e:?}"))?;
    Ok((win.clone(), LayarGl { ctx, muka, _win: win }, gl))
}
