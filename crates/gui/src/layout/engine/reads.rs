//! An algorithm cannot observe a caller's optional input without marking
//! the corresponding bit in this run's cache entry (D441).
use super::{BlockContext, Measure, NodeStyle, Request, View};
use std::cell::Cell;
#[cfg(any(test, feature = "testing"))]
use taffy::CoreStyle;
use taffy::MaybeMath;
use taffy::{AvailableSpace, LayoutInput, Line, RequestedAxis, RunMode, Size, SizingMode};

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub(super) struct Reads(pub(super) u8);

impl Reads {
    pub(super) const LIMIT: u8 = 1;
    pub(super) const DEFINITE: u8 = 2;
    pub(super) const X: u8 = 4;
    pub(super) const Y: u8 = 8;
    pub(super) const START: u8 = 16;
    pub(super) const END: u8 = 32;
    pub(super) const HEIGHT: u8 = 64;
    pub(super) const ALL: Self = Self(127);

    #[inline]
    pub(super) fn has(self, bits: u8) -> bool {
        self.0 & bits != 0
    }
}

/// Only the getters can expose a caller's proposal.
///
/// ```compile_fail,E0616
/// use gui::layout::engine::In;
/// fn bypass(input: In<'_>) {
///     let _ = input.raw.available_space.height;
/// }
/// ```
#[derive(Clone, Copy)]
pub struct In<'a> {
    raw: LayoutInput,
    reads: &'a Cell<Reads>,
    #[cfg(any(test, feature = "testing"))]
    skip: u8,
    #[cfg(any(test, feature = "testing"))]
    variant: super::TraceVariant,
    open: bool,
    wants_baselines: bool,
}

impl<'a> In<'a> {
    /// A run's question: admitted to the layout domain (ADR-0055 §7, M1),
    /// the only form a run reads.
    #[inline]
    pub(super) fn new(asked: super::domain::Asked, reads: &'a Cell<Reads>) -> Self {
        Self::projecting(asked.input(), reads)
    }

    /// A question read before it is admitted: while it is projected onto
    /// what a node reads (`Node::asked`, `typed::limits`, the intrinsic
    /// frame), or a probe a run makes of its own style. No run answers it;
    /// what the run then reads is admitted ([`In::new`]).
    #[inline]
    pub(super) fn projecting(raw: LayoutInput, reads: &'a Cell<Reads>) -> Self {
        Self {
            raw,
            reads,
            open: false,
            wants_baselines: raw.axis == RequestedAxis::Both,
            #[cfg(any(test, feature = "testing"))]
            skip: 0,
            #[cfg(any(test, feature = "testing"))]
            variant: super::TraceVariant::Normal,
        }
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn variant(mut self, v: super::TraceVariant) -> Self {
        use super::TraceVariant as V;
        self.variant = v;
        self.skip = match v {
            V::ForgetDefiniteness => Reads::DEFINITE,
            V::ForgetLimit | V::DropAvailableHeight => Reads::LIMIT,
            V::DropLineHeight => Reads::HEIGHT | Reads::LIMIT,
            _ => 0,
        };
        if v == V::KeyHeight {
            self.record(Reads::LIMIT);
        }
        self
    }

    pub(super) fn with_baselines(mut self, wanted: bool) -> Self {
        self.wants_baselines = wanted;
        self
    }

    pub(super) fn wants_baselines(self) -> bool {
        self.wants_baselines
    }

    pub(super) fn recorded(self) -> Reads {
        self.reads.get()
    }

    #[inline]
    fn record(self, bit: u8) {
        #[cfg(any(test, feature = "testing"))]
        let bit = bit & !self.skip;
        self.reads.set(Reads(self.reads.get().0 | bit));
    }
    #[inline]
    pub(super) fn available_height(self) -> AvailableSpace {
        self.record(Reads::LIMIT);
        self.raw.available_space.height
    }
    #[inline]
    pub(super) fn forward_height(self) -> Fwd {
        #[cfg(any(test, feature = "testing"))]
        if self.variant == super::TraceVariant::ForwardIsRead {
            self.record(Reads::LIMIT);
        }
        if self.open {
            Fwd::local(AvailableSpace::MaxContent)
        } else {
            Fwd {
                space: self.raw.available_space.height,
                forwarded: true,
            }
        }
    }

    #[inline]
    pub(super) fn block_definite(self) -> bool {
        self.record(Reads::DEFINITE);
        self.raw.known_dimensions_are_definite.height
    }
    #[inline]
    pub(super) fn parent_width(self) -> Option<f32> {
        self.record(Reads::X);
        self.raw.parent_size.width
    }
    #[inline]
    pub(super) fn parent_height(self) -> Option<f32> {
        self.record(Reads::Y);
        self.raw.parent_size.height
    }
    #[inline]
    pub(super) fn start(self) -> bool {
        self.record(Reads::START);
        self.raw.vertical_margins_are_collapsible.start
    }
    #[inline]
    pub(super) fn end(self) -> bool {
        self.record(Reads::END);
        self.raw.vertical_margins_are_collapsible.end
    }
    #[inline]
    pub(super) fn known_height(self) -> Option<f32> {
        self.record(Reads::HEIGHT);
        self.raw.known_dimensions.height
    }

    pub(super) fn run_mode(self) -> RunMode {
        self.raw.run_mode
    }
    pub(super) fn sizing_mode(self) -> SizingMode {
        self.raw.sizing_mode
    }
    pub(super) fn axis(self) -> RequestedAxis {
        self.raw.axis
    }
    pub(super) fn width(self) -> AvailableSpace {
        self.raw.available_space.width
    }
    pub(super) fn known(self) -> Size<Option<f32>> {
        Size {
            width: self.raw.known_dimensions.width,
            height: self.known_height(),
        }
    }
    #[inline]
    pub(super) fn edges(
        self,
        edges: taffy::Rect<taffy::LengthPercentage>,
        calc: fn(*const (), f32) -> f32,
    ) -> taffy::Rect<f32> {
        use taffy::ResolveOrZero as _;
        edges.map(|v| {
            v.resolve_or_zero(
                if v.into_raw().uses_percentage() {
                    self.parent_width()
                } else {
                    None
                },
                calc,
            )
        })
    }

    /// Resolve lengths lazily. Only a percentage term requests its
    /// containing block, including when that basis is indefinite.
    /// The box's minimum size against its parent ([`super::calc::min_size`]).
    pub(super) fn resolve_min(
        self,
        min: Size<taffy::LengthPercentageAuto>,
        calc: fn(*const (), f32) -> f32,
    ) -> Size<Option<f32>> {
        let basis = Size {
            width: if min.width.into_raw().uses_percentage() {
                self.parent_width()
            } else {
                None
            },
            height: if min.height.into_raw().uses_percentage() {
                self.parent_height()
            } else {
                None
            },
        };
        super::calc::min_size(min, basis, calc)
    }

    pub(super) fn resolve(self, size: Size<taffy::Dimension>, calc: fn(*const (), f32) -> f32) -> Size<Option<f32>> {
        self.resolve_over(size, None, calc)
    }

    /// [`Self::resolve`], a percentage width taken over `open` when the
    /// containing block has no width yet.
    pub(super) fn resolve_over(
        self,
        size: Size<taffy::Dimension>,
        open: Option<f32>,
        calc: fn(*const (), f32) -> f32,
    ) -> Size<Option<f32>> {
        use taffy::MaybeResolve as _;
        Size {
            width: size.width.maybe_resolve(
                if size.width.into_raw().uses_percentage() {
                    self.parent_width().or(open)
                } else {
                    None
                },
                calc,
            ),
            height: size.height.maybe_resolve(
                if size.height.into_raw().uses_percentage() {
                    self.parent_height()
                } else {
                    None
                },
                calc,
            ),
        }
    }

    pub(super) fn parent(self) -> Size<Option<f32>> {
        Size {
            width: self.parent_width(),
            height: self.parent_height(),
        }
    }

    /// The parent's size as a box's own size, minimum and maximum resolve
    /// against it: its height only when one of their heights is a
    /// percentage, so an answer that no percentage reached is not keyed on
    /// the parent's height (a block measured under a column before and
    /// after the column's height is known answers once: seed 1000219).
    pub(super) fn parent_of(self, style: &impl taffy::CoreStyle) -> Size<Option<f32>> {
        let percent = style.size().height.into_raw().uses_percentage()
            || style.min_size().height.into_raw().uses_percentage()
            || style.max_size().height.into_raw().uses_percentage();
        Size {
            width: self.parent_width(),
            height: if percent { self.parent_height() } else { None },
        }
    }
    pub(super) fn available(self) -> Size<AvailableSpace> {
        Size {
            width: self.width(),
            height: if self.open {
                AvailableSpace::MaxContent
            } else {
                self.available_height()
            },
        }
    }
    pub(super) fn definite(self) -> Size<bool> {
        Size {
            width: self.raw.known_dimensions_are_definite.width,
            height: self.block_definite(),
        }
    }
    pub(super) fn margins(self) -> Line<bool> {
        Line {
            start: self.start(),
            end: self.end(),
        }
    }

    pub(super) fn sized(mut self, known: Size<Option<f32>>) -> Self {
        self.raw.known_dimensions = known;
        self
    }
    pub(super) fn with_definite(mut self, d: Size<bool>) -> Self {
        self.raw.known_dimensions_are_definite = d;
        self
    }
    pub(super) fn measuring(mut self, axis: RequestedAxis) -> Self {
        self.raw.axis = axis;
        self.wants_baselines = false;
        self.raw.run_mode = RunMode::ComputeSize;
        self
    }
    pub(super) fn with_width(mut self, width: AvailableSpace) -> Self {
        self.raw.available_space.width = width;
        self
    }
    /// The column algorithm supplies an open block limit for line sizing.
    pub(super) fn open(mut self) -> Self {
        self.open = true;
        self
    }

    /// Construct a proposal for an intrinsic subquery. Its inline
    /// contribution has no margin-collapse context.
    pub(super) fn contribution(self) -> LayoutInput {
        LayoutInput {
            run_mode: self.run_mode(),
            axis: self.axis(),
            sizing_mode: self.sizing_mode(),
            known_dimensions: self.known(),
            known_dimensions_are_definite: self.definite(),
            parent_size: self.parent(),
            available_space: self.available(),
            vertical_margins_are_collapsible: Line::FALSE,
        }
    }
    /// Opaque Taffy algorithms can inspect every field.
    pub(super) fn taffy(self) -> LayoutInput {
        self.record(Reads::ALL.0);
        self.raw
    }
}

/// A cross limit stays opaque through proposal construction (D454).
/// A local replacement has no dependency on the parent's limit.
#[derive(Clone, Copy)]
pub(super) struct Fwd {
    space: AvailableSpace,
    forwarded: bool,
}

impl Fwd {
    pub(super) fn local(space: AvailableSpace) -> Self {
        Self {
            space,
            forwarded: false,
        }
    }

    pub(super) fn minus(self, edges: f32) -> Self {
        Self {
            space: self.space.maybe_sub(edges).maybe_max(0.),
            ..self
        }
    }

    pub(super) fn clamp_by(self, min: Option<f32>, max: Option<f32>) -> Self {
        Self {
            space: self.space.maybe_clamp(min, max),
            ..self
        }
    }

    /// For a basis probe, min/max-content can themselves resolve to
    /// the corresponding cross-axis constraint.
    pub(super) fn or_keyword(self, min: Option<f32>, max: Option<f32>) -> Self {
        let space = match self.space {
            AvailableSpace::MinContent => min.map_or(self.space, AvailableSpace::Definite),
            AvailableSpace::MaxContent => max.map_or(self.space, AvailableSpace::Definite),
            _ => self.space,
        };
        Self { space, ..self }
    }

    #[inline]
    pub(super) fn value(self, parent: &In<'_>) -> AvailableSpace {
        #[cfg(any(test, feature = "testing"))]
        if parent.variant == super::TraceVariant::SkipForwardValue {
            return self.space;
        }
        if self.forwarded {
            parent.record(Reads::LIMIT);
        }
        self.space
    }
}

/// Row main space is inline. Only columns consume the block limit
/// to form lines. Their cross space is local.
#[derive(Clone, Copy)]
pub(super) struct Space<'a> {
    pub(super) main: AvailableSpace,
    pub(super) cross: Fwd,
    pub(super) input: &'a In<'a>,
}

/// Keep the token attached through both the batch and the consuming
/// question. Only the batch adapter and the answerer unwrap a proposal.
#[derive(Clone, Copy)]
pub(super) struct ChildQ {
    request: Request,
    forward: bool,
}

impl From<LayoutInput> for ChildQ {
    fn from(input: LayoutInput) -> Self {
        Request::new(input, false).into()
    }
}

impl From<Request> for ChildQ {
    fn from(request: Request) -> Self {
        Self {
            request,
            forward: false,
        }
    }
}

impl ChildQ {
    pub(super) fn forwarding(mut input: LayoutInput, limit: Fwd) -> Self {
        input.available_space.height = limit.space;
        Self {
            request: Request::new(input, false),
            forward: limit.forwarded,
        }
    }

    pub(super) fn with_lines(mut self, wanted: bool) -> Self {
        self.request = Request::new(self.request.input, wanted);
        self
    }

    pub(super) fn width(self) -> AvailableSpace {
        self.request.input.available_space.width
    }

    pub(super) fn intrinsic_min<S: NodeStyle, L: Measure>(
        self,
        cx: &mut super::intrinsic::IntrinsicCx<'_, S, L>,
        index: usize,
    ) -> f32 {
        debug_assert!(!self.forward);
        cx.pair(index, self.request.input).min
    }
}

impl<S: NodeStyle, L: Measure> View<'_, S, L> {
    pub(super) fn batch_probes(&mut self, asks: impl Iterator<Item = (usize, ChildQ)>) {
        self.batch(asks.map(|(i, q)| (i, q.request.input)));
    }

    /// Inline the forwarding adapter so the large layout result goes
    /// directly to its caller, including when only a size is wanted.
    #[inline(always)]
    pub(super) fn child_output(
        &mut self,
        id: taffy::NodeId,
        question: impl Into<ChildQ>,
        block: Option<&mut BlockContext<'_>>,
    ) -> taffy::LayoutOutput {
        self.child_layout(id, question.into(), block, &mut Reads::default())
    }

    /// The only place that discharges a ChildQ. A batch just warms
    /// the cache. The consuming question inherits the chosen entry here.
    #[inline(always)]
    pub(super) fn child_layout(
        &mut self,
        id: taffy::NodeId,
        q: ChildQ,
        block: Option<&mut BlockContext<'_>>,
        selected: &mut Reads,
    ) -> taffy::LayoutOutput {
        let out = self.answer_child(id, q.request, block, selected);
        if q.forward {
            #[cfg(any(test, feature = "testing"))]
            if self.node.trace.variant != super::TraceVariant::Normal {
                *selected = self.mutate_forward(id, q, *selected);
            }
            self.reads.0 |= selected.0 & Reads::LIMIT;
        }
        out
    }

    #[cfg(any(test, feature = "testing"))]
    #[cold]
    fn mutate_forward(&self, id: taffy::NodeId, q: ChildQ, selected: Reads) -> Reads {
        use super::TraceVariant as V;
        match self.node.trace.variant {
            V::SkipPropagation | V::ForgetLimit => Reads::default(),
            V::LastRunOnHit => self.get(id).trace.previous_run,
            V::DropKeywordForward
                if q.request.input.axis == RequestedAxis::Horizontal
                    && self.get(id).style.view().size().height.is_sizing_keyword() =>
            {
                Reads::default()
            }
            _ => selected,
        }
    }
}
