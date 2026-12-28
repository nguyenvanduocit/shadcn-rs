//! What a frame paints (ADR-0016): paint chunks in painting order, each a
//! run of primitives recorded in its node's paint space with the property
//! tree state it paints under, and the property trees (transforms, clips,
//! effects) that state names. The painter ([`crate::paint`]) keeps each
//! node's chunk across frames and records it again only when what it paints
//! changed; a scroll, a moving translation or a fade changes a property tree
//! entry and nothing else. The renderer ([`crate::gpu`]) keeps each chunk's
//! instances on the GPU across frames, redraws only what changed (damage),
//! and decides per effect whether it needs a layer of its own. As GPUI
//! splits its scene from its renderers, every decision of what to paint is
//! the scene's and only how is the renderer's.
//!
//! Positions are logical pixels unless a field says physical; a renderer
//! multiplies by [`Scene::scale`].

use std::sync::Arc;

use crate::color::Color;
use crate::figure::{Path, PathStyle};
use crate::geometry::Bounds;
use crate::icon::Icon;
use crate::image::ImageSource;
use crate::image::Pixels;
use crate::inspect::Raster;
use crate::style::{Corners, Shadow};
use crate::text::Glyphs;

gui_api! {
    internal
    /// One frame: chunks painted in order over `background`, under the states
    /// `properties` holds.
    #[derive(Clone, Debug, Default)]
    pub struct Scene {
        /// Physical pixels per logical pixel.
        pub scale: f32,
        /// The size painted, in physical pixels.
        pub size: (u32, u32),
        /// What the frame is painted over; `None` paints over what is there
        /// (the overlay and the HUD over a frame).
        pub background: Option<Color>,
        /// Property trees referenced by this scene's chunks.
        pub properties: Properties,
        /// Chunks in back-to-front paint order.
        pub chunks: Vec<Chunk>,
        /// What the compositor moves by itself: scroll containers, the boxes a
        /// wheel is hit-tested against, nodes whose opacity and transform move
        /// (ADR-0015).
        pub compositing: crate::compositor::Compositing,
    }
}

impl Scene {
    /// Create an empty scene for a physical target with the given pixel scale and clear colour.
    #[must_use]
    pub fn new(size: (u32, u32), scale: f32, background: Option<Color>) -> Self {
        Self {
            scale,
            size,
            background,
            properties: Properties::default(),
            chunks: Vec::new(),
            compositing: crate::compositor::Compositing::default(),
        }
    }

    /// The logical size painted.
    #[must_use]
    pub fn logical_size(&self) -> (f32, f32) {
        (
            crate::convert::u32_to_f32(self.size.0) / self.scale,
            crate::convert::u32_to_f32(self.size.1) / self.scale,
        )
    }

    /// A chunk of `items` under the root state, recorded now (overlays,
    /// tests): its id is fresh.
    pub fn push(&mut self, items: Vec<Item>) {
        self.push_under(State::default(), items);
    }

    /// A chunk of `items` under `state`, recorded now, with a fresh id.
    pub fn push_under(&mut self, state: State, items: Vec<Item>) {
        /// The chunks pushed, numbered.
        static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("pushed chunk");
        let id = ChunkId(crate::engine::unique_id(&NEXT) | (1 << 63));
        self.chunks.push(Chunk {
            id,
            state,
            display: Arc::new(Display::new(items)),
        });
    }

    /// A transform node under the root moving its space by `offset`
    /// (logical) and then by `matrix`; its id.
    pub fn add_transform(&mut self, offset: (f32, f32), matrix: Option<GroupTransform>) -> u32 {
        push_id(
            &mut self.properties.transforms,
            TransformNode {
                offset,
                matrix,
                ..TransformNode::default()
            },
        )
    }

    /// A clip node; its id.
    pub fn add_clip(&mut self, clip: Clip, transform: u32) -> u32 {
        push_id(
            &mut self.properties.clips,
            ClipNode {
                clip,
                transform,
                parent: 0,
            },
        )
    }

    /// An effect node; its id.
    pub fn add_effect(&mut self, effect: EffectNode) -> u32 {
        push_id(&mut self.properties.effects, effect)
    }

    /// Every item of every chunk, in painting order (tests).
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.chunks.iter().flat_map(|c| c.display.items.iter())
    }
}

fn push_id<T>(v: &mut Vec<T>, t: T) -> u32 {
    v.push(t);
    u32::try_from(v.len().saturating_sub(1)).unwrap_or(u32::MAX)
}

/// Who a chunk is across frames: its node (and which of its chunks).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChunkId(u64);

impl ChunkId {
    /// Construct a retained paint chunk's identity.
    pub(crate) const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Read the value used to match retained chunks.
    pub(crate) const fn get(self) -> u64 {
        self.0
    }
}

gui_api! {
    internal
    /// The property tree state a chunk paints under (Chromium's
    /// `PropertyTreeState`): ids into [`Properties`], 0 the root of each.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct State {
        /// Transform tree index defining the chunk's coordinate space.
        pub transform: u32,
        /// Clip tree index delimiting the chunk.
        pub clip: u32,
        /// Effect tree index selecting the compositing group.
        pub effect: u32,
    }
}

gui_api! {
    internal
    /// One node's paint, kept across frames while what it paints is the same.
    #[derive(Clone, Debug)]
    pub struct Chunk {
        /// Stable identity used to match this chunk across frames.
        pub id: ChunkId,
        /// Property-tree indices applied to every item in this chunk.
        pub state: State,
        /// Shared display list retained while the chunk's contents stay valid.
        pub display: Arc<Display>,
    }
}

gui_api! {
    internal
    /// What a chunk paints: its items in its paint space. A recording has a
    /// generation of its own; a chunk replayed as it was keeps it.
    ///
    /// The UI thread records it and the render thread draws it, behind one
    /// `Arc`. Once every holder but the painter let go of a display it
    /// replaced (the render thread drew what replaced it), the painter records
    /// the next chunk into it ([`Self::renew`]): its `Arc` and its items'
    /// buffer are reused, so a repaint allocates nothing for them.
    #[derive(Debug)]
    pub struct Display {
        /// The component that recorded these items. A retained chunk
        /// carries its site to the renderer with the display.
        pub(crate) site: crate::profile::site::Site,
        /// Version identifying the recorded contents for cache reuse.
        pub generation: u64,
        /// Primitives in drawing order within the chunk.
        pub items: Vec<Item>,
        /// The item the compositor slides, if one.
        pub(crate) sliding: Option<Sliding>,
    }
}

/// A background the compositor moves (a shimmer): its item is recorded with
/// its gradient where it starts, over the whole box, and drawn
/// [`EffectNode::slide`] of `room` further right, in its tile alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sliding {
    /// Its place in [`Display::items`].
    pub item: usize,
    /// The background's tile where it starts.
    pub tile: Bounds,
    /// How far right of there position 1 is, in logical pixels: below zero
    /// for a tile wider than its box.
    pub room: f32,
}

impl Sliding {
    /// Its item with the gradient `along` its room, for a draw that reads
    /// no effect's [`EffectNode::slide`].
    pub(crate) fn moved(&self, item: &Item, along: f32) -> Item {
        let Item::Gradient {
            bounds,
            radius,
            gradient,
        } = item
        else {
            return item.clone();
        };
        let x = self.room * along;
        let gradient = match gradient {
            Gradient::Linear { start, end, stops } => Gradient::Linear {
                start: (start.0 + x, start.1),
                end: (end.0 + x, end.1),
                stops: std::sync::Arc::clone(stops),
            },
            solid @ Gradient::Solid(_) => solid.clone(),
        };
        Item::Gradient {
            bounds: bounds.intersect(&self.tile.translated(x, 0.0)),
            radius: *radius,
            gradient,
        }
    }
}

/// The generations recordings are numbered by.
static GENERATIONS: crate::engine::IdKind = crate::engine::IdKind::new("recording generation");

impl Display {
    /// `items`, recorded now.
    #[must_use]
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            generation: crate::engine::unique_id(&GENERATIONS),
            site: crate::profile::site::Site::ROOT,
            items,
            sliding: None,
        }
    }

    /// Empty, under a generation of its own, for a recording made now.
    pub fn renew(&mut self) {
        self.items.clear();
        self.sliding = None;
        self.site = crate::profile::site::Site::ROOT;
        self.generation = crate::engine::unique_id(&GENERATIONS);
    }
}

gui_api! {
    internal
    /// The property trees (ADR-0016), indexed by id; entry 0 of each is the
    /// root. Ids are kept for a node across frames, so a renderer finds what
    /// changed by value.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Properties {
        /// Transforms indexed by chunk state.
        pub transforms: Vec<TransformNode>,
        /// Clipping regions indexed by chunk state.
        pub clips: Vec<ClipNode>,
        /// Compositing groups indexed by chunk state.
        pub effects: Vec<EffectNode>,
    }
}

impl Default for Properties {
    fn default() -> Self {
        Self {
            transforms: vec![TransformNode::default()],
            clips: vec![ClipNode::default()],
            effects: vec![EffectNode::default()],
        }
    }
}

impl Properties {
    /// Resolve a transform index, falling back to the root transform for an unknown index.
    #[must_use]
    pub fn transform(&self, id: u32) -> &TransformNode {
        static ROOT: TransformNode = TransformNode {
            parent: 0,
            offset: (0.0, 0.0),
            scroll: (0.0, 0.0),
            matrix: None,
        };
        usize::try_from(id)
            .ok()
            .and_then(|i| self.transforms.get(i))
            .unwrap_or(&ROOT)
    }

    /// Clip `id`'s axis-aligned bounds as it clips now: its rectangle
    /// within each it lies in ([`ClipNode::parent`]), each where its own
    /// transform has it, its own corners and transform. What culls and
    /// rejects early; the GPU's clip table keeps each clip's own rounded
    /// rectangle and its parent, and the shaders walk the chain.
    #[must_use]
    pub fn clip(&self, id: u32) -> Option<ClipNode> {
        let mut chain = self.clip_chain(id);
        let (_, first) = chain.next()?;
        let mut c = *first;
        for (_, p) in chain {
            c.clip.bounds = c.clip.bounds.intersect(&p.clip.bounds);
        }
        Some(c)
    }

    /// The clip `id` and each it lies within ([`ClipNode::parent`]),
    /// innermost first: the chain an item under it is clipped by.
    pub fn clip_chain(&self, id: u32) -> impl Iterator<Item = (u32, &ClipNode)> + '_ {
        let mut at = id;
        let mut steps = 0_usize;
        std::iter::from_fn(move || {
            if at == 0 || steps >= 4096 {
                return None;
            }
            steps = steps.saturating_add(1);
            let c = usize::try_from(at).ok().and_then(|i| self.clips.get(i))?;
            let here = at;
            at = c.parent;
            Some((here, c))
        })
    }

    /// The transform `id` and its ancestors, innermost first: what takes
    /// its space to the window.
    pub fn transform_chain(&self, id: u32) -> impl Iterator<Item = (u32, &TransformNode)> + '_ {
        let mut at = id;
        let mut steps = 0_usize;
        std::iter::from_fn(move || {
            if at == 0 || steps >= 4096 {
                return None;
            }
            steps = steps.saturating_add(1);
            let here = at;
            let t = self.transform(at);
            at = t.parent;
            Some((here, t))
        })
    }

    /// Everything a chunk painted under `state` depends on, as values: the
    /// one definition of a chunk's property tree state, every node its
    /// state reaches through a link, in a fixed order: its transform
    /// chain; each clip of its clip chain with that clip's transform
    /// chain; each effect of its effect chain with its group (`groups`'
    /// number for it), its transform chain and its output clip's chain
    /// ([`EffectNode::clip`]). Ids are left out (each painter numbers its
    /// nodes) but an effect's group is kept: chunks under one 50% group
    /// composite as one layer, unlike the same chunks under two equal
    /// groups, so the cold check ([`crate::paint`]'s `scene_differs`)
    /// numbers each scene's groups as its chunks first reach them (one
    /// [`Groups`] a scene), and two scenes' chunks paint alike exactly
    /// when these are equal, chunk by chunk in paint order.
    #[must_use]
    pub fn depends(&self, state: State, groups: &mut Groups) -> Vec<Depends> {
        let mut out = Vec::new();
        let space = |out: &mut Vec<Depends>, id: u32| {
            out.extend(self.transform_chain(id).map(|(_, t)| Depends::Transform {
                offset: t.offset,
                matrix: t.matrix,
            }));
            out.push(Depends::Up);
        };
        let clips = |out: &mut Vec<Depends>, id: u32| {
            for (_, c) in self.clip_chain(id) {
                out.push(Depends::Clip(c.clip));
                space(out, c.transform);
            }
            out.push(Depends::Up);
        };
        space(&mut out, state.transform);
        clips(&mut out, state.clip);
        for (id, e) in self.effect_chain(state.effect, 0) {
            out.push(Depends::Effect(
                EffectNode {
                    parent: 0,
                    transform: 0,
                    clip: 0,
                    ..e.clone()
                },
                groups.number(id),
            ));
            space(&mut out, e.transform);
            clips(&mut out, e.clip);
        }
        out.push(Depends::Up);
        out
    }

    /// Look up an effect node by index.
    #[must_use]
    pub fn effect(&self, id: u32) -> Option<&EffectNode> {
        (id != 0)
            .then(|| usize::try_from(id).ok().and_then(|i| self.effects.get(i)))
            .flatten()
    }

    /// The scale-and-turn transforms from `id` up to (not including)
    /// `until`, innermost first.
    pub fn matrices(&self, id: u32, until: u32) -> impl Iterator<Item = GroupTransform> + '_ {
        let mut at = id;
        let mut steps = 0_usize;
        std::iter::from_fn(move || {
            while at != 0 && at != until && steps < 4096 {
                steps = steps.saturating_add(1);
                let t = self.transform(at);
                at = t.parent;
                if let Some(m) = t.matrix {
                    return Some(m);
                }
            }
            None
        })
    }

    /// The effect `id` and its ancestors, innermost first, up to (not
    /// including) `until`.
    pub fn effect_chain(&self, id: u32, until: u32) -> impl Iterator<Item = (u32, &EffectNode)> + '_ {
        let mut at = id;
        let mut steps = 0_usize;
        std::iter::from_fn(move || {
            if at == 0 || at == until || steps >= 4096 {
                return None;
            }
            steps = steps.saturating_add(1);
            let e = self.effect(at)?;
            let here = at;
            at = e.parent;
            Some((here, e))
        })
    }
}

/// Sum snapped translations as device pixels, then convert the sum once.
#[derive(Clone, Copy, Default)]
pub(crate) struct ScrollSum(f64, f64);

impl ScrollSum {
    pub(crate) fn then(self, offset: (f32, f32), scale: f32) -> Self {
        let pixel = |v: f32| {
            if scale.is_finite() && scale > 0.0 {
                (f64::from(v) * f64::from(scale)).round()
            } else {
                f64::from(v)
            }
        };
        Self(self.0 + pixel(offset.0), self.1 + pixel(offset.1))
    }

    pub(crate) fn logical(self, scale: f32) -> (f32, f32) {
        let scale = if scale.is_finite() && scale > 0.0 {
            f64::from(scale)
        } else {
            1.0
        };
        (
            crate::convert::f64_to_f32(self.0 / scale),
            crate::convert::f64_to_f32(self.1 / scale),
        )
    }
}

/// One step of what a chunk depends on ([`Properties::depends`]): a node
/// of a chain as what it does, or the end of a chain.
#[derive(Clone, Debug, PartialEq)]
pub enum Depends {
    /// Translation and optional group transform contributed by one ancestor.
    Transform {
        /// Translation in logical coordinates.
        offset: (f32, f32),
        /// Optional scaling and rotation about the group's pivot.
        matrix: Option<GroupTransform>,
    },
    /// A clip's own rounded rectangle, then its transform chain.
    Clip(Clip),
    /// An effect's own values (its links cleared) and its group's number
    /// in its scene ([`Groups`]), then its transform chain and its output
    /// clip's chain.
    Effect(EffectNode, u32),
    /// The chain above ends.
    Up,
}

/// A scene's effect groups numbered as its chunks, in paint order, first
/// reach them ([`Properties::depends`]): what tells two chunks in one
/// group from two in equal groups, whatever ids a painter gave them.
#[derive(Debug, Default)]
pub struct Groups(crate::hash::Map<u32, u32>);

impl Groups {
    /// Effect `id`'s number: the next one the first time it is asked for.
    pub fn number(&mut self, id: u32) -> u32 {
        let next = u32::try_from(self.0.len()).unwrap_or(u32::MAX);
        *self.0.entry(id).or_insert(next)
    }
}

gui_api! {
    internal
    /// A transform node: what takes a paint space to its parent's, and so to
    /// the window. Commits carry layout offsets and local scroll translations.
    /// The compositor resolves those translations before drawing. A scale
    /// or a turn is `matrix`, applied about its origin after the offset.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct TransformNode {
        /// Index of the transform applied outside this node.
        pub parent: u32,
        /// Logical pixels from the space to layout, or to the window after resolve.
        pub offset: (f32, f32),
        /// Device-snapped local translation of a scroller's content.
        pub scroll: (f32, f32),
        /// Optional scaling and rotation about the group's pivot.
        pub matrix: Option<GroupTransform>,
    }
}

gui_api! {
    internal
    /// A clip node: a rounded rectangle in the window (as laid out, before any
    /// scale or turn), and the transform whose scales and turns it lies under.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct ClipNode {
        /// Rounded region intersected with the ancestor clips.
        pub clip: Clip,
        /// Transform index defining the clip's coordinate space.
        pub transform: u32,
        /// The clip it lies within (0 for none), each moved by its own
        /// transform: a text input's own clip within the container's that
        /// clips it, which stays with the container as what is between them
        /// scrolls or moves ([`Properties::clip`] intersects them).
        pub parent: u32,
    }
}

gui_api! {
    internal
    /// An effect node (CSS's stacking context with `opacity`, `filter`,
    /// `mask-image` or a scale or turn): what its subtree is faded, masked and
    /// filtered by as one. The renderer decides whether that needs a layer of
    /// its own (ADR-0016's per-case rule).
    #[derive(Clone, Debug, PartialEq)]
    pub struct EffectNode {
        /// Parent effect group in the effect tree.
        pub parent: u32,
        /// Alpha multiplier applied to this group.
        pub opacity: f32,
        /// The recording of the group's own backdrop, which samples its parent.
        /// Descendant backdrop recordings can share this effect as their target.
        pub backdrop: Option<ChunkId>,
        /// Filter operations applied to the group's output.
        pub filters: crate::style::Filters,
        /// A compositor curve can blur this layer even if its current sigma is zero.
        pub blur_motion: bool,
        /// A gradient whose alpha scales the filtered group's alpha (window,
        /// logical).
        pub mask: Option<Gradient>,
        /// How far along its room the background of the group's own box is
        /// ([`Sliding`]).
        pub slide: f32,
        /// The transform node its subtree paints under: its own when it moves
        /// or scales or turns, else the one it inherits.
        pub transform: u32,
        /// That node is its own scale or turn.
        pub transformed: bool,
        /// The physical bounds of the untransformed source layer. The GPU
        /// outsets its filtered output separately from the retained source.
        pub region: Option<PixelRect>,
        /// The clip its output lies in (Chrome's output clip): the clip of
        /// the node it groups, 0 for none. A layer drawn for it holds its
        /// subtree's clips below this one; this one and those above it clip
        /// the layer where it is composited, after its filters and resampling.
        ///
        /// The contract: every chunk under the effect is clipped by this clip
        /// or by one that lies in it (its clip's ancestry reaches this one), as
        /// paint makes it (a node's clip is its layout parent's, or one inside
        /// it). A layer's walks end at the first clip as shallow as this one,
        /// so a chunk clipped on another branch would lose the clips it has
        /// there; planning checks it in debug builds and under `GUI_COLD_CHECK`.
        pub clip: u32,
    }
}

impl Default for EffectNode {
    fn default() -> Self {
        Self {
            parent: 0,
            opacity: 1.0,
            backdrop: None,
            filters: crate::style::Filters::new(),
            blur_motion: false,
            mask: None,
            slide: 0.0,
            transform: 0,
            transformed: false,
            region: None,
            clip: 0,
        }
    }
}

gui_api! {
    internal
    /// One layer a frame was drawn with, as a stage of how its pixels were
    /// made (the renderer's plan, by its per-case rule: filters, a mask, an
    /// opacity over what overlaps, what it cannot draw through a scale or
    /// turn): its texels are the whole physical pixels of the space of its
    /// effect's transform, and its composite samples them into the target of
    /// the layer it lies in (`outer`; 0, the canvas) through `map`, the
    /// mean of bilinear taps (`KIND_LAYER` in `gpu/shaders.wgsl`), under its output clip `clip`.
    /// Hit testing reads a frame's stages to follow a pixel back through each
    /// one that resamples (`crate::clip::hit_in`).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct LayerStage {
        /// Its effect, which names it.
        pub effect: u32,
        /// The layer it is composited into, 0 for the canvas.
        pub outer: u32,
        /// Its effect's transform: its texels' space.
        pub transform: u32,
        /// Its map from its space into `outer`'s, in physical pixels as the
        /// scene's matrices are ([`GroupTransform::matrix`]), scales and turns
        /// alone (offsets are whole device pixels, ADR-0020).
        pub map: [f32; 6],
        /// Its output clip ([`EffectNode::clip`]).
        pub clip: u32,
    }
}

impl LayerStage {
    /// Whether its composite resamples its texels: its map into the target
    /// it is composited into is not the identity, so they are not that
    /// target's pixels. A layer that does not changes no pixel's centre:
    /// what clips its texels clips its target's pixels alike.
    #[must_use]
    pub fn resamples(&self) -> bool {
        self.map != [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
    }
}

gui_api! {
    internal
    /// A rounded rectangle an item paints inside: an ancestor's clip, its
    /// bounds as laid out (snapped to device pixels when painted), its inner
    /// corners and their curve (the ancestor's shape's, CSS's
    /// `superellipse(k)`; 1 is round).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Clip {
        /// Rectangle containing the clip in its transform space.
        pub bounds: Bounds,
        /// Corner radii in top-left, top-right, bottom-right and bottom-left order.
        pub radius: Corners,
        /// CSS superellipse parameter controlling the corner profile.
        pub curve: f32,
    }
}

impl Default for Clip {
    fn default() -> Self {
        Self {
            bounds: Bounds::default(),
            radius: Corners::default(),
            curve: crate::shape::ROUND,
        }
    }
}

/// One primitive, in its chunk's paint space.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Item {
    /// A rectangle, edges anti-aliased.
    Rect {
        /// Area covered by the filled rectangle.
        bounds: Bounds,
        /// Source colour filling the rectangle.
        color: Color,
    },
    /// A rounded rectangle.
    RoundedRect {
        /// Rectangle occupied by this primitive in its paint space.
        bounds: Bounds,
        /// Corner radii in top-left, top-right, bottom-right and bottom-left order.
        radius: Corners,
        /// Colour applied to the primitive's covered pixels.
        color: Color,
    },
    /// What lies between two rounded rectangles: a border, a ring.
    Band {
        /// Outside edge of the band.
        outer: Bounds,
        /// Corner radii of the outer boundary.
        outer_radius: Corners,
        /// Empty paints the whole outer rectangle.
        inner: Bounds,
        /// Corner radii of the cutout.
        inner_radius: Corners,
        /// Colour applied to the primitive's covered pixels.
        color: Color,
    },
    /// A box whose corners curve as CSS's `superellipse(k)` (a
    /// [`crate::shape::Shape::Superellipse`]), filled, or with `inner`
    /// (same curve) cut out: a border, a ring. Radii are used values.
    Superellipse {
        /// Outside edge of the band.
        outer: Bounds,
        /// Corner radii of the outer boundary.
        outer_radius: Corners,
        /// Empty fills the whole outer box.
        inner: Bounds,
        /// Corner radii of the cutout.
        inner_radius: Corners,
        /// CSS superellipse exponent parameter shared by both boundaries.
        k: f32,
        /// Colour applied to the primitive's covered pixels.
        color: Color,
    },
    /// A box shadow cast by `bounds` (snapped), drawn only outside it, as
    /// CSS does; the box's corners curve as `curve` (CSS's
    /// `superellipse(k)`, 1 round), and so do the shadow's.
    Shadow {
        /// Rectangle occupied by this primitive in its paint space.
        bounds: Bounds,
        /// Corner radii in top-left, top-right, bottom-right and bottom-left order.
        radius: Corners,
        /// CSS superellipse parameter controlling the corner profile.
        curve: f32,
        /// Offset, blur, spread and colour of the cast shadow.
        shadow: Shadow,
    },
    /// `gradient` filling a rounded rectangle.
    Gradient {
        /// Rectangle occupied by this primitive in its paint space.
        bounds: Bounds,
        /// Corner radii in top-left, top-right, bottom-right and bottom-left order.
        radius: Corners,
        /// Paint sampled across the rectangle.
        gradient: Gradient,
    },
    /// One glyph of a font at physical position `x`, `y` (its pen, on the
    /// baseline), in `color`.
    Glyph {
        /// Raster cache key for the shaped glyph.
        key: crate::text::GlyphKey,
        /// Horizontal pen position in physical pixels.
        x: i32,
        /// Baseline position in physical pixels.
        y: i32,
        /// Colour applied to the primitive's covered pixels.
        color: Color,
    },
    /// A Lucide icon `size` physical pixels square, its top left at `x`, `y` physical.
    Icon {
        /// Vector icon to rasterize.
        icon: Icon,
        /// Width and height of the icon in physical pixels.
        size: u32,
        /// Colour applied to the primitive's covered pixels.
        color: Color,
        /// Stroke thickness used when rasterizing the icon.
        stroke_width: f32,
        /// Left edge of the icon in physical pixels.
        x: i32,
        /// Top edge of the icon in physical pixels.
        y: i32,
    },
    /// An image covering `bounds` (snapped), centred, inside corners of
    /// radii `radius` curving as `curve`.
    Image {
        /// Decoded image to place within the destination.
        source: ImageSource,
        /// Rectangle occupied by this primitive in its paint space.
        bounds: Bounds,
        /// Corner radii in top-left, top-right, bottom-right and bottom-left order.
        radius: Corners,
        /// CSS superellipse parameter controlling the corner profile.
        curve: f32,
    },
    /// What lies below `bounds` in its target (the canvas, or the layer of
    /// the nearest effect drawn aside: Filter Effects 2's backdrop root),
    /// blurred and saturated, shown inside the box's corners (radii
    /// `radius`, curve `curve`): CSS's `backdrop-filter`. The blur reads
    /// only the box, its edges mirrored, as Chrome's does.
    Backdrop {
        /// Rectangle occupied by this primitive in its paint space.
        bounds: Bounds,
        /// Corner radii in top-left, top-right, bottom-right and bottom-left order.
        radius: Corners,
        /// CSS superellipse parameter controlling the corner profile.
        curve: f32,
        /// Filter parameters applied to the pixels behind this box.
        backdrop: crate::shape::Backdrop,
    },
    /// What lies between two boxes of one curve (a border), in `color`
    /// blended with what lies below by `blend` (CSS's `mix-blend-mode`,
    /// separable, in the target's encoded values as browsers blend). A
    /// [`crate::shape::Blend::Normal`] one is a [`Item::Band`].
    Blended {
        /// Outside edge of the band.
        outer: Bounds,
        /// Corner radii of the outer boundary.
        outer_radius: Corners,
        /// Empty paints the whole outer box.
        inner: Bounds,
        /// Corner radii of the cutout.
        inner_radius: Corners,
        /// CSS superellipse parameter controlling the corner profile.
        curve: f32,
        /// Colour applied to the primitive's covered pixels.
        color: Color,
        /// Blend operation against the destination.
        blend: crate::shape::Blend,
    },
    /// A vector path painted with `style`, its coordinates (logical) from
    /// `origin`: rasterized on the GPU (ADR-0017).
    Path {
        /// Origin added to the path's logical coordinates.
        origin: (f32, f32),
        /// Geometry whose coverage is rasterized.
        path: Path,
        /// Fill or stroke and its paint.
        style: PathStyle,
    },
    /// Text showing `fill` through it in place of its colour
    /// (`background-clip: text`): `mask` holds the text's items (glyphs,
    /// decorations), whose alpha alone counts, and `region` (physical)
    /// bounds what they paint.
    TextThrough {
        /// Physical rectangle containing the mask items.
        region: PixelRect,
        /// Text and decoration items defining the alpha coverage.
        mask: Vec<Item>,
        /// The node's own background, beneath the gradient.
        background: Option<(Bounds, Color)>,
        /// The gradient and the rectangle it shows in.
        fill: Option<(Gradient, Bounds)>,
    },
    /// A GPU data chunk (ADR-0018): a chart's mark, a heatmap, a user's
    /// kind, drawn by its kind in this place of the order.
    Data(Arc<crate::chunk::DataItem>),
    /// A canvas (ADR-0017): its world through its camera, drawn by the
    /// renderer straight or from tiles, cut to its box.
    World(Arc<crate::canvas::WorldView>),
}

impl Item {
    /// The physical pixels it may paint in its space, its reach (a
    /// shadow's blur and offset, an anti-aliased edge) included.
    #[must_use]
    pub fn reach(&self, scale: f32) -> Option<[f32; 4]> {
        let phys = |b: Bounds, d: f32| -> [f32; 4] {
            [
                b.x.mul_add(scale, -d),
                b.y.mul_add(scale, -d),
                b.right().mul_add(scale, d),
                b.bottom().mul_add(scale, d),
            ]
        };
        let r = match self {
            Self::Rect { bounds, .. } | Self::RoundedRect { bounds, .. } | Self::Gradient { bounds, .. } => {
                phys(*bounds, 1.0)
            }
            Self::Image { bounds, .. } | Self::Backdrop { bounds, .. } => phys(*bounds, 1.0),
            Self::Band { outer, .. } | Self::Superellipse { outer, .. } | Self::Blended { outer, .. } => {
                phys(*outer, 1.0)
            }
            Self::Shadow { bounds, shadow, .. } => {
                let shape = bounds.translated(shadow.x, shadow.y).outset(shadow.spread);
                if shape.is_empty() {
                    return None;
                }
                let sigma = shadow.blur * scale / 2.0;
                phys(shape, sigma.mul_add(3.0, 1.0))
            }
            Self::Glyph { key, x, y, .. } => {
                // A glyph's ink lies within an em of its pen, either way.
                let em = f32::from_bits(key.ppem).max(1.0) * 1.5;
                let (x, y) = (crate::convert::i32_to_f32(*x), crate::convert::i32_to_f32(*y));
                [x - em, y - em, x + em, y + em]
            }
            Self::Icon { size, x, y, .. } => {
                let (x, y) = (crate::convert::i32_to_f32(*x), crate::convert::i32_to_f32(*y));
                let s = crate::convert::u32_to_f32(*size);
                [x - 1.0, y - 1.0, x + s + 1.0, y + s + 1.0]
            }
            Self::Path { origin, path, style } => {
                let [x0, y0, x1, y1] = path.bounds();
                // A stroke reaches half its width out, a mitred join as far
                // as its limit lets it.
                let w = match &style.draw {
                    crate::figure::Draw::Stroke(s) => s.width * 0.5 * s.miter_limit.max(1.0),
                    crate::figure::Draw::Fill => 0.0,
                };
                let b = Bounds {
                    x: x0 + origin.0 - w,
                    y: y0 + origin.1 - w,
                    width: (x1 - x0) + 2.0 * w,
                    height: (y1 - y0) + 2.0 * w,
                };
                phys(b, 1.0)
            }
            Self::Data(d) => phys(d.region, 1.0),
            Self::World(v) => phys(v.bounds, 1.0),
            Self::TextThrough { region, .. } => {
                let x = crate::convert::i32_to_f32(region.x);
                let y = crate::convert::i32_to_f32(region.y);
                [
                    x,
                    y,
                    x + crate::convert::u32_to_f32(region.width),
                    y + crate::convert::u32_to_f32(region.height),
                ]
            }
        };
        (r[2] > r[0] && r[3] > r[1]).then_some(r)
    }
}

gui_api! {
    internal
    /// Scale and rotation applied about a common pivot.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct GroupTransform {
        /// Pivot for the transform in group coordinates.
        pub origin: (f32, f32),
        /// Local X and Y scale factors around the pivot.
        pub scale: (f32, f32),
        /// Degrees, clockwise.
        pub rotate: f32,
    }
}

impl GroupTransform {
    /// Whether it keeps the pixel grid (ADR-0020): no scale and no turn
    /// (a whole number of turns). Only under such a transform are edges
    /// snapped to device pixels; under any other, geometry stays fractional.
    #[must_use]
    pub fn preserves_grid(&self) -> bool {
        crate::style::paints_as_identity(self.scale, self.rotate)
    }

    /// The transform as a matrix `[a, b, c, d, e, f]`: `x' = a·x + c·y + e`,
    /// `y' = b·x + d·y + f` (physical pixels).
    #[must_use]
    pub fn matrix(&self) -> [f32; 6] {
        // A live track retains its group even at rest. Match the matrix
        // omitted by resting paint before pivot or whole-turn arithmetic.
        if self.preserves_grid() {
            return [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        }
        let (sin, cos) = self.rotate.to_radians().sin_cos();
        let (x, y) = self.scale;
        let (a, b, c, d) = (cos * x, sin * x, -sin * y, cos * y);
        let (ox, oy) = self.origin;
        [a, b, c, d, ox - (a * ox + c * oy), oy - (b * ox + d * oy)]
    }
}

/// A rectangle of whole physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PixelRect {
    /// Signed physical pixel coordinate of the rectangle's origin.
    pub x: i32,
    /// Signed physical pixel coordinate of the rectangle's origin.
    pub y: i32,
    /// Horizontal extent in physical pixels.
    pub width: u32,
    /// Vertical extent in physical pixels.
    pub height: u32,
}

/// A linear gradient placed in logical pixels: colours `stops` along the
/// line from `start` to `end` (offsets `0.0..=1.0` along it), mixed in OKLab
/// between stops as CSS mixes `bg-linear-*`, padded past both ends. The
/// stops are shared: a copy (the property trees each frame presented
/// holds, a paint moved by the compositor) moves the line, never copies
/// the stops.
#[derive(Clone, Debug, PartialEq)]
pub enum Gradient {
    /// Paint every covered point the same colour.
    Solid(Color),
    /// Interpolate stops along the line from start to end.
    Linear {
        /// Point corresponding to the start of the gradient.
        start: (f32, f32),
        /// Point corresponding to the end of the gradient.
        end: (f32, f32),
        /// Ordered stop positions and colours shared by draws.
        stops: std::sync::Arc<[(f32, Color)]>,
    },
}

/// What a renderer holds across frames: glyphs and icons (the atlas pages
/// they fill), images, the paths it binned (their buffers on the GPU), group
/// layers (the textures) and the retained chunks' instances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Held {
    /// Retained glyph atlas entries and their memory use.
    pub glyphs: Raster,
    /// Retained icon atlas entries and their memory use.
    pub icons: Raster,
    /// Cached image resources and their memory use.
    pub images: Raster,
    /// Cached vector path resources and their memory use.
    pub paths: Raster,
    /// Retained group layer textures and their memory use.
    pub layers: Raster,
    /// Chunks whose instances live on the GPU, and the bytes they take.
    pub chunks: Raster,
}

/// What a renderer did for the last frame (ADR-0016's counters, shown in
/// [`crate::inspect::FrameReport`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Drawn {
    /// Work went to the GPU: a frame with no damage submits nothing.
    pub submitted: bool,
    /// Chunks whose instances were written again (new, recorded again, or
    /// moved to another state or atlas page).
    pub encoded: usize,
    /// Bytes uploaded to glyph and icon atlas textures, excluding buffer writes.
    pub atlas_bytes: u64,
    /// Bytes written to GPU buffers, excluding atlas texture uploads.
    pub uploaded: u64,
    /// Physical pixels redrawn, and the rectangles they were merged into.
    pub damage: u64,
    /// Number of merged rectangles covering the damage.
    pub damage_rects: usize,
    /// GPU draw calls of the scene's draws this frame, in every pass the
    /// frame encoded (tiles, layers, backdrops, the canvas, icon coverage
    /// masks), counted where each is issued: a data chunk's replay counts the
    /// calls it issues. The blit, a destination read's copy and an overlay
    /// over the frame are not counted.
    pub draws: usize,
    /// Pipelines set for those draws.
    pub pipeline_sets: usize,
    /// Bind groups set for those draws.
    pub bind_sets: usize,
    /// The canvas pass alone (no pass nested in it): draw ops encoded (a
    /// data chunk's replay is one), the scope `batch_draws` counts.
    #[doc(hidden)]
    pub canvas_ops: usize,
    /// The canvas pass alone: draw calls.
    #[doc(hidden)]
    pub canvas_draws: usize,
    /// The canvas pass alone: pipeline sets.
    #[doc(hidden)]
    pub canvas_pipeline_sets: usize,
    /// The canvas pass alone: bind group sets.
    #[doc(hidden)]
    pub canvas_bind_sets: usize,
    /// With `GUI_DRAW_BOUND=1` only (0 when off), over the canvas pass's
    /// parts: the draw ops as the batching measure counted them
    /// (`gpu::batch`). A measure: no draw is reordered.
    #[doc(hidden)]
    pub batch_draws: usize,
    /// Runs of one pipeline and bind group in the canvas pass as drawn.
    #[doc(hidden)]
    pub batch_runs: usize,
    /// Fewer runs than this no order keeping every overlapping pair has.
    #[doc(hidden)]
    pub batch_floor: usize,
    /// Runs an order keeping every overlapping pair reaches (the level
    /// order, or the order drawn).
    #[doc(hidden)]
    pub batch_reached: usize,
    /// Layers drawn this frame, and layers composited as they were kept.
    pub layers: usize,
    /// Physical pixels redrawn in those layers' textures.
    pub layer_damage: u64,
    /// Groups composited from previously drawn layers.
    pub layers_kept: usize,
    /// Effects whose opacity was multiplied into their instances, no layer needed.
    pub folded: usize,
    /// Chunks whose route and signature were decided again, and whether
    /// the frame was planned whole (not from what changed).
    pub signed: usize,
    /// Whether planning visited the entire scene.
    pub planned_whole: bool,
    /// Clip table entries written: a clip that moved writes its own, not
    /// those of the clips within it (the shaders walk each chain).
    pub clips_written: usize,
    /// The longest effective clip chain among the clips decided this frame
    /// (the clips the shaders walk for it, `crate::clip::holds`).
    pub clip_chain: usize,
    /// The GPU time of the last frame whose timestamps came back (a frame
    /// or two behind; `None` without timestamp queries), its first pass's
    /// start to its last pass's end, and what each kind of pass took.
    pub gpu: Option<std::time::Duration>,
    /// GPU pass measurements when timestamps are available.
    pub gpu_passes: Option<GpuPasses>,
    /// How long a headless frame waited for the GPU to finish it (part of
    /// its paint time: what is left is the CPU's).
    pub gpu_wait: std::time::Duration,
    /// Canvas raster this frame (ADR-0017): the cost spent rasterizing tile
    /// steps ([`crate::canvas`]'s budget units), tiles finished, and how
    /// long a headless frame waited for the raster workers' plans (not the
    /// render thread's work: what is left of the frame is).
    pub raster: u32,
    /// Raster tiles completed for this frame.
    pub tiles_done: usize,
    /// Time spent waiting for raster work.
    pub raster_wait: std::time::Duration,
}

/// A frame's GPU time by kind of pass, from timestamp queries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GpuPasses {
    /// The path rasterizer's compute passes.
    pub paths: std::time::Duration,
    /// Data chunks' compute passes (M4, culling).
    pub compute: std::time::Duration,
    /// Data chunks' coverage passes (lines and areas).
    pub coverage: std::time::Duration,
    /// The frame's render passes: the canvas, layers, tiles, the blit.
    pub main: std::time::Duration,
}

impl GpuPasses {
    /// The data chunks' own passes.
    #[must_use]
    pub fn chunks(&self) -> std::time::Duration {
        self.compute.saturating_add(self.coverage)
    }
}

/// What changed in a scene since a renderer last drew it (ADR-0016): the
/// render side's work is what this names, never a pass over the whole.
/// The compositor knows it from the commits it took in and the entries
/// its scroll and motion wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Changed {
    /// Anything may have (the first frame, an order or a size changed): the
    /// renderer plans the scene whole.
    pub all: bool,
    /// Chunks recorded again, by index in [`Scene::chunks`].
    pub chunks: Vec<usize>,
    /// Transform entries that changed, with every transform under one
    /// whose matrix changed (it moves what they draw).
    pub transforms: Vec<u32>,
    /// Clip tree indices referenced by this record.
    pub clips: Vec<u32>,
    /// Effect entries that changed, with every effect under one (its
    /// opacity is folded into theirs).
    pub effects: Vec<u32>,
}

impl Changed {
    /// Anything may have changed.
    #[must_use]
    pub fn all() -> Self {
        Self {
            all: true,
            ..Self::default()
        }
    }

    /// Nothing did.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.all
            && self.chunks.is_empty()
            && self.transforms.is_empty()
            && self.clips.is_empty()
            && self.effects.is_empty()
    }

    /// Forget it all (kept for its allocations).
    pub fn clear(&mut self) {
        self.all = false;
        self.chunks.clear();
        self.transforms.clear();
        self.clips.clear();
        self.effects.clear();
    }
}

/// A set of ids met this frame, kept across frames for its memory.
#[derive(Default)]
pub(crate) struct Marks {
    stamp: Vec<u32>,
    now: u32,
}

impl Marks {
    pub(crate) fn begin(&mut self, n: usize) {
        if self.stamp.len() < n {
            self.stamp.resize(n, 0);
        }
        self.now = self.now.wrapping_add(1);
        if self.now == 0 {
            self.stamp.fill(0);
            self.now = 1;
        }
    }

    /// Mark `id`; whether it was not yet.
    pub(crate) fn mark(&mut self, id: u32) -> bool {
        let Some(s) = usize::try_from(id).ok().and_then(|i| self.stamp.get_mut(i)) else {
            return false;
        };
        let fresh = *s != self.now;
        *s = self.now;
        fresh
    }

    pub(crate) fn has(&self, id: u32) -> bool {
        usize::try_from(id)
            .ok()
            .and_then(|i| self.stamp.get(i))
            .is_some_and(|s| *s == self.now)
    }
}

/// Turns scenes into pixels.
pub trait Renderer {
    /// Bring the frame's canvas up to `scene`, of which `changed` changed
    /// since the last: only that is planned and drawn again; an unchanged
    /// scene draws and submits nothing.
    fn render(&mut self, scene: &Scene, changed: &Changed, text: &mut Glyphs);
    /// Paint `scene` over this frame as shown, for this frame only (the
    /// overlay and the HUD).
    fn overlay(&mut self, scene: &Scene, text: &mut Glyphs);
    /// The frame is painted: show it, and forget what the last frames did not use.
    fn end_frame(&mut self);
    /// What is held across frames.
    fn held(&self) -> Held;
    /// What the last frame did.
    fn drawn(&self) -> Drawn;
    /// `scene`, and `overlay` over it, painted whole aside and read back, for
    /// a screenshot.
    fn capture(&mut self, scene: &Scene, overlay: Option<&Scene>, text: &mut Glyphs) -> Option<Pixels>;
    /// How long rendering waited for the display since last asked.
    fn waited(&mut self) -> std::time::Duration {
        std::time::Duration::ZERO
    }
}
