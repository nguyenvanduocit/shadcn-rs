//! ADR-0055 §7, D462 (6): the referees of the membrane, which keeps every
//! layout length finite and within `±E` at the three channels between
//! nodes (the question, the answer and the placement).
//!
//! - **R-a, hostile magnitudes.** Every numeric input field is drawn from
//!   [`MAGNITUDES`] in both signs: `gui::style::Style` (through
//!   `box_style`, the app's entry), the grid tracks, `Slot`, `Item`,
//!   `Offset`, `Edge` and `Measured` (a leaf's answer is app code). Margins
//!   are also negative, `auto` and percentages (−100 %, 300 %). The trees put
//!   them at depth 1–4 under every container kind ([`Cover`]), and
//!   [`hostile_values_spliced_into_the_depth_chains_stay_in_the_extent`]
//!   splices raw `taffy::Style` subtrees and margins into the depth chains.
//!   Each tree is judged on four schedules and against an uncached rebuild:
//!   every admitted question, answer and published field is finite and
//!   within the referee's own literal `E`; the schedules and the cold
//!   rebuild place the same bits; each node is laid out once. The digest of
//!   the placements is the same in a debug and a release build
//!   ([`DIGEST`]).
//! - **R-c, coverage by type.** Each input type is built by a literal or a
//!   match that names every field and variant with no `..` or `_` arm, so a
//!   new field does not compile until it is drawn.
//! - **R-d, fixed point.** A cold layout of a node's subtree, asked its own
//!   final question as the live run asked it (known on the axes its parent
//!   fixed, unknown on the others), places its children at the same bits.
//!   An axis the node sized itself is not asked again at that size: Chrome
//!   resolves a height percentage only against a definite height, so a size
//!   a box found is not one it can be asked at (D490).
//! - **R-b, sufficiency and necessity.** The build these run on has only
//!   the membrane, the fixed-point sources and the entries (D462 (5)
//!   deleted every other guard); each of them made the identity turns R-a
//!   or R-d red, or adds escapes to the `Ask::AtSize` probe
//!   ([`each_membrane_piece_is_needed`]).

use super::*;
use gui::layout::boxstyle::BoxStyle;
use gui::layout::engine::{Fraction, Px, trace_ask};
use gui::style as gs;

/// R-a's magnitudes (D462 (6)). `E − 1` and `E + 1` are not `f32` values
/// (the step at `2^25` is 4), so E's neighbours stand for them.
const MAGNITUDES: [f32; 14] = [
    0.,
    -0.,
    1e-45,
    1.,
    33_554_430.,
    EXTENT,
    33_554_436.,
    2. * EXTENT,
    3. * EXTENT,
    1e30,
    f32::MAX,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::NAN,
];

const BENIGN: [f32; 5] = [0., 4., 10., 40., 120.];

/// The containers a hostile value sits under, and the leaf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum K {
    Row,
    Column,
    Stack,
    FlexRow,
    FlexColumn,
    RowWrap,
    ColumnWrap,
    Grid,
    FrGrid,
    FixedGrid,
    Block,
    Ratio,
    Leaf,
}

const CONTAINERS: [K; 12] = [
    K::Row,
    K::Column,
    K::Stack,
    K::FlexRow,
    K::FlexColumn,
    K::RowWrap,
    K::ColumnWrap,
    K::Grid,
    K::FrGrid,
    K::FixedGrid,
    K::Block,
    K::Ratio,
];

impl K {
    fn typed(self) -> Option<Typed> {
        match self {
            Self::Row => Some(Typed::row()),
            Self::Column => Some(Typed::column()),
            Self::Stack => Some(Typed::stack()),
            _ => None,
        }
    }
}

/// Where a hostile value was drawn: (the kind of the container it sits
/// under, its depth). R-a must reach every kind at depth 1–4.
type Cover = std::collections::BTreeSet<(K, usize)>;

struct Draw {
    r: Rng,
    /// One field in `rate` is hostile.
    rate: usize,
    /// Hostile values drawn so far.
    drawn: usize,
}

impl Draw {
    fn new(seed: u64, rate: usize) -> Self {
        Self {
            r: Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1),
            rate,
            drawn: 0,
        }
    }

    fn hostile(&mut self) -> bool {
        let h = self.r.below(self.rate) == 0;
        self.drawn += usize::from(h);
        h
    }

    fn magnitude(&mut self) -> f32 {
        let x = self.r.pick(&MAGNITUDES);
        if self.r.below(2) == 0 { -x } else { x }
    }

    fn num(&mut self, benign: &[f32]) -> f32 {
        if self.hostile() {
            self.magnitude()
        } else {
            self.r.pick(benign)
        }
    }

    fn fraction(&mut self) -> f32 {
        if self.hostile() {
            match self.r.below(3) {
                0 => -1.,
                1 => 3.,
                _ => self.magnitude(),
            }
        } else {
            self.r.pick(&[0., 0.25, 0.5, 1.])
        }
    }

    fn maybe(&mut self, benign: &[f32]) -> Option<f32> {
        (self.r.below(3) == 0).then(|| self.num(benign))
    }

    /// A gui length: `auto`, px, a fraction, `fit-content` or a `calc()`.
    fn length(&mut self, benign: &[f32]) -> gs::Length {
        match self.r.below(8) {
            0 => gs::Length::Auto,
            1 => gs::Length::Fraction(self.fraction()),
            2 => gs::Length::FitContent,
            3 => gs::Length::Calc {
                fraction: self.fraction(),
                px: self.num(benign),
            },
            _ => gs::Length::Px(self.num(benign)),
        }
    }

    fn edges<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> gs::Edges<T> {
        gs::Edges {
            top: f(self),
            right: f(self),
            bottom: f(self),
            left: f(self),
        }
    }

    fn track(&mut self) -> gs::Track {
        match self.r.pick(&[
            gs::Track::Fr(1.),
            gs::Track::Px(0.),
            gs::Track::Auto,
            gs::Track::MinContent,
            gs::Track::MaxContent,
        ]) {
            gs::Track::Fr(_) => gs::Track::Fr(self.num(&[0.5, 1., 2.])),
            gs::Track::Px(_) => gs::Track::Px(self.num(&BENIGN)),
            gs::Track::Auto => gs::Track::Auto,
            gs::Track::MinContent => gs::Track::MinContent,
            gs::Track::MaxContent => gs::Track::MaxContent,
        }
    }

    fn tracks(&mut self, n: usize) -> gs::Tracks {
        (0..n).map(|_| self.track()).collect()
    }

    /// An app's style, every public layout field drawn. `gui::style::Style`
    /// is `#[non_exhaustive]`, so the pattern ends in `..`: a new public field
    /// is no longer a compile error here (R-c), and the crate-private
    /// `table` is set only through a table's own API.
    fn style(&mut self, kind: K) -> gs::Style {
        let mut s = gs::Style::default();
        let gs::Style {
            display,
            inline,
            position,
            inset,
            width,
            height,
            min_width,
            min_height,
            max_width,
            max_height,
            aspect_ratio,
            margin,
            margin_start,
            margin_end,
            padding,
            border_widths,
            flex_direction,
            flex_wrap,
            flex_grow,
            flex_shrink,
            flex_basis,
            align_items,
            align_self,
            justify_items,
            justify_self,
            justify_content,
            align_content,
            row_gap,
            column_gap,
            grid_columns,
            grid_rows,
            grid_auto_rows,
            grid_auto_flow,
            overflow_x,
            overflow_y,
            direction,
            // Paint, input and motion fields, `sticky` (a scroll offset) and
            // `grid_column`/`grid_row` (line numbers): no layout reads them.
            ..
        } = &mut s;
        *display = match kind {
            K::Grid | K::FrGrid | K::FixedGrid => gs::Display::Grid,
            K::Block => gs::Display::Block,
            K::Leaf if self.r.below(2) == 0 => gs::Display::Block,
            _ => gs::Display::Flex,
        };
        *inline = self.r.below(6) == 0;
        *position = if self.r.below(8) == 0 {
            gs::Position::Absolute
        } else {
            gs::Position::Relative
        };
        *inset = self.edges(|d| d.length(&BENIGN));
        *width = self.length(&BENIGN);
        *height = self.length(&BENIGN);
        *min_width = self.length(&BENIGN);
        *min_height = self.length(&BENIGN);
        *max_width = self.length(&[40., 120., 400.]);
        *max_height = self.length(&[40., 120., 400.]);
        *aspect_ratio = if kind == K::Ratio || self.r.below(6) == 0 {
            Some(self.num(&[0.5, 1., 2.]))
        } else {
            None
        };
        *margin = self.edges(|d| d.length(&BENIGN));
        *margin_start = (self.r.below(6) == 0).then(|| self.length(&BENIGN));
        *margin_end = (self.r.below(6) == 0).then(|| self.length(&BENIGN));
        *padding = self.edges(|d| d.num(&BENIGN));
        *border_widths = self.edges(|d| d.num(&[0., 1., 2.]));
        *flex_direction = match kind {
            K::FlexRow | K::RowWrap => gs::FlexDirection::Row,
            _ if self.r.below(8) == 0 => gs::FlexDirection::RowReverse,
            _ => gs::FlexDirection::Column,
        };
        *flex_wrap = matches!(kind, K::RowWrap | K::ColumnWrap);
        *flex_grow = self.num(&[0., 1., 2.]);
        *flex_shrink = self.num(&[0., 1.]);
        *flex_basis = self.length(&BENIGN);
        let align = |d: &mut Self| {
            (d.r.below(2) == 0).then(|| {
                d.r.pick(&[
                    gs::Align::Start,
                    gs::Align::Center,
                    gs::Align::End,
                    gs::Align::Stretch,
                    gs::Align::Baseline,
                ])
            })
        };
        *align_items = align(self);
        *align_self = align(self);
        *justify_items = align(self);
        *justify_self = align(self);
        let justify = |d: &mut Self| {
            (d.r.below(2) == 0).then(|| {
                d.r.pick(&[gs::Justify::Start, gs::Justify::Between, gs::Justify::Evenly])
            })
        };
        *justify_content = justify(self);
        *align_content = justify(self);
        *row_gap = self.num(&[0., 4., 10.]);
        *column_gap = self.num(&[0., 4., 10.]);
        *grid_columns = match kind {
            K::FrGrid => [gs::Track::Fr(self.num(&[1.])), gs::Track::Fr(self.num(&[2.]))].into(),
            K::FixedGrid => [gs::Track::Px(self.num(&[120.])), gs::Track::Fr(self.num(&[1.]))].into(),
            K::Grid => {
                let n = 1 + self.r.below(2);
                self.tracks(n)
            }
            _ => gs::Tracks::default(),
        };
        *grid_rows = if kind == K::Grid && self.r.below(2) == 0 {
            self.tracks(1)
        } else {
            gs::Tracks::default()
        };
        *grid_auto_rows = if kind == K::Grid && self.r.below(2) == 0 {
            self.tracks(1)
        } else {
            gs::Tracks::default()
        };
        *grid_auto_flow = gs::GridAutoFlow::Row;
        let overflow = |d: &mut Self| {
            d.r.pick(&[gs::Overflow::Visible, gs::Overflow::Hidden, gs::Overflow::Scroll])
        };
        *overflow_x = overflow(self);
        *overflow_y = overflow(self);
        *direction = (self.r.below(4) == 0).then_some(gs::Direction::Rtl);
        s
    }

    fn offset(&mut self) -> Offset {
        Offset {
            px: Px::new(self.num(&[0., 4.])),
            fraction: Fraction::new(self.num(&[0., 0.25, 1.])),
        }
    }

    fn edge(&mut self) -> Edge {
        let o = Offset::ZERO;
        match self
            .r
            .pick(&[Edge::Start(o), Edge::End(o), Edge::Center(o), Edge::Span(o, o)])
        {
            Edge::Start(_) => Edge::Start(self.offset()),
            Edge::End(_) => Edge::End(self.offset()),
            Edge::Center(_) => Edge::Center(self.offset()),
            Edge::Span(..) => Edge::Span(self.offset(), self.offset()),
        }
    }

    fn place(&mut self) -> Place {
        let a = [Align::Start, Align::Center, Align::End, Align::Stretch];
        Place {
            x: self.r.pick(&a),
            y: self.r.pick(&a),
        }
    }

    /// A slot its parent's kind can hold (a row's or column's, else a
    /// stack's), every variant named.
    fn slot(&mut self, parent: K) -> Slot {
        let anchor = Anchor::FILL;
        let place = Place {
            x: Align::Start,
            y: Align::Start,
        };
        let templates: &[Slot] = if parent == K::Stack {
            &[Slot::Child(place), Slot::Matching, Slot::Overlay(anchor)]
        } else {
            &[
                Slot::Fixed(Px::ZERO),
                Slot::Hug,
                Slot::Fit(1.),
                Slot::Fill(1.),
                Slot::Spacer,
                Slot::Overlay(anchor),
            ]
        };
        match self.r.pick(templates) {
            Slot::Fixed(_) => Slot::Fixed(Px::new(self.num(&[0., 12., 40.]))),
            Slot::Hug => Slot::Hug,
            Slot::Fit(_) => Slot::Fit(self.num(&[0.5, 1., 3.])),
            Slot::Fill(_) => Slot::Fill(self.num(&[0.5, 1., 2.])),
            Slot::Spacer => Slot::Spacer,
            Slot::Overlay(_) => Slot::Overlay(Anchor {
                x: self.edge(),
                y: self.edge(),
            }),
            Slot::Child(_) => Slot::Child(self.place()),
            Slot::Matching => Slot::Matching,
        }
    }

    fn item(&mut self, parent: K) -> Item {
        if parent.typed().is_none() {
            return Item::default();
        }
        let slot = self.slot(parent);
        let line = parent != K::Stack && !matches!(slot, Slot::Spacer | Slot::Overlay(_));
        Item {
            slot,
            min: if line {
                self.maybe(&[5., 30.]).map(Px::new)
            } else {
                None
            },
            max: if line {
                self.maybe(&[20., 120.]).map(Px::new)
            } else {
                None
            },
            align: (self.r.below(3) == 0).then(|| self.r.pick(&[Align::Start, Align::Center, Align::Stretch])),
        }
    }

    /// What a leaf's measure answers (app code).
    fn measured(&mut self) -> Measured {
        let line = |d: &mut Self| (d.r.below(3) == 0).then(|| d.num(&[5., 12.]));
        Measured {
            size: Size {
                width: self.num(&[7., 30., 90.]),
                height: self.num(&[10., 20.]),
            },
            baselines: taffy::Baselines {
                first: line(self),
                last: line(self),
            },
        }
    }

    fn leaf(&mut self) -> Leaf {
        if self.r.below(2) == 0 {
            Leaf::Answer(self.measured())
        } else {
            Leaf::Text(words(&mut self.r))
        }
    }
}

/// A hostile tree's description: rebuilt for every schedule, the cold
/// rebuild and each subtree R-d lays out alone.
#[derive(Clone, Debug)]
struct H {
    style: gs::Style,
    item: Item,
    typed: Option<Typed>,
    leaf: Option<Leaf>,
    children: Vec<H>,
}

const MAX_DEPTH: usize = 5;

fn draw(d: &mut Draw, kind: K, parent: K, depth: usize, cover: &mut Cover) -> H {
    let before = d.drawn;
    let item = d.item(parent);
    let style = d.style(kind);
    let leaf = (kind == K::Leaf).then(|| d.leaf());
    if d.drawn > before && depth > 0 {
        cover.insert((parent, depth));
    }
    let n = if kind == K::Leaf || depth + 1 >= MAX_DEPTH {
        0
    } else {
        1 + d.r.below(3)
    };
    let children = (0..n)
        .map(|_| {
            let k = if d.r.below(3) == 0 {
                K::Leaf
            } else {
                d.r.pick(&CONTAINERS)
            };
            draw(d, k, kind, depth + 1, cover)
        })
        .collect();
    H {
        style,
        item,
        typed: kind.typed(),
        leaf,
        children: if kind == K::Leaf { Vec::new() } else { children },
    }
}

type B = Node<BoxStyle, Leaf>;

fn grow(h: &H) -> B {
    let mut n = B::new(h.style.box_style(gs::Direction::Ltr), h.leaf.clone());
    n.item = h.item;
    n.typed = h.typed;
    n.children = h.children.iter().map(grow).collect();
    n
}

fn bits<S: NodeStyle>(nodes: &[Node<S, Leaf>], out: &mut Vec<u32>) {
    for child in nodes {
        let l = child.layout();
        out.push(l.order);
        out.extend(
            [
                l.location.x,
                l.location.y,
                l.size.width,
                l.size.height,
                l.scrollbar_size.width,
                l.scrollbar_size.height,
            ]
            .map(f32::to_bits),
        );
        for r in [l.margin, l.border, l.padding, l.scrollable_overflow_rect] {
            out.extend([r.left, r.right, r.top, r.bottom].map(f32::to_bits));
        }
        bits(&child.children, out);
    }
}

fn uncached<S: NodeStyle>(n: &mut Node<S, Leaf>) {
    n.trace_variant(TraceVariant::Uncached);
    for c in &mut n.children {
        uncached(c);
    }
}

/// Nodes laid out more than once in the last pass.
fn twice<S: NodeStyle>(n: &Node<S, Leaf>, path: &mut Vec<usize>, out: &mut Vec<String>) {
    let layouts = n
        .questions()
        .iter()
        .filter(|q| q.ran && q.kind() == QuestionKind::Layout)
        .count();
    if layouts > 1 {
        out.push(format!("{path:?} laid out {layouts} times"));
    }
    for (i, c) in n.children.iter().enumerate() {
        path.push(i);
        twice(c, path, out);
        path.pop();
    }
}

fn fnv(bits: &[u32]) -> u64 {
    bits.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

const SPACES: [Size<AvailableSpace>; 5] = [
    Size {
        width: AvailableSpace::MaxContent,
        height: AvailableSpace::MaxContent,
    },
    Size {
        width: AvailableSpace::Definite(0.),
        height: AvailableSpace::Definite(300.),
    },
    Size {
        width: AvailableSpace::Definite(400.),
        height: AvailableSpace::MaxContent,
    },
    Size {
        width: AvailableSpace::Definite(3. * EXTENT),
        height: AvailableSpace::Definite(f32::INFINITY),
    },
    Size {
        width: AvailableSpace::Definite(f32::NAN),
        height: AvailableSpace::MinContent,
    },
];

/// R-a on one tree in one space: the faults found, and the digest of its
/// sequential placement.
fn judge<S: NodeStyle>(make: &dyn Fn() -> Node<S, Leaf>, space: Size<AvailableSpace>) -> (Vec<String>, u64) {
    let mut faults = Vec::new();
    let mut first: Option<Vec<u32>> = None;
    for schedule in FOUR {
        let mut tree = make();
        tree.recount();
        tree.trace_questions();
        tree.compute_root(space, &mut Count::default(), schedule);
        let mut seen = Lengths::default();
        seen.tree(&tree);
        if !seen.bounded() {
            faults.push(format!("{schedule:?} outside the extent {seen:?}"));
        }
        twice(&tree, &mut Vec::new(), &mut faults);
        let mut boxes = Vec::new();
        bits(std::slice::from_ref(&tree), &mut boxes);
        match &first {
            Some(f) if *f != boxes => faults.push(format!(
                "{schedule:?} placed other bits than {SEQUENTIAL:?} at {:?}",
                f.iter().zip(&boxes).position(|(a, b)| a != b)
            )),
            Some(_) => {}
            None => first = Some(boxes),
        }
    }
    let live = first.unwrap_or_default();
    let mut cold = make();
    cold.recount();
    // Within the one rebuild a node asked the same raw size question
    // again answers it as it did, its subtree unchanged: without that
    // the rebuild grows exponentially with depth (as `depth.rs`'s).
    cold.replay_chain();
    uncached(&mut cold);
    cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let mut boxes = Vec::new();
    bits(std::slice::from_ref(&cold), &mut boxes);
    if boxes != live {
        faults.push(format!(
            "differs from an uncached rebuild at {:?}",
            live.iter().zip(&boxes).position(|(a, b)| a != b)
        ));
    }
    (faults, fnv(&live))
}

const SEEDS: u64 = 240;
const RATE: usize = 5;

fn hostile_trees() -> (Vec<(u64, H)>, Cover) {
    let mut cover = Cover::new();
    let trees = (1..=SEEDS)
        .map(|seed| {
            let mut d = Draw::new(seed, RATE);
            let root = CONTAINERS[(seed as usize) % CONTAINERS.len()];
            (seed, draw(&mut d, root, root, 0, &mut cover))
        })
        .collect();
    (trees, cover)
}

/// The placements' digest per tree and space, in the order judged: the
/// same file in a debug and a release build (D462 (6): no behaviour is
/// debug-only). `IMA_MEMBRANE_BLESS=1` writes it.
const DIGEST: &str = "tests/typed_layout/membrane.digest";

/// R-a over the app's style entry (`gui::style::Style::box_style`), the
/// slots and the leaf answers.
#[test]
fn hostile_magnitudes_stay_in_the_extent() {
    let (trees, cover) = hostile_trees();
    let missing: Vec<_> = CONTAINERS
        .iter()
        .flat_map(|&k| (1..=4).map(move |depth| (k, depth)))
        .filter(|c| !cover.contains(c))
        .collect();
    assert!(missing.is_empty(), "R-a never drew a hostile value at {missing:?}");
    let mut failed = Vec::new();
    let mut digest = String::from("seed\tspace\tplacements\n");
    for (seed, h) in &trees {
        for (i, space) in SPACES.into_iter().enumerate() {
            let (faults, hash) = judge(&|| grow(h), space);
            for f in faults {
                failed.push(format!("seed {seed} space {i}: {f}"));
            }
            digest.push_str(&format!("{seed}\t{i}\t{hash:016x}\n"));
        }
    }
    assert!(
        failed.is_empty(),
        "{} faults, first 20:\n{}",
        failed.len(),
        failed[..failed.len().min(20)].join("\n")
    );
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(DIGEST);
    if std::env::var_os("IMA_MEMBRANE_BLESS").is_some() {
        std::fs::write(&path, &digest).expect("write the digest");
    }
    let kept = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        kept == digest,
        "the placements differ from {DIGEST} (debug and release must agree bitwise; IMA_MEMBRANE_BLESS=1 writes it)"
    );
}

// ── Raw taffy::Style, spliced into the depth chains ─────────────────────────

/// A raw `taffy::Style`, outside the entry guarantee (an app's own
/// `NodeStyle`): every numeric field drawn, no clamp. R-c: a new field
/// does not compile until it is named here.
fn raw_style(d: &mut Draw, kind: K) -> Style {
    let mut s = style_of(&Desc {
        css: true,
        css_kind: match kind {
            K::FlexRow => Css::FlexRow,
            K::RowWrap => Css::RowWrap,
            K::ColumnWrap => Css::ColumnWrap,
            K::Grid => Css::Grid,
            K::FrGrid => Css::FrGrid,
            K::FixedGrid => Css::FixedGrid,
            K::Block => Css::Block,
            _ => Css::FlexColumn,
        },
        ..leaf(&mut Rng(1), Item::default())
    });
    let lp = |d: &mut Draw| {
        if d.r.below(4) == 0 {
            LengthPercentage::percent(d.fraction())
        } else {
            LengthPercentage::length(d.num(&BENIGN))
        }
    };
    let lpa = |d: &mut Draw| match d.r.below(5) {
        0 => LengthPercentageAuto::auto(),
        1 => LengthPercentageAuto::percent(d.fraction()),
        _ => LengthPercentageAuto::length(d.num(&BENIGN)),
    };
    let dim = |d: &mut Draw| match d.r.below(5) {
        0 => Dimension::auto(),
        1 => Dimension::percent(d.fraction()),
        _ => Dimension::length(d.num(&BENIGN)),
    };
    let Style {
        dummy: _,
        display: _,
        item_is_table: _,
        item_is_replaced: _,
        item_is_compressible_replaced: _,
        box_sizing: _,
        direction: _,
        overflow: _,
        scrollbar_width,
        contain: _,
        float: _,
        clear: _,
        position: _,
        inset,
        size,
        min_size,
        max_size,
        aspect_ratio,
        margin,
        padding,
        border,
        align_items: _,
        align_self: _,
        justify_items: _,
        justify_self: _,
        align_content: _,
        justify_content: _,
        gap,
        text_align: _,
        flex_direction: _,
        flex_wrap: _,
        flex_line_count: _,
        flex_basis,
        flex_grow,
        flex_shrink,
        grid_template_rows: _,
        grid_template_columns,
        grid_auto_rows: _,
        grid_auto_columns: _,
        grid_auto_flow: _,
        grid_template_areas: _,
        grid_template_column_names: _,
        grid_template_row_names: _,
        grid_row: _,
        grid_column: _,
    } = &mut s;
    *scrollbar_width = d.num(&[0., 8.]);
    *inset = Rect {
        left: lpa(d),
        right: lpa(d),
        top: lpa(d),
        bottom: lpa(d),
    };
    *size = Size {
        width: dim(d),
        height: dim(d),
    };
    *min_size = Size {
        width: lpa(d),
        height: lpa(d),
    };
    *max_size = Size {
        width: lpa(d),
        height: lpa(d),
    };
    if kind == K::Ratio || d.r.below(6) == 0 {
        *aspect_ratio = Some(d.num(&[0.5, 2.]));
    }
    *margin = Rect {
        left: lpa(d),
        right: lpa(d),
        top: lpa(d),
        bottom: lpa(d),
    };
    *padding = Rect {
        left: lp(d),
        right: lp(d),
        top: lp(d),
        bottom: lp(d),
    };
    *border = Rect {
        left: lp(d),
        right: lp(d),
        top: lp(d),
        bottom: lp(d),
    };
    *gap = Size {
        width: lp(d),
        height: lp(d),
    };
    *flex_basis = dim(d);
    *flex_grow = d.num(&[0., 1.]);
    *flex_shrink = d.num(&[0., 1.]);
    if matches!(kind, K::FrGrid | K::FixedGrid) {
        *grid_template_columns = vec![length(d.num(&[120.])), fr(d.num(&[1.]))];
    }
    s
}

fn raw_tree(d: &mut Draw, kind: K, parent: K, depth: usize) -> N {
    let item = d.item(parent);
    let leaf = (kind == K::Leaf).then(|| d.leaf());
    let mut n = N::new(raw_style(d, kind), leaf);
    n.item = item;
    n.typed = kind.typed();
    if kind != K::Leaf && depth < 3 {
        n.children = (0..1 + d.r.below(2))
            .map(|_| {
                let k = if d.r.below(3) == 0 {
                    K::Leaf
                } else {
                    d.r.pick(&CONTAINERS)
                };
                raw_tree(d, k, kind, depth + 1)
            })
            .collect();
    }
    n
}

/// R-a spliced into the depth chains: at levels 1–4 of each chain, its
/// side child becomes a raw hostile subtree and its main child gets
/// hostile margins (negative, `auto`, −100 %, 300 %).
#[test]
fn hostile_values_spliced_into_the_depth_chains_stay_in_the_extent() {
    let (wrap, fr_grid) = (Level::Css(Css::ColumnWrap), Level::Css(Css::FrGrid));
    let chains = [
        (
            "Block/FlexColumn",
            pair(Level::Css(Css::Block), Level::Css(Css::FlexColumn)),
        ),
        ("Row/Column", pair(Level::Typed(Kind::Row), Level::Typed(Kind::Column))),
        ("ColumnWrap/FrGrid", pair(wrap, fr_grid)),
        (
            "Stack/FixedGrid",
            pair(Level::Typed(Kind::Stack), Level::Css(Css::FixedGrid)),
        ),
        ("seed 261", seed_pattern(261)),
        ("seed 167", seed_pattern(167)),
    ];
    let margins = [
        LengthPercentageAuto::percent(-1.),
        LengthPercentageAuto::percent(3.),
        LengthPercentageAuto::auto(),
        LengthPercentageAuto::length(-EXTENT),
        LengthPercentageAuto::length(f32::NEG_INFINITY),
    ];
    let mut failed = Vec::new();
    for (c, (name, block)) in chains.iter().enumerate() {
        let layers: Vec<Layer> = block.iter().copied().cycle().take(PERIOD * 2).collect();
        let desc = prefix(&layers);
        for seed in 0..6_u64 {
            let make = || {
                let mut d = Draw::new(seed * 31 + c as u64, 3);
                let mut tree = build(&desc);
                let mut node = &mut tree;
                for level in 1..=4 {
                    node = &mut node.children[0];
                    let parent = if node.typed.is_some() { K::Row } else { K::Block };
                    let m = d.r.pick(&margins);
                    let style = &mut node.children[0].style;
                    style.margin = Rect {
                        left: m,
                        right: d.r.pick(&margins),
                        top: m,
                        bottom: d.r.pick(&margins),
                    };
                    let kind = d.r.pick(&CONTAINERS);
                    let side = raw_tree(&mut d, kind, parent, level);
                    let item = node.children[1].item;
                    node.children[1] = side;
                    node.children[1].item = item;
                }
                tree
            };
            for space in SPACES {
                let (faults, _) = judge(&make, space);
                for f in faults {
                    failed.push(format!("{name} seed {seed} {space:?}: {f}"));
                }
            }
        }
    }
    assert!(
        failed.is_empty(),
        "{} faults, first 20:\n{}",
        failed.len(),
        failed[..failed.len().min(20)].join("\n")
    );
}

// ── R-d: the fixed point ─────────────────────────────────────────────────────

/// R-d at every container of `live`: its subtree, rebuilt from `h` and laid
/// out alone and uncached at the final question the live run asked it,
/// places its children at the same bits.
fn fixed_point(live: &B, h: &H, ask: Ask, path: &mut Vec<usize>, out: &mut Vec<String>) {
    let final_question = live.questions().iter().find(|q| q.kind() == QuestionKind::Layout);
    if let Some(q) = final_question
        && !live.children.is_empty()
        && live.style.display != taffy::Display::None
    {
        let size = live.layout().size;
        // The question the live run asked: known on the axes its parent
        // fixed, unknown on those it sized itself, whose size is
        // indefinite (D490).
        let mut input = q.raw;
        if ask == Ask::AtSize {
            input.known_dimensions_are_definite = Size {
                width: input.known_dimensions.width.is_some() && input.known_dimensions_are_definite.width,
                height: input.known_dimensions.height.is_some() && input.known_dimensions_are_definite.height,
            };
            input.known_dimensions = size.map(Some);
        }
        let mut alone = grow(h);
        alone.recount();
        uncached(&mut alone);
        alone.question_pass(&mut |n| {
            trace_ask(n, input, &mut Count::default());
        });
        let (mut a, mut b) = (Vec::new(), Vec::new());
        bits(&live.children, &mut a);
        bits(&alone.children, &mut b);
        if a != b {
            let at = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(0);
            out.push(format!(
                "{path:?} at {size:?}: child bit {at} {} vs {}",
                f32::from_bits(a[at]),
                f32::from_bits(b[at])
            ));
        }
    }
    for (i, (c, ch)) in live.children.iter().zip(&h.children).enumerate() {
        path.push(i);
        fixed_point(c, ch, ask, path, out);
        path.pop();
    }
}

/// The question R-d asks a subtree laid out alone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// The final question the live run asked it (R-d).
    Asked,
    /// Known = its published size on both axes, definite only where its
    /// parent fixed it: a probe for R-b alone. Indefinite sizes make some
    /// answers differ by design (D490), so R-b counts the escapes a piece
    /// adds over the build with every piece, never asks for none.
    AtSize,
}

fn fixed_point_faults(trees: &[(u64, H)], ask: Ask) -> Vec<String> {
    let mut failed = Vec::new();
    for (seed, h) in trees {
        for space in &SPACES[..3] {
            let mut tree = grow(h);
            tree.recount();
            tree.trace_questions();
            tree.compute_root(*space, &mut Count::default(), SEQUENTIAL);
            let mut faults = Vec::new();
            fixed_point(&tree, h, ask, &mut Vec::new(), &mut faults);
            failed.extend(faults.into_iter().map(|f| format!("seed {seed} {space:?}: {f}")));
        }
    }
    failed
}

// ── The IMA-EXTENT r1 review escapes, inside R-a ────────────────────────────

fn box_of(style: gs::Style, children: Vec<H>) -> H {
    H {
        style,
        item: Item::default(),
        typed: None,
        leaf: None,
        children,
    }
}

/// `depth` nested boxes of `style`, the innermost empty.
fn nested(style: &gs::Style, depth: usize) -> H {
    (0..depth).fold(box_of(style.clone(), Vec::new()), |inner, _| {
        box_of(style.clone(), vec![inner])
    })
}

/// `base` as `f` changes it: `gs::Style` is `#[non_exhaustive]`, so a test
/// builds one from another instead of with a struct expression.
fn restyle(mut base: gs::Style, f: impl FnOnce(&mut gs::Style)) -> gs::Style {
    f(&mut base);
    base
}

fn sized(width: gs::Length, height: gs::Length) -> gs::Style {
    restyle(gs::Style::default(), |s| {
        s.width = width;
        s.height = height;
    })
}

/// The constructions with which the IMA-EXTENT r1 reviewers escaped the
/// parked producer-guard tree in release (their reports:
/// `docs/m10/review-ima-extent-r1-claude.md` I-1, I-2 and
/// `review-ima-extent-r1-codex-sub.md` F1, F2; largest 1.82e38, ∞, NaN
/// cache keys, 2E and 3E questions, 6e25 asked of a fixed slot).
fn review_escapes() -> Vec<(&'static str, H)> {
    use gs::Length::{Auto, Fraction, Px as L};
    let e = EXTENT;
    let pct = |p| gs::Edges {
        top: Fraction(0.),
        right: Fraction(p),
        bottom: Fraction(0.),
        left: Fraction(p),
    };
    let flex = |direction| {
        restyle(gs::Style::default(), |s| {
            s.display = gs::Display::Flex;
            s.flex_direction = direction;
        })
    };
    let margins = |top, right, bottom, left| gs::Edges {
        top,
        right,
        bottom,
        left,
    };
    // Claude I-1: a child's question is inner − margins.
    let block_pct = restyle(gs::Style::default(), |s| s.margin = pct(-1.));
    let block_px = restyle(gs::Style::default(), |s| s.margin = margins(L(0.), L(-e), L(0.), L(-e)));
    let column_pct = restyle(flex(gs::FlexDirection::Column), |s| s.margin = pct(-1.));
    let under = |width, inner: H| box_of(sized(width, Auto), vec![inner]);
    // Claude I-2: own-grid `Track::Px` past E.
    let grid = restyle(gs::Style::default(), |s| {
        s.display = gs::Display::Grid;
        s.grid_columns = [gs::Track::Px(1e30), gs::Track::Px(10.)].into_iter().collect();
    });
    let blocks = || {
        vec![
            box_of(sized(Auto, L(10.)), Vec::new()),
            box_of(sized(Auto, L(10.)), Vec::new()),
        ]
    };
    // Codex F1: auto margins, line_cross + margins.
    let auto_after = |style: gs::Style, m: gs::Edges<gs::Length>| {
        box_of(
            style,
            vec![box_of(restyle(sized(L(0.), L(0.)), |s| s.margin = m), Vec::new())],
        )
    };
    let wide = |style: gs::Style| {
        restyle(style, |s| {
            s.width = L(e);
            s.height = L(e);
        })
    };
    let stretch_line = box_of(
        flex(gs::FlexDirection::Row),
        vec![
            box_of(
                restyle(sized(L(10.), L(e)), |s| s.margin = margins(L(e), L(0.), L(e), L(0.))),
                Vec::new(),
            ),
            box_of(gs::Style::default(), Vec::new()),
        ],
    );
    // Codex F1 `Edge::Span` and F2 `Slot::Fixed(6e25)`.
    let typed = |kind: K, item: Item| H {
        style: wide(gs::Style::default()),
        item: Item::default(),
        typed: kind.typed(),
        leaf: None,
        children: vec![H {
            item,
            ..box_of(gs::Style::default(), Vec::new())
        }],
    };
    let span = Edge::Span(Offset::px(-e), Offset::px(-e));
    vec![
        ("I-1 block −100% ×100 at 100", under(L(100.), nested(&block_pct, 100))),
        ("I-1 block −E px ×4", under(L(100.), nested(&block_px, 4))),
        ("I-1 flex column −100% ×100", under(L(100.), nested(&column_pct, 100))),
        ("I-2 grid Px(1e30)", box_of(grid, blocks())),
        (
            "F1 block_auto_margin",
            auto_after(wide(gs::Style::default()), margins(L(0.), Auto, L(0.), L(-e))),
        ),
        (
            "F1 row_cross_auto_margin",
            auto_after(wide(flex(gs::FlexDirection::Row)), margins(L(-e), L(0.), Auto, L(0.))),
        ),
        (
            "F1 row_main_auto_margin",
            auto_after(wide(flex(gs::FlexDirection::Row)), margins(L(0.), Auto, L(0.), L(-e))),
        ),
        ("F1 row_stretch_line_cross", stretch_line),
        (
            "F1 typed_overlay_span",
            typed(K::Stack, Item::of(Slot::Overlay(Anchor { x: span, y: span }))),
        ),
        ("F2 fixed 6e25", typed(K::Row, Item::of(Slot::Fixed(Px::new(6e25))))),
    ]
}

/// R-a on the review escapes: each escaped the parked tree in release
/// (their reports); here every question, answer and published field stays
/// within E, on four schedules and cold, at every space.
#[test]
fn the_review_escapes_stay_in_the_extent() {
    let mut failed = Vec::new();
    for (name, h) in review_escapes() {
        for space in SPACES {
            let (faults, _) = judge(&|| grow(&h), space);
            failed.extend(faults.into_iter().map(|f| format!("{name} {space:?}: {f}")));
        }
    }
    assert!(
        failed.is_empty(),
        "{} faults, first 20:\n{}",
        failed.len(),
        failed[..failed.len().min(20)].join("\n")
    );
}

// ── R-b: each piece is needed ────────────────────────────────────────────────

/// R-a, sequentially (a broken variant is set per thread), on the trees an
/// app builds through its entry and on the raw depth chains: the faults
/// found. A tree built through the entry also never proposes a non-finite
/// length (its runs read admitted operands, D462 (4)).
fn extent_faults(trees: &[(u64, H)]) -> Vec<String> {
    let mut failed = Vec::new();
    let reviewed: Vec<(u64, H)> = review_escapes().into_iter().map(|(_, h)| (0, h)).collect();
    for (seed, h) in trees.iter().chain(&reviewed) {
        for space in SPACES {
            let mut tree = grow(h);
            tree.recount();
            tree.trace_questions();
            tree.compute_root(space, &mut Count::default(), SEQUENTIAL);
            let mut seen = Lengths::default();
            seen.tree(&tree);
            // A raw proposal a run sent (`Lengths::raw_nonfinite`): the
            // root's own question is the space this test passes, SPACES'
            // ∞ and NaN among them, which no run sent.
            let mut root = Lengths::default();
            root.node(&tree);
            if !seen.bounded() || seen.raw_nonfinite > root.raw_nonfinite {
                failed.push(format!("seed {seed} {space:?}: {seen:?}"));
            }
        }
    }
    failed.extend(extent_cases_escape().into_iter().map(str::to_owned));
    for width in PINNED {
        for (name, tree) in [("NaN line", nan_line()), ("thin ratio", thin_ratio())] {
            if escapes(tree, width) {
                failed.push(format!("{name} {width:?}"));
            }
        }
    }
    failed
}

/// R-b (D462 (5), (6)): the build has only the membrane, the fixed-point
/// sources and the entries, and each of them made the identity turns R-a
/// or R-d red. `Style` is the entry `box_style` takes; `Lay` is a typed
/// slot's `Px` and `Fraction`.
#[test]
fn each_membrane_piece_is_needed() {
    on_ui_stack(each_membrane_piece_is_needed_here);
}

fn each_membrane_piece_is_needed_here() {
    use gui::layout::engine::{ExtentSite, set_unguarded_site};
    let (trees, _) = hostile_trees();
    let held = extent_faults(&trees);
    assert!(
        held.is_empty(),
        "R-a red with every piece: {:?}",
        &held[..held.len().min(5)]
    );
    // A piece is needed when turning it off makes R-a or R-d red, so both
    // are green with every piece: an R-d already red names no piece.
    let fixed = fixed_point_faults(&trees, Ask::Asked);
    assert!(
        fixed.is_empty(),
        "R-d red with every piece: {:?}",
        &fixed[..fixed.len().min(5)]
    );
    let at_size: std::collections::BTreeSet<String> = fixed_point_faults(&trees, Ask::AtSize).into_iter().collect();
    let mut missed = Vec::new();
    for site in [
        ExtentSite::Asked,
        ExtentSite::Sealed,
        ExtentSite::Published,
        ExtentSite::Sum,
        ExtentSite::Ratio,
        ExtentSite::Percent,
        ExtentSite::Style,
        ExtentSite::Lay,
        ExtentSite::Measure,
    ] {
        let old = set_unguarded_site(Some(site));
        // Drawn again under the broken piece: `Lay` admits a slot's `Px`
        // and `Fraction` where the draw makes them.
        let (trees, _) = hostile_trees();
        let a = extent_faults(&trees);
        let d = if a.is_empty() {
            fixed_point_faults(&trees, Ask::Asked)
        } else {
            Vec::new()
        };
        // Escapes at the published size that the build with every piece
        // does not have.
        let added = if a.is_empty() && d.is_empty() {
            fixed_point_faults(&trees, Ask::AtSize)
                .into_iter()
                .filter(|f| !at_size.contains(f))
                .count()
        } else {
            0
        };
        set_unguarded_site(old);
        println!(
            "{site:?}: R-a {} R-d {} at size +{added} {:?}",
            a.len(),
            d.len(),
            a.first().or(d.first())
        );
        if a.is_empty() && d.is_empty() && added == 0 {
            missed.push(site);
        }
    }
    assert!(missed.is_empty(), "pieces neither R-a nor R-d needs: {missed:?}");
}

/// R-d (D462 (3), (6)): a container lays its children out in the size it
/// answers, at every node of the R-a trees.
#[test]
fn a_container_lays_its_children_out_in_the_size_it_answers() {
    let (trees, _) = hostile_trees();
    let failed = fixed_point_faults(&trees, Ask::Asked);
    assert!(
        failed.is_empty(),
        "{} faults, first 20:\n{}",
        failed.len(),
        failed[..failed.len().min(20)].join("\n")
    );
}
