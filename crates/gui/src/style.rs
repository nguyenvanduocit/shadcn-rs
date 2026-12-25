//! What a node looks like and how it is laid out: a subset of CSS's
//! properties, as one value per node. [`crate::styled::Styled`] is the
//! builder that writes it, one setter per property, each taking a value or
//! a closure ([`crate::value`]); [`Style::box_style`] hands the layout part
//! to the layout tree.

use std::rc::Rc;

use taffy as ts;

use crate::color::Color;

/// Physical insets from the nearest scrollport, in logical pixels.
///
/// Without a scroll container ancestor the box remains at its flow position.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sticky {
    /// Minimum distance from the top of the scrollport.
    pub top: Option<f32>,
    /// Minimum distance from the right of the scrollport.
    pub right: Option<f32>,
    /// Minimum distance from the bottom of the scrollport.
    pub bottom: Option<f32>,
    /// Minimum distance from the left of the scrollport.
    pub left: Option<f32>,
}

impl Sticky {
    /// Start with a top inset.
    #[must_use]
    pub fn top(px: f32) -> Self {
        Self {
            top: Some(px),
            ..Self::default()
        }
    }

    /// Add a bottom inset to an existing set of insets.
    #[must_use]
    pub const fn bottom(mut self, px: f32) -> Self {
        self.bottom = Some(px);
        self
    }

    /// Add a left inset.
    #[must_use]
    pub const fn left(mut self, px: f32) -> Self {
        self.left = Some(px);
        self
    }

    /// Add a right inset.
    #[must_use]
    pub const fn right(mut self, px: f32) -> Self {
        self.right = Some(px);
        self
    }
}
use crate::element::Side;
use crate::motion::MotionStyle;
use crate::placement::Placement;
use crate::value::{Convert, Inline};

/// A size or offset along one axis.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Length {
    /// Let the layout algorithm determine this length from its context.
    #[default]
    Auto,
    /// Absolute distance in logical pixels.
    Px(f32),
    /// A fraction of the containing block, `0.0..=1.0`.
    Fraction(f32),
    /// `fit-content`: the content's size, at most the space there is. A size
    /// keyword: as a margin or an inset it is `auto`.
    FitContent,
    /// `calc(fraction × 100% + px)` (`max-w-[calc(100%-2rem)]`).
    Calc {
        /// Multiplier of the containing block's reference length.
        fraction: f32,
        /// Absolute distance added to the percentage term.
        px: f32,
    },
}

impl Length {
    /// `calc(fraction × 100% + px)`.
    #[must_use]
    pub const fn calc(fraction: f32, px: f32) -> Self {
        Self::Calc { fraction, px }
    }

    /// Whether it reads the containing block's size.
    #[must_use]
    pub fn relative(self) -> bool {
        matches!(self, Self::Fraction(_) | Self::Calc { .. })
    }
}

/// A length in pixels.
#[must_use]
pub const fn px(v: f32) -> Length {
    Length::Px(v)
}

/// A percentage of the containing block (`pct(100.0)` is `100%`), kept as
/// the fraction `percent / 100`.
#[must_use]
pub const fn pct(percent: f32) -> Length {
    Length::Fraction(percent / 100.0)
}

impl Convert<Length> for f32 {
    /// Pixels.
    fn convert(self) -> Length {
        Length::Px(self)
    }
}

impl Convert<Edges<f32>> for f32 {
    /// The same on every side.
    fn convert(self) -> Edges<f32> {
        Edges::all(self)
    }
}

impl Convert<Edges<Length>> for f32 {
    /// The same pixels on every side.
    fn convert(self) -> Edges<Length> {
        Edges::all(Length::Px(self))
    }
}

impl Convert<Edges<Length>> for Length {
    /// The same on every side.
    fn convert(self) -> Edges<Length> {
        Edges::all(self)
    }
}

/// One value per side.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Edges<T> {
    /// Value at the physical top edge.
    pub top: T,
    /// Value at the physical right edge.
    pub right: T,
    /// Value at the physical bottom edge.
    pub bottom: T,
    /// Value at the physical left edge.
    pub left: T,
}

impl<T: Copy> Edges<T> {
    /// Apply the same value to all four physical edges.
    #[must_use]
    pub const fn all(v: T) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    fn map<U>(self, f: impl Fn(T) -> U) -> ts::Rect<U> {
        ts::Rect {
            left: f(self.left),
            right: f(self.right),
            top: f(self.top),
            bottom: f(self.bottom),
        }
    }
}

/// Corner radii in pixels, clockwise from the top-left.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Corners<T = f32> {
    /// Radius at the upper left corner.
    pub top_left: T,
    /// Radius at the upper right corner.
    pub top_right: T,
    /// Radius at the lower right corner.
    pub bottom_right: T,
    /// Radius at the lower left corner.
    pub bottom_left: T,
}

impl<T: Copy> Corners<T> {
    /// Apply the same radius to all four corners.
    #[must_use]
    pub const fn all(r: T) -> Self {
        Self {
            top_left: r,
            top_right: r,
            bottom_right: r,
            bottom_left: r,
        }
    }
}

impl Convert<Corners> for f32 {
    /// The same radius at every corner.
    fn convert(self) -> Corners {
        Corners::all(self)
    }
}

impl Corners {
    /// Every radius multiplied by `f`.
    #[must_use]
    pub fn scaled(&self, f: f32) -> Self {
        Self {
            top_left: self.top_left * f,
            top_right: self.top_right * f,
            bottom_right: self.bottom_right * f,
            bottom_left: self.bottom_left * f,
        }
    }

    /// The radii, none below zero.
    #[must_use]
    pub fn clamped(&self) -> Self {
        Self {
            top_left: self.top_left.max(0.0),
            top_right: self.top_right.max(0.0),
            bottom_right: self.bottom_right.max(0.0),
            bottom_left: self.bottom_left.max(0.0),
        }
    }

    /// Whether every corner has zero radius.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.top_left <= 0.0 && self.top_right <= 0.0 && self.bottom_right <= 0.0 && self.bottom_left <= 0.0
    }
}

/// Selects the algorithm used to place this box's children in CSS layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Display {
    /// Lay children out in block flow.
    #[default]
    Block,
    /// Distribute children along the flex main axis.
    Flex,
    /// Place children into grid tracks.
    Grid,
    /// Exclude the box and its descendants from layout and paint.
    None,
}

/// Determines whether a box occupies space in the normal flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Position {
    /// Keep the box in flow and apply any relative inset.
    #[default]
    Relative,
    /// Place the box against its containing block outside normal flow.
    Absolute,
}

/// Controls clipping and scrolling where content extends past the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Overflow {
    /// Allow content to paint beyond the box.
    #[default]
    Visible,
    /// Children are clipped to the padding box.
    Hidden,
    /// Clipped, and the wheel scrolls the content.
    Scroll,
}

/// Order and orientation of the main axis in flex layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FlexDirection {
    /// Place items along the inline axis in reading order.
    #[default]
    Row,
    /// Place items from top to bottom.
    Column,
    /// Place items opposite to inline reading order.
    RowReverse,
    /// Place items from bottom to top.
    ColumnReverse,
}

/// `align-items`, `align-self`, `justify-items`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Place the item against the starting edge.
    Start,
    /// Center the item in the available space.
    Center,
    /// Place the item against the ending edge.
    End,
    /// Expand an auto-sized item to fill the available cross size.
    Stretch,
    /// Line up the items' baselines.
    Baseline,
}

/// `justify-content`, `align-content`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    /// Pack the tracks or items against the start.
    Start,
    /// Center the group within the container.
    Center,
    /// Pack the group against the end.
    End,
    /// Distribute free space between adjacent items.
    Between,
    /// Distribute free space around items, leaving half-gaps at the edges.
    Around,
    /// Leave equal gaps between items and at both edges.
    Evenly,
    /// Distribute remaining space by stretching eligible tracks or lines.
    Stretch,
}

/// One grid track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// Share of the remaining space after non-flexible tracks are sized.
    Fr(f32),
    /// Fixed track breadth in logical pixels.
    Px(f32),
    /// Size the track from its items and available space.
    Auto,
    /// Use the largest minimum-content contribution.
    MinContent,
    /// Use the largest maximum-content contribution.
    MaxContent,
}

impl Track {
    pub(crate) fn to_taffy(self) -> ts::TrackSizingFunction {
        match self {
            Self::Fr(f) => taffy::style_helpers::minmax(
                ts::MinTrackSizingFunction::length(0.0),
                ts::MaxTrackSizingFunction::fr(f),
            ),
            Self::Px(v) => taffy::style_helpers::length(v),
            Self::Auto => taffy::style_helpers::auto(),
            Self::MinContent => taffy::style_helpers::min_content(),
            Self::MaxContent => taffy::style_helpers::max_content(),
        }
    }
}

/// Where an item sits on one grid axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct GridSpan {
    /// 1-based start line; `None` lets auto-placement choose.
    pub start: Option<i16>,
    /// Number of consecutive tracks occupied by the item.
    pub span: Option<u16>,
}

impl GridSpan {
    fn to_taffy(self) -> ts::Line<ts::GridPlacement> {
        let start = self.start.map_or(ts::GridPlacement::Auto, taffy::style_helpers::line);
        let end = self.span.map_or(ts::GridPlacement::Auto, ts::GridPlacement::Span);
        ts::Line { start, end }
    }
}

/// Pointer shape requested while the pointer is over the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Cursor {
    /// Use the platform's ordinary pointer.
    #[default]
    Default,
    /// Indicate an activatable link or control.
    Pointer,
    /// Indicate selectable or editable text.
    Text,
    /// Indicate an unavailable action.
    NotAllowed,
    /// Indicate an object that can be dragged.
    Grab,
    /// Indicate a draggable boundary between columns.
    ResizeColumn,
    /// Indicate a draggable boundary between rows.
    ResizeRow,
    /// Resizes along either horizontal way (`ew-resize`).
    ResizeEastWest,
    /// Resizes along either vertical way (`ns-resize`).
    ResizeNorthSouth,
    /// Resizes only toward the east (`e-resize`): what a splitter at its
    /// limit shows, as VS Code does.
    ResizeEast,
    /// Indicate that resizing can continue toward the west.
    ResizeWest,
    /// Indicate that resizing can continue toward the north.
    ResizeNorth,
    /// Indicate that resizing can continue toward the south.
    ResizeSouth,
    /// Resizes only toward the north-east (`ne-resize`), and so on: two
    /// splitter handles crossing, each at a limit.
    ResizeNorthEast,
    /// Indicate that resizing can continue toward the northwest.
    ResizeNorthWest,
    /// Indicate that resizing can continue toward the southeast.
    ResizeSouthEast,
    /// Indicate that resizing can continue toward the southwest.
    ResizeSouthWest,
    /// Moves either way (`move`): two splitter handles crossing.
    Move,
}

/// A box shadow; `inset` shadows are not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Shadow {
    /// Horizontal displacement from the casting box, in logical pixels.
    pub x: f32,
    /// Vertical displacement from the casting box, in logical pixels.
    pub y: f32,
    /// Blur radius in logical pixels.
    pub blur: f32,
    /// Distance the shadow shape expands before blurring.
    pub spread: f32,
    /// Tint and opacity of the shadow.
    pub color: Color,
}

impl Shadow {
    /// A shadow of this color with zero displacement, spread and blur.
    #[must_use]
    pub const fn new(color: Color) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            blur: 0.0,
            spread: 0.0,
            color,
        }
    }

    gui_api!(
        /// Set [`x`](Self::x).
        x: f32 => [const],
        /// Set [`y`](Self::y).
        y: f32 => [const],
        /// Set [`blur`](Self::blur).
        blur: f32 => [const],
        /// Set [`spread`](Self::spread).
        spread: f32 => [const],
        /// Set [`color`](Self::color).
        color: Color => [const],
    );
}

/// A node's box shadows, painted first to last, kept inline
/// ([`crate::value::Inline`]): a setter takes one [`Shadow`], an array of
/// them, or `Shadows::new()` for none.
pub type Shadows = Inline<Shadow, 2>;

/// Grid tracks, kept inline: a setter takes one [`Track`], an array, a
/// slice, a `Vec`, or `Tracks::repeat(n, track)`.
pub type Tracks = Inline<Track, 6>;

/// Filters applied in order, kept inline.
pub type Filters = Inline<Filter, 2>;

/// A focus ring: a solid band `offset` outside the node's shape,
/// following its corners. The gap an offset leaves is not painted.
/// [`Ring::new`] is Tailwind's `ring-*` (with `ring-offset-*`), a box
/// shadow's spread; [`Ring::outline`] is CSS `outline` with
/// `outline-offset`. The two differ only at corners smaller than the
/// distance out ([`RingCorners`]).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Ring {
    /// Thickness of the painted ring in logical pixels.
    pub width: f32,
    /// Pixels between the border box and the ring; negative draws it inside.
    pub offset: f32,
    /// Tint and opacity of the ring.
    pub color: Color,
    /// How the ring's corners grow from the shape's.
    pub corners: RingCorners,
}

impl Ring {
    gui_api!(
        /// Set [`width`](Self::width).
        width: f32 => [const],
        /// Set [`color`](Self::color).
        color: Color => [const],
        /// Set [`corners`](Self::corners).
        corners: RingCorners => [const],
    );
}

/// How a ring's corners grow from the shape's, as Chrome draws each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RingCorners {
    /// A box shadow's spread ([`Corners::spread`]): Tailwind's `ring-*`.
    #[default]
    Spread,
    /// An outline's ([`Corners::outset`]): CSS `outline`.
    Outline,
}

impl Ring {
    /// Tailwind's ring of `width` in `color` against the border box (a
    /// box shadow's spread, its corners grown as [`Corners::spread`]).
    #[must_use]
    pub const fn new(width: f32, color: Color) -> Self {
        Self {
            width,
            offset: 0.0,
            color,
            corners: RingCorners::Spread,
        }
    }

    /// CSS `outline: <width> solid <color>` (its corners grown as
    /// [`Corners::outset`]).
    #[must_use]
    pub const fn outline(width: f32, color: Color) -> Self {
        Self {
            corners: RingCorners::Outline,
            ..Self::new(width, color)
        }
    }

    /// The same ring `offset` pixels out from the border box.
    #[must_use]
    pub const fn offset(self, offset: f32) -> Self {
        Self { offset, ..self }
    }

    /// The radii of the ring's edge `d` out from a shape of radii `r`.
    #[must_use]
    pub fn radii(&self, r: Corners, d: f32) -> Corners {
        match self.corners {
            RingCorners::Spread => r.spread(d),
            RingCorners::Outline => r.outset(d),
        }
    }
}

/// The colour a gradient stop paints: a fixed one, or the content colour
/// (`currentColor`, the [`ContentStyle::color`] provided to the node)
/// through CSS relative-colour syntax, resolved where the node is painted,
/// as CSS resolves `currentColor` at used-value time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StopColor {
    /// Use a fixed colour independently of the node's text colour.
    Color(Color),
    /// `oklch(from currentColor max(floor, l + lift) c h / calc(alpha * alpha_scale + alpha_add))`.
    Current {
        /// Lower bound on adjusted OKLCH lightness.
        lightness_floor: f32,
        /// Amount added to the inherited lightness before applying the floor.
        lightness_lift: f32,
        /// Multiplier applied to the inherited alpha.
        alpha_scale: f32,
        /// Amount added to the scaled alpha before clamping.
        alpha_add: f32,
    },
}

impl StopColor {
    /// `currentColor` itself.
    pub const CURRENT: Self = Self::Current {
        lightness_floor: 0.0,
        lightness_lift: 0.0,
        alpha_scale: 1.0,
        alpha_add: 0.0,
    };

    /// The colour this stop paints in a node whose text colour is `current`.
    #[must_use]
    pub fn resolve(self, current: Color) -> Color {
        match self {
            Self::Color(c) => c.normalized(),
            Self::Current {
                lightness_floor,
                lightness_lift,
                alpha_scale,
                alpha_add,
            } => {
                let [l, a, b] = current.to_oklab();
                let alpha = current.to_rgba()[3].mul_add(alpha_scale, alpha_add);
                // CSS clamps OKLCH lightness to 0..=1.
                let l = (l + lightness_lift).max(lightness_floor).clamp(0.0, 1.0);
                Color::oklab([l, a, b], alpha)
            }
        }
    }
}

/// A length mixing units, CSS `calc(<fraction × 100>% + <px>px + <ch>ch)`; the
/// percentage is of what the property measures against, `ch` the width of
/// the node's `0`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Calc {
    /// Multiplier of the property's reference length.
    pub fraction: f32,
    /// Additive distance in logical pixels.
    pub px: f32,
    /// Distance in units of the font's zero glyph advance.
    pub ch: f32,
}

impl Convert<Calc> for f32 {
    /// Pixels.
    fn convert(self) -> Calc {
        Calc::px(self)
    }
}

impl Calc {
    pub(crate) const fn finite(self) -> Self {
        Self {
            fraction: finite_or(self.fraction, 0.0),
            px: finite_or(self.px, 0.0),
            ch: finite_or(self.ch, 0.0),
        }
    }

    /// Construct a length relative to the property's percentage basis.
    #[must_use]
    pub const fn fraction(fraction: f32) -> Self {
        Self {
            fraction,
            px: 0.0,
            ch: 0.0,
        }
    }

    /// Construct a length independent of font and containing-box size.
    #[must_use]
    pub const fn px(px: f32) -> Self {
        Self {
            fraction: 0.0,
            px,
            ch: 0.0,
        }
    }

    /// Pixels, against `basis` for the percentage and `ch` pixels per `ch`.
    #[must_use]
    pub fn resolve(self, basis: f32, ch: f32) -> f32 {
        self.fraction.mul_add(basis, self.ch.mul_add(ch, self.px))
    }
}

/// One colour stop of a gradient, placed along the gradient line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// Colour sampled at the stop.
    pub color: StopColor,
    /// Position along the gradient line.
    pub at: Calc,
}

/// A gradient's colour stops, kept inline ([`crate::value::Inline`]), so
/// a style holding a gradient clones without allocating: `[a, b].into()`.
pub type Stops = Inline<Stop, 4>;

/// CSS `linear-gradient(<angle>, <stops>)`, interpolated in OKLab.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LinearGradient {
    /// CSS degrees: 0 points up, 90 right, 180 down.
    pub angle: f32,
    /// Colour transitions in gradient order.
    pub stops: Stops,
}

impl LinearGradient {
    /// Paint the ordered stops along the supplied CSS angle in degrees.
    #[must_use]
    pub fn new(angle: f32, stops: Stops) -> Self {
        Self { angle, stops }
    }

    gui_api!(
        /// Set [`angle`](Self::angle).
        angle: f32 => [const],
        /// Set [`stops`](Self::stops).
        stops: Stops => [],
    );
}

/// Where a node's whole background shows, its colour and its image alike
/// (CSS `background-clip`): one value per node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BackgroundClip {
    /// Paint up to the outside edge of the border.
    #[default]
    BorderBox,
    /// Inside the border, along its inner corners (`bg-clip-padding`): a
    /// transparent border shows what lies behind, so a filled control's ink
    /// is its border's width smaller on each side than its box.
    PaddingBox,
    /// Only through the node's own text, which then paints no colour of its
    /// own (`bg-clip-text text-transparent`, `-webkit-text-fill-color: transparent`).
    Text,
}

/// A gradient background tile (`background-repeat: no-repeat`).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BackgroundImage {
    /// Gradient drawn as this background image.
    pub gradient: LinearGradient,
    /// The tile's width and height against the padding box (`background-size`).
    pub size: [Calc; 2],
    /// The tile's offset (`background-position`); as in CSS, the percentage is
    /// of the room left, padding box less tile.
    pub position: [Calc; 2],
}

impl BackgroundImage {
    /// Size the gradient to the full padding box.
    #[must_use]
    pub fn new(gradient: LinearGradient) -> Self {
        Self::from(gradient)
    }

    gui_api!(
        /// Set [`gradient`](Self::gradient).
        gradient: LinearGradient => [],
        /// Set [`size`](Self::size).
        size: [Calc; 2] => [const],
        /// Set [`position`](Self::position).
        position: [Calc; 2] => [const],
    );
}

impl From<LinearGradient> for BackgroundImage {
    /// `gradient` over the whole box (`background-size: 100% 100%`), at its
    /// top-left.
    fn from(gradient: LinearGradient) -> Self {
        Self {
            gradient,
            size: [Calc::fraction(1.0); 2],
            position: [Calc::default(); 2],
        }
    }
}

impl Convert<Option<BackgroundImage>> for LinearGradient {
    fn convert(self) -> Option<BackgroundImage> {
        Some(self.into())
    }
}

/// Physical axis used by scrolling and layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Along the width of the viewport.
    Horizontal,
    /// Along the height of the viewport.
    Vertical,
}

/// Scroll distance over which a scroll fade grows to its full size
/// (`--scroll-fade-reveal`, `spacing * 24`).
const FADE_REVEAL: f32 = 96.0;

/// A scroll container's edges fade where more content
/// lies beyond them. A mask gradient whose edge stops follow the scroll
/// position, as the utility's scroll-driven animation moves them.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ScrollFade {
    /// Axis along which the fade tracks the scroll position.
    pub axis: Axis,
    /// Fade the top or left edge.
    pub start: bool,
    /// Fade the bottom or right edge.
    pub end: bool,
    /// Full fade size in pixels; `None` is `min(12%, 40px)` of the box.
    pub size: Option<f32>,
}

impl ScrollFade {
    /// Fade both ends along this axis using the default fade length.
    #[must_use]
    pub const fn new(axis: Axis) -> Self {
        Self {
            axis,
            start: true,
            end: true,
            size: None,
        }
    }

    gui_api!(
        /// Set [`axis`](Self::axis).
        axis: Axis => [const],
        /// Set [`start`](Self::start).
        start: bool => [const],
        /// Set [`end`](Self::end).
        end: bool => [const],
        /// Set [`size`](Self::size).
        size: Option<f32> => [const],
    );
}

impl ScrollFade {
    /// The mask for a box `length` long on the fade's axis, scrolled to
    /// `offset` of `max`; `None` when nothing overflows, as a scroll timeline
    /// with no range applies no fade.
    #[must_use]
    pub fn gradient(&self, length: f32, offset: f32, max: f32) -> Option<LinearGradient> {
        if max <= 0.0 {
            return None;
        }
        let full = self.size.unwrap_or_else(|| (length * 0.12).min(40.0));
        let start = if self.start {
            full * ease_in_out((offset / FADE_REVEAL).clamp(0.0, 1.0))
        } else {
            0.0
        };
        let end = if self.end {
            full * (1.0 - ease_in_out(((offset - max + FADE_REVEAL) / FADE_REVEAL).clamp(0.0, 1.0)))
        } else {
            0.0
        };
        let stop = |color: Color, at: Calc| Stop {
            color: StopColor::Color(color),
            at,
        };
        Some(LinearGradient {
            angle: match self.axis {
                Axis::Horizontal => 90.0,
                Axis::Vertical => 180.0,
            },
            stops: [
                stop(Color::TRANSPARENT, Calc::default()),
                stop(Color::BLACK, Calc::px(start)),
                stop(
                    Color::BLACK,
                    Calc {
                        fraction: 1.0,
                        px: -end,
                        ch: 0.0,
                    },
                ),
                stop(Color::TRANSPARENT, Calc::fraction(1.0)),
            ]
            .into(),
        })
    }
}

/// CSS `ease-in-out` at progress `x`.
fn ease_in_out(x: f32) -> f32 {
    crate::motion::Easing::EASE_IN_OUT.at(x)
}

/// What masks a node's painting, children included (`mask-image`).
#[derive(Clone, Debug, PartialEq)]
pub enum MaskImage {
    /// Use gradient alpha as the mask.
    Linear(LinearGradient),
    /// Derive the mask from the remaining scroll distance.
    ScrollFade(ScrollFade),
}

/// A CSS `filter` function, applied to the node's painting, children included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    /// `brightness(k)`: every channel times `k`.
    Brightness(f32),
    /// `grayscale(amount)`: towards the luminance, Filter Effects' matrix.
    Grayscale(f32),
    /// Gaussian standard deviation in logical pixels. Non-finite values
    /// and negative values use zero. Rendering caps sigma at 128 physical
    /// pixels, the limit of the five-halving Gaussian pass budget.
    Blur(f32),
}

/// Non-finite paint values use the property's identity value.
pub(crate) const fn finite_or(value: f32, identity: f32) -> f32 {
    if value.is_finite() { value } else { identity }
}

pub(crate) const fn blur_sigma(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 { value } else { 0.0 }
}

impl Filters {
    pub(crate) fn has_operations(&self) -> bool {
        self.iter()
            .any(|f| !matches!(*f, Filter::Blur(sigma) if blur_sigma(sigma) == 0.0))
    }

    pub(crate) fn has_blur(&self) -> bool {
        self.iter()
            .any(|f| matches!(*f, Filter::Blur(sigma) if blur_sigma(sigma) > 0.0))
    }

    pub(crate) fn normalized(mut self) -> Self {
        for filter in self.iter_mut() {
            *filter = match *filter {
                Filter::Brightness(k) => Filter::Brightness(finite_or(k, 1.0)),
                Filter::Grayscale(a) => Filter::Grayscale(finite_or(a, 0.0)),
                Filter::Blur(sigma) => Filter::Blur(blur_sigma(sigma)),
            };
        }
        self
    }

    pub(crate) fn blur(&self) -> Option<f32> {
        self.iter().find_map(|f| match *f {
            Filter::Blur(sigma) => Some(sigma),
            _ => None,
        })
    }

    /// Pose blur replaces the first blur in the filter list, or appends one.
    pub(crate) fn set_blur(&mut self, sigma: f32) {
        let blur = Filter::Blur(blur_sigma(sigma));
        if let Some(i) = self.iter().position(|f| matches!(f, Filter::Blur(_))) {
            if let Some(f) = self.get_mut(i) {
                *f = blur;
            }
        } else {
            self.push(blur);
        }
    }
}

impl Convert<Option<MaskImage>> for LinearGradient {
    fn convert(self) -> Option<MaskImage> {
        Some(MaskImage::Linear(self))
    }
}

impl Convert<Option<MaskImage>> for ScrollFade {
    fn convert(self) -> Option<MaskImage> {
        Some(MaskImage::ScrollFade(self))
    }
}

/// Paint beyond a solid box: a gradient background, a mask and filters over
/// the node's painting.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Effects {
    /// Image painted above the solid background, when supplied.
    pub background_image: Option<BackgroundImage>,
    /// Alpha mask applied to the node's painting and its children.
    pub mask: Option<MaskImage>,
    /// Filter functions applied to the subtree in sequence.
    pub filters: Filters,
}

impl Effects {
    gui_api!(
        /// Set [`background_image`](Self::background_image).
        background_image: Option<BackgroundImage> => [],
        /// Set [`mask`](Self::mask).
        mask: Option<MaskImage> => [],
    );

    /// Set [`filters`](Self::filters), using identity values for non-finite inputs.
    #[must_use]
    pub fn filters(mut self, value: Filters) -> Self {
        self.filters = value.normalized();
        self
    }
}

/// The generic family a [`FontFamily`] ends in, as CSS names them; what
/// none of its named fonts has falls back to it, then per script.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GenericFamily {
    /// Fall back to a face without serifs.
    SansSerif,
    /// Fall back to a face with serifs.
    Serif,
    /// Fall back to a fixed-advance face.
    Monospace,
    /// Use the platform's interface font.
    SystemUi,
}

/// A font stack, CSS `font-family`: fonts by name, first to last, then a
/// generic family. `gui` bundles Inter and Geist Mono ([`Self::INTER`],
/// [`Self::GEIST_MONO`]); which of them is a design system's "sans" or
/// "mono" is the design system's to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct FontFamily {
    /// Preferred named faces, searched in order.
    pub names: &'static [&'static str],
    /// Fallback class used after the named faces.
    pub generic: GenericFamily,
}

impl FontFamily {
    gui_api!(
        /// Set [`names`](Self::names).
        names: &'static [&'static str] => [const],
        /// Set [`generic`](Self::generic).
        generic: GenericFamily => [const],
    );
}

impl FontFamily {
    /// The bundled Inter, then `sans-serif` (CSS `"Inter", sans-serif`).
    /// The root's family.
    pub const INTER: Self = Self {
        names: &[crate::text::SANS],
        generic: GenericFamily::SansSerif,
    };
    /// The bundled Geist Mono, then `monospace` (CSS `"Geist Mono", monospace`).
    pub const GEIST_MONO: Self = Self {
        names: &[crate::text::MONO],
        generic: GenericFamily::Monospace,
    };

    /// `names`, then `generic`.
    #[must_use]
    pub const fn new(names: &'static [&'static str], generic: GenericFamily) -> Self {
        Self { names, generic }
    }
}

impl Default for FontFamily {
    fn default() -> Self {
        Self::INTER
    }
}

/// Alignment of each line inside a paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TextAlign {
    /// The side lines start from: left, or right under [`Direction::Rtl`]
    /// (CSS `start`, the initial value).
    #[default]
    Start,
    /// The side lines end on (CSS `end`).
    End,
    /// Align against the physical left edge.
    Left,
    /// Center each line horizontally.
    Center,
    /// Align against the physical right edge.
    Right,
}

/// The inline direction (CSS `direction`, set by HTML's `dir`): which way
/// text, flex rows, grid columns and horizontal overflow run. A node
/// that sets none takes its parent's: the one property that flows to every
/// node (ADR-0004, ADR-0022).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Direction {
    /// Lay out in left-to-right reading order.
    #[default]
    Ltr,
    /// Lay out in right-to-left reading order.
    Rtl,
}

/// How wrapped text chooses its line breaks (CSS `text-wrap`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum WrapStyle {
    /// Each line takes all the words that fit.
    #[default]
    Auto,
    /// Lines of even width, as narrow as their count allows (`balance`).
    Balance,
    /// No last line of a single word (`pretty`).
    Pretty,
}

/// Line height: a multiple of the font size or an absolute size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    /// Line height as a multiple of font size.
    Relative(f32),
    /// Fixed line height in logical pixels.
    Px(f32),
}

impl Convert<LineHeight> for f32 {
    /// Pixels.
    fn convert(self) -> LineHeight {
        LineHeight::Px(self)
    }
}

/// Display casing applied before shaping. Editing uses source text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextCase {
    /// Display the source spelling.
    #[default]
    None,
    /// Uppercase the text.
    Upper,
    /// Lowercase the text.
    Lower,
    /// Titlecase word initials.
    Capitalize,
}

/// The type of text a container provides (ADR-0022's `ContentStyle::text`):
/// each field it sets is its subtree's, `None` leaves the enclosing
/// provider's. Only paragraphs and text fields read it.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct TextStyle {
    /// Display casing. An absent value inherits the enclosing provider.
    pub case: Option<TextCase>,
    /// Override the inherited font size in logical pixels.
    pub size: Option<f32>,
    /// Override the inherited line spacing.
    pub line_height: Option<LineHeight>,
    /// Requested font weight, on the CSS numeric scale.
    pub weight: Option<u16>,
    /// Override the inherited font search order.
    pub family: Option<FontFamily>,
    /// Override the inherited paragraph alignment.
    pub align: Option<TextAlign>,
    /// Keep the text on one line.
    pub nowrap: Option<bool>,
    /// Cut overflowing text with an ellipsis (implies one line).
    pub truncate: Option<bool>,
    /// Choose the italic or upright face for this span of content.
    pub italic: Option<bool>,
    /// Declare an underline at this box.
    pub underline: Option<bool>,
    /// How far below the baseline an underline sits (`underline-offset-*`);
    /// `None` leaves a gap of half the line's thickness, as CSS's `auto`.
    pub underline_offset: Option<f32>,
    /// Declare a strike through the text at this box.
    pub line_through: Option<bool>,
    /// Letter spacing in em.
    pub tracking: Option<f32>,
    /// Digits of one width (`tabular-nums`, OpenType `tnum`). ADR-0005's
    /// inherited property is this field of the provided text style.
    pub tabular_nums: Option<bool>,
    /// Show at most this many lines, the last ending in an ellipsis.
    pub line_clamp: Option<u16>,
    /// How wrapped lines are chosen (`text-wrap`).
    pub wrap_style: Option<WrapStyle>,
}

impl TextStyle {
    gui_api!(
        /// Set the inherited display casing.
        case: Option<TextCase> => [const],
        /// Set [`size`](Self::size).
        size: Option<f32> => [const],
        /// Set [`line_height`](Self::line_height).
        line_height: Option<LineHeight> => [const],
        /// Set [`weight`](Self::weight).
        weight: Option<u16> => [const],
        /// Set [`family`](Self::family).
        family: Option<FontFamily> => [const],
        /// Set [`align`](Self::align).
        align: Option<TextAlign> => [const],
        /// Set [`nowrap`](Self::nowrap).
        nowrap: Option<bool> => [const],
        /// Set [`truncate`](Self::truncate).
        truncate: Option<bool> => [const],
        /// Set [`italic`](Self::italic).
        italic: Option<bool> => [const],
        /// Set [`underline`](Self::underline).
        underline: Option<bool> => [const],
        /// Set [`underline_offset`](Self::underline_offset).
        underline_offset: Option<f32> => [const],
        /// Set [`line_through`](Self::line_through).
        line_through: Option<bool> => [const],
        /// Set [`tracking`](Self::tracking).
        tracking: Option<f32> => [const],
        /// Set [`tabular_nums`](Self::tabular_nums).
        tabular_nums: Option<bool> => [const],
        /// Set [`line_clamp`](Self::line_clamp).
        line_clamp: Option<u16> => [const],
        /// Set [`wrap_style`](Self::wrap_style).
        wrap_style: Option<WrapStyle> => [const],
    );
}

/// What a container provides to the content of its subtree (ADR-0022,
/// research §7.10): the colour, the type of text and the size of icons,
/// as Compose's `ProvideContentColorTextStyle` and Flutter's
/// `DefaultTextStyle` with `IconTheme` do. It is not CSS inheritance:
/// - only a paragraph, a text field and an icon read it, and only for what
///   they do not set themselves; a span reads its paragraph's;
/// - a box reads nothing of it but its colour, as `currentColor`
///   ([`StopColor::Current`], a scroll container's thumb), and its type
///   for the `ch` unit;
/// - nothing else flows down the tree but [`Direction`], which layout
///   reads at every node.
///
/// A node's [`Style::content`] is what it provides: each field it sets
/// replaces the enclosing provider's for its subtree, and `None` leaves
/// it. The colour is read where the reader paints and the type where it
/// lays out: a container whose colour changes on hover repaints its text
/// and icons and lays out nothing.
///
/// Research §7.10 drew it as fields that are always set, a provider
/// writing `ContentStyle { color, ..content() }` with `content()` read in
/// render. Here the provider sets only what it changes and the retained
/// tree merges it field by field, where the node resolves; the reasons
/// are in §7.10's "Gộp theo field" note:
/// - an element is a value built apart from the tree it goes into (a
///   child often before its container), so in render there is no
///   enclosing provider to read;
/// - a read in render would subscribe the render to the enclosing
///   provider, so a hover colour or a theme switch above would render the
///   instance again instead of repainting its text;
/// - the merge is the references' own: Compose's `ProvideTextStyle` and
///   `ProvideContentColorTextStyle` provide `LocalTextStyle.current.merge`,
///   Flutter's `DefaultTextStyle.merge` and `IconTheme.merge` take the
///   enclosing value for each field they leave null.
///
/// What keeps it from being CSS's `inherit` is that one typed struct is
/// provided by a container that says so, and read only by text, icons and
/// `currentColor`; no other property flows down. A colour that is "the
/// enclosing content colour" (`Ink::Content` in `shadcn`) is a provider
/// leaving [`ContentStyle::color`] `None`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ContentStyle {
    /// The colour of text and icons, and CSS's `currentColor`.
    pub color: Option<Color>,
    /// Typography provided to descendant text.
    pub text: TextStyle,
    /// Pattern of the decoration lines declared here. Defaults to solid.
    pub decoration_style: Option<DecorationStyle>,
    /// Tint of the decoration lines declared here. Defaults to this box's text colour.
    pub decoration_color: Option<Color>,
    /// The width and height of an icon that sets no size of its own.
    pub icon_size: Option<f32>,
}

impl ContentStyle {
    gui_api!(
        /// Set [`color`](Self::color).
        color: Option<Color> => [const],
        /// Set [`text`](Self::text).
        text: TextStyle => [const],
        /// Set the style of the decoration lines this box declares.
        decoration_style: Option<DecorationStyle> => [const],
        /// Set the colour of the decoration lines this box declares.
        decoration_color: Option<Color> => [const],
        /// Set [`icon_size`](Self::icon_size).
        icon_size: Option<f32> => [const],
    );
}

/// Pattern painted along a box's border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BorderStyle {
    /// A continuous border.
    #[default]
    Solid,
    /// A row of dashes.
    Dashed,
    /// A row of round dots.
    Dotted,
}

/// Pattern of an underline or line-through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DecorationStyle {
    /// A continuous line.
    #[default]
    Solid,
    /// A row of dots.
    Dotted,
    /// A row of dashes.
    Dashed,
    /// A repeating wave whose phase starts with the line.
    Wavy,
}

/// The decoration lines one box declares, as that box (CSS's decorating
/// box) draws them over all it holds, whatever the text under it is
/// styled: in that box's colour, by that box's font (a line-through sits
/// by its ascent, a line is as thick as its size makes it) and (an
/// underline) at that box's offset.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextDecoration {
    /// Lines painted from this decoration declaration.
    pub lines: DecorationLines,
    /// Pattern of the line.
    pub style: DecorationStyle,
    /// Explicit decoration colour or the declaring box's text colour.
    pub color: Color,
    /// The declaring box's font: its size (the lines' thickness), and with
    /// its family, weight and slant the ascent a line-through sits by.
    pub size: f32,
    /// Font family used to derive decoration metrics.
    pub family: FontFamily,
    /// Font weight used to select decoration metrics.
    pub weight: u16,
    /// Whether the declaring face is italic.
    pub italic: bool,
    /// How far below the baseline an underline sits; `None` is CSS's `auto`.
    pub offset: Option<f32>,
}

impl TextDecoration {
    gui_api!(
        /// Set [`lines`](Self::lines).
        lines: DecorationLines => [const],
        /// Set the line pattern.
        style: DecorationStyle => [const],
        /// Set [`color`](Self::color).
        color: Color => [const],
        /// Set [`size`](Self::size).
        size: f32 => [const],
        /// Set [`family`](Self::family).
        family: FontFamily => [const],
        /// Set [`weight`](Self::weight).
        weight: u16 => [const],
        /// Set [`italic`](Self::italic).
        italic: bool => [const],
        /// Set [`offset`](Self::offset).
        offset: Option<f32> => [const],
    );
}

/// Which lines a box declares: an underline, a line-through, both or
/// neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct DecorationLines(u8);

impl DecorationLines {
    /// An empty set of decoration lines.
    pub const NONE: Self = Self(0);
    /// Draw a line below the baseline.
    pub const UNDERLINE: Self = Self(1);
    /// Draw a line through the text.
    pub const LINE_THROUGH: Self = Self(2);

    /// The lines `underline` and `line_through` say.
    #[must_use]
    pub const fn of(underline: bool, line_through: bool) -> Self {
        let u = if underline { Self::UNDERLINE.0 } else { 0 };
        let l = if line_through { Self::LINE_THROUGH.0 } else { 0 };
        Self(u | l)
    }

    /// Whether this set includes an underline.
    #[must_use]
    pub const fn underline(self) -> bool {
        self.0 & Self::UNDERLINE.0 != 0
    }

    /// Whether this set includes a line-through.
    #[must_use]
    pub const fn line_through(self) -> bool {
        self.0 & Self::LINE_THROUGH.0 != 0
    }

    /// Whether no decoration lines are selected.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl TextDecoration {
    /// The lines `t` draws when it declares them (none yet).
    #[must_use]
    pub fn of(t: &ResolvedText) -> Self {
        Self::new(t)
    }

    /// Start a decoration using the declaring box’s resolved font and colour.
    #[must_use]
    pub fn new(t: &ResolvedText) -> Self {
        Self {
            lines: DecorationLines::NONE,
            style: DecorationStyle::Solid,
            color: t.color,
            size: t.size,
            family: t.family,
            weight: t.weight,
            italic: t.italic,
            offset: t.underline_offset,
        }
    }

    /// The content whose primary font is this box's: what places its
    /// line-through, in `t`'s other fields.
    #[must_use]
    pub fn font_in(&self, t: &ResolvedText) -> ResolvedText {
        ResolvedText {
            size: self.size,
            family: self.family,
            weight: self.weight,
            italic: self.italic,
            ..t.clone().shape()
        }
    }
}

/// The decorating boxes whose lines a text is drawn with: CSS draws each
/// box's own lines (css-text-decor-3 §2.1), so an underline a node declares
/// inside an underlined container adds a line, it does not take the
/// container's place, however deep the boxes nest.
///
/// A shared chain of boxes, each one box and the chain of boxes enclosing
/// it: cloning is a count, and a chain lives as long as anything holds it,
/// so text keeps its lines however long it goes undrawn. Chains are
/// hash-consed: providing the same box inside the same chain (a tree
/// resolved again) while the chain is held gives the same chain and
/// allocates nothing, so equal chains are the same chain.
#[derive(Clone, Default)]
pub struct TextDecorations(Option<std::sync::Arc<Link>>);

/// One link of a [`TextDecorations`] chain: its box, the chain it is
/// inside (which it holds), and its table's count of links let go.
struct Link {
    deco: TextDecoration,
    parent: TextDecorations,
    dead: &'static std::sync::atomic::AtomicUsize,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.dead.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The shared table's links let go since it was last swept: each leaves
/// an entry that finds nothing, swept once they are many ([`Chains::sweep`]).
static DEAD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// What a link is found by when provided again: its box's fields by their
/// bits, and the chain it is inside by its address (alive, and so not
/// reused, while the link found holds it).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct LinkKey {
    parent: usize,
    lines: DecorationLines,
    style: DecorationStyle,
    color: [u32; 4],
    size: u32,
    family: FontFamily,
    weight: u16,
    italic: bool,
    offset: Option<u32>,
}

impl LinkKey {
    fn of(parent: &TextDecorations, d: &TextDecoration) -> Self {
        let c = d.color;
        Self {
            parent: parent.addr(),
            lines: d.lines,
            style: d.style,
            color: c.to_rgba().map(f32::to_bits),
            size: d.size.to_bits(),
            family: d.family,
            weight: d.weight,
            italic: d.italic,
            offset: d.offset.map(f32::to_bits),
        }
    }
}

/// Every held [`TextDecorations`] link, by what it links. Entries whose
/// link nothing holds are swept once they are half the table (and more
/// than [`Chains::FLOOR`]), however few links are made after: what a view
/// that closed held goes with the next frame's end.
struct Chains {
    found: crate::hash::Map<LinkKey, std::sync::Weak<Link>>,
    /// Its links let go since it was last swept.
    dead: &'static std::sync::atomic::AtomicUsize,
}

static CHAINS: std::sync::LazyLock<std::sync::Mutex<Chains>> = std::sync::LazyLock::new(|| {
    std::sync::Mutex::new(Chains {
        found: crate::hash::Map::default(),
        dead: &DEAD,
    })
});

fn chains() -> std::sync::MutexGuard<'static, Chains> {
    CHAINS.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Chains {
    /// Entries let go that are kept unswept, however small the table.
    const FLOOR: usize = 64;

    /// Sweep the entries whose link was let go, when they are many: half
    /// the table, and past [`Self::FLOOR`]. Allocates nothing. Not while a
    /// fork is open on this thread (ADR-0028: the table is Shared, so a
    /// fork leaves it and its count as it found them, but for the links it
    /// made); the next live sweep takes what was let go meanwhile.
    fn sweep(&mut self) {
        use std::sync::atomic::Ordering;
        if crate::engine::forking() {
            return;
        }
        let dead = self.dead.load(Ordering::Relaxed);
        if dead <= Self::FLOOR || dead.saturating_mul(2) < self.found.len() {
            return;
        }
        // Links let go while it sweeps count toward the next sweep.
        self.dead.fetch_sub(dead, Ordering::Relaxed);
        self.found.retain(|_, w| w.strong_count() > 0);
    }

    /// The chain of box `d` inside `parent`: the one held, or a new one.
    fn push(&mut self, parent: &TextDecorations, d: TextDecoration) -> TextDecorations {
        let key = LinkKey::of(parent, &d);
        if let Some(link) = self.found.get(&key).and_then(std::sync::Weak::upgrade) {
            return TextDecorations(Some(link));
        }
        self.sweep();
        let link = std::sync::Arc::new(Link {
            deco: d,
            parent: parent.clone(),
            dead: self.dead,
        });
        self.found.insert(key, std::sync::Arc::downgrade(&link));
        TextDecorations(Some(link))
    }
}

impl TextDecorations {
    /// No line.
    pub const NONE: Self = Self(None);

    /// The one box `d`.
    #[must_use]
    pub fn one(d: TextDecoration) -> Self {
        let mut all = Self::NONE;
        all.push(d);
        all
    }

    /// Add the lines of a box inside the ones held (none when it declares none).
    pub fn push(&mut self, d: TextDecoration) {
        if d.lines.is_empty() {
            return;
        }
        *self = chains().push(self, d);
    }

    /// Whether there are no decorations to paint.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    fn addr(&self) -> usize {
        self.0.as_ref().map_or(0, |l| std::sync::Arc::as_ptr(l).addr())
    }

    /// The boxes, innermost first.
    fn walk(&self) -> impl Iterator<Item = &TextDecoration> {
        std::iter::successors(self.0.as_deref(), |l| l.parent.0.as_deref()).map(|l| &l.deco)
    }

    /// Write the boxes into `out`, outermost first (its room is kept: a
    /// paragraph drawn again allocates nothing).
    pub fn collect(&self, out: &mut Vec<TextDecoration>) {
        out.clear();
        out.extend(self.walk().copied());
        out.reverse();
    }

    /// The boxes, outermost first.
    #[must_use]
    pub fn to_vec(&self) -> Vec<TextDecoration> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    /// Whether any box draws an underline.
    #[must_use]
    pub fn underline(&self) -> bool {
        self.walk().any(|d| d.lines.underline())
    }

    /// Whether any box draws a line-through.
    #[must_use]
    pub fn line_through(&self) -> bool {
        self.walk().any(|d| d.lines.line_through())
    }

    /// Sweep what links let go left in the table, when it is much of it:
    /// called at each frame's end, so a table no link is made in after a
    /// view closes lets that view's go.
    pub(crate) fn sweep() {
        chains().sweep();
    }
}

impl PartialEq for TextDecorations {
    fn eq(&self, other: &Self) -> bool {
        self.addr() == other.addr()
    }
}

impl Eq for TextDecorations {}

impl std::hash::Hash for TextDecorations {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.addr().hash(state);
    }
}

impl std::fmt::Debug for TextDecorations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.to_vec()).finish()
    }
}

/// The content a node holds or passes on, every provider above it applied
/// ([`ContentStyle`]), with the node's [`Direction`]: what a paragraph,
/// an icon or a text field is drawn with.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ResolvedText {
    /// Display casing after inheritance.
    pub case: TextCase,
    /// Resolved colour used to draw glyphs.
    pub color: Color,
    /// Resolved font size in logical pixels.
    pub size: f32,
    /// Resolved line height in logical pixels.
    pub line_height: f32,
    /// Weight passed to the font matcher.
    pub weight: u16,
    /// Face search order used for shaping.
    pub family: FontFamily,
    /// Placement of each line within its paragraph.
    pub align: TextAlign,
    /// Base reading direction of the paragraph.
    pub direction: Direction,
    /// Keep the paragraph on a single line.
    pub nowrap: bool,
    /// Ellipsize overflowing single-line text.
    pub truncate: bool,
    /// Whether to request an italic face.
    pub italic: bool,
    /// The lines drawn under and over its text, each as the box that
    /// declares it draws it (the box itself, and those enclosing it).
    pub decorations: TextDecorations,
    /// How far below the baseline an underline this box declares sits.
    pub underline_offset: Option<f32>,
    /// Additional spacing between letters, in em.
    pub tracking: f32,
    /// Request equal-width digits when the face supports them.
    pub tabular_nums: bool,
    /// Maximum number of visible lines before ellipsizing.
    pub line_clamp: Option<u16>,
    /// Line-breaking strategy for wrapped paragraphs.
    pub wrap_style: WrapStyle,
    /// Width and height of an icon that sets no size of its own.
    pub icon_size: f32,
    /// How the one line of a single line input is sized: none of any other text.
    pub(crate) input_line: Option<InputLine>,
}

/// The line of a single line input (D529), as Blink sizes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InputLine {
    /// Device pixels per logical pixel: its font's metrics and its baseline are whole device pixels.
    pub scale: f32,
    /// It is as tall as its font asks (`line-height: normal`), not as its style says.
    pub normal: bool,
}

impl InputLine {
    /// The line of an input whose `height` its style asks for, in the text `t`, at `scale` (zero: one). The rule is
    /// Blink's `TextControlInnerEditorElement::CreateInnerEditorStyle`: the font's own line where the style names a
    /// height that is a percentage or longer than the line, or the line is no taller than the font size. An input of
    /// `auto` height keeps the style's line, stretched or not.
    pub(crate) fn of(t: &ResolvedText, height: Length, scale: f32) -> Self {
        let scale = if scale > 0.0 { scale } else { 1.0 };
        // Blink's computed line height is a whole number of device pixels.
        let line = (t.line_height * scale).trunc();
        let normal = t.size * scale >= line
            || match height {
                Length::Auto | Length::FitContent => false,
                Length::Px(h) => h * scale > line,
                Length::Fraction(_) | Length::Calc { .. } => true,
            };
        Self { scale, normal }
    }
}

impl ResolvedText {
    gui_api!(
        /// Set the resolved display casing.
        case: TextCase => [const],
        /// Set [`color`](Self::color).
        color: Color => [const],
        /// Set [`size`](Self::size).
        size: f32 => [const],
        /// Set [`line_height`](Self::line_height).
        line_height: f32 => [const],
        /// Set [`weight`](Self::weight).
        weight: u16 => [const],
        /// Set [`family`](Self::family).
        family: FontFamily => [const],
        /// Set [`align`](Self::align).
        align: TextAlign => [const],
        /// Set [`direction`](Self::direction).
        direction: Direction => [const],
        /// Set [`nowrap`](Self::nowrap).
        nowrap: bool => [const],
        /// Set [`truncate`](Self::truncate).
        truncate: bool => [const],
        /// Set [`italic`](Self::italic).
        italic: bool => [const],
        /// Set [`decorations`](Self::decorations).
        decorations: TextDecorations => [],
        /// Set [`underline_offset`](Self::underline_offset).
        underline_offset: Option<f32> => [const],
        /// Set [`tracking`](Self::tracking).
        tracking: f32 => [const],
        /// Set [`tabular_nums`](Self::tabular_nums).
        tabular_nums: bool => [const],
        /// Set [`line_clamp`](Self::line_clamp).
        line_clamp: Option<u16> => [const],
        /// Set [`wrap_style`](Self::wrap_style).
        wrap_style: WrapStyle => [],
        /// Set [`icon_size`](Self::icon_size).
        icon_size: f32 => [],
    );
}

impl ResolvedText {
    /// The root's content: 16px/24px normal weight.
    #[must_use]
    pub fn root(color: Color) -> Self {
        Self::new(color)
    }

    /// Resolve the root font and paragraph settings with this foreground colour.
    #[must_use]
    pub fn new(color: Color) -> Self {
        Self {
            color,
            size: 16.0,
            line_height: 24.0,
            weight: 400,
            family: FontFamily::INTER,
            align: TextAlign::Start,
            direction: Direction::Ltr,
            nowrap: false,
            truncate: false,
            italic: false,
            decorations: TextDecorations::NONE,
            underline_offset: None,
            tracking: 0.0,
            case: TextCase::None,
            tabular_nums: false,
            line_clamp: None,
            wrap_style: WrapStyle::Auto,
            // Lucide's own 24-unit grid drawn at 16px.
            icon_size: 16.0,
            input_line: None,
        }
    }

    /// This text as it is laid out while being edited (a focused field,
    /// its caret active): never cut short, as Chrome drops a focused
    /// input's ellipsis and shows the text the caret moves through. Neither
    /// `text-overflow` nor a line clamp applies; the field scrolls instead.
    #[must_use]
    pub fn editing(self) -> Self {
        Self {
            truncate: false,
            line_clamp: None,
            ..self
        }
    }

    /// The alignment on the page: `Start` and `End` resolved by the direction.
    #[must_use]
    pub fn physical_align(&self) -> TextAlign {
        match (self.align, self.direction) {
            (TextAlign::Start, Direction::Ltr) | (TextAlign::End, Direction::Rtl) => TextAlign::Left,
            (TextAlign::Start, Direction::Rtl) | (TextAlign::End, Direction::Ltr) => TextAlign::Right,
            (other, _) => other,
        }
    }

    /// This content with what `own` provides in place of its fields; the
    /// direction stays (it is not content), and so does an underline or a
    /// line-through, which `own` can add but not take off (CSS's
    /// decorations propagate to all a box holds).
    #[must_use]
    pub fn provide(&self, own: &ContentStyle) -> Self {
        let t = &own.text;
        let size = t.size.unwrap_or(self.size);
        // A new font size without a new line height keeps the enclosing ratio.
        let line_height = match t.line_height {
            Some(LineHeight::Px(px)) => px,
            Some(LineHeight::Relative(r)) => r * size,
            None if t.size.is_some() => size * (self.line_height / self.size.max(1.0)),
            None => self.line_height,
        };
        let underline_offset = t.underline_offset.or(self.underline_offset);
        let mut out = Self {
            color: own.color.unwrap_or(self.color),
            size,
            line_height,
            weight: t.weight.unwrap_or(self.weight),
            family: t.family.unwrap_or(self.family),
            align: t.align.unwrap_or(self.align),
            direction: self.direction,
            nowrap: t.nowrap.unwrap_or(self.nowrap),
            truncate: t.truncate.unwrap_or(self.truncate),
            italic: t.italic.unwrap_or(self.italic),
            decorations: self.decorations.clone(),
            underline_offset,
            tracking: t.tracking.unwrap_or(self.tracking),
            case: t.case.unwrap_or(self.case),
            tabular_nums: t.tabular_nums.unwrap_or(self.tabular_nums),
            line_clamp: t.line_clamp.or(self.line_clamp),
            wrap_style: t.wrap_style.unwrap_or(self.wrap_style),
            icon_size: own.icon_size.unwrap_or(self.icon_size),
            input_line: None,
        };
        // CSS draws a decoration by the box that declares it (its
        // decorating box) over all that box holds: in its colour, by its
        // font, at its offset; a descendant can neither take it off nor
        // restyle it, and one it declares itself is drawn besides.
        out.decorations.push(out.declares(own));
        out
    }

    /// The lines `own` declares (none, or an underline, a line-through or
    /// both), drawn as this content draws them.
    #[must_use]
    pub fn declares(&self, own: &ContentStyle) -> TextDecoration {
        TextDecoration {
            lines: DecorationLines::of(own.text.underline == Some(true), own.text.line_through == Some(true)),
            style: own.decoration_style.unwrap_or_default(),
            color: own.decoration_color.unwrap_or(self.color),
            ..TextDecoration::of(self)
        }
    }

    /// What of it shapes and lays out text: the fields only paint reads
    /// (colour, underline, line-through) taken out. Two contents of one
    /// shape lay out alike.
    #[must_use]
    pub fn shape(self) -> Self {
        Self {
            color: Color::TRANSPARENT,
            decorations: TextDecorations::NONE,
            underline_offset: None,
            ..self
        }
    }

    /// This content with an underline it declares itself added: drawn in
    /// its colour, by its font, at its offset.
    #[must_use]
    pub fn underlined(self) -> Self {
        self.declaring(DecorationLines::UNDERLINE)
    }

    /// This content with a line-through it declares itself added.
    #[must_use]
    pub fn struck(self) -> Self {
        self.declaring(DecorationLines::LINE_THROUGH)
    }

    fn declaring(mut self, lines: DecorationLines) -> Self {
        self.decorations.push(TextDecoration {
            lines,
            ..TextDecoration::of(&self)
        });
        self
    }

    /// The decorations an enclosing box declared, let go: what an atomic
    /// inline or an out-of-flow box (`position: absolute`) gets, as CSS
    /// propagates decorations to neither (css-text-decor-3 §2.1).
    #[must_use]
    pub fn undecorated(self) -> Self {
        Self {
            decorations: TextDecorations::NONE,
            ..self
        }
    }

    /// The fields only paint reads, from `paint`; the rest from `self`.
    #[must_use]
    pub fn painted_as(self, paint: &Self) -> Self {
        Self {
            color: paint.color,
            decorations: paint.decorations.clone(),
            underline_offset: paint.underline_offset,
            ..self
        }
    }
}

/// The point a node scales and turns about (`transform-origin`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Origin {
    /// Against the node's own border box (`origin-top` is `[50%, 0]`).
    At([Calc; 2]),
    /// The edge facing the anchor of the layer the node is in, lined up as
    /// the layer is (reka's `--reka-popper-transform-origin`); the centre
    /// outside an anchored layer.
    Anchor,
}

impl Origin {
    /// `origin-center`, the default.
    pub const CENTER: Self = Self::At([Calc::fraction(0.5), Calc::fraction(0.5)]);
    /// `origin-top`.
    pub const TOP: Self = Self::At([Calc::fraction(0.5), Calc::fraction(0.0)]);

    pub(crate) const fn finite(self) -> Self {
        match self {
            Self::At([x, y]) => Self::At([x.finite(), y.finite()]),
            Self::Anchor => Self::Anchor,
        }
    }
}

/// CSS's individual transforms: where a node's painting moves, how much it
/// scales and how far it turns, about [`Origin`]. Hit testing uses the
/// transform of the presented frame. A transform with no inverse
/// cannot take the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Transform {
    /// `translate`: against the node's own border box.
    pub translate: [Calc; 2],
    /// Pixels toward the anchor of the layer the node is in, on whichever
    /// side the layer opened: tw-animate's `slide-in-from-*` under reka's
    /// `data-side`.
    pub toward_anchor: f32,
    /// Uniform scale applied about the transform origin.
    pub scale: f32,
    /// Local X scale about the origin, multiplied by the uniform scale.
    pub scale_x: f32,
    /// Local Y scale about the origin, multiplied by the uniform scale.
    pub scale_y: f32,
    /// Degrees, clockwise.
    pub rotate: f32,
    /// Pivot for rotating and scaling the box.
    pub origin: Origin,
}

impl Transform {
    const fn finite(self) -> Self {
        Self {
            translate: [self.translate[0].finite(), self.translate[1].finite()],
            toward_anchor: finite_or(self.toward_anchor, 0.0),
            scale: finite_or(self.scale, 1.0),
            scale_x: finite_or(self.scale_x, 1.0),
            scale_y: finite_or(self.scale_y, 1.0),
            rotate: finite_or(self.rotate, 0.0),
            origin: self.origin.finite(),
        }
    }

    gui_api!(
        /// Set [`translate`](Self::translate).
        translate: [Calc; 2] => [const],
        /// Set [`toward_anchor`](Self::toward_anchor).
        toward_anchor: f32 => [const],
        /// Set [`scale`](Self::scale).
        scale: f32 => [const],
        /// Set [`scale_x`](Self::scale_x).
        scale_x: f32 => [const],
        /// Set [`scale_y`](Self::scale_y).
        scale_y: f32 => [const],
        /// Set [`rotate`](Self::rotate).
        rotate: f32 => [const],
        /// Set [`origin`](Self::origin).
        origin: Origin => [const],
    );
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            translate: [Calc::default(); 2],
            toward_anchor: 0.0,
            scale: 1.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotate: 0.0,
            origin: Origin::CENTER,
        }
    }
}

impl Transform {
    /// How far the node's box moves, given its size and how its layer was placed.
    #[must_use]
    pub(crate) fn offset(&self, size: (f32, f32), placed: Option<Placement>) -> (f32, f32) {
        let (mut x, mut y) = (
            finite_or(self.translate[0].finite().resolve(size.0, 0.0), 0.0),
            finite_or(self.translate[1].finite().resolve(size.1, 0.0), 0.0),
        );
        let d = finite_or(self.toward_anchor, 0.0);
        match placed.map(|p| p.side) {
            Some(Side::Bottom) => y -= d,
            Some(Side::Top) => y += d,
            Some(Side::Right) => x -= d,
            Some(Side::Left) => x += d,
            None => {}
        }
        (x, y)
    }

    /// The scale and turn to paint a node of `bounds` with.
    #[must_use]
    pub(crate) fn painted(&self, bounds: crate::geometry::Bounds, placed: Option<Placement>) -> Painted {
        let origin = match (self.origin.finite(), placed) {
            (Origin::At([x, y]), _) => (x.resolve(bounds.width, 0.0), y.resolve(bounds.height, 0.0)),
            (Origin::Anchor, Some(p)) => p.facing(bounds.width, bounds.height),
            (Origin::Anchor, None) => (bounds.width * 0.5, bounds.height * 0.5),
        };
        Painted {
            scale: finite_or(self.scale, 1.0),
            scale_x: finite_or(self.scale_x, 1.0),
            scale_y: finite_or(self.scale_y, 1.0),
            rotate: finite_or(self.rotate, 0.0),
            origin: (finite_or(origin.0, 0.0), finite_or(origin.1, 0.0)),
        }
    }
}

/// A node's scale and turn as painted, about `origin`, in pixels from the
/// top-left corner of its border box.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Painted {
    /// Resolved uniform scale about the pivot.
    pub scale: f32,
    /// Resolved horizontal scale factor, multiplied by the uniform scale.
    pub scale_x: f32,
    /// Resolved vertical scale factor, multiplied by the uniform scale.
    pub scale_y: f32,
    /// Clockwise rotation in degrees.
    pub rotate: f32,
    /// Pivot in logical pixels relative to the border-box origin.
    pub origin: (f32, f32),
}

impl Painted {
    /// Paints as laid out.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        paints_as_identity(self.scales(), self.rotate)
    }

    pub(crate) fn scales(&self) -> (f32, f32) {
        (
            finite_or(self.scale * self.scale_x, 1.0),
            finite_or(self.scale * self.scale_y, 1.0),
        )
    }
}

/// Whether a scale and rotation paint exactly as laid out, for any pivot.
pub(crate) fn paints_as_identity(scale: (f32, f32), rotate: f32) -> bool {
    (scale.0 - 1.0).abs() < 1e-4 && (scale.1 - 1.0).abs() < 1e-4 && rotate.rem_euclid(360.0) < 1e-4
}

/// How a flex item grows and shrinks, and from what size (CSS `flex`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flex {
    /// Relative share of positive free space.
    pub grow: f32,
    /// Scaled shrink weight when flex items exceed the available size.
    pub shrink: f32,
    /// Initial main-axis size before distributing free space.
    pub basis: Length,
}

impl Flex {
    /// CSS `flex: auto`: `1 1 auto`.
    pub const AUTO: Self = Self {
        grow: 1.0,
        shrink: 1.0,
        basis: Length::Auto,
    };
    /// CSS `flex: none`: `0 0 auto`.
    pub const NONE: Self = Self {
        grow: 0.0,
        shrink: 0.0,
        basis: Length::Auto,
    };

    /// CSS `flex: <grow>`: `grow 1 0%` (`flex: 1` is `Flex::grow(1.0)`).
    #[must_use]
    pub const fn grow(grow: f32) -> Self {
        Self {
            grow,
            shrink: 1.0,
            basis: Length::Fraction(0.0),
        }
    }
}

/// Which way a grid places items that name no line (`grid-auto-flow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GridAutoFlow {
    /// Fill each row before starting another row.
    #[default]
    Row,
    /// Fill each column before starting another column.
    Column,
}

/// Everything about one node's box: layout, paint and the content it provides.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Style {
    /// CSS algorithm used to lay out this node's children.
    pub display: Display,
    /// Inline-level (`inline-flex`, `inline-block`): in block flow the box
    /// shrinks to fit its content instead of filling the line.
    pub inline: bool,
    /// Whether the node participates in its parent's normal flow.
    pub position: Position,
    /// Insets for scroll-relative positioning in normal flow.
    pub sticky: Sticky,
    /// Offsets from the physical sides of the containing block.
    pub inset: Edges<Length>,
    /// Preferred horizontal size before applying constraints.
    pub width: Length,
    /// Preferred vertical size before applying constraints.
    pub height: Length,
    /// Lower bound on the used width.
    pub min_width: Length,
    /// Lower bound on the used height.
    pub min_height: Length,
    /// Upper bound on the used width.
    pub max_width: Length,
    /// Upper bound on the used height.
    pub max_height: Length,
    /// Preferred width divided by height for aspect-dependent sizing.
    pub aspect_ratio: Option<f32>,
    /// Space outside the border on each physical side.
    pub margin: Edges<Length>,
    /// `margin-inline-start` (`ms-*`): the left margin, or the right one
    /// under [`Direction::Rtl`]; it wins over the physical side it lands on.
    pub margin_start: Option<Length>,
    /// `margin-inline-end` (`me-*`).
    pub margin_end: Option<Length>,
    /// Space between the border and content on each physical side.
    pub padding: Edges<f32>,
    /// Thickness of each physical border in logical pixels.
    pub border_widths: Edges<f32>,
    /// Main axis and ordering for flex children.
    pub flex_direction: FlexDirection,
    /// Whether flex items can wrap onto additional lines.
    pub flex_wrap: bool,
    /// Share of positive free space assigned to this flex item.
    pub flex_grow: f32,
    /// Weight for reducing this flex item's size when space is short.
    pub flex_shrink: f32,
    /// Main-axis size used to begin flex distribution.
    pub flex_basis: Length,
    /// Default alignment for items on the cross or block axis.
    pub align_items: Option<Align>,
    /// Override the container's alignment for this item.
    pub align_self: Option<Align>,
    /// Default inline-axis alignment of grid items.
    pub justify_items: Option<Align>,
    /// Override inline-axis alignment for this grid item.
    pub justify_self: Option<Align>,
    /// Distribution of free space on the flex main or grid inline axis.
    pub justify_content: Option<Justify>,
    /// Distribution of free space between flex lines or grid rows.
    pub align_content: Option<Justify>,
    /// Space between rows (`gap-y`).
    pub row_gap: f32,
    /// Space between columns (`gap-x`).
    pub column_gap: f32,
    /// Track sizes for explicitly declared grid columns.
    pub grid_columns: Tracks,
    /// Track sizes for explicitly declared grid rows.
    pub grid_rows: Tracks,
    /// Sizing pattern for implicitly created grid rows.
    pub grid_auto_rows: Tracks,
    /// Direction used to place grid items without explicit tracks.
    pub grid_auto_flow: GridAutoFlow,
    /// Starting line and span of this item on the column axis.
    pub grid_column: GridSpan,
    /// Starting line and span of this item on the row axis.
    pub grid_row: GridSpan,
    /// Treatment of content exceeding the horizontal bounds.
    pub overflow_x: Overflow,
    /// Treatment of content exceeding the vertical bounds.
    pub overflow_y: Overflow,

    /// Solid colour painted behind the node's content.
    pub background: Option<Color>,
    /// Colour painted within the border widths.
    pub border_color: Option<Color>,
    /// Pattern used for all painted border sides.
    /// A patterned side with a negative or non-finite width is omitted.
    pub border_style: BorderStyle,
    /// The outline everything of the node follows: background, border,
    /// ring, shadows, clip, hit testing.
    pub shape: crate::shape::Shape,
    /// Shadows cast from this node's box.
    pub shadows: Shadows,
    /// Additional outline painted around the node.
    pub ring: Option<Ring>,
    /// Decoration beyond the box: an edge bar, an inset layer, a border
    /// over the content, a blurred backdrop.
    pub decoration: crate::shape::Decoration,
    /// How far past its border box the node takes the pointer, per side
    /// (negative: less of it).
    pub hit_slop: Edges<f32>,
    /// Multiplies the alpha of everything this node and its children paint.
    pub opacity: f32,
    /// Pointer shape requested when this node is hit.
    pub cursor: Option<Cursor>,
    /// Where this node's painting moves, scales and turns (`translate`, `scale`, `rotate`).
    pub transform: Transform,
    /// Hidden but still laid out (`invisible`).
    pub invisible: bool,
    /// Gradient, masking and filter operations on this subtree.
    pub effects: Effects,
    /// How it moves: transitions and keyframe animations. Shared, as few
    /// nodes move and every node carries a style: cloning a style to
    /// resolve its bindings copies a pointer.
    pub motion: Option<Rc<MotionStyle>>,
    /// A scroll container shows no scrollbar (`scrollbar-width: none`).
    pub scrollbar_hidden: bool,
    /// An icon's line width in its 24-unit grid (`stroke-width`; lucide's
    /// default is 2). Only an icon reads it.
    pub stroke_width: f32,
    /// A text input's placeholder colour (`::placeholder { color }`);
    /// `None` takes the text colour at half alpha. Only an input reads it.
    pub placeholder_color: Option<Color>,
    /// What a text input paints behind its selected text
    /// (`::selection { background }`); `None` takes the platform's. Only
    /// an input reads it.
    pub selection_color: Option<Color>,
    /// The inline direction of this node and what it holds (`dir`); `None`
    /// takes its parent's.
    pub direction: Option<Direction>,
    /// What it provides to the text and icons of its subtree.
    pub content: ContentStyle,
    /// A table box: set only by `layout::table::table()` (D468 A4), read by
    /// block layout, which then sizes it shrink-to-fit instead of
    /// stretching it. No public setter.
    pub(crate) table: bool,
}

impl Style {
    gui_api!(
        /// Set [`border_widths`](Self::border_widths).
        border_widths: Edges<f32> => [const],
        /// Set the border pattern.
        border_style: BorderStyle => [const],
        /// Set [`shadows`](Self::shadows).
        shadows: Shadows => [],
        /// Set [`decoration`](Self::decoration).
        decoration: crate::shape::Decoration => [],
        /// Set the motion configuration, or clear it to disable motion.
        motion: Option<Rc<MotionStyle>> => [],
        /// Set [`stroke_width`](Self::stroke_width).
        stroke_width: f32 => [const],
        /// Set [`placeholder_color`](Self::placeholder_color).
        placeholder_color: Option<Color> => [const],
        /// Set [`selection_color`](Self::selection_color).
        selection_color: Option<Color> => [const],
        /// Set [`content`](Self::content).
        content: ContentStyle => [],
    );

    /// Set [`transform`](Self::transform), using identity values for non-finite inputs.
    #[must_use]
    pub const fn transform(mut self, value: Transform) -> Self {
        self.transform = value.finite();
        self
    }

    /// Set [`effects`](Self::effects), using identity values for non-finite filter inputs.
    #[must_use]
    pub fn effects(mut self, value: Effects) -> Self {
        self.effects = Effects {
            filters: value.filters.normalized(),
            ..value
        };
        self
    }
}

impl Default for Style {
    fn default() -> Self {
        Self {
            display: Display::Block,
            inline: false,
            position: Position::Relative,
            sticky: Sticky::default(),
            inset: Edges::all(Length::Auto),
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::Auto,
            min_height: Length::Auto,
            max_width: Length::Auto,
            max_height: Length::Auto,
            aspect_ratio: None,
            margin: Edges::all(Length::Px(0.0)),
            margin_start: None,
            margin_end: None,
            padding: Edges::all(0.0),
            border_widths: Edges::all(0.0),
            flex_direction: FlexDirection::Row,
            flex_wrap: false,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Length::Auto,
            align_items: None,
            align_self: None,
            justify_items: None,
            justify_self: None,
            justify_content: None,
            align_content: None,
            row_gap: 0.0,
            column_gap: 0.0,
            grid_columns: Tracks::new(),
            grid_rows: Tracks::new(),
            grid_auto_rows: Tracks::new(),
            grid_auto_flow: GridAutoFlow::Row,
            grid_column: GridSpan::default(),
            grid_row: GridSpan::default(),
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            background: None,
            border_color: None,
            border_style: BorderStyle::Solid,
            shape: crate::shape::Shape::Rect,
            shadows: Shadows::new(),
            ring: None,
            decoration: crate::shape::Decoration::default(),
            hit_slop: Edges::all(0.0),
            opacity: 1.0,
            cursor: None,
            transform: Transform::default(),
            invisible: false,
            effects: Effects::default(),
            motion: None,
            scrollbar_hidden: false,
            stroke_width: 2.0,
            placeholder_color: None,
            selection_color: None,
            direction: None,
            content: ContentStyle::default(),
            table: false,
        }
    }
}

fn align(a: Align) -> ts::AlignItems {
    match a {
        Align::Start => ts::AlignItems::START,
        Align::Center => ts::AlignItems::CENTER,
        Align::End => ts::AlignItems::END,
        Align::Stretch => ts::AlignItems::STRETCH,
        Align::Baseline => ts::AlignItems::BASELINE,
    }
}

fn justify(j: Justify) -> ts::JustifyContent {
    match j {
        Justify::Start => ts::JustifyContent::START,
        Justify::Center => ts::JustifyContent::CENTER,
        Justify::End => ts::JustifyContent::END,
        Justify::Between => ts::JustifyContent::SPACE_BETWEEN,
        Justify::Around => ts::JustifyContent::SPACE_AROUND,
        Justify::Evenly => ts::JustifyContent::SPACE_EVENLY,
        Justify::Stretch => ts::JustifyContent::STRETCH,
    }
}

fn overflow(o: Overflow) -> ts::Overflow {
    match o {
        Overflow::Visible => ts::Overflow::Visible,
        // Hidden, not Clip: like CSS `overflow: hidden`, the box may shrink
        // below its content (a flex item's automatic minimum size is 0).
        Overflow::Hidden => ts::Overflow::Hidden,
        Overflow::Scroll => ts::Overflow::Scroll,
    }
}

impl Style {
    /// Whether this node clips what its children paint.
    #[must_use]
    pub fn clips(&self) -> bool {
        self.overflow_x != Overflow::Visible || self.overflow_y != Overflow::Visible
    }

    /// Whether the decorations an enclosing box declares reach this box's
    /// text: CSS propagates them to in-flow, non-atomic content only, so
    /// neither an atomic inline (`inline`) nor an out-of-flow box
    /// (`position: absolute`) takes them (css-text-decor-3 §2.1).
    #[must_use]
    pub fn takes_decorations(&self) -> bool {
        !self.inline && self.position != Position::Absolute
    }

    /// The content this box holds, within `enclosing` (its parent's): what
    /// it provides applied ([`ResolvedText::provide`]), the enclosing
    /// boxes' decorations let go where CSS stops them
    /// ([`Style::takes_decorations`]).
    #[must_use]
    pub fn content_in(&self, enclosing: &ResolvedText) -> ResolvedText {
        let enclosing = if self.takes_decorations() {
            enclosing.clone()
        } else {
            enclosing.clone().undecorated()
        };
        enclosing.provide(&self.content)
    }

    /// The layout half of this style, as the layout tree keeps it and Taffy
    /// reads it, in the node's inherited `direction`.
    #[must_use]
    pub fn box_style(&self, direction: Direction) -> crate::layout::BoxStyle {
        self.layout_half(direction).settled()
    }

    /// [`Self::box_style`] before its lengths enter the layout domain and
    /// its reads are noted.
    pub(crate) fn layout_half(&self, direction: Direction) -> crate::layout::BoxStyle {
        let mut margin = self.margin;
        let (start, end) = match direction {
            Direction::Ltr => (&mut margin.left, &mut margin.right),
            Direction::Rtl => (&mut margin.right, &mut margin.left),
        };
        if let Some(m) = self.margin_start {
            *start = m;
        }
        if let Some(m) = self.margin_end {
            *end = m;
        }
        use crate::layout::boxstyle::Len;
        let len = |l: Length| Len::from(l);
        crate::layout::BoxStyle {
            width_ignores_content: false,
            table: self.table,
            direction: match direction {
                Direction::Ltr => ts::Direction::Ltr,
                Direction::Rtl => ts::Direction::Rtl,
            },
            display: match self.display {
                Display::Block => ts::Display::Block,
                Display::Flex => ts::Display::Flex,
                Display::Grid => ts::Display::Grid,
                Display::None => ts::Display::None,
            },
            position: match self.position {
                Position::Relative => ts::Position::Relative,
                Position::Absolute => ts::Position::Absolute,
            },
            inset: self.inset.map(len),
            size: ts::Size {
                width: len(self.width),
                height: len(self.height),
            },
            min_size: ts::Size {
                width: len(self.min_width),
                height: len(self.min_height),
            },
            max_size: ts::Size {
                width: len(self.max_width),
                height: len(self.max_height),
            },
            preferred: self.aspect_ratio.and_then(crate::layout::engine::Ratio::new),
            margin: margin.map(len),
            padding: self.padding.map(|v| v),
            border: self.used_border_widths().map(|v| v),
            border_style: self.border_style,
            flex_direction: match self.flex_direction {
                FlexDirection::Row => ts::FlexDirection::Row,
                FlexDirection::Column => ts::FlexDirection::Column,
                FlexDirection::RowReverse => ts::FlexDirection::RowReverse,
                FlexDirection::ColumnReverse => ts::FlexDirection::ColumnReverse,
            },
            flex_wrap: if self.flex_wrap {
                ts::FlexWrap::Wrap
            } else {
                ts::FlexWrap::NoWrap
            },
            flex_grow: self.flex_grow,
            flex_shrink: self.flex_shrink,
            flex_basis: len(self.flex_basis),
            align_items: self.align_items.map_or(ts::AlignItems::NORMAL, align),
            align_self: self.align_self.map(align),
            justify_items: self.justify_items.map_or(ts::AlignItems::NORMAL, align),
            justify_self: self.justify_self.map(align),
            justify_content: self.justify_content.map_or(ts::JustifyContent::NORMAL, justify),
            align_content: self.align_content.map_or(ts::AlignContent::NORMAL, justify),
            gap: ts::Size {
                width: self.column_gap,
                height: self.row_gap,
            },
            grid_template_columns: self.grid_columns.clone(),
            grid_template_rows: self.grid_rows.clone(),
            grid_auto_rows: self.grid_auto_rows.clone(),
            grid_auto_flow: match self.grid_auto_flow {
                GridAutoFlow::Row => ts::GridAutoFlow::Row,
                GridAutoFlow::Column => ts::GridAutoFlow::Column,
            },
            grid_column: self.grid_column.to_taffy(),
            grid_row: self.grid_row.to_taffy(),
            overflow: ts::Point {
                x: overflow(self.overflow_x),
                y: overflow(self.overflow_y),
            },
            reads_parent: ts::Size {
                width: false,
                height: false,
            },
        }
    }

    pub(crate) fn used_border_widths(&self) -> Edges<f32> {
        let w = self.border_widths;
        let used = |width: f32| finite_or(width, 0.0).max(0.0);
        Edges {
            top: used(w.top),
            right: used(w.right),
            bottom: used(w.bottom),
            left: used(w.left),
        }
    }
}

#[cfg(test)]
mod chain_tests {
    use super::*;

    fn line(n: u32) -> TextDecoration {
        TextDecoration {
            lines: DecorationLines::UNDERLINE,
            ..TextDecoration::of(&ResolvedText::root(Color::hex(n)))
        }
    }

    fn colors(d: &TextDecorations) -> Vec<Color> {
        d.to_vec().iter().map(|d| d.color).collect()
    }

    /// A table of its own, counting its own links let go.
    fn table() -> Chains {
        Chains {
            found: crate::hash::Map::default(),
            dead: Box::leak(Box::new(std::sync::atomic::AtomicUsize::new(0))),
        }
    }

    #[test]
    fn chains_are_hash_consed_while_held() {
        let mut c = table();
        let none = TextDecorations::NONE;
        let outer = c.push(&none, line(1));
        let inner = c.push(&outer, line(2));
        assert!(c.push(&none, line(1)) == outer, "the same box in the same chain");
        assert!(c.push(&outer, line(2)) == inner);
        assert!(c.push(&none, line(2)) != inner, "another chain");
        assert_eq!(colors(&inner), [Color::hex(1), Color::hex(2)], "outermost first");
    }

    #[test]
    fn a_held_chain_keeps_its_lines_however_many_come_and_go() {
        let mut c = table();
        let outer = c.push(&TextDecorations::NONE, line(1));
        let held = c.push(&outer, line(2));
        drop(outer);
        // Chains made and let go, as colours animated under a line make.
        for n in 10..20_000 {
            drop(c.push(&TextDecorations::NONE, line(n)));
        }
        assert_eq!(colors(&held), [Color::hex(1), Color::hex(2)], "held, with its parent");
        assert!(
            c.found.len() <= 4 * Chains::FLOOR,
            "what nothing holds is swept: {}",
            c.found.len()
        );
        // Still found while held: providing it again allocates nothing.
        let outer = c.push(&TextDecorations::NONE, line(1));
        assert!(c.push(&outer, line(2)) == held);
    }

    #[test]
    fn a_chain_let_go_is_made_anew_with_the_same_lines() {
        let mut c = table();
        let first = colors(&c.push(&TextDecorations::NONE, line(7)));
        for n in 10..2_000 {
            drop(c.push(&TextDecorations::NONE, line(n)));
        }
        assert_eq!(colors(&c.push(&TextDecorations::NONE, line(7))), first);
    }

    #[test]
    fn what_a_closed_view_held_is_swept_with_no_chain_made_after() {
        // A large view holds 10,000 chains, then closes: no chain is made
        // after it, and the frame's sweep lets its entries go.
        let mut c = table();
        let view: Vec<TextDecorations> = (0..10_000).map(|n| c.push(&TextDecorations::NONE, line(n))).collect();
        assert_eq!(c.found.len(), 10_000);
        let kept = view.first().cloned();
        drop(view);
        c.sweep();
        assert_eq!(c.found.len(), 1, "only the chain still held");
        assert!(kept.is_some_and(|k| colors(&k) == [Color::hex(0)]));
    }
}
