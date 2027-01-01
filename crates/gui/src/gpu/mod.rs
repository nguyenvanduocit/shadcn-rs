//! The GPU renderer: a scene drawn with wgpu on Metal, Vulkan or DX12
//! (no OpenGL: a machine with none of them uses lavapipe), learned from
//! GPUI's renderers and from Chromium's compositor (ADR-0016). Three kinds
//! of primitive share each pass, in the scene's order:
//!
//! - quads (`shaders.wgsl`): rounded boxes, borders, rings, shadows,
//!   gradients and images, whose coverage comes from signed distances in
//!   closed form, and glyphs and icons read from multi-page atlases;
//! - paths (`path_render.wgsl`): vector paths flattened, stroked and binned
//!   into tiles by compute passes (`path_compute.wgsl`, `path`) and
//!   covered with exact area (ADR-0017); icons are rasterized by the same
//!   passes once into the coverage atlas;
//! - curve text (`slug.wgsl`, `slug`): glyphs above 128 device ppem or
//!   under a transform that is not a translation, drawn from their curves.
//!
//! What is kept across frames:
//!
//! - each paint chunk's quad records (`record`), written once into a
//!   buffer kept on the GPU (`words`) and replayed while the chunk is the
//!   same; a scroll, a moving translation or a fade writes an entry of the
//!   property tables (offsets, clips, folded opacity) and no record;
//! - the frame, in a canvas texture: a frame redraws only what changed
//!   (`damage`), scissored, over what the canvas holds, and is copied to
//!   the window's surface by one triangle. A frame with nothing changed
//!   submits and presents nothing, even with a frame texture taken to wait
//!   for the vblank (`Window`);
//! - effect layers: an effect gets a layer of its own only when it needs one
//!   (a filter, a mask, a fade over primitives that overlap, a transform of
//!   what cannot be drawn transformed); else its opacity is multiplied into
//!   its primitives and they draw straight. A layer whose content did not
//!   change is composited as it was kept.
//!
//! Every pipeline is built when the renderer is made, bind groups are made
//! again only when a buffer or texture they hold is replaced, and no pixel
//! is touched by the CPU.

mod arena;
mod atlas;
pub(crate) mod batch;
mod chunks;
mod clips;
mod cold;
pub(crate) mod contract;
mod damage;
mod frame;
mod marks;
pub(crate) mod path;
mod read;
mod record;
mod slug;
#[cfg(test)]
mod tests;
mod words;
mod world;

pub use self::world::RASTER_BUDGET;

use crate::hash::Map;
use std::sync::Arc;

use self::arena::Scratch;
use self::atlas::{Atlas, Made, Slot};
use self::chunks::Kept;
use self::frame::{CachedLayer, FrameData, MaskJob, SpareLayer};
use self::path::{ComputePipelines, Paint, Paths};
use self::slug::{SLUG, SlugKey, Slugs};
use self::words::{Table, Words};
use crate::cache::FrameCache;
use crate::color::Color;
use crate::convert::u32_to_f32;
use crate::figure::{Draw as PathDraw, Path, PathStyle, Stroke};
use crate::geometry::Bounds;
use crate::icon::Icon;
use crate::image::{ImageData, ImageSource, Pixels};
use crate::inspect::Raster;
use crate::scene::{Changed, ChunkId, Drawn, Held, Renderer, Scene};
use crate::style::Corners;
use crate::text::gamma::{GammaParams, MaskGamma};
use crate::text::settings::Subpixel;
use crate::text::{Coverage, GlyphContent, GlyphKey, Glyphs};

/// The largest text, in device pixels per em, drawn in subpixel (LCD)
/// coverage: Skia's `SK_MAX_SIZE_FOR_LCDTEXT`.
const MAX_LCD_PPEM: f32 = 48.0;
/// The largest text kept as bitmaps in the atlas; larger is drawn as
/// curves (glifo's cap, ADR-0016).
const MAX_ATLAS_PPEM: f32 = 128.0;
/// The frames a window's surface holds in flight. One: what is drawn shows
/// at the next vsync (ADR-0016's latency of one frame), and Metal keeps two
/// drawables.
///
/// Two in an iOS Simulator build. With two drawables the Simulator now and
/// then goes on showing an earlier picture after the right one was
/// presented; with three it did not. This avoids a fault we could not
/// explain, in the Simulator only (D552,
/// `docs/research-2026-12-27-lost-present.md`).
const FRAME_LATENCY: u32 = if cfg!(target_env = "sim") { 2 } else { 1 };
use self::contract::GLOBALS;

#[cfg(any(test, feature = "testing"))]
crate::engine::engine_local! {
    /// What calls into wgpu allocated on this thread (tests): a frame's
    /// commit allocates what wgpu does to encode and submit it, which the
    /// renderer cannot keep, apart from what the renderer itself does,
    /// which a steady frame keeps at none (ENGINE-COMMIT).
    [Shared("a test's count of allocations made inside wgpu, read as a difference; no frame reads it")]
    static FOREIGN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// `f`, a call into wgpu and nothing of the renderer's: what it allocates
/// is wgpu's, counted apart in tests ([`wgpu_allocations`]).
#[inline]
pub(crate) fn foreign<R>(f: impl FnOnce() -> R) -> R {
    #[cfg(any(test, feature = "testing"))]
    {
        let (out, made) = crate::heap::measure(f);
        if let Some(made) = made {
            FOREIGN.with(|n| n.set(n.get().saturating_add(made.allocations)));
        }
        out
    }
    #[cfg(not(any(test, feature = "testing")))]
    f()
}

/// The allocations calls into wgpu made on this thread so far (tests,
/// with the counting allocator): a frame's commit, less what these grew by
/// over it, is what the renderer and the compositor allocated themselves.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
#[must_use]
pub fn wgpu_allocations() -> u64 {
    FOREIGN.with(std::cell::Cell::get)
}

/// How to make a renderer again on a new device, off the thread that
/// draws ([`GpuRenderer::remake`]).
pub(crate) struct Remake {
    instance: wgpu::Instance,
    format: wgpu::TextureFormat,
    options: GpuOptions,
    wake: LostWaker,
}

/// A renderer made on a new device, and the adapter it was made on, for
/// the renderer it replaces to take ([`GpuRenderer::take_made`]).
pub(crate) struct Remade {
    gpu: GpuRenderer,
    adapter: wgpu::Adapter,
}

impl Remake {
    /// Make it: an adapter, its device, every pipeline and the adapter's
    /// self-test ([`GpuRenderer::test_adapter`]), so that its first frame
    /// on the render thread costs what any frame costs. Blocks.
    ///
    /// # Errors
    ///
    /// When no adapter or device answers yet (the GPU is still resetting).
    pub(crate) fn make(self) -> Result<Remade, GpuError> {
        let adapter = pollster::block_on(self.instance.request_adapter(&adapter_options(None)))
            .map_err(|e| GpuError(format!("adapter: {e}")))?;
        let gpu = GpuRenderer::with_adapter(&self.instance, &adapter, self.format, self.options, self.wake)?;
        Ok(Remade { gpu, adapter })
    }
}

/// Why the GPU renderer could not start.
#[derive(Debug)]
pub struct GpuError(pub(crate) String);

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GpuError {}

/// How a renderer is made: what tests vary.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct GpuOptions {
    /// Use dual-source blending where the adapter has it (subpixel text);
    /// off, every primitive blends by its alpha and text is grey.
    pub dual_source: bool,
    /// An atlas page's side, in pixels (at most the adapter's texture size).
    pub atlas_side: u32,
    /// The most pages an atlas holds before it evicts one.
    pub max_pages: u32,
    pub(crate) fragment_probe: bool,
}

impl GpuOptions {
    gui_api!(
        /// Set [`dual_source`](Self::dual_source).
        dual_source: bool => [const],
        /// Set [`atlas_side`](Self::atlas_side).
        atlas_side: u32 => [const],
        /// Set [`max_pages`](Self::max_pages).
        max_pages: u32 => [const],
    );
}

impl Default for GpuOptions {
    fn default() -> Self {
        Self {
            dual_source: true,
            atlas_side: 1024,
            max_pages: 8,
            fragment_probe: false,
        }
    }
}

/// A window's surface and the frame being drawn into it.
///
/// A frame texture is presented only when the frame copied the canvas onto
/// it ([`Window::blitted`]): when its damage was not empty, an overlay came
/// or went, or the display does not show the canvas ([`Window::stale`]).
/// The render thread can take a texture at the start of a frame for pacing.
/// Metal releases an unused drawable when that frame ends. Other backends
/// keep it until a frame changes the pixels, because Vulkan's discard leaves
/// the swapchain image acquired.
struct Window {
    surface: Surface,
    config: wgpu::SurfaceConfiguration,
    frame: Option<Frame>,
    #[cfg(target_os = "macos")]
    resize_sync: Option<Arc<crate::compositor::resize::Sync>>,
    /// Whether an unused drawable may be kept across frames.
    keep_unused_frame: bool,
    /// The canvas was copied onto this frame's texture.
    blitted: bool,
    /// Presentation hint only. A new drawable still needs complete pixels.
    damage_hint: Vec<wgpu::Rect<u32>>,
    /// What the display shows is not the canvas as last presented: the
    /// surface was configured (made, resized, made again for a new device,
    /// out of date) or shown again after it was hidden. The next frame
    /// presents the canvas, damage or not.
    stale: bool,
    /// The last ask for a texture said the window cannot be shown.
    occluded: bool,
    /// Frames presented since the renderer was made.
    presents: u64,
    /// Asks for a texture that gave none.
    misses: SurfaceMisses,
    /// Metal's reports of when each frame reached the screen (D488).
    #[cfg(target_os = "macos")]
    presented: Option<(
        gui_display::presented::PresentedSink,
        gui_display::presented::PresentedFeed,
    )>,
    /// The last present's tag, when its presented time will be reported.
    presented_tag: Option<u64>,
}

/// Where a window's frames go.
enum Surface {
    /// The OS's, and the window it was made for: a surface lost is made
    /// again from it.
    #[cfg(target_arch = "wasm32")]
    Browser {
        surface: wgpu::Surface<'static>,
        canvas: web_sys::HtmlCanvasElement,
    },
    Os {
        surface: wgpu::Surface<'static>,
        window: Arc<winit::window::Window>,
    },
    /// AppKit allows making a Metal surface only on main.
    #[cfg(target_os = "macos")]
    Making {
        window: Arc<winit::window::Window>,
        requested: bool,
    },
    /// A display with no OS behind it (tests).
    #[cfg(any(test, feature = "testing"))]
    Virtual(Virtual),
}

/// Asks for a surface texture that gave none, by the surface's reason.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SurfaceMisses {
    /// Configured otherwise than the window is by then.
    pub outdated: u64,
    /// The OS let go of the surface.
    pub lost: u64,
    /// The window cannot be shown (minimized, covered).
    pub occluded: u64,
    /// No texture came free in time.
    pub timeout: u64,
    /// The ask was refused as invalid.
    pub invalid: u64,
}

/// What taking a surface's next texture gave.
enum Taken {
    Frame(Frame),
    /// Configured otherwise than the window now is: configure it again.
    Outdated,
    /// Gone (the OS let go of it): make it again.
    Lost,
    /// The window cannot be shown (minimized, covered): none until it can.
    Occluded,
    /// None now (a timeout).
    None,
}

/// A display with no OS behind it, for tests: a window of a size, the
/// textures it hands out, the faults it is told to give, and what was done
/// to it.
#[cfg(any(test, feature = "testing"))]
#[derive(Default)]
pub(crate) struct Virtual {
    /// The window's size, as the OS has it.
    pub window: (u32, u32),
    /// As Vulkan on X11 and Win32: a texture only while configured to the
    /// window's size, else out of date.
    pub strict: bool,
    /// What the next takes give before a texture, one each.
    pub faults: std::collections::VecDeque<Fault>,
    /// How long a configure takes, and an ask for a texture.
    pub configure_takes: std::time::Duration,
    pub acquire_takes: std::time::Duration,
    pub configures: u32,
    /// Times it was made again after it was lost.
    pub remade: u32,
    /// The size of each frame presented.
    pub presented: Vec<(u32, u32)>,
    /// The last frame presented, to read back.
    pub shown: Option<wgpu::Texture>,
    #[cfg(feature = "testing")]
    script: Option<crate::testing::VirtualDisplay>,
    #[cfg(feature = "testing")]
    fallback: bool,
}

/// A fault a [`Virtual`] display gives instead of a texture.
#[cfg(any(test, feature = "testing"))]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Fault {
    Outdated,
    Lost,
    Timeout,
    Occluded,
}

/// A frame texture taken from a [`Surface`].
enum Frame {
    Os {
        texture: wgpu::SurfaceTexture,
        #[cfg(target_os = "macos")]
        in_transaction: bool,
    },
    #[cfg(any(test, feature = "testing"))]
    Virtual(wgpu::Texture),
}

impl Frame {
    fn texture(&self) -> &wgpu::Texture {
        match self {
            Self::Os { texture, .. } => &texture.texture,
            #[cfg(any(test, feature = "testing"))]
            Self::Virtual(t) => t,
        }
    }
}

impl Drop for Window {
    /// A texture taken from the surface and not presented goes before the
    /// surface: wgpu panics when a surface is destroyed while one of its
    /// textures is held, and fields drop in declaration order, the surface
    /// first. The renderer ends this way when its thread ends with a frame
    /// in flight. The render thread declines its rendezvous before this
    /// drop so a drawable already handed to main goes first too.
    fn drop(&mut self) {
        self.frame = None;
    }
}

impl Window {
    /// Configure the surface as `config` says: a texture held is dropped
    /// first, and the display shows nothing of the canvas until the next
    /// present.
    fn configure(&mut self, device: &wgpu::Device) {
        self.frame = None;
        self.blitted = false;
        self.stale = true;
        match &mut self.surface {
            #[cfg(target_arch = "wasm32")]
            Surface::Browser { surface, .. } => surface.configure(device, &self.config),
            Surface::Os { surface, .. } => surface.configure(device, &self.config),
            #[cfg(target_os = "macos")]
            Surface::Making { .. } => {}
            #[cfg(any(test, feature = "testing"))]
            Surface::Virtual(v) => {
                std::thread::sleep(v.configure_takes);
                v.configures = v.configures.saturating_add(1);
            }
        }
    }

    /// The surface's size, as configured.
    fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Configure it to `size` physical pixels, when it is not already.
    fn resize(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        let size = (size.0.max(1), size.1.max(1));
        if self.size() != size {
            self.config.width = size.0;
            self.config.height = size.1;
            self.configure(device);
        }
    }

    /// Ask the surface for its next texture once, and how long that took.
    fn try_take(&mut self, device: &wgpu::Device) -> (Taken, std::time::Duration) {
        let asked = web_time::Instant::now();
        #[cfg(target_os = "macos")]
        let stamp = self.resize_sync.as_ref().map(|sync| sync.acquisition_stamp());
        let taken = match &mut self.surface {
            #[cfg(target_arch = "wasm32")]
            Surface::Browser { surface, .. } => take_surface(surface, &mut self.misses),
            Surface::Os { surface, .. } => {
                #[cfg(target_os = "macos")]
                let transaction = || {
                    stamp
                        .zip(self.resize_sync.as_ref())
                        .is_some_and(|(before, sync)| sync.transaction_acquire(before))
                };
                take_surface(
                    surface,
                    &mut self.misses,
                    #[cfg(target_os = "macos")]
                    transaction,
                )
            }
            #[cfg(target_os = "macos")]
            Surface::Making { .. } => Taken::None,
            #[cfg(any(test, feature = "testing"))]
            Surface::Virtual(v) => {
                std::thread::sleep(v.acquire_takes);
                let fault = v.faults.pop_front();
                match fault {
                    Some(Fault::Outdated) => Taken::Outdated,
                    Some(Fault::Lost) => Taken::Lost,
                    Some(Fault::Timeout) => Taken::None,
                    Some(Fault::Occluded) => Taken::Occluded,
                    None if v.strict && v.window_size() != (self.config.width, self.config.height) => Taken::Outdated,
                    None => Taken::Frame(Frame::Virtual(device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("gui virtual surface"),
                        size: wgpu::Extent3d {
                            width: self.config.width,
                            height: self.config.height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: self.config.format,
                        usage: self.config.usage,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    }))),
                }
            }
        };
        #[cfg(not(any(test, feature = "testing")))]
        let _ = device;
        (taken, asked.elapsed())
    }

    /// The surface's next texture, waiting for one if none is free, and how
    /// long the ask that gave it waited (not what recovering took first):
    /// an out-of-date surface is configured again, a lost one made again.
    fn take(&mut self, device: &wgpu::Device) -> Option<(Frame, std::time::Duration)> {
        let mut recovered = false;
        loop {
            match self.try_take(device) {
                (Taken::Frame(f), waited) => {
                    self.occluded = false;
                    return Some((f, waited));
                }
                (Taken::Occluded, _) => {
                    self.occluded = true;
                    return None;
                }
                (Taken::Outdated, _) if !recovered => self.configure(device),
                (Taken::Lost, _) if !recovered => {
                    if !self.remake() {
                        return None;
                    }
                    self.configure(device);
                }
                _ => return None,
            }
            recovered = true;
        }
    }

    /// Make the surface again for its window, after the OS let go of it;
    /// whether it was.
    fn remake(&mut self) -> bool {
        match &mut self.surface {
            #[cfg(target_arch = "wasm32")]
            Surface::Browser { surface, canvas } => {
                self.frame = None;
                if let Ok(fresh) = instance().create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone())) {
                    *surface = fresh;
                    true
                } else {
                    false
                }
            }
            #[cfg(target_os = "macos")]
            Surface::Os { window, .. } => {
                self.frame = None;
                self.surface = Surface::Making {
                    window: Arc::clone(window),
                    requested: false,
                };
                false
            }
            #[cfg(target_os = "macos")]
            Surface::Making { .. } => false,
            #[cfg(not(target_os = "macos"))]
            Surface::Os { surface, window } => match instance().create_surface(Arc::clone(window)) {
                Ok(fresh) => {
                    self.frame = None;
                    *surface = fresh;
                    true
                }
                Err(e) => {
                    eprintln!("the window's surface was lost and cannot be made again: {e}");
                    false
                }
            },
            #[cfg(any(test, feature = "testing"))]
            Surface::Virtual(v) => {
                v.remade = v.remade.saturating_add(1);
                true
            }
        }
    }

    /// Present the frame held, when the canvas was copied onto it.
    fn present(&mut self, queue: &wgpu::Queue) {
        self.present_to(queue, None);
    }

    fn present_to(
        &mut self,
        queue: &wgpu::Queue,
        waiting: Option<(&crate::compositor::resize::Sync, crate::compositor::resize::Request)>,
    ) {
        if !self.blitted {
            if !self.keep_unused_frame {
                self.frame = None;
            }
            return;
        }
        let Some(frame) = self.frame.take() else { return };
        self.blitted = false;
        let texture = frame.texture();
        if (texture.width(), texture.height()) != self.size()
            || waiting.is_some_and(|(sync, request)| !sync.surface_available(Some(request)))
        {
            self.stale = true;
            return;
        }
        self.stale = false;
        self.presents = self.presents.saturating_add(1);
        self.presented_tag = None;
        match frame {
            Frame::Os {
                texture: t,
                #[cfg(target_os = "macos")]
                in_transaction,
            } => {
                #[cfg(target_os = "macos")]
                {
                    let tag = self.presents;
                    self.presented_tag = self
                        .presented
                        .as_ref()
                        .is_some_and(|(sink, _)| gui_display::presented::on_presented(&t, tag, sink))
                        .then_some(tag);
                    let t = if let Some((sync, request)) = waiting {
                        let mut drawn = Some(crate::compositor::resize::Drawn::Metal(t, queue.clone()));
                        if sync.publish(request, &mut drawn) {
                            return;
                        }
                        if !sync.surface_available(Some(request)) {
                            self.stale = true;
                            self.presents = self.presents.saturating_sub(1);
                            return;
                        }
                        let Some(crate::compositor::resize::Drawn::Metal(texture, _)) = drawn else {
                            return;
                        };
                        texture
                    } else {
                        t
                    };
                    crate::compositor::resize::present_metal(in_transaction, || {
                        queue.present_with_damage(t, &self.damage_hint)
                    });
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let size = (t.texture.width(), t.texture.height());
                    queue.present_with_damage(t, &self.damage_hint);
                    if let Some((sync, request)) = waiting {
                        sync.publish(request, &mut Some(crate::compositor::resize::Drawn::Presented(size)));
                    }
                }
            }
            #[cfg(any(test, feature = "testing"))]
            Frame::Virtual(t) => {
                if let Surface::Virtual(v) = &mut self.surface {
                    v.presented.push((t.width(), t.height()));
                    #[cfg(feature = "testing")]
                    v.present_scripted(&t, waiting);
                    v.shown = Some(t);
                }
            }
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl Virtual {
    fn window_size(&self) -> (u32, u32) {
        #[cfg(feature = "testing")]
        if let Some(script) = &self.script {
            return script.window_size();
        }
        self.window
    }

    #[cfg(feature = "testing")]
    fn present_scripted(
        &mut self,
        texture: &wgpu::Texture,
        waiting: Option<(&crate::compositor::resize::Sync, crate::compositor::resize::Request)>,
    ) {
        let Some(script) = &self.script else { return };
        let drawable = script.drawable(texture.clone(), std::mem::take(&mut self.fallback));
        if let Some((sync, request)) =
            waiting.filter(|_| script.variant() != crate::testing::ResizeVariant::RenderPresents)
        {
            let mut frame = Some(crate::compositor::resize::Drawn::Virtual(drawable));
            if !sync.publish(request, &mut frame)
                && let Some(crate::compositor::resize::Drawn::Virtual(drawable)) = frame
            {
                drawable.present(false);
            }
        } else {
            drawable.present(false);
        }
    }
}

impl GpuRenderer {
    #[cfg(test)]
    pub(crate) fn adapter_tested(&self) -> bool {
        self.banded_ok.is_some()
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn track_resize(&mut self, sync: Option<Arc<crate::compositor::resize::Sync>>) {
        if let Some(window) = &mut self.window {
            window.resize_sync = sync;
        }
    }

    pub(crate) fn prepare_resize(&mut self, size: (u32, u32)) {
        if let Some(window) = &mut self.window
            && !window.keep_unused_frame
        {
            window.frame = None;
            window.blitted = false;
        }
        self.resize(size);
        self.expose();
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn needs_native_surface(&self) -> bool {
        matches!(self.window.as_ref().map(|w| &w.surface), Some(Surface::Making { .. }))
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn request_native_surface(&mut self) -> bool {
        if let Some(Surface::Making { requested, .. }) = self.window.as_mut().map(|w| &mut w.surface) {
            !std::mem::replace(requested, true)
        } else {
            false
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn make_native_surface(window: Arc<winit::window::Window>) -> Result<wgpu::Surface<'static>, GpuError> {
        instance()
            .create_surface(window)
            .map_err(|e| GpuError(format!("surface: {e}")))
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn install_native_surface(&mut self, surface: wgpu::Surface<'static>) -> bool {
        let lost = self.lost();
        let Some(w) = &mut self.window else { return false };
        let Surface::Making { window, .. } = &w.surface else {
            return false;
        };
        w.surface = Surface::Os {
            surface,
            window: Arc::clone(window),
        };
        if !lost {
            w.configure(&self.device);
        }
        true
    }

    /// Copy the last valid canvas at 1:1 into the resized surface without
    /// rendering a superseded scene into the retained canvas.
    pub(crate) fn blit_resize_fallback(&mut self) {
        if self.canvas.is_some() && self.owes_present() {
            self.blit();
        }
    }

    /// Finish the attempt and return its draw counters for the present ledger.
    pub(crate) fn finish_draw(
        &mut self,
        resize: Option<(crate::compositor::resize::Request, &crate::compositor::resize::Sync)>,
    ) -> Drawn {
        if let Some((request, sync)) = resize {
            self.finish_resize_frame(sync, request);
        } else {
            self.end_frame();
        }
        self.drawn()
    }

    /// Submit the surface present to the platform rendezvous if one is
    /// waiting for this frame, then recycle per-frame renderer resources.
    fn finish_resize_frame(
        &mut self,
        sync: &crate::compositor::resize::Sync,
        request: crate::compositor::resize::Request,
    ) {
        let gone = self.overlaid.1 && !self.overlaid.0;
        if gone {
            if self.canvas.is_some() && self.window.as_ref().is_some_and(|w| !w.blitted) {
                self.blit();
            }
            self.overlaid.1 = false;
        }
        if let Some(window) = &mut self.window {
            window.present_to(&self.queue, Some((sync, request)));
        }
        self.end_frame();
    }

    #[cfg(feature = "testing")]
    pub(crate) fn mark_resize_fallback(&mut self, fallback: bool) {
        if let Some(Surface::Virtual(surface)) = self.window.as_mut().map(|window| &mut window.surface) {
            surface.fallback = fallback;
        }
    }

    #[cfg(feature = "testing")]
    pub(crate) fn bypass_resize_hold(&self) -> bool {
        match self.window.as_ref().map(|window| &window.surface) {
            Some(Surface::Virtual(surface)) => surface
                .script
                .as_ref()
                .is_some_and(|script| script.variant() == crate::testing::ResizeVariant::NoHold),
            _ => false,
        }
    }
}

/// The frame as drawn, kept across frames: only damage is drawn into it.
struct Canvas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// What reads it onto the surface.
    blit: wgpu::BindGroup,
    size: (u32, u32),
    /// The background it was cleared to; another redraws it whole.
    background: Option<[u8; 4]>,
}

/// Which atlas a raster went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Mono,
    Color,
}

#[derive(Clone, Copy, Debug)]
struct Placed {
    page: Page,
    slot: Slot,
    width: u32,
    height: u32,
    left: i32,
    top: i32,
}

/// A glyph as the atlas holds it: its key, the coverage it was drawn in,
/// and, for a colour glyph that paints with the text's colour, that colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GlyphSlot {
    key: GlyphKey,
    coverage: Coverage,
    foreground: Option<[u8; 4]>,
}

/// An icon as the coverage atlas holds it: tinted when drawn, so its colour
/// is not part of it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct IconKey {
    icon: Icon,
    size: u32,
    stroke: u32,
}

/// A texture an instance reads beside the atlases, with the bind group
/// that holds it, made once with it.
struct Texture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    size: (u32, u32),
}

impl Texture {
    fn bytes(&self) -> usize {
        usize::try_from(
            u64::from(self.size.0)
                .saturating_mul(u64::from(self.size.1))
                .saturating_mul(4),
        )
        .unwrap_or(0)
    }
}

/// An image on the GPU; holds the image so its address names no other.
struct ImageTexture {
    _source: ImageSource,
    texture: Texture,
}

/// The texture a quad reads beside the atlases.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Extra {
    None,
    Image(usize),
    /// An effect's layer.
    Layer(u32),
    /// A chunk's text-through mask.
    Mask(ChunkId, u32),
    /// A scratch texture what lies below was read into (`read.rs`).
    Read(u8),
}

/// A run of instances of one pipeline.
#[derive(Clone, Debug, PartialEq)]
enum Op {
    /// Quads: instances are positions in the index buffer.
    Quads {
        extra: Extra,
        instances: std::ops::Range<u32>,
    },
    Path(std::ops::Range<u32>),
    Slug(std::ops::Range<u32>),
    /// An opaque rectangle covering the part it is drawn in, written
    /// without blending: the quad instance.
    Fill(u32),
    /// A data chunk's draws (ADR-0018), by their place in this frame's.
    Data(u32),
    /// What lies below read back, by its place in this frame's reads
    /// (`read.rs`): the pass ends and begins again around it.
    Read(u32),
    /// An isolated layer whose backdrop reads the current target.
    BackdropLayer(u32),
}

/// An icon rasterized into a coverage page: the page and the path
/// instances that draw it.
struct MaskDraw {
    page: u32,
    instances: std::ops::Range<u32>,
}

/// Every pipeline, built when the renderer is made (ADR-0016).
struct Pipelines {
    quad: wgpu::RenderPipeline,
    /// Opaque rectangles over a whole part, not blended ([`Op::Fill`]).
    fill: wgpu::RenderPipeline,
    path: wgpu::RenderPipeline,
    /// Paths into an R8 coverage page (icons).
    mask: wgpu::RenderPipeline,
    slug_banded: wgpu::RenderPipeline,
    slug_full: wgpu::RenderPipeline,
    /// The canvas onto the surface.
    blit: wgpu::RenderPipeline,
    /// What lies below, scaled down and blurred (`read.rs`).
    read: wgpu::RenderPipeline,
    compute: ComputePipelines,
}

struct Layouts {
    quad: wgpu::BindGroupLayout,
    extra: wgpu::BindGroupLayout,
    path: wgpu::BindGroupLayout,
    compute: wgpu::BindGroupLayout,
    slug: wgpu::BindGroupLayout,
    blit: wgpu::BindGroupLayout,
    read: wgpu::BindGroupLayout,
}

/// A bind group and the generations of what it holds.
struct Cached {
    key: Vec<u64>,
    group: wgpu::BindGroup,
}

#[derive(Default)]
struct BindGroups {
    quad: Option<Cached>,
    path: Option<Cached>,
    compute: Option<Cached>,
    slug: Option<Cached>,
}

/// Ids handed out and given back (a chunk's state slot).
#[derive(Default)]
struct Ids {
    free: Vec<u32>,
    /// One past the highest handed out; 0 is the root's.
    next: u32,
}

impl Ids {
    fn take(&mut self) -> u32 {
        self.free.pop().unwrap_or_else(|| {
            self.next = self.next.max(1).saturating_add(1);
            self.next.saturating_sub(1)
        })
    }

    fn give(&mut self, id: u32) {
        if id != 0 {
            self.free.push(id);
        }
    }

    fn len(&self) -> u32 {
        self.next.max(1)
    }
}

/// What a device's lost callback runs: whoever must hear of the loss
/// at once, as it comes (on a thread of the driver's).
type LostWaker = Arc<std::sync::Mutex<Option<Box<dyn Fn() + Send>>>>;

/// The GPU renderer, for a window or headless.
pub struct GpuRenderer {
    /// What it was made from, to make it again when its device is lost
    /// (ADR-0015's invariant 7).
    instance: wgpu::Instance,
    options: GpuOptions,
    /// Set by the device's lost callback (a driver reset, a GPU removed).
    lost: Arc<std::sync::atomic::AtomicBool>,
    /// What the lost callback runs after setting `lost` ([`Self::wake_on_lost`]),
    /// kept across [`Self::rebuild`].
    wake: LostWaker,
    #[cfg(all(test, target_os = "macos"))]
    used_tile: bool,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    /// The longest side of a texture a layer or its blur is drawn into: the
    /// device's own limit (a test sets it low).
    layer_limit: u32,
    /// Dual-source blending is on: subpixel text can be drawn.
    dual_source: bool,
    pipelines: Pipelines,
    layouts: Layouts,
    sampler: wgpu::Sampler,
    /// A transparent pixel, for draws that read no extra texture.
    blank: Texture,
    window: Option<Window>,
    canvas: Option<Canvas>,
    mono: Atlas,
    color: Atlas,
    glyphs: crate::hash::Map<GlyphSlot, Option<Placed>>,
    /// Which colour glyphs take the text's colour (keyed by it).
    foreground: crate::hash::Map<GlyphKey, bool>,
    /// The gamma table glyph coverage is corrected by, and what it was made from.
    gamma_texture: wgpu::Texture,
    gamma_view: wgpu::TextureView,
    gamma: GammaParams,
    /// Text is thickened as macOS thickens it (curve text keys on size then).
    darkened: bool,
    /// The stripe order subpixel text is drawn in, when it is.
    lcd: Option<Subpixel>,
    /// The text settings' generation the glyphs and table were made at.
    text_generation: Option<u64>,
    icons: Map<IconKey, Option<Placed>>,
    /// Icons rasterized and not yet drawn into their page.
    masks: Vec<MaskDraw>,
    images: FrameCache<usize, Option<ImageTexture>>,
    /// Time spent waiting for the surface's next texture, since last asked.
    waited: std::time::Duration,
    /// The chunks' records and, one word an instance, where each starts.
    records: Words,
    index: Words,
    /// The property tables (`props` in `shaders.wgsl`) on the GPU, and as
    /// the CPU keeps them.
    props: Table,
    tables: frame::Tables,
    /// The last frame's plan, which the next one brings up to date.
    planned: Option<frame::Plan>,
    /// Each frame planned from what changed is compared with one planned
    /// whole (`GUI_COLD_CHECK`).
    cold_plan: bool,
    /// The images kept chunks show, and how many show each.
    image_refs: crate::hash::Map<usize, u32>,
    /// Chunks drawn for this frame only (an overlay's).
    transient_ids: Vec<ChunkId>,
    /// This frame went over the whole scene: what it did not hold leaves.
    swept: bool,
    /// Each chunk kept on the GPU, by id.
    kept: crate::hash::Map<ChunkId, Kept>,
    /// State slots, one a chunk.
    slots: Ids,
    /// Bumped at each encoding: a chunk's encoding has its own.
    epoch: u64,
    /// Records, instances and state slots of this frame only, given back
    /// when it ends.
    transient: Vec<words::Span>,
    transient_index: Vec<words::Span>,
    transient_slots: Vec<u32>,
    /// Text-through masks to draw before what reads them.
    pending_masks: Vec<MaskJob>,
    /// What each part of the canvas shows, by its entry's key (the damage of
    /// the next frame is what differs).
    shown: crate::hash::Map<u64, marks::Mark>,
    /// Layers kept with what they hold, and the effects the last frame
    /// drew in a layer (a layer of any other is spare).
    layers: crate::hash::Map<u32, CachedLayer>,
    layered: crate::hash::Set<u32>,
    /// Layer textures no effect holds, for the next layer of their size.
    spare_layers: Vec<SpareLayer>,
    /// The layers the last plan drew, as stages, by effect: what hit
    /// testing reads ([`Self::shown_stages`]), made again only when they
    /// change; `stage_work` is where they are made.
    shown_stages: std::sync::Arc<[crate::scene::LayerStage]>,
    stage_work: Vec<crate::scene::LayerStage>,
    /// Whether an effect's primitives overlap, by what they were.
    overlaps: crate::hash::Map<u32, (u64, bool)>,
    /// This frame's tables for paths and curve text, and its reads.
    fr: FrameData,
    /// Where reads of what lies below land (`read.rs`).
    reads: read::Reads,
    /// Kept chunks that blur a backdrop: canvas damage then grows around them.
    blurring: usize,
    /// The scene's clips as the shaders walk them, kept across frames.
    clip_tree: clips::ClipTree,
    /// The canvas's clip tree while a capture draws with its own.
    parked_tree: Option<clips::ClipTree>,
    pclips: Scratch,
    stops: Scratch,
    slug_instances: Scratch,
    globals: Scratch,
    /// The globals as last written.
    globals_shown: Vec<u8>,
    /// What a frame is planned, passed and uploaded in, kept for its room.
    work: frame::FrameWork,
    /// Boxes drawn as paths (under a turn), by their geometry, and the
    /// frame each was last drawn in.
    shape_paths: crate::hash::Map<frame::ShapeKey, (Path, u64)>,
    /// Bytes between two passes' globals (the adapter's uniform alignment).
    uniform_stride: u64,
    /// Data chunks (ADR-0018): their kinds, GPU state and data.
    data: crate::chunk::runtime::Runtime,
    /// Canvases' tiles and re-anchored paths (ADR-0017).
    world: world::WorldTiles,
    paths: Paths,
    slugs: Slugs,
    /// Whether banded curve text matched the full scan on this adapter
    /// (asked once, at first use).
    banded_ok: Option<bool>,
    bind_groups: BindGroups,
    /// Bind groups made since the renderer was: none in a steady frame.
    bind_groups_made: u64,
    /// Layer and mask textures made since the renderer was (tests).
    #[cfg(test)]
    layer_textures_made: u64,
    /// Glyphs and icons rasterized since the renderer was made.
    rasters: u64,
    /// What the last frame did.
    drawn: Drawn,
    pub(crate) observed_damage: Option<Vec<[i32; 4]>>,
    /// An overlay was drawn over this frame, and over the last.
    overlaid: (bool, bool),
    /// The content generation of the overlay last drawn over the window
    /// ([`Self::overlay_as_of`]).
    overlay_shown: Option<u64>,
    frame: u64,
}

impl GpuRenderer {
    /// Wait for chunks' reads and send what came back; whether any are
    /// still out (the chunk tests).
    #[cfg(test)]
    pub(crate) fn wait_reads(&mut self) -> bool {
        self.data.deliver_reads(&self.device, true)
    }

    /// The device, queue and data-chunk runtime, for the chunk tests.
    #[cfg(test)]
    pub(crate) fn chunk_probe(&self) -> (&wgpu::Device, &wgpu::Queue, &crate::chunk::runtime::Runtime) {
        (&self.device, &self.queue, &self.data)
    }

    /// A renderer drawing into `window`.
    ///
    /// # Errors
    ///
    /// When no adapter or device answers, the adapter cannot run compute,
    /// or the surface cannot be made.
    pub fn for_window(window: Arc<winit::window::Window>) -> Result<Self, GpuError> {
        let instance = instance();
        let size = window.inner_size();
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(|e| GpuError(format!("surface: {e}")))?;
        let adapter = pollster::block_on(instance.request_adapter(&adapter_options(Some(&surface))))
            .map_err(|e| GpuError(format!("adapter: {e}")))?;
        pollster::block_on(Self::attach(&instance, &adapter, Surface::Os { surface, window }, size))
    }

    /// Bind a browser canvas to the same render pipelines as a native window.
    #[cfg(target_arch = "wasm32")]
    pub async fn for_canvas(canvas: web_sys::HtmlCanvasElement) -> Result<Self, GpuError> {
        let instance = instance();
        let size = winit::dpi::PhysicalSize::new(canvas.width(), canvas.height());
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| GpuError(format!("canvas: {e}")))?;
        let adapter = instance
            .request_adapter(&adapter_options(Some(&surface)))
            .await
            .map_err(|e| GpuError(format!("adapter: {e}")))?;
        Self::attach(&instance, &adapter, Surface::Browser { surface, canvas }, size).await
    }

    async fn attach(
        instance: &wgpu::Instance,
        adapter: &wgpu::Adapter,
        target: Surface,
        size: winit::dpi::PhysicalSize<u32>,
    ) -> Result<Self, GpuError> {
        let surface = match &target {
            #[cfg(target_arch = "wasm32")]
            Surface::Browser { surface, .. } => surface,
            Surface::Os { surface, .. } => surface,
            #[cfg(any(target_os = "macos", test, feature = "testing"))]
            _ => return Err(GpuError("missing surface".to_owned())),
        };
        let caps = surface.get_capabilities(adapter);
        // Blending happens in the sRGB-encoded values, as browsers blend:
        // never an sRGB view, which would blend in linear light.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm))
            .ok_or_else(|| GpuError("no 8-bit unorm surface format".to_owned()))?;
        let mut renderer =
            Self::with_adapter_async(instance, adapter, format, GpuOptions::default(), LostWaker::default()).await?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: FRAME_LATENCY,
            alpha_mode: caps
                .alpha_modes
                .iter()
                .copied()
                .find(|m| *m == wgpu::CompositeAlphaMode::Opaque)
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        let mut window = Window {
            surface: target,
            config,
            frame: None,
            #[cfg(target_os = "macos")]
            resize_sync: None,
            keep_unused_frame: !cfg!(target_arch = "wasm32") && adapter.get_info().backend != wgpu::Backend::Metal,
            blitted: false,
            damage_hint: Vec::new(),
            stale: true,
            occluded: false,
            presents: 0,
            misses: SurfaceMisses::default(),
            #[cfg(target_os = "macos")]
            presented: Some(gui_display::presented::presented_channel()),
            presented_tag: None,
        };
        window.configure(&renderer.device);
        renderer.window = Some(window);
        Ok(renderer)
    }

    /// A headless renderer with a window whose display has no OS behind it
    /// (tests): its frames are presented as a window's are.
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn with_virtual_window(size: (u32, u32)) -> Result<Self, GpuError> {
        let mut renderer = Self::headless()?;
        let mut window = Window {
            surface: Surface::Virtual(Virtual {
                window: size,
                ..Virtual::default()
            }),
            #[cfg(target_os = "macos")]
            resize_sync: None,
            config: wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                format: renderer.format,
                width: size.0.max(1),
                height: size.1.max(1),
                present_mode: wgpu::PresentMode::AutoVsync,
                desired_maximum_frame_latency: FRAME_LATENCY,
                alpha_mode: wgpu::CompositeAlphaMode::Opaque,
                view_formats: vec![],
                color_space: wgpu::SurfaceColorSpace::Auto,
            },
            frame: None,
            keep_unused_frame: true,
            blitted: false,
            damage_hint: Vec::new(),
            stale: true,
            occluded: false,
            presents: 0,
            misses: SurfaceMisses::default(),
            #[cfg(target_os = "macos")]
            presented: None,
            presented_tag: None,
        };
        window.configure(&renderer.device);
        renderer.window = Some(window);
        Ok(renderer)
    }

    /// Its virtual window's display (tests), to set faults on and read
    /// what was done to it.
    #[cfg(test)]
    pub(crate) fn virtual_display(&mut self) -> &mut Virtual {
        match self.window.as_mut().map(|w| &mut w.surface) {
            Some(Surface::Virtual(v)) => v,
            _ => panic!("no virtual window"),
        }
    }

    /// What its virtual window shows: the last frame presented, read back.
    #[cfg(test)]
    pub(crate) fn read_shown(&mut self) -> Option<Pixels> {
        let t = self.virtual_display().shown.clone()?;
        self.read_back(&t, (t.width(), t.height()))
    }

    #[cfg(feature = "testing")]
    pub(crate) fn bind_virtual_display(&mut self, display: crate::testing::VirtualDisplay) {
        if let Some(Surface::Virtual(surface)) = self.window.as_mut().map(|window| &mut window.surface) {
            surface.strict = true;
            surface.script = Some(display);
        }
    }

    #[cfg(feature = "testing")]
    pub(crate) fn virtual_fault(&mut self, fault: Fault) {
        if let Some(Surface::Virtual(surface)) = self.window.as_mut().map(|window| &mut window.surface) {
            surface.faults.push_back(fault);
        }
    }

    #[cfg(feature = "testing")]
    pub(crate) fn read_virtual_pixels(&mut self, texture: &wgpu::Texture) -> Option<Pixels> {
        self.read_back(texture, (texture.width(), texture.height()))
    }

    /// A renderer with no window: it draws into its canvas, and
    /// `Renderer::capture` reads a scene back.
    ///
    /// # Errors
    ///
    /// When no adapter or device answers, or the adapter cannot run compute.
    pub fn headless() -> Result<Self, GpuError> {
        Self::headless_with(GpuOptions::default())
    }

    /// [`Self::headless`], made as `options` say.
    ///
    /// # Errors
    ///
    /// As [`Self::headless`].
    pub fn headless_with(options: GpuOptions) -> Result<Self, GpuError> {
        let instance = instance();
        let adapter = pollster::block_on(instance.request_adapter(&adapter_options(None)))
            .map_err(|e| GpuError(format!("adapter: {e}")))?;
        Self::with_adapter(
            &instance,
            &adapter,
            wgpu::TextureFormat::Rgba8Unorm,
            options,
            LostWaker::default(),
        )
    }

    /// Whether its device was lost: nothing it holds draws any more, and
    /// [`Self::rebuild`] makes it anew.
    #[must_use]
    pub fn lost(&self) -> bool {
        self.lost.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Run `wake` each time a device of its is lost, as the loss is
    /// reported (on a thread of the driver's), after [`Self::lost`] turns
    /// true: a render thread asleep on its channel is woken to make the
    /// device again (ADR-0015's invariant 7). Kept across [`Self::rebuild`].
    pub fn wake_on_lost(&self, wake: impl Fn() + Send + 'static) {
        *self.wake.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Box::new(wake));
    }

    /// Its device, to lose it from another thread (tests).
    #[cfg(test)]
    pub(crate) fn device(&self) -> wgpu::Device {
        self.device.clone()
    }

    /// Lose the device, as a driver reset would (tests, the devtools).
    pub fn lose(&self) {
        self.device.destroy();
        // The lost callback runs once the queue is drained.
        self.device.poll(wgpu::PollType::wait_indefinitely()).ok();
    }

    /// Make everything on a new device (ADR-0015's invariant 7): the same
    /// instance and, for a window, the same surface, configured again. What
    /// it kept (chunks, atlases, layers, images) is gone; the next frame
    /// encodes and rasterizes all of it again, drawing the canvas whole.
    ///
    /// # Errors
    ///
    /// When no adapter or device answers yet (the GPU is still resetting);
    /// it is left as it was, to try again.
    pub fn rebuild(&mut self) -> Result<(), GpuError> {
        pollster::block_on(self.rebuild_async())
    }
    pub(crate) async fn rebuild_async(&mut self) -> Result<(), GpuError> {
        let compatible = match self.window.as_ref().map(|w| &w.surface) {
            #[cfg(target_arch = "wasm32")]
            Some(Surface::Browser { surface, .. }) => Some(surface),
            Some(Surface::Os { surface, .. }) => Some(surface),
            _ => None,
        };
        let adapter = self
            .instance
            .request_adapter(&adapter_options(compatible))
            .await
            .map_err(|e| GpuError(format!("adapter: {e}")))?;
        let fresh = Self::with_adapter_async(
            &self.instance,
            &adapter,
            self.format,
            self.options,
            Arc::clone(&self.wake),
        )
        .await?;
        self.take_device(fresh);
        Ok(())
    }

    /// What making it on a new device takes, to make it off the thread
    /// that draws ([`Remake::make`]): that blocks for an adapter and builds
    /// every pipeline, hundreds of milliseconds, and the render thread
    /// hands input on meanwhile (ADR-0033, Codex r12 2).
    #[must_use]
    pub(crate) fn remake(&self) -> Remake {
        Remake {
            instance: self.instance.clone(),
            format: self.format,
            options: self.options,
            wake: Arc::clone(&self.wake),
        }
    }

    /// Go on on `fresh`, made by [`Remake::make`]: its window's surface
    /// configured for the new device, its frame count kept. What it kept
    /// is gone, as for [`Self::rebuild`].
    ///
    /// # Errors
    ///
    /// When the new device cannot present to its window's surface; it is
    /// left as it was, to try again.
    ///
    /// The renderer it replaces is handed back, for the caller to let go of
    /// off the thread that draws: freeing a device's every pipeline,
    /// texture and buffer takes milliseconds, and the render thread hands
    /// input on (ADR-0033).
    pub(crate) fn take_made(&mut self, made: Remade) -> Result<Self, GpuError> {
        if let Some(Surface::Os { surface, .. }) = self.window.as_ref().map(|w| &w.surface)
            && !made.adapter.is_surface_supported(surface)
        {
            return Err(GpuError("the new device cannot present to the window".to_owned()));
        }
        Ok(self.take_device(made.gpu))
    }

    /// Run the adapter's self-tests now rather than in its first frame:
    /// whether banded curve text draws as the full scan does (ADR-0017)
    /// reads a frame back, milliseconds of waiting on the GPU. They test
    /// the adapter, not the text, so the OS's text settings serve, and the
    /// UI's are taken in at the first frame.
    fn test_adapter(&mut self) {
        let mut text = Glyphs::for_os();
        self.sync_text(&text);
        self.banded_ok = Some(self.slug_self_test(&mut text));
        self.text_generation = None;
    }

    /// Go on on `fresh`; the renderer it replaces.
    fn take_device(&mut self, mut fresh: Self) -> Self {
        if let Some(mut w) = self.window.take() {
            // A texture of the lost device is never presented.
            w.configure(&fresh.device);
            fresh.window = Some(w);
        }
        fresh.frame = self.frame;
        std::mem::replace(self, fresh)
    }

    fn with_adapter(
        instance: &wgpu::Instance,
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        options: GpuOptions,
        wake: LostWaker,
    ) -> Result<Self, GpuError> {
        pollster::block_on(Self::with_adapter_async(instance, adapter, format, options, wake))
    }

    #[expect(clippy::too_many_lines, reason = "every pipeline and layout, made once")]
    async fn with_adapter_async(
        instance: &wgpu::Instance,
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
        options: GpuOptions,
        wake: LostWaker,
    ) -> Result<Self, GpuError> {
        if !adapter
            .get_downlevel_capabilities()
            .flags
            .contains(contract::REQUIRED_DOWNLEVEL)
        {
            return Err(GpuError(
                "the adapter lacks compute shaders, indirect dispatch or half-float packing".to_owned(),
            ));
        }
        let dual_source = !cfg!(target_arch = "wasm32")
            && options.dual_source
            && adapter.features().contains(wgpu::Features::DUAL_SOURCE_BLENDING);
        let mut optional = wgpu::Features::TIMESTAMP_QUERY;
        if cfg!(target_arch = "aarch64")
            && adapter.get_info().backend == wgpu::Backend::Metal
            && !(cfg!(test) && std::env::var_os("GUI_PORTABLE_GPU").is_some())
        {
            optional |= wgpu::Features::SUBGROUP
                | wgpu::Features::BGRA8UNORM_STORAGE
                | wgpu::Features::MAPPABLE_PRIMARY_BUFFERS
                | wgpu::Features::INDIRECT_FIRST_INSTANCE;
        }
        let limits = adapter.limits();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("gui"),
                // Timestamps time data chunks' passes where the adapter has them (ADR-0018).
                required_features: contract::required_features(dual_source) | (adapter.features() & optional),
                required_limits: limits.clone(),
                ..Default::default()
            })
            .await
            .map_err(|e| GpuError(format!("device: {e}")))?;
        let lost = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let on_lost = Arc::clone(&lost);
        let waker = Arc::clone(&wake);
        device.set_device_lost_callback(move |_, _| {
            on_lost.store(true, std::sync::atomic::Ordering::Release);
            // A thread asleep waiting for work hears of it now, not at
            // its next message.
            if let Some(wake) = waker.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
                wake();
            }
        });
        // The bindings are tables (`contract.rs`): the shaders are checked
        // against the same ones.
        let layouts = Layouts {
            quad: contract::layout(&device, "gui quads", contract::QUADS),
            extra: contract::layout(&device, "gui extra", contract::EXTRA),
            path: contract::layout(&device, "gui paths", contract::PATHS),
            compute: contract::layout(&device, "gui path passes", contract::PASSES),
            slug: contract::layout(&device, "gui curve text", contract::CURVE_TEXT_BINDS),
            blit: contract::layout(&device, "gui canvas", contract::CANVAS),
            read: contract::layout(&device, "gui read", contract::READ_BACK),
        };
        let pipeline_layout = |label: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let quad_layout = pipeline_layout("gui quads", &[Some(&layouts.quad), Some(&layouts.extra)]);
        let path_layout = pipeline_layout("gui paths", &[Some(&layouts.path)]);
        let compute_layout = pipeline_layout("gui path passes", &[Some(&layouts.compute)]);
        let slug_layout = pipeline_layout("gui curve text", &[Some(&layouts.slug)]);
        let blit_layout = pipeline_layout("gui canvas", &[Some(&layouts.blit)]);
        let read_layout = pipeline_layout("gui read", &[Some(&layouts.read)]);
        let module = |label: &str, source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let mut quads = contract::quads(dual_source);
        if options.fragment_probe {
            quads = quads.replace(
                "const TRACE_FRAGMENT: bool = false;",
                "const TRACE_FRAGMENT: bool = true;",
            );
        }
        let quad_module = module("gui quads", quads);
        let path_module = module("gui paths", contract::paths(dual_source));
        let slug_module = module("gui curve text", contract::curve_text(dual_source));
        let blit_module = module("gui canvas", contract::BLIT_WGSL.to_owned());
        let read_module = module("gui read", contract::READ_WGSL.to_owned());
        let compute_module = module("gui path passes", contract::passes());
        let alpha = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        // What each channel keeps of the target is the second output's
        // (ADR-0019): one blend state for every primitive.
        let blend = wgpu::BlendState {
            color: if dual_source {
                wgpu::BlendComponent {
                    dst_factor: wgpu::BlendFactor::OneMinusSrc1,
                    ..alpha
                }
            } else {
                alpha
            },
            alpha,
        };
        let render = |label: &str,
                      layout: &wgpu::PipelineLayout,
                      module: &wgpu::ShaderModule,
                      vs: &str,
                      fs: &str,
                      format: wgpu::TextureFormat,
                      blend: Option<wgpu::BlendState>,
                      topology: wgpu::PrimitiveTopology| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                primitive: wgpu::PrimitiveState {
                    topology,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let strip = wgpu::PrimitiveTopology::TriangleStrip;
        // Coverage onto coverage: the union of an icon's parts.
        let union = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrc,
            operation: wgpu::BlendOperation::Add,
        };
        let pipelines = Pipelines {
            quad: render(
                "gui quads",
                &quad_layout,
                &quad_module,
                "vs_main",
                "fs_main",
                format,
                Some(blend),
                strip,
            ),
            fill: render(
                "gui fills",
                &quad_layout,
                &quad_module,
                "vs_main",
                "fs_fill",
                format,
                None,
                strip,
            ),
            path: render(
                "gui paths",
                &path_layout,
                &path_module,
                "vs_path",
                "fs_path",
                format,
                Some(blend),
                strip,
            ),
            mask: render(
                "gui path coverage",
                &path_layout,
                &path_module,
                "vs_path",
                "fs_mask",
                wgpu::TextureFormat::R8Unorm,
                Some(wgpu::BlendState {
                    color: union,
                    alpha: union,
                }),
                strip,
            ),
            slug_banded: render(
                "gui curve text",
                &slug_layout,
                &slug_module,
                "vs_slug",
                "fs_slug",
                format,
                Some(blend),
                strip,
            ),
            slug_full: render(
                "gui curve text, full scan",
                &slug_layout,
                &slug_module,
                "vs_slug",
                "fs_slug_full",
                format,
                Some(blend),
                strip,
            ),
            blit: render(
                "gui canvas",
                &blit_layout,
                &blit_module,
                "vs_blit",
                "fs_blit",
                format,
                None,
                wgpu::PrimitiveTopology::TriangleList,
            ),
            read: render(
                "gui read",
                &read_layout,
                &read_module,
                "vs_read",
                "fs_read",
                format,
                None,
                wgpu::PrimitiveTopology::TriangleList,
            ),
            compute: ComputePipelines::new(&device, &compute_layout, &compute_module),
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gui linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let blank = texture(
            &device,
            &queue,
            &layouts.extra,
            (1, 1),
            wgpu::TextureFormat::Rgba8Unorm,
            &[&[0, 0, 0, 0]],
        );
        let gamma = GammaParams::linux();
        let gamma_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gui gamma"),
            size: wgpu::Extent3d {
                width: 256,
                height: 8,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let gamma_view = gamma_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let side = options.atlas_side.clamp(64, limits.max_texture_dimension_2d);
        let max_pages = options.max_pages.clamp(1, limits.max_texture_array_layers.min(64));
        let storage_usage = wgpu::BufferUsages::STORAGE;
        let mut gpu = Self {
            instance: instance.clone(),
            options,
            lost,
            wake,
            layer_limit: limits.max_texture_dimension_2d,
            dual_source,
            foreground: crate::hash::Map::default(),
            gamma_texture,
            gamma_view,
            gamma,
            darkened: false,
            lcd: None,
            text_generation: None,
            mono: Atlas::new(
                &device,
                "gui coverage atlas",
                wgpu::TextureFormat::R8Unorm,
                1,
                side,
                max_pages,
            ),
            color: Atlas::new(
                &device,
                "gui colour atlas",
                wgpu::TextureFormat::Rgba8Unorm,
                4,
                side,
                max_pages,
            ),
            records: Words::new(&device, "gui records", 1 << 16),
            index: Words::new(&device, "gui instances", 1 << 12),
            props: Table::new(&device, "gui properties"),
            tables: frame::Tables::default(),
            planned: None,
            cold_plan: crate::app::cold_check_asked(),
            image_refs: crate::hash::Map::default(),
            transient_ids: Vec::new(),
            swept: false,
            kept: crate::hash::Map::default(),
            slots: Ids::default(),
            epoch: 0,
            transient: Vec::new(),
            transient_index: Vec::new(),
            transient_slots: Vec::new(),
            pending_masks: Vec::new(),
            shown: crate::hash::Map::default(),
            layers: crate::hash::Map::default(),
            layered: crate::hash::Set::default(),
            spare_layers: Vec::new(),
            shown_stages: std::sync::Arc::from(Vec::new()),
            stage_work: Vec::new(),
            overlaps: crate::hash::Map::default(),
            fr: FrameData::default(),
            reads: read::Reads::new(&device, format),
            blurring: 0,
            clip_tree: clips::ClipTree::default(),
            parked_tree: None,
            pclips: Scratch::new(&device, "gui clips", storage_usage, 1 << 12),
            stops: Scratch::new(&device, "gui stops", storage_usage, 1 << 12),
            slug_instances: Scratch::new(&device, "gui curve glyphs", storage_usage, 1 << 12),
            globals: Scratch::new(&device, "gui globals", wgpu::BufferUsages::UNIFORM, 256 * 16),
            globals_shown: Vec::new(),
            work: frame::FrameWork::default(),
            shape_paths: crate::hash::Map::default(),
            // A dynamic offset must be a multiple of the alignment, so the
            // stride is the block rounded up to it, not the larger of the two.
            uniform_stride: GLOBALS
                .checked_next_multiple_of(u64::from(limits.min_uniform_buffer_offset_alignment.max(1)))
                .unwrap_or(256),
            data: crate::chunk::runtime::Runtime::new(
                &device,
                &queue,
                format,
                limits.min_uniform_buffer_offset_alignment,
            ),
            world: world::WorldTiles::default(),
            paths: Paths::new(&device),
            slugs: Slugs::new(&device),
            banded_ok: None,
            bind_groups: BindGroups::default(),
            bind_groups_made: 1,
            #[cfg(test)]
            layer_textures_made: 0,
            rasters: 0,
            drawn: Drawn::default(),
            observed_damage: None,
            overlaid: (false, false),
            overlay_shown: None,
            #[cfg(all(test, target_os = "macos"))]
            used_tile: false,
            device,
            queue,
            format,
            pipelines,
            layouts,
            sampler,
            blank,
            window: None,
            canvas: None,
            glyphs: crate::hash::Map::default(),
            icons: Map::default(),
            masks: Vec::new(),
            images: FrameCache::default(),
            waited: std::time::Duration::ZERO,
            frame: 1,
        };
        #[cfg(not(target_arch = "wasm32"))]
        gpu.test_adapter();
        #[cfg(target_arch = "wasm32")]
        {
            gpu.banded_ok = Some(false);
        }
        Ok(gpu)
    }

    /// The window is `size` physical pixels now: its surface is configured
    /// to it at once, as Vulkan on X11 and Win32 requires (a swapchain the
    /// window's size, or none). Until the UI commits a frame laid out at
    /// the new size and scale, the last one is shown at its own size, in
    /// the corner, the rest the root's background (the blit's pass):
    /// never stretched, never a scene drawn at one scale into another.
    pub fn resize(&mut self, size: (u32, u32)) {
        if let Some(w) = self.window.as_mut() {
            w.resize(&self.device, size);
        }
    }

    /// Paint the overlay `scene`, whose content is `generation` (a new
    /// one each time what it shows changes), over the window's frame: drawn
    /// again only when its content changed or the frame presents anyway.
    pub fn overlay_as_of(&mut self, scene: &Scene, generation: u64, text: &mut Glyphs) {
        self.overlay_scene(scene, Some(generation), text);
    }

    /// The window was shown again after it was hidden: the next frame
    /// presents the canvas, changed or not.
    pub fn expose(&mut self) {
        if let Some(w) = self.window.as_mut() {
            w.stale = true;
        }
    }

    /// Whether the window does not show the canvas as it is: a frame
    /// meant to present could not (no texture), or the surface was
    /// configured or exposed since. The next frame presents.
    pub(crate) fn owes_present(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.stale)
    }

    /// Whether the window's surface said, at the last ask for a texture,
    /// that it cannot be shown (wgpu's `Occluded`: minimized, covered).
    pub(crate) fn occluded(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.occluded)
    }

    /// The size the window's surface is configured to, and the asks for a
    /// texture that gave none since the renderer was made.
    pub(crate) fn surface_state(&self) -> Option<((u32, u32), SurfaceMisses)> {
        self.window.as_ref().map(|w| (w.size(), w.misses))
    }

    /// Frames presented to the window since the renderer was made.
    #[must_use]
    pub fn presents(&self) -> u64 {
        self.window.as_ref().map_or(0, |w| w.presents)
    }

    /// The last present's tag, when the OS will report when it reached the
    /// screen ([`Self::take_presented`], D488).
    pub(crate) fn presented_tag(&self) -> Option<u64> {
        self.window.as_ref().and_then(|w| w.presented_tag)
    }

    /// Hand each report of a frame reaching the screen since the last call to
    /// `f`: its tag and when, `None` when it was never shown.
    pub(crate) fn take_presented(&self, f: &mut dyn FnMut(u64, Option<web_time::Instant>)) {
        #[cfg(target_os = "macos")]
        if let Some((_, feed)) = self.window.as_ref().and_then(|w| w.presented.as_ref()) {
            feed.take(f);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = f;
    }

    /// The number of the frame drawn next (or being drawn): what its GPU
    /// time comes back tagged with (ADR-0051 §4.3).
    pub(crate) fn frame_number(&self) -> u64 {
        self.frame
    }

    /// Whether the frame just ended was timed: its GPU time comes back
    /// later, tagged with its number ([`Self::take_gpu_times`]).
    pub(crate) fn timed(&self, frame: u64) -> bool {
        self.data.timing.as_ref().and_then(|t| t.sealed()) == Some(frame)
    }

    /// Hand each frame's GPU time read back since the last call to `f`,
    /// with the frame's number (first stamp to last, every pass).
    pub(crate) fn take_gpu_times(&mut self, f: &mut dyn FnMut(u64, std::time::Duration)) {
        if let Some(t) = self.data.timing.as_mut() {
            t.take_came(f);
        }
    }

    /// With no frame to draw, bring the GPU times still out back: read what
    /// is mapped, and resolve and map what the GPU finished (a frame's own
    /// commands resolve the last frame's set; with no next frame, this
    /// does). Never waits on the GPU. Whether times are still out.
    pub(crate) fn settle_gpu_times(&mut self) -> bool {
        if self.lost() {
            return false;
        }
        let Some(t) = self.data.timing.as_mut() else {
            return false;
        };
        t.read(&self.device);
        if !t.awaiting() {
            return false;
        }
        if !t.ready_to_resolve() {
            return true;
        }
        let mut encoder = foreign(|| {
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("gui timing settle"),
            })
        });
        t.finish(&mut encoder, None);
        foreign(|| self.queue.submit([encoder.finish()]));
        t.after_submit(&self.queue);
        true
    }

    /// Take the window's next frame texture now, waiting for the display
    /// if it has none free (ADR-0015: the render thread's vsync); how long
    /// it waited, or `None` with no window or no texture. It is presented
    /// when the frame changes what the window shows. An unused texture may
    /// be kept for the next frame (`Window`).
    pub fn acquire(&mut self) -> Option<std::time::Duration> {
        let before = self.waited;
        self.window_view()?;
        Some(self.waited.saturating_sub(before))
    }

    /// Whether a window frame texture is held: taken, and not presented
    /// yet. Nothing presented is waiting for the display then, so taking
    /// another would not wait for a vblank.
    pub(crate) fn holds_frame(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.frame.is_some())
    }

    /// Whether the frame drawn is presented when it ends: the canvas was
    /// copied onto the texture held, or is to be over an overlay gone.
    pub(crate) fn presenting(&self) -> bool {
        let gone = self.overlaid.1 && !self.overlaid.0 && self.canvas.is_some();
        self.window
            .as_ref()
            .is_some_and(|w| (w.blitted && w.frame.is_some()) || gone)
    }

    /// The window's frame texture, taken from the surface when first asked for.
    fn window_view(&mut self) -> Option<wgpu::TextureView> {
        let w = self.window.as_mut()?;
        if w.frame.is_none() {
            let (frame, waited) = w.take(&self.device)?;
            w.frame = Some(frame);
            w.blitted = false;
            self.waited = self.waited.saturating_add(waited);
        }
        let frame = w.frame.as_ref()?;
        Some(frame.texture().create_view(&wgpu::TextureViewDescriptor::default()))
    }

    /// The canvas, `size` and cleared to `background`: made anew (and so
    /// to be drawn whole) when either differs; whether it was.
    fn ensure_canvas(&mut self, size: (u32, u32), background: Option<[u8; 4]>) -> bool {
        let size = (size.0.max(1), size.1.max(1));
        if let Some(c) = self.canvas.as_mut()
            && c.size == size
        {
            let same = c.background == background;
            c.background = background;
            return !same;
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gui canvas"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let blit = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gui canvas"),
            layout: &self.layouts.blit,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        self.bind_groups_made = self.bind_groups_made.saturating_add(1);
        self.canvas = Some(Canvas {
            texture,
            view,
            blit,
            size,
            background,
        });
        true
    }

    /// Forget what an atlas held on a page it emptied. No chunk kept on the
    /// GPU reads the page: pages they read are touched every frame.
    fn evicted(&mut self, atlas: Page, page: u32) {
        let gone = |p: &Option<Placed>| p.is_some_and(|p| p.page == atlas && p.slot.page == page);
        self.glyphs.retain(|_, p| !gone(p));
        self.icons.retain(|_, p| !gone(p));
    }

    /// Room in `atlas` for `w`×`h`.
    fn allocate(&mut self, atlas: Page, w: u32, h: u32) -> Option<Slot> {
        let frame = self.frame;
        let a = match atlas {
            Page::Mono => &mut self.mono,
            Page::Color => &mut self.color,
        };
        let (slot, made) = a.allocate(&self.device, &self.queue, w, h, frame)?;
        if let Made::Evicted(page) = made {
            self.evicted(atlas, page);
        }
        Some(slot)
    }

    /// Bring the gamma table and the glyphs up to the text settings: a
    /// change (the user turned subpixel text on) makes them anew, and every
    /// chunk is encoded again.
    fn sync_text(&mut self, text: &Glyphs) {
        if self.text_generation == Some(text.generation()) {
            return;
        }
        let (params, table) = text.gamma();
        self.gamma = *params;
        self.upload_gamma(table);
        let settings = text.settings();
        self.lcd = settings.subpixel.filter(|_| self.dual_source && settings.antialias);
        self.darkened = settings.stem_darkening;
        let mono = &mut self.mono;
        let color = &mut self.color;
        for p in self.glyphs.drain().filter_map(|(_, p)| p) {
            match p.page {
                Page::Mono => mono.free(p.slot),
                Page::Color => color.free(p.slot),
            }
        }
        self.foreground.clear();
        self.text_generation = Some(text.generation());
    }

    fn upload_gamma(&self, table: &MaskGamma) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.gamma_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &table.texture_bytes(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(8),
            },
            wgpu::Extent3d {
                width: 256,
                height: 8,
                depth_or_array_layers: 1,
            },
        );
    }

    /// How glyph `key` in `color` is drawn: in subpixel coverage only
    /// under Chrome's conditions (straight onto the opaque window, at most
    /// 48 device pixels, not a colour glyph, the user has it on), and for a
    /// colour glyph that paints with the text's colour, keyed by it.
    fn glyph_slot(&self, key: &GlyphKey, color: Color, straight: bool) -> GlyphSlot {
        let coverage = match self.lcd {
            Some(stripes) if straight && !key.is_color() && f32::from_bits(key.ppem) <= MAX_LCD_PPEM => {
                Coverage::Lcd(stripes)
            }
            _ => Coverage::Gray,
        };
        let foreground =
            (key.is_color() && self.foreground.get(key).copied().unwrap_or(false)).then(|| color.to_rgba8());
        GlyphSlot {
            key: *key,
            coverage,
            foreground,
        }
    }

    fn glyph(&mut self, slot: GlyphSlot, color: Color, text: &mut Glyphs) -> Option<Placed> {
        let frame = self.frame;
        if let Some(p) = self.glyphs.get(&slot) {
            if let Some(p) = p {
                let atlas = match p.page {
                    Page::Mono => &mut self.mono,
                    Page::Color => &mut self.color,
                };
                atlas.touch(&p.slot, frame);
            }
            return *p;
        }
        self.rasters = self.rasters.saturating_add(1);
        let Some(image) = text.raster(&slot.key, slot.coverage, color) else {
            self.glyphs.insert(slot, None);
            return None;
        };
        let (w, h) = (image.width, image.height);
        if w == 0 || h == 0 {
            self.glyphs.insert(slot, None);
            return None;
        }
        // Subpixel coverage sits in the colour atlas too: four bytes a pixel.
        let page = match image.content {
            GlyphContent::Mask => Page::Mono,
            GlyphContent::Color | GlyphContent::Lcd => Page::Color,
        };
        let Some(atlas_slot) = self.allocate(page, w, h) else {
            self.glyphs.insert(slot, None);
            return None;
        };
        let bytes = match page {
            Page::Mono => self.mono.upload(&self.queue, atlas_slot, w, h, &image.data),
            Page::Color => self.color.upload(&self.queue, atlas_slot, w, h, &image.data),
        };
        self.drawn.atlas_bytes = self.drawn.atlas_bytes.saturating_add(bytes);
        let placed = Placed {
            page,
            slot: atlas_slot,
            width: w,
            height: h,
            left: image.left,
            top: image.top,
        };
        self.glyphs.insert(slot, Some(placed));
        Some(placed)
    }

    /// Icon `icon` at `size` device pixels in the coverage atlas: rasterized
    /// once, by the path passes, the first time it is drawn.
    fn icon(&mut self, icon: Icon, size: u32, stroke_width: f32) -> Option<Placed> {
        let key = IconKey {
            icon,
            size,
            stroke: stroke_width.to_bits(),
        };
        let frame = self.frame;
        if let Some(p) = self.icons.get(&key) {
            if let Some(p) = p {
                self.mono.touch(&p.slot, frame);
            }
            return *p;
        }
        let Some(drawing) = icon.drawing() else {
            self.icons.insert(key, None);
            return None;
        };
        if size == 0 {
            self.icons.insert(key, None);
            return None;
        }
        let Some(slot) = self.allocate(Page::Mono, size, size) else {
            self.icons.insert(key, None);
            return None;
        };
        self.rasters = self.rasters.saturating_add(1);
        // The slot starts empty; the parts' coverages add up in it.
        let n = usize::try_from(size.saturating_mul(size)).unwrap_or(0);
        let bytes = self.mono.upload(&self.queue, slot, size, size, &vec![0; n]);
        self.drawn.atlas_bytes = self.drawn.atlas_bytes.saturating_add(bytes);
        let k = u32_to_f32(size) / drawing.view.max(1e-3);
        let m = [k, 0.0, 0.0, k, u32_to_f32(slot.x), u32_to_f32(slot.y)];
        let visible = [
            u32_to_f32(slot.x),
            u32_to_f32(slot.y),
            u32_to_f32(slot.x.saturating_add(size)),
            u32_to_f32(slot.y.saturating_add(size)),
        ];
        let paint = Paint {
            color: [1.0; 4],
            gradient: None,
            alpha: 1.0,
            device_clip: 0,
            local_clip: 0,
        };
        for (part, style) in icon_parts(drawing, stroke_width, Color::WHITE) {
            if let Some(d) = self
                .paths
                .draw(&self.device, &self.queue, &part, &style, m, visible, &paint, true)
            {
                self.masks.push(MaskDraw {
                    page: slot.page,
                    instances: d.instances,
                });
            }
        }
        let placed = Placed {
            page: Page::Mono,
            slot,
            width: size,
            height: size,
            left: 0,
            top: 0,
        };
        self.icons.insert(key, Some(placed));
        Some(placed)
    }

    /// `source` on the GPU, marked used this frame; whether it is.
    fn image(&mut self, source: &ImageSource) -> bool {
        let key = image_key(source);
        let (device, queue, layout) = (&self.device, &self.queue, &self.layouts.extra);
        let made = &mut self.bind_groups_made;
        self.images
            .get_or_insert_with(key, || {
                let size = source.size();
                if size.0 == 0 || size.1 == 0 {
                    return None;
                }
                let texture = match source.0.as_ref() {
                    ImageData::Raster(pixels) => texture(
                        device,
                        queue,
                        layout,
                        size,
                        wgpu::TextureFormat::Rgba8Unorm,
                        &[pixels.data()],
                    ),
                    ImageData::External(frame) => {
                        let t = frame.texture(device, queue)?;
                        if (t.width(), t.height()) != size
                            || t.sample_count() != 1
                            || t.dimension() != wgpu::TextureDimension::D2
                            || t.depth_or_array_layers() != 1
                            || !t.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)
                            || !matches!(
                                t.format(),
                                wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
                            )
                        {
                            return None;
                        }
                        bind_texture(device, layout, t)
                    }
                };
                *made = made.saturating_add(1);
                Some(ImageTexture {
                    _source: source.clone(),
                    texture,
                })
            })
            .is_some()
    }

    /// `source`, on the GPU, with its smaller levels, each half the size of
    /// the one before: what draws it far smaller reads one of them. Made
    /// the first time that is asked, and kept as the image is.
    fn image_levels(&mut self, source: &ImageSource) {
        if !self.image(source) {
            return;
        }
        let ImageData::Raster(pixels) = source.0.as_ref() else {
            return;
        };
        let (device, queue, layout) = (&self.device, &self.queue, &self.layouts.extra);
        let Some(image) = self.images.get_or_insert_with(image_key(source), || None) else {
            return;
        };
        let size = source.size();
        if image.texture.texture.mip_level_count() > 1 || size == (1, 1) {
            return;
        }
        let mut smaller: Vec<Pixels> = Vec::new();
        while let Some(next) = smaller.last().unwrap_or(pixels).halved() {
            smaller.push(next);
        }
        let levels: Vec<&[u8]> = std::iter::once(pixels.data())
            .chain(smaller.iter().map(Pixels::data))
            .collect();
        self.bind_groups_made = self.bind_groups_made.saturating_add(1);
        image.texture = texture(device, queue, layout, size, wgpu::TextureFormat::Rgba8Unorm, &levels);
    }

    /// A texture `size` to draw a layer or mask into.
    fn layer_texture(&mut self, size: (u32, u32)) -> Texture {
        self.bind_groups_made = self.bind_groups_made.saturating_add(1);
        #[cfg(test)]
        {
            self.layer_textures_made = self.layer_textures_made.saturating_add(1);
        }
        texture(&self.device, &self.queue, &self.layouts.extra, size, self.format, &[])
    }

    fn begin_read_back(&self, texture: &wgpu::Texture, size: (u32, u32)) -> Readback {
        let row = size.0.saturating_mul(4);
        let padded = row.div_ceil(256).saturating_mul(256);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gui read back"),
            size: u64::from(padded).saturating_mul(u64::from(size.1)),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gui read back"),
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(size.1),
                },
            },
            wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| drop(tx.send(r)));
        Readback {
            buffer,
            rx,
            size,
            row,
            padded,
            bgra: self.format == wgpu::TextureFormat::Bgra8Unorm,
        }
    }

    /// Read `texture` (`size`, this renderer's format) back synchronously.
    fn read_back(&self, texture: &wgpu::Texture, size: (u32, u32)) -> Option<Pixels> {
        self.begin_read_back(texture, size).wait(&self.device)
    }

    pub(crate) fn poll_capture(&self) -> bool {
        foreign(|| self.device.poll(wgpu::PollType::Poll)).is_ok()
    }

    /// Draw `scene` into the canvas alone, for a hidden window (ADR-0056):
    /// no window texture is taken, nothing is presented, no overlay is
    /// drawn. The window owes a present of the canvas from now on.
    pub(crate) fn render_offscreen(&mut self, scene: &Scene, changed: &Changed, text: &mut Glyphs) {
        self.render_scene(scene, changed, text, false);
        self.check_chunks_cold();
    }

    /// End a frame drawn by [`Self::render_offscreen`]: what a frame holds
    /// is recycled as [`Renderer::end_frame`] does, and nothing presented;
    /// its draw counters.
    pub(crate) fn finish_offscreen(&mut self) -> Drawn {
        self.recycle_frame();
        self.drawn()
    }

    /// What every frame's end does after its present (or none): per-frame
    /// resources recycled, the frame counted.
    fn recycle_frame(&mut self) {
        self.images.end_frame();
        self.paths.end_frame();
        let frame = self.frame;
        self.shape_paths
            .retain(|_, (_, used)| frame.saturating_sub(*used) < frame::SHAPE_FRAMES);
        self.end_kept();
        self.end_layers();
        self.data.end_frame();
        self.data.deliver_reads(&self.device, false);
        self.drawn.raster = self.world.spent();
        self.drawn.tiles_done = self.world.done();
        self.world.end_frame(&mut self.data.store);
        self.frame = self.frame.saturating_add(1);
        self.overlaid = (false, self.overlaid.0);
    }

    pub(crate) fn begin_capture(
        &mut self,
        scene: &Scene,
        overlay: Option<&Scene>,
        text: &mut Glyphs,
    ) -> Option<Capture> {
        self.capture_bands(scene, overlay, text, true)
    }

    /// Draw `scene` into the canvas and wait for the GPU to finish it,
    /// reading nothing back: what a window's frame costs, measured headless.
    pub fn draw_and_wait(&mut self, scene: &Scene, changed: &Changed, text: &mut Glyphs) {
        self.render(scene, changed, text);
        let asked = web_time::Instant::now();
        drop(foreign(|| self.device.poll(wgpu::PollType::wait_indefinitely())));
        self.drawn.gpu_wait = asked.elapsed();
    }

    /// The layers the last frame was drawn with (or, for a page taller
    /// than a texture, read back with), by effect id
    /// (`LayerStage`): published with what it showed, so
    /// hit testing follows how each pixel was made rather than guessing.
    /// The same list (one `Arc`) while the plan's layers stay as they are.
    #[must_use]
    pub fn shown_stages(&self) -> std::sync::Arc<[crate::scene::LayerStage]> {
        std::sync::Arc::clone(&self.shown_stages)
    }

    /// Encoding observed on the inspection renderer, before any omission.
    pub(crate) fn describe_encoding(&self, id: ChunkId, generation: u64) -> String {
        let Some(k) = self.kept.get(&id).filter(|k| k.generation == generation) else {
            return "encoding unavailable".into();
        };
        let mut out = format!(
            "encoding epoch={} slot={} segments={} local bounds={:?}",
            k.epoch,
            k.slot,
            k.segs.len(),
            k.bounds
        );
        for seg in k.segs.iter().take(12) {
            out.push_str(&format!(" {seg:?}"));
        }
        out
    }

    pub(crate) fn canvas_texture(&self) -> Option<&wgpu::Texture> {
        Some(&self.canvas.as_ref()?.texture)
    }

    /// The canvas as drawn, read back (tests: what damage left there).
    pub fn read_canvas(&self) -> Option<Pixels> {
        let c = self.canvas.as_ref()?;
        self.read_back(&c.texture, c.size)
    }

    /// Bind groups made since the renderer was (devtools, tests).
    #[must_use]
    pub fn bind_groups_made(&self) -> u64 {
        self.bind_groups_made
    }

    /// Glyphs and icons rasterized since the renderer was made.
    #[must_use]
    pub fn rasters(&self) -> u64 {
        self.rasters
    }

    /// Whether dual-source blending is on (subpixel text can be drawn).
    #[must_use]
    pub fn dual_source(&self) -> bool {
        self.dual_source
    }

    /// A texture to draw a `size` frame into aside.
    fn offscreen(&self, size: (u32, u32)) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("gui capture"),
            size: wgpu::Extent3d {
                width: size.0.max(1),
                height: size.1.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }
}

impl Renderer for GpuRenderer {
    fn render(&mut self, scene: &Scene, changed: &Changed, text: &mut Glyphs) {
        self.render_scene(scene, changed, text, true);
        self.check_chunks_cold();
    }

    fn overlay(&mut self, scene: &Scene, text: &mut Glyphs) {
        self.overlay_scene(scene, None, text);
    }

    fn end_frame(&mut self) {
        // The overlay shown last frame is gone: the canvas covers it again.
        let gone = self.overlaid.1 && !self.overlaid.0;
        if gone && self.canvas.is_some() && self.window.as_ref().is_some_and(|w| !w.blitted) {
            self.blit();
        }
        if let Some(w) = self.window.as_mut() {
            w.present(&self.queue);
        }
        self.recycle_frame();
    }

    fn waited(&mut self) -> std::time::Duration {
        std::mem::take(&mut self.waited)
    }

    fn held(&self) -> Held {
        let count = |n: usize, bytes: usize| Raster { count: n, bytes };
        let glyphs = self.glyphs.values().flatten().count();
        let icons = self.icons.values().flatten().count();
        let masks: usize = self.kept.values().flat_map(|k| &k.masks).map(Texture::bytes).sum();
        Held {
            glyphs: count(
                glyphs.saturating_add(self.slugs.held()),
                self.color.bytes().saturating_add(self.slugs.bytes()),
            ),
            icons: count(icons, self.mono.bytes()),
            images: count(
                self.images.len(),
                self.images.values().flatten().map(|i| i.texture.bytes()).sum(),
            ),
            paths: count(self.paths.jobs_held(), self.paths.bytes()),
            // Counted: the effects that hold a layer. Their bytes, and those
            // of every other texture of the kind: spare layers, masks,
            // backdrop reads and the canvas.
            layers: count(
                self.layers.len(),
                self.layers
                    .values()
                    .map(|l| l.texture.bytes())
                    .chain(self.spare_layers.iter().map(|s| s.texture.bytes()))
                    .sum::<usize>()
                    .saturating_add(masks)
                    .saturating_add(self.reads.bytes())
                    .saturating_add(self.canvas.as_ref().map_or(0, |c| {
                        usize::try_from(
                            u64::from(c.size.0)
                                .saturating_mul(u64::from(c.size.1))
                                .saturating_mul(4),
                        )
                        .unwrap_or(0)
                    })),
            ),
            // Data chunks (ADR-0018) are chunks too: their state and data.
            chunks: count(
                self.kept.len().saturating_add(self.data.held().0),
                usize::try_from(
                    self.records
                        .used_bytes()
                        .saturating_add(self.index.used_bytes())
                        .saturating_add(self.data.held().1),
                )
                .unwrap_or(0),
            ),
        }
    }

    fn drawn(&self) -> Drawn {
        let (gpu, gpu_passes) = self.data.gpu_times();
        Drawn {
            gpu,
            gpu_passes,
            ..self.drawn
        }
    }

    fn capture(&mut self, scene: &Scene, overlay: Option<&Scene>, text: &mut Glyphs) -> Option<Pixels> {
        self.capture_scene(scene, overlay, text)
    }
}

pub(crate) use frame::Capture;

struct Readback {
    buffer: wgpu::Buffer,
    rx: std::sync::mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
    size: (u32, u32),
    row: u32,
    padded: u32,
    bgra: bool,
}

impl Readback {
    fn wait(&self, device: &wgpu::Device) -> Option<Pixels> {
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        self.rx.recv().ok()?.ok()?;
        self.pixels()
    }

    fn try_read(&self) -> std::task::Poll<Option<Pixels>> {
        use std::sync::mpsc::TryRecvError;
        use std::task::Poll;
        match self.rx.try_recv() {
            Ok(Ok(())) => Poll::Ready(self.pixels()),
            Err(TryRecvError::Empty) => Poll::Pending,
            _ => Poll::Ready(None),
        }
    }

    fn pixels(&self) -> Option<Pixels> {
        let mapped = self.buffer.slice(..).get_mapped_range().ok()?;
        let row = usize::try_from(self.row).ok()?;
        let mut data = Vec::with_capacity(usize::try_from(self.row.saturating_mul(self.size.1)).ok()?);
        for line in mapped.chunks(usize::try_from(self.padded).ok()?) {
            let line = line.get(..row)?;
            if self.bgra {
                for [b, g, r, a] in line.as_chunks::<4>().0 {
                    data.extend_from_slice(&[*r, *g, *b, *a]);
                }
            } else {
                data.extend_from_slice(line);
            }
        }
        drop(mapped);
        self.buffer.unmap();
        Pixels::from_vec(self.size.0, self.size.1, data)
    }
}

/// How an adapter is chosen, for `surface` when there is one: the one that
/// uses least power (the integrated GPU of a machine with two), as browsers
/// draw their UI, unless `WGPU_POWER_PREF` says otherwise. Left to `None`,
/// wgpu takes the first adapter that qualifies, which may be the discrete
/// GPU: powered up, and kept up, for a UI that needs none of it.
fn adapter_options<'a>(surface: Option<&'a wgpu::Surface<'static>>) -> wgpu::RequestAdapterOptions<'a, 'static> {
    wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower),
        compatible_surface: surface,
        ..wgpu::RequestAdapterOptions::default()
    }
}

/// Metal, Vulkan and DX12 only (`WGPU_BACKEND` may narrow them): no OpenGL.
///
/// One per process, as Chrome's GPU process keeps one: every renderer (each
/// window, each headless one, a rebuilt one) asks it for its adapter and
/// device. Drivers make and tear down an instance under process-wide state
/// (Mesa's lavapipe crashes when several threads do it at once).
fn instance() -> wgpu::Instance {
    static INSTANCE: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();
    INSTANCE
        .get_or_init(|| {
            #[cfg(target_arch = "wasm32")]
            let supported = wgpu::Backends::BROWSER_WEBGPU;
            #[cfg(not(target_arch = "wasm32"))]
            let supported = wgpu::Backends::VULKAN | wgpu::Backends::METAL | wgpu::Backends::DX12;
            // Windows tries Vulkan before DX12 (adapters of one device type
            // keep the backend order, Vulkan first). DX12 compiles WGSL
            // through DXC only when it is linked (`static-dxc`, which needs
            // MSVC's ATL) or `dxcompiler.dll` 1.8.2502+ is on the PATH;
            // otherwise wgpu falls back to FXC, which spends minutes at 100%
            // of a core on these shaders, so the first frame never comes.
            // DX12 stays for machines with no Vulkan driver.
            let default = if cfg!(windows) {
                wgpu::Backends::VULKAN | wgpu::Backends::DX12
            } else {
                supported
            };
            wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends: wgpu::Backends::from_env().map_or(default, |b| b & supported),
                backend_options: wgpu::BackendOptions {
                    dx12: wgpu::Dx12BackendOptions {
                        presentation_system: wgpu::Dx12SwapchainKind::DxgiFromVisual,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            })
        })
        .clone()
}

/// A texture `size`, filled with `levels` (rows of RGBA pixels, each level
/// half the size of the one before) when given, and the bind group that
/// reads it.
fn texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    levels: &[&[u8]],
) -> Texture {
    texture_with_usage(
        device,
        queue,
        layout,
        size,
        format,
        levels,
        wgpu::TextureUsages::empty(),
    )
}

fn texture_with_usage(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    levels: &[&[u8]],
    extra: wgpu::TextureUsages,
) -> Texture {
    let extent = wgpu::Extent3d {
        width: size.0.max(1),
        height: size.1.max(1),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("gui texture"),
        size: extent,
        mip_level_count: u32::try_from(levels.len()).unwrap_or(1).max(1),
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        // A layer is read back by what draws over it (`read.rs`).
        usage: extra
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, data) in (0_u32..).zip(levels) {
        let size = extent.mip_level_size(level, wgpu::TextureDimension::D2);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: level,
                ..texture.as_image_copy()
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width.saturating_mul(4)),
                rows_per_image: Some(size.height),
            },
            size,
        );
    }
    bind_texture(device, layout, texture)
}

fn bind_texture(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, texture: wgpu::Texture) -> Texture {
    let extent = texture.size();
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("gui extra"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&view),
        }],
    });
    Texture {
        texture,
        view,
        bind,
        size: (extent.width, extent.height),
    }
}

/// What names an image on the GPU: the address of its pixels.
fn image_key(source: &ImageSource) -> usize {
    Arc::as_ptr(&source.0).addr()
}

/// Whether glyph `key` is drawn as curves: above the atlas's largest size,
/// or under a transform that is not a translation (`transformed`).
fn wants_curves(key: &GlyphKey, transformed: bool) -> bool {
    !key.is_color() && (f32::from_bits(key.ppem) > MAX_ATLAS_PPEM || transformed)
}

/// The map from a glyph's curve pixels (y up, from its pen at `x`, `y`
/// physical) to the target, through `g` when it is transformed.
fn glyph_matrix(key: &GlyphKey, x: f32, y: f32, g: Option<[f32; 6]>) -> [f32; 6] {
    let k = f32::from_bits(key.ppem) / crate::text::CURVE_EM;
    let pen = x + f32::from(key.bin) / 4.0;
    let m = [k, 0.0, 0.0, -k, pen, y];
    g.map_or(m, |g| path::then(m, g))
}

/// An icon's parts as paths and styles, its strokes `stroke_width` wide
/// (view-box units) in `color`.
fn icon_parts(drawing: &crate::svg::Drawing, stroke_width: f32, color: Color) -> Vec<(Path, PathStyle)> {
    let mut out = Vec::new();
    for part in &drawing.parts {
        if part.fill {
            out.push((part.path.clone(), PathStyle::fill(crate::scene::Gradient::Solid(color))));
        }
        if part.stroke {
            let stroke = Stroke::new(stroke_width).cap(drawing.cap).join(drawing.join);
            out.push((
                part.path.clone(),
                PathStyle {
                    paint: crate::scene::Gradient::Solid(color),
                    draw: PathDraw::Stroke(stroke),
                },
            ));
        }
    }
    out
}

/// Add `d` to `ops`, joined to the last when it continues it.
fn push_op(ops: &mut Vec<Op>, d: Op) {
    match (ops.last_mut(), &d) {
        (Some(Op::Quads { extra, instances }), Op::Quads { extra: e, instances: i })
            if extra == e && instances.end == i.start =>
        {
            instances.end = i.end;
        }
        (Some(Op::Path(r)), Op::Path(i)) | (Some(Op::Slug(r)), Op::Slug(i)) if r.end == i.start => {
            r.end = i.end;
        }
        _ => ops.push(d),
    }
}

/// `b` (logical) in physical pixels: x, y, width, height.
fn phys(b: Bounds, s: f32) -> [f32; 4] {
    [b.x * s, b.y * s, b.width * s, b.height * s]
}

/// The radii `r` of box `b` (logical) as used, CSS's overlapping-curves
/// rule applied (`Shape::used`: none below 0, two on a side never past
/// it), in physical pixels: what the shaders' coverage assumes, whoever
/// made the item.
fn radii(r: Corners, b: Bounds, s: f32) -> [f32; 4] {
    let r = crate::shape::Shape::Rounded(r).used(b.width, b.height);
    [r.top_left * s, r.top_right * s, r.bottom_right * s, r.bottom_left * s]
}

fn rgba(c: Color) -> [f32; 4] {
    c.to_rgba()
}

fn take_surface(
    surface: &wgpu::Surface<'_>,
    misses: &mut SurfaceMisses,
    #[cfg(target_os = "macos")] transaction: impl FnOnce() -> bool,
) -> Taken {
    match surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
            Taken::Frame(Frame::Os {
                texture: t,
                #[cfg(target_os = "macos")]
                in_transaction: transaction(),
            })
        }
        wgpu::CurrentSurfaceTexture::Outdated => {
            misses.outdated = misses.outdated.saturating_add(1);
            Taken::Outdated
        }
        wgpu::CurrentSurfaceTexture::Lost => {
            misses.lost = misses.lost.saturating_add(1);
            Taken::Lost
        }
        wgpu::CurrentSurfaceTexture::Occluded => {
            misses.occluded = misses.occluded.saturating_add(1);
            Taken::Occluded
        }
        wgpu::CurrentSurfaceTexture::Timeout => {
            misses.timeout = misses.timeout.saturating_add(1);
            Taken::None
        }
        wgpu::CurrentSurfaceTexture::Validation => {
            misses.invalid = misses.invalid.saturating_add(1);
            Taken::None
        }
    }
}
