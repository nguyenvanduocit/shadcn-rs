//! The layout half of a node's [`crate::style::Style`], as the retained tree
//! keeps it (ADR-0014): built from the style when the style diff finds a
//! change, compared before anything is dirtied, and read by Taffy's
//! algorithms through its style traits, field by field. It holds Taffy's
//! own compact value types (a length is one word) and nothing a box does
//! not lay out by: no colour, shadow, effect or motion.

use taffy as ts;
use taffy::{
    AlignContent, AlignItems, AlignSelf, BlockContainerStyle, BlockItemStyle, CoreStyle, Dimension, FlexDirection,
    FlexWrap, FlexboxContainerStyle, FlexboxItemStyle, GridAutoFlow, GridContainerStyle, GridItemStyle, GridPlacement,
    GridTemplateArea, JustifyContent, LengthPercentage, LengthPercentageAuto, Line, OofItemStyle, Overflow, Point,
    Rect, Size, TrackSizingFunction,
};

use super::engine;
use super::engine::calc;
use super::engine::{Job, Measure, Node, NodeStyle, PlanChunk, Stats, Token};
use crate::style::{Length, Track};

/// A length as the tree keeps it: Taffy's own compact value holds a
/// pointer (for `calc()`), which no thread but its maker may hold, so the
/// tree keeps this and hands Taffy its value when read. A `calc()` is
/// interned once, when the style is built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    /// Resolve the dimension according to the layout algorithm.
    Auto,
    /// Absolute distance in logical pixels.
    Px(f32),
    /// A fraction of the containing block (`0.5` is 50%).
    Percent(f32),
    /// Fit the intrinsic content within the available space.
    FitContent,
    /// Resolve the interned sum of the length's pixel and relative terms.
    Calc(usize),
}

impl Len {
    /// As Taffy reads a size or flex basis.
    #[must_use]
    #[inline(always)]
    pub fn dimension(self) -> Dimension {
        match self {
            Self::Auto => Dimension::auto(),
            Self::Px(v) => Dimension::length(v),
            Self::Percent(f) => Dimension::percent(f),
            Self::FitContent => Dimension::fit_content(),
            Self::Calc(i) => Dimension::calc(calc::handle(i)),
        }
    }

    /// As Taffy reads a margin, an inset, a min or max size.
    #[must_use]
    #[inline(always)]
    pub fn auto_or_length(self) -> LengthPercentageAuto {
        match self {
            Self::Auto | Self::FitContent => LengthPercentageAuto::auto(),
            Self::Px(v) => LengthPercentageAuto::length(v),
            Self::Percent(f) => LengthPercentageAuto::percent(f),
            Self::Calc(i) => LengthPercentageAuto::calc(calc::handle(i)),
        }
    }

    /// Whether it reads the containing block's size.
    #[must_use]
    pub fn relative(self) -> bool {
        matches!(self, Self::Percent(_) | Self::Calc(_))
    }
}

impl From<Length> for Len {
    fn from(l: Length) -> Self {
        match l {
            Length::Auto => Self::Auto,
            Length::Px(v) => Self::Px(v),
            Length::Fraction(f) => Self::Percent(f),
            Length::FitContent => Self::FitContent,
            // Its value enters the layout domain when it is resolved
            // (`calc::resolve`).
            Length::Calc { fraction, px } => Self::Calc(calc::intern(calc::CalcSum { fraction, px })),
        }
    }
}

#[inline(always)]
fn rect<T: Copy, U>(r: Rect<T>, f: impl Fn(T) -> U) -> Rect<U> {
    Rect {
        left: f(r.left),
        right: f(r.right),
        top: f(r.top),
        bottom: f(r.bottom),
    }
}

gui_api! {
    internal
    /// What a node lays out by.
    #[derive(Clone, Debug, PartialEq)]
    pub struct BoxStyle {
        /// Algorithm used to arrange children of this box.
        pub display: ts::Display,
        /// Whether content contributes zero to intrinsic widths.
        pub(crate) width_ignores_content: bool,
        /// A table box (`layout::table::table()` only, D468 A4): block
        /// layout sizes it shrink-to-fit instead of stretching it
        /// (`BlockItemStyle::is_table`).
        pub(crate) table: bool,
        /// Inline reading direction inherited for layout.
        pub direction: ts::Direction,
        /// Whether the node participates in normal flow.
        pub position: ts::Position,
        /// Distances from the physical edges of the containing block.
        pub inset: Rect<Len>,
        /// Preferred dimensions before applying minimum and maximum constraints.
        pub size: Size<Len>,
        /// Lower bounds on the used dimensions.
        pub min_size: Size<Len>,
        /// Upper bounds on the used dimensions.
        pub max_size: Size<Len>,
        /// Preferred width divided by height for aspect-dependent sizing.
        pub(crate) preferred: Option<super::engine::Ratio>,
        /// Space outside the border edges.
        pub margin: Rect<Len>,
        /// Padding between the border and the content, in logical pixels.
        pub padding: Rect<f32>,
        /// Border thickness on the four physical sides.
        pub border: Rect<f32>,
        /// Border pattern in the source style. The layout tree normalizes this
        /// field because the pattern cannot affect layout.
        pub border_style: crate::style::BorderStyle,
        /// Main axis and order for flex children.
        pub flex_direction: FlexDirection,
        /// Whether flex items can form multiple lines.
        pub flex_wrap: FlexWrap,
        /// Relative share of positive free space for this flex item.
        pub flex_grow: f32,
        /// Shrink weight when the available main size is insufficient.
        pub flex_shrink: f32,
        /// Main-axis size before flex distribution.
        pub flex_basis: Len,
        /// Default cross-axis alignment of the container's items.
        pub align_items: AlignItems,
        /// Cross-axis alignment override for this item.
        pub align_self: Option<AlignSelf>,
        /// Default inline-axis alignment of grid items.
        pub justify_items: AlignItems,
        /// Inline-axis alignment override for this grid item.
        pub justify_self: Option<AlignSelf>,
        /// Distribution of remaining space along the main or grid inline axis.
        pub justify_content: JustifyContent,
        /// Distribution of remaining space between flex lines or grid rows.
        pub align_content: AlignContent,
        /// Horizontal and vertical spacing between tracks.
        pub gap: Size<f32>,
        /// Explicit column sizing functions in declaration order.
        pub grid_template_columns: crate::style::Tracks,
        /// Explicit row sizing functions in declaration order.
        pub grid_template_rows: crate::style::Tracks,
        /// Sizing pattern for automatically created grid rows.
        pub grid_auto_rows: crate::style::Tracks,
        /// Direction of automatic grid placement.
        pub grid_auto_flow: GridAutoFlow,
        /// Grid lines delimiting this item's column placement.
        pub grid_column: Line<GridPlacement<String>>,
        /// Grid lines delimiting this item's row placement.
        pub grid_row: Line<GridPlacement<String>>,
        /// Horizontal and vertical overflow policy.
        pub overflow: Point<Overflow>,
        /// Which axes of the parent's size its percentages read (the cache key,
        /// L3), as [`BoxStyle::settled`] last found.
        pub reads_parent: Size<bool>,
    }
}

impl BoxStyle {
    /// Bring its lengths into the layout domain and note what its values
    /// read: call after changing them. This is where a style's lengths
    /// enter the tree, once per change and off the layout path
    /// (ADR-0055 §7, D460 (1)): one check for the whole style, and the
    /// repair on a cold path.
    #[must_use]
    pub fn settled(mut self) -> Self {
        if !self.lengths_inside() {
            self.bound_lengths();
        }
        self.noted()
    }

    /// Note what its values read, its lengths known to be in the domain.
    fn noted(mut self) -> Self {
        let m = &self.margin;
        self.reads_parent = Size {
            width: self.size.width.relative()
                || self.min_size.width.relative()
                || self.max_size.width.relative()
                || self.inset.left.relative()
                || self.inset.right.relative()
                || [m.top, m.right, m.bottom, m.left].iter().any(|v| v.relative()),
            height: self.size.height.relative()
                || self.min_size.height.relative()
                || self.max_size.height.relative()
                || self.inset.top.relative()
                || self.inset.bottom.relative(),
        };
        self
    }

    /// Whether every length is in the domain: an absolute length within
    /// `±2^25 px`, a percentage of at most 100% (of a basis in the domain,
    /// it stays in it).
    #[inline(always)]
    fn lengths_inside(&self) -> bool {
        let (i, m, s, n, x) = (&self.inset, &self.margin, &self.size, &self.min_size, &self.max_size);
        let (p, b, g) = (&self.padding, &self.border, &self.gap);
        #[rustfmt::skip]
        let lens = [
            i.left, i.right, i.top, i.bottom, m.left, m.right, m.top, m.bottom,
            s.width, s.height, n.width, n.height, x.width, x.height, self.flex_basis,
        ];
        let len = |l: &Len| match *l {
            Len::Px(v) => v.abs() <= engine::EXTENT,
            Len::Percent(f) => f.abs() <= 1.0,
            _ => true,
        };
        #[rustfmt::skip]
        let px = [p.left, p.right, p.top, p.bottom, b.left, b.right, b.top, b.bottom, g.width, g.height];
        let weight = |w: f32| (0.0..=engine::EXTENT).contains(&w);
        let track = |t: &crate::style::Track| match *t {
            crate::style::Track::Px(v) => v.abs() <= engine::EXTENT,
            crate::style::Track::Fr(f) => weight(f),
            _ => true,
        };
        let tracks = [
            &self.grid_template_columns,
            &self.grid_template_rows,
            &self.grid_auto_rows,
        ];
        lens.iter().all(len)
            & px.iter().all(|v| v.abs() <= engine::EXTENT)
            & weight(self.flex_grow)
            & weight(self.flex_shrink)
            & tracks.iter().all(|t| t.iter().all(track))
    }

    /// Each length brought into the domain: an absolute one saturates
    /// (NaN is 0), and a percentage over 100% becomes a `calc()`, which
    /// saturates against its basis when resolved.
    #[cold]
    #[inline(never)]
    fn bound_lengths(&mut self) {
        let len = |l: &mut Len| {
            *l = match *l {
                Len::Px(v) => Len::Px(engine::style_length(v)),
                Len::Percent(f) if !engine::plain_percent(f) => Len::Calc(calc::intern(calc::CalcSum {
                    fraction: engine::style_length(f),
                    px: 0.0,
                })),
                other => other,
            }
        };
        let px = |v: &mut f32| *v = engine::style_length(*v);
        for r in [&mut self.inset, &mut self.margin] {
            for l in [&mut r.left, &mut r.right, &mut r.top, &mut r.bottom] {
                len(l);
            }
        }
        for s in [&mut self.size, &mut self.min_size, &mut self.max_size] {
            len(&mut s.width);
            len(&mut s.height);
        }
        len(&mut self.flex_basis);
        for r in [&mut self.padding, &mut self.border] {
            for v in [&mut r.left, &mut r.right, &mut r.top, &mut r.bottom] {
                px(v);
            }
        }
        px(&mut self.gap.width);
        px(&mut self.gap.height);
        self.flex_grow = engine::style_weight(self.flex_grow);
        self.flex_shrink = engine::style_weight(self.flex_shrink);
        let tracks = [
            &mut self.grid_template_columns,
            &mut self.grid_template_rows,
            &mut self.grid_auto_rows,
        ];
        for list in tracks {
            for t in list.iter_mut() {
                *t = match *t {
                    crate::style::Track::Px(v) => crate::style::Track::Px(engine::style_length(v)),
                    crate::style::Track::Fr(f) => crate::style::Track::Fr(engine::style_weight(f)),
                    other => other,
                };
            }
        }
    }
}

impl Default for BoxStyle {
    /// CSS's initial values, as `crate::style::Style::default()` lays out.
    /// They are constants inside the layout domain (asserted by
    /// `the_default_style_is_inside_the_layout_domain`), so they skip the
    /// check [`BoxStyle::settled`] makes of a style an app built.
    fn default() -> Self {
        crate::style::Style::default()
            .layout_half(crate::style::Direction::Ltr)
            .noted()
    }
}

impl NodeStyle for BoxStyle {
    type Ident = String;
    type Ref<'a> = &'a Self;

    fn view(&self) -> super::engine::StyleView<&Self> {
        super::engine::StyleView::new(self, self.preferred)
    }

    fn display(&self) -> ts::Display {
        self.display
    }

    fn width_ignores_content(&self) -> bool {
        self.width_ignores_content
    }

    fn reads_parent(&self) -> Size<bool> {
        self.reads_parent
    }

    fn baseline(&self) -> bool {
        self.align_items == AlignItems::BASELINE
            || self.align_self == Some(AlignItems::BASELINE)
            || self.justify_items == AlignItems::BASELINE
            || self.justify_self == Some(AlignItems::BASELINE)
    }

    fn calc(handle: *const (), basis: f32) -> f32 {
        calc::resolve(handle, basis)
    }

    fn run_jobs<L: Measure>(
        groups: &mut [Vec<&mut Node<Self, L>>],
        cx: &mut L::Cx,
        run: &Job<'_, Self, L>,
        _: Token,
    ) -> Stats {
        super::engine::parallel(groups, cx, run)
    }

    fn plan_jobs<'a, L: Measure, I: Send, C: Sync>(
        chunks: &mut [PlanChunk<'a, Self, L, I, C>],
        plan: fn(&mut PlanChunk<'a, Self, L, I, C>),
        _: Token,
    ) {
        super::engine::plan_parallel(chunks, plan);
    }
}

// A style read on a layout pool thread is a plain value read (ADR-0039,
// D098): `BoxStyle` holds no signal, `Rc` or cell, so it is `Send + Sync`.
const _: () = {
    const fn plain<T: Send + Sync>() {}
    plain::<BoxStyle>();
};

impl CoreStyle for BoxStyle {
    type CustomIdent = String;

    #[inline]
    fn box_generation_mode(&self) -> ts::BoxGenerationMode {
        if self.display == ts::Display::None {
            ts::BoxGenerationMode::None
        } else {
            ts::BoxGenerationMode::Normal
        }
    }
    #[inline]
    fn is_block(&self) -> bool {
        self.display == ts::Display::Block
    }
    #[inline]
    fn direction(&self) -> ts::Direction {
        self.direction
    }
    #[inline]
    fn overflow(&self) -> Point<Overflow> {
        self.overflow
    }
    #[inline]
    fn position(&self) -> ts::Position {
        self.position
    }
    #[inline(always)]
    fn inset(&self) -> Rect<LengthPercentageAuto> {
        rect(self.inset, Len::auto_or_length)
    }
    #[inline(always)]
    fn size(&self) -> Size<Dimension> {
        Size {
            width: self.size.width.dimension(),
            height: self.size.height.dimension(),
        }
    }
    #[inline(always)]
    fn min_size(&self) -> Size<LengthPercentageAuto> {
        Size {
            width: self.min_size.width.auto_or_length(),
            height: self.min_size.height.auto_or_length(),
        }
    }
    #[inline(always)]
    fn max_size(&self) -> Size<LengthPercentageAuto> {
        Size {
            width: self.max_size.width.auto_or_length(),
            height: self.max_size.height.auto_or_length(),
        }
    }
    #[inline(always)]
    fn margin(&self) -> Rect<LengthPercentageAuto> {
        rect(self.margin, Len::auto_or_length)
    }
    #[inline(always)]
    fn padding(&self) -> Rect<LengthPercentage> {
        rect(self.padding, LengthPercentage::length)
    }
    #[inline(always)]
    fn border(&self) -> Rect<LengthPercentage> {
        rect(self.border, LengthPercentage::length)
    }
}

impl OofItemStyle for BoxStyle {
    #[inline]
    fn align_self(&self) -> Option<AlignSelf> {
        self.align_self
    }
    #[inline]
    fn justify_self(&self) -> Option<AlignSelf> {
        self.justify_self
    }
    #[inline]
    fn grid_row(&self) -> Line<GridPlacement<String>> {
        self.grid_row.clone()
    }
    #[inline]
    fn grid_column(&self) -> Line<GridPlacement<String>> {
        self.grid_column.clone()
    }
}

impl BlockContainerStyle for BoxStyle {
    #[inline]
    fn align_content(&self) -> AlignContent {
        self.align_content
    }
    #[inline]
    fn justify_items(&self) -> AlignItems {
        self.justify_items
    }
}

impl BlockItemStyle for BoxStyle {
    #[inline]
    fn is_table(&self) -> bool {
        self.table
    }
    #[inline]
    fn align_self(&self) -> Option<AlignSelf> {
        self.align_self
    }
    #[inline]
    fn justify_self(&self) -> Option<AlignSelf> {
        self.justify_self
    }
    #[inline]
    fn align_content(&self) -> AlignContent {
        self.align_content
    }
}

impl FlexboxContainerStyle for BoxStyle {
    #[inline]
    fn flex_direction(&self) -> FlexDirection {
        self.flex_direction
    }
    #[inline]
    fn flex_wrap(&self) -> FlexWrap {
        self.flex_wrap
    }
    #[inline]
    fn gap(&self) -> Size<LengthPercentage> {
        Size {
            width: LengthPercentage::length(self.gap.width),
            height: LengthPercentage::length(self.gap.height),
        }
    }
    #[inline]
    fn align_content(&self) -> AlignContent {
        self.align_content
    }
    #[inline]
    fn align_items(&self) -> AlignItems {
        self.align_items
    }
    #[inline]
    fn justify_content(&self) -> JustifyContent {
        self.justify_content
    }
}

impl FlexboxItemStyle for BoxStyle {
    #[inline]
    fn flex_basis(&self) -> Dimension {
        self.flex_basis.dimension()
    }
    #[inline]
    fn flex_grow(&self) -> f32 {
        self.flex_grow
    }
    #[inline]
    fn flex_shrink(&self) -> f32 {
        self.flex_shrink
    }
    #[inline]
    fn align_self(&self) -> Option<AlignSelf> {
        self.align_self
    }
}

type Components<'a> = std::iter::Map<
    std::slice::Iter<'a, Track>,
    fn(&'a Track) -> ts::GenericGridTemplateComponent<String, &'a ts::GridTemplateRepetition<String>>,
>;

type Names<'a> = std::iter::Map<std::slice::Iter<'a, Vec<String>>, fn(&Vec<String>) -> std::slice::Iter<'_, String>>;

#[inline]
fn single(t: &Track) -> ts::GenericGridTemplateComponent<String, &ts::GridTemplateRepetition<String>> {
    ts::GenericGridTemplateComponent::Single(t.to_taffy())
}

impl GridContainerStyle for BoxStyle {
    type Repetition<'a>
        = &'a ts::GridTemplateRepetition<String>
    where
        Self: 'a;
    type TemplateTrackList<'a>
        = Components<'a>
    where
        Self: 'a;
    type AutoTrackList<'a>
        = std::iter::Map<std::slice::Iter<'a, Track>, fn(&Track) -> TrackSizingFunction>
    where
        Self: 'a;
    type TemplateLineNames<'a>
        = Names<'a>
    where
        Self: 'a;
    type GridTemplateAreas<'a>
        = std::iter::Cloned<std::slice::Iter<'a, GridTemplateArea<String>>>
    where
        Self: 'a;

    #[inline]
    fn grid_template_rows(&self) -> Option<Components<'_>> {
        Some(self.grid_template_rows.iter().map(single))
    }
    #[inline]
    fn grid_template_columns(&self) -> Option<Components<'_>> {
        Some(self.grid_template_columns.iter().map(single))
    }
    #[inline]
    fn grid_auto_rows(&self) -> Self::AutoTrackList<'_> {
        self.grid_auto_rows.iter().map(|t| t.to_taffy())
    }
    #[inline]
    fn grid_auto_columns(&self) -> Self::AutoTrackList<'_> {
        [].iter().map(|t| t.to_taffy())
    }
    #[inline]
    fn grid_template_areas(&self) -> Option<Self::GridTemplateAreas<'_>> {
        None
    }
    #[inline]
    fn grid_template_column_names(&self) -> Option<Names<'_>> {
        None
    }
    #[inline]
    fn grid_template_row_names(&self) -> Option<Names<'_>> {
        None
    }
    #[inline]
    fn grid_auto_flow(&self) -> GridAutoFlow {
        self.grid_auto_flow
    }
    #[inline]
    fn gap(&self) -> Size<LengthPercentage> {
        Size {
            width: LengthPercentage::length(self.gap.width),
            height: LengthPercentage::length(self.gap.height),
        }
    }
    #[inline]
    fn align_content(&self) -> AlignContent {
        self.align_content
    }
    #[inline]
    fn justify_content(&self) -> JustifyContent {
        self.justify_content
    }
    #[inline]
    fn align_items(&self) -> AlignItems {
        self.align_items
    }
    #[inline]
    fn justify_items(&self) -> AlignItems {
        self.justify_items
    }
}

impl GridItemStyle for BoxStyle {
    #[inline]
    fn grid_row(&self) -> Line<GridPlacement<String>> {
        self.grid_row.clone()
    }
    #[inline]
    fn grid_column(&self) -> Line<GridPlacement<String>> {
        self.grid_column.clone()
    }
    #[inline]
    fn align_self(&self) -> Option<AlignSelf> {
        self.align_self
    }
    #[inline]
    fn justify_self(&self) -> Option<AlignSelf> {
        self.justify_self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const E: f32 = 33_554_432.0;

    #[test]
    fn the_default_style_is_inside_the_layout_domain() {
        let unchecked = BoxStyle::default();
        assert!(unchecked.lengths_inside());
        let checked = crate::style::Style::default().box_style(crate::style::Direction::Ltr);
        assert_eq!(unchecked, checked);
    }

    /// ADR-0055 §7, D460 (1): a style's lengths enter the domain when it
    /// is built. Absolute lengths saturate and NaN is 0; a percentage over
    /// 100% becomes a `calc()` that saturates against its basis.
    #[test]
    fn style_lengths_enter_the_layout_domain_when_built() {
        let mut s = BoxStyle::default();
        s.size.width = Len::Px(1e30);
        s.margin.left = Len::Px(f32::NEG_INFINITY);
        s.min_size.height = Len::Px(f32::NAN);
        s.padding.top = 6e25;
        s.gap.width = f32::NAN;
        s.max_size.width = Len::Percent(3.0);
        s.inset.left = Len::Percent(-1.0);
        let s = s.settled();
        assert_eq!(s.size.width, Len::Px(E));
        assert_eq!(s.margin.left, Len::Px(-E));
        assert_eq!(s.min_size.height, Len::Px(0.0));
        assert_eq!(s.padding.top, E);
        assert_eq!(s.gap.width, 0.0);
        assert_eq!(s.inset.left, Len::Percent(-1.0));
        let Len::Calc(i) = s.max_size.width else {
            panic!("a percentage over 100% is a calc: {:?}", s.max_size.width);
        };
        assert_eq!(calc::resolve(calc::handle(i), E), E);
        assert_eq!(calc::resolve(calc::handle(i), 10.0), 30.0);
        assert!(s.reads_parent.width);
        assert!(s.lengths_inside());
    }

    struct Empty;

    impl engine::Measure for Empty {
        type Cx = ();
        fn measure(&self, (): &mut (), _: Size<Option<f32>>, _: Size<taffy::AvailableSpace>) -> engine::Measured {
            engine::Measured::size(Size::ZERO)
        }
    }

    /// The fields of every box a layout published that leave the extent,
    /// read by the test's own literal E.
    fn escaped(n: &Node<BoxStyle, Empty>) -> usize {
        let l = n.layout();
        let r = |r: Rect<f32>| [r.left, r.right, r.top, r.bottom];
        let mut all = vec![l.location.x, l.location.y, l.size.width, l.size.height];
        for rect in [l.scrollable_overflow_rect, l.border, l.padding, l.margin] {
            all.extend(r(rect));
        }
        // A NaN is outside too: only a finite magnitude up to E is inside.
        let here = all
            .iter()
            .filter(|x| x.abs().partial_cmp(&E).is_none_or(|o| o.is_gt()))
            .count();
        n.children.iter().map(escaped).fold(here, usize::saturating_add)
    }

    /// A 2^25 px wide column holding a child with 6e25 px padding and one
    /// with a 300% margin, laid out, with every box's fields walked.
    fn lay_out_wide_styles() -> usize {
        let mut child = BoxStyle::default();
        child.padding.left = 6e25;
        let mut wide = BoxStyle::default();
        wide.margin.right = Len::Percent(3.0);
        let mut root = BoxStyle {
            display: ts::Display::Flex,
            flex_direction: FlexDirection::Column,
            ..BoxStyle::default()
        };
        root.size.width = Len::Px(E);
        let mut tree = Node::new(root.settled(), None);
        tree.children = vec![Node::new(child.settled(), None), Node::new(wide.settled(), None)];
        let space = Size {
            width: taffy::AvailableSpace::MaxContent,
            height: taffy::AvailableSpace::MaxContent,
        };
        tree.compute_root(space, &mut (), engine::Schedule::default());
        escaped(&tree)
    }

    /// D462: a published box is held in the extent by its channel, so it
    /// stays there with the style entry and the wide percentage skipped
    /// (the entry keeps a run's arithmetic finite; R-b in
    /// `typed_layout/membrane.rs` shows it is needed).
    #[test]
    fn published_boxes_stay_in_the_extent_with_the_entry_skipped() {
        use engine::{ExtentSite, set_unguarded_site};
        assert_eq!(lay_out_wide_styles(), 0);
        for site in [ExtentSite::Style, ExtentSite::Percent] {
            let old = set_unguarded_site(Some(site));
            let escaped = lay_out_wide_styles();
            set_unguarded_site(old);
            assert_eq!(escaped, 0, "{site:?} skipped");
        }
    }

    /// D462 (4): grid tracks, weights and ratios enter bounded.
    #[test]
    fn tracks_weights_and_ratios_enter_bounded() {
        use crate::style::Track;
        let s = BoxStyle {
            grid_template_columns: [Track::Px(1e30), Track::Fr(f32::INFINITY), Track::Auto]
                .into_iter()
                .collect(),
            grid_auto_rows: [Track::Fr(-2.0), Track::Px(f32::NAN)].into_iter().collect(),
            flex_grow: f32::NAN,
            flex_shrink: 6e25,
            ..BoxStyle::default()
        }
        .settled();
        assert_eq!(&s.grid_template_columns[..], &[Track::Px(E), Track::Fr(E), Track::Auto]);
        assert_eq!(&s.grid_auto_rows[..], &[Track::Fr(0.0), Track::Px(0.0)]);
        assert_eq!((s.flex_grow, s.flex_shrink), (0.0, E));
        assert!(s.lengths_inside());
        let wide = engine::Ratio::new(1e30).map(|r| r.height(1.0));
        assert_eq!(wide, Some(1.0 / E));
        assert_eq!(engine::Ratio::natural(f32::INFINITY, 1.0).height(E), 1.0);
    }
}
