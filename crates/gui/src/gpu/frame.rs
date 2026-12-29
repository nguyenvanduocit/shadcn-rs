//! A frame on the GPU (ADR-0016): what each effect needs, where each chunk
//! draws, what changed since the canvas was last drawn, and the passes that
//! draw it.
//!
//! **Effects.** An effect gets a layer of its own only when its result
//! cannot be had otherwise: a filter or a mask (they read the group's
//! pixels as one), an opacity below one over primitives that overlap
//! (faded one by one, the overlap would show), a scale or turn of what
//! cannot be drawn through it ([`Through`]; a shadow, an image or a colour
//! glyph is, resampled by itself, once its group shows more than a texture
//! may hold). Otherwise its opacity is multiplied into its primitives
//! ("folded", the property table's effect entry) and they draw straight,
//! a transformed one through its matrix (quads as paths, text from its
//! curves). Which of these an effect is follows what it holds each frame;
//! a layer whose content is what it was is composited as kept, so a fade
//! or a move of a layered group draws none of it again.
//!
//! **Damage.** Each entry of the canvas (a chunk, a layer's composite) has a
//! signature of everything that decides its pixels and the rectangle it
//! covers; an entry whose signature or rectangle changed, appeared or went
//! is damage, old and new rectangles both. The rectangles are merged
//! ([`super::damage::group`]) and only they are drawn, scissored, over what
//! the canvas holds: the background, then every entry that meets them. A
//! layer's texture is drawn again the same way, and what changed in it is
//! the canvas's damage where its composite shows it ([`super::marks`]).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::task::Poll;

use super::batch::Calls;
use super::chunks::{Encoding, Seg, Through, line_and_stops};
use super::clips::{ClipKeys, ClipTree, ENTRY, IDENTITY, KeyTarget, compose, intersect, mapped};
use super::damage::{Rect, group};
use super::marks::{Inner, Mark, Marks as Shows};
use super::path::{self, Paint};
use super::read::{BackdropInput, ReadSource, ReadTarget};
use super::record;
use super::words::Table;
use super::{
    Extra, GpuRenderer, Op, Readback, SLUG, SlugKey, Texture, glyph_matrix, icon_parts, phys, push_op, radii, rgba,
};
use crate::color::Color;
use crate::figure::{Path, PathStyle};
use crate::geometry::Bounds;
use crate::image::Pixels;
use crate::scene::{Changed, ChunkId, Clip, Drawn, EffectNode, Gradient, Item, Marks, PixelRect, Properties, Scene};
use crate::style::{Corners, Filter};
use crate::text::gamma::MaskGamma;
use crate::text::{GlyphKey, Glyphs};

pub(crate) struct Capture {
    out: Option<Pixels>,
    bands: std::collections::VecDeque<(BandRows, Readback)>,
}

impl Capture {
    pub(crate) fn try_finish(&mut self) -> Poll<Option<Pixels>> {
        while let Some((rows, readback)) = self.bands.front() {
            let Poll::Ready(part) = readback.try_read() else {
                return Poll::Pending;
            };
            if part.and_then(|part| rows.copy(&part, self.out.as_mut()?)).is_none() {
                return Poll::Ready(None);
            }
            self.bands.pop_front();
        }
        Poll::Ready(self.out.take())
    }
}

struct BandRows {
    target: std::ops::Range<usize>,
    source: std::ops::Range<usize>,
}

impl BandRows {
    fn copy(&self, part: &Pixels, out: &mut Pixels) -> Option<()> {
        out.data_mut()
            .get_mut(self.target.clone())?
            .copy_from_slice(part.data().get(self.source.clone())?);
        Some(())
    }
}

/// Inputs to a local path, in physical pixels before the draw transform.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ShapeKey {
    Rounded([u32; 8]),
    Band([u32; 8], [u32; 8]),
    Superellipse([u32; 8], [u32; 8], u32),
}

fn contour_key(b: Bounds, r: Corners) -> [u32; 8] {
    [
        b.x,
        b.y,
        b.width,
        b.height,
        r.top_left,
        r.top_right,
        r.bottom_right,
        r.bottom_left,
    ]
    .map(f32::to_bits)
}

/// A box's path is kept while drawn in the last this many frames.
pub(super) const SHAPE_FRAMES: u64 = 8;

/// Layers are kept while used in the last this many frames…
const LAYER_FRAMES: u64 = 120;
/// …and while all of them take at most this many bytes.
const LAYER_BUDGET: usize = 64 << 20;

/// This frame's tables: the clips, stops and curve glyphs paths and curve
/// text read (drawn this frame only).
pub(super) struct FrameData {
    /// Clip entries as [`super::clips`] lays them out, each mapped from
    /// its draw's target and naming the entry of the next clip of its
    /// effective chain; clip 0 is none.
    pub pclips: Vec<f32>,
    pclip_ids: crate::hash::Map<(u32, u32, u32), u32>,
    /// The clips of a walk being written, kept across frames.
    walk: Vec<u32>,
    pub stops: Vec<f32>,
    pub slugs: Vec<f32>,
    /// What lies below, read back by this frame's passes (`read.rs`).
    pub reads: Vec<super::read::Read>,
}

impl Default for FrameData {
    fn default() -> Self {
        Self {
            pclips: vec![0.0; ENTRY],
            pclip_ids: crate::hash::Map::default(),
            walk: Vec::new(),
            stops: Vec::new(),
            slugs: Vec::new(),
            reads: Vec::new(),
        }
    }
}

impl FrameData {
    /// Empty for a new frame, its memory kept.
    pub(super) fn reset(&mut self) {
        self.pclips.clear();
        self.pclips.resize(ENTRY, 0.0);
        self.pclip_ids.clear();
        self.stops.clear();
        self.slugs.clear();
        self.reads.clear();
    }

    /// The entry of clip `id`'s walk for a target in the space of
    /// transform `until`, which `to_canvas` maps to the canvas, up to its
    /// first clip at depth `stop` or less (the target's output clip's):
    /// its walk ([`ClipTree::step`]) followed up to the first clip already
    /// written for that target, then each clip written from there down,
    /// after the one it steps to.
    pub(super) fn pclip(
        &mut self,
        tree: &ClipTree,
        id: u32,
        (until, stop): (u32, u32),
        to_canvas: impl FnOnce() -> Option<[f32; 6]>,
    ) -> u32 {
        // Up to the target's output clip ([`ClipTree::key_in`]).
        let ends = |at: u32| at == 0 || tree.depth(at) <= stop;
        if ends(id) {
            return 0;
        }
        if let Some(e) = self.pclip_ids.get(&(id, until, stop)) {
            return *e;
        }
        let to = to_canvas();
        let own = super::clips::own_grid(to);
        let mut walk = std::mem::take(&mut self.walk);
        walk.clear();
        let mut at = id;
        let mut next = loop {
            if ends(at) {
                break 0;
            }
            if let Some(e) = self.pclip_ids.get(&(at, until, stop)) {
                break *e;
            }
            walk.push(at);
            at = tree.step(at, own);
        };
        for &c in walk.iter().rev() {
            let mut entry = tree.entry_in(c, to);
            entry[16] = f32::from_bits(next);
            next = u32::try_from(self.pclips.len() / ENTRY).unwrap_or(0);
            self.pclips.extend_from_slice(&entry);
            self.pclip_ids.insert((c, until, stop), next);
        }
        self.walk = walk;
        next
    }
}

/// The property tables (`props` in `shaders.wgsl`), kept across frames:
/// each state slot's transform, clip and effect, each transform's offset,
/// each clip's rectangle and radii, each effect's folded opacity and slide
/// (physical). A frame planned whole writes them whole; a frame planned
/// from what changed writes the entries that did, and only they go up.
#[derive(Clone, Default, PartialEq)]
pub(super) struct Tables {
    slot_states: Vec<[u32; 4]>,
    transforms: Vec<[f32; 2]>,
    clips: Vec<[f32; ENTRY]>,
    effects: Vec<[f32; 2]>,
    /// Where each table started when last laid out whole (vec4s), and the
    /// slots it was laid out for: entries are patched in place while the
    /// shape holds.
    laid: Option<([u32; 4], u32)>,
}

impl Tables {
    /// Where each table starts (vec4s) for `slots` state slots: slots,
    /// transforms, clips, effects, each rounded up, so that an entry more
    /// or less moves no other table.
    fn bases(&self, slots: u32) -> ([u32; 4], u32) {
        let n = u32::try_from(self.slot_states.len())
            .unwrap_or(u32::MAX)
            .max(slots)
            .div_ceil(256)
            .saturating_mul(256);
        let len = |v: usize| {
            u32::try_from(v)
                .unwrap_or(u32::MAX)
                .div_ceil(64)
                .max(1)
                .saturating_mul(64)
        };
        let t = len(self.transforms.len());
        let c = len(self.clips.len());
        (
            [
                0,
                n,
                n.saturating_add(t),
                n.saturating_add(t).saturating_add(c.saturating_mul(PCLIP_VEC4S)),
            ],
            n,
        )
    }

    /// The tables as words, laid out at `bases` with `n` slots.
    fn words(&self, bases: [u32; 4], n: u32) -> Vec<u32> {
        let mut words = Vec::with_capacity(usize::try_from(bases[3]).unwrap_or(0).saturating_mul(4));
        for i in 0..usize::try_from(n).unwrap_or(0) {
            words.extend(self.slot_states.get(i).copied().unwrap_or([0; 4]));
        }
        let pad = |words: &mut Vec<u32>, to: u32| {
            let to = usize::try_from(to).unwrap_or(0).saturating_mul(4);
            words.resize(to.max(words.len()), 0);
        };
        for [x, y] in &self.transforms {
            words.extend([x.to_bits(), y.to_bits(), 0, 0]);
        }
        pad(&mut words, bases[2]);
        for c in &self.clips {
            words.extend(c.map(f32::to_bits));
        }
        pad(&mut words, bases[3]);
        for [fold, slide] in &self.effects {
            words.extend([fold.to_bits(), slide.to_bits(), 0, 0]);
        }
        let e = u32::try_from(self.effects.len())
            .unwrap_or(u32::MAX)
            .div_ceil(64)
            .max(1)
            .saturating_mul(64);
        pad(&mut words, bases[3].saturating_add(e));
        words
    }

    /// Bring `table` up to these tables for `slots` slots: the entries
    /// patched, or all of it when its shape changed; the bytes written, and
    /// where each table starts.
    fn upload(&mut self, table: &mut Table, device: &wgpu::Device, queue: &wgpu::Queue, slots: u32) -> (u64, [u32; 4]) {
        let (bases, n) = self.bases(slots);
        if self.laid == Some((bases, n)) {
            return (table.flush(queue), bases);
        }
        let words = self.words(bases, n);
        self.laid = Some((bases, n));
        (table.upload(device, queue, &words), bases)
    }

    /// Write `words` at vec4 `at` of the table laid out, or lay it out
    /// again when it does not hold it.
    fn patch(&mut self, table: &mut Table, at: Option<u32>, words: &[u32]) {
        let Some(at) = at else { return };
        if self.laid.is_some() && !table.patch(usize::try_from(at).unwrap_or(usize::MAX).saturating_mul(4), words) {
            self.laid = None;
        }
    }

    /// Lay the tables out again at the next upload (what the GPU holds is
    /// not what they say).
    fn relay(&mut self) {
        self.laid = None;
    }

    fn base(&self, k: usize) -> Option<u32> {
        self.laid.and_then(|(b, _)| b.get(k).copied())
    }

    /// State slot `slot` paints under `state`.
    pub(super) fn set_slot(&mut self, table: &mut Table, slot: u32, state: [u32; 4]) {
        let Ok(i) = usize::try_from(slot) else { return };
        if self.slot_states.len() <= i {
            self.slot_states.resize(i.saturating_add(1), [0; 4]);
        }
        if let Some(s) = self.slot_states.get_mut(i) {
            *s = state;
        }
        let inside = self.laid.is_some_and(|(_, n)| slot < n);
        if inside {
            self.patch(table, Some(slot), &state);
        } else {
            self.laid = None;
        }
    }

    fn set_transform(&mut self, table: &mut Table, id: u32, offset: [f32; 2]) {
        let Some(t) = usize::try_from(id).ok().and_then(|i| self.transforms.get_mut(i)) else {
            return;
        };
        *t = offset;
        let at = self.base(1).map(|b| b.saturating_add(id));
        self.patch(table, at, &[offset[0].to_bits(), offset[1].to_bits(), 0, 0]);
    }

    fn set_clip(&mut self, table: &mut Table, id: u32, clip: [f32; ENTRY]) {
        let Some(c) = usize::try_from(id).ok().and_then(|i| self.clips.get_mut(i)) else {
            return;
        };
        *c = clip;
        let at = self.base(2).map(|b| b.saturating_add(id.saturating_mul(PCLIP_VEC4S)));
        self.patch(table, at, &clip.map(f32::to_bits));
    }

    fn set_effect(&mut self, table: &mut Table, id: u32, [fold, slide]: [f32; 2]) {
        let Some(e) = usize::try_from(id).ok().and_then(|i| self.effects.get_mut(i)) else {
            return;
        };
        *e = [fold, slide];
        let at = self.base(3).map(|b| b.saturating_add(id));
        self.patch(table, at, &[fold.to_bits(), slide.to_bits(), 0, 0]);
    }

    /// Every table written from `scene` and `plan` (a frame planned whole),
    /// to go up whole.
    fn write_whole(
        &mut self,
        scene: &Scene,
        plan: &Plan,
        kept: &crate::hash::Map<ChunkId, super::chunks::Kept>,
        tree: &ClipTree,
    ) {
        let props = &scene.properties;
        let s = scene.scale;
        self.transforms = props.transforms.iter().map(|t| transform_entry(t, s)).collect();
        self.clips = tree.entries().collect();
        self.effects = plan.fx.iter().map(|f| [f.fold, f.slide]).collect();
        for c in &scene.chunks {
            if let Some(k) = kept.get(&c.id) {
                let Ok(i) = usize::try_from(k.slot) else { continue };
                if self.slot_states.len() <= i {
                    self.slot_states.resize(i.saturating_add(1), [0; 4]);
                }
                if let Some(slot) = self.slot_states.get_mut(i) {
                    *slot = [c.state.transform, c.state.clip, c.state.effect, 0];
                }
            }
        }
        self.laid = None;
    }
}

fn transform_entry(t: &crate::scene::TransformNode, s: f32) -> [f32; 2] {
    [t.offset.0 * s, t.offset.1 * s]
}

use super::clips::ENTRY_VEC4S as PCLIP_VEC4S;

/// A text-through mask to draw: into chunk `chunk`'s mask `k`.
pub(super) struct MaskJob {
    pub chunk: ChunkId,
    pub k: u32,
    pub origin: (i32, i32),
    pub size: (u32, u32),
    pub ops: Vec<Op>,
}

/// A layer kept: its texture, the signature of what it holds (0: never
/// kept, drawn whole each time) and that entry by entry.
pub(super) struct CachedLayer {
    pub texture: Texture,
    content: u64,
    shows: Arc<Shows>,
    used: u64,
}

/// A layer texture no effect holds, kept for the next that wants one of
/// its size (issue 995): taken by size alone, whoever owned it, as
/// Impeller's render-target cache hands a texture to any request of the
/// same description. Every layer texture is in the renderer's format, so
/// the size is the whole description. It holds nothing worth keeping: a
/// layer pass clears what it draws into.
///
/// A spare ages by frames while frames are drawn and by the clock while
/// the renderer rests ([`GpuRenderer::rest`]): a renderer that draws no
/// frame would otherwise hold it for ever (failure class 46).
pub(super) struct SpareLayer {
    pub texture: Texture,
    /// The last frame an effect composited it.
    used: u64,
    /// The effect that last held it (ties between spares break on it).
    effect: u32,
    /// When the renderer was first at rest with it.
    rested: Option<std::time::Instant>,
}

/// How long a spare layer texture is kept once the renderer rests: as long
/// as the display's ticks run on with nothing to draw
/// (`gui_display::IDLE`), so an overlay closed and another opened in one
/// burst of use share a texture, and an app at rest holds none.
pub(crate) const SPARE_REST: std::time::Duration = std::time::Duration::from_millis(500);

/// What a frame decided for an effect.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fx {
    layered: bool,
    has_blur: bool,
    /// The opacity of it and of the effects above it up to the first with
    /// a layer, multiplied into what it holds.
    fold: f32,
    /// How far along its room its box's background is.
    slide: f32,
    /// Shows nothing (no opacity, no region).
    skip: bool,
    /// Its own opacity is below one and folded into what it holds.
    folded: bool,
}

impl Default for Fx {
    fn default() -> Self {
        Self {
            layered: false,
            has_blur: false,
            fold: 1.0,
            slide: 0.0,
            skip: false,
            folded: false,
        }
    }
}

/// Where a chunk draws: into the canvas (effect 0) or a layer, from its
/// kept records, or through a matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Route {
    Skip,
    Quads { target: u32 },
    Matrix { target: u32, m: [f32; 6] },
}

impl Route {
    /// The layer (0: the canvas) it draws into, if it draws.
    fn target(self) -> Option<u32> {
        match self {
            Self::Skip => None,
            Self::Quads { target } | Self::Matrix { target, .. } => Some(target),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Chunk(usize),
    Layer(u32),
}

/// What names entry `e` from frame to frame.
fn entry_key(scene: &Scene, e: Entry) -> u64 {
    match e {
        Entry::Chunk(i) => scene.chunks.get(i).map_or(0, |c| c.id.get()),
        Entry::Layer(l) => {
            let mut h = DefaultHasher::new();
            (l, 0x1a7e_u32).hash(&mut h);
            h.finish()
        }
    }
}

/// Where an entry is: the canvas's at a position, or in a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryAt {
    None,
    Root(usize),
    Layer(u32),
}

struct LayerPlan {
    entries: Vec<Entry>,
    children: Vec<u32>,
    /// The source bounds before including nested layers' filter outsets.
    base: PixelRect,
    region: PixelRect,
    blur: u32,
    /// Its map into the layer it composites into (or the canvas).
    m: Option<[f32; 6]>,
    content: u64,
    /// What `content` signs, entry by entry, in its texture's pixels.
    shows: Arc<Shows>,
    /// The layer it composites into (0: the canvas), and where its entry is.
    outer: u32,
    place: EntryAt,
    /// Its output clip ([`crate::scene::EffectNode::clip`]): where its
    /// walks end, and what clips its composite.
    clip: u32,
    /// Its walks' keys, kept while it is ([`ClipTree::key_in`]).
    keys: ClipKeys,
}

impl Plan {
    /// What was decided for effect `e`.
    fn fx_of(&self, e: u32) -> Fx {
        usize::try_from(e)
            .ok()
            .and_then(|e| self.fx.get(e))
            .copied()
            .unwrap_or_default()
    }
}

/// A frame's decisions, kept across frames: a frame planned from what
/// changed ([`GpuRenderer::replan`]) visits only the chunks, effects and
/// layers that it reaches through the indexes here.
pub(super) struct Plan {
    fx: Vec<Fx>,
    routes: Vec<Route>,
    root: Vec<Entry>,
    layers: crate::hash::Map<u32, LayerPlan>,
    /// The canvas's entries.
    shown: Vec<Shown>,
    /// Each chunk's effects, innermost first, and the chunks under each
    /// effect (anywhere in their chains).
    chains: Vec<Vec<u32>>,
    members: Vec<Vec<usize>>,
    /// Where each chunk's entry is.
    place: Vec<EntryAt>,
    /// The chunks planned: their ids and states.
    ids: Vec<ChunkId>,
    states: Vec<crate::scene::State>,
    /// The chunks drawn under each transform and effect (their state).
    by_transform: crate::hash::Map<u32, Vec<usize>>,
    by_effect: crate::hash::Map<u32, Vec<usize>>,
    /// What each layer's texels read ([`ClipKeys`]), by what was read: the
    /// layers whose keys walked each clip, and those whose keys composed
    /// through each transform. A layer is drawn again when anything it
    /// read changes. An index may name a layer that read it once and no
    /// longer does (its keys then have nothing of it to forget), never
    /// miss one that does.
    clip_readers: crate::hash::Map<u32, Vec<u32>>,
    through_readers: crate::hash::Map<u32, Vec<u32>>,
    /// The canvas's entries under each clip (a chunk's, or a layer's
    /// composite under its output clip), keyed again ([`Shown::rev`]): a
    /// clip changing signs no chunk.
    by_clip: crate::hash::Map<u32, Vec<usize>>,
    /// The chunks showing canvases, and what their tiles were at.
    canvases: Vec<(usize, u64)>,
    /// Effects folded (devtools).
    folded: usize,
    /// What it was planned for.
    scale: u32,
    viewport: PixelRect,
    /// Chunks, effects, layers, transforms and clips met in a frame.
    seen: Marks,
    seen_fx: Marks,
    seen_t: Marks,
    /// Each transform's own part of the space it makes ([`space_of`]):
    /// a frame tells the transforms that moved what lies under them from
    /// those moved with what lies above.
    spaces: Vec<(u32, [u32; 5])>,
    /// The chunks a frame reaches ([`GpuRenderer::replan`]), kept so a
    /// frame that reaches as many allocates nothing for them.
    dirty: Vec<usize>,
}

/// Transform `t`'s parent and its own matrix (bits; all ones for none):
/// what a clip under it, read from a space above it, moves with.
fn space_of(props: &Properties, t: u32) -> (u32, [u32; 5]) {
    let n = props.transform(t);
    let m = n.matrix.map_or([u32::MAX; 5], |g| {
        [g.origin.0, g.origin.1, g.scale.0, g.scale.1, g.rotate].map(f32::to_bits)
    });
    (n.parent, m)
}

/// Layer `lp`'s output clip in the index of the canvas entries a clip's
/// change reaches: composited on the canvas, its entry is keyed again
/// (in a layer, that layer's keys read it, [`Plan::clip_readers`]). The
/// index may name more than a clip reaches now (an output clip changed
/// leaves the old one's), never less.
fn index_output_clip(by_clip: &mut crate::hash::Map<u32, Vec<usize>>, lp: &LayerPlan) {
    if lp.clip == 0 {
        return;
    }
    if let EntryAt::Root(k) = lp.place {
        let list = by_clip.entry(lp.clip).or_default();
        if !list.contains(&k) {
            list.push(k);
        }
    }
}

/// `l` among the readers of `id` (once).
fn index_reader(readers: &mut crate::hash::Map<u32, Vec<u32>>, id: u32, l: u32) {
    let list = readers.entry(id).or_default();
    if !list.contains(&l) {
        list.push(l);
    }
}

/// The contract of an output clip ([`crate::scene::EffectNode::clip`]):
/// every clip a chunk of layer `l` is drawn under is it or lies in it. A
/// pass into the layer walks each chain up to the first clip as shallow
/// (its depth), so a chain off to another branch would lose the clips it
/// has there. Checked in debug builds and under `GUI_COLD_CHECK`.
fn check_output_clip(scene: &Scene, plan: &Plan, l: u32) {
    let props = &scene.properties;
    let Some(o) = plan.layers.get(&l).map(|lp| lp.clip).filter(|o| *o != 0) else {
        return;
    };
    let members = usize::try_from(l).ok().and_then(|e| plan.members.get(e));
    for &i in members.into_iter().flatten() {
        let Some(c) = scene.chunks.get(i) else { continue };
        let mut at = c.state.clip;
        let mut steps = 0_usize;
        while at != 0 && at != o && steps <= props.clips.len() {
            steps = steps.saturating_add(1);
            at = usize::try_from(at)
                .ok()
                .and_then(|a| props.clips.get(a))
                .map_or(0, |n| n.parent);
        }
        assert!(
            at == o,
            "chunk {:?} is drawn in layer {l} under clip {}, which does not lie in the layer's output clip {o}: \
             an effect's output clip must be a clip every clip of what it holds lies in",
            c.id,
            c.state.clip
        );
    }
}

/// A canvas entry as planned: its key, the signature of what it draws
/// (its own and the key before it), the revision of the clip chain it
/// draws under ([`ClipTree::rev`]) and the pixels it may touch, cut to
/// what that chain keeps. A change of any is damage.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shown {
    key: u64,
    sig: u64,
    rev: u64,
    rect: Option<Rect>,
    /// A layer's: what it holds.
    inner: Option<Inner>,
}

impl Shown {
    /// What a later frame compares it by.
    fn mark(&self) -> Mark {
        let mut h = DefaultHasher::new();
        (self.sig, self.rev).hash(&mut h);
        Mark {
            key: self.key,
            sig: h.finish(),
            rect: self.rect.unwrap_or_default(),
            inner: self.inner.clone(),
        }
    }
}

/// Where a pass draws.
#[derive(Clone, Copy, Debug)]
enum PassTarget {
    Canvas,
    Layer(u32),
    BackdropLayer(u32),
    Mask(ChunkId, u32),
    /// The window's frame, the canvas copied onto it first.
    Blit,
    Surface,
    /// The view [`GpuRenderer::submit`] is given.
    External,
    /// A canvas tile (`gpu::world`), a texture of the chunk store.
    Tile(crate::chunk::TextureId),
}

struct PassPlan {
    target: PassTarget,
    /// The map from its target's space to the canvas's, which clip
    /// entries map from (a layer's under a scale or turn).
    to_canvas: [f32; 6],
    /// A layer's: its output clip's depth, where its draws' clip chains
    /// end ([`super::clips::ClipTree::depth`]); 0 for any other target.
    stop: u32,
    origin: (i32, i32),
    size: (u32, u32),
    clear: Option<wgpu::Color>,
    parts: Vec<(Option<Rect>, Vec<Op>)>,
}

/// `push_op`, and into `log` (when the batching measure is on) what the draw
/// covers, so it stays level with `ops`.
fn push_logged(ops: &mut Vec<Op>, log: &mut Option<super::batch::PartDraws>, op: Op, rect: Option<Rect>) {
    let before = ops.len();
    push_op(ops, op);
    if let Some(log) = log {
        log.mirror(ops, before, rect);
    }
}

/// The GPU calls a submit encoded: in every pass of it, and in the canvas
/// pass alone (not the passes nested in it), so a count is only compared
/// with one over the same scope.
#[derive(Clone, Copy, Default)]
struct Encoded {
    all: Calls,
    canvas: Calls,
}

/// The calls one pass encoded itself, and those of the passes nested in it.
#[derive(Clone, Copy, Default)]
struct PassCalls {
    own: Calls,
    nested: Calls,
}

impl PassCalls {
    /// Both.
    fn total(self) -> Calls {
        let mut all = self.own;
        all.add(self.nested);
        all
    }
}

struct PassTargets<'a> {
    surface: Option<&'a wgpu::TextureView>,
    external: Option<&'a wgpu::Texture>,
    external_view: Option<&'a wgpu::TextureView>,
    backdrops: crate::hash::Map<u32, (&'a PassPlan, u32)>,
}

/// What a frame's passes reuse: each chunk's draws (a range of `flat`),
/// each layer's composite. Emptied as a frame begins, kept for its room.
#[derive(Default)]
struct Built {
    ops: crate::hash::Map<usize, std::ops::Range<usize>>,
    flat: Vec<Op>,
    composites: crate::hash::Map<u32, Option<Composite>>,
}

#[derive(Clone)]
struct Composite {
    backdrop_layer: Option<u32>,
    read: Option<u32>,
    draw: Op,
}

impl Composite {
    fn push(self, ops: &mut Vec<Op>) {
        if let Some(layer) = self.backdrop_layer {
            ops.push(Op::BackdropLayer(layer));
        }
        if let Some(read) = self.read {
            ops.push(Op::Read(read));
        }
        push_op(ops, self.draw);
    }
}

impl Built {
    fn clear(&mut self) {
        self.ops.clear();
        self.flat.clear();
        self.composites.clear();
    }
}

/// The most op and part lists [`FrameWork`] keeps for the next frame: what
/// a burst of passes made past it is let go.
const SPARE_LISTS: usize = 64;

/// What a frame is planned, passed and uploaded in, kept across frames for
/// its room (ENGINE-COMMIT; GPUI's frames swapped and cleared,
/// `references/zed/crates/gpui/src/scene.rs:68-80`): a steady frame,
/// moving or not, allocates nothing of its own. Each buffer is by place
/// within one frame only and emptied before it is filled, so nothing of
/// the frame before is read.
#[derive(Default)]
pub(super) struct FrameWork {
    /// [`GpuRenderer::replan`]'s lists.
    effects: Vec<u32>,
    clip_stale: Vec<u32>,
    stale: Vec<u32>,
    moved: Vec<u32>,
    layer_ids: Vec<u32>,
    roots: Vec<usize>,
    rekey: Vec<usize>,
    /// A frame's damage, given back once it is drawn.
    rects: Vec<Rect>,
    /// The passes drawn last, emptied, and the part and op lists they held.
    passes: Vec<PassPlan>,
    parts: Vec<Vec<(Option<Rect>, Vec<Op>)>>,
    ops: Vec<Vec<Op>>,
    built: Built,
    /// One entry's draws, as they are put into a part.
    entry: Vec<Op>,
    /// A transient record's words, and an item's own record in it.
    words: Vec<u32>,
    encoding: Encoding,
    /// The globals being laid out, and a table's floats as bytes.
    globals: Vec<u8>,
    bytes: Vec<u8>,
}

impl FrameWork {
    /// An empty op list, one a frame before held if any.
    fn ops(&mut self) -> Vec<Op> {
        self.ops.pop().unwrap_or_default()
    }

    /// An empty part list, one a frame before held if any.
    fn parts(&mut self) -> Vec<(Option<Rect>, Vec<Op>)> {
        self.parts.pop().unwrap_or_default()
    }

    /// `passes`, drawn, back into the lists the next frame takes.
    fn recycle(&mut self, passes: &mut Vec<PassPlan>) {
        for mut pass in passes.drain(..) {
            for (_, mut ops) in pass.parts.drain(..) {
                if self.ops.len() < SPARE_LISTS {
                    ops.clear();
                    self.ops.push(ops);
                }
            }
            if self.parts.len() < SPARE_LISTS {
                self.parts.push(pass.parts);
            }
        }
    }
}

/// `floats` as bytes, into `out`.
fn floats_into(floats: &[f32], out: &mut Vec<u8>) {
    out.clear();
    out.extend(floats.iter().flat_map(|f| f.to_ne_bytes()));
}

pub(super) fn pixel_rect(r: PixelRect) -> [f32; 4] {
    [
        crate::convert::i32_to_f32(r.x),
        crate::convert::i32_to_f32(r.y),
        crate::convert::u32_to_f32(r.width),
        crate::convert::u32_to_f32(r.height),
    ]
}

/// `r` as x0, y0, x1, y1.
pub(super) fn rect_of(r: PixelRect) -> [f32; 4] {
    let p = pixel_rect(r);
    [p[0], p[1], p[0] + p[2], p[1] + p[3]]
}

/// `r` inside `within`, never empty.
fn clamp_rect(r: PixelRect, within: PixelRect) -> PixelRect {
    let right = |q: PixelRect| q.x.saturating_add(i32::try_from(q.width).unwrap_or(i32::MAX));
    let bottom = |q: PixelRect| q.y.saturating_add(i32::try_from(q.height).unwrap_or(i32::MAX));
    let (x, y) = (r.x.max(within.x), r.y.max(within.y));
    let (x1, y1) = (right(r).min(right(within)), bottom(r).min(bottom(within)));
    PixelRect {
        x,
        y,
        width: u32::try_from(x1.saturating_sub(x)).unwrap_or(0).max(1),
        height: u32::try_from(y1.saturating_sub(y)).unwrap_or(0).max(1),
    }
}

/// Give the filter its transparent halo within the texture limit.
fn outset_pixels(region: PixelRect, by: u32, max: u32) -> PixelRect {
    let x = by.min(max.saturating_sub(region.width) / 2);
    let y = by.min(max.saturating_sub(region.height) / 2);
    PixelRect {
        x: region.x.saturating_sub(i32::try_from(x).unwrap_or(i32::MAX)),
        y: region.y.saturating_sub(i32::try_from(y).unwrap_or(i32::MAX)),
        width: region.width.saturating_add(x.saturating_mul(2)),
        height: region.height.saturating_add(y.saturating_mul(2)),
    }
}

fn pixel_bounds(r: Rect) -> PixelRect {
    PixelRect {
        x: r.x0,
        y: r.y0,
        width: r.x1.abs_diff(r.x0),
        height: r.y1.abs_diff(r.y0),
    }
}

/// What of the canvas to draw: `rects` merged; all of `screen` for a
/// canvas made anew, or one drawn whole (`whole`) when anything changed.
fn whole_or(mut rects: Vec<Rect>, screen: Rect, whole: bool, fresh: bool) -> Vec<Rect> {
    if fresh || (whole && rects.iter().any(|r| !r.intersect(&screen).is_empty())) {
        rects.clear();
        rects.push(screen);
        return rects;
    }
    if whole {
        rects.clear();
        return rects;
    }
    group(rects, screen)
}

/// Effect `id`'s fold and whether it shows nothing, from `fx` (its own
/// decision, not yet folded, and its parent's, folded).
fn folded_by(props: &Properties, fx: &[Fx], id: u32) -> (f32, bool) {
    let node = props.effect(id);
    let parent = node.map_or(0, |n| n.parent);
    let up = usize::try_from(parent).ok().and_then(|p| fx.get(p)).copied();
    let me = usize::try_from(id)
        .ok()
        .and_then(|i| fx.get(i))
        .copied()
        .unwrap_or_default();
    let fold = if me.layered {
        1.0
    } else {
        node.map_or(1.0, |n| n.opacity) * up.map_or(1.0, |f| f.fold)
    };
    (fold, me.skip || up.is_some_and(|f| f.skip))
}

fn hash_f(h: &mut DefaultHasher, v: &[f32]) {
    for f in v {
        f.to_bits().hash(h);
    }
}

pub(super) fn offset_of(props: &Properties, transform: u32, s: f32) -> (f32, f32) {
    let o = props.transform(transform).offset;
    (o.0 * s, o.1 * s)
}

fn round_layer(size: (u32, u32)) -> (u32, u32) {
    // Sizes in steps of 128 pixels, so a group that grows keeps its texture.
    let round = |v: u32| v.div_ceil(128).saturating_mul(128).max(128);
    (round(size.0), round(size.1))
}

/// The raster's first row and the exclusive end of the rows to keep.
/// Leave reads that fit intact, overlapping the next raster at the cut.
/// Oversized domains borrow guard rows on either side of each output part.
fn capture_band(reads: &[std::ops::Range<u32>], top: u32, height: u32, size: u32, guard: u32) -> (u32, u32) {
    let crossing = |y| reads.get(reads.partition_point(|r| r.end <= y)).filter(|r| r.start < y);
    let read_top = if crossing(top).is_some() {
        top.saturating_sub(guard)
    } else {
        top
    };
    let end = read_top.saturating_add(size).min(height);
    let keep_end = crossing(end).map_or(end, |r| {
        if r.start > top {
            r.start
        } else {
            end.saturating_sub(guard)
        }
    });
    (read_top, keep_end)
}

impl GpuRenderer {
    /// Ready for a frame: the text settings, this frame's tables and the
    /// images kept chunks show.
    fn begin(&mut self, text: &mut Glyphs) {
        self.age_slugs(crate::clock::current_nanos());
        self.sync_text(text);
        self.fr.reset();
        self.data.begin();
        self.pump_raster(text);
        for key in self.image_refs.keys() {
            self.images.touch(key);
        }
    }

    /// What effect `id` needs, holding chunks `list`: a layer, or its
    /// opacity folded, or nothing shown (its fold is set later).
    fn effect_fx(
        &mut self,
        scene: &Scene,
        id: u32,
        list: &[usize],
        chains: &[Vec<u32>],
        viewport: PixelRect,
    ) -> Option<Fx> {
        let node = scene.properties.effect(id)?;
        let skip = node.opacity <= 0.0 || node.region.is_none();
        let has_blur = node.blur_motion || node.filters.has_blur();
        let mut layered = node.blur_motion || node.filters.has_operations() || node.mask.is_some();
        if node.transformed && !layered {
            let shown = self.shown_region(&scene.properties, node, viewport);
            let fits = shown.width <= self.layer_limit && shown.height <= self.layer_limit;
            // What a layer is made for: resampled ones too while it fits.
            let least = if fits { Through::Sampled } else { Through::Layer };
            layered = list
                .iter()
                .filter_map(|i| self.kept.get(&scene.chunks.get(*i)?.id))
                .any(|kept| kept.through >= least);
        }
        let mut folded = false;
        if node.opacity < 1.0 && !layered && !skip {
            layered = self.overlapping(scene, id, list, chains);
            folded = !layered;
        }
        Some(Fx {
            layered,
            has_blur,
            fold: 1.0,
            slide: node.slide,
            skip,
            folded,
        })
    }

    /// Where chunk `c` (its effects `chain`) draws, by `fx`.
    fn route(&self, scene: &Scene, c: &crate::scene::Chunk, chain: &[u32], fx: &[Fx]) -> Route {
        let fx_of = |e: u32| {
            usize::try_from(e)
                .ok()
                .and_then(|e| fx.get(e))
                .copied()
                .unwrap_or_default()
        };
        if !self.kept.contains_key(&c.id) || chain.iter().any(|e| fx_of(*e).skip) {
            return Route::Skip;
        }
        // The innermost effect with a layer (the chain runs inside out).
        let target = chain.iter().copied().find(|e| fx_of(*e).layered).unwrap_or(0);
        let props = &scene.properties;
        let until = props.effect(target).map_or(0, |n| n.transform);
        match compose(props, c.state.transform, until) {
            None => Route::Quads { target },
            Some(m) => Route::Matrix { target, m },
        }
    }

    /// What of effect `node`'s region `viewport` shows (in the effect's own
    /// space), its blur's input included: all of a region no larger than
    /// `viewport`, so that a layer keeps its texels as it moves.
    fn shown_region(&self, props: &Properties, node: &EffectNode, viewport: PixelRect) -> PixelRect {
        let region = node.region.unwrap_or_default();
        if region.width <= viewport.width && region.height <= viewport.height {
            return region;
        }
        let visible = compose(props, node.transform, 0)
            .and_then(path::invert)
            .and_then(|m| Rect::covering(mapped(rect_of(viewport), m)))
            .map_or(viewport, pixel_bounds);
        let margin = super::read::blur_input_margin(&node.filters);
        clamp_rect(region, outset_pixels(visible, margin, self.layer_limit))
    }

    /// Layer `l`'s region and map into the layer `outer` it composites into.
    fn layer_shape(&self, scene: &Scene, l: u32, outer: u32, viewport: PixelRect) -> (PixelRect, Option<[f32; 6]>) {
        let props = &scene.properties;
        let max = self.layer_limit;
        let node = props.effect(l);
        // Effect metadata travels with the commit. Bound its backing texture
        // here, after composition has placed the group for this refresh.
        let region = node.map_or_else(PixelRect::default, |n| self.shown_region(props, n, viewport));
        let region = if region.width > max || region.height > max {
            clamp_rect(region, viewport)
        } else {
            region
        };
        let until = props.effect(outer).map_or(0, |n| n.transform);
        (region, node.and_then(|n| compose(props, n.transform, until)))
    }

    /// The hash of what the canvases kept chunk `k` shows hold now.
    fn canvas_revision(&self, k: &super::chunks::Kept) -> u64 {
        let mut h = DefaultHasher::new();
        for key in &k.canvases {
            self.world.revision(*key).hash(&mut h);
        }
        h.finish()
    }

    /// Decide every effect and chunk of `scene` (prepared), seen through
    /// `viewport`.
    #[expect(clippy::too_many_lines, reason = "the frame's decisions, in order")]
    fn plan(&mut self, scene: &Scene, viewport: PixelRect) -> Plan {
        let props = &scene.properties;
        let n_fx = props.effects.len();
        let mut members: Vec<Vec<usize>> = vec![Vec::new(); n_fx];
        let mut chains: Vec<Vec<u32>> = Vec::with_capacity(scene.chunks.len());
        for (i, c) in scene.chunks.iter().enumerate() {
            let chain: Vec<u32> = props.effect_chain(c.state.effect, 0).map(|(id, _)| id).collect();
            for e in &chain {
                if let Some(m) = usize::try_from(*e).ok().and_then(|e| members.get_mut(e)) {
                    m.push(i);
                }
            }
            chains.push(chain);
        }
        let mut fx = vec![Fx::default(); n_fx];
        for e in 1..n_fx {
            let Some(list) = members.get(e).filter(|l| !l.is_empty()) else {
                continue;
            };
            let id = u32::try_from(e).unwrap_or(0);
            if let Some(f) = self.effect_fx(scene, id, list, &chains, viewport)
                && let Some(slot) = fx.get_mut(e)
            {
                *slot = f;
            }
        }
        let folded = fx.iter().filter(|f| f.folded).count();
        self.drawn.folded = self.drawn.folded.max(folded);
        // Folds, parents first: an effect's parent is folded before it.
        let mut done = vec![false; n_fx];
        if let Some(d) = done.first_mut() {
            *d = true;
        }
        for e in 1..n_fx {
            let mut path = Vec::new();
            let mut at = u32::try_from(e).unwrap_or(0);
            while usize::try_from(at).ok().and_then(|a| done.get(a)) == Some(&false) && path.len() < 4096 {
                path.push(at);
                at = props.effect(at).map_or(0, |n| n.parent);
            }
            for id in path.into_iter().rev() {
                let Ok(i) = usize::try_from(id) else { continue };
                let (fold, skip) = folded_by(props, &fx, id);
                if let Some(f) = fx.get_mut(i) {
                    f.fold = fold;
                    f.skip = skip;
                }
                if let Some(d) = done.get_mut(i) {
                    *d = true;
                }
            }
        }
        let fx_of = |e: u32| {
            usize::try_from(e)
                .ok()
                .and_then(|e| fx.get(e))
                .copied()
                .unwrap_or_default()
        };
        // Only branches with a blur can expand an ancestor's layer. Index
        // them once by effect, independent of how many chunks each holds.
        let mut blur_branches = crate::hash::Set::default();
        for (id, f) in (0_u32..).zip(&fx) {
            if f.has_blur {
                for (parent, _) in props.effect_chain(id, 0) {
                    if !blur_branches.insert(parent) {
                        break;
                    }
                }
            }
        }
        // Routes and entries.
        let mut routes = Vec::with_capacity(scene.chunks.len());
        let mut place = Vec::with_capacity(scene.chunks.len());
        let mut root: Vec<Entry> = Vec::new();
        let mut layers: crate::hash::Map<u32, LayerPlan> = crate::hash::Map::default();
        for (i, (c, chain)) in scene.chunks.iter().zip(&chains).enumerate() {
            let route = self.route(scene, c, chain, &fx);
            routes.push(route);
            if route == Route::Skip {
                place.push(EntryAt::None);
                continue;
            }
            let mut outer = 0_u32;
            for l in chain.iter().rev().copied().filter(|e| fx_of(*e).layered) {
                if !layers.contains_key(&l) {
                    let (region, m) = self.layer_shape(scene, l, outer, viewport);
                    let at = match layers.get_mut(&outer) {
                        Some(o) if outer != 0 => {
                            o.entries.push(Entry::Layer(l));
                            if blur_branches.contains(&l) {
                                o.children.push(l);
                            }
                            EntryAt::Layer(outer)
                        }
                        _ => {
                            root.push(Entry::Layer(l));
                            EntryAt::Root(root.len().saturating_sub(1))
                        }
                    };
                    layers.insert(
                        l,
                        LayerPlan {
                            entries: Vec::new(),
                            children: Vec::new(),
                            base: region,
                            region,
                            blur: props
                                .effect(l)
                                .map_or(0, |n| super::read::blur_outset(&n.filters, scene.scale)),
                            m,
                            content: 0,
                            shows: Arc::default(),
                            outer,
                            place: at,
                            clip: props.effect(l).map_or(0, |n| n.clip),
                            keys: ClipKeys::default(),
                        },
                    );
                }
                outer = l;
            }
            place.push(match layers.get_mut(&outer) {
                Some(o) if outer != 0 => {
                    o.entries.push(Entry::Chunk(i));
                    EntryAt::Layer(outer)
                }
                _ => {
                    root.push(Entry::Chunk(i));
                    EntryAt::Root(root.len().saturating_sub(1))
                }
            });
        }
        // What each chunk is drawn under, to find it from what changed.
        let mut by_transform: crate::hash::Map<u32, Vec<usize>> = crate::hash::Map::default();
        let mut by_effect: crate::hash::Map<u32, Vec<usize>> = crate::hash::Map::default();
        let mut canvases = Vec::new();
        let mut by_clip: crate::hash::Map<u32, Vec<usize>> = crate::hash::Map::default();
        for (i, c) in scene.chunks.iter().enumerate() {
            by_transform.entry(c.state.transform).or_default().push(i);
            // Under a clip on the canvas: its entry is keyed again when the
            // clip's revision changes (its chain's, whatever in it changed).
            // In a layer, the layer's keys read the clip.
            if c.state.clip != 0
                && let Some(EntryAt::Root(k)) = place.get(i)
            {
                by_clip.entry(c.state.clip).or_default().push(*k);
            }
            by_effect.entry(c.state.effect).or_default().push(i);
            if let Some(k) = self.kept.get(&c.id)
                && !k.canvases.is_empty()
            {
                canvases.push((i, self.canvas_revision(k)));
            }
        }
        // A layer's output clip clips its composite: on the canvas its
        // entry is keyed again when the clip's revision changes.
        for lp in layers.values() {
            index_output_clip(&mut by_clip, lp);
        }
        let mut plan = Plan {
            fx,
            routes,
            root,
            layers,
            shown: Vec::new(),
            chains,
            members,
            place,
            ids: scene.chunks.iter().map(|c| c.id).collect(),
            states: scene.chunks.iter().map(|c| c.state).collect(),
            by_transform,
            by_effect,
            clip_readers: crate::hash::Map::default(),
            through_readers: crate::hash::Map::default(),
            by_clip,
            canvases,
            folded,
            scale: scene.scale.to_bits(),
            viewport,
            seen: Marks::default(),
            seen_fx: Marks::default(),
            seen_t: Marks::default(),
            spaces: (0..props.transforms.len())
                .map(|t| space_of(props, u32::try_from(t).unwrap_or(0)))
                .collect(),
            dirty: Vec::new(),
        };
        let mut ids: Vec<u32> = plan.layers.keys().copied().collect();
        if cfg!(debug_assertions) || self.cold_plan {
            ids.sort_unstable();
            for &l in &ids {
                check_output_clip(scene, &plan, l);
            }
        }
        // Signatures: layers inside out, then the canvas's entries.
        for l in ids {
            self.layer_content(scene, &mut plan, l, 0);
        }
        let mut shown = Vec::with_capacity(plan.root.len());
        for k in 0..plan.root.len() {
            shown.push(self.root_entry(scene, &plan, k));
        }
        plan.shown = shown;
        plan
    }

    /// The canvas's entry `k` of `plan`.
    fn root_entry(&self, scene: &Scene, plan: &Plan, k: usize) -> Shown {
        let key_of = |e| entry_key(scene, e);
        let Some(&e) = plan.root.get(k) else {
            return Shown::default();
        };
        let pred = k
            .checked_sub(1)
            .and_then(|p| plan.root.get(p))
            .map_or(0, |p| key_of(*p));
        let (sig, rev, rect, inner) = match e {
            Entry::Chunk(i) => (
                self.chunk_sig(scene, plan, i, (0.0, 0.0)),
                scene.chunks.get(i).map_or(0, |c| self.clip_tree.rev(c.state.clip)),
                self.chunk_rect(scene, plan, i),
                None,
            ),
            Entry::Layer(l) => {
                let clip = scene.properties.effect(l).map_or(0, |n| n.clip);
                (
                    self.composite_sig(scene, plan, l, (0.0, 0.0)),
                    self.clip_tree.rev(clip),
                    self.composite_rect(scene, plan, l),
                    Self::inner(scene, plan, l, (0, 0)),
                )
            }
        };
        let mut h = DefaultHasher::new();
        (sig, pred).hash(&mut h);
        Shown {
            key: key_of(e),
            sig: h.finish(),
            rev,
            rect,
            inner,
        }
    }

    /// Bring `plan` (of the scene last drawn) up to `scene`, of which
    /// `changed` changed: only the chunks, effects and layers it reaches are
    /// decided and signed again, and the property tables' entries it names
    /// written. The damage, or `None` when the change reaches what only a
    /// whole plan decides (an effect gaining or losing a layer, a chunk
    /// under another state).
    fn replan(
        &mut self,
        scene: &Scene,
        plan: &mut Plan,
        changed: &Changed,
        clips: &super::clips::Update,
    ) -> Option<Vec<Rect>> {
        let mut work = std::mem::take(&mut self.work);
        let out = self.replan_in(scene, plan, changed, clips, &mut work);
        self.work = work;
        out
    }

    /// [`Self::replan`], its lists in `w`.
    #[expect(
        clippy::too_many_lines,
        reason = "chunks, effects, routes, layers and the canvas, in order"
    )]
    fn replan_in(
        &mut self,
        scene: &Scene,
        plan: &mut Plan,
        changed: &Changed,
        clips: &super::clips::Update,
        w: &mut FrameWork,
    ) -> Option<Vec<Rect>> {
        let FrameWork {
            effects,
            clip_stale,
            stale,
            moved,
            layer_ids,
            roots,
            rekey,
            rects: spare_rects,
            ..
        } = w;
        let props = &scene.properties;
        let s = scene.scale;
        let n = scene.chunks.len();
        if n != plan.routes.len() || props.effects.len() != plan.fx.len() || s.to_bits() != plan.scale {
            return None;
        }
        let u = |i: usize| u32::try_from(i).unwrap_or(u32::MAX);
        // The chunks reached.
        plan.seen.begin(n);
        // The chunks reached, in a list kept across frames.
        let mut dirty = std::mem::take(&mut plan.dirty);
        dirty.clear();
        for &i in &changed.chunks {
            let c = scene.chunks.get(i)?;
            if plan.ids.get(i) != Some(&c.id) || plan.states.get(i) != Some(&c.state) {
                return None;
            }
            if plan.seen.mark(u(i)) {
                dirty.push(i);
            }
        }
        plan.seen_t.begin(props.transforms.len());
        for &t in &changed.transforms {
            plan.seen_t.mark(t);
            for &i in plan.by_transform.get(&t).into_iter().flatten() {
                if plan.seen.mark(u(i)) {
                    dirty.push(i);
                }
            }
        }
        // What a canvas's tiles show is part of what its chunk shows.
        for k in 0..plan.canvases.len() {
            let Some(&(i, was)) = plan.canvases.get(k) else {
                continue;
            };
            let now = scene
                .chunks
                .get(i)
                .and_then(|c| self.kept.get(&c.id))
                .map_or(0, |kept| self.canvas_revision(kept));
            if now != was {
                if let Some(c) = plan.canvases.get_mut(k) {
                    c.1 = now;
                }
                if plan.seen.mark(u(i)) {
                    dirty.push(i);
                }
            }
        }
        // The effects reached: what changed, and what holds a chunk reached.
        plan.seen_fx.begin(plan.fx.len());
        effects.clear();
        for &e in &changed.effects {
            if plan.seen_fx.mark(e) {
                effects.push(e);
            }
            // A descendant can change the bounds that a fading ancestor
            // used to decide whether it could fold its opacity.
            if let Some(n) = props.effect(e)
                && (n.filters.has_blur() || plan.fx.get(usize::try_from(e).ok()?).is_some_and(|f| f.has_blur))
            {
                for (id, node) in props.effect_chain(n.parent, 0) {
                    if node.opacity < 1.0 && plan.seen_fx.mark(id) {
                        effects.push(id);
                    }
                }
            }
        }
        for &i in &dirty {
            for &e in plan.chains.get(i).into_iter().flatten() {
                if plan.seen_fx.mark(e) {
                    effects.push(e);
                }
            }
        }
        // Parents first, so a fold reads its parent's of this frame.
        let depth = |e: u32| props.effect_chain(e, 0).count();
        effects.sort_by_key(|e| depth(*e));
        for &e in effects.iter() {
            let Ok(i) = usize::try_from(e) else { continue };
            if e == 0 {
                continue;
            }
            let was = plan.fx.get(i).copied().unwrap_or_default();
            let list = plan.members.get(i).map_or(&[][..], Vec::as_slice);
            let mut next = if list.is_empty() {
                Fx::default()
            } else {
                self.effect_fx(scene, e, list, &plan.chains, plan.viewport)?
            };
            if let Some(slot) = plan.fx.get_mut(i) {
                *slot = next;
            }
            let (fold, skip) = folded_by(props, &plan.fx, e);
            next.fold = fold;
            next.skip = skip;
            if next.layered != was.layered || next.skip != was.skip || next.has_blur != was.has_blur {
                // Entries come and go: only a whole plan places them.
                return None;
            }
            if let Some(slot) = plan.fx.get_mut(i) {
                *slot = next;
            }
            if next.folded != was.folded {
                plan.folded = if next.folded {
                    plan.folded.saturating_add(1)
                } else {
                    plan.folded.saturating_sub(1)
                };
            }
            if next.fold != was.fold || next.slide != was.slide {
                self.tables.set_effect(&mut self.props, e, [next.fold, next.slide]);
                // What it holds draws at another opacity, or its box's
                // background lies elsewhere: the chunks drawn
                // under it are signed again (under an effect of its
                // subtree, they are reached through that one).
                for &c in plan.by_effect.get(&e).into_iter().flatten() {
                    if plan.seen.mark(u(c)) {
                        dirty.push(c);
                    }
                }
            }
        }
        self.drawn.signed = dirty.len();
        self.drawn.folded = self.drawn.folded.max(plan.folded);
        // The property tables' entries that changed.
        for &t in &changed.transforms {
            let entry = transform_entry(props.transform(t), s);
            self.tables.set_transform(&mut self.props, t, entry);
        }
        // The clips that changed ([`ClipTree::update`]): their entries
        // written, the layers drawn under them drawn again, and the canvas
        // entries under them keyed again below; their damage is what
        // each chain kept and keeps.
        for &c in &clips.written {
            self.tables.set_clip(&mut self.props, c, self.clip_tree.entry(c));
            self.drawn.clips_written = self.drawn.clips_written.saturating_add(1);
        }
        // A layer is drawn again when a clip its keys read changed what
        // they read of it ([`ClipKeys::forget`]): its shape, or where the
        // canvas has it for a key made through the canvas.
        clip_stale.clear();
        let changes = (clips.moved.iter().map(|&c| (c, false))).chain(clips.reshaped.iter().map(|&c| (c, true)));
        for (c, reshaped) in changes {
            for &l in plan.clip_readers.get(&c).into_iter().flatten() {
                if let Some(lp) = plan.layers.get_mut(&l)
                    && lp.keys.forget(&self.clip_tree, c, reshaped)
                {
                    clip_stale.push(l);
                }
            }
        }
        // A transform whose own matrix or parent changed: the keys
        // composed through it go (wherever it now lies).
        for &t in &changed.transforms {
            let now = space_of(props, t);
            let slot = usize::try_from(t).ok().and_then(|i| plan.spaces.get_mut(i))?;
            if *slot != now {
                *slot = now;
                for &l in plan.through_readers.get(&t).into_iter().flatten() {
                    if let Some(lp) = plan.layers.get_mut(&l) {
                        lp.keys.clear();
                        clip_stale.push(l);
                    }
                }
            }
        }
        // Routes: a chunk keeps its layer, or the plan is made whole.
        for &i in &dirty {
            let c = scene.chunks.get(i)?;
            let chain = plan.chains.get(i)?;
            let next = self.route(scene, c, chain, &plan.fx);
            let was = plan.routes.get(i).copied()?;
            if next.target() != was.target() {
                return None;
            }
            if let Some(r) = plan.routes.get_mut(i) {
                *r = next;
            }
        }
        // Layers: their shape where their effect, transform or clip
        // changed (composited again), their content where what they hold
        // or their region did (drawn again).
        let viewport = plan.viewport;
        stale.clear();
        moved.clear();
        let mut republish = false;
        layer_ids.clear();
        layer_ids.extend(plan.layers.keys().copied());
        for &l in layer_ids.iter() {
            let Some(node) = props.effect(l) else { continue };
            let touched = plan.seen_fx.has(l) || plan.seen_t.has(node.transform);
            if !touched {
                continue;
            }
            let outer = plan.layers.get(&l).map_or(0, |lp| lp.outer);
            let (region, m) = self.layer_shape(scene, l, outer, viewport);
            let to_canvas = compose(props, node.transform, 0);
            let own = super::clips::own_grid(to_canvas);
            // What hit testing reads of it may have changed (its map, its
            // output clip): published again, a new list only if it did.
            republish = true;
            let Some(lp) = plan.layers.get_mut(&l) else { continue };
            // Its texels: where it lies changed, or its pixels became the
            // canvas's or left them (its walks step otherwise), or a key
            // read its map to the canvas, which moved. What clips them in
            // its space moves with it; what clips it where it is
            // composited clips the composite ([`Self::stop`]).
            if lp.base != region || lp.keys.made_own().is_some_and(|o| o != own) || lp.keys.moved_with(to_canvas) {
                stale.push(l);
            }
            lp.base = region;
            lp.blur = super::read::blur_outset(&node.filters, s);
            lp.m = m;
            // Another output clip: its walks end elsewhere (drawn again),
            // its composite is clipped by another, and that one's changes
            // reach it from now on.
            if lp.clip != node.clip {
                lp.clip = node.clip;
                stale.push(l);
                if let Some(lp) = plan.layers.get(&l) {
                    index_output_clip(&mut plan.by_clip, lp);
                }
            }
            moved.push(l);
        }
        stale.extend_from_slice(clip_stale);
        roots.clear();
        for &i in &dirty {
            match plan.place.get(i) {
                Some(EntryAt::Root(k)) => roots.push(*k),
                // Once a layer: a thousand rows of one are one stale layer.
                Some(EntryAt::Layer(l)) if stale.last() != Some(l) && !stale.contains(l) => stale.push(*l),
                _ => {}
            }
        }
        // A layer that changed changes the one it composites into.
        moved.extend_from_slice(stale);
        let mut k = 0;
        while let Some(&l) = moved.get(k) {
            k = k.saturating_add(1);
            if let Some(EntryAt::Layer(outer)) = plan.layers.get(&l).map(|lp| lp.place)
                && !stale.contains(&outer)
            {
                stale.push(outer);
                moved.push(outer);
            }
        }
        stale.sort_unstable();
        stale.dedup();
        moved.sort_unstable();
        moved.dedup();
        // A layer drawn again may hold chunks under clips that changed
        // (moved to another branch, say), or have another output clip:
        // its contract is checked again.
        if cfg!(debug_assertions) || self.cold_plan {
            for &l in stale.iter() {
                check_output_clip(scene, plan, l);
            }
        }
        for l in stale.iter() {
            if let Some(lp) = plan.layers.get_mut(l) {
                lp.content = 0;
            }
        }
        for &l in stale.iter() {
            self.layer_content(scene, plan, l, 0);
        }
        for &l in moved.iter() {
            if let Some(EntryAt::Root(k)) = plan.layers.get(&l).map(|lp| lp.place) {
                roots.push(k);
            }
        }
        roots.sort_unstable();
        roots.dedup();
        // The canvas's entries signed again, and those under a clip that
        // changed keyed again (its revision, its rectangle cut anew): their
        // damage, with the clips' own.
        let mut rects = std::mem::take(spare_rects);
        rects.clear();
        rects.extend_from_slice(&clips.damage);
        rekey.clear();
        for c in &clips.moved {
            rekey.extend(plan.by_clip.get(c).into_iter().flatten());
        }
        rekey.sort_unstable();
        rekey.dedup();
        for &k in rekey.iter() {
            if roots.binary_search(&k).is_ok() {
                continue;
            }
            let (rev, rect) = match plan.root.get(k).copied() {
                Some(Entry::Chunk(i)) => (
                    scene.chunks.get(i).map_or(0, |c| self.clip_tree.rev(c.state.clip)),
                    self.chunk_rect(scene, plan, i),
                ),
                // A layer composited under its output clip.
                Some(Entry::Layer(l)) => (
                    self.clip_tree.rev(props.effect(l).map_or(0, |n| n.clip)),
                    self.composite_rect(scene, plan, l),
                ),
                None => continue,
            };
            let Some(slot) = plan.shown.get_mut(k) else { continue };
            let next = Shown {
                rev,
                rect,
                ..slot.clone()
            };
            self.reshow(slot, next, &mut rects);
        }
        for &k in roots.iter() {
            let next = self.root_entry(scene, plan, k);
            let Some(slot) = plan.shown.get_mut(k) else { continue };
            self.reshow(slot, next, &mut rects);
        }
        plan.dirty = dirty;
        if republish {
            self.publish_layers(scene, plan);
        }
        Some(rects)
    }

    /// The layers `plan` draws, each as a stage into the target it is
    /// composited into, published for hit testing
    /// ([`GpuRenderer::shown_stages`]): a new list only when it differs.
    fn publish_layers(&mut self, scene: &Scene, plan: &Plan) {
        let props = &scene.properties;
        let mut now = std::mem::take(&mut self.stage_work);
        now.clear();
        now.extend(plan.layers.iter().map(|(&l, lp)| crate::scene::LayerStage {
            effect: l,
            outer: lp.outer,
            transform: props.effect(l).map_or(0, |n| n.transform),
            map: lp.m.unwrap_or(IDENTITY),
            clip: lp.clip,
        }));
        now.sort_unstable_by_key(|s| s.effect);
        if *now != *self.shown_stages {
            self.shown_stages = Arc::from(now.as_slice());
        }
        self.stage_work = now;
    }

    /// No layer is drawn: hit testing reads none.
    fn publish_none(&mut self) {
        if !self.shown_stages.is_empty() {
            self.shown_stages = Arc::from(Vec::new());
        }
    }

    /// Canvas entry `slot` becomes `next`: its damage when it changed.
    fn reshow(&mut self, slot: &mut Shown, next: Shown, rects: &mut Vec<Rect>) {
        let new = next.mark();
        new.changed_from(&slot.mark(), rects);
        *slot = next;
        self.shown.insert(new.key, new);
    }

    /// Whether the output under effect `e` overlaps. A blurred subtree
    /// contributes a single bound that includes its nested blur outsets.
    fn overlapping(&mut self, scene: &Scene, e: u32, list: &[usize], chains: &[Vec<u32>]) -> bool {
        let props = &scene.properties;
        let s = scene.scale;
        let mut h = DefaultHasher::new();
        let limit = self.layer_limit;
        let below = |i: usize| chains.get(i).into_iter().flatten().copied().take_while(|id| *id != e);
        let halo = |i| {
            let mut bound: Option<(u32, Rect)> = None;
            for id in below(i) {
                let Some(n) = props.effect(id) else { continue };
                // A turned or scaled descendant may land anywhere.
                if n.transformed {
                    return Err(());
                }
                let spread = super::read::blur_outset(&n.filters, s);
                if spread > 0
                    && let Some(raw) = n.region.and_then(|r| Rect::covering(rect_of(r)))
                {
                    let source = bound.map_or(raw, |(_, child)| raw.union(&child));
                    if let Some(out) = Rect::covering(rect_of(outset_pixels(pixel_bounds(source), spread, limit))) {
                        bound = Some((id, out));
                    }
                }
            }
            Ok(bound)
        };
        for &i in list {
            let Some(c) = scene.chunks.get(i) else { continue };
            c.id.hash(&mut h);
            self.kept.get(&c.id).map(|k| k.epoch).hash(&mut h);
            let o = offset_of(props, c.state.transform, s);
            hash_f(&mut h, &[o.0, o.1]);
            match halo(i) {
                Ok(Some((id, r))) => (id, r.x0, r.y0, r.x1, r.y1).hash(&mut h),
                Ok(None) => {}
                Err(()) => return true,
            }
        }
        let key = h.finish();
        if let Some((k, v)) = self.overlaps.get(&e)
            && *k == key
        {
            return *v;
        }
        let mut answer = false;
        {
            let mut rects: Vec<[f32; 4]> = Vec::new();
            let mut halos: crate::hash::Map<u32, Rect> = crate::hash::Map::default();
            for &i in list {
                if let Ok(Some((id, r))) = halo(i) {
                    halos.entry(id).and_modify(|a| *a = a.union(&r)).or_insert(r);
                    continue;
                }
                let Some(c) = scene.chunks.get(i) else { continue };
                let Some(k) = self.kept.get(&c.id) else { continue };
                let (ox, oy) = offset_of(props, c.state.transform, s);
                rects.extend(k.rects.iter().map(|r| [r[0] + ox, r[1] + oy, r[2] + ox, r[3] + oy]));
            }
            rects.extend(halos.into_values().map(|r| rect_of(pixel_bounds(r))));
            rects.sort_by(|a, b| a[0].total_cmp(&b[0]));
            // Touching is not overlapping: a hundredth of a pixel is allowed.
            const EPS: f32 = 0.01;
            let mut active: Vec<[f32; 4]> = Vec::new();
            'sweep: for r in rects {
                active.retain(|a| a[2] > r[0] + EPS);
                for a in &active {
                    if a[1] < r[3] - EPS && r[1] < a[3] - EPS {
                        answer = true;
                        break 'sweep;
                    }
                }
                active.push(r);
            }
        }
        self.overlaps.insert(e, (key, answer));
        answer
    }

    /// The signature of what layer `l` holds, relative to its region
    /// (stored in the plan; nested layers first).
    fn layer_content(&self, scene: &Scene, plan: &mut Plan, l: u32, depth: u32) -> u64 {
        if let Some(lp) = plan.layers.get(&l)
            && lp.content != 0
        {
            return lp.content;
        }
        let Some(lp) = plan.layers.get_mut(&l) else {
            return 0;
        };
        // Taken out while the layers it holds are signed, and put back.
        let entries = std::mem::take(&mut lp.entries);
        let children = std::mem::take(&mut lp.children);
        let mut keys = std::mem::take(&mut lp.keys);
        let (base, o) = (lp.base, lp.clip);
        let mut region = base;
        if depth < 64 {
            let max = self.layer_limit;
            for &child in &children {
                self.layer_content(scene, plan, child, depth.saturating_add(1));
                if let Some(lp) = plan.layers.get(&child)
                    && (lp.blur != 0 || lp.region != lp.base)
                    && let Some(child) = self.layer_quad(plan, child)
                    && let Some(child) = Rect::covering(child)
                    && let Some(current) = Rect::covering(rect_of(region))
                {
                    // An enclosing layer must have texels for its child's
                    // filtered output, even outside its unfiltered bounds.
                    region = clamp_rect(pixel_bounds(current.union(&child)), outset_pixels(base, max, max));
                }
            }
        }
        let props = &scene.properties;
        // The layer's space, which its texture holds whatever moves, scales
        // or turns it. Its chains end at its output clip: what lies within
        // it alone decides its texels, so a layer moved with what it holds
        // keys the same, whatever clips it where it is composited.
        let until = props.effect(l).map_or(0, |n| n.transform);
        let target = KeyTarget {
            until,
            to_canvas: compose(props, until, 0),
            origin: (
                crate::convert::i32_to_f32(region.x),
                crate::convert::i32_to_f32(region.y),
            ),
            stop: self.clip_tree.depth(o),
        };
        let size = (region.width, region.height);
        let mut h = DefaultHasher::new();
        (size, o, target.stop).hash(&mut h);
        let mut shows = Shows {
            space: h.finish(),
            size,
            entries: Vec::with_capacity(entries.len()),
            reads: Vec::new(),
        };
        // Its draws' clips cut in the canvas's space alone.
        let straight = target.to_canvas.is_none();
        let corner = (region.x, region.y);
        let mut pred = 0;
        for e in &entries {
            let mut h = DefaultHasher::new();
            pred.hash(&mut h);
            pred = entry_key(scene, *e);
            let mut mark = Mark {
                key: pred,
                ..Mark::default()
            };
            let clip = match *e {
                Entry::Chunk(i) => {
                    self.chunk_sig(scene, plan, i, target.origin).hash(&mut h);
                    let chunk = scene.chunks.get(i);
                    mark.rect = self
                        .chunk_box(scene, plan, i)
                        .and_then(Rect::covering)
                        .unwrap_or_default();
                    if self.blurring != 0
                        && let Some(c) = chunk
                    {
                        let off = offset_of(props, c.state.transform, scene.scale);
                        shows
                            .reads
                            .extend(self.backdrop_boxes(c.id, off).map(|r| r.within(corner)));
                    }
                    chunk.map_or(0, |c| c.state.clip)
                }
                Entry::Layer(c) if depth < 64 => {
                    self.layer_content(scene, plan, c, depth.saturating_add(1));
                    self.composite_sig(scene, plan, c, target.origin).hash(&mut h);
                    mark.rect = self.layer_quad(plan, c).and_then(Rect::covering).unwrap_or_default();
                    mark.inner = Self::inner(scene, plan, c, corner);
                    if props.effect(c).is_some_and(|n| n.backdrop.is_some())
                        && let Some(lp) = plan.layers.get(&c)
                    {
                        // It reads what lies below it here.
                        let input = BackdropInput::footprint(lp.m.unwrap_or(IDENTITY), rect_of(lp.region));
                        let all = input.map_or(mark.rect, |r| r.union(&mark.rect));
                        shows.reads.push(all.within(corner));
                    }
                    props.effect(c).map_or(0, |n| n.clip)
                }
                Entry::Layer(_) => 0,
            };
            // Its clip chain as the layer's texels see it (clips are placed
            // in the canvas, the texels in the layer).
            if clip != 0 {
                self.clip_tree.key_in(props, clip, &target, &mut keys).hash(&mut h);
                if straight && let Some(k) = self.clip_tree.bounds_until(clip, target.stop) {
                    let k = Rect::covering([k[0] - 1.0, k[1] - 1.0, k[2] + 1.0, k[3] + 1.0]);
                    mark.rect = k.map_or(Rect::default(), |k| mark.rect.intersect(&k));
                }
            }
            mark.sig = h.finish();
            mark.rect = mark.rect.within(corner);
            shows.entries.push(mark);
        }
        // All it shows, what the layers it holds hold included.
        let mut h = DefaultHasher::new();
        shows.space.hash(&mut h);
        for (e, m) in entries.iter().zip(&shows.entries) {
            m.sig.hash(&mut h);
            if let Entry::Layer(c) = *e {
                plan.layers.get(&c).map_or(0, |lp| lp.content).hash(&mut h);
            }
        }
        let sig = h.finish().max(1);
        // What its keys read, indexed to reach it when that changes.
        let (by_clip, by_through) = (&mut plan.clip_readers, &mut plan.through_readers);
        keys.take_reads(|c| index_reader(by_clip, c, l), |t| index_reader(by_through, t, l));
        if let Some(lp) = plan.layers.get_mut(&l) {
            lp.content = sig;
            lp.shows = Arc::new(shows);
            lp.entries = entries;
            lp.children = children;
            lp.region = region;
            lp.keys = keys;
        }
        sig
    }

    /// Everything that decides chunk `i`'s pixels, its target's origin at `origin`.
    fn chunk_sig(&self, scene: &Scene, plan: &Plan, i: usize, origin: (f32, f32)) -> u64 {
        let props = &scene.properties;
        let s = scene.scale;
        let mut h = DefaultHasher::new();
        let Some(c) = scene.chunks.get(i) else { return 0 };
        c.id.hash(&mut h);
        if let Some(k) = self.kept.get(&c.id) {
            k.epoch.hash(&mut h);
            for key in &k.canvases {
                self.world.revision(*key).hash(&mut h);
            }
        }
        let (ox, oy) = offset_of(props, c.state.transform, s);
        let fx = plan.fx_of(c.state.effect);
        hash_f(&mut h, &[fx.fold]);
        // Its effect's other chunks do not move with it.
        if self.kept.get(&c.id).is_some_and(|k| k.display.sliding.is_some()) {
            hash_f(&mut h, &[fx.slide]);
        }
        match plan.routes.get(i) {
            Some(Route::Matrix { m, .. }) => {
                let mut g = path::then([1.0, 0.0, 0.0, 1.0, ox, oy], *m);
                g[4] -= origin.0;
                g[5] -= origin.1;
                hash_f(&mut h, &g);
            }
            _ => hash_f(&mut h, &[ox - origin.0, oy - origin.1]),
        }
        // Not its clip: its entry's key and its layer's content hold its
        // chain's revision ([`Shown::rev`]), so a clip changing signs no
        // chunk again.
        h.finish()
    }

    /// The pixels of its target chunk `i` may touch, whatever clips it.
    fn chunk_box(&self, scene: &Scene, plan: &Plan, i: usize) -> Option<[f32; 4]> {
        let c = scene.chunks.get(i)?;
        let b = self.kept.get(&c.id)?.bounds?;
        let (ox, oy) = offset_of(&scene.properties, c.state.transform, scene.scale);
        Some(match plan.routes.get(i)? {
            Route::Skip => return None,
            Route::Quads { .. } => [b[0] + ox, b[1] + oy, b[2] + ox, b[3] + oy],
            Route::Matrix { m, .. } => {
                let r = mapped(b, path::then([1.0, 0.0, 0.0, 1.0, ox, oy], *m));
                [r[0] - 1.0, r[1] - 1.0, r[2] + 1.0, r[3] + 1.0]
            }
        })
    }

    /// The canvas pixels chunk `i` may touch: what it draws, cut to what
    /// its clip chain keeps (a change of the chain is damage of its own).
    fn chunk_rect(&self, scene: &Scene, plan: &Plan, i: usize) -> Option<Rect> {
        let c = scene.chunks.get(i)?;
        let r = self.chunk_box(scene, plan, i)?;
        let r = match self.clip_tree.bounds(c.state.clip) {
            Some(k) => intersect(r, [k[0] - 1.0, k[1] - 1.0, k[2] + 1.0, k[3] + 1.0]),
            None => r,
        };
        Rect::covering(r)
    }

    /// What layer `l` holds and where its target, whose corner is at
    /// `target`, shows it: a change of it alone is damage where it lies.
    fn inner(scene: &Scene, plan: &Plan, l: u32, target: (i32, i32)) -> Option<Inner> {
        let lp = plan.layers.get(&l)?;
        let node = scene.properties.effect(l)?;
        Some(Inner {
            marks: Arc::clone(&lp.shows),
            origin: (lp.region.x, lp.region.y),
            map: lp.m,
            target,
            blurred: lp.blur != 0 || node.filters.has_blur(),
        })
    }

    fn layer_output(&self, lp: &LayerPlan) -> PixelRect {
        outset_pixels(lp.region, lp.blur, self.layer_limit)
    }

    /// The pixels layer `l`'s composite covers in its target.
    fn layer_quad(&self, plan: &Plan, l: u32) -> Option<[f32; 4]> {
        let lp = plan.layers.get(&l)?;
        let r = rect_of(self.layer_output(lp));
        let q = lp.m.map_or(r, |m| mapped(r, m));
        Some([q[0] - 1.0, q[1] - 1.0, q[2] + 1.0, q[3] + 1.0])
    }

    /// The canvas pixels layer `l`'s composite may touch: its quad cut to
    /// what its output clip's chain keeps (a change of the chain is
    /// damage of its own).
    fn composite_rect(&self, scene: &Scene, plan: &Plan, l: u32) -> Option<Rect> {
        let q = self.layer_quad(plan, l)?;
        let clip = scene.properties.effect(l).map_or(0, |n| n.clip);
        let r = match self.clip_tree.bounds(clip) {
            Some(k) => intersect(q, [k[0] - 1.0, k[1] - 1.0, k[2] + 1.0, k[3] + 1.0]),
            None => q,
        };
        Rect::covering(r)
    }

    /// Redraw the backdrop's parent input and visible output in one damage part.
    fn backdrop_damage(&self, scene: &Scene, plan: &Plan, rects: Vec<Rect>, screen: Rect) -> Vec<Rect> {
        let mut boxes = Vec::new();
        boxes.extend(
            plan.layers
                .keys()
                .filter_map(|&l| self.layer_backdrop_box(scene, plan, l))
                .map(|r| r.intersect(&screen)),
        );
        // Damage closure follows the same order on every frame.
        boxes.sort_unstable_by_key(|r| (r.x0, r.y0, r.x1, r.y1));
        let root = plan.root.iter().filter_map(|entry| match *entry {
            Entry::Chunk(i) => Some(i),
            Entry::Layer(_) => None,
        });
        self.with_reads(scene, root, boxes, rects, screen)
    }

    fn layer_backdrop_box(&self, scene: &Scene, plan: &Plan, l: u32) -> Option<Rect> {
        let lp = plan.layers.get(&l)?;
        let EntryAt::Root(at) = lp.place else { return None };
        scene.properties.effect(l)?.backdrop?;
        let output = plan.shown.get(at)?.rect?;
        let input = BackdropInput::footprint(lp.m.unwrap_or(IDENTITY), rect_of(lp.region))?;
        Some(input.union(&output))
    }

    /// Everything that decides layer `l`'s composite but what `l` holds
    /// ([`Self::inner`]), its target's origin at `origin`.
    fn composite_sig(&self, scene: &Scene, plan: &Plan, l: u32, origin: (f32, f32)) -> u64 {
        let s = scene.scale;
        let mut h = DefaultHasher::new();
        let Some(lp) = plan.layers.get(&l) else { return 0 };
        let r = pixel_rect(lp.region);
        hash_f(&mut h, &[r[0] - origin.0, r[1] - origin.1, r[2], r[3]]);
        if let Some(mut m) = lp.m {
            m[4] -= origin.0;
            m[5] -= origin.1;
            hash_f(&mut h, &m);
        }
        if let Some(n) = scene.properties.effect(l) {
            n.backdrop.hash(&mut h);
            let up = usize::try_from(n.parent)
                .ok()
                .and_then(|p| plan.fx.get(p))
                .map_or(1.0, |f| f.fold);
            hash_f(&mut h, &[n.opacity, up]);
            for f in &n.filters {
                match f {
                    Filter::Brightness(k) => hash_f(&mut h, &[1.0, *k]),
                    Filter::Grayscale(a) => hash_f(&mut h, &[2.0, *a]),
                    Filter::Blur(sigma) => hash_f(&mut h, &[3.0, crate::style::blur_sigma(*sigma)]),
                }
            }
            if let Some(g) = &n.mask {
                let (line, stops) = line_and_stops(g, s);
                hash_f(
                    &mut h,
                    &[
                        line[0] - origin.0,
                        line[1] - origin.1,
                        line[2] - origin.0,
                        line[3] - origin.1,
                    ],
                );
                for (o, c) in stops {
                    hash_f(&mut h, &[o]);
                    hash_f(&mut h, &c);
                }
            }
        }
        h.finish()
    }

    /// What of the canvas this frame redraws: what changed since it was last drawn.
    fn damage(&mut self, plan: &Plan, clips: Vec<Rect>, screen: Rect, whole: bool, fresh: bool) -> Vec<Rect> {
        let mut rects = clips;
        let mut next: crate::hash::Map<u64, Mark> = crate::hash::Map::default();
        next.reserve(plan.shown.len());
        for e in &plan.shown {
            let new = e.mark();
            match self.shown.remove(&new.key) {
                Some(old) => new.changed_from(&old, &mut rects),
                None => rects.push(new.rect),
            }
            next.insert(new.key, new);
        }
        rects.extend(self.shown.drain().map(|(_, old)| old.rect));
        self.shown = next;
        whole_or(rects, screen, whole, fresh)
    }

    /// Bring the canvas up to `scene`, of which `changed` changed since the
    /// last frame: plan and sign only what that reaches (the whole scene on
    /// a first frame, a new canvas, new text settings, or a change only a
    /// whole plan places), draw its damage, and (with a window, `onto_window`)
    /// copy the canvas onto the window's frame. Not onto the window (an
    /// offscreen frame of a hidden window, ADR-0056): no texture is taken and
    /// nothing is presented; the window owes a present of the canvas, so its
    /// next frame once shown presents it whole.
    #[expect(clippy::too_many_lines, reason = "a frame's plan, damage and passes, in order")]
    pub(super) fn render_scene(&mut self, scene: &Scene, changed: &Changed, text: &mut Glyphs, onto_window: bool) {
        self.drawn = Drawn::default();
        if let Some(damage) = &mut self.observed_damage {
            damage.clear();
        }
        let text_was = self.text_generation;
        self.begin(text);
        let bg = scene.background.map(|c| c.to_rgba8());
        let opaque = bg.is_some_and(|c| c[3] == 255);
        let max = self.device.limits().max_texture_dimension_2d;
        if scene.size.0 > max || scene.size.1 > max {
            // Larger than a texture may be (a whole page, headless): there
            // is no canvas to keep, only captures in bands.
            self.canvas = None;
            self.shown.clear();
            self.planned = None;
            // Nothing drew it: a capture in bands publishes what it reads.
            self.publish_none();
            return;
        }
        let fresh = self.ensure_canvas(scene.size, bg);
        let (w, h) = (scene.size.0.max(1), scene.size.1.max(1));
        let viewport = PixelRect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };
        let screen = Rect {
            x0: 0,
            y0: 0,
            x1: i32::try_from(w).unwrap_or(i32::MAX),
            y1: i32::try_from(h).unwrap_or(i32::MAX),
        };
        // A canvas that keeps nothing under what it draws (a background
        // not opaque) is drawn whole when anything changed.
        let whole = fresh || !opaque;
        let mut planned = self
            .planned
            .take()
            .filter(|p| !changed.all && !fresh && text_was == self.text_generation && p.viewport == viewport);
        // The clip tree first: both planners read it, and its damage.
        self.unpark_tree();
        let mut clips = self.clip_tree.update(
            &scene.properties,
            scene.scale,
            planned.is_none(),
            &changed.clips,
            &changed.transforms,
        );
        self.drawn.clip_chain = clips.longest;
        let mut rects = None;
        if let Some(plan) = planned.as_mut() {
            self.prepare_changed(scene, &changed.chunks, text);
            if let Some(damage) = self.replan(scene, plan, changed, &clips) {
                if self.cold_plan {
                    self.check_plan(scene, plan);
                }
                rects = Some(whole_or(damage, screen, whole, false));
            }
        }
        let (plan, rects) = match (planned, rects) {
            (Some(plan), Some(rects)) => (plan, rects),
            (_, unused) => {
                if let Some(r) = unused {
                    self.work.rects = r;
                }
                self.prepare(scene, text, false);
                let plan = self.plan(scene, viewport);
                self.drawn.signed = scene.chunks.len();
                self.drawn.planned_whole = true;
                self.drawn.clips_written = scene.properties.clips.len();
                self.tables.write_whole(scene, &plan, &self.kept, &self.clip_tree);
                self.layered = plan.layers.keys().copied().collect();
                self.publish_layers(scene, &plan);
                let rects = self.damage(&plan, std::mem::take(&mut clips.damage), screen, whole, fresh);
                (plan, rects)
            }
        };
        self.clip_tree.recycle(clips);
        // A blurred backdrop on the canvas reads all of its box: damage
        // that meets it holds it whole (`read.rs`).
        let rects = if whole || rects.is_empty() {
            rects
        } else {
            self.backdrop_damage(scene, &plan, rects, screen)
        };
        if let Some(damage) = &mut self.observed_damage {
            damage.extend(rects.iter().map(|r| [r.x0, r.y0, r.x1, r.y1]));
        }
        // Into last frame's passes, emptied when they were drawn.
        let mut passes = std::mem::take(&mut self.work.passes);
        passes.clear();
        passes.extend(self.mask_passes());
        if !rects.is_empty() {
            self.drawn.damage = rects.iter().map(|r| u64::try_from(r.area()).unwrap_or(0)).sum();
            self.drawn.damage_rects = rects.len();
            let visible = rect_of(viewport);
            let mut built = std::mem::take(&mut self.work.built);
            built.clear();
            let mut entry = std::mem::take(&mut self.work.entry);
            let mut parts = self.work.parts();
            let background = if whole {
                None
            } else {
                Some(self.background_op(scene.background.unwrap_or(Color::WHITE), (w, h)))
            };
            let mut counted = super::batch::Counts::default();
            for r in &rects {
                let mut ops = self.work.ops();
                let mut log = super::batch::enabled().then(super::batch::PartDraws::default);
                // What the last chunk painting all of `r` opaque hides is
                // not drawn: an app's root background hides the canvas
                // background and all under it, a pass over the damage
                // fewer (each a full read and blend of its pixels).
                let hidden = plan
                    .root
                    .iter()
                    .rposition(|e| matches!(e, Entry::Chunk(c) if opaque_over(scene, *c, *r)));
                if let Some(op) = &background
                    && hidden.is_none()
                {
                    push_logged(&mut ops, &mut log, op.clone(), Some(*r));
                }
                for (k, (e, Shown { rect, .. })) in plan.root.iter().zip(&plan.shown).enumerate() {
                    if hidden.is_some_and(|h| k < h) || !rect.is_some_and(|q| !q.intersect(r).is_empty()) {
                        continue;
                    }
                    self.entry_ops(
                        scene,
                        &plan,
                        *e,
                        ReadTarget::local(visible),
                        &mut built,
                        &mut passes,
                        text,
                        &mut entry,
                    );
                    // The hiding rectangle, its chunk's first quad, written
                    // over the part rather than blended.
                    if hidden == Some(k)
                        && let Some(Op::Quads {
                            extra: Extra::None,
                            instances,
                        }) = entry.first_mut()
                        && instances.start < instances.end
                    {
                        let first = instances.start;
                        instances.start = first.saturating_add(1);
                        if instances.start >= instances.end {
                            entry.remove(0);
                        }
                        push_logged(&mut ops, &mut log, Op::Fill(first), Some(*r));
                    }
                    for op in entry.drain(..) {
                        push_logged(&mut ops, &mut log, op, *rect);
                    }
                }
                if let Some(log) = log {
                    counted.add(log.measure());
                }
                parts.push(((!whole).then_some(*r), ops));
            }
            self.work.built = built;
            self.work.entry = entry;
            self.drawn.batch_draws = counted.draws;
            self.drawn.batch_runs = counted.runs;
            self.drawn.batch_floor = counted.floor;
            self.drawn.batch_reached = counted.reached;
            passes.push(PassPlan {
                target: PassTarget::Canvas,
                to_canvas: IDENTITY,
                stop: 0,
                origin: (0, 0),
                size: (w, h),
                clear: whole.then(|| clear_color(scene.background)),
                parts,
            });
        }
        // Tiles rastered at the frame's start draw first (the canvas pass
        // samples them), and even with no damage: a tile split across
        // frames is not shown until its last part.
        if !self.world.jobs.is_empty() {
            let tiles = self.tile_passes();
            passes.splice(0..0, tiles);
        }
        // Presented only when what the window shows changes: damage, or a
        // display that does not show the canvas. An overlay drawn, or gone,
        // presents itself ([`Self::overlay_scene`], `end_frame`). A frame
        // texture held for pacing is not a reason ([`super::Window`]).
        let present = self.window.as_ref().is_some_and(|w| w.stale || !rects.is_empty());
        if present && onto_window {
            if let Some(window) = self.window.as_mut() {
                window.damage_hint.clear();
                if !fresh && !window.stale && !window.blitted && !self.overlaid.1 && window.size() == (w, h) {
                    window.damage_hint.extend(rects.iter().map(|r| wgpu::Rect {
                        x: r.x0.unsigned_abs(),
                        y: r.y0.unsigned_abs(),
                        w: r.x1.abs_diff(r.x0),
                        h: r.y1.abs_diff(r.y0),
                    }));
                }
            }
            passes.push(self.blit_pass());
        } else if present && let Some(w) = self.window.as_mut() {
            w.stale = true;
        }
        self.planned = Some(plan);
        // The damage's list goes back for the next frame's.
        self.work.rects = rects;
        if !(passes.is_empty() && self.masks.is_empty()) {
            // The frame's own calls: an overlay or a capture submits its
            // own and keeps them out of these.
            let Encoded { all, canvas } = self.submit(&passes, None, Some(self.frame));
            self.drawn.draws = all.draws;
            self.drawn.pipeline_sets = all.pipelines;
            self.drawn.bind_sets = all.binds;
            self.drawn.canvas_ops = canvas.ops;
            self.drawn.canvas_draws = canvas.draws;
            self.drawn.canvas_pipeline_sets = canvas.pipelines;
            self.drawn.canvas_bind_sets = canvas.binds;
        }
        let mut work = std::mem::take(&mut self.work);
        work.recycle(&mut passes);
        work.passes = passes;
        self.work = work;
    }

    /// The incremental plan `plan` against one made whole from `scene`
    /// (`GUI_COLD_CHECK`): the same decisions, signatures and tables.
    /// Clips keyed in layers since last asked (the plan kept).
    #[cfg(test)]
    pub(super) fn clip_keys_walked(&mut self) -> usize {
        self.planned
            .as_mut()
            .map_or(0, |p| p.layers.values_mut().map(|lp| lp.keys.walked()).sum())
    }

    fn check_plan(&mut self, scene: &Scene, plan: &Plan) {
        // The whole plan and tables from a clip tree decided anew from the
        // scene, not the one this frame brought up to it.
        let mut fresh = ClipTree::default();
        fresh.update(&scene.properties, scene.scale, true, &[], &[]);
        let kept_tree = std::mem::replace(&mut self.clip_tree, fresh);
        let cold = self.plan(scene, plan.viewport);
        let mut tables = self.tables.clone();
        tables.write_whole(scene, &cold, &self.kept, &self.clip_tree);
        self.clip_tree = kept_tree;
        let frame = self.frame;
        assert!(cold.fx == plan.fx, "frame {frame}: effects differ from a whole plan");
        assert!(
            cold.routes == plan.routes,
            "frame {frame}: routes differ from a whole plan"
        );
        assert!(
            cold.root == plan.root,
            "frame {frame}: entries differ from a whole plan"
        );
        let k = (0..cold.shown.len().max(plan.shown.len())).find(|k| cold.shown.get(*k) != plan.shown.get(*k));
        assert!(
            k.is_none(),
            "frame {frame}: canvas entry {k:?} differs from a whole plan: {:?} against {:?}",
            k.and_then(|k| plan.shown.get(k)),
            k.and_then(|k| cold.shown.get(k))
        );
        assert!(
            cold.folded == plan.folded,
            "frame {frame}: folds differ from a whole plan"
        );
        let mut layers: Vec<_> = cold.layers.iter().collect();
        layers.sort_unstable_by_key(|&(&id, _)| id);
        for (l, lp) in layers {
            let mine = plan.layers.get(l).map(|p| (p.content, p.clip));
            assert!(
                mine == Some((lp.content, lp.clip)),
                "frame {frame}: layer {l}'s content or output clip differs from a whole plan"
            );
        }
        let same = tables.transforms == self.tables.transforms
            && tables.clips == self.tables.clips
            && tables.effects == self.tables.effects;
        assert!(same, "frame {frame}: property tables differ from a whole plan");
        for c in &scene.chunks {
            if let Some(k) = self.kept.get(&c.id) {
                let at = usize::try_from(k.slot).ok();
                let mine = at.and_then(|i| self.tables.slot_states.get(i));
                assert!(
                    mine == Some(&[c.state.transform, c.state.clip, c.state.effect, 0]),
                    "frame {frame}: chunk {:?}'s state slot differs from its state",
                    c.id
                );
            }
        }
    }

    /// Copy the canvas onto the window's frame, over an overlay gone.
    pub(super) fn blit(&mut self) {
        if let Some(window) = self.window.as_mut() {
            window.damage_hint.clear();
        }
        self.submit(&[self.blit_pass()], None, Some(self.frame));
    }

    /// Whether the copy onto the window's frame loads the frame's old
    /// pixels (tests).
    #[cfg(test)]
    pub(super) fn blit_loads(&self) -> bool {
        self.blit_pass().clear.is_none()
    }

    /// The pass that copies the canvas onto the window's frame texture:
    /// pixel for pixel, at the canvas's own size. A surface of another
    /// size (resized, the frame laid out at the new size not committed
    /// yet) shows the last frame in its corner over the canvas's
    /// background.
    ///
    /// The pass clears to that background whatever the sizes (issue 992):
    /// the copy replaces each pixel it covers (no blend) and the clear is
    /// what shows beyond it, so no pixel of the frame texture as it was is
    /// ever shown: the GPU may discard its old contents instead of loading
    /// them. What that saves is not measured here.
    fn blit_pass(&self) -> PassPlan {
        let (size, background) = self.canvas.as_ref().map_or(((1, 1), None), |c| (c.size, c.background));
        let [r, g, b, a] = background.unwrap_or([255; 4]).map(|v| f64::from(v) / 255.0);
        PassPlan {
            target: PassTarget::Blit,
            to_canvas: IDENTITY,
            stop: 0,
            origin: (0, 0),
            size,
            clear: Some(wgpu::Color {
                r: r * a,
                g: g * a,
                b: b * a,
                a,
            }),
            parts: Vec::new(),
        }
    }

    /// Paint `scene` over the window's frame as shown, this frame only.
    /// With `generation`, what it shows is drawn again only when that
    /// changed or the frame presents anyway: an overlay unchanged over a
    /// frame that changed nothing presents nothing.
    pub(super) fn overlay_scene(&mut self, scene: &Scene, generation: Option<u64>, text: &mut Glyphs) {
        let Some(size) = self.canvas.as_ref().map(|c| c.size) else {
            return;
        };
        let Some(blitted) = self.window.as_ref().map(|w| w.blitted) else {
            return;
        };
        if generation.is_some() && generation == self.overlay_shown && !blitted && self.overlaid.1 {
            // Still on screen as drawn.
            self.overlaid.0 = true;
            return;
        }
        self.overlay_shown = generation;
        if let Some(window) = self.window.as_mut() {
            window.damage_hint.clear();
        }
        self.age_slugs(crate::clock::current_nanos());
        self.prepare(scene, text, true);
        let viewport = PixelRect {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        };
        let ops = self.overlay_ops(scene, ReadTarget::local(rect_of(viewport)), text);
        let mut passes = self.mask_passes();
        if !blitted {
            passes.push(self.blit_pass());
        }
        passes.push(PassPlan {
            target: PassTarget::Surface,
            to_canvas: IDENTITY,
            stop: 0,
            origin: (0, 0),
            size,
            clear: None,
            parts: vec![(None, ops)],
        });
        // Its calls are its own: the frame's counts stay the frame's.
        self.submit(&passes, None, Some(self.frame));
        self.overlaid.0 = true;
    }

    /// The draws of an overlay's chunks (root state, drawn straight).
    fn overlay_ops(&mut self, scene: &Scene, target: ReadTarget, text: &mut Glyphs) -> Vec<Op> {
        let mut ops = Vec::new();
        for c in &scene.chunks {
            let Some(k) = self.kept.get(&c.id) else { continue };
            let (segs, base, display, slot) = (
                k.segs.clone(),
                k.index.map_or(0, |i| i.start),
                Arc::clone(&k.display),
                k.slot,
            );
            self.tables.set_slot(&mut self.props, slot, [0; 4]);
            for seg in segs {
                match seg {
                    Seg::Quads { extra, start, end } => push_op(
                        &mut ops,
                        Op::Quads {
                            extra,
                            instances: base.saturating_add(start)..base.saturating_add(end),
                        },
                    ),
                    Seg::Item(n) | Seg::TintedBackdrop(n, _) => {
                        if let Some(item) = usize::try_from(n).ok().and_then(|n| display.items.get(n)) {
                            if matches!(item, Item::Backdrop { .. } | Item::Blended { .. }) {
                                self.read_ops(&mut ops, item, scene.scale, (0.0, 0.0), slot, target, seg.tint());
                            } else {
                                self.item_ops(&mut ops, item, scene.scale, (0.0, 0.0), target.visible, 0, 1.0, text);
                            }
                        }
                    }
                }
            }
        }
        ops
    }

    /// `scene`, and `overlay` over it, drawn whole aside and read back: a
    /// scene taller than a texture may be (a whole page, for the verdict)
    /// is drawn in bands, each read back into its rows.
    pub(super) fn capture_scene(
        &mut self,
        scene: &Scene,
        overlay: Option<&Scene>,
        text: &mut Glyphs,
    ) -> Option<Pixels> {
        self.capture_bands(scene, overlay, text, false)?.out
    }

    /// Draw `scene` (and `overlay`) whole aside, in bands no taller than a
    /// texture may be, and read them back. Layers it drew are held to the
    /// frame's limits when it ends, however it ends: a capture is no frame,
    /// so no frame's end would.
    pub(super) fn capture_bands(
        &mut self,
        scene: &Scene,
        overlay: Option<&Scene>,
        text: &mut Glyphs,
        asynchronous: bool,
    ) -> Option<Capture> {
        let capture = self.capture_bands_drawn(scene, overlay, text, asynchronous);
        self.trim_layers();
        capture
    }

    fn capture_bands_drawn(
        &mut self,
        scene: &Scene,
        overlay: Option<&Scene>,
        text: &mut Glyphs,
        asynchronous: bool,
    ) -> Option<Capture> {
        let (w, h) = (scene.size.0.max(1), scene.size.1.max(1));
        let max = self.device.limits().max_texture_dimension_2d;
        if w > max {
            return None;
        }
        let drawn = self.drawn;
        self.begin(text);
        let epoch = self.epoch;
        self.prepare(scene, text, false);
        if self.epoch != epoch {
            // It drew what the canvas does not show: the next frame plans whole.
            self.planned = None;
        }
        if let Some(o) = overlay {
            self.prepare(o, text, true);
        }
        let whole = PixelRect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };
        // Its clip tree is its own: the canvas's is parked until it ends
        // (or until the next frame, should it end early).
        let canvas_tree = std::mem::take(&mut self.clip_tree);
        self.parked_tree.get_or_insert(canvas_tree);
        self.clip_tree.update(&scene.properties, scene.scale, true, &[], &[]);
        let plan = self.plan(scene, whole);
        let band = h.min(max);
        let reads = if h > band {
            self.capture_read_rows(scene, overlay, &plan, whole)
        } else {
            Vec::new()
        };
        let guard = if reads.iter().any(|r| r.end.saturating_sub(r.start) > band) {
            let guard = self.capture_read_reach(scene, overlay, &plan);
            if guard.saturating_mul(2) >= band {
                self.unpark_tree();
                self.drawn = drawn;
                return None;
            }
            guard
        } else {
            0
        };
        // Without a canvas (a page taller than a texture) what is read
        // back is what shows: its layers are the ones input reads.
        if self.canvas.is_none() {
            self.publish_layers(scene, &plan);
        }
        // The frame's tables stay the canvas's: the capture's are its own.
        let tables = self.tables.clone();
        self.tables.write_whole(scene, &plan, &self.kept, &self.clip_tree);
        let mut out = Pixels::new(w, h)?;
        let mut bands = std::collections::VecDeque::new();
        let target = self.offscreen((w, band));
        let mut built = Built::default();
        let mut top = 0;
        while top < h {
            let (read_top, end) = capture_band(&reads, top, h, band, guard);
            let rows = end.saturating_sub(top);
            let origin = (0, i32::try_from(read_top).ok()?);
            let viewport = PixelRect {
                x: 0,
                y: origin.1,
                width: w,
                height: band.min(h.saturating_sub(read_top)),
            };
            let read_target = ReadTarget {
                page: (guard > 0).then(|| rect_of(whole)),
                ..ReadTarget::local(rect_of(viewport))
            };
            built.clear();
            self.fr.reads.clear();
            let mut passes = self.mask_passes();
            let mut ops = Vec::new();
            let mut entry = Vec::new();
            for e in plan.root.clone() {
                self.entry_ops(scene, &plan, e, read_target, &mut built, &mut passes, text, &mut entry);
                for op in entry.drain(..) {
                    push_op(&mut ops, op);
                }
            }
            if let Some(o) = overlay {
                for op in self.overlay_ops(o, read_target, text) {
                    push_op(&mut ops, op);
                }
            }
            passes.extend(self.tile_passes());
            passes.push(PassPlan {
                target: PassTarget::External,
                to_canvas: IDENTITY,
                stop: 0,
                origin,
                size: (w, band),
                clear: Some(clear_color(scene.background)),
                parts: vec![(None, ops)],
            });
            self.submit(&passes, Some(&target), None);
            let row = usize::try_from(w.saturating_mul(4)).ok()?;
            let start = usize::try_from(top).ok()?.saturating_mul(row);
            let len = usize::try_from(rows).ok()?.saturating_mul(row);
            let source = usize::try_from(top.saturating_sub(read_top)).ok()?.saturating_mul(row);
            let rows = BandRows {
                target: start..start.saturating_add(len),
                source: source..source.saturating_add(len),
            };
            let readback = self.begin_read_back(&target, (w, band));
            if asynchronous {
                bands.push_back((rows, readback));
            } else {
                rows.copy(&readback.wait(&self.device)?, &mut out)?;
            }
            top = end;
        }
        // A capture is not a frame: what the last frame did stays as it was.
        self.drawn = drawn;
        self.unpark_tree();
        self.tables = tables;
        self.tables.relay();
        Some(Capture {
            out: Some(out.with_scale(scene.scale)),
            bands,
        })
    }

    /// Merge overlapping read domains in row order. When a domain fits a
    /// texture, its entire input can stay together, including the phase
    /// of the downsample grid and the true mirror edges.
    fn capture_read_rows(
        &self,
        scene: &Scene,
        overlay: Option<&Scene>,
        plan: &Plan,
        whole: PixelRect,
    ) -> Vec<std::ops::Range<u32>> {
        let mut rows = Vec::new();
        let mut add = |r: Rect| {
            let start = u32::try_from(r.y0.max(0)).unwrap_or(0).min(whole.height);
            let end = u32::try_from(r.y1.max(0)).unwrap_or(0).min(whole.height);
            if start < end {
                rows.push(start..end);
            }
        };
        for entry in &plan.root {
            match *entry {
                Entry::Chunk(i) => {
                    if let Some(c) = scene.chunks.get(i) {
                        let off = offset_of(&scene.properties, c.state.transform, scene.scale);
                        self.backdrop_boxes(c.id, off).for_each(&mut add);
                    }
                }
                Entry::Layer(l) => {
                    if let Some(r) = self.layer_backdrop_box(scene, plan, l) {
                        add(r);
                    }
                }
            }
        }
        for c in overlay.into_iter().flat_map(|o| &o.chunks) {
            self.backdrop_boxes(c.id, (0.0, 0.0)).for_each(&mut add);
        }
        rows.sort_unstable_by_key(|r| r.start);
        let mut merged: Vec<std::ops::Range<u32>> = Vec::new();
        for r in rows {
            if let Some(last) = merged.last_mut()
                && r.start < last.end
            {
                last.end = last.end.max(r.end);
            } else {
                merged.push(r);
            }
        }
        merged
    }

    /// A conservative guard for a read chain taller than one texture.
    /// Successive filters can depend on earlier filtered pixels.
    fn capture_read_reach(&self, scene: &Scene, overlay: Option<&Scene>, plan: &Plan) -> u32 {
        let y_scale = |transform| {
            let [_, b, _, d, ..] = compose(&scene.properties, transform, 0).unwrap_or(IDENTITY);
            b.abs() + d.abs()
        };
        let mut reach = 1_u32;
        let mut add = |display: &crate::scene::Display, scale: f32, row_scale: f32| {
            for item in &display.items {
                if let Item::Backdrop { backdrop, .. } = item {
                    let taps = super::read::backdrop_reach(backdrop.blur * scale);
                    reach = reach.saturating_add(crate::convert::f32_to_u32((taps * row_scale).ceil() + 2.0));
                }
            }
        };
        for c in &scene.chunks {
            add(&c.display, scene.scale, y_scale(c.state.transform));
        }
        if let Some(o) = overlay {
            for c in &o.chunks {
                add(&c.display, o.scale, 1.0);
            }
        }
        for (&l, lp) in &plan.layers {
            if let Some(n) = scene.properties.effect(l) {
                let margin = crate::convert::u32_to_f32(lp.blur) * y_scale(n.transform);
                reach = reach.saturating_add(crate::convert::f32_to_u32(margin.ceil() + 1.0));
            }
        }
        reach
    }

    /// The canvas's clip tree back, if a capture parked it.
    fn unpark_tree(&mut self) {
        if let Some(t) = self.parked_tree.take() {
            self.clip_tree = t;
        }
    }

    /// The canvas tiles rasterized this frame, as passes before the ones
    /// that show them.
    fn tile_passes(&mut self) -> Vec<PassPlan> {
        std::mem::take(&mut self.world.jobs)
            .into_iter()
            .map(|(tex, ops, first)| PassPlan {
                target: PassTarget::Tile(tex),
                to_canvas: IDENTITY,
                stop: 0,
                origin: (0, 0),
                size: (super::world::TILE, super::world::TILE),
                clear: first.then_some(wgpu::Color::TRANSPARENT),
                parts: vec![(None, ops)],
            })
            .collect()
    }

    /// The text-through masks waiting to be drawn, as passes.
    fn mask_passes(&mut self) -> Vec<PassPlan> {
        std::mem::take(&mut self.pending_masks)
            .into_iter()
            .map(|m| PassPlan {
                target: PassTarget::Mask(m.chunk, m.k),
                to_canvas: IDENTITY,
                stop: 0,
                origin: m.origin,
                size: m.size,
                clear: Some(wgpu::Color::TRANSPARENT),
                parts: vec![(None, m.ops)],
            })
            .collect()
    }

    /// The draws of canvas or layer entry `e`, where `visible` shows, into
    /// `into` (emptied first); a layer's passes go to `passes` first.
    #[expect(clippy::too_many_arguments, reason = "an entry and what its draws are built with")]
    fn entry_ops(
        &mut self,
        scene: &Scene,
        plan: &Plan,
        e: Entry,
        target: ReadTarget,
        built: &mut Built,
        passes: &mut Vec<PassPlan>,
        text: &mut Glyphs,
        into: &mut Vec<Op>,
    ) {
        into.clear();
        match e {
            Entry::Chunk(i) => {
                if let Some(ops) = built.ops.get(&i).and_then(|r| built.flat.get(r.clone())) {
                    into.extend_from_slice(ops);
                    return;
                }
                self.chunk_ops(scene, plan, i, target, text, into);
                let at = built.flat.len();
                built.flat.extend_from_slice(into);
                built.ops.insert(i, at..built.flat.len());
            }
            Entry::Layer(l) => {
                if let Some(composite) = self.layer_op(scene, plan, l, target, built, passes, text) {
                    composite.push(into);
                }
            }
        }
    }

    /// Layer `l` up to date (drawn again only when what it holds changed),
    /// and the draw compositing it.
    #[expect(
        clippy::too_many_arguments,
        reason = "the layer, its parent bounds and the frame's draw lists"
    )]
    fn layer_op(
        &mut self,
        scene: &Scene,
        plan: &Plan,
        l: u32,
        parent_target: ReadTarget,
        built: &mut Built,
        passes: &mut Vec<PassPlan>,
        text: &mut Glyphs,
    ) -> Option<Composite> {
        if let Some(op) = built.composites.get(&l) {
            return op.clone();
        }
        // Not drawn twice in a frame, whatever happens below.
        built.composites.insert(l, None);
        let lp = plan.layers.get(&l)?;
        let (content, region, shows) = (lp.content, lp.region, Arc::clone(&lp.shows));
        let size = round_layer((region.width, region.height));
        let frame = self.frame;
        let backdrop = scene.properties.effect(l).and_then(|node| node.backdrop);
        // The parent is an input to these pixels. The ordinary layer key
        // describes only what is inside the layer.
        let kept = backdrop.is_none()
            && self
                .layers
                .get_mut(&l)
                .filter(|c| c.content == content && c.texture.size == size)
                .map(|c| c.used = frame)
                .is_some();
        if kept {
            self.drawn.layers_kept = self.drawn.layers_kept.saturating_add(1);
        } else {
            // What its texture holds differs from what it must in these
            // texels alone (`None`: all of them are drawn).
            let bounds = shows.bounds();
            let changed = self
                .layers
                .get(&l)
                .filter(|c| backdrop.is_none() && c.content != 0 && c.texture.size == size)
                .and_then(|c| shows.changed_from(&c.shows));
            self.drawn.layer_damage = self.drawn.layer_damage.saturating_add(
                changed
                    .as_deref()
                    .unwrap_or(&[bounds])
                    .iter()
                    .map(|r| u64::try_from(r.area()).unwrap_or(0))
                    .sum(),
            );
            // What changed in it may lie outside its texture.
            let same = changed.as_ref().is_some_and(Vec::is_empty);
            let clear = changed.is_none().then_some(wgpu::Color::TRANSPARENT);
            let parts = match changed {
                Some(rects) => self.layer_parts(scene, plan, lp, &rects, passes, text),
                None => {
                    let ops = self.layer_ops(scene, plan, lp, backdrop, parent_target, passes, text);
                    let mut parts = self.work.parts();
                    parts.push((None, ops));
                    parts
                }
            };
            let texture = match self.layers.remove(&l) {
                Some(c) if c.texture.size == size => c.texture,
                old => {
                    // Outgrown or shrunk past a step: its texture is spare
                    // (nothing of this frame reads it, every read of a
                    // layer goes through its effect), and one of the new
                    // size is taken from the spare ones when there is.
                    if let Some(c) = old {
                        self.spare_layers.push(SpareLayer {
                            texture: c.texture,
                            used: c.used,
                            effect: l,
                            rested: None,
                        });
                    }
                    self.take_layer_texture(size)
                }
            };
            self.layers.insert(
                l,
                CachedLayer {
                    texture,
                    // Keep the allocation, but an ordinary layer must
                    // never reuse texels produced from a parent read.
                    content: if backdrop.is_some() { 0 } else { content },
                    shows,
                    used: frame,
                },
            );
            if same {
                self.drawn.layers_kept = self.drawn.layers_kept.saturating_add(1);
            } else {
                passes.push(PassPlan {
                    target: if backdrop.is_some() {
                        PassTarget::BackdropLayer(l)
                    } else {
                        PassTarget::Layer(l)
                    },
                    to_canvas: scene
                        .properties
                        .effect(l)
                        .and_then(|n| compose(&scene.properties, n.transform, 0))
                        .unwrap_or(IDENTITY),
                    stop: self.stop(&scene.properties, l),
                    origin: (region.x, region.y),
                    size,
                    clear,
                    parts,
                });
                self.drawn.layers = self.drawn.layers.saturating_add(1);
            }
        }
        let op = self.composite_op(scene, plan, l);
        built.composites.insert(l, op.clone());
        op
    }

    /// All that layer `lp` holds, drawn into a texture emptied for it. Each
    /// entry once, its draws straight into the layer's (a layer of
    /// thousands of chunks redrawn makes no list for each).
    #[expect(clippy::too_many_arguments, reason = "a layer and what its draws are built with")]
    fn layer_ops(
        &mut self,
        scene: &Scene,
        plan: &Plan,
        lp: &LayerPlan,
        backdrop: Option<ChunkId>,
        parent_target: ReadTarget,
        passes: &mut Vec<PassPlan>,
        text: &mut Glyphs,
    ) -> Vec<Op> {
        let visible = rect_of(lp.region);
        let mut ops = self.work.ops();
        let mut inner = Built::default();
        for &e in &lp.entries {
            match e {
                Entry::Chunk(i) => {
                    let mut target = ReadTarget::local(visible);
                    if let Some(owner) = backdrop
                        && scene.chunks.get(i).is_some_and(|chunk| chunk.id == owner)
                    {
                        target.parent = Some(BackdropInput {
                            map: lp.m.unwrap_or(IDENTITY),
                            bounds: parent_target.visible,
                            page: parent_target.page,
                        });
                    }
                    self.chunk_ops(scene, plan, i, target, text, &mut ops);
                }
                Entry::Layer(c) => {
                    if let Some(composite) =
                        self.layer_op(scene, plan, c, ReadTarget::local(visible), &mut inner, passes, text)
                    {
                        composite.push(&mut ops);
                    }
                }
            }
        }
        ops
    }

    /// What layer `lp` holds where its texture differs, `rects` of its
    /// texels: each emptied, then every entry that meets it.
    fn layer_parts(
        &mut self,
        scene: &Scene,
        plan: &Plan,
        lp: &LayerPlan,
        rects: &[Rect],
        passes: &mut Vec<PassPlan>,
        text: &mut Glyphs,
    ) -> Vec<(Option<Rect>, Vec<Op>)> {
        let visible = rect_of(lp.region);
        let mut parts = self.work.parts();
        let empty = self.emptied(visible);
        let mut built = Built::default();
        let mut entry = Vec::new();
        for r in rects {
            let mut ops = self.work.ops();
            ops.extend(empty.clone());
            for (&e, mark) in lp.entries.iter().zip(&lp.shows.entries) {
                if mark.rect.intersect(r).is_empty() {
                    continue;
                }
                let target = ReadTarget::local(visible);
                self.entry_ops(scene, plan, e, target, &mut built, passes, text, &mut entry);
                for op in entry.drain(..) {
                    push_op(&mut ops, op);
                }
            }
            parts.push((Some(*r), ops));
        }
        parts
    }

    /// Nothing written over all of a part of a target that shows `visible`.
    fn emptied(&mut self, visible: [f32; 4]) -> Option<Op> {
        let mut words = std::mem::take(&mut self.work.words);
        words.clear();
        record::Solid {
            slot: 0,
            color: rgba(Color::TRANSPARENT),
            rect: [visible[0], visible[1], visible[2] - visible[0], visible[3] - visible[1]],
            radii: None,
            inner: None,
            curve: None,
        }
        .push(&mut words);
        let at = self.transient_record(&words);
        self.work.words = words;
        at.map(Op::Fill)
    }

    /// A record of this frame only: its instance.
    pub(super) fn transient_record(&mut self, words: &[u32]) -> Option<u32> {
        let len = u32::try_from(words.len()).ok()?;
        let r = self.records.alloc(len);
        self.records.write(r.start, words);
        let i = self.index.alloc(1);
        self.index.write(i.start, &[r.start]);
        self.transient.push(r);
        self.transient_index.push(i);
        Some(i.start)
    }

    /// A state slot of this frame only.
    fn transient_slot(&mut self, state: [u32; 4]) -> u32 {
        let slot = self.slots.take();
        self.transient_slots.push(slot);
        self.tables.set_slot(&mut self.props, slot, state);
        slot
    }

    /// The canvas's background over `size`.
    fn background_op(&mut self, color: Color, size: (u32, u32)) -> Op {
        let mut words = std::mem::take(&mut self.work.words);
        words.clear();
        record::Solid {
            slot: 0,
            color: rgba(color),
            rect: [
                0.0,
                0.0,
                crate::convert::u32_to_f32(size.0),
                crate::convert::u32_to_f32(size.1),
            ],
            radii: None,
            inner: None,
            curve: None,
        }
        .push(&mut words);
        let at = self.transient_record(&words).unwrap_or(0);
        self.work.words = words;
        Op::Quads {
            extra: Extra::None,
            instances: at..at.saturating_add(1),
        }
    }

    /// The draw compositing layer `l` into its target.
    fn composite_op(&mut self, scene: &Scene, plan: &Plan, l: u32) -> Option<Composite> {
        let lp = plan.layers.get(&l)?;
        let node = scene.properties.effect(l)?;
        let s = scene.scale;
        let output = self.layer_output(lp);
        let region = pixel_rect(output);
        let fwd = lp.m.unwrap_or(IDENTITY);
        let inverse = path::invert(fwd).unwrap_or([0.0; 6]);
        let q = self.layer_quad(plan, l)?;
        let (input_filters, colors) = super::read::split_filters(&node.filters, s);
        let (read, extra) = if !input_filters.is_empty() {
            let (k, extra) = self.foreground_read(l, lp.region, output, input_filters, s)?;
            (Some(k), extra)
        } else {
            (None, Extra::Layer(l))
        };
        // Its output clip clips it here, in its target, after its filters
        // and resampling (Chrome's output clip); its content's clips below
        // that one clipped its content inside it.
        let slot = self.transient_slot([0, node.clip, node.parent, 0]);
        let mut words = Vec::new();
        record::Layer {
            slot,
            opacity: node.opacity,
            quad: [q[0], q[1], q[2] - q[0], q[3] - q[1]],
            region,
            inverse,
            colors,
            mask: node.mask.as_ref().map(|g| line_and_stops(g, s)),
        }
        .push(&mut words);
        let at = self.transient_record(&words)?;
        Some(Composite {
            backdrop_layer: node.backdrop.map(|_| l),
            read,
            draw: Op::Quads {
                extra,
                instances: at..at.saturating_add(1),
            },
        })
    }

    /// Chunk `i`'s draws this frame, where `visible` (its target's pixels)
    /// shows, added to `ops`.
    fn chunk_ops(
        &mut self,
        scene: &Scene,
        plan: &Plan,
        i: usize,
        read_target: ReadTarget,
        text: &mut Glyphs,
        ops: &mut Vec<Op>,
    ) {
        let Some(c) = scene.chunks.get(i) else { return };
        // Its runs, taken out while its draws are made and put back.
        let Some(segs) = self.kept.get_mut(&c.id).map(|k| std::mem::take(&mut k.segs)) else {
            return;
        };
        self.chunk_segs_ops(scene, plan, i, &segs, read_target, text, ops);
        if let Some(k) = self.kept.get_mut(&c.id) {
            k.segs = segs;
        }
    }

    /// [`Self::chunk_ops`], chunk `i`'s runs `segs`.
    #[expect(
        clippy::too_many_arguments,
        reason = "a chunk, its runs, where it is drawn, and the list drawn into"
    )]
    fn chunk_segs_ops(
        &mut self,
        scene: &Scene,
        plan: &Plan,
        i: usize,
        segs: &[Seg],
        read_target: ReadTarget,
        text: &mut Glyphs,
        ops: &mut Vec<Op>,
    ) {
        let props = &scene.properties;
        let visible = read_target.visible;
        let s = scene.scale;
        let Some(c) = scene.chunks.get(i) else { return };
        let Some(k) = self.kept.get(&c.id) else { return };
        let (base, display, slot) = (k.index.map_or(0, |i| i.start), Arc::clone(&k.display), k.slot);
        let Fx { fold, slide, .. } = plan.fx_of(c.state.effect);
        let off = offset_of(props, c.state.transform, s);
        match plan.routes.get(i).copied().unwrap_or(Route::Skip) {
            Route::Skip => {}
            Route::Quads { target } => {
                let until = props.effect(target).map_or(0, |n| n.transform);
                let mut device = None;
                for &seg in segs {
                    match seg {
                        Seg::Quads { extra, start, end } => push_op(
                            ops,
                            Op::Quads {
                                extra,
                                instances: base.saturating_add(start)..base.saturating_add(end),
                            },
                        ),
                        Seg::Item(n) | Seg::TintedBackdrop(n, _) => {
                            let Some(item) = usize::try_from(n).ok().and_then(|n| display.items.get(n)) else {
                                continue;
                            };
                            if matches!(item, Item::Backdrop { .. } | Item::Blended { .. }) {
                                // Read in its box, whatever clips it: the
                                // draw is clipped by its slot.
                                self.read_ops(ops, item, s, off, slot, read_target, seg.tint());
                                continue;
                            }
                            let clip = *device.get_or_insert_with(|| self.pclip(props, c.state.clip, target));
                            // Cut to what its chain keeps in the target
                            // (up to its output clip) where the target is
                            // the canvas's space.
                            let kept = self.clip_tree.bounds_until(c.state.clip, self.stop(props, target));
                            let shown = match kept {
                                Some(k) if compose(props, until, 0).is_none() => intersect(visible, k),
                                _ => visible,
                            };
                            self.item_ops(ops, item, s, off, shown, clip, fold, text);
                        }
                    }
                }
            }
            Route::Matrix { target, m } => {
                let g = path::then([1.0, 0.0, 0.0, 1.0, off.0, off.1], m);
                // Its one chain, across the scales and turns: each clip
                // tested in its own space.
                let clip = self.pclip(props, c.state.clip, target);
                // Its state without its offset, which `g` holds.
                let mut state = None;
                for (n, item) in display.items.iter().enumerate() {
                    if Through::of(item) == Through::Sampled {
                        let slot =
                            *state.get_or_insert_with(|| self.transient_slot([0, c.state.clip, c.state.effect, 0]));
                        self.through_ops(ops, item, s, g, visible, slot, c.id, text);
                        continue;
                    }
                    let moved = display.sliding.filter(|m| m.item == n).map(|m| m.moved(item, slide));
                    let item = moved.as_ref().unwrap_or(item);
                    self.matrix_ops(ops, item, s, g, visible, clip, 0, fold, text);
                }
            }
        }
    }

    /// A shadow, an image or a colour glyph drawn through `g` (its space to
    /// the target), resampled by itself: a record of this frame, under the
    /// state `slot`.
    #[expect(clippy::too_many_arguments, reason = "an item and where it is drawn")]
    fn through_ops(
        &mut self,
        ops: &mut Vec<Op>,
        item: &Item,
        s: f32,
        g: [f32; 6],
        visible: [f32; 4],
        slot: u32,
        id: ChunkId,
        text: &mut Glyphs,
    ) {
        let (Some(inverse), Some(reach)) = (path::invert(g), item.reach(s)) else {
            return;
        };
        let q = mapped(reach, g);
        let q = [q[0] - 1.0, q[1] - 1.0, q[2] + 1.0, q[3] + 1.0];
        let shown = intersect(q, visible);
        if shown[0] >= shown[2] || shown[1] >= shown[3] {
            return;
        }
        if let Item::Image { source, .. } = item {
            self.image_levels(source);
        }
        let mut enc = std::mem::take(&mut self.work.encoding);
        self.encode_items(std::slice::from_ref(item), s, false, slot, id, &mut enc, text);
        let extra = enc.segs.first().and_then(|seg| match seg {
            Seg::Quads { extra, .. } => Some(*extra),
            _ => None,
        });
        let mut words = std::mem::take(&mut self.work.words);
        words.clear();
        record::Through {
            slot,
            quad: [q[0], q[1], q[2] - q[0], q[3] - q[1]],
            inverse,
            record: &enc.words,
        }
        .push(&mut words);
        self.work.encoding = enc.emptied();
        let at = extra.and_then(|extra| Some((extra, self.transient_record(&words)?)));
        self.work.words = words;
        if let Some((extra, at)) = at {
            push_op(
                ops,
                Op::Quads {
                    extra,
                    instances: at..at.saturating_add(1),
                },
            );
        }
    }

    /// The path `key` stands for (a box's, [`Self::matrix_ops`]): the one
    /// made last for it while it is kept ([`SHAPE_FRAMES`]), else `build`'s.
    fn shape_path(&mut self, key: ShapeKey, build: impl FnOnce() -> Path) -> Path {
        let frame = self.frame;
        let kept = self.shape_paths.entry(key).or_insert_with(|| (build(), frame));
        kept.1 = frame;
        kept.0.clone()
    }

    /// The path-and-curve clip entry of clip `id`'s walk, for target
    /// `target` (a layer's effect, 0 for the canvas): the clip tree's
    /// entry mapped from the target's space rather than the canvas's, its
    /// next's entry after it, up to the target's output clip ([`Self::stop`]).
    fn pclip(&mut self, props: &Properties, id: u32, target: u32) -> u32 {
        let until = props.effect(target).map_or(0, |n| n.transform);
        let stop = self.stop(props, target);
        self.fr
            .pclip(&self.clip_tree, id, (until, stop), || compose(props, until, 0))
    }

    /// Where a draw into target `target` (a layer's effect, 0 for the
    /// canvas) ends its clip chains: the depth of the layer's output clip
    /// (Chrome's), which clips its composite instead; 0, the whole chain.
    fn stop(&self, props: &Properties, target: u32) -> u32 {
        if target == 0 {
            return 0;
        }
        props.effect(target).map_or(0, |n| self.clip_tree.depth(n.clip))
    }

    /// The draws of a chunk's path or curve glyph moved by `off`, drawn this frame.
    #[expect(clippy::too_many_arguments, reason = "an item and how it is drawn")]
    pub(super) fn item_ops(
        &mut self,
        ops: &mut Vec<Op>,
        item: &Item,
        s: f32,
        off: (f32, f32),
        visible: [f32; 4],
        device_clip: u32,
        alpha: f32,
        text: &mut Glyphs,
    ) {
        match item {
            Item::Path { origin, path, style } => {
                let m = [s, 0.0, 0.0, s, origin.0.mul_add(s, off.0), origin.1.mul_add(s, off.1)];
                self.push_path(ops, path, style, m, visible, device_clip, 0, alpha);
            }
            Item::Glyph { key, x, y, color } => {
                let m = glyph_matrix(
                    key,
                    crate::convert::i32_to_f32(*x) + off.0,
                    crate::convert::i32_to_f32(*y) + off.1,
                    None,
                );
                self.push_slug(ops, text, key, m, *color, alpha, device_clip, 0);
            }
            Item::Data(d) => {
                self.data.note(d, s, off);
                if let Some(at) = self
                    .data
                    .prepare(&self.device, &self.queue, d, s, off, device_clip, alpha)
                {
                    push_op(ops, Op::Data(at));
                }
            }
            Item::World(v) => self.world_ops(ops, v, s, off, visible, device_clip, alpha, text),
            _ => {}
        }
    }

    /// `item` drawn through `g` (its space to the target, a scale or a
    /// turn in it): quads as paths, glyphs as curves, icons as their paths.
    #[expect(clippy::too_many_arguments, reason = "an item and where it is drawn")]
    fn matrix_ops(
        &mut self,
        ops: &mut Vec<Op>,
        item: &Item,
        s: f32,
        g: [f32; 6],
        visible: [f32; 4],
        device: u32,
        local: u32,
        alpha: f32,
        text: &mut Glyphs,
    ) {
        let fill = |c: Color| PathStyle::fill(Gradient::Solid(c));
        let phys_bounds = |b: Bounds| Bounds {
            x: b.x * s,
            y: b.y * s,
            width: b.width * s,
            height: b.height * s,
        };
        let scaled = |r: Corners| Corners {
            top_left: r.top_left * s,
            top_right: r.top_right * s,
            bottom_right: r.bottom_right * s,
            bottom_left: r.bottom_left * s,
        };
        // A box as a path, the one made for the same box lately (a box
        // under a turn that moves is drawn so every frame).
        let rounded = |me: &mut Self, b: Bounds, r: Corners| {
            let b = phys_bounds(b);
            let r = scaled(r);
            let key = ShapeKey::Rounded(contour_key(b, r));
            me.shape_path(key, || Path::rounded_rect(b, r).build())
        };
        match item {
            Item::Rect { bounds, color } => {
                let path = rounded(self, *bounds, Corners::default());
                self.push_path(ops, &path, &fill(*color), g, visible, device, local, alpha);
            }
            Item::RoundedRect { bounds, radius, color } => {
                let path = rounded(self, *bounds, *radius);
                self.push_path(ops, &path, &fill(*color), g, visible, device, local, alpha);
            }
            Item::Band {
                outer,
                outer_radius,
                inner,
                inner_radius,
                color,
            } => {
                let (o, ro) = (phys_bounds(*outer), scaled(*outer_radius));
                let (i, ri) = (phys_bounds(*inner), scaled(*inner_radius));
                let key = ShapeKey::Band(contour_key(o, ro), contour_key(i, ri));
                let path = self.shape_path(key, || Path::band(o, ro, i, ri).build());
                self.push_path(ops, &path, &fill(*color), g, visible, device, local, alpha);
            }
            Item::Superellipse {
                outer,
                outer_radius,
                inner,
                inner_radius,
                k,
                color,
            } => {
                let (o, ro) = (phys_bounds(*outer), scaled(*outer_radius));
                let (i, ri) = (phys_bounds(*inner), scaled(*inner_radius));
                let key = ShapeKey::Superellipse(contour_key(o, ro), contour_key(i, ri), k.to_bits());
                let path = self.shape_path(key, || Path::superellipse_band(o, ro, i, ri, *k).build());
                self.push_path(ops, &path, &fill(*color), g, visible, device, local, alpha);
            }
            Item::Gradient {
                bounds,
                radius,
                gradient,
            } => {
                let path = rounded(self, *bounds, *radius);
                // The gradient's line in the path's (physical) space.
                let paint = match gradient {
                    Gradient::Linear { start, end, stops } => Gradient::Linear {
                        start: (start.0 * s, start.1 * s),
                        end: (end.0 * s, end.1 * s),
                        stops: stops.clone(),
                    },
                    solid @ Gradient::Solid(_) => solid.clone(),
                };
                self.push_path(ops, &path, &PathStyle::fill(paint), g, visible, device, local, alpha);
            }
            Item::Glyph { key, x, y, color } => {
                let m = glyph_matrix(
                    key,
                    crate::convert::i32_to_f32(*x),
                    crate::convert::i32_to_f32(*y),
                    Some(g),
                );
                self.push_slug(ops, text, key, m, *color, alpha, device, local);
            }
            Item::Icon {
                icon,
                size,
                color,
                stroke_width,
                x,
                y,
            } => {
                let Some(drawing) = icon.drawing() else { return };
                let k = crate::convert::u32_to_f32(*size) / drawing.view.max(1e-3);
                let m = path::then(
                    [
                        k,
                        0.0,
                        0.0,
                        k,
                        crate::convert::i32_to_f32(*x),
                        crate::convert::i32_to_f32(*y),
                    ],
                    g,
                );
                for (part, style) in icon_parts(drawing, *stroke_width, *color) {
                    self.push_path(ops, &part, &style, m, visible, device, local, alpha);
                }
            }
            Item::Path { origin, path, style } => {
                let m = path::then([s, 0.0, 0.0, s, origin.0 * s, origin.1 * s], g);
                self.push_path(ops, path, style, m, visible, device, local, alpha);
            }
            // The first two are resampled by themselves ([`Self::through_ops`]);
            // an effect that holds one of the others takes a layer ([`Through`]).
            Item::Shadow { .. }
            | Item::Image { .. }
            | Item::TextThrough { .. }
            | Item::Data(_)
            | Item::World(_)
            | Item::Backdrop { .. }
            | Item::Blended { .. } => {}
        }
    }

    /// Path `path` through `m` (its space to the target).
    #[expect(clippy::too_many_arguments, reason = "a path and how it is drawn")]
    pub(super) fn push_path(
        &mut self,
        ops: &mut Vec<Op>,
        path: &Path,
        style: &PathStyle,
        m: [f32; 6],
        visible: [f32; 4],
        device_clip: u32,
        local_clip: u32,
        alpha: f32,
    ) {
        let (color, gradient) = path::paint_of(&style.paint, &mut self.fr.stops);
        let paint = Paint {
            color,
            gradient,
            alpha,
            device_clip,
            local_clip,
        };
        if let Some(d) = self
            .paths
            .draw(&self.device, &self.queue, path, style, m, visible, &paint, false)
        {
            push_op(ops, Op::Path(d.instances));
        }
    }

    /// Glyph `key` as curves, through `m` (curve pixels, y up, to the target).
    #[expect(clippy::too_many_arguments, reason = "a glyph and how it is drawn")]
    pub(super) fn push_slug(
        &mut self,
        ops: &mut Vec<Op>,
        text: &mut Glyphs,
        key: &GlyphKey,
        m: [f32; 6],
        color: Color,
        alpha: f32,
        device_clip: u32,
        local_clip: u32,
    ) {
        let skey = SlugKey::of(key, self.darkened);
        let Some(blob) = self.slugs.blob(&self.device, &self.queue, skey, || text.curves(key)) else {
            return;
        };
        let [r, g, b, _] = color.to_rgba8();
        let row =
            crate::convert::u32_to_f32(u32::try_from(MaskGamma::luminance_row(&self.gamma, [r, g, b])).unwrap_or(0));
        let index = u32::try_from(self.fr.slugs.len() / (SLUG * 4)).unwrap_or(u32::MAX);
        let mut c = rgba(color);
        c[3] *= alpha;
        self.fr.slugs.extend_from_slice(&blob.extents);
        self.fr.slugs.extend_from_slice(&[m[0], m[1], m[2], m[3]]);
        self.fr
            .slugs
            .extend_from_slice(&[m[4], m[5], f32::from_bits(blob.range.start), row]);
        self.fr.slugs.extend_from_slice(&c);
        self.fr.slugs.extend_from_slice(&[
            f32::from_bits(device_clip),
            f32::from_bits(local_clip),
            f32::from_bits(self.paths.clip_skip.word()),
            0.0,
        ]);
        push_op(ops, Op::Slug(index..index.saturating_add(1)));
    }

    /// A texture `size` for a layer: a spare one of that size, the last
    /// used first (then the highest effect id: no tie is left to the order
    /// spares were stored in), else a new one.
    fn take_layer_texture(&mut self, size: (u32, u32)) -> Texture {
        let spare = self
            .spare_layers
            .iter()
            .enumerate()
            .filter(|(_, s)| s.texture.size == size)
            .max_by_key(|(_, s)| (s.used, s.effect))
            .map(|(i, _)| i);
        match spare {
            Some(i) => self.spare_layers.swap_remove(i).texture,
            None => self.layer_texture(size),
        }
    }

    /// Layers no effect drew in this frame are spare; spare ones and layers
    /// not composited for [`LAYER_FRAMES`] are let go, and past the budget
    /// the oldest spare ones first, then the oldest layers.
    pub(super) fn end_layers(&mut self) {
        let frame = self.frame;
        let live = &self.layered;
        let gone = self
            .layers
            .extract_if(|e, l| !live.contains(e) || frame.saturating_sub(l.used) >= LAYER_FRAMES)
            .map(|(effect, l)| SpareLayer {
                texture: l.texture,
                used: l.used,
                effect,
                rested: None,
            });
        self.spare_layers.extend(gone);
        self.trim_layers();
        for slot in self.transient_slots.drain(..) {
            self.slots.give(slot);
        }
    }

    /// Hold the layers and spare textures to their limits: spare ones not
    /// composited for [`LAYER_FRAMES`] are let go, and past
    /// [`LAYER_BUDGET`] the oldest spare ones first, then the oldest
    /// layers, ties broken by effect id and size. At a frame's end and a
    /// capture's (which can outgrow a layer again and again with no frame).
    pub(super) fn trim_layers(&mut self) {
        let frame = self.frame;
        self.spare_layers
            .retain(|s| frame.saturating_sub(s.used) < LAYER_FRAMES);
        let mut total: usize = self
            .layers
            .values()
            .map(|l| l.texture.bytes())
            .chain(self.spare_layers.iter().map(|s| s.texture.bytes()))
            .sum();
        while total > LAYER_BUDGET {
            let oldest_spare = self
                .spare_layers
                .iter()
                .enumerate()
                .min_by_key(|(_, s)| (s.used, s.effect, s.texture.size))
                .map(|(i, _)| i);
            if let Some(i) = oldest_spare {
                let s = self.spare_layers.swap_remove(i);
                total = total.saturating_sub(s.texture.bytes());
                continue;
            }
            let Some((&oldest, _)) = self.layers.iter().min_by_key(|(e, l)| (l.used, **e)) else {
                break;
            };
            if let Some(l) = self.layers.remove(&oldest) {
                total = total.saturating_sub(l.texture.bytes());
            }
        }
    }

    /// If an expired arena shrank, release the bind group's reference to its old buffer too.
    fn age_slugs(&mut self, now: u64) {
        let generation = self.slugs.blobs.generation;
        self.slugs.age(&self.device, &self.queue, now);
        if self.slugs.blobs.generation != generation {
            self.bind_groups.slug = None;
        }
    }

    /// The renderer at rest at `now`: its thread has nothing to draw and
    /// will draw no frame to age spare textures by. Each spare is aged by
    /// the clock from when the renderer was first at rest with it, and let
    /// go [`SPARE_REST`] after; when the next is due, for the thread to
    /// wake then (once), or `None` when none is held.
    pub(crate) fn rest(&mut self, now: std::time::Instant) -> Option<std::time::Instant> {
        for s in &mut self.spare_layers {
            s.rested.get_or_insert(now);
        }
        self.spare_layers
            .retain(|s| s.rested.is_none_or(|at| now.saturating_duration_since(at) < SPARE_REST));
        self.age_slugs(crate::clock::nanos(now));
        let glyphs = self.slugs.next_wake();
        self.spare_layers
            .iter()
            .filter_map(|s| s.rested?.checked_add(SPARE_REST))
            .chain(glyphs)
            .min()
    }

    /// Upload what changed and draw `passes` (into `external` where they
    /// say); the GPU calls they issued, for the caller to keep or not.
    #[expect(clippy::too_many_lines, reason = "a frame's uploads and passes, in order")]
    fn submit(&mut self, passes: &[PassPlan], external: Option<&wgpu::Texture>, frame: Option<u64>) -> Encoded {
        #[cfg(all(target_os = "macos", any(debug_assertions, feature = "testing")))]
        let _capture = self.canvas.as_ref().and_then(|canvas| {
            let path = std::env::var("GUI_METAL_CAPTURE").ok()?;
            if std::env::var_os("GUI_CAPTURE_WINDOW_ONLY").is_some()
                && !passes.iter().any(|p| matches!(p.target, PassTarget::Blit))
            {
                return None;
            }
            gui_display::metal::capture(&canvas.texture, &path)
        });
        let mut encoded = Encoded::default();
        let (device, queue) = (&self.device, &self.queue);
        let (mut bytes, bases) = self.tables.upload(&mut self.props, device, queue, self.slots.len());
        bytes = bytes
            .saturating_add(self.records.upload(device, queue))
            .saturating_add(self.index.upload(device, queue));
        // Each table's bytes into one buffer kept across frames.
        let mut floats = std::mem::take(&mut self.work.bytes);
        floats_into(&self.fr.pclips, &mut floats);
        bytes = bytes.saturating_add(self.pclips.update(device, queue, &floats));
        let stops: &[f32] = if self.fr.stops.is_empty() {
            &[0.0; 8]
        } else {
            &self.fr.stops
        };
        floats_into(stops, &mut floats);
        bytes = bytes.saturating_add(self.stops.update(device, queue, &floats));
        let slugs: &[f32] = if self.fr.slugs.is_empty() {
            &[0.0; 4]
        } else {
            &self.fr.slugs
        };
        floats_into(slugs, &mut floats);
        bytes = bytes.saturating_add(self.slug_instances.update(device, queue, &floats));
        self.work.bytes = floats;
        let stride = usize::try_from(self.uniform_stride).unwrap_or(256);
        let mut globals = std::mem::take(&mut self.work.globals);
        globals.clear();
        let mut block = |size: (u32, u32), origin: (i32, i32), to_canvas: [f32; 6], stop: u32| {
            let at = globals.len();
            globals.resize(at.saturating_add(stride), 0);
            let b = globals.get_mut(at..).unwrap_or_default();
            let [a, b_, c, d, e, f] = to_canvas;
            let block = super::contract::Globals {
                size: [crate::convert::u32_to_f32(size.0), crate::convert::u32_to_f32(size.1)],
                origin: [
                    crate::convert::i32_to_f32(origin.0),
                    crate::convert::i32_to_f32(origin.1),
                ],
                bases,
                to_canvas: [a, b_, c, d],
                to_canvas_t: [e, f],
                stop,
                grid: u32::from(super::clips::own_grid(Some(to_canvas))),
            };
            for (d, v) in b.iter_mut().zip(bytemuck::bytes_of(&block)) {
                *d = *v;
            }
        };
        for pass in passes {
            block(pass.size, pass.origin, pass.to_canvas, pass.stop);
        }
        // The icon coverage pages' passes, after the frame's.
        let side = self.mono.side();
        block((side, side), (0, 0), IDENTITY, 0);
        if globals != self.globals_shown {
            self.globals.write(device, queue, &globals);
            bytes = bytes.saturating_add(u64::try_from(globals.len()).unwrap_or(0));
            // What was shown is the buffer the next frame lays out into.
            std::mem::swap(&mut self.globals_shown, &mut globals);
        }
        self.work.globals = globals;
        bytes = bytes.saturating_add(self.paths.upload(&self.device, &self.queue));
        bytes = bytes.saturating_add(self.prepare_reads());
        self.refresh_bind_groups();
        let surface = if passes
            .iter()
            .any(|p| matches!(p.target, PassTarget::Blit | PassTarget::Surface))
        {
            self.window_view()
        } else {
            None
        };
        let mut encoder = super::foreign(|| {
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("gui frame"),
            })
        });
        self.paths.flush(&mut encoder);
        if let Some(c) = &self.bind_groups.compute
            && self.paths.pending.is_some()
        {
            let stamp = self.data.stamp(crate::chunk::runtime::Stamped::Paths);
            let stamp = stamp.and_then(|at| Some((self.data.query_set()?, at)));
            self.paths
                .encode(&mut encoder, &self.pipelines.compute, &c.group, stamp);
        }
        self.data.encode(
            &self.device,
            &self.queue,
            &mut encoder,
            (&self.globals.buffer, self.globals.generation),
            (&self.pclips.buffer, self.pclips.generation),
        );
        let data_uploaded = std::mem::take(&mut self.data.store.uploaded);
        #[cfg(feature = "testing")]
        {
            let resident = std::mem::take(&mut self.data.store.resident_uploaded);
            let m4 = std::mem::take(&mut self.data.store.m4_uploaded);
            if (resident != 0 || m4 != 0)
                && let Some(super::Surface::Virtual(surface)) = self.window.as_ref().map(|window| &window.surface)
                && let Some(display) = &surface.script
            {
                display.note_chart_upload(resident, m4);
            }
        }
        bytes = bytes.saturating_add(data_uploaded);
        let stride = self.uniform_stride;
        let pass_offset = |i: usize| u32::try_from(u64::try_from(i).unwrap_or(0).saturating_mul(stride)).unwrap_or(0);
        // Icons into their coverage pages first: the frame's passes read them.
        let mask_globals = passes.len();
        if let Some(paths) = &self.bind_groups.path {
            for m in &self.masks {
                let page = self.mono.page_view(m.page);
                let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("gui icon coverage"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &page,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                rp.set_pipeline(&self.pipelines.mask);
                rp.set_bind_group(0, &paths.group, &[pass_offset(mask_globals)]);
                rp.draw(0..4, m.instances.clone());
                encoded.all.draw(1, 1);
            }
        }
        self.masks.clear();
        let external_view = external.map(|t| super::foreign(|| t.create_view(&wgpu::TextureViewDescriptor::default())));
        let targets = PassTargets {
            surface: surface.as_ref(),
            external,
            external_view: external_view.as_ref(),
            backdrops: passes
                .iter()
                .enumerate()
                .filter_map(|(i, pass)| match pass.target {
                    PassTarget::BackdropLayer(layer) => Some((layer, (pass, pass_offset(i)))),
                    _ => None,
                })
                .collect(),
        };
        // Raw commands cannot share an encoder with wgpu. Only a terminal
        // copy can follow this command buffer. Overlays keep the WGSL pass.
        #[cfg(target_os = "macos")]
        let present = passes.last().and_then(|p| {
            #[cfg(test)]
            if std::env::var_os("GUI_PORTABLE_GPU").is_some() {
                return None;
            }
            if !matches!(p.target, PassTarget::Blit) {
                return None;
            }
            let target = surface.as_ref()?;
            let clear = p.clear?;
            let canvas = self.canvas.as_ref()?;
            let commands =
                super::foreign(|| gui_display::metal::copy(&self.device, &canvas.texture, target.texture()))?;
            #[cfg(test)]
            {
                self.used_tile = true;
            }
            Some((commands, target, clear))
        });
        #[cfg(target_os = "macos")]
        let mut after_copy = None;
        for (i, pass) in passes.iter().enumerate() {
            #[cfg(target_os = "macos")]
            if i.checked_add(1) == Some(passes.len())
                && let Some((_, target, clear)) = &present
            {
                // wgpu would otherwise zero the untracked drawable at
                // present. This also initializes uncovered resize pixels.
                // The native tile pass is in the *next* command buffer.
                // Bracket it with one Main pair across the clear and a
                // trailing load/store of the same drawable. The interval
                // includes both boundary passes and queue gaps, not scanout.
                let stamp = self.data.stamp(crate::chunk::runtime::Stamped::Main);
                let stamps = stamp.and_then(|at| Some((self.data.query_set()?, at)));
                drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("gui drawable background"),
                    timestamp_writes: stamps.map(|(query_set, at)| wgpu::RenderPassTimestampWrites {
                        query_set,
                        beginning_of_pass_write_index: Some(at),
                        end_of_pass_write_index: None,
                    }),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(*clear),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                }));
                if let Some((query_set, at)) = stamps {
                    let mut tail = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("gui after Metal copy"),
                    });
                    drop(tail.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("gui drawable copy complete"),
                        timestamp_writes: Some(wgpu::RenderPassTimestampWrites {
                            query_set,
                            beginning_of_pass_write_index: None,
                            end_of_pass_write_index: Some(at.saturating_add(1)),
                        }),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: target,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    }));
                    after_copy = Some(tail.finish());
                }
                continue;
            }
            if !matches!(pass.target, PassTarget::BackdropLayer(_)) {
                let stamp = self.data.stamp(crate::chunk::runtime::Stamped::Main);
                let calls = self.encode_pass(&mut encoder, &targets, pass, pass_offset(i), stamp, None);
                if matches!(pass.target, PassTarget::Canvas) {
                    encoded.canvas.add(calls.own);
                }
                encoded.all.add(calls.total());
            }
        }
        self.data.finish(&mut encoder, frame);
        let uploads = self.data.store.take_uploads();
        super::foreign(|| {
            let commands = uploads.into_iter().chain([encoder.finish()]);
            #[cfg(target_os = "macos")]
            let commands = commands
                .chain(present.map(|(commands, _, _)| commands))
                .chain(after_copy);
            self.queue.submit(commands)
        });
        self.data.after_submit(&self.queue);
        if passes.iter().any(|p| matches!(p.target, PassTarget::Blit))
            && let Some(w) = self.window.as_mut()
        {
            if surface.is_some() {
                w.blitted = true;
            } else {
                // Meant to present and got no texture: what the canvas
                // holds is owed to the window, and the next frame presents
                // it, damage or not.
                w.stale = true;
            }
        }
        self.drawn.submitted = true;
        self.drawn.uploaded = self.drawn.uploaded.saturating_add(bytes);
        encoded
    }

    /// Encode a pass, suspending it at a destination read or dependent layer;
    /// the GPU calls it issued itself and those of the backdrop passes
    /// nested in it.
    #[expect(clippy::too_many_lines, reason = "the draw loop and its pass state")]
    fn encode_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        targets: &PassTargets<'_>,
        pass: &PassPlan,
        offset: u32,
        stamp: Option<u32>,
        parent: Option<ReadSource<'_>>,
    ) -> PassCalls {
        let mut tally = Calls::default();
        let mut nested = Calls::default();
        let slug = if self.banded_ok == Some(false) {
            &self.pipelines.slug_full
        } else {
            &self.pipelines.slug_banded
        };
        let target = match pass.target {
            PassTarget::Canvas => self.canvas.as_ref().map(|c| &c.view),
            PassTarget::Layer(l) | PassTarget::BackdropLayer(l) => self.layers.get(&l).map(|c| &c.texture.view),
            PassTarget::Mask(id, k) => self
                .kept
                .get(&id)
                .and_then(|kept| kept.masks.get(usize::try_from(k).ok()?))
                .map(|t| &t.view),
            PassTarget::Blit | PassTarget::Surface => targets.surface,
            PassTarget::External => targets.external_view,
            PassTarget::Tile(id) => self.data.store.texture(id).map(|t| &t.view),
        };
        let Some(target) = target else {
            return PassCalls::default();
        };
        // What a read copies from: the targets that can be read back.
        let source = match pass.target {
            PassTarget::Canvas => self.canvas.as_ref().map(|c| &c.texture),
            PassTarget::Layer(l) | PassTarget::BackdropLayer(l) => self.layers.get(&l).map(|c| &c.texture.texture),
            PassTarget::External => targets.external,
            _ => None,
        };
        let source = source.map(|texture| ReadSource {
            texture,
            origin: pass.origin,
            size: pass.size,
        });
        let load = match pass.clear {
            Some(c) => wgpu::LoadOp::Clear(c),
            None => wgpu::LoadOp::Load,
        };
        let stamps = stamp.and_then(|at| Some((self.data.query_set()?, at)));
        // A read ends the pass and begins it again: the first part
        // stamps its start, the last its end.
        let reads = pass
            .parts
            .iter()
            .flat_map(|(_, ops)| ops)
            .filter(|o| matches!(o, Op::Read(_) | Op::BackdropLayer(_)))
            .count();
        let begin = |encoder: &mut wgpu::CommandEncoder, load: wgpu::LoadOp<wgpu::Color>, part: usize| {
            super::foreign(|| {
                encoder
                    .begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("gui pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: target,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load,
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        timestamp_writes: stamps.filter(|_| part == 0 || part == reads).map(|(set, at)| {
                            wgpu::RenderPassTimestampWrites {
                                query_set: set,
                                beginning_of_pass_write_index: (part == 0).then_some(at),
                                end_of_pass_write_index: (part == reads).then(|| at.saturating_add(1)),
                            }
                        }),
                        ..Default::default()
                    })
                    .forget_lifetime()
            })
        };
        let mut part = 0_usize;
        let mut rp = Some(begin(encoder, load, part));
        if matches!(pass.target, PassTarget::Blit) {
            if let (Some(c), Some(rp)) = (&self.canvas, rp.as_mut()) {
                // Pixel for pixel, the canvas's size at most: the
                // rest of a larger surface is the pass's clear.
                let (sw, sh) = self.window.as_ref().map_or(c.size, |w| w.size());
                super::foreign(|| {
                    rp.set_scissor_rect(0, 0, c.size.0.min(sw), c.size.1.min(sh));
                    rp.set_pipeline(&self.pipelines.blit);
                    rp.set_bind_group(0, &c.blit, &[]);
                    rp.draw(0..3, 0..1);
                });
            }
            super::foreign(|| drop(rp.take()));
            return PassCalls::default();
        }
        // An overlay over a surface not the canvas's size (a resize the
        // UI has not laid out yet) draws at the canvas's size, in the
        // corner with the canvas blitted there, cut to the surface.
        let mut drawn = pass.size;
        let mut fitted = false;
        if matches!(pass.target, PassTarget::Surface)
            && let Some(s) = self.window.as_ref().map(|w| w.size())
            && s != pass.size
            && let Some(rp) = rp.as_mut()
        {
            fitted = true;
            drawn = (pass.size.0.min(s.0), pass.size.1.min(s.1));
            let (w, h) = (
                crate::convert::u32_to_f32(pass.size.0),
                crate::convert::u32_to_f32(pass.size.1),
            );
            super::foreign(|| {
                rp.set_viewport(0.0, 0.0, w, h, 0.0, 1.0);
                rp.set_scissor_rect(0, 0, drawn.0, drawn.1);
            });
        }
        for (scissor, ops) in &pass.parts {
            let mut clipped = None;
            if let Some(r) = scissor {
                let (w, h) = (
                    i32::try_from(drawn.0).unwrap_or(i32::MAX),
                    i32::try_from(drawn.1).unwrap_or(i32::MAX),
                );
                let (x0, y0) = (r.x0.clamp(0, w), r.y0.clamp(0, h));
                let (x1, y1) = (r.x1.clamp(x0, w), r.y1.clamp(y0, h));
                let (Ok(x), Ok(y), Ok(sw), Ok(sh)) = (
                    u32::try_from(x0),
                    u32::try_from(y0),
                    u32::try_from(x1.saturating_sub(x0)),
                    u32::try_from(y1.saturating_sub(y0)),
                ) else {
                    continue;
                };
                if sw == 0 || sh == 0 {
                    continue;
                }
                clipped = Some((x, y, sw, sh));
                if let Some(rp) = rp.as_mut() {
                    super::foreign(|| rp.set_scissor_rect(x, y, sw, sh));
                }
            }
            // Which pipeline is bound: switched only when the next draw needs another.
            let mut bound: Option<u8> = None;
            let mut extra_bound: Option<Extra> = None;
            for d in ops {
                if matches!(d, Op::Read(_) | Op::BackdropLayer(_)) {
                    super::foreign(|| drop(rp.take()));
                    match *d {
                        Op::Read(k) => {
                            let from_parent = usize::try_from(k)
                                .ok()
                                .and_then(|i| self.fr.reads.get(i))
                                .is_some_and(super::read::Read::uses_parent);
                            let from = if from_parent { parent } else { source };
                            self.encode_read(encoder, from, k, *scissor);
                        }
                        Op::BackdropLayer(l) => {
                            if let Some(&(child, globals)) = targets.backdrops.get(&l) {
                                // The parent stamp includes this work.
                                let calls = self.encode_pass(encoder, targets, child, globals, None, source);
                                nested.add(calls.total());
                            }
                        }
                        _ => {}
                    }
                    part = part.saturating_add(1);
                    let mut again = begin(encoder, wgpu::LoadOp::Load, part);
                    super::foreign(|| {
                        if fitted {
                            let (w, h) = (
                                crate::convert::u32_to_f32(pass.size.0),
                                crate::convert::u32_to_f32(pass.size.1),
                            );
                            again.set_viewport(0.0, 0.0, w, h, 0.0, 1.0);
                            again.set_scissor_rect(0, 0, drawn.0, drawn.1);
                        }
                        if let Some((x, y, w, h)) = clipped {
                            again.set_scissor_rect(x, y, w, h);
                        }
                    });
                    rp = Some(again);
                    bound = None;
                    extra_bound = None;
                    continue;
                }
                let Some(rp) = rp.as_mut() else { continue };
                tally.ops = tally.ops.saturating_add(1);
                if let Op::Data(d) = d {
                    // Its calls counted where they are issued.
                    tally.add(self.data.replay(rp, *d, offset));
                    bound = None;
                    extra_bound = None;
                    continue;
                }
                // Lookups and draws into wgpu's pass alone.
                super::foreign(|| match d {
                    Op::Quads { extra, instances } => {
                        let Some(g) = &self.bind_groups.quad else { return };
                        tally.draws = tally.draws.saturating_add(1);
                        if bound != Some(0) {
                            rp.set_pipeline(&self.pipelines.quad);
                            rp.set_bind_group(0, &g.group, &[offset]);
                            tally.pipelines = tally.pipelines.saturating_add(1);
                            tally.binds = tally.binds.saturating_add(1);
                            bound = Some(0);
                            extra_bound = None;
                        }
                        if extra_bound != Some(*extra) {
                            let group = match extra {
                                Extra::None => &self.blank.bind,
                                Extra::Image(k) => self
                                    .images
                                    .peek(k)
                                    .and_then(Option::as_ref)
                                    .map_or(&self.blank.bind, |i| &i.texture.bind),
                                Extra::Layer(l) => self.layers.get(l).map_or(&self.blank.bind, |t| &t.texture.bind),
                                Extra::Mask(id, k) => self
                                    .kept
                                    .get(id)
                                    .and_then(|kept| kept.masks.get(usize::try_from(*k).ok()?))
                                    .map_or(&self.blank.bind, |t| &t.bind),
                                Extra::Read(k) => self.reads.texture(*k).map_or(&self.blank.bind, |t| &t.bind),
                            };
                            rp.set_bind_group(1, group, &[]);
                            tally.binds = tally.binds.saturating_add(1);
                            extra_bound = Some(*extra);
                        }
                        rp.draw(0..4, instances.clone());
                    }
                    Op::Path(instances) => {
                        let Some(g) = &self.bind_groups.path else { return };
                        tally.draws = tally.draws.saturating_add(1);
                        if bound != Some(1) {
                            rp.set_pipeline(&self.pipelines.path);
                            rp.set_bind_group(0, &g.group, &[offset]);
                            tally.pipelines = tally.pipelines.saturating_add(1);
                            tally.binds = tally.binds.saturating_add(1);
                            bound = Some(1);
                        }
                        rp.draw(0..4, instances.clone());
                    }
                    Op::Slug(instances) => {
                        let Some(g) = &self.bind_groups.slug else { return };
                        tally.draws = tally.draws.saturating_add(1);
                        if bound != Some(2) {
                            rp.set_pipeline(slug);
                            rp.set_bind_group(0, &g.group, &[offset]);
                            tally.pipelines = tally.pipelines.saturating_add(1);
                            tally.binds = tally.binds.saturating_add(1);
                            bound = Some(2);
                        }
                        rp.draw(0..4, instances.clone());
                    }
                    Op::Fill(instance) => {
                        let Some(g) = &self.bind_groups.quad else { return };
                        rp.set_pipeline(&self.pipelines.fill);
                        rp.set_bind_group(0, &g.group, &[offset]);
                        rp.set_bind_group(1, &self.blank.bind, &[]);
                        rp.draw(0..4, *instance..instance.saturating_add(1));
                        tally.draws = tally.draws.saturating_add(1);
                        tally.pipelines = tally.pipelines.saturating_add(1);
                        tally.binds = tally.binds.saturating_add(2);
                        bound = None;
                        extra_bound = None;
                    }
                    Op::Data(_) | Op::Read(_) | Op::BackdropLayer(_) => {}
                });
            }
        }
        // The pass ends where wgpu records it.
        super::foreign(|| drop(rp.take()));
        PassCalls { own: tally, nested }
    }

    /// Make again the bind groups whose buffers or textures were replaced.
    #[expect(clippy::too_many_lines, reason = "one bind group per pipeline")]
    fn refresh_bind_groups(&mut self) {
        let globals = |size: u64| wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.globals.buffer,
                offset: 0,
                size: wgpu::BufferSize::new(size),
            }),
        };
        fn buffer(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            }
        }
        let p = &self.paths;
        let mut made = 0_u64;
        let fresh =
            |slot: &mut Option<super::Cached>, key: &[u64], make: &dyn Fn() -> wgpu::BindGroup, made: &mut u64| {
                if slot.as_ref().is_some_and(|c| c.key == key) {
                    return;
                }
                *made = made.saturating_add(1);
                *slot = Some(super::Cached {
                    key: key.to_vec(),
                    group: make(),
                });
            };
        let quad_key = [
            self.globals.generation,
            self.records.generation,
            self.index.generation,
            self.props.generation,
            self.mono.generation,
            self.color.generation,
        ];
        fresh(
            &mut self.bind_groups.quad,
            &quad_key,
            &|| {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("gui quads"),
                    layout: &self.layouts.quad,
                    entries: &[
                        globals(super::GLOBALS),
                        buffer(1, &self.records.buffer),
                        buffer(2, &self.index.buffer),
                        buffer(3, &self.props.buffer),
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(&self.mono.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::TextureView(&self.color.view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 6,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 7,
                            resource: wgpu::BindingResource::TextureView(&self.gamma_view),
                        },
                    ],
                })
            },
            &mut made,
        );
        let path_key = [
            self.globals.generation,
            p.jobs.generation,
            p.draws.generation,
            p.tiles.generation,
            p.entries.generation,
            p.instances.generation,
            self.stops.generation,
            self.pclips.generation,
        ];
        fresh(
            &mut self.bind_groups.path,
            &path_key,
            &|| {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("gui paths"),
                    layout: &self.layouts.path,
                    entries: &[
                        globals(super::contract::TARGET_GLOBALS),
                        buffer(1, &p.jobs.buffer),
                        buffer(2, &p.draws.buffer),
                        buffer(3, &p.tiles.buffer),
                        buffer(4, &p.entries.buffer),
                        buffer(5, &p.instances.buffer),
                        buffer(6, &self.stops.buffer),
                        buffer(7, &self.pclips.buffer),
                    ],
                })
            },
            &mut made,
        );
        let compute_key = [
            p.params.generation,
            p.curves.generation,
            p.work.generation,
            p.jobs.generation,
            p.scratch.generation,
            p.lines.generation,
            p.tiles.generation,
            p.entries.generation,
            p.instances.generation,
            p.state.generation,
        ];
        fresh(
            &mut self.bind_groups.compute,
            &compute_key,
            &|| {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("gui path passes"),
                    layout: &self.layouts.compute,
                    entries: &[
                        buffer(0, &p.params.buffer),
                        buffer(1, &p.curves.buffer),
                        buffer(2, &p.work.buffer),
                        buffer(3, &p.jobs.buffer),
                        buffer(4, &p.scratch.buffer),
                        buffer(5, &p.lines.buffer),
                        buffer(6, &p.tiles.buffer),
                        buffer(7, &p.entries.buffer),
                        buffer(8, &p.instances.buffer),
                        buffer(9, &p.state.buffer),
                    ],
                })
            },
            &mut made,
        );
        let slug_key = [
            self.globals.generation,
            self.slug_instances.generation,
            self.slugs.blobs.generation,
            self.pclips.generation,
        ];
        fresh(
            &mut self.bind_groups.slug,
            &slug_key,
            &|| {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("gui curve text"),
                    layout: &self.layouts.slug,
                    entries: &[
                        globals(super::contract::TARGET_GLOBALS),
                        buffer(1, &self.slug_instances.buffer),
                        buffer(2, &self.slugs.blobs.buffer),
                        buffer(3, &self.pclips.buffer),
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(&self.gamma_view),
                        },
                    ],
                })
            },
            &mut made,
        );
        self.bind_groups_made = self.bind_groups_made.saturating_add(made);
    }

    /// Whether banded curve text draws what the full scan draws on this
    /// adapter: one glyph drawn both ways and read back, once (ADR-0017).
    pub(super) fn slug_self_test(&mut self, text: &mut Glyphs) -> bool {
        let Some(key) = text.test_glyph(64.0) else { return true };
        let draw = |gpu: &mut Self, text: &mut Glyphs, full: bool| -> Option<Vec<u8>> {
            gpu.fr = FrameData::default();
            let mut ops = Vec::new();
            let m = glyph_matrix(&key, 8.0, 56.0, None);
            gpu.push_slug(&mut ops, text, &key, m, Color::BLACK, 1.0, 0, 0);
            let target = gpu.offscreen((64, 64));
            let banded = gpu.banded_ok;
            gpu.banded_ok = Some(!full);
            gpu.submit(
                &[PassPlan {
                    target: PassTarget::External,
                    to_canvas: IDENTITY,
                    stop: 0,
                    origin: (0, 0),
                    size: (64, 64),
                    clear: Some(wgpu::Color::WHITE),
                    parts: vec![(None, ops)],
                }],
                Some(&target),
                None,
            );
            gpu.banded_ok = banded;
            gpu.read_back(&target, (64, 64)).map(|p| p.data().to_vec())
        };
        let drawn = self.drawn;
        let result = match (draw(self, text, false), draw(self, text, true)) {
            (Some(banded), Some(full)) => banded.iter().zip(&full).all(|(a, b)| a.abs_diff(*b) <= 2),
            _ => true,
        };
        self.drawn = drawn;
        result
    }
}

/// What a target is cleared to: `background` premultiplied, else nothing.
fn clear_color(background: Option<Color>) -> wgpu::Color {
    background.map_or(wgpu::Color::TRANSPARENT, |c| {
        let [r, g, b, a] = c.to_rgba8().map(|v| f64::from(v) / 255.0);
        wgpu::Color {
            r: r * a,
            g: g * a,
            b: b * a,
            a,
        }
    })
}

/// A path-and-curve clip entry for `c` (logical, snapped), in the target or,
/// with `g`, in the space `g` maps to the target, ending its walk; its id.
pub(super) fn clip_entry(clips: &mut Vec<f32>, c: Clip, s: f32, g: Option<[f32; 6]>) -> u32 {
    let rect = phys(c.bounds.snapped(s), s);
    let r = radii(c.radius, c.bounds, s);
    let (map, scale) = match g {
        None => (IDENTITY, 1.0),
        Some(g) => (path::invert(g).unwrap_or([0.0; 6]), path::scales(g).0),
    };
    let id = u32::try_from(clips.len() / ENTRY).unwrap_or(0);
    clips.extend_from_slice(&rect);
    clips.extend_from_slice(&r);
    clips.extend_from_slice(&[map[0], map[1], map[2], map[3]]);
    clips.extend_from_slice(&[map[4], map[5], scale, c.curve]);
    clips.extend_from_slice(&[0.0; 4]);
    id
}

/// Whether chunk `c` begins by painting all of `r` (physical pixels) opaque
/// where it stands in the window: an opaque rectangle under the root state.
fn opaque_over(scene: &Scene, c: usize, r: Rect) -> bool {
    let Some(chunk) = scene.chunks.get(c) else {
        return false;
    };
    let root = scene
        .properties
        .transforms
        .first()
        .is_none_or(|t| t.offset == (0.0, 0.0) && t.matrix.is_none());
    if chunk.state != crate::scene::State::default() || !root {
        return false;
    }
    let (bounds, color) = match chunk.display.items.first() {
        Some(Item::Rect { bounds, color }) => (*bounds, *color),
        Some(Item::RoundedRect { bounds, radius, color }) if radius.is_zero() => (*bounds, *color),
        _ => return false,
    };
    let [x, y, w, h] = phys(bounds, scene.scale);
    let f = crate::convert::i32_to_f32;
    color.to_rgba()[3] >= 1.0 && x <= f(r.x0) && y <= f(r.y0) && x + w >= f(r.x1) && y + h >= f(r.y1)
}

#[cfg(test)]
mod layer_extent_tests {
    use super::*;

    #[test]
    fn whole_plan_fault_names_the_lowest_mismatching_layer() {
        for seed in [0, 1] {
            crate::testing::with_hash_seed(seed, || {
                let viewport = PixelRect {
                    x: 0,
                    y: 0,
                    width: 32,
                    height: 32,
                };
                let mut gpu = GpuRenderer::headless().expect("GPU");
                let mut scene = Scene::new((32, 32), 1.0, None);
                for _ in 0..8 {
                    let effect = scene.add_effect(crate::scene::EffectNode {
                        filters: crate::style::Filters::repeat(1, Filter::Brightness(1.0)),
                        region: Some(viewport),
                        ..Default::default()
                    });
                    scene.push_under(
                        crate::scene::State {
                            effect,
                            ..Default::default()
                        },
                        vec![Item::Rect {
                            bounds: Bounds {
                                x: 0.0,
                                y: 0.0,
                                width: 32.0,
                                height: 32.0,
                            },
                            color: Color::BLACK,
                        }],
                    );
                }
                gpu.render_scene(&scene, &Changed::all(), &mut Glyphs::for_os(), true);
                let mut plan = gpu.plan(&scene, viewport);
                for layer in [4, 5] {
                    plan.layers.get_mut(&layer).expect("filtered layer").clip = 1;
                }
                let fault = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    gpu.check_plan(&scene, &plan);
                }))
                .expect_err("both layer clips differ");
                let said = fault.downcast_ref::<String>().expect("a diagnostic");
                assert!(said.contains("layer 4's content or output clip"), "seed {seed}: {said}");
            });
        }
    }

    #[test]
    fn oversized_effect_allocates_only_the_visible_region() {
        let gpu = GpuRenderer::headless().expect("GPU");
        let viewport = PixelRect {
            x: 0,
            y: 0,
            width: 32,
            height: 32,
        };
        let mut scene = Scene::new((32, 32), 1.0, None);
        let layer = scene.add_effect(crate::scene::EffectNode {
            region: Some(PixelRect {
                width: 1536,
                height: 1536,
                ..viewport
            }),
            ..Default::default()
        });
        assert_eq!(gpu.layer_shape(&scene, layer, 0, viewport).0, viewport);
    }
}
