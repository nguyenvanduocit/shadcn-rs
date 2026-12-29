//! Debug views of a laid-out frame: a text dump of the tree, the difference
//! between two frames, and the report of one frame.
//!
//! Pure functions over [`FrameNode`]s; painting them is the overlay's
//! job (`record_overlay`).

use crate::hash::{Map, Set};
use std::fmt;
use std::time::Duration;

pub use crate::geometry::Bounds;
use crate::geometry::{NodeId, NodePath};
use crate::heap::{Heap, ThreadHeap};
pub use crate::layout::Stats as LayoutStats;
use crate::layout::{Content, FrameNode};
use crate::reactive::{Graph, ReactiveTrace};

/// The inspector's reader of laid-out geometry ([`crate::layout::Sight`]):
/// what its reports and diffs say of each box.
#[derive(Clone, Copy)]
pub(crate) struct Sight(());

/// The inspector's [`Sight`].
const SIGHT: Sight = Sight(());

/// A reader of laid-out geometry for code outside the engine (tests,
/// tools). The input side never holds it
/// (`tests/shown_reads.rs`): it reads what the screen showed.
#[derive(Clone, Copy, Debug)]
pub struct Outside(());

/// The one [`Outside`].
pub const OUTSIDE: Outside = Outside(());

/// Positions closer than this are treated as equal, so float noise from the
/// layout engine never reads as a shift.
const EPSILON: f32 = 0.5;

fn moved(after: &Bounds, before: &Bounds) -> bool {
    (after.x - before.x).abs() > EPSILON || (after.y - before.y).abs() > EPSILON
}

fn resized(after: &Bounds, before: &Bounds) -> bool {
    (after.width - before.width).abs() > EPSILON || (after.height - before.height).abs() > EPSILON
}

/// How one node differs between two frames.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Node appears for the first time in the later frame.
    Added {
        /// Window bounds in the later frame.
        after: Bounds,
    },
    /// Node has left the later frame.
    Removed {
        /// Window bounds in the earlier frame.
        before: Bounds,
    },
    /// The node is in both frames and moved, resized or paints differently.
    Updated {
        /// Window bounds in the earlier frame.
        before: Bounds,
        /// Window bounds in the later frame.
        after: Bounds,
        /// Whether its paint changed along with or independently of geometry.
        repainted: bool,
    },
    /// The node is in both frames, where it was, but paints and is hit in
    /// another order among its siblings (keyed siblings that swapped).
    Reordered {
        /// Unchanged window bounds at the new stacking position.
        at: Bounds,
    },
}

impl Change {
    /// Whether a retained node changed position between frames.
    #[must_use]
    pub fn moved(&self) -> bool {
        matches!(self, Self::Updated { before, after, .. } if moved(after, before))
    }

    /// Whether a retained node changed size between frames.
    #[must_use]
    pub fn resized(&self) -> bool {
        matches!(self, Self::Updated { before, after, .. } if resized(after, before))
    }

    /// Whether a retained node's paint changed between frames.
    #[must_use]
    pub fn repainted(&self) -> bool {
        matches!(self, Self::Updated { repainted: true, .. })
    }
}

/// One changed node: which node it is, what it is, and how it changed. It
/// holds nothing on the heap, so a frame's report says what changed without
/// allocating; [`Frame::path_of`](crate::layout::Frame::path_of) finds where
/// the node is.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct NodeChange {
    /// Identity used to match the node across the two frames.
    pub id: NodeId,
    /// Compact description of the changed node for display.
    pub what: What,
    /// Geometry, paint or order change observed for this node.
    pub change: Change,
}

/// Every node that differs between two frames, matched by [`NodeId`].
#[derive(Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct LayoutDiff {
    /// Differences discovered when comparing the two frames.
    pub changes: Vec<NodeChange>,
    /// Nodes in the new frame.
    pub nodes: usize,
}

impl Clone for LayoutDiff {
    fn clone(&self) -> Self {
        Self {
            changes: self.changes.clone(),
            nodes: self.nodes,
        }
    }

    /// Its buffer kept: the pipeline keeps the last frame's changes so.
    fn clone_from(&mut self, from: &Self) {
        self.changes.clone_from(&from.changes);
        self.nodes = from.nodes;
    }
}

impl LayoutDiff {
    /// Whether the comparison found no changed nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// Empty, its buffer kept.
    pub fn clear(&mut self) {
        self.changes.clear();
        self.nodes = 0;
    }

    fn count(&self, f: impl Fn(&Change) -> bool) -> usize {
        self.changes.iter().filter(|c| f(&c.change)).count()
    }

    /// The largest distance any node that stayed in the frame moved, in pixels.
    #[must_use]
    pub fn largest_shift(&self) -> f32 {
        self.changes
            .iter()
            .filter_map(|c| match c.change {
                Change::Updated { before, after, .. } => {
                    Some((after.x - before.x).abs().max((after.y - before.y).abs()))
                }
                _ => None,
            })
            .fold(0.0, f32::max)
    }
}

impl fmt::Display for LayoutDiff {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let added = self.count(|c| matches!(c, Change::Added { .. }));
        let removed = self.count(|c| matches!(c, Change::Removed { .. }));
        let shifted = self.count(Change::moved);
        let grown = self.count(Change::resized);
        let repainted = self.count(Change::repainted);
        let reordered = self.count(|c| matches!(c, Change::Reordered { .. }));
        write!(
            f,
            "{} nodes, {} changed: {added} added, {removed} removed, {shifted} moved, {grown} resized, {repainted} repainted, {reordered} reordered",
            self.nodes,
            self.changes.len()
        )?;
        if shifted > 0 {
            write!(f, " (largest shift {:.0}px)", self.largest_shift())?;
        }
        let mut id = String::new();
        for c in self.changes.iter() {
            use fmt::Write;
            id.clear();
            write!(id, "{}", c.id)?;
            write!(f, "\n  {} {id:<14} {:<28} ", sign(&c.change), c.what)?;
            match &c.change {
                Change::Added { after } => write!(f, "{after}")?,
                Change::Removed { before } => write!(f, "was {before}")?,
                Change::Reordered { at } => write!(f, "{at}, in another order among its siblings")?,
                Change::Updated {
                    before,
                    after,
                    repainted,
                } => {
                    let mut parts = Vec::new();
                    if moved(after, before) {
                        parts.push(format!("moved ({:+.0},{:+.0})", after.x - before.x, after.y - before.y));
                    }
                    if resized(after, before) {
                        parts.push(format!(
                            "resized {:.0}x{:.0} -> {:.0}x{:.0}",
                            before.width, before.height, after.width, after.height
                        ));
                    }
                    if *repainted {
                        parts.push("repainted".to_owned());
                    }
                    f.write_str(&parts.join(", "))?;
                }
            }
        }
        Ok(())
    }
}

fn sign(change: &Change) -> char {
    match change {
        Change::Added { .. } => '+',
        Change::Removed { .. } => '-',
        Change::Updated { .. } => '~',
        Change::Reordered { .. } => '^',
    }
}

/// Compare two frames node by node. A node is the same node in both frames
/// when it has the same [`NodeId`]: a node keeps its id while the tree
/// keeps it, through a keyed move (ADR-0026, "Node identity"), and a cold
/// build gives a node the id of the live node it stands for.
#[must_use]
pub fn diff(before: &[FrameNode], after: &[FrameNode]) -> LayoutDiff {
    // Both lists are in tree order: what lines up at the front and at the
    // back is the same node, compared without a lookup; only the middle,
    // where nodes came and went, is matched by id.
    let same = |(b, a): (&FrameNode, &FrameNode)| b.id == a.id;
    let front = before.iter().zip(after).take_while(|&p| same(p)).count();
    let (before_rest, after_rest) = (before.get(front..).unwrap_or(&[]), after.get(front..).unwrap_or(&[]));
    let back = before_rest
        .iter()
        .rev()
        .zip(after_rest.iter().rev())
        .take_while(|&p| same(p))
        .count();
    let cut = |l: &[FrameNode]| l.len().saturating_sub(back);
    let (old_mid, new_mid) = (
        before_rest.get(..cut(before_rest)).unwrap_or(&[]),
        after_rest.get(..cut(after_rest)).unwrap_or(&[]),
    );
    let mut changes = Vec::new();
    let mut push = |now: &FrameNode, change: Option<Change>| {
        if let Some(change) = change {
            changes.push(NodeChange {
                id: now.id,
                what: What::of(now),
                change,
            });
        }
    };
    let pairs = |b: &[FrameNode], a: &[FrameNode], push: &mut dyn FnMut(&FrameNode, Option<Change>)| {
        for (was, now) in b.iter().zip(a) {
            push(now, updated(was, now));
        }
    };
    pairs(
        before.get(..front).unwrap_or(&[]),
        after.get(..front).unwrap_or(&[]),
        &mut push,
    );
    let old: Map<NodeId, (usize, &FrameNode)> = old_mid.iter().enumerate().map(|(i, r)| (r.id, (i, r))).collect();
    let mut seen: Set<NodeId> = Set::with_capacity_and_hasher(new_mid.len(), crate::hash::Fixed::default());
    // Where each node that stayed was, in the order they are now: those off
    // its longest increasing run changed places with the rest (paint and
    // hit testing go in this order), reported unless another change of
    // theirs already is (a node is reported once).
    let mut stayed: Vec<(usize, &FrameNode, bool)> = Vec::new();
    for now in new_mid {
        seen.insert(now.id);
        let change = match old.get(&now.id) {
            None => Some(Change::Added {
                after: now.bounds(SIGHT),
            }),
            Some(&(at, was)) => {
                let change = updated(was, now);
                stayed.push((at, now, change.is_none()));
                change
            }
        };
        push(now, change);
    }
    // Order is among siblings: each parent's children that stayed (a node
    // moved to another parent is another node, so they had the same one
    // before), in the order
    // they are now, against the order they were in.
    let mut siblings: Map<(Option<crate::layout::Slot>, Option<NodeId>), Vec<usize>> = Map::default();
    for (k, &(_, now, _)) in stayed.iter().enumerate() {
        let parent = now.parent.and_then(|p| after.get(p)).map(|p| p.id);
        siblings.entry((now.layer_root, parent)).or_default().push(k);
    }
    let mut moved_among = Vec::new();
    for group in siblings.into_values() {
        let seq: Vec<(usize, bool)> = group
            .iter()
            .filter_map(|&k| stayed.get(k).map(|&(at, _, quiet)| (at, quiet)))
            .collect();
        let kept = increasing_run(&seq);
        moved_among.extend(
            group
                .iter()
                .enumerate()
                .filter(|&(g, &k)| !kept.contains(&g) && stayed.get(k).is_some_and(|s| s.2))
                .map(|(_, &k)| k),
        );
    }
    // Reported in the order they are now.
    moved_among.sort_unstable();
    for k in moved_among {
        if let Some(&(_, now, _)) = stayed.get(k) {
            push(now, Some(Change::Reordered { at: now.bounds(SIGHT) }));
        }
    }
    pairs(
        before_rest.get(cut(before_rest)..).unwrap_or(&[]),
        after_rest.get(cut(after_rest)..).unwrap_or(&[]),
        &mut push,
    );
    for was in old_mid.iter().filter(|r| !seen.contains(&r.id)) {
        push(
            was,
            Some(Change::Removed {
                before: was.bounds(SIGHT),
            }),
        );
    }

    LayoutDiff {
        changes,
        nodes: after.len(),
    }
}

#[cfg(debug_assertions)]
pub(crate) fn cold_diff(before: &crate::layout::Frame, after: &crate::layout::Frame) -> LayoutDiff {
    if before.len() == after.len()
        && before
            .walk()
            .zip(after.walk())
            .all(|(was, now)| was.id == now.id && updated(was, now).is_none())
    {
        LayoutDiff {
            nodes: after.len(),
            ..LayoutDiff::default()
        }
    } else {
        diff(&before.snapshot(), &after.snapshot())
    }
}

/// The positions in `seq` (old places, each with whether the node is
/// otherwise unchanged) of a strictly increasing run (not contiguous) that
/// keeps the most unchanged nodes, then the most nodes: what kept its order
/// while the rest moved around it. A node with another change is reported
/// for that, so the run explains the order by those first, and an
/// unchanged node is called reordered only where nothing else can be.
fn increasing_run(seq: &[(usize, bool)]) -> Set<usize> {
    let n = seq.len();
    let heavy = u64::try_from(n).unwrap_or(u64::MAX).saturating_add(1);
    let size = seq.iter().map(|&(at, _)| at.saturating_add(1)).max().unwrap_or(0);
    // A Fenwick tree over old places: the best run ending below a place,
    // its weight and the position ending it.
    let mut tree: Vec<(u64, Option<usize>)> = vec![(0, None); size.saturating_add(1)];
    let mut prev: Vec<Option<usize>> = vec![None; n];
    let mut best: (u64, Option<usize>) = (0, None);
    for (k, &(at, quiet)) in seq.iter().enumerate() {
        let mut below = (0, None);
        let mut q = at;
        while q > 0 {
            if let Some(&t) = tree.get(q)
                && t.0 > below.0
            {
                below = t;
            }
            q &= q.saturating_sub(1);
        }
        let weight = below.0.saturating_add(if quiet { heavy } else { 1 });
        if let Some(p) = prev.get_mut(k) {
            *p = below.1;
        }
        if weight > best.0 {
            best = (weight, Some(k));
        }
        let mut q = at.saturating_add(1);
        while q < tree.len() {
            if let Some(t) = tree.get_mut(q)
                && weight > t.0
            {
                *t = (weight, Some(k));
            }
            q = q.saturating_add(q.isolate_lowest_one());
        }
    }
    let mut run = Set::default();
    let mut at = best.1;
    while let Some(k) = at {
        run.insert(k);
        at = prev.get(k).copied().flatten();
    }
    run
}

/// Fold a publication's edits by generation while keeping each entry's
/// first old box. A node mounted and removed between reports is absent.
pub(crate) fn reported_slots(
    frame: &crate::layout::Frame,
    log: &[crate::layout::SlotChange],
    scratch: &mut Vec<(crate::layout::Slot, usize)>,
    out: &mut Vec<NodeChange>,
) {
    use crate::layout::SlotChange;
    scratch.clear();
    scratch.extend(log.iter().enumerate().map(|(at, entry)| (entry.slot(), at)));
    scratch.sort_unstable();
    for group in scratch.chunk_by(|a, b| a.0 == b.0) {
        let Some(&(slot, _)) = group.first() else { continue };
        let mut added = false;
        let mut reordered = false;
        let mut repaint = false;
        let mut before = None;
        let mut removed = None;
        for &(_, at) in group {
            match log.get(at) {
                Some(SlotChange::Inserted(_)) => added = true,
                Some(SlotChange::Moved { .. }) => reordered = true,
                Some(SlotChange::Changed {
                    before: old, repainted, ..
                }) => {
                    before.get_or_insert(*old);
                    repaint |= repainted;
                }
                Some(SlotChange::Removed {
                    id,
                    before: old,
                    what: Some(what),
                    ..
                }) => {
                    removed = Some((*id, *what, *before.get_or_insert(*old)));
                }
                _ => {}
            }
        }
        if let Some((id, what, before)) = removed {
            if !added {
                out.push(NodeChange {
                    id,
                    what,
                    change: Change::Removed { before },
                });
            }
            continue;
        }
        let Some(node) = frame.at_address(slot).and_then(|i| frame.node(i)) else {
            continue;
        };
        let after = frame.to_window(slot, node.bounds(SIGHT));
        let before = before.map(|bounds| frame.to_window(slot, bounds));
        let change = if added {
            Some(Change::Added { after })
        } else if let Some(before) = before.filter(|b| repaint || moved(&after, b) || resized(&after, b)) {
            Some(Change::Updated {
                before,
                after,
                repainted: repaint,
            })
        } else {
            reordered.then_some(Change::Reordered { at: after })
        };
        if let Some(change) = change {
            out.push(NodeChange {
                id: node.id,
                what: What::of(node),
                change,
            });
        }
    }
}

/// How a node that stayed changed, if it did.
fn updated(was: &FrameNode, now: &FrameNode) -> Option<Change> {
    let repainted = was.look != now.look || was.content != now.content;
    (repainted || moved(&now.bounds(SIGHT), &was.bounds(SIGHT)) || resized(&now.bounds(SIGHT), &was.bounds(SIGHT)))
        .then_some(Change::Updated {
            before: was.bounds(SIGHT),
            after: now.bounds(SIGHT),
            repainted,
        })
}

/// A short name for a node: its debug name, or what it shows
/// (`Div #ffffff`, `Text "Agents"`, `Icon chevron-down`, `Input "abc"`).
#[must_use]
pub fn describe(node: &FrameNode) -> String {
    What::of(node).to_string()
}

/// What a node is, as the debug views name it ([`describe`]): its debug
/// name and a short form of what it shows, held inline (the first
/// characters of a text, an icon's name) and written out only when shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct What {
    name: Option<&'static str>,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Text(Snippet),
    Icon(&'static str),
    Input(Snippet),
    Figures(usize),
    Drawing,
    Image(u32, u32),
    Div(Option<crate::color::Color>),
}

impl What {
    /// Summarize the kind and visible content of a laid-out node.
    #[must_use]
    pub fn of(node: &FrameNode) -> Self {
        let kind = match &node.content {
            Content::Text { content, .. } => Kind::Text(Snippet::of(content)),
            Content::Icon { icon, .. } => Kind::Icon(icon.name()),
            Content::Input { edit, .. } => Kind::Input(Snippet::of(&edit.text)),
            Content::Figures(shapes) => Kind::Figures(shapes.len()),
            Content::Drawn(_) => Kind::Drawing,
            Content::Image { source, .. } => {
                let (w, h) = source.size();
                Kind::Image(w, h)
            }
            Content::None => Kind::Div(node.look.background),
        };
        Self { name: node.name, kind }
    }
}

impl fmt::Display for What {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(name) = self.name {
            write!(f, "{name}: ")?;
        }
        match self.kind {
            Kind::Text(s) => write!(f, "Text {s}"),
            Kind::Icon(name) => write!(f, "Icon {name}"),
            Kind::Input(s) => write!(f, "Input {s}"),
            Kind::Figures(n) => write!(f, "Figures x{n}"),
            Kind::Drawing => f.write_str("Drawing"),
            Kind::Image(w, h) => write!(f, "Image {w}x{h}"),
            Kind::Div(Some(bg)) => write!(f, "Div {bg}"),
            Kind::Div(None) => f.write_str("Div"),
        }
    }
}

/// The characters a [`Snippet`] keeps of a text.
const SNIPPET: usize = 24;

/// The first [`SNIPPET`] characters of a text, without its inline
/// objects' placeholders, inline; written quoted, `…` where it was cut.
#[derive(Clone, Copy, PartialEq)]
struct Snippet {
    bytes: [u8; SNIPPET * 4],
    len: u8,
    cut: bool,
}

impl Snippet {
    fn of(text: &str) -> Self {
        let mut s = Self {
            bytes: [0; SNIPPET * 4],
            len: 0,
            cut: false,
        };
        let mut at = 0_usize;
        let mut chars = text.chars().filter(|&c| c != crate::text::OBJECT);
        for c in chars.by_ref().take(SNIPPET) {
            let n = c.len_utf8();
            if let Some(slot) = s.bytes.get_mut(at..at.saturating_add(n)) {
                c.encode_utf8(slot);
                at = at.saturating_add(n);
            }
        }
        s.len = u8::try_from(at).unwrap_or(u8::MAX);
        s.cut = chars.next().is_some();
        s
    }

    fn as_str(&self) -> &str {
        self.bytes
            .get(..usize::from(self.len))
            .and_then(|b| std::str::from_utf8(b).ok())
            .unwrap_or_default()
    }
}

impl fmt::Display for Snippet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = self.as_str();
        // As `{:?}` writes the text with `…` after it, a char at a time.
        f.write_str("\"")?;
        for c in s.chars().chain(self.cut.then_some('…')) {
            if c == '\'' {
                f.write_str("'")?;
            } else {
                write!(f, "{}", c.escape_debug())?;
            }
        }
        f.write_str("\"")
    }
}

impl fmt::Debug for Snippet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// The whole frame as an indented tree, one node per line, in paint order.
#[must_use]
pub fn dump(nodes: &[FrameNode]) -> String {
    let mut out = String::new();
    // A node's path is derived from its parent's (ADR-0026: paths are not
    // stored); a parent comes before its children in tree order.
    let mut paths: Vec<(usize, String)> = Vec::with_capacity(nodes.len());
    let mut layers = Map::default();
    for r in nodes {
        let seg = NodePath::new(vec![r.seg].into()).to_string();
        let (depth, path) = match r.parent.and_then(|p| paths.get(p)) {
            Some((d, p)) => (d.saturating_add(1), format!("{p}/{seg}")),
            None => (0, seg),
        };
        let indent = "  ".repeat(depth);
        let detail = match &r.content {
            Content::Text { text, .. } => format!("  {}px w{} {}", text.size, text.weight, text.color),
            _ => String::new(),
        };
        let number = layers.len().saturating_add(1);
        let layer = r.layer_root.map_or_else(String::new, |root| {
            let at = layers.entry(root).or_insert(number);
            format!(" layer {at}")
        });
        out.push_str(&format!(
            "{indent}{:<12} {} {}{detail}{layer}\n",
            path,
            describe(r),
            r.bounds(SIGHT)
        ));
        paths.push((depth, path));
    }
    out
}

/// The first node that shows exactly `text`: a text node, or an input
/// showing it as its value or placeholder. An invisible node (one laid out
/// but not painted, as a closed select's options) shows nothing.
#[must_use]
pub fn find_text<'a>(nodes: &'a [FrameNode], text: &str) -> Option<&'a FrameNode> {
    find_text_in(nodes.iter(), text)
}

pub(crate) fn find_text_in<'a>(nodes: impl Iterator<Item = &'a FrameNode>, text: &str) -> Option<&'a FrameNode> {
    nodes.filter(|r| !r.look.invisible).find(|r| match &r.content {
        Content::Text { content, .. } => **content == *text,
        Content::Input { edit, placeholder, .. } => {
            *edit.text == *text || (edit.text.is_empty() && **placeholder == *text)
        }
        Content::Icon { .. } | Content::Figures(_) | Content::Drawn(_) | Content::Image { .. } | Content::None => false,
    })
}

/// Time spent in each stage of one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Timings {
    /// Running the component to produce the element tree.
    pub build: Duration,
    /// Time spent computing the frame's layout.
    pub layout: Duration,
    /// Recording the scene and handing it to the renderer.
    pub paint: Duration,
}

impl Timings {
    /// The whole frame: build, layout and paint.
    #[must_use]
    pub fn total(&self) -> Duration {
        self.build.saturating_add(self.layout).saturating_add(self.paint)
    }
}

/// How a run of values (frame times, allocations) spreads: its median,
/// 95th percentile and worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Spread<T = Duration> {
    /// Median observed value.
    pub p50: T,
    /// Value at the ninety-fifth percentile.
    pub p95: T,
    /// Largest observed value.
    pub max: T,
}

impl<T: Ord + Copy + Default> Spread<T> {
    /// The spread of `values`; all default (zero) when there are none.
    #[must_use]
    pub fn of(values: impl IntoIterator<Item = T>) -> Self {
        let mut sorted: Vec<T> = values.into_iter().collect();
        sorted.sort_unstable();
        // The nearest-rank percentile: the smallest value at least `p` of them do not exceed.
        let at = |p: usize| {
            let rank = sorted.len().saturating_mul(p).div_ceil(100);
            sorted.get(rank.saturating_sub(1)).copied().unwrap_or_default()
        };
        Self {
            p50: at(50),
            p95: at(95),
            max: sorted.last().copied().unwrap_or_default(),
        }
    }
}

/// Images held: how many and their pixels' bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Raster {
    /// Number of retained resources in this category.
    pub count: usize,
    /// Bytes occupied by the retained resources.
    pub bytes: usize,
}

/// What the app holds after a frame: the caches kept across frames, the
/// reactive graph, and the heap when it is counted ([`crate::heap`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Footprint {
    /// Nodes in the frame.
    pub nodes: usize,
    /// Paragraphs shaped.
    pub shaped: usize,
    /// Glyph raster storage held across frames.
    pub glyphs: Raster,
    /// Icon raster storage held across frames.
    pub icons: Raster,
    /// Images and rasterised shapes, as textures.
    pub images: Raster,
    /// Paths binned on the GPU: their segment, tile and instance buffers.
    pub paths: Raster,
    /// Layer textures groups paint aside into.
    pub layers: Raster,
    /// Paint chunks whose instances the GPU keeps (ADR-0016).
    pub chunks: Raster,
    /// Size of the reactive dependency graph at the end of the frame.
    pub graph: Graph,
    /// What this frame allocated in the whole process (`allocations`,
    /// `allocated`) and what the heap holds after it (`live`, `peak`).
    pub heap: Option<Heap>,
    /// What the thread that built this frame allocated while building it
    /// (ADR-0023): the frame's allocation budget is judged by it.
    pub thread: Option<ThreadHeap>,
    /// What that thread allocated of it before paint recorded the frame:
    /// taking the input state in, running the bindings, laying out.
    pub built: Option<ThreadHeap>,
    /// What recording the frame's paint allocated of it: the display
    /// lists of the chunks recorded again and the commit that carries them.
    pub recorded: Option<ThreadHeap>,
    /// What handing the commit to its target allocated on this thread:
    /// the render thread's link sends it; a headless target composes and
    /// draws it here, the render thread's work in an app.
    pub committed: Option<ThreadHeap>,
}

impl Footprint {
    /// The bytes of every image the caches hold.
    #[must_use]
    pub fn raster_bytes(&self) -> usize {
        [self.glyphs, self.icons, self.images, self.paths, self.layers]
            .iter()
            .fold(0, |n, r| n.saturating_add(r.bytes))
    }
}

/// One owner in the memory report (ADR-0023): what it holds, in its own
/// unit, and the bytes it knows of. A heap owner counts its containers at
/// their capacity (what their elements own beyond them aside); a GPU owner
/// counts its textures and buffers exactly, outside the heap.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Owner {
    /// Resource category shown in the report.
    pub name: &'static str,
    /// Number of live resources of this category.
    pub count: usize,
    /// Unit used to describe each counted resource.
    pub unit: &'static str,
    /// Total bytes occupied by this category.
    pub bytes: u64,
    /// Whether the bytes are held on the GPU.
    pub gpu: bool,
}

impl Owner {
    /// Describe a CPU-side allocation category with its measured size.
    #[must_use]
    pub fn heap(name: &'static str, count: usize, unit: &'static str, bytes: u64) -> Self {
        Self {
            name,
            count,
            unit,
            bytes,
            gpu: false,
        }
    }

    /// Describe retained GPU resources using their renderer-reported footprint.
    #[must_use]
    pub fn gpu(name: &'static str, held: Raster, unit: &'static str) -> Self {
        Self {
            name,
            count: held.count,
            unit,
            bytes: u64::try_from(held.bytes).unwrap_or(u64::MAX),
            gpu: true,
        }
    }
}

/// `n` values of `T`, in bytes.
#[must_use]
pub fn bytes_of<T>(n: usize) -> u64 {
    u64::try_from(n.saturating_mul(std::mem::size_of::<T>())).unwrap_or(u64::MAX)
}

/// Everything one frame did: why it ran, what the reactive runtime did,
/// how long each stage took, how the layout changed and what it left held.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct FrameReport {
    /// Sequence number identifying the measured frame.
    pub number: u64,
    /// What led to this frame (clicks, keys, resizes, explicit actions), in order.
    pub causes: Vec<String>,
    /// Reactive operations attributed to this frame.
    pub reactive: ReactiveTrace,
    /// Names of child and row setups in entry order, including any that unwind.
    pub setups: Vec<&'static str>,
    /// Bound closures run while laying out (ADR-0013's bindings by phase).
    pub bindings: u64,
    /// Pieces of text shaped (ADR-0019): none on a resize or a relayout,
    /// the changed one on a keystroke.
    pub shaped: u64,
    /// Duration of each stage of this frame.
    pub timings: Timings,
    /// Differences from the previous frame's layout and paint.
    pub diff: LayoutDiff,
    /// What layout did over the frame's passes (ADR-0014): calls, cache
    /// misses, measure calls, containers placed again (`placements`: none
    /// while something only scrolls, fades or moves) and parallel jobs.
    pub layout: LayoutStats,
    /// The nodes layout visited over the frame's passes (ADR-0013): resolved
    /// again, walked to what below needed it, frame nodes written.
    pub visits: crate::layout::Visits,
    /// What paint recorded (ADR-0016).
    pub paint: PaintStats,
    /// Where paint recorded again or only moved what it kept, in window
    /// coordinates: what the overlay flashes (ADR-0023).
    pub painted: Vec<Repaint>,
    /// Signals written in a phase after an earlier phase of the frame read
    /// them (ADR-0013's debug check; debug builds).
    pub late: Vec<crate::reactive::LateWrite>,
    /// Keys a control node's commit found duplicated this frame (ADR-0026),
    /// in every build: each reported once while it stays duplicated, at
    /// most 64 a frame ([`crate::component::take_duplicate_keys`]).
    pub duplicate_keys: Vec<crate::component::DuplicateKey>,
    /// State a [`crate::component::redraw`] threw away with the view it
    /// replaced this frame (ADR-0026), in every build, at most 64 a frame.
    pub lost_state: Vec<crate::component::LostState>,
    /// What the renderer drew and uploaded.
    pub drawn: crate::scene::Drawn,
    /// Resources held when the frame completed.
    pub footprint: Footprint,
    /// The frame's field record and attribution (ADR-0051 §3.5): its
    /// typed causes, counts, times and charged ops, as sent to a pool.
    pub record: crate::profile::Frame,
}

/// What paint did in one frame (ADR-0016): how many chunks it painted, how
/// many it recorded again and why (Blink's `StyleDifference`: a box that
/// was laid out again, `NeedsLayout`; paint that changed, `NeedsPaint`), and
/// how many nodes only moved, faded or were clipped anew (`NeedsProperty`),
/// which records nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct PaintStats {
    /// Total chunks represented in this frame's paint.
    pub chunks: usize,
    /// Chunks recorded this frame, new ones included.
    pub recorded: usize,
    /// Of them, chunks whose box changed size.
    pub relaid: usize,
    /// Of them, chunks whose paint changed in a box of the same size.
    pub repainted: usize,
    /// Nodes whose offset, opacity, transform or clip alone changed.
    pub moved: usize,
    /// Frame nodes the record visited (ADR-0013: only what changed, with the
    /// subtrees its property state moved).
    pub visited: usize,
    #[cfg(test)]
    pub(crate) prop_writes: usize,
    #[cfg(test)]
    pub(crate) table_walks: usize,
}

/// The hit table's work on this thread so far (`HIT-MEASURE`, D334 T2):
/// take one before an interaction and [`HitWork::since`] it after.
#[cfg(feature = "testing")]
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitWork {
    /// Walks of the whole frame for the compositor's tables.
    pub table_walks: u64,
    /// Hit indexes made from nothing (a table with no index before it to
    /// be made from).
    pub index_builds: u64,
    /// Spaces of a hit index packed (in an index made from nothing, or
    /// one made from the index before it: only the spaces whose boxes
    /// changed).
    pub spaces_built: u64,
    /// Index nodes and entries hits examined.
    pub candidates: u64,
    /// Spaces placed on the canvas (each space, once a frame a hit first
    /// hits through).
    pub placed: u64,
    /// Nodes a patch of the tables looked at to tell whether a moving
    /// node's destination recordings need a walk: the nodes it visited,
    /// while some moving node has them, else none (never every moving
    /// node).
    pub endpoint_checks: u64,
}

#[cfg(feature = "testing")]
impl HitWork {
    /// The work done since `before`.
    #[must_use]
    pub const fn since(self, before: Self) -> Self {
        Self {
            table_walks: self.table_walks.saturating_sub(before.table_walks),
            index_builds: self.index_builds.saturating_sub(before.index_builds),
            spaces_built: self.spaces_built.saturating_sub(before.spaces_built),
            candidates: self.candidates.saturating_sub(before.candidates),
            placed: self.placed.saturating_sub(before.placed),
            endpoint_checks: self.endpoint_checks.saturating_sub(before.endpoint_checks),
        }
    }
}

/// The hit table's work on this thread so far ([`HitWork`]).
#[cfg(feature = "testing")]
#[doc(hidden)]
#[must_use]
pub fn hit_work() -> HitWork {
    HitWork {
        table_walks: crate::paint::table_walks(),
        index_builds: crate::clip::index_builds(),
        spaces_built: crate::clip::spaces_built(),
        candidates: crate::clip::candidates(),
        placed: crate::clip::placed(),
        endpoint_checks: crate::paint::endpoint_checks(),
    }
}

pub(crate) struct BindingRead {
    pub phase: &'static str,
    pub via: Option<u64>,
    pub signal: crate::reactive::SignalRef,
}

/// One region a frame's paint touched.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Repaint {
    /// Retained chunk that changed, for joining the report to the display list.
    pub chunk: u64,
    /// Window rectangle touched by the paint change.
    pub bounds: Bounds,
    /// Recorded again (`NeedsLayout`, `NeedsPaint`, or new), else only its
    /// offset, opacity, transform or clip changed (`NeedsProperty`).
    pub recorded: bool,
}

impl fmt::Display for PaintStats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "chunks {}  recorded {} (layout {}, paint {})  moved {}  visited {}",
            self.chunks, self.recorded, self.relaid, self.repainted, self.moved, self.visited
        )
    }
}

impl fmt::Display for crate::scene::Drawn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let signed = format!(
            "signed {}{}",
            self.signed,
            if self.planned_whole { " (whole)" } else { "" }
        );
        if !self.submitted {
            return write!(f, "{signed}  nothing submitted");
        }
        write!(
            f,
            "{signed}  encoded {}  uploaded {}  damage {} px in {} rects  layers {} (kept {}{})  folded {}",
            self.encoded,
            bytes(self.uploaded),
            self.damage,
            self.damage_rects,
            self.layers,
            self.layers_kept,
            if self.layers == 0 {
                String::new()
            } else {
                format!(", {} px drawn", self.layer_damage)
            },
            self.folded
        )
    }
}

impl fmt::Display for FrameReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let causes = if self.causes.is_empty() {
            "redraw".to_owned()
        } else {
            self.causes.join("; ")
        };
        writeln!(f, "frame {}: {causes}", self.number)?;
        writeln!(
            f,
            "  signals  wrote [{}]  read [{}]  effects run {}",
            join(&self.reactive.writes),
            join(&self.reactive.reads),
            self.reactive.effect_runs
        )?;
        writeln!(
            f,
            "  setups   {} [{}]  bindings {}",
            self.setups.len(),
            self.setups.join(", "),
            self.bindings
        )?;
        writeln!(
            f,
            "  time     build {}  layout {}  paint {}",
            ms(self.timings.build),
            ms(self.timings.layout),
            ms(self.timings.paint)
        )?;
        writeln!(
            f,
            "  layout   {}  {}  text shaped {}",
            self.diff,
            self.layout_counts(),
            self.shaped
        )?;
        writeln!(f, "  visits   {}", self.visits)?;
        writeln!(f, "  paint    {}  gpu {}", self.paint, self.drawn)?;
        for late in &self.late {
            writeln!(f, "  LATE     {late}")?;
        }
        for dup in &self.duplicate_keys {
            writeln!(f, "  DUP KEY  {dup}")?;
        }
        for lost in &self.lost_state {
            writeln!(f, "  LOST     {lost}")?;
        }
        write!(f, "  holds    {}", self.footprint)
    }
}

impl FrameReport {
    /// Layout's counters as one line: `calls 12 misses 3 measures 40 placed 2 jobs 0`.
    #[must_use]
    pub fn layout_counts(&self) -> String {
        let l = self.layout;
        format!(
            "calls {}  misses {}  measures {}  placed {}  jobs {}",
            l.calls, l.misses, l.measures, l.placements, l.jobs
        )
    }

    /// The area paint flashed: recorded again and moved, in square logical pixels.
    #[must_use]
    pub fn painted_area(&self) -> (f32, f32) {
        self.painted.iter().fold((0.0, 0.0), |(rec, mov), p| {
            let a = p.bounds.width.max(0.0) * p.bounds.height.max(0.0);
            if p.recorded { (rec + a, mov) } else { (rec, mov + a) }
        })
    }
}

impl Footprint {
    /// What the caches hold, then the reactive graph and the heap: the two
    /// lines the HUD shows, which [`fmt::Display`] joins.
    #[must_use]
    pub fn lines(&self) -> [String; 2] {
        let g = self.graph;
        let heap = match (self.heap, self.thread) {
            (Some(h), Some(t)) => format!(
                "heap {} live, this frame {} allocations {} ({} on this thread, {})",
                bytes(h.live),
                h.allocations,
                bytes(h.allocated),
                t.allocations,
                bytes(t.allocated)
            ),
            (Some(h), None) => format!(
                "heap {} live, this frame {} allocations {}",
                bytes(h.live),
                h.allocations,
                bytes(h.allocated)
            ),
            (None, _) => "heap not counted".to_owned(),
        };
        [
            format!(
                "{} nodes  {} shaped  glyphs {}  icons {}  images {}  paths {}  layers {}  chunks {}",
                self.nodes, self.shaped, self.glyphs, self.icons, self.images, self.paths, self.layers, self.chunks
            ),
            format!(
                "signals {}  computed {}  effects {}  subscriptions {}  {heap}",
                g.signals, g.computeds, g.effects, g.subscriptions
            ),
        ]
    }
}

impl fmt::Display for Footprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [caches, graph] = self.lines();
        write!(f, "{caches}  {graph}")
    }
}

impl fmt::Display for Raster {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({})",
            self.count,
            bytes(u64::try_from(self.bytes).unwrap_or(u64::MAX))
        )
    }
}

/// `n` bytes in the largest unit that keeps it above 1.
#[must_use]
pub fn bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let mut v = crate::convert::u64_to_f64(n);
    for unit in ["KB", "MB"] {
        v /= 1024.0;
        if v < 1024.0 {
            return format!("{v:.1} {unit}");
        }
    }
    format!("{:.1} GB", v / 1024.0)
}

fn join(items: &[impl fmt::Display]) -> impl fmt::Display {
    fmt::from_fn(move |f| {
        for (i, item) in items.iter().enumerate() {
            if i != 0 {
                f.write_str(", ")?;
            }
            fmt::Display::fmt(item, f)?;
        }
        Ok(())
    })
}

/// `d` in milliseconds, two decimals.
#[must_use]
pub fn ms(d: Duration) -> String {
    format!("{:.2}ms", d.as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::{Element, IntoElement, div, text};
    use crate::layout::{LayoutTree, UiState};
    use crate::styled::Styled;
    use crate::text::TextSystem;

    #[test]
    fn trace_labels_are_formatted_only_when_displayed() {
        let calls = std::cell::Cell::new(0);
        let signal = crate::reactive::SignalRef {
            id: 23,
            label: None,
            created_at: None,
        };
        let named = crate::reactive::SignalRef {
            id: 7,
            label: Some("toast"),
            created_at: None,
        };
        let calls = &calls;
        let items = [named, signal].map(|item| {
            fmt::from_fn(move |f| {
                calls.set(calls.get() + 1);
                fmt::Display::fmt(&item, f)
            })
        });
        let joined = join(&items);
        assert_eq!(calls.get(), 0);
        assert_eq!(joined.to_string(), "toast, signal#23");
        assert_eq!(calls.get(), 2);
    }

    fn card(key: u64, label: &str) -> Element {
        div().key(key).height(40.0).child(text(label)).into_element()
    }

    crate::engine::engine_local! {
        /// The test's window tree: each test runs on a thread of its own,
        /// so its frames are passes of one retained tree, whose nodes keep
        /// their ids from frame to frame (ADR-0026, "Node identity").
        [Fresh] static TREE: std::cell::RefCell<Option<Box<LayoutTree>>> = const { std::cell::RefCell::new(None) };
    }

    fn frame(cards: Vec<Element>) -> Vec<FrameNode> {
        let mut ts = TextSystem::new();
        TREE.with_borrow_mut(|t| {
            t.get_or_insert_with(Box::default)
                .layout(
                    &div().children(cards).into_element(),
                    400.0,
                    400.0,
                    &UiState::default(),
                    &mut crate::motion::Motion::default(),
                    &mut ts,
                )
                .snapshot()
        })
    }

    #[test]
    fn same_frame_has_no_changes() {
        let a = frame(vec![card(1, "one"), card(2, "two")]);
        assert!(diff(&a, &a).is_empty());
    }

    #[test]
    fn keyed_insert_reads_as_one_added_and_the_rest_moved() {
        let before = frame(vec![card(1, "one"), card(2, "two")]);
        let after = frame(vec![card(3, "new"), card(1, "one"), card(2, "two")]);
        let d = diff(&before, &after);

        let added = d.count(|c| matches!(c, Change::Added { .. }));
        assert_eq!(added, 2, "the new card and its text: {d}");
        assert_eq!(d.count(Change::repainted), 0, "keyed cards keep their identity: {d}");
        assert_eq!(
            d.count(Change::moved),
            4,
            "both old cards and their texts shift down: {d}"
        );
        assert!((d.largest_shift() - 40.0).abs() < EPSILON);
    }

    #[test]
    fn text_change_is_a_repaint_without_shift() {
        let before = frame(vec![card(1, "idle")]);
        let after = frame(vec![card(1, "busy")]);
        let d = diff(&before, &after);
        assert_eq!(d.count(Change::repainted), 1, "{d}");
        assert_eq!(d.count(Change::moved), 0);
    }

    /// Two keyed siblings laid over each other swap: no box moves and
    /// nothing repaints, but the other one is now on top, painted and hit
    /// first. The diff reports it, so the cold check (`diff(live, cold)`
    /// empty) fails on an incremental frame that kept the old order.
    #[test]
    fn overlapping_siblings_that_swap_are_reported_reordered() {
        use crate::color::Color;
        use crate::style::Position;
        let layer = |key: u64, color: Color| {
            div()
                .key(key)
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .size(40.0)
                .background(color)
                .into_element()
        };
        let before = frame(vec![layer(1, Color::BLACK), layer(2, Color::WHITE)]);
        let after = frame(vec![layer(2, Color::WHITE), layer(1, Color::BLACK)]);
        let d = diff(&before, &after);
        assert_eq!(d.count(|c| matches!(c, Change::Reordered { .. })), 1, "{d}");
        assert_eq!(d.changes.len(), 1, "nothing else changed: {d}");
        assert!(!d.is_empty(), "the cold check fails on the old order");
    }

    /// Order is among siblings: two overlapping parents that swap are one
    /// reorder, and the children each kept in its own order are none,
    /// however many the parent that stayed in the run holds.
    #[test]
    fn a_reorder_is_counted_among_siblings_not_in_the_flattened_order() {
        use crate::color::Color;
        use crate::style::Position;
        let layer = |key: u64, color: Color, children: usize| {
            div()
                .key(key)
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .size(40.0)
                .background(color)
                .children((0..children).map(|i| {
                    div()
                        .size(10.0)
                        .background(color)
                        .key(u64::try_from(i).unwrap())
                        .into_element()
                }))
                .into_element()
        };
        let before = frame(vec![layer(1, Color::BLACK, 3), layer(2, Color::WHITE, 1)]);
        let after = frame(vec![layer(2, Color::WHITE, 1), layer(1, Color::BLACK, 3)]);
        let d = diff(&before, &after);
        assert_eq!(d.count(|c| matches!(c, Change::Reordered { .. })), 1, "{d}");
        assert_eq!(d.changes.len(), 1, "the children kept their order: {d}");
    }

    #[test]
    fn removed_node_is_reported_at_its_old_place() {
        let before = frame(vec![card(1, "one"), card(2, "two")]);
        let after = frame(vec![card(2, "two")]);
        let d = diff(&before, &after);
        assert_eq!(d.count(|c| matches!(c, Change::Removed { .. })), 2, "{d}");
    }
}
