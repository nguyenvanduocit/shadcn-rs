//! GPU data chunks (ADR-0018): content whose data lives on the GPU and is
//! reduced there, by compute, to what the screen can show: charts of
//! millions of points, heatmaps, user kinds.
//!
//! In a scene a data chunk is one [`crate::scene::Item::Data`]: a
//! [`DataItem`] naming its [`ChunkKind`], small fixed parameters (`Pod`) and
//! the data it reads ([`Source`]: a [`series::SeriesSnapshot`], a
//! [`GridSnapshot`], [`Bytes`] it lays out itself). It takes one place in its paint chunk's order and paints
//! under that chunk's transform, clip and effect, like every primitive
//! (ADR-0016), so rounded clips, scrolling, fades and damage apply
//! unchanged. A change of its data or its view records only its own chunk
//! (`NeedsChunk`: no layout of anything else, no other chunk), and its
//! damage is its region.
//!
//! On the render thread ([`crate::gpu`]) a kind's pipelines are built when
//! the renderer is made ([`ChunkKind::pipelines`]); each frame a chunk whose
//! data, view or size changed is brought up to date ([`ChunkKind::update`]:
//! the new data is uploaded, only the new data), reduced
//! ([`ChunkKind::compute`]) and drawn ([`ChunkKind::draw`]): into a coverage
//! texture of its own (lines and areas, so overlaps never darken) and in
//! the main pass, in order. A kind cannot open a pass or change a target:
//! [`ChunkCompute`] and [`ChunkDraw`] take only dispatches and draws on
//! buffers the [`ChunkUpload`] store issued, so painting order, clips and
//! damage stay the renderer's. Data buffers are pages of at most
//! [`PAGE_BYTES`].
//!
//! `gui`'s own marks ([`plot`]: lines, areas, bars, candles, scatter,
//! heatmaps) are kinds like any other.

pub mod plot;
mod readback;
pub(crate) mod runtime;
pub mod series;
pub(crate) mod store;
mod timing;

mod kinds;
#[cfg(test)]
mod tests;

use std::any::TypeId;
use std::sync::Arc;

pub(crate) use self::kinds::{BarParams, CandleParams, HeatmapParams, LineDash, LineParams, MarkView, ScatterParams};
pub use self::kinds::{Bars, CURVE_MAX, Candles, Heatmap, LineCurve, LineJoin, Lines, MAX_COLUMNS, Scatter, Words};
pub use self::readback::{Readback, ReadbackTo, Readout, readback};
pub use self::runtime::{
    Bind, BindKind, ChunkCompute, ChunkDraw, ChunkUpload, ComputeId, DataOp, DrawId, FrameInfo, PipelineBuilder,
    SeriesPages, Target, register,
};
pub use self::store::{BufferId, PageLayout, ResidentPage, TextureId};

use crate::geometry::Bounds;

/// The most bytes one GPU buffer of chunk data holds (wgpu's default
/// storage binding size); larger data is split into pages.
pub const PAGE_BYTES: u64 = 128 << 20;

/// Which [`ChunkKind`] draws an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KindId(TypeId);

impl KindId {
    /// Identify a registered chunk implementation by its Rust type.
    #[must_use]
    pub fn of<K: ChunkKind>() -> Self {
        Self(TypeId::of::<K>())
    }
}

/// A grid of values (a heatmap's), row by row from the top, as one frame saw it.
#[derive(Clone, Debug)]
pub struct GridSnapshot(Arc<GridData>);

/// Immutable rectangular scalar field shared with GPU rendering.
#[derive(Debug)]
#[non_exhaustive]
pub struct GridData {
    /// Identity used to match uploads of this grid.
    pub id: u64,
    /// Revision of the values associated with this identity.
    pub version: u64,
    /// Number of columns in the grid.
    pub width: u32,
    /// Number of rows in the grid.
    pub height: u32,
    /// Sample values in row-major order.
    pub values: Vec<f32>,
}

impl GridSnapshot {
    /// `values`, `width` a row, as a grid of its own.
    #[must_use]
    pub fn new(width: u32, height: u32, values: Vec<f32>) -> Self {
        /// The grids made, numbered.
        static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("grid chunk");
        Self(Arc::new(GridData {
            id: crate::engine::unique_id(&NEXT),
            version: 0,
            width,
            height,
            values,
        }))
    }

    /// Borrow the captured grid dimensions and samples.
    #[must_use]
    pub fn data(&self) -> &GridData {
        &self.0
    }
}

impl GridSnapshot {
    /// Whether it holds the same values as `other` (to the bit), whichever
    /// grid holds them: the cold check's compare ([`Source`]'s).
    fn same_values(&self, other: &Self) -> bool {
        self.0.width == other.0.width
            && self.0.height == other.0.height
            && self.0.values.len() == other.0.values.len()
            && self
                .0
                .values
                .iter()
                .zip(&other.0.values)
                .all(|(a, b)| a.to_bits() == b.to_bits())
    }
}

impl PartialEq for GridSnapshot {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id && self.0.version == other.0.version
    }
}

crate::engine::engine_local! {
    /// While the cold check compares two scenes ([`comparing_content`]).
    [Fork] static BY_CONTENT: std::cell::Cell<bool> = std::cell::Cell::new(false);
}

/// Whether data sources compare by what they hold, not which allocation
/// they are.
fn by_content() -> bool {
    BY_CONTENT.try_with(std::cell::Cell::get).unwrap_or(false)
}

/// Run `f` with data sources ([`Source`]) compared by content: the cold
/// check's compare, where a frame built afresh holds the same data in
/// allocations of its own. Live caching compares ids.
pub(crate) fn comparing_content<R>(f: impl FnOnce() -> R) -> R {
    /// The flag cleared however `f` ends.
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            BY_CONTENT.try_with(|b| b.set(self.0)).ok();
        }
    }
    let _reset = Reset(BY_CONTENT.replace(true));
    f()
}

/// Bytes a kind reads as it lays them out (instances it draws, say),
/// shared and never changed: a new value is new bytes.
#[derive(Clone, Debug)]
pub struct Bytes(Arc<(u64, Vec<u8>)>);

impl Bytes {
    /// Take ownership of a byte buffer for use as a chunk source.
    #[must_use]
    pub fn new(data: Vec<u8>) -> Self {
        /// The byte blocks made, numbered.
        static NEXT: crate::engine::IdKind = crate::engine::IdKind::new("bytes chunk");
        Self(Arc::new((crate::engine::unique_id(&NEXT), data)))
    }

    /// Borrow the immutable payload to upload.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        &self.0.1
    }
}

impl PartialEq for Bytes {
    fn eq(&self, other: &Self) -> bool {
        self.0.0 == other.0.0
    }
}

/// What a data chunk reads.
#[derive(Clone, Debug)]
pub enum Source {
    /// Retain a version of a paged numeric series.
    Series(series::SeriesSnapshot),
    /// Retain a rectangular grid and its revision.
    Grid(GridSnapshot),
    /// Retain an uninterpreted byte buffer.
    Bytes(Bytes),
}

/// The same source: the same one by identity (what live caching
/// compares), or, in the cold check's compare (`comparing_content`),
/// one holding the same data, as a frame built afresh holds it in
/// allocations of its own. One match over every kind of source, both
/// ways: a new kind is compared by content, or does not compile.
impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        let content = by_content();
        match (self, other) {
            (Self::Series(a), Self::Series(b)) => a == b || (content && a.same_points(b)),
            (Self::Grid(a), Self::Grid(b)) => a == b || (content && a.same_values(b)),
            (Self::Bytes(a), Self::Bytes(b)) => a == b || (content && a.data() == b.data()),
            (Self::Series(_) | Self::Grid(_) | Self::Bytes(_), _) => false,
        }
    }
}

impl Source {
    /// Its identity and version: what a renderer compares to know it changed.
    #[must_use]
    pub fn stamp(&self) -> (u64, u64) {
        match self {
            Self::Series(s) => (s.id(), s.version()),
            Self::Grid(g) => (g.0.id, g.0.version),
            Self::Bytes(b) => (b.0.0, 0),
        }
    }
}

/// One data chunk as a scene item: its kind, parameters and data, where
/// its data maps (`bounds`) and what it may paint (`region`), both logical
/// and in its paint chunk's space. `key` is who it is across frames (its
/// node and place), what the renderer keeps its GPU state under.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DataItem {
    /// Implementation responsible for recording this chunk.
    pub kind: KindId,
    /// Stable key for retaining its GPU state across frames.
    pub key: u64,
    /// Logical rectangle to which the data is mapped.
    pub bounds: Bounds,
    /// Logical region this chunk may paint into.
    pub region: Bounds,
    /// The kind's [`ChunkKind::Params`], as words.
    pub params: Vec<u32>,
    /// Input data snapshots consumed by the chunk implementation.
    pub sources: Vec<Source>,
    /// Where what its compute reads back goes ([`ChunkCompute::read_back`]).
    pub readback: Option<ReadbackTo>,
}

impl DataItem {
    gui_api!(
        /// Set [`kind`](Self::kind).
        kind: KindId => [const],
        /// Set [`key`](Self::key).
        key: u64 => [const],
        /// Set [`bounds`](Self::bounds).
        bounds: Bounds => [const],
        /// Set [`region`](Self::region).
        region: Bounds => [const],
        /// Set [`params`](Self::params).
        params: Vec<u32> => [],
        /// Set [`sources`](Self::sources).
        sources: Vec<Source> => [],
        /// Set [`readback`](Self::readback).
        readback: Option<ReadbackTo> => [],
    );
}

impl DataItem {
    /// An item of kind `K`.
    #[must_use]
    pub fn new<K: ChunkKind>(
        key: u64,
        bounds: Bounds,
        region: Bounds,
        params: &K::Params,
        sources: Vec<Source>,
    ) -> Self {
        Self {
            kind: KindId::of::<K>(),
            key,
            bounds,
            region,
            params: bytemuck::cast_slice::<u8, u32>(bytemuck::bytes_of(params)).to_vec(),
            sources,
            readback: None,
        }
    }

    /// Its compute's reads ([`ChunkCompute::read_back`]) sent to `to`.
    #[must_use]
    pub fn reading_back(mut self, to: ReadbackTo) -> Self {
        self.readback = Some(to);
        self
    }

    /// Its parameters as kind `K`'s.
    #[must_use]
    pub fn params_as<K: ChunkKind>(&self) -> Option<K::Params> {
        bytemuck::try_pod_read_unaligned(bytemuck::cast_slice(&self.params)).ok()
    }
}

/// What a node of [`crate::drawing`] draws, made from what its closure
/// read (signals: series, views) and laid into its box when painted. Equal
/// drawings record nothing again; a new one records the node's chunk alone.
pub trait Picture: std::fmt::Debug + PartialEq + Send + Sync + 'static {
    /// Its items, in paint space, for a node whose content box is `area`
    /// at `scale` device pixels per logical; `key` is the node's identity
    /// across frames, for [`DataItem::key`].
    fn draw(&self, area: Bounds, scale: f32, key: u64, out: &mut Vec<crate::scene::Item>);

    /// Shape the text it shows that is not shaped yet (a canvas' labels),
    /// before [`Self::draw`], with the paint's text system.
    fn shape(&self, _text: &mut crate::text::TextSystem) {}
}

/// A [`Picture`] of any type.
#[derive(Clone)]
pub struct Drawing(Arc<dyn Erased>);

impl Drawing {
    pub(crate) fn same_picture(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    /// Erase a picture's concrete type while retaining its drawing and hit behavior.
    #[must_use]
    pub fn new(d: impl Picture) -> Self {
        Self(Arc::new(d))
    }

    pub(crate) fn draw(&self, area: Bounds, scale: f32, key: u64, out: &mut Vec<crate::scene::Item>) {
        self.0.draw_erased(area, scale, key, out);
    }

    pub(crate) fn shape(&self, text: &mut crate::text::TextSystem) {
        self.0.shape_erased(text);
    }

    /// It as a `D`, if it is one.
    #[must_use]
    pub fn get<D: Picture>(&self) -> Option<&D> {
        self.0.any().downcast_ref()
    }
}

impl PartialEq for Drawing {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.same(other.0.any())
    }
}

impl std::fmt::Debug for Drawing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.debug(f)
    }
}

trait Erased: Send + Sync {
    fn draw_erased(&self, area: Bounds, scale: f32, key: u64, out: &mut Vec<crate::scene::Item>);
    fn shape_erased(&self, text: &mut crate::text::TextSystem);
    fn same(&self, other: &dyn std::any::Any) -> bool;
    fn any(&self) -> &dyn std::any::Any;
    fn debug(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result;
}

impl<D: Picture> Erased for D {
    fn draw_erased(&self, area: Bounds, scale: f32, key: u64, out: &mut Vec<crate::scene::Item>) {
        self.draw(area, scale, key, out);
    }

    fn shape_erased(&self, text: &mut crate::text::TextSystem) {
        self.shape(text);
    }

    fn same(&self, other: &dyn std::any::Any) -> bool {
        other.downcast_ref::<D>().is_some_and(|o| o == self)
    }

    fn any(&self) -> &dyn std::any::Any {
        self
    }

    fn debug(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}

/// A kind of data chunk (ADR-0018). Its pipelines are built once, when a
/// renderer is made; its per-chunk GPU state is [`Self::State`], made when a
/// chunk of the kind is first drawn and dropped when it goes.
pub trait ChunkKind: Send + Sized + 'static {
    /// What a chunk asks of the kind: small and fixed (a colour, a width).
    type Params: bytemuck::Pod + PartialEq + Send + Sync;
    /// What the kind keeps for each chunk on the GPU (its buffers).
    type State: Default + Send + 'static;

    /// Build every pipeline the kind draws with.
    fn pipelines(ctx: &mut PipelineBuilder<'_>) -> Self;

    /// The chunk's data, view or size changed (`ops` says what of its
    /// data): bring its buffers up to date.
    fn update(&self, ctx: &mut ChunkUpload<'_>, state: &mut Self::State, params: &Self::Params, ops: &[DataOp]);

    /// Its compute passes, after [`Self::update`].
    fn compute(&self, pass: &mut ChunkCompute<'_>, state: &Self::State, params: &Self::Params, frame: &FrameInfo);

    /// Its draws: into its coverage texture, and in the main pass in order.
    fn draw(&self, pass: &mut ChunkDraw<'_>, state: &Self::State, params: &Self::Params, frame: &FrameInfo);
}
