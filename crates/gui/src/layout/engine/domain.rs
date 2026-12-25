//! The numeric domain of a layout length (ADR-0055 §7; D447 contract,
//! D462 membrane): finite and within `±E`, `E = 2^25 px`, Blink's
//! `LayoutUnit` maximum as `f32`.
//!
//! A length moves between nodes through three channels only: the question
//! (parent to child), the answer (child to parent) and the placement. The
//! domain is held there, by a membrane, not at the producers of each value
//! (an open set that grew with every review round of IMA-EXTENT):
//!
//! - **M1 [`Asked`]**: a question, admitted where it becomes state. A run
//!   reads only an `Asked` ([`super::In::new`]) and a cache keeps only an
//!   `Asked` key ([`super::cache::NodeCache::store_for`]).
//! - **M2 [`Sealed`]**: an answer, sealed where a run returns it; the cache
//!   keeps only a `Sealed` answer.
//! - **M3 [`Published`]**: a node's placement, admitted where it is
//!   written; its only writers are [`Published::set`] and
//!   [`Published::set_overflow`].
//!
//! Each newtype's field is private and its constructor admits, so a path
//! that skips admission does not compile. Inside a run the operands are
//! admitted channel values and entry-clamped styles and scalars, so a run
//! cannot reach `±∞` or NaN (about `2^107` of headroom against `f32`'s
//! `2^128`). Three more kinds of site remain, closed lists:
//!
//! - **The fixed point** (D462 (3)): a container lays its children out in
//!   the size it answers, so where its own size can leave the domain from
//!   its content ([`Site::Sum`]), a ratio ([`Site::Ratio`]) or a
//!   percentage over 1 ([`Site::Percent`]), it is admitted there, before
//!   the children run.
//! - **The entries** (D462 (4)): a style's lengths when it is built
//!   ([`Site::Style`]), a typed slot's lengths when they are made
//!   ([`Site::Lay`]), a leaf's measure ([`Site::Measure`]).
//!
//! [`admit`] is one function, the same in every build: there is no
//! debug-only check, so ordinary CSS cannot panic a debug build.
//! Saturation is defined behaviour, not a fault: legal CSS reaches it. Each
//! repaired value is counted on the thread that made it and summed once
//! per pass into [`super::Stats::saturated`].

use std::cell::Cell;

/// `2^25 px`, Blink's and WebKit's `LayoutUnit` maximum (int32 with six
/// fraction bits), Ladybird's `CSSPixels`, and D358's row cap.
pub const EXTENT: f32 = 33_554_432.0;

/// `|x|`'s bits at most this: `x` is in the domain (finite, `|x| <= E`).
const EXTENT_BITS: u32 = 0x4c00_0000;

/// D463's measurement arm: built with `RUSTFLAGS=--cfg gui_admit_identity`,
/// every admission is the identity and its checks compile away, so the two
/// arms are one source tree differing by one cfg. Never set otherwise.
const IDENTITY: bool = cfg!(gui_admit_identity);

crate::engine::engine_local! {
    /// Values saturated on this thread since the last [`take`].
    [Fresh] static SATURATED: Cell<u32> = const { Cell::new(0) };
}

#[cfg(any(test, feature = "testing"))]
crate::engine::engine_local! {
    /// A deliberately broken variant: the admission at this site is the
    /// identity.
    [Fresh] static SKIP: Cell<Option<Site>> = const { Cell::new(None) };
}

/// The sites that admit a length: the three channels, the fixed-point
/// sources and the entries (D462). Each is named for its broken variant
/// ([`set_unguarded_site`]), which the referees must catch (R-b).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Site {
    /// M1: a question, where it becomes state ([`Asked`]).
    Asked,
    /// M2: an answer, where a run returns it ([`Sealed`]).
    Sealed,
    /// M3: a placement, where it is written ([`Published`]).
    Published,
    /// Fixed point (d): a container's own size from its content and
    /// insets, before its children are laid out in it.
    Sum,
    /// Fixed point (c): an aspect ratio's transfer between axes.
    Ratio,
    /// Fixed point (b): a percentage over 1 or a `calc()` against its
    /// basis.
    Percent,
    /// An entry: an absolute style length, when the style is built.
    Style,
    /// An entry: a typed slot's length or fraction (`Px`, `Fraction`).
    Lay,
    /// An entry: a leaf's measured size and lines (app code).
    Measure,
    /// A channel: a table's column offsets and widths, sums of its cells'
    /// answers that cross to its row groups and rows (D468 A2,
    /// `typed::table::Grid::admitted`).
    Grid,
}

/// Make the admission at `site` the identity on this thread (a
/// deliberately broken variant for the referees that must catch it); the
/// setting it had.
#[cfg(any(test, feature = "testing"))]
pub fn set_unguarded_site(site: Option<Site>) -> Option<Site> {
    SKIP.replace(site)
}

#[inline(always)]
fn skipped(site: Site) -> bool {
    #[cfg(any(test, feature = "testing"))]
    return SKIP.get() == Some(site);
    #[cfg(not(any(test, feature = "testing")))]
    {
        let _ = site;
        false
    }
}

/// `x` admitted to the domain at `site` (D462 (1)): unchanged when
/// `|x| <= E` (one compare, predicted taken), `±E` when beyond it or
/// infinite, 0 when NaN, as Blink's `saturated_cast`. The same in every
/// build; a repair is counted.
#[inline(always)]
pub(super) fn admit(x: f32, site: Site) -> f32 {
    if IDENTITY || x.abs() <= EXTENT {
        x
    } else {
        repair(x, site)
    }
}

#[cold]
#[inline(never)]
fn repair(x: f32, site: Site) -> f32 {
    if skipped(site) {
        return x;
    }
    SATURATED.set(SATURATED.get().saturating_add(1));
    if x.is_nan() { 0.0 } else { EXTENT.copysign(x) }
}

/// An absolute style length entering the tree (D462 (4)): admitted once,
/// when the style is built (`BoxStyle::settled`).
#[inline(always)]
pub(crate) fn style_length(x: f32) -> f32 {
    admit(x, Site::Style)
}

/// A style weight (`flex-grow`, `flex-shrink`, a track's `fr`) entering
/// the tree: in `[0, E]` (D462 (4)); NaN and a negative weight are 0, as
/// CSS rejects them.
#[inline(always)]
pub(crate) fn style_weight(x: f32) -> f32 {
    if (0.0..=EXTENT).contains(&x) {
        x
    } else {
        repair_weight(x)
    }
}

#[cold]
#[inline(never)]
fn repair_weight(x: f32) -> f32 {
    if skipped(Site::Style) {
        return x;
    }
    SATURATED.set(SATURATED.get().saturating_add(1));
    if x > 0.0 { EXTENT } else { 0.0 }
}

/// The smallest and largest aspect ratio a style keeps (D462 (4)), so a
/// transfer between axes moves a length by at most `2^25` either way.
pub(crate) const RATIO: (f32, f32) = (1.0 / EXTENT, EXTENT);

/// An aspect ratio entering the tree, finite and positive: in
/// [`RATIO`].
#[inline(always)]
pub(crate) fn style_ratio(x: f32) -> f32 {
    if (RATIO.0..=RATIO.1).contains(&x) {
        x
    } else {
        repair_ratio(x)
    }
}

#[cold]
#[inline(never)]
fn repair_ratio(x: f32) -> f32 {
    if skipped(Site::Style) {
        return x;
    }
    SATURATED.set(SATURATED.get().saturating_add(1));
    if x.is_nan() { 1.0 } else { x.clamp(RATIO.0, RATIO.1) }
}

/// A typed slot's length or fraction, admitted where it is made
/// (`typed::Px`, `typed::Fraction`).
#[inline(always)]
pub(crate) fn lay_length(x: f32) -> f32 {
    admit(x, Site::Lay)
}

/// Whether a percentage resolves inside the domain against any basis in
/// it: `|p| <= 1`. One over 1 is resolved as a `calc()`, which saturates
/// at [`Site::Percent`]; a broken variant keeps it a plain percentage.
#[inline(always)]
pub(crate) fn plain_percent(p: f32) -> bool {
    p.abs() <= 1.0 || wide_percent_skipped()
}

#[cold]
#[inline(never)]
fn wide_percent_skipped() -> bool {
    skipped(Site::Percent)
}

/// The largest magnitude among `xs`, as bits: an IEEE magnitude orders as
/// its bits and every NaN's lie above infinity's, so one compare with
/// [`EXTENT_BITS`] judges them all. One unsigned max per lane over a fixed
/// array, which LLVM turns into vector `umax` (D463 (3)).
#[inline(always)]
fn widest<const N: usize>(xs: &[f32; N]) -> u32 {
    let mut m = 0_u32;
    for x in xs {
        m = m.max(x.to_bits() & 0x7fff_ffff);
    }
    m
}

fn rect_with(r: taffy::Rect<f32>, f: impl Fn(f32) -> f32) -> taffy::Rect<f32> {
    taffy::Rect {
        left: f(r.left),
        right: f(r.right),
        top: f(r.top),
        bottom: f(r.bottom),
    }
}

fn line_with(b: taffy::Baselines, f: impl Fn(f32) -> f32) -> taffy::Baselines {
    taffy::Baselines {
        first: b.first.map(&f),
        last: b.last.map(f),
    }
}

/// What a leaf's [`super::Measure`] answered (app code), admitted
/// (D462 (4)). Lines are rare, so an absent one costs a tag test.
#[inline(always)]
pub(super) fn measured(m: super::Measured) -> super::Measured {
    #[rustfmt::skip]
    let all = [
        m.size.width, m.size.height,
        m.baselines.first.unwrap_or(0.0), m.baselines.last.unwrap_or(0.0),
    ];
    if IDENTITY || widest(&all) <= EXTENT_BITS {
        m
    } else {
        repair_measured(m)
    }
}

#[cold]
#[inline(never)]
fn repair_measured(m: super::Measured) -> super::Measured {
    let f = |x| admit(x, Site::Measure);
    super::Measured {
        size: m.size.map(f),
        baselines: line_with(m.baselines, f),
    }
}

// ── M1: the question ─────────────────────────────────────────────────────────

#[inline(always)]
fn space(a: taffy::AvailableSpace) -> f32 {
    match a {
        taffy::AvailableSpace::Definite(x) => x,
        _ => 0.0,
    }
}

/// The six lengths of a question (an absent one is 0, in the domain).
#[inline(always)]
fn question_lengths(p: &taffy::LayoutInput) -> [f32; 6] {
    let (k, s) = (p.known_dimensions, p.parent_size);
    [
        k.width.unwrap_or(0.0),
        k.height.unwrap_or(0.0),
        s.width.unwrap_or(0.0),
        s.height.unwrap_or(0.0),
        space(p.available_space.width),
        space(p.available_space.height),
    ]
}

/// Whether every length of a question is in the domain (a lookup that
/// missed re-probes with the admitted question only when not).
#[inline(always)]
pub(super) fn question_inside(p: &taffy::LayoutInput) -> bool {
    widest(&question_lengths(p)) <= EXTENT_BITS
}

/// M1: a question admitted where it becomes state (D462 (2)): the only
/// thing a run reads ([`super::In::new`]) and the only key a cache keeps
/// ([`super::cache::NodeCache::store_for`]). Its field is private and
/// [`Asked::admit`] is its one constructor, so a path that skips admission
/// does not compile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked(taffy::LayoutInput);

impl Asked {
    /// `p`'s known sizes, parent sizes and definite available sizes
    /// admitted; keywords pass through.
    #[inline(always)]
    pub(super) fn admit(p: taffy::LayoutInput) -> Self {
        if IDENTITY || question_inside(&p) {
            Self(p)
        } else {
            Self(repair_question(p))
        }
    }

    /// The admitted question.
    #[inline(always)]
    pub(super) fn input(&self) -> taffy::LayoutInput {
        self.0
    }
}

#[cold]
#[inline(never)]
fn repair_question(mut p: taffy::LayoutInput) -> taffy::LayoutInput {
    let known = |o: Option<f32>| o.map(|x| admit(x, Site::Asked));
    let space = |a: taffy::AvailableSpace| match a {
        taffy::AvailableSpace::Definite(x) => taffy::AvailableSpace::Definite(admit(x, Site::Asked)),
        keyword => keyword,
    };
    p.known_dimensions = p.known_dimensions.map(known);
    p.parent_size = p.parent_size.map(known);
    p.available_space = p.available_space.map(space);
    p
}

// ── M2: the answer ───────────────────────────────────────────────────────────

/// Whether a margin set holds no NaN. Taffy keeps its parts private, and
/// NaN is the one value unequal to itself: the set is equal to itself
/// exactly when neither part is NaN.
#[inline(always)]
#[expect(
    clippy::eq_op,
    reason = "the self-comparison is the NaN test: Taffy exposes no part to test"
)]
fn holds_no_nan(set: taffy::CollapsibleMarginSet) -> bool {
    set == set
}

/// A margin set inside the domain on both sides: collapsing it with a
/// margin just past `E` changes it (the referee's own test), and it holds
/// no NaN.
#[inline(always)]
fn margins_inside(set: taffy::CollapsibleMarginSet) -> bool {
    use taffy::CollapsibleMarginSet as M;
    set == M::ZERO || {
        let past = EXTENT.next_up();
        holds_no_nan(set) && set.collapse_with_margin(past) != set && set.collapse_with_margin(-past) != set
    }
}

/// A margin set's parts admitted. Taffy keeps them private, so each is
/// found by bisection on its bits through `collapse_with_margin`, whose
/// result equals the set exactly when the margin does not pass the part
/// (cold: only a set beyond the domain, or NaN, gets here).
#[cold]
#[inline(never)]
fn repair_margins(set: taffy::CollapsibleMarginSet) -> taffy::CollapsibleMarginSet {
    use taffy::CollapsibleMarginSet as M;
    if skipped(Site::Sealed) {
        return set;
    }
    // The positive part alone (the negative pinned to -inf), and the
    // negative alone (the positive pinned to +inf).
    let pos = set.collapse_with_margin(f32::NEG_INFINITY);
    let neg = set.collapse_with_margin(f32::INFINITY);
    let part = |only: M, sign: f32| -> f32 {
        if !holds_no_nan(only) {
            return admit(f32::NAN, Site::Sealed);
        }
        let reaches = |x: f32| only.collapse_with_margin(sign * x) == only;
        if reaches(EXTENT.next_up()) {
            return admit(sign * f32::INFINITY, Site::Sealed);
        }
        // The largest magnitude in [0, E] the part reaches.
        let (mut lo, mut hi) = (0_u32, EXTENT_BITS);
        while lo < hi {
            let mid = lo.saturating_add(hi.saturating_sub(lo).div_ceil(2));
            if reaches(f32::from_bits(mid)) {
                lo = mid
            } else {
                hi = mid.saturating_sub(1)
            }
        }
        sign * f32::from_bits(lo)
    };
    M::from_margin(part(pos, 1.0)).collapse_with_margin(part(neg, -1.0))
}

/// M2: an answer sealed where a run returns it (D462 (2)): size,
/// baselines, overflow, the margin sets and the out-of-flow area, the one
/// form [`super::cache::NodeCache::store_for`] keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct Sealed(taffy::LayoutOutput);

impl Sealed {
    /// `out`'s lengths admitted: one reduction, repaired on a cold path.
    #[inline(always)]
    pub(super) fn seal(out: taffy::LayoutOutput) -> Self {
        let o = out.scrollable_overflow_rect;
        let area = out
            .oof_positioning_area
            .map_or([0.0; 4], |a| [a.size.width, a.size.height, a.offset.x, a.offset.y]);
        #[rustfmt::skip]
        let all = [
            out.size.width, out.size.height,
            out.baselines.first.unwrap_or(0.0), out.baselines.last.unwrap_or(0.0),
            o.left, o.right, o.top, o.bottom, area[0], area[1], area[2], area[3],
        ];
        if IDENTITY
            || (widest(&all) <= EXTENT_BITS && margins_inside(out.top_margin) && margins_inside(out.bottom_margin))
        {
            Self(out)
        } else {
            Self(repair_output(out))
        }
    }

    /// The sealed answer.
    #[inline(always)]
    pub(super) fn output(&self) -> &taffy::LayoutOutput {
        &self.0
    }

    /// The sealed answer, given up.
    #[inline(always)]
    pub(super) fn into_output(self) -> taffy::LayoutOutput {
        self.0
    }
}

#[cold]
#[inline(never)]
fn repair_output(mut out: taffy::LayoutOutput) -> taffy::LayoutOutput {
    let f = |x| admit(x, Site::Sealed);
    out.size = out.size.map(f);
    out.baselines = line_with(out.baselines, f);
    out.scrollable_overflow_rect = rect_with(out.scrollable_overflow_rect, f);
    if let Some(a) = &mut out.oof_positioning_area {
        a.size = a.size.map(f);
        a.offset = a.offset.map(f);
    }
    if !margins_inside(out.top_margin) {
        out.top_margin = repair_margins(out.top_margin);
    }
    if !margins_inside(out.bottom_margin) {
        out.bottom_margin = repair_margins(out.bottom_margin);
    }
    out
}

/// An intrinsic pair as it leaves its node (M2 at the pair's exit).
#[inline(always)]
pub(super) fn seal_pair(p: [f32; 2]) -> [f32; 2] {
    if IDENTITY || widest(&p) <= EXTENT_BITS {
        p
    } else {
        p.map(|x| admit(x, Site::Sealed))
    }
}

/// An overflow rect patched into a kept answer after its run (a positioned
/// box moved), sealed as the answer's own is.
#[inline(always)]
pub(super) fn seal_overflow(r: taffy::Rect<f32>) -> taffy::Rect<f32> {
    if IDENTITY || widest(&[r.left, r.right, r.top, r.bottom]) <= EXTENT_BITS {
        r
    } else {
        rect_with(r, |x| admit(x, Site::Sealed))
    }
}

// ── M3: the placement ────────────────────────────────────────────────────────

/// A placement's 22 lengths, gathered by reference into one array.
#[inline(always)]
fn placement_lengths(l: &taffy::Layout) -> [f32; 22] {
    let (o, b, p, m) = (&l.scrollable_overflow_rect, &l.border, &l.padding, &l.margin);
    #[rustfmt::skip]
    let all = [
        l.location.x, l.location.y, l.size.width, l.size.height,
        l.scrollbar_size.width, l.scrollbar_size.height,
        o.left, o.right, o.top, o.bottom, b.left, b.right, b.top, b.bottom,
        p.left, p.right, p.top, p.bottom, m.left, m.right, m.top, m.bottom,
    ];
    all
}

/// M3: a node's placement, admitted where it is written (D462 (2)). Its
/// field is private: [`Published::set`] and [`Published::set_overflow`]
/// are its only writers, so every algorithm's placement crosses here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Published(taffy::Layout);

impl std::ops::Deref for Published {
    type Target = taffy::Layout;

    #[inline(always)]
    fn deref(&self) -> &taffy::Layout {
        &self.0
    }
}

impl Published {
    /// Write `l` when it differs from the placement held; whether it did
    /// (the node moved). D463: the admission is fused into that compare,
    /// one pass over the 22 lengths and one branch; a placement equal to
    /// the one held is not admitted again (that one was), and NaN, never
    /// equal, always is.
    #[inline(always)]
    pub(super) fn set(&mut self, l: &taffy::Layout) -> bool {
        let (old, new) = (placement_lengths(&self.0), placement_lengths(l));
        let mut differ = false;
        let mut m = 0_u32;
        for (a, b) in old.iter().zip(&new) {
            differ |= a != b;
            m = m.max(b.to_bits() & 0x7fff_ffff);
        }
        if !differ && self.0.order == l.order {
            return false;
        }
        if IDENTITY || m <= EXTENT_BITS {
            self.0 = *l;
            true
        } else {
            self.set_repaired(l)
        }
    }

    #[cold]
    #[inline(never)]
    fn set_repaired(&mut self, l: &taffy::Layout) -> bool {
        let f = |x| admit(x, Site::Published);
        let l = taffy::Layout {
            order: l.order,
            location: l.location.map(f),
            size: l.size.map(f),
            scrollable_overflow_rect: rect_with(l.scrollable_overflow_rect, f),
            scrollbar_size: l.scrollbar_size.map(f),
            border: rect_with(l.border, f),
            padding: rect_with(l.padding, f),
            margin: rect_with(l.margin, f),
        };
        let moved = l != self.0;
        self.0 = l;
        moved
    }

    /// [`Published::set`] for a writer whose sibling order is published
    /// apart (a typed container's links): `order` is written, and only the
    /// geometry says whether the node moved.
    #[inline(always)]
    pub(super) fn set_geometry(&mut self, l: &taffy::Layout) -> bool {
        self.0.order = l.order;
        self.set(l)
    }

    /// Write the overflow rect alone; whether it changed.
    #[inline(always)]
    pub(super) fn set_overflow(&mut self, r: taffy::Rect<f32>) -> bool {
        let l = taffy::Layout {
            scrollable_overflow_rect: r,
            ..self.0
        };
        self.set(&l)
    }
}

/// The values saturated on this thread since the last call.
pub(super) fn take() -> u32 {
    SATURATED.replace(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admits_counts_and_keeps_the_domain_unchanged() {
        let _ = take();
        for x in [0.0, -0.0, 1.5, EXTENT, -EXTENT, EXTENT.next_down()] {
            assert_eq!(admit(x, Site::Sum).to_bits(), x.to_bits());
        }
        assert_eq!(take(), 0);
        assert_eq!(admit(EXTENT.next_up(), Site::Sum), EXTENT);
        assert_eq!(admit(-f32::INFINITY, Site::Sum), -EXTENT);
        assert_eq!(admit(f32::NAN, Site::Sum).to_bits(), 0);
        assert_eq!(admit(6e25, Site::Measure), EXTENT);
        assert_eq!(take(), 4);
        let old = set_unguarded_site(Some(Site::Sum));
        assert_eq!(admit(6e25, Site::Sum), 6e25);
        assert_eq!(admit(6e25, Site::Ratio), EXTENT);
        set_unguarded_site(old);
        assert_eq!(take(), 1);
    }

    /// The reduction judges NaN, infinity and `E`'s neighbours as `admit`.
    #[test]
    fn one_reduction_agrees_with_admit_on_every_magnitude() {
        for x in [
            0.0,
            1e-45,
            1.0,
            EXTENT.next_down(),
            EXTENT,
            EXTENT.next_up(),
            1e30,
            f32::MAX,
        ] {
            for v in [x, -x] {
                assert_eq!(widest(&[v]) <= EXTENT_BITS, v.abs() <= EXTENT, "{v}");
            }
        }
        for v in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, -f32::NAN] {
            assert!(widest(&[v]) > EXTENT_BITS, "{v}");
        }
    }

    /// A margin set's parts are found exactly by bisection and admitted.
    #[test]
    fn a_margin_set_is_sealed_part_by_part() {
        use taffy::CollapsibleMarginSet as M;
        let _ = take();
        for (pos, neg) in [
            (3.0, -2.5),
            (EXTENT, -1.0),
            (1e30, -7.0),
            (0.5, -f32::INFINITY),
            (f32::INFINITY, -f32::INFINITY),
        ] {
            let set = M::from_margin(pos).collapse_with_margin(neg);
            let want = M::from_margin(pos.min(EXTENT)).collapse_with_margin(neg.max(-EXTENT));
            let got = if margins_inside(set) { set } else { repair_margins(set) };
            assert_eq!(got, want, "{pos} {neg}");
        }
        let nan = M::from_margin(f32::NAN).collapse_with_margin(4.0);
        assert!(!margins_inside(nan));
        assert_eq!(repair_margins(nan), M::from_margin(4.0));
        let _ = take();
    }

    /// M3: an equal placement is not written; a changed one is admitted
    /// in all 22 lengths; NaN is never equal.
    #[test]
    fn a_placement_is_admitted_where_it_is_written() {
        let mut p = Published::default();
        let mut l = taffy::Layout::with_order(0);
        assert!(!p.set(&l));
        l.location.x = 3.0;
        assert!(p.set(&l));
        assert!(!p.set(&l));
        l.margin.left = -1e30;
        l.padding.top = f32::NAN;
        assert!(p.set(&l));
        assert_eq!((p.margin.left, p.padding.top), (-EXTENT, 0.0));
        // The same NaN placement again repairs to what is held: not moved.
        assert!(!p.set(&l));
        assert!(p.set_overflow(taffy::Rect {
            left: 0.0,
            right: f32::INFINITY,
            top: 0.0,
            bottom: 1.0,
        }));
        assert_eq!(p.scrollable_overflow_rect.right, EXTENT);
        let _ = take();
    }
}
