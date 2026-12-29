//! The one reader of what the screen showed ([`Shown`]): every point an
//! event carries, every box and text it is hit in and every place
//! something is put on screen by (the cursor, an input method's window)
//! is read through it, off one frame the compositor presented, never off
//! the frame laid out since (ADR-0015, "one frame per question").
//!
//! Why one type: rounds 9 to 11 of the clip review each found a payload
//! or a lookup that read the frame laid out where the frame shown was
//! meant (a click's bounds, a removed node's cursor, the input method's
//! caret, a text area's scroll copied at paint): every rule written next
//! to the code it governed was missed somewhere else. Here the geometry
//! of the frame shown has no other way out: what maps a point
//! ([`Anchor`], [`Placing`]) and the index it is found by ([`HitKeys`])
//! are private to this module, and the input side's code reads a node's
//! box, its text and its scroll only by asking a [`Shown`]; the source
//! check `tests/shown_reads.rs` fails a dispatch path that reads the
//! frame laid out's geometry itself. The frame laid out answers only
//! what has no geometry: a node's identity and its behaviour (handlers,
//! fields, spans by identity), as Blink keeps the hit result's geometry
//! with the hit (`HitTestResult::SetNodeAndPosition`) and asks the node
//! only for what it does.

use crate::compositor::motion;
use crate::compositor::{Hit, HitTarget, NodeKey, Presented, RecipientGeometry, ShownText};
use crate::geometry::Bounds;
use crate::layout::{Content, Frame, FrameNode, Scroll};
use crate::style::{Cursor, ResolvedText};
use crate::text::TextSystem;

use super::{ScrollIndex, node_of, owner_of, visited};

/// The input side's reader of laid-out geometry ([`crate::layout::Sight`]),
/// made here alone: what `interact.rs` reads of the frame laid out, it
/// reads through this module, by [`Shown`] or by one of the `laid_`
/// readers below, each named for the model it serves.
#[derive(Clone, Copy)]
pub(crate) struct Sight(());

/// The input side's [`Sight`].
const SIGHT: Sight = Sight(());

/// A node's scroll as laid out: the scroll model (the offset and range
/// the UI holds, which wheels, autoscroll and the compositor's deltas
/// step, and which nodes are scroll containers). Never where a point
/// lands: that is [`Shown`]'s.
pub(super) fn laid_scroll(node: &FrameNode) -> Option<Scroll> {
    node.scroll(SIGHT)
}

/// A field's content box as laid out: keyboard editing and the field's
/// scroll model work in it (a line up or down is the text laid out now).
pub(super) fn laid_content_box(node: &FrameNode) -> Bounds {
    node.content_box(SIGHT)
}

/// The window as laid out: a menu lies in it.
pub(super) fn laid_viewport(frame: &Frame) -> Bounds {
    frame.viewport(SIGHT)
}

/// A node's box in layout space, with ancestor scroll translations at zero.
pub(super) fn laid_bounds(node: &FrameNode) -> Bounds {
    node.bounds(SIGHT)
}

/// A hit table's boxes by node key, sorted: the box a node was shown as is
/// found by a binary search ([`Anchor::of`]). Made once per hit table
/// (shared by every frame a scroll or an animation composed of the same
/// commit), its buffer kept.
#[derive(Debug, Default)]
pub(super) struct HitKeys {
    /// The table it was made of.
    table: Option<std::sync::Arc<[Hit]>>,
    /// Each box's key, and its place in the table.
    keys: Vec<(NodeKey, u32)>,
}

impl HitKeys {
    /// Index `hits`, unless it is the table indexed already.
    pub(super) fn fill(&mut self, hits: &std::sync::Arc<[Hit]>) {
        if self.table.as_ref().is_some_and(|t| std::sync::Arc::ptr_eq(t, hits)) {
            return;
        }
        self.keys.clear();
        self.keys.extend(
            hits.iter()
                .enumerate()
                .filter_map(|(i, h)| Some((h.target.key, u32::try_from(i).ok()?))),
        );
        self.keys.sort_unstable_by_key(|e| e.0);
        self.table = Some(std::sync::Arc::clone(hits));
    }

    /// The box of `hits` that node `i` of `frame` was shown as: by its key
    /// and the instance that made it.
    fn find<'a>(&self, hits: &'a [Hit], frame: &Frame, i: usize) -> Option<(u32, &'a Hit)> {
        debug_assert!(
            self.table.as_deref().is_some_and(|t| std::ptr::eq(t, hits)),
            "asked of the table it indexed"
        );
        let key = NodeKey::of(frame.node(i)?.id);
        let owner = owner_of(frame, i);
        let from = self.keys.partition_point(|e| e.0 < key);
        self.keys
            .get(from..)?
            .iter()
            .take_while(|e| e.0 == key)
            .filter_map(|e| Some((e.1, hits.get(usize::try_from(e.1).ok()?)?)))
            .inspect(|(_, h)| debug_assert_eq!(h.target.key, key, "the index pairs each key with its own box"))
            .find(|(_, h)| h.target.owner == owner)
    }
}

/// The enclosure of a rectangle in the window this layout will draw.
pub(crate) fn laid_painted_rect(frame: &Frame, i: usize, rect: Bounds) -> Bounds {
    Placing::Laid(laid_matrix(frame, i)).rect(rect)
}

/// The window point `p` where the frame this layout will draw has it, in the
/// layout space of node `i` (every scroll, scale, flip and turn above it
/// undone: the inverse of the map [`laid_painted_rect`] applies); `None`
/// under a scale of 0, where nothing maps back.
pub(crate) fn laid_local_point(frame: &Frame, i: usize, p: (f32, f32)) -> Option<(f32, f32)> {
    Placing::Laid(laid_matrix(frame, i)).laid_at(p)
}

/// Where an event point lies for a node, as the frame the event was
/// routed in showed it: the one rule every event's point is mapped by (a
/// node's own point, an inline span's, a text offset's, a drag's), read
/// off that frame's property trees (its transform's offset as the
/// compositor scrolled and moved it, every scale and turn above it as
/// composed then) and the box the frame showed the node as, never the
/// frame laid out since. Blink records the local point of a hit in the
/// same walk, over the same geometry, as it picks the node
/// (`HitTestResult::SetNodeAndPosition`, `hit_test_result.cc:210-219`),
/// and maps between spaces through one mapper over the property trees
/// (`GeometryMapper::SourceToDestinationProjection`,
/// `geometry_mapper.h:43`).
#[derive(Clone, Copy)]
struct Anchor<'a> {
    props: &'a crate::scene::Properties,
    /// Device pixels to the logical one.
    scale: f32,
    /// The box shown in its paint space, before the transform's offset.
    bounds: Bounds,
    transform: u32,
    /// The box is the node's own (not an ancestor's it is carried with).
    own: bool,
    /// Where the node the box belongs to lies in the frame laid out: the
    /// origin an event's point is given from (a point is the node's
    /// identity there, its geometry the frame shown's).
    origin: (f32, f32),
    /// The text the node asked about showed input in the box, when the
    /// box is its own ([`ShownText`]): what a span or a text offset is hit
    /// in, as the frame showed it.
    text: Option<&'a std::sync::Arc<ShownText>>,
}

impl<'a> Anchor<'a> {
    /// Node `i` of `frame` as `shown` showed it. Both pointer hits and
    /// transparent recipients can have their own record. A node missing
    /// from the presentation inherits the space of its nearest recorded ancestor.
    fn of(shown: &'a Presented, keys: &HitKeys, frame: &Frame, i: usize) -> Option<Self> {
        let mut at = Some(i);
        while let Some(k) = at {
            visited();
            let node = frame.node(k)?;
            let own = k == i;
            let geometry = if let Some((place, hit)) = keys.find(&shown.hits, frame, k) {
                let text = if own {
                    shown
                        .texts
                        .binary_search_by_key(&place, |e| e.0)
                        .ok()
                        .and_then(|at| shown.texts.get(at).map(|e| &e.1))
                } else {
                    None
                };
                Some((hit.rect, hit.transform, text))
            } else {
                RecipientGeometry::find(&shown.recipients, NodeKey::of(node.id))
                    .filter(|r| node_of(frame, r.target) == Some(k))
                    .map(|r| (r.rect, r.transform, r.text.as_ref().filter(|_| own)))
            };
            if let Some((bounds, transform, text)) = geometry {
                let b = node.bounds(SIGHT);
                return Some(Self {
                    props: &shown.properties,
                    scale: if shown.scale > 0.0 { shown.scale } else { 1.0 },
                    bounds,
                    transform,
                    own,
                    origin: (b.x, b.y),
                    text,
                });
            }
            at = node.parent;
        }
        None
    }

    /// The scales and turns above the box, the innermost first (physical
    /// pixels), as the renderer composes them; `None` for none.
    fn matrix(&self) -> Option<[f32; 6]> {
        self.props
            .matrices(self.transform, 0)
            .map(|g| g.matrix())
            .reduce(crate::gpu::path::then)
    }

    /// Where the box's corner lies before any scale or turn (logical).
    fn corner(&self) -> (f32, f32) {
        let off = self.props.transform(self.transform).offset;
        (self.bounds.x + off.0, self.bounds.y + off.1)
    }

    /// `p` on screen (logical) from the box's corner, every scale and
    /// turn above it undone; `None` under a scale of 0.
    fn local(&self, (x, y): (f32, f32)) -> Option<(f32, f32)> {
        let s = self.scale;
        let q = match self.matrix() {
            Some(m) => {
                let q = crate::gpu::path::apply(crate::gpu::path::invert(m)?, [x * s, y * s]);
                (q[0] / s, q[1] / s)
            }
            None => (x, y),
        };
        let c = self.corner();
        Some((q.0 - c.0, q.1 - c.1))
    }

    /// Where `local` (from the box's corner) shows on screen: [`Self::local`]
    /// undone (on the way back from the frame laid out, [`Placing::shown_at`]).
    fn screen(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let s = self.scale;
        let c = self.corner();
        let q = (x + c.0, y + c.1);
        match self.matrix() {
            Some(m) => {
                let p = crate::gpu::path::apply(m, [q.0 * s, q.1 * s]);
                (p[0] / s, p[1] / s)
            }
            None => q,
        }
    }

    /// How far `p` is from the box on screen, and the point in the middle of
    /// the box nearest to it ([`Around::middle`]), with `p` in the box were
    /// each side at least `least` long; `None` farther out. Along the box's
    /// own sides, turned as they may be, in lengths on screen.
    fn beside(&self, p: (f32, f32), least: f32) -> Option<(f32, (f32, f32))> {
        let (w, h) = (self.bounds.width, self.bounds.height);
        let o = self.screen((0.0, 0.0));
        let long = |to: (f32, f32)| (to.0 - o.0).hypot(to.1 - o.1);
        let (wide, high) = (long(self.screen((w, 0.0))), long(self.screen((0.0, h))));
        if !(w > 0.0 && h > 0.0 && wide > 0.0 && high > 0.0) {
            return None;
        }
        let (x, y) = self.local(p)?;
        let (x, y) = (x * (wide / w), y * (high / h));
        let past = |at: f32, side: f32| (-at).max(at - side).max(0.0);
        let grows = |side: f32| ((least - side) / 2.0).max(0.0);
        let (dx, dy) = (past(x, wide), past(y, high));
        if dx > grows(wide) || dy > grows(high) {
            return None;
        }
        let r = wide.min(high) / 2.0;
        let (mx, my) = (x.min(wide - r).max(r), y.min(high - r).max(r));
        Some((dx.hypot(dy), self.screen((mx * (w / wide), my * (h / high)))))
    }

    fn rect(&self, rect: Bounds) -> Bounds {
        let (x, y) = self.corner();
        let rect = rect.translated(x - self.origin.0, y - self.origin.1);
        self.matrix().map_or(rect, |m| affine_bounds(rect, m, self.scale))
    }
}

/// The enclosing box of a logical rectangle through a paint matrix in
/// physical pixels.
fn affine_bounds(b: Bounds, matrix: [f32; 6], scale: f32) -> Bounds {
    if let [1.0, 0.0, 0.0, 1.0, x, y] = matrix {
        return b.translated(x / scale, y / scale);
    }
    let corners = [(b.x, b.y), (b.right(), b.y), (b.x, b.bottom()), (b.right(), b.bottom())];
    let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for (x, y) in corners {
        let [x, y] = crate::gpu::path::apply(matrix, [x * scale, y * scale]);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    Bounds {
        x: x0 / scale,
        y: y0 / scale,
        width: (x1 - x0) / scale,
        height: (y1 - y0) / scale,
    }
}

/// How an event point maps to where the frame laid out has it for a node
/// ([`Shown::to_node`]): through the box the frame shown showed it as,
/// or, when the frame laid out is the one shown, through its own scales
/// and turns (`None`: none); `Nowhere`: a frame was shown and no box of
/// the node's chain was in it (made since): use its laid scroll
/// translation, and nothing of its own (a span, a text offset) is hit.
#[derive(Clone, Copy)]
enum Placing<'a> {
    Shown(Anchor<'a>),
    Laid(Option<[f32; 6]>),
    Nowhere((f32, f32)),
}

impl Placing<'_> {
    fn rect(self, b: Bounds) -> Bounds {
        match self {
            Self::Shown(a) => a.rect(b),
            Self::Laid(None) => b,
            Self::Laid(Some(m)) => affine_bounds(b, m, 1.0),
            Self::Nowhere((x, y)) => b.translated(x, y),
        }
    }

    /// `p` on screen in the frame laid out; `None` under a scale of 0.
    fn laid_at(self, p: (f32, f32)) -> Option<(f32, f32)> {
        match self {
            Self::Shown(a) => a.local(p).map(|(x, y)| (a.origin.0 + x, a.origin.1 + y)),
            Self::Laid(None) => Some(p),
            Self::Nowhere((x, y)) => Some((p.0 - x, p.1 - y)),
            Self::Laid(Some(m)) => {
                let q = crate::gpu::path::apply(crate::gpu::path::invert(m)?, [p.0, p.1]);
                Some((q[0], q[1]))
            }
        }
    }
}

/// The scales and turns node `i` of `frame` and its ancestors are painted
/// at, each about its origin, the innermost first (logical pixels): the
/// frame laid out as paint draws it; `None` for none.
fn laid_matrix(frame: &Frame, i: usize) -> Option<[f32; 6]> {
    let start = frame.window_rect(i, Bounds::default());
    let mut m = (start.x != 0.0 || start.y != 0.0).then_some([1.0, 0.0, 0.0, 1.0, start.x, start.y]);
    let mut at = Some(i);
    while let Some(k) = at {
        visited();
        let Some(n) = frame.node(k) else { break };
        let t = n.look.transform;
        if !t.is_identity() {
            let bounds = frame.window_rect(k, n.bounds(SIGHT));
            let g = crate::scene::GroupTransform {
                origin: (bounds.x + t.origin.0, bounds.y + t.origin.1),
                scale: t.scales(),
                rotate: t.rotate,
            };
            m = Some(m.map_or_else(|| g.matrix(), |inner| crate::gpu::path::then(inner, g.matrix())));
        }
        at = n.parent;
    }
    m
}

crate::engine::engine_local! {
    /// The text system the frames no renderer presented are painted with
    /// for hit testing ([`painted`]): a cache, made at first use.
    [Fresh] static PAINT_TEXT: std::cell::RefCell<Option<TextSystem>> = const { std::cell::RefCell::new(None) };
}

/// What input to `frame` is hit-tested against before any frame of it
/// was presented: its boxes and property trees as paint makes them from
/// nothing ([`crate::paint::Painter::fresh`]), at its scale, no layer
/// drawn (none was), so the canvas's pixels decide
/// ([`Presented::of`]).
pub(super) fn painted(frame: &Frame) -> Presented {
    let s = if frame.scale > 0.0 { frame.scale } else { 1.0 };
    let v = frame.viewport(SIGHT);
    let size = (
        crate::text::physical(v.right().max(1.0), s),
        crate::text::physical(v.bottom().max(1.0), s),
    );
    PAINT_TEXT.with(|t| {
        let mut t = t.borrow_mut();
        let text = t.get_or_insert_with(TextSystem::new);
        Presented::of_layout(&crate::paint::Painter::fresh(frame, text, size, s), 0)
    })
}

/// The node of `frame`, in or above the floor layer, that `point` hits in the frame
/// `presented` showed ([`crate::clip::hit_in`]): what the screen showed
/// there decides, all of one frame (its boxes, its clips as composed and
/// the layers it was drawn with), and the node is the one `frame` has for
/// the target hit, by path and instance. A node gone since, made again by
/// another instance, or now below the top modal layer, takes nothing.
/// `past_modal`: the box that shut what lay below the top modal layer of
/// `presented` is passed over (a secondary press that closed it).
pub(super) fn shown_node(
    frame: &Frame,
    presented: &Presented,
    point: (f32, f32),
    floor: usize,
    past_modal: bool,
) -> Option<usize> {
    let in_open_layer = |i| frame.node(i).is_some_and(|n| frame.layer_number(n) >= floor);
    if past_modal {
        let blocker = NodeKey::new(0);
        let target = crate::clip::hit_in(presented, point, |t: HitTarget| {
            t.key != blocker && node_of(frame, t).is_some_and(in_open_layer)
        })?;
        return node_of(frame, target);
    }
    let target = crate::clip::hit_in(presented, point, |_| true)?;
    node_of(frame, target).filter(|&i| in_open_layer(i))
}

/// A text field as a frame showed it ([`Shown::field`]): what a point is
/// hit in for a text offset, and where its caret was, read off that
/// frame (its record, [`ShownText::Field`], and its property trees for
/// the scroll), set where the frame laid out has the field.
pub(super) struct ShownField {
    /// The record it was read from, `None` for the frame laid out: what
    /// was laid out of it is the same while the record is (it is shared,
    /// unchanged, by every frame that shows it the same), so what is
    /// worked out of its text alone is kept by it ([`super::ImeText`]).
    /// Held weakly, so the identity outlives no frame, and an address is
    /// never taken for another record's.
    pub(super) record: Option<std::sync::Weak<ShownText>>,
    pub(super) content: std::sync::Arc<str>,
    pub(super) text: ResolvedText,
    /// Its content box where the frame laid out has the field.
    pub(super) area: Bounds,
    pub(super) multiline: bool,
    /// Shown focused (its text not cut short).
    pub(super) focused: bool,
    /// How far its content showed scrolled.
    pub(super) scrolled: (f32, f32),
    /// How an offset in `content` falls in the value it showed.
    pub(super) offsets: crate::edit::Offsets,
    pub(super) caret: usize,
    pub(super) selection: (usize, usize),
    pub(super) preedit: Option<(usize, usize)>,
}

/// A paragraph that can be selected, as a frame showed it
/// ([`ShownText::Paragraph`]), set where the frame laid out has it.
pub(super) struct ShownParagraph<'a> {
    pub(super) content: &'a str,
    pub(super) runs: &'a [crate::text::Run],
    pub(super) boxes: &'a [crate::text::InlineSlot],
    pub(super) text: ResolvedText,
    pub(super) width: Option<f32>,
    /// The corner of its text.
    pub(super) origin: (f32, f32),
}

/// A node the screen shows that the frame laid out no longer has
/// ([`Shown::gone`]).
pub(super) struct Gone {
    /// The innermost node it was in that is still there, through layers.
    pub(super) within: Option<usize>,
}

/// A node shown near a point ([`Shown::around`]).
pub(super) struct Around {
    pub(super) node: usize,
    /// How far from its box the point is on screen; 0 in it.
    pub(super) far: f32,
    /// The point in the middle of its box nearest to that one, on screen:
    /// half its shorter side from its edges, along its longer one.
    pub(super) middle: (f32, f32),
    /// Nothing over it, it takes the point as it is.
    pub(super) takes: bool,
}

/// What the screen showed, as one frame: the frame input is routed in
/// for an event, the frame on screen for hover, the cursor and the input
/// method; with no frame shown to the input side (the devtools' frame as
/// laid out), the frame laid out as paint draws it. The only way the
/// input side reads geometry and presentation (module docs).
#[derive(Clone, Copy)]
pub(super) struct Shown<'a> {
    /// The frame laid out: identities and behaviour only.
    frame: &'a Frame,
    presented: Option<&'a Presented>,
    keys: &'a HitKeys,
}

#[cfg(test)]
#[test]
fn scroll_space_round_two_unshown_node_maps_through_laid_scroll() -> Result<(), crate::ScenarioError> {
    use crate::styled::Styled;
    let scroll = crate::ScrollHandle::new();
    let mut s = crate::Scenario::measuring(
        move || {
            crate::div()
                .size(96.0)
                .track_scroll(&scroll)
                .overflow_y(crate::style::Overflow::Scroll)
                .child(crate::div().height(240.0).flex_shrink(0.0).named("unshown child"))
        },
        120,
        120,
        1.0,
    )?;
    s.settle()?;
    s.act("scroll the laid frame", || scroll.scroll_to((0.0, 24.0)));
    s.settle()?;
    let frame = s.last();
    let (i, node) = frame
        .entries()
        .find(|(_, node)| node.name == Some("unshown child"))
        .expect("child");
    let previous = Presented::default();
    let mut keys = HitKeys::default();
    keys.fill(&previous.hits);
    let shown = Shown::new(frame, Some(&previous), &keys);
    let bounds = laid_bounds(node);
    let on_screen = shown.rect_on_screen(i, bounds);
    assert_eq!(on_screen.y, bounds.y - 24.0);
    let point = (on_screen.x + 4.0, on_screen.y + 32.0);
    assert_eq!(shown.event(i, point), ((bounds.x + 4.0, bounds.y + 32.0), bounds));
    assert_eq!(shown.local(i, point), Some((4.0, 32.0)));
    Ok(())
}

impl<'a> Shown<'a> {
    pub(super) fn new(frame: &'a Frame, presented: Option<&'a Presented>, keys: &'a HitKeys) -> Self {
        Self { frame, presented, keys }
    }

    /// Pick a held scroll edge from the presentation, then express its drawn
    /// offset in the current scroll model's band for the stop write.
    pub(super) fn held_scroll_stop(
        &self,
        point: (f32, f32),
        scrollers: &mut ScrollIndex,
    ) -> Option<(usize, motion::Exact, u64)> {
        let (node, drawn) = self.presented?.held_scroll_at(point)?;
        scrollers.refresh(self.frame);
        let i = scrollers.find(self.frame, node.key, node.owner)?;
        let laid = laid_scroll(self.frame.node(i)?)?;
        let in_band = motion::add2(drawn, motion::sub2(laid.start, node.start));
        Some((i, laid.program_range().clamp(in_band), node.generation))
    }

    /// Node `i` as the frame showed it ([`Anchor::of`]); with none shown
    /// (the devtools' frame as laid out), the frame laid out is the one
    /// shown, as paint draws it ([`Placing::Laid`]). Its cost is the
    /// node's depth, never a walk of the frame.
    fn place(&self, i: usize) -> Placing<'a> {
        match self.presented {
            Some(p) => Anchor::of(p, self.keys, self.frame, i).map_or_else(
                || {
                    let shift = self.frame.window_rect(i, Bounds::default());
                    Placing::Nowhere((shift.x, shift.y))
                },
                Placing::Shown,
            ),
            None => Placing::Laid(laid_matrix(self.frame, i)),
        }
    }

    /// The node at `(x, y)` on screen from `floor` on, by the one hit rule
    /// ([`shown_node`]): in what the frame showed, or, with none shown, in
    /// the frame as paint makes it ([`painted`]).
    pub(super) fn hit(&self, floor: usize, past_modal: bool, p: (f32, f32)) -> Option<usize> {
        self.showing(|shown| shown_node(self.frame, shown, p, floor, past_modal))
    }

    /// The nodes that would show at `p` were each side of their box at least
    /// `least` long on screen, half of what it is short at each end, bottom
    /// first ([`crate::clip::HitView::around`]).
    pub(super) fn around(&self, p: (f32, f32), least: f32) -> Vec<Around> {
        self.showing(|shown| {
            let beside = |h: &Hit| {
                let anchor = Anchor {
                    props: &shown.properties,
                    scale: if shown.scale > 0.0 { shown.scale } else { 1.0 },
                    bounds: h.rect,
                    transform: h.transform,
                    own: true,
                    origin: (h.rect.x, h.rect.y),
                    text: None,
                };
                anchor.beside(p, least)
            };
            crate::clip::HitView::of(shown, None)
                .around(p, beside)
                .into_iter()
                .filter_map(|(h, (far, middle), takes)| {
                    Some(Around {
                        node: node_of(self.frame, h.target)?,
                        far,
                        middle,
                        takes,
                    })
                })
                .collect()
        })
    }

    /// Whether node `i` is drawn, faint as it may be
    /// ([`crate::clip::HitView::drawn`]).
    pub(super) fn drawn(&self, i: usize) -> bool {
        self.showing(|shown| {
            let view = crate::clip::HitView::of(shown, None);
            let own = |h: &&Hit| node_of(self.frame, h.target) == Some(i);
            shown.hits.iter().filter(own).any(|h| view.drawn(h))
        })
    }

    /// `read` what the screen showed, or, with none shown, the frame as
    /// paint makes it ([`painted`]).
    fn showing<T>(&self, read: impl FnOnce(&Presented) -> T) -> T {
        match self.presented {
            Some(s) => read(s),
            None => read(&painted(self.frame)),
        }
    }

    /// Where the node the screen showed at `p` was, when it is gone from the
    /// frame laid out ([`Self::hit`] then finds nothing); `None` when it is
    /// there, or nothing was shown there that takes the pointer.
    pub(super) fn gone(&self, p: (f32, f32)) -> Option<Gone> {
        let shown = self.presented?;
        let target = crate::clip::hit_in(shown, p, |_| true)?;
        let slot = target.slot.filter(|_| node_of(self.frame, target).is_none())?;
        Some(Gone {
            within: shown.above(slot).find_map(|slot| self.frame.at_address(slot)),
        })
    }

    /// The innermost scroll container the screen showed at `(x, y)` that is
    /// still in the frame laid out, from `floor` on: where a pan or a wheel
    /// starts when what it is over was made again since ([`Self::hit`] then
    /// finds nothing, and nothing there is pressed).
    pub(super) fn scroller(&self, floor: usize, p: (f32, f32)) -> Option<usize> {
        let shown = self.presented?;
        let hit = crate::clip::HitView::of(shown, None).hit(p, |_| true)?;
        shown
            .scrollers_from(hit)
            .filter_map(|s| {
                let target = HitTarget {
                    key: s.key,
                    slot: s.slot,
                    owner: s.owner,
                };
                node_of(self.frame, target)
            })
            .find(|&i| self.frame.node(i).is_some_and(|n| self.frame.layer_number(n) >= floor))
    }

    /// `p` on screen where the frame laid out has it for node `i`: the
    /// point from the corner of the box the frame showed the node as, in
    /// that frame's property trees ([`Anchor::local`]), set at the node's
    /// corner as laid out ([`Placing::laid_at`]). The one map of every
    /// event's point (the node's, a span's, a text offset's, a drag's). A
    /// node no box of its chain was shown for uses the laid scroll chain.
    /// Under a scale of 0, where nothing maps, the point with only the
    /// offset the frame showed the box at taken off.
    pub(super) fn to_node(self, i: usize, p: (f32, f32)) -> (f32, f32) {
        Self::point_in(self.place(i), p)
    }

    /// What an event at `p` on screen tells node `i`: the point
    /// ([`Self::to_node`]) and the box it is in ([`Self::bounds`]), both
    /// off one lookup of the box shown.
    pub(super) fn event(&self, i: usize, p: (f32, f32)) -> ((f32, f32), Bounds) {
        let place = self.place(i);
        (Self::point_in(place, p), self.box_of(i, place))
    }

    /// [`Self::to_node`] through `placing`.
    fn point_in(placing: Placing, p: (f32, f32)) -> (f32, f32) {
        placing.laid_at(p).unwrap_or_else(|| match placing {
            Placing::Shown(a) => {
                let c = a.corner();
                (a.origin.0 + p.0 - c.0, a.origin.1 + p.1 - c.1)
            }
            Placing::Laid(_) | Placing::Nowhere(_) => p,
        })
    }

    /// The box around rectangle `b` of node `i`'s space (as laid out) as
    /// it shows on screen: [`Self::to_node`] undone, in the same frame's
    /// property trees (moved, scaled and turned as drawn), so what is
    /// placed by it lands where it is drawn.
    pub(super) fn rect_on_screen(&self, i: usize, b: Bounds) -> Bounds {
        self.place(i).rect(b)
    }

    /// `p` on screen in the own space of node `i`: from its box's corner
    /// as the frame showed it (scroll offsets and translations above it
    /// included, as the compositor showed them, and as scaled and
    /// turned); `None` under a scale of 0.
    pub(super) fn local(&self, i: usize, p: (f32, f32)) -> Option<(f32, f32)> {
        let place = self.place(i);
        let (fx, fy) = place.laid_at(p)?;
        let b = self.box_of(i, place);
        Some((fx - b.x, fy - b.y))
    }

    pub(super) fn drawing(&self, i: usize) -> Option<(&crate::compositor::ShownDrawing, f32)> {
        let shown = self.presented?;
        let node = self.frame.node(i)?;
        if !matches!(node.content, Content::Drawn(_)) {
            return None;
        }
        let key = NodeKey::of(node.id);
        Some((shown.drawings.get(&key)?, shown.scale))
    }

    pub(super) fn local_to_screen(&self, i: usize, point: (f32, f32)) -> Option<(f32, f32)> {
        match self.place(i) {
            Placing::Shown(a) if a.own => Some(a.screen(point)),
            _ => None,
        }
    }

    /// The box an event names node `i` by: the box the frame showed it as
    /// (its size), where the frame laid out has the node (the origin its
    /// points are given from, [`Self::to_node`]), so a point and the box
    /// it is in are one frame's. A node that showed no box of its own
    /// has its box as laid out.
    pub(super) fn bounds(&self, i: usize) -> Bounds {
        self.box_of(i, self.place(i))
    }

    /// [`Self::bounds`] through `placing`, node `i`'s.
    fn box_of(&self, i: usize, placing: Placing) -> Bounds {
        let laid = self.frame.node(i).map(|n| n.bounds(SIGHT)).unwrap_or_default();
        match placing {
            Placing::Shown(a) if a.own => Bounds {
                x: a.origin.0,
                y: a.origin.1,
                width: a.bounds.width,
                height: a.bounds.height,
            },
            _ => laid,
        }
    }

    /// The cursor the screen shows at `p`: the one the frame showed there
    /// ([`crate::compositor::under`]: its box's, or a span's over its
    /// text), a value of that frame as its pixels are, whether or not the
    /// node is still laid out; below its top modal layer, or over
    /// nothing, the default.
    pub(super) fn cursor_at(&self, p: (f32, f32)) -> Cursor {
        let under = match self.presented {
            Some(s) => crate::compositor::under(s, p),
            None => crate::compositor::under(&painted(self.frame), p),
        };
        under.filter(|u| !u.1).and_then(|u| u.2).unwrap_or_default()
    }

    /// The cursor node `i` shows (a drag's, wherever the pointer is): as
    /// the frame showed it over the node's box ([`Hit::cursor`]); with
    /// none shown, or no box of the node shown, the frame laid out's (its
    /// own or its nearest ancestor's).
    pub(super) fn cursor_of(&self, i: usize) -> Option<Cursor> {
        if let Some(shown) = self.presented
            && let Some((_, hit)) = self.keys.find(&shown.hits, self.frame, i)
        {
            return hit.cursor;
        }
        self.frame
            .ancestors(i)
            .find_map(|i| self.frame.behaviour(i).and_then(|b| b.cursor))
    }

    /// Paragraph `i` as the frame showed it; with no frame shown, as laid
    /// out. `None` for one that cannot be selected, or not shown.
    pub(super) fn paragraph(&self, i: usize) -> Option<ShownParagraph<'a>> {
        match self.place(i) {
            Placing::Shown(a) => {
                let ShownText::Paragraph {
                    content,
                    runs,
                    boxes,
                    text,
                    area,
                    ..
                } = &**a.text?
                else {
                    return None;
                };
                Some(ShownParagraph {
                    content,
                    runs,
                    boxes,
                    width: crate::layout::text_width(text, area),
                    text: text.clone(),
                    origin: (a.origin.0 + area.x, a.origin.1 + area.y),
                })
            }
            Placing::Laid(_) => {
                let node = self.frame.node(i)?;
                let Content::Text {
                    content,
                    text,
                    runs,
                    boxes,
                } = &node.content
                else {
                    return None;
                };
                let area = node.content_box(SIGHT);
                Some(ShownParagraph {
                    content,
                    runs,
                    boxes,
                    width: crate::layout::text_width(text, &area),
                    text: text.clone(),
                    origin: (area.x, area.y),
                })
            }
            Placing::Nowhere(_) => None,
        }
    }

    /// Text field `i` as the frame showed it: its text, type, box, scroll
    /// (off the frame's property trees: as the compositor scrolled it),
    /// offsets and caret. With no frame shown, as laid out (paint draws
    /// it so). `None` for a node that is no field, or a field the frame
    /// showed no text of (made since): it is placed nothing.
    pub(super) fn field(&self, i: usize) -> Option<ShownField> {
        match self.place(i) {
            Placing::Shown(a) => {
                let t = a.text?;
                let ShownText::Field {
                    content,
                    text,
                    area,
                    multiline,
                    focused,
                    offsets,
                    caret,
                    selection,
                    preedit,
                    ..
                } = &**t
                else {
                    return None;
                };
                Some(ShownField {
                    record: Some(std::sync::Arc::downgrade(t)),
                    content: std::sync::Arc::clone(content),
                    text: text.clone(),
                    area: Bounds {
                        x: a.origin.0 + area.x,
                        y: a.origin.1 + area.y,
                        ..*area
                    },
                    multiline: *multiline,
                    focused: *focused,
                    scrolled: t.scrolled(a.props, a.transform),
                    offsets: offsets.clone(),
                    caret: *caret,
                    selection: *selection,
                    preedit: *preedit,
                })
            }
            Placing::Laid(_) => {
                let node = self.frame.node(i)?;
                let Content::Input {
                    edit,
                    text,
                    focused,
                    multiline,
                    preedit,
                    ..
                } = &node.content
                else {
                    return None;
                };
                Some(ShownField {
                    record: None,
                    content: std::sync::Arc::clone(&edit.text),
                    text: text.clone(),
                    area: node.content_box(SIGHT),
                    multiline: *multiline,
                    focused: *focused,
                    scrolled: node.scroll(SIGHT).map_or((0.0, 0.0), |s| s.applied),
                    offsets: edit.offsets(*preedit),
                    caret: edit.caret,
                    selection: edit.selection(),
                    preedit: *preedit,
                })
            }
            Placing::Nowhere(_) => None,
        }
    }
}
