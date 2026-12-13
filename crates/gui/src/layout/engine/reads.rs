//! An algorithm cannot observe a caller's optional input without marking
//! the corresponding bit in this run's cache entry (D441).
use std::cell::Cell;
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
    open: bool,
}

impl<'a> In<'a> {
    #[inline]
    pub(super) fn new(raw: LayoutInput, reads: &'a Cell<Reads>) -> Self {
        Self {
            raw,
            reads,
            open: false,
            #[cfg(any(test, feature = "testing"))]
            skip: 0,
        }
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn variant(mut self, v: super::TraceVariant) -> Self {
        use super::TraceVariant as V;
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
    pub(super) fn resolve(self, size: Size<taffy::Dimension>, calc: fn(*const (), f32) -> f32) -> Size<Option<f32>> {
        use taffy::MaybeResolve as _;
        Size {
            width: size.width.maybe_resolve(
                if size.width.into_raw().uses_percentage() {
                    self.parent_width()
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
