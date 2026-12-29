//! What lies below, read back (ADR-0016's renderer, M10 S3): a backdrop
//! (CSS `backdrop-filter: blur() saturate()`) and a border blended with
//! what it covers (`mix-blend-mode: darken`, `lighten`). Neither is a
//! blend state: a blur reads its neighbours, and a separable blend mode
//! is not linear in the colour below (`darken` is `min`), so the pixels
//! below are copied out of the target first.
//!
//! **A read** ([`Read`]) is an op in a pass ([`super::Op::Read`]): the pass
//! ends, the read rectangle of its target is copied into a scratch
//! texture, a blur runs on it (halved while its sigma passes
//! [`MOST_SIGMA`], as Skia's GPU blur scales down, then one horizontal
//! and one vertical Gaussian pass, edges mirrored as Chrome's backdrop
//! filter mirrors them), and the pass begins again over what it drew. The
//! draw after it is a quad record ([`record::Read`]) that reads the result
//! inside the item's shape: saturated (a backdrop), or blended per channel
//! with its colour (Compositing 1's `B(cb, cs)`, exact, in the target's
//! encoded values as browsers blend).
//!
//! **What is below** is what the target holds when the read runs: the
//! canvas, or the layer of the nearest effect drawn aside. The layer
//! owner's backdrop reads the interrupted parent pass in the layer's own
//! sampling grid. A blur reads all of its box, so canvas damage that
//! meets a blurred box grows to hold the box whole, in one part
//! ([`GpuRenderer::with_reads`]): every pixel it reads is drawn again
//! before it, never last frame's result. A blend reads only the pixel it
//! draws, which any damage part redraws first.

use super::contract::{STEP, Step};
use super::damage::{Rect, hold};
use super::record::{self, READ_BACKDROP, READ_DARKEN, READ_LIGHTEN, color_filter};
use super::{Extra, GpuRenderer, Op, Texture, phys, push_op, radii, rgba};
use crate::scene::{Item, PixelRect};
use crate::shape::Blend;
use crate::style::{Filter, Filters, blur_sigma};

/// The largest sigma (texels) a blur pass runs at: past it, the read is
/// halved first (Skia's `kMaxSigma` is 4 as well).
pub(super) const MOST_SIGMA: f32 = 4.0;
/// The most halvings: a 32× smaller copy.
const MOST_LEVELS: u32 = 5;
/// Five halvings bring this sigma down to the pass's four-texel budget.
const MAX_FOREGROUND_SIGMA: f32 = 128.0;

fn physical_sigma(sigma: f32, scale: f32) -> f32 {
    let sigma = (blur_sigma(sigma) * scale).min(MAX_FOREGROUND_SIGMA);
    // At this sigma every off-centre tap is at most exp(-200), which
    // rounds to zero even in subnormal f32. Skip an identity convolution.
    if sigma <= 0.05 { 0.0 } else { sigma }
}

/// Colour operations following the last effective blur can run at
/// composite sampling, avoiding a scratch round trip for colour-only
/// layers. Both slices retain the declaration order.
pub(super) fn split_filters(filters: &[Filter], scale: f32) -> (&[Filter], &[Filter]) {
    let split = filters
        .iter()
        .rposition(|f| matches!(*f, Filter::Blur(sigma) if physical_sigma(sigma, scale) > 0.0));
    filters.split_at(split.map_or(0, |i| i.saturating_add(1)))
}

/// Each filter's outward-rounded bounds are the next filter's input.
pub(super) fn blur_outset(filters: &Filters, scale: f32) -> u32 {
    filters.iter().fold(0_u32, |spread, f| match *f {
        Filter::Blur(sigma) => {
            spread.saturating_add(crate::convert::f32_to_u32((3.0 * physical_sigma(sigma, scale)).ceil()))
        }
        _ => spread,
    })
}

/// Oversized sources keep offscreen inputs that can contribute to any
/// sample of their blur, including while sigma changes on the compositor.
pub(super) fn blur_input_margin(filters: &Filters) -> u32 {
    let count = filters.iter().filter(|f| matches!(f, Filter::Blur(_))).count();
    let max_outset = crate::convert::f32_to_u32(3.0 * MAX_FOREGROUND_SIGMA);
    u32::try_from(count).unwrap_or(u32::MAX).saturating_mul(max_outset)
}

struct Foreground {
    layer: u32,
    input: PixelRect,
    filters: Filters,
    scale: f32,
}

/// Where a layer's own backdrop samples its parent.
#[derive(Clone, Copy)]
pub(super) struct BackdropInput {
    pub map: [f32; 6],
    pub bounds: [f32; 4],
    pub page: Option<[f32; 4]>,
}

impl BackdropInput {
    pub(super) fn footprint(map: [f32; 6], bounds: [f32; 4]) -> Option<Rect> {
        let [x0, y0, x1, y1] = super::clips::mapped(bounds, map);
        // Include both texels of a bilinear tap at an edge.
        Rect::covering([x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0])
    }
}

#[derive(Clone, Copy)]
pub(super) struct ReadTarget {
    pub visible: [f32; 4],
    pub page: Option<[f32; 4]>,
    pub parent: Option<BackdropInput>,
}

impl ReadTarget {
    pub(super) fn local(visible: [f32; 4]) -> Self {
        Self {
            visible,
            page: None,
            parent: None,
        }
    }

    fn area(self, window: [f32; 4], parent: Option<BackdropInput>, levels: u32) -> Option<Rect> {
        let (mut area, origin) = if let Some(input) = parent {
            // Use the same enclosing crop for a parent read, in the grid
            // that the Gaussian will mirror. The forward copy supplies texels.
            let inverse = super::path::invert(input.map)?;
            let crop = |bounds| {
                within(window, super::clips::mapped(bounds, inverse))
                    .zip(Rect::covering(self.visible))
                    .map(|(r, visible)| r.intersect(&visible))
            };
            (crop(input.bounds)?, input.page.and_then(crop))
        } else {
            (
                within(window, self.visible)?,
                self.page.and_then(|page| within(window, page)),
            )
        };
        if levels > 0
            && let Some(origin) = origin
        {
            // Guarded capture bands can start inside a read. Keep the
            // original downsample grid, discarding a partial texel in the
            // guard. True viewport edges still determine the mirror.
            let grain = 1_i32 << levels;
            let aligned = |first: i32, base: i32| {
                let phase = first.saturating_sub(base).rem_euclid(grain);
                first.saturating_add(grain.saturating_sub(phase).rem_euclid(grain))
            };
            area.x0 = aligned(area.x0, origin.x0);
            area.y0 = aligned(area.y0, origin.y0);
        }
        (!area.is_empty()).then_some(area)
    }
}

#[derive(Clone, Copy)]
pub(super) struct ReadSource<'a> {
    pub texture: &'a wgpu::Texture,
    pub origin: (i32, i32),
    pub size: (u32, u32),
}

struct ParentRead {
    rect: Rect,
    step: Step,
}

impl ParentRead {
    fn new(input: BackdropInput, area: Rect) -> Self {
        let local = [area.x0, area.y0, area.x1, area.y1].map(crate::convert::i32_to_f32);
        let rect = BackdropInput::footprint(input.map, local)
            .zip(Rect::covering(input.bounds))
            .map(|(r, bounds)| r.intersect(&bounds))
            .filter(|r| !r.is_empty())
            .unwrap_or_default();
        let [a, b, c, d, tx, ty] = input.map;
        let [x, y, ..] = local;
        let [w, h] = float_size(rect_size(rect));
        let step = Step {
            mode: 4,
            map: [a, b, c, d],
            offset: [
                a * x + c * y + tx - crate::convert::i32_to_f32(rect.x0),
                b * x + d * y + ty - crate::convert::i32_to_f32(rect.y0),
            ],
            valid: [0.0, 0.0, w, h],
            ..Step::default()
        };
        Self { rect, step }
    }
}

/// One read of a frame: the target's pixels `rect` covers (window,
/// physical), and the blur they get.
pub(super) struct Read {
    pub rect: Rect,
    /// The blur's sigma at the scaled-down copy, 0 for none.
    pub sigma: f32,
    /// How many times the copy is halved before it is blurred.
    pub levels: u32,
    foreground: Option<Foreground>,
    parent: Option<ParentRead>,
}

fn rect_size(r: Rect) -> (u32, u32) {
    (
        u32::try_from(r.x1.saturating_sub(r.x0)).unwrap_or(0),
        u32::try_from(r.y1.saturating_sub(r.y0)).unwrap_or(0),
    )
}

impl Read {
    pub(super) fn uses_parent(&self) -> bool {
        self.parent.is_some()
    }

    /// The scratch texture its result lands in: the copy goes to the first,
    /// each pass then swaps (two blur passes swap back).
    pub(super) fn result(&self) -> u8 {
        u8::from(self.levels % 2 == 1)
    }

    fn size(&self) -> (u32, u32) {
        rect_size(self.rect)
    }

    /// Its size after `n` halvings.
    fn size_at(&self, n: u32) -> (u32, u32) {
        let (mut w, mut h) = self.size();
        for _ in 0..n {
            (w, h) = (w.div_ceil(2), h.div_ceil(2));
        }
        (w.max(1), h.max(1))
    }

    /// The steps of one Gaussian, shared by backdrop and foreground work.
    fn gaussian(&self, levels: u32, sigma: f32, mut emit: impl FnMut([f32; 2], f32, (u32, u32), (u32, u32))) {
        for level in 0..levels {
            emit(
                [0.0, 0.0],
                0.0,
                self.size_at(level),
                self.size_at(level.saturating_add(1)),
            );
        }
        if sigma > 0.0 {
            let size = self.size_at(levels);
            emit([1.0, 0.0], sigma, size, size);
            emit([0.0, 1.0], sigma, size, size);
        }
    }

    fn passes(&self, mut emit: impl FnMut(Step, (u32, u32))) {
        if let Some(parent) = &self.parent {
            // Copy into scratch 1, then resample into scratch 0. The
            // subsequent blur and its output keep their normal parity.
            emit(parent.step, self.size());
        }
        let Some(fg) = &self.foreground else {
            self.gaussian(self.levels, self.sigma, |dir, sigma, size, out| {
                emit(
                    Step {
                        dir,
                        sigma,
                        size: float_size(size),
                        ..Step::default()
                    },
                    out,
                );
            });
            return;
        };
        let full = self.size();
        let x = crate::convert::i32_to_f32(fg.input.x.saturating_sub(self.rect.x0));
        let y = crate::convert::i32_to_f32(fg.input.y.saturating_sub(self.rect.y0));
        let [w, h] = float_size((fg.input.width, fg.input.height));
        // The copy fills only the source rectangle. The first step reads
        // transparent pixels everywhere else, even in recycled scratch.
        let mut valid = [x, y, x + w, y + h];
        let mut write = |mode, dir, sigma, size, out| {
            emit(
                Step {
                    mode,
                    dir,
                    sigma,
                    size: float_size(size),
                    valid,
                    ..Step::default()
                },
                out,
            );
            let [w, h] = float_size(out);
            valid = [0.0, 0.0, w, h];
        };
        for f in &fg.filters {
            match *f {
                Filter::Blur(sigma) => {
                    let (n, sigma) = levels(physical_sigma(sigma, fg.scale));
                    self.gaussian(n, sigma, |dir, sigma, size, out| write(1, dir, sigma, size, out));
                    if n > 0 {
                        let factor = crate::convert::u32_to_f32(1_u32 << n);
                        write(3, [factor, 0.0], 0.0, self.size_at(n), full);
                    }
                }
                color => {
                    if let Some(pair) = color_filter(color) {
                        write(2, pair, 0.0, full, full);
                    }
                }
            }
        }
    }
}

fn float_size((w, h): (u32, u32)) -> [f32; 2] {
    [crate::convert::u32_to_f32(w), crate::convert::u32_to_f32(h)]
}

/// How a Gaussian of `sigma` (physical) is run: the halvings first, and
/// the sigma left for the passes at that size. A halving is a 2×2 box
/// whose variance (`w²/12`, `w` its full-size width) is part of the blur,
/// so the passes run only what it leaves.
pub(super) fn levels(sigma: f32) -> (u32, f32) {
    if sigma <= MOST_SIGMA {
        // Without downsampling there's no variance to subtract. Squaring
        // a very small positive sigma here would lose the pass entirely.
        return (0, sigma.max(0.0));
    }
    let mut n = 0;
    let mut added = 0.0_f32;
    while n < MOST_LEVELS && sigma / 2.0_f32.powi(i32::try_from(n).unwrap_or(0)) > MOST_SIGMA {
        let w = 2.0_f32.powi(i32::try_from(n).unwrap_or(0).saturating_add(1));
        added += w * w / 12.0;
        n = n.saturating_add(1);
    }
    let left = (sigma * sigma - added).max(0.0).sqrt();
    (n, left / 2.0_f32.powi(i32::try_from(n).unwrap_or(0)))
}

/// Full-resolution reach of a backdrop's taps, including the support of
/// the halvings and the bilinear sample of their result.
pub(super) fn backdrop_reach(sigma: f32) -> f32 {
    let (n, left) = levels(sigma);
    let factor = crate::convert::u32_to_f32(1_u32 << n);
    ((3.0 * left).ceil() + if n > 0 { 3.0 } else { 0.0 }) * factor
}

/// The scratch textures reads land in, the passes' parameters, and the
/// bind groups the blur pipeline reads them through, kept across frames.
pub(super) struct Reads {
    blur: Option<wgpu::ComputePipeline>,
    tiled: Vec<bool>,
    textures: [Option<Texture>; 2],
    /// Reading texture 0 and 1, each with the parameters' buffer.
    groups: [Option<wgpu::BindGroup>; 2],
    /// The buffer generation the groups were made with.
    made: u64,
    steps: super::Scratch,
    /// Each read's range of passes and the dimensions they write.
    ranges: Vec<std::ops::Range<usize>>,
    sizes: Vec<(u32, u32)>,
    words: Vec<u8>,
}

impl Reads {
    fn blur_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> Option<wgpu::ComputePipeline> {
        if !device.features().contains(wgpu::Features::SUBGROUP) {
            return None;
        }
        let storage = match format {
            wgpu::TextureFormat::Rgba8Unorm => "rgba8unorm",
            wgpu::TextureFormat::Bgra8Unorm if device.features().contains(wgpu::Features::BGRA8UNORM_STORAGE) => {
                "bgra8unorm"
            }
            _ => return None,
        };
        let source = format!(
            "{}\n{}",
            super::contract::READ_WGSL,
            include_str!("blur_tile.wgsl").replace("OUTPUT_FORMAT", storage)
        );
        let label = Some("gui tiled gaussian");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        Some(device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label,
            layout: None,
            module: &module,
            entry_point: Some("blur_tile"),
            compilation_options: Default::default(),
            cache: None,
        }))
    }

    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            blur: Self::blur_pipeline(device, format),
            tiled: Vec::new(),
            textures: [None, None],
            groups: [None, None],
            made: u64::MAX,
            steps: super::Scratch::new(device, "gui reads", wgpu::BufferUsages::UNIFORM, 256 * 4),
            ranges: Vec::new(),
            sizes: Vec::new(),
            words: Vec::new(),
        }
    }

    /// Scratch texture `k`, when there is one.
    pub(super) fn texture(&self, k: u8) -> Option<&Texture> {
        self.textures.get(usize::from(k)).and_then(Option::as_ref)
    }

    /// The bytes the scratch textures take.
    pub(super) fn bytes(&self) -> usize {
        self.textures.iter().flatten().map(Texture::bytes).sum()
    }
}

/// Window pixels `r` (x0, y0, x1, y1) as a [`Rect`] within `visible`.
fn within(r: [f32; 4], visible: [f32; 4]) -> Option<Rect> {
    let v = Rect::covering(visible)?;
    let r = Rect::covering(r)?.intersect(&v);
    (!r.is_empty()).then_some(r)
}

impl GpuRenderer {
    /// The draws of `item`, a read (a backdrop, a blended border) of a
    /// chunk whose state slot is `slot` and whose space is moved by `off`
    /// (physical), in a target whose `visible` pixels show: the read,
    /// then the quad showing it. Nothing when it covers no visible pixel.
    #[expect(clippy::too_many_arguments, reason = "the read, its paint state and target")]
    pub(super) fn read_ops(
        &mut self,
        ops: &mut Vec<Op>,
        item: &Item,
        s: f32,
        off: (f32, f32),
        slot: u32,
        target: ReadTarget,
        tint: [f32; 4],
    ) {
        let (bounds, radius, curve, inner, mode, color, sigma, saturate) = match item {
            Item::Backdrop {
                bounds,
                radius,
                curve,
                backdrop,
            } => (
                *bounds,
                *radius,
                *curve,
                None,
                READ_BACKDROP,
                tint,
                backdrop.blur.max(0.0) * s,
                backdrop.saturate.max(0.0),
            ),
            Item::Blended {
                outer,
                outer_radius,
                inner,
                inner_radius,
                curve,
                color,
                blend,
            } => {
                let mode = match blend {
                    Blend::Darken => READ_DARKEN,
                    Blend::Lighten => READ_LIGHTEN,
                    Blend::Normal => return,
                };
                let cut = (!inner.is_empty()).then(|| (phys(*inner, s), radii(*inner_radius, *inner, s)));
                (*outer, *outer_radius, *curve, cut, mode, rgba(*color), 0.0, 1.0)
            }
            _ => return,
        };
        let rect = phys(bounds, s);
        let window = [
            rect[0] + off.0,
            rect[1] + off.1,
            rect[0] + rect[2] + off.0,
            rect[1] + rect[3] + off.1,
        ];
        let parent = target.parent.filter(|_| mode == READ_BACKDROP);
        let (n, sigma) = levels(sigma);
        let Some(area) = target.area(window, parent, n) else {
            return;
        };
        let read = Read {
            rect: area,
            sigma,
            levels: n,
            foreground: None,
            parent: parent.map(|input| ParentRead::new(input, area)),
        };
        let (vw, vh) = read.size_at(n);
        let mut words = Vec::with_capacity(27);
        record::Read {
            slot,
            mode,
            color,
            rect,
            radii: radii(radius, bounds, s),
            inner,
            origin: [crate::convert::i32_to_f32(area.x0), crate::convert::i32_to_f32(area.y0)],
            level: 2.0_f32.powi(i32::try_from(n).unwrap_or(0)),
            saturate,
            curve,
            valid: [crate::convert::u32_to_f32(vw), crate::convert::u32_to_f32(vh)],
        }
        .push(&mut words);
        let Some(at) = self.transient_record(&words) else {
            return;
        };
        let k = u32::try_from(self.fr.reads.len()).unwrap_or(u32::MAX);
        let result = read.result();
        self.fr.reads.push(read);
        ops.push(Op::Read(k));
        push_op(
            ops,
            Op::Quads {
                extra: Extra::Read(result),
                instances: at..at.saturating_add(1),
            },
        );
    }

    /// Read the retained input of a foreground filter into the shared blur
    /// scratch. Its composite in the parent samples the final scratch.
    pub(super) fn foreground_read(
        &mut self,
        layer: u32,
        input: PixelRect,
        output: PixelRect,
        filters: &[Filter],
        scale: f32,
    ) -> Option<(u32, Extra)> {
        let read = Read {
            rect: Rect::covering(super::frame::rect_of(output))?,
            sigma: 0.0,
            levels: 0,
            foreground: Some(Foreground {
                layer,
                input,
                filters: filters.iter().copied().collect(),
                scale,
            }),
            parent: None,
        };
        let mut result = 0;
        read.passes(|_, _| result ^= 1);
        let k = u32::try_from(self.fr.reads.len()).ok()?;
        self.fr.reads.push(read);
        Some((k, Extra::Read(result)))
    }

    /// The scratch textures large enough for this frame's reads, and every
    /// pass's parameters written: before the frame's passes are encoded.
    pub(super) fn prepare_reads(&mut self) -> u64 {
        let reads = &self.fr.reads;
        if reads.is_empty() {
            return 0;
        }
        let stride = usize::try_from(self.uniform_stride).unwrap_or(256);
        let r = &mut self.reads;
        r.ranges.clear();
        r.sizes.clear();
        r.tiled.clear();
        r.words.clear();
        let (mut w, mut h) = (1_u32, 1_u32);
        for read in reads {
            let (rw, rh) = read.size();
            (w, h) = (w.max(rw), h.max(rh));
            if let Some(parent) = &read.parent {
                let (rw, rh) = rect_size(parent.rect);
                (w, h) = (w.max(rw), h.max(rh));
            }
            let first = r.sizes.len();
            read.passes(|values, out| {
                r.sizes.push(out);
                r.tiled
                    .push(values.mode <= 1 && values.sigma > 0.0 && values.sigma <= MOST_SIGMA);
                let at = r.words.len();
                r.words.resize(at.saturating_add(stride), 0);
                for (d, v) in r.words.iter_mut().skip(at).zip(bytemuck::bytes_of(&values)) {
                    *d = *v;
                }
            });
            r.ranges.push(first..r.sizes.len());
        }
        let bytes = r.steps.update(&self.device, &self.queue, &r.words);
        // Grown to the largest read, rounded so a size that moves a little
        // keeps its textures.
        let round = |v: u32| v.div_ceil(256).saturating_mul(256).max(256);
        let max = self.layer_limit;
        let size = (round(w).min(max), round(h).min(max));
        for k in 0..2 {
            let fits = r
                .textures
                .get(k)
                .and_then(Option::as_ref)
                .is_some_and(|t| t.size.0 >= size.0 && t.size.1 >= size.1);
            if !fits {
                if let Some(t) = r.textures.get_mut(k) {
                    *t = Some(super::texture_with_usage(
                        &self.device,
                        &self.queue,
                        &self.layouts.extra,
                        size,
                        self.format,
                        &[],
                        if r.blur.is_some() {
                            wgpu::TextureUsages::STORAGE_BINDING
                        } else {
                            wgpu::TextureUsages::empty()
                        },
                    ));
                }
                r.made = u64::MAX;
                self.bind_groups_made = self.bind_groups_made.saturating_add(1);
            }
        }
        if r.made != r.steps.generation {
            for k in 0..2 {
                let Some(t) = r.textures.get(k).and_then(Option::as_ref) else {
                    continue;
                };
                let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("gui read"),
                    layout: &self.layouts.read,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&t.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &r.steps.buffer,
                                offset: 0,
                                size: wgpu::BufferSize::new(STEP),
                            }),
                        },
                    ],
                });
                if let Some(g) = r.groups.get_mut(k) {
                    *g = Some(group);
                }
                self.bind_groups_made = self.bind_groups_made.saturating_add(1);
            }
            r.made = r.steps.generation;
        }
        bytes
    }

    /// Copy and blur read `k` between passes.
    pub(super) fn encode_read(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        source: Option<ReadSource<'_>>,
        k: u32,
        scissor: Option<Rect>,
    ) {
        let Ok(k) = usize::try_from(k) else { return };
        let Some(read) = self.fr.reads.get(k) else { return };
        let (source, scissor) = if let Some(fg) = &read.foreground {
            (
                self.layers.get(&fg.layer).map(|layer| ReadSource {
                    texture: &layer.texture.texture,
                    origin: (fg.input.x, fg.input.y),
                    size: (fg.input.width, fg.input.height),
                }),
                None,
            )
        } else if read.uses_parent() {
            (source, None)
        } else {
            (source, scissor)
        };
        let rect = read.parent.as_ref().map_or(read.rect, |parent| parent.rect);
        let start = u8::from(read.uses_parent());
        let copied = source.is_some_and(|source| {
            self.copy_read(
                encoder,
                source,
                rect,
                scissor,
                read.sigma <= 0.0 && read.levels == 0,
                start,
            )
        });
        // A parent read with empty bounds still writes a transparent grid.
        if !copied && !read.uses_parent() {
            return;
        }
        let Some(steps) = self.reads.ranges.get(k) else { return };
        let stride = self.uniform_stride;
        // Each pass reads one scratch texture and writes the other.
        let mut at = start;
        let mut pass = |step: usize, out: (u32, u32), at: u8| {
            let (Some(group), Some(dst)) = (
                self.reads.groups.get(usize::from(at)).and_then(Option::as_ref),
                self.reads.texture(at ^ 1),
            ) else {
                return;
            };
            let offset = u32::try_from(u64::try_from(step).unwrap_or(0).saturating_mul(stride)).unwrap_or(0);
            if self.reads.tiled.get(step) == Some(&true)
                && let (Some(pipe), Some(src)) = (&self.reads.blur, self.reads.texture(at))
            {
                let bindings = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("gui blur tile"),
                    layout: &pipe.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &self.reads.steps.buffer,
                                offset: u64::from(offset),
                                size: wgpu::BufferSize::new(STEP),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&dst.view),
                        },
                    ],
                });
                let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("gui blur tile"),
                    ..Default::default()
                });
                compute.set_pipeline(pipe);
                compute.set_bind_group(0, &bindings, &[]);
                compute.dispatch_workgroups(out.0.div_ceil(8), out.1.div_ceil(8), 1);
                return;
            }
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gui read pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dst.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            rp.set_viewport(
                0.0,
                0.0,
                crate::convert::u32_to_f32(out.0),
                crate::convert::u32_to_f32(out.1),
                0.0,
                1.0,
            );
            rp.set_scissor_rect(0, 0, out.0, out.1);
            rp.set_pipeline(&self.pipelines.read);
            rp.set_bind_group(0, group, &[offset]);
            rp.draw(0..3, 0..1);
        };
        for step in steps.clone() {
            if let Some(&out) = self.reads.sizes.get(step) {
                pass(step, out, at);
                at ^= 1;
            }
        }
    }

    fn copy_read(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        source: ReadSource<'_>,
        rect: Rect,
        scissor: Option<Rect>,
        pointwise: bool,
        start: u8,
    ) -> bool {
        let ReadSource { texture, origin, size } = source;
        let target = Rect {
            x0: 0,
            y0: 0,
            x1: i32::try_from(size.0).unwrap_or(i32::MAX),
            y1: i32::try_from(size.1).unwrap_or(i32::MAX),
        };
        let shifted = Rect {
            x0: rect.x0.saturating_sub(origin.0),
            y0: rect.y0.saturating_sub(origin.1),
            x1: rect.x1.saturating_sub(origin.0),
            y1: rect.y1.saturating_sub(origin.1),
        };
        let mut from = shifted.intersect(&target);
        if let Some(s) = scissor {
            if from.intersect(&s).is_empty() {
                // Nothing it draws shows in this part.
                return false;
            }
            if pointwise {
                // A blend reads only the pixels it draws.
                from = from.intersect(&s);
            }
        }
        if from.is_empty() {
            return false;
        }
        let Some(first) = self.reads.texture(start) else {
            return false;
        };
        let (Ok(x), Ok(y), Ok(w), Ok(h), Ok(dx), Ok(dy)) = (
            u32::try_from(from.x0),
            u32::try_from(from.y0),
            u32::try_from(from.x1.saturating_sub(from.x0)),
            u32::try_from(from.y1.saturating_sub(from.y0)),
            u32::try_from(from.x0.saturating_sub(shifted.x0)),
            u32::try_from(from.y0.saturating_sub(shifted.y0)),
        ) else {
            return false;
        };
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &first.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: dx, y: dy, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        true
    }

    pub(super) fn backdrop_boxes(&self, id: crate::scene::ChunkId, off: (f32, f32)) -> impl Iterator<Item = Rect> + '_ {
        self.kept
            .get(&id)
            .into_iter()
            .flat_map(|k| &k.blurs)
            .filter_map(move |b| Rect::covering([b[0] + off.0, b[1] + off.1, b[2] + off.0, b[3] + off.1]))
    }

    /// Canvas damage `rects` grown so that each blurred box it meets lies
    /// whole inside one of them: a blur reads all of its box, and what a
    /// part does not draw again is last frame's result, not what is below.
    pub(super) fn with_reads(
        &self,
        scene: &crate::scene::Scene,
        root: impl Iterator<Item = usize>,
        mut boxes: Vec<Rect>,
        rects: Vec<Rect>,
        screen: Rect,
    ) -> Vec<Rect> {
        let s = scene.scale;
        for i in root.take(if self.blurring == 0 { 0 } else { usize::MAX }) {
            let Some(c) = scene.chunks.get(i) else { continue };
            if self.kept.get(&c.id).is_some_and(|k| !k.blurs.is_empty()) {
                let off = super::frame::offset_of(&scene.properties, c.state.transform, s);
                boxes.extend(self.backdrop_boxes(c.id, off).map(|r| r.intersect(&screen)));
            }
        }
        hold(&boxes, rects, screen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_blur_runs_at_full_size() {
        assert_eq!(levels(0.0), (0, 0.0));
        assert_eq!(levels(3.0), (0, 3.0));
    }

    #[test]
    fn a_large_blur_is_halved_and_keeps_its_variance() {
        // `backdrop-blur-2xl` at 2×: sigma 80.
        let (n, left) = levels(80.0);
        assert_eq!(n, 5);
        assert!(left <= MOST_SIGMA, "{left}");
        // The halvings' variance and the passes' add up to the blur's.
        let mut added = 0.0;
        for i in 0..n {
            let w = 2.0_f32.powi(i32::try_from(i).unwrap() + 1);
            added += w * w / 12.0;
        }
        let scale = 2.0_f32.powi(i32::try_from(n).unwrap());
        let total = added + (left * scale).powi(2);
        assert!((total - 6400.0).abs() < 1.0, "{total}");
    }

    #[test]
    fn a_read_lands_where_its_passes_leave_it() {
        let r = |levels, sigma| Read {
            rect: Rect {
                x0: 0,
                y0: 0,
                x1: 101,
                y1: 50,
            },
            sigma,
            levels,
            foreground: None,
            parent: None,
        };
        assert_eq!(r(0, 0.0).result(), 0);
        assert_eq!(r(0, 2.0).result(), 0);
        assert_eq!(r(3, 2.0).result(), 1);
        assert_eq!(r(1, 2.0).size_at(1), (51, 25));
        let mut steps = 0;
        r(3, 2.0).passes(|_, _| steps += 1);
        assert_eq!(steps, 5);
    }
}
