//! Apple GPU presentation. A separate raw command buffer follows wgpu's
//! initialization of the drawable. No handles escape into the GUI crate.
use std::cell::RefCell;

use objc2::{Message as _, rc::Retained, runtime::ProtocolObject};
use objc2_foundation::{NSString, NSURL};
use objc2_metal::*;

type Device = ProtocolObject<dyn MTLDevice>;
type Texture = ProtocolObject<dyn MTLTexture>;
type Encoder = ProtocolObject<dyn MTLRenderCommandEncoder>;
type Pipeline = Retained<ProtocolObject<dyn MTLRenderPipelineState>>;
struct Cache {
    device: Retained<Device>,
    format: MTLPixelFormat,
    pipeline: Option<Pipeline>,
}

thread_local! {
    // Keep the most recent device and format, never the window or canvas.
    static CACHE: RefCell<Option<Cache>> = const { RefCell::new(None) };
}

fn pipeline(device: &Device, format: MTLPixelFormat) -> Option<Pipeline> {
    let source = NSString::from_str(include_str!("../present.metal"));
    let library = device.newLibraryWithSource_options_error(&source, None).ok()?;
    let function = |name: &str| library.newFunctionWithName(&NSString::from_str(name));
    let desc = MTLTileRenderPipelineDescriptor::new();
    let kernel = function("compose")?;
    tile_function(&desc, &kernel);
    tile_format(&desc, format);
    desc.setThreadgroupSizeMatchesTileSize(true);
    device
        .newRenderPipelineStateWithTileDescriptor_options_reflection_error(&desc, MTLPipelineOption::empty(), None)
        .ok()
}

fn record(
    pipeline: &Pipeline,
    buffer: &ProtocolObject<dyn MTLCommandBuffer>,
    src: &Texture,
    dst: &Texture,
) -> Option<()> {
    let same = (src.width(), src.height()) == (dst.width(), dst.height());
    let pass = MTLRenderPassDescriptor::renderPassDescriptor();
    let color = attachment(&pass);
    color.setTexture(Some(dst));
    color.setStoreAction(MTLStoreAction::Store);
    color.setLoadAction(if same {
        MTLLoadAction::DontCare
    } else {
        MTLLoadAction::Load
    });
    pass.setTileWidth(16);
    pass.setTileHeight(16);
    let enc = buffer.renderCommandEncoderWithDescriptor(&pass)?;
    enc.setRenderPipelineState(pipeline);
    tile_source(&enc, src);
    enc.dispatchThreadsPerTile(MTLSize {
        width: 16,
        height: 16,
        depth: 1,
    });
    enc.endEncoding();
    Some(())
}

/// Record the final copy. Submit after the canvas and surface clear, before
/// presenting. Unsupported devices and formats use the ordinary WGSL pass.
pub fn copy(device: &wgpu::Device, canvas: &wgpu::Texture, target: &wgpu::Texture) -> Option<wgpu::CommandBuffer> {
    objc2::rc::autoreleasepool(|_| copy_inner(device, canvas, target))
}

fn copy_inner(device: &wgpu::Device, canvas: &wgpu::Texture, target: &wgpu::Texture) -> Option<wgpu::CommandBuffer> {
    if canvas.format() != target.format()
        || !matches!(
            canvas.format(),
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
        )
        || !canvas.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)
        || !target.usage().contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
    {
        return None;
    }
    let src = texture(canvas)?;
    let dst = texture(target)?;
    let gpu = src.device();
    if std::ptr::eq(&*src, &*dst)
        || !std::ptr::eq(&*gpu, &*dst.device())
        || !gpu.supportsFamily(MTLGPUFamily::Apple7)
        || src.pixelFormat() != dst.pixelFormat()
        || src.textureType() != MTLTextureType::Type2D
        || dst.textureType() != MTLTextureType::Type2D
    {
        return None;
    }
    let format = src.pixelFormat();
    CACHE
        .try_with(|cache| {
            let mut slot = cache.try_borrow_mut().ok()?;
            if slot
                .as_ref()
                .is_none_or(|c| c.format != format || !std::ptr::eq(&*c.device, &*gpu))
            {
                *slot = Some(Cache {
                    pipeline: pipeline(&gpu, format),
                    device: gpu,
                    format,
                });
            }
            let cache = slot.as_ref()?;
            let pipeline = cache.pipeline.as_ref()?;
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("gui Metal present"),
            });
            encode(&mut encoder, |buffer| {
                if !buffer.retainedReferences() || !std::ptr::eq(&*buffer.device(), &*cache.device) {
                    return None;
                }
                record(pipeline, buffer, &src, &dst)
            })?;
            Some(encoder.finish())
        })
        .ok()
        .flatten()
}

#[expect(unsafe_code, reason = "ADR-0029 site 117, retain a single-plane Metal texture")]
fn texture(texture: &wgpu::Texture) -> Option<Retained<Texture>> {
    // SAFETY: only UNORM8 inputs reach here. Retain the Metal object
    // under the guard and release the guard before any other wgpu call.
    let hal = unsafe { texture.as_hal::<wgpu::hal::api::Metal>() }?;
    Some(hal.raw_handle().retain())
}

#[expect(unsafe_code, reason = "ADR-0029 site 118, dedicated Metal encoder")]
fn encode(
    encoder: &mut wgpu::CommandEncoder,
    f: impl FnOnce(&ProtocolObject<dyn MTLCommandBuffer>) -> Option<()>,
) -> Option<()> {
    // SAFETY: fresh raw-only encoder. The callback ends only its own render
    // pass. wgpu alone finishes, submits and releases the command buffer.
    unsafe { encoder.as_hal_mut::<wgpu::hal::api::Metal, _, _>(|hal| f(hal?.raw_command_buffer()?)) }
}

#[expect(unsafe_code, reason = "ADR-0029 site 119, fixed tile kernel")]
fn tile_function(desc: &MTLTileRenderPipelineDescriptor, function: &ProtocolObject<dyn MTLFunction>) {
    // SAFETY: compose in present.metal has one implicit color and texture zero.
    unsafe { desc.setTileFunction(function) };
}

#[expect(unsafe_code, reason = "ADR-0029 site 120, tile color zero")]
fn tile_format(desc: &MTLTileRenderPipelineDescriptor, format: MTLPixelFormat) {
    // SAFETY: color zero is in every descriptor's attachment array.
    unsafe { desc.colorAttachments().objectAtIndexedSubscript(0) }.setPixelFormat(format);
}

#[expect(unsafe_code, reason = "ADR-0029 site 121, target zero")]
fn attachment(pass: &MTLRenderPassDescriptor) -> Retained<MTLRenderPassColorAttachmentDescriptor> {
    // SAFETY: zero is in the pass's fixed attachment array.
    unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) }
}

#[expect(unsafe_code, reason = "ADR-0029 site 122, tile texture zero")]
fn tile_source(enc: &Encoder, src: &Texture) {
    // SAFETY: compose reads texture zero within its extent. The command buffer retains it.
    unsafe { enc.setTileTexture_atIndex(Some(src), 0) };
}

/// A trace explicitly requested by a developer. End it on the thread
/// which opened it, including on early return.
pub struct Capture(Retained<MTLCaptureManager>);

impl Drop for Capture {
    fn drop(&mut self) {
        self.0.stopCapture();
    }
}

/// Capture one frame to a new .gputrace document. Leave an attached
/// debugger's capture untouched.
pub fn capture(canvas: &wgpu::Texture, path: &str) -> Option<Capture> {
    objc2::rc::autoreleasepool(|_| capture_inner(canvas, path))
}

fn capture_inner(canvas: &wgpu::Texture, path: &str) -> Option<Capture> {
    if !matches!(
        canvas.format(),
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
    ) || !path.ends_with(".gputrace")
        || !std::path::Path::new(path).is_absolute()
        || std::path::Path::new(path).try_exists().ok()?
    {
        return None;
    }
    let gpu = texture(canvas)?.device();
    let manager = manager();
    let destination = MTLCaptureDestination::GPUTraceDocument;
    if manager.isCapturing() || !manager.supportsDestination(destination) {
        return None;
    }
    let descriptor = MTLCaptureDescriptor::new();
    capture_device(&descriptor, &gpu);
    descriptor.setDestination(destination);
    descriptor.setOutputURL(Some(&NSURL::fileURLWithPath(&NSString::from_str(path))));
    manager.startCaptureWithDescriptor_error(&descriptor).ok()?;
    Some(Capture(manager))
}

#[expect(unsafe_code, reason = "ADR-0029 site 123, Metal capture singleton")]
fn manager() -> Retained<MTLCaptureManager> {
    // SAFETY: use the process singleton through the retained binding only.
    unsafe { MTLCaptureManager::sharedCaptureManager() }
}

#[expect(unsafe_code, reason = "ADR-0029 site 124, Metal device capture")]
fn capture_device(desc: &MTLCaptureDescriptor, gpu: &Device) {
    // SAFETY: the capture object is a live MTLDevice retained through start.
    unsafe { desc.setCaptureObject(Some(gpu.as_ref())) };
}
