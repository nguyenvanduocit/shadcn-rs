use std::cell::{Ref, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use crate::color::Color;
use crate::edit::TextField;
use crate::element::{Handlers, InputMode, Semantics};
use crate::focus::FocusHandle;
use crate::geometry::{Bounds, NodeId, NodePath, PathSeg};
use crate::icon::Icon;
use crate::scroll::ScrollHandle;
use crate::style::{Corners, Cursor, Edges, Effects, Painted, ResolvedText, Ring};
use crate::text::{InlineSlot, Run};

crate::engine::engine_local! {
    /// The committed frame visible to callbacks. A cold frame enters with
    /// no live frame in scope.
    [Fresh] static CURRENT_FRAME: RefCell<Option<Rc<Frame>>> = const { RefCell::new(None) };
}

/// A node's measured rectangle in layout space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The border box with ancestor scroll offsets at zero.
    pub bounds: Bounds,
    slot: Slot,
    scroller: Option<Slot>,
    id: NodeId,
}

impl crate::engine::fork_data::Sealed for Placed {}
impl crate::engine::ForkData for Placed {}

impl Placed {
    pub(super) fn new(bounds: Bounds, slot: Slot, scroller: Option<Slot>, id: NodeId) -> Self {
        Self {
            bounds,
            slot,
            scroller,
            id,
        }
    }

    /// Maps the rectangle through the current frame's committed scroll chain.
    /// Returns `None` when the node retired or there is no current frame.
    #[must_use]
    pub fn to_window(self) -> Option<Bounds> {
        CURRENT_FRAME
            .try_with(|current| {
                let current = current.borrow();
                let frame = current.as_ref()?;
                let node = frame.slots.get(self.slot)?.as_ref()?;
                (node.id == self.id && node.scroller == self.scroller).then(|| frame.to_window(self.slot, self.bounds))
            })
            .ok()
            .flatten()
    }

    /// The enclosing window rectangle after the current frame's committed
    /// scroll, sticky positioning and paint transforms are applied.
    #[must_use]
    pub fn to_painted_window(self) -> Option<Bounds> {
        CURRENT_FRAME
            .try_with(|current| {
                let current = current.borrow();
                let frame = current.as_ref()?;
                let node = frame.slots.get(self.slot)?.as_ref()?;
                (node.id == self.id && node.scroller == self.scroller)
                    .then(|| crate::interact::laid_painted_rect(frame, self.slot.index(), self.bounds))
            })
            .ok()
            .flatten()
    }

    /// The window point `point` in this rectangle's own layout space: the
    /// inverse of the scroll, sticky positioning and paint transforms
    /// [`Self::to_painted_window`] applies, so a scale, a flip or a turn of
    /// the node or of an ancestor is undone exactly (the same inverse the
    /// pointer is dispatched through). `None` when the node retired, there
    /// is no current frame, or a scale of 0 flattens it.
    #[must_use]
    pub fn window_to_local(self, point: (f32, f32)) -> Option<[f32; 2]> {
        CURRENT_FRAME
            .try_with(|current| {
                let current = current.borrow();
                let frame = current.as_ref()?;
                let node = frame.slots.get(self.slot)?.as_ref()?;
                if node.id != self.id || node.scroller != self.scroller {
                    return None;
                }
                let (x, y) = crate::interact::laid_local_point(frame, self.slot.index(), point)?;
                Some([x, y])
            })
            .ok()
            .flatten()
    }

    /// Whether the window point `point` is inside this rectangle as it is
    /// painted, not in the enclosure of that shape (a turned box's
    /// corners lie outside it). The edges are those of
    /// [`Bounds::contains`]: left and top in, right and bottom out, as the
    /// pointer's hit test has them. `false` where [`Self::window_to_local`]
    /// is `None`.
    #[must_use]
    pub fn contains_window(self, point: (f32, f32)) -> bool {
        self.window_to_local(point)
            .is_some_and(|[x, y]| self.bounds.contains(x, y))
    }
}

#[cfg(test)]
crate::engine::engine_local! {
    [Shared("test instrumentation counts live frame walks on this thread")]
    static WALK_VISITS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn walk_visits() -> u64 {
    WALK_VISITS.get()
}

/// The referee can inspect the live result while checking it. Those reads
/// are separate from the engine walks measured by the publication harness.
pub(crate) fn check_without_walk_count<T>(check: impl FnOnce() -> T) -> T {
    #[cfg(test)]
    let _restore = {
        struct Restore(u64);
        impl Drop for Restore {
            fn drop(&mut self) {
                WALK_VISITS.set(self.0);
            }
        }
        Restore(WALK_VISITS.get())
    };
    check()
}

fn count_walk<T>(entry: &T) {
    let _ = entry;
    #[cfg(test)]
    if !crate::reactive::is_cold() {
        WALK_VISITS.set(WALK_VISITS.get().saturating_add(1));
    }
}

use super::changes::{SlotChange, SlotChanges};
use super::identity::{Slot, SlotExhausted};

mod slot_tree {
    use super::super::identity::{Slot, SlotExhausted, SlotTable};

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    struct Links {
        parent: Option<Slot>,
        first: Option<Slot>,
        last: Option<Slot>,
        prev: Option<Slot>,
        next: Option<Slot>,
    }

    const _: () = assert!(std::mem::size_of::<Links>() == 5 * 8);

    /// The ordered topology shares the entry index. Its links always name a
    /// generation so unlinking a node cannot accidentally reach its successor.
    #[derive(Clone, Debug, Default)]
    pub(super) struct SlotTree<T> {
        entries: SlotTable<T>,
        links: Vec<Links>,
        first: Option<Slot>,
        last: Option<Slot>,
    }

    impl<T> SlotTree<T> {
        pub(super) fn reserve(&mut self, nodes: usize) {
            self.entries.reserve(nodes);
            self.links.reserve(nodes);
        }
        fn links(&self, slot: Slot) -> Option<Links> {
            self.entries.get(slot)?;
            self.links.get(slot.index()).copied()
        }

        pub(super) fn get(&self, slot: Slot) -> Option<&T> {
            self.entries.get(slot)
        }

        pub(super) fn get_mut(&mut self, slot: Slot) -> Option<&mut T> {
            self.entries.get_mut(slot)
        }

        pub(super) fn capacity_used(&self) -> usize {
            self.entries.capacity_used()
        }

        pub(super) fn held_bytes(&self) -> usize {
            self.entries
                .held_bytes()
                .saturating_add(self.links.capacity().saturating_mul(std::mem::size_of::<Links>()))
        }

        pub(super) fn live_slot(&self, index: usize) -> Option<Slot> {
            self.entries.live_slot(index)
        }

        pub(super) fn clear(&mut self) {
            self.entries.clear();
            self.links.fill(Links::default());
            self.first = None;
            self.last = None;
        }

        pub(super) fn insert(
            &mut self,
            node: T,
            parent: Option<Slot>,
            prev: Option<Slot>,
        ) -> Result<Slot, SlotExhausted> {
            let slot = self.entries.insert(node)?;
            if slot.index() == self.links.len() {
                self.links.push(Links::default());
            }
            self.link(slot, parent, prev);
            Ok(slot)
        }

        fn link(&mut self, slot: Slot, parent: Option<Slot>, prev: Option<Slot>) {
            let next = match prev {
                Some(prev) => self.links(prev).and_then(|l| l.next),
                None => self.first_child(parent),
            };
            if let Some(links) = self.links.get_mut(slot.index()) {
                links.parent = parent;
                links.prev = prev;
                links.next = next;
            }
            self.connect_left(parent, prev, Some(slot));
            self.connect_right(parent, next, Some(slot));
        }

        fn unlink(&mut self, slot: Slot) {
            if let Some(Links { parent, prev, next, .. }) = self.links(slot) {
                self.connect_left(parent, prev, next);
                self.connect_right(parent, next, prev);
            }
        }

        pub(super) fn move_after(&mut self, slot: Slot, parent: Option<Slot>, prev: Option<Slot>) -> bool {
            let Some(links) = self.links(slot) else { return false };
            if (links.parent, links.prev) == (parent, prev) {
                return false;
            }
            self.unlink(slot);
            self.link(slot, parent, prev);
            true
        }

        fn remove_leaf(&mut self, slot: Slot) -> Option<T> {
            if self.links(slot)?.first.is_some() {
                return None;
            }
            self.unlink(slot);
            if let Some(links) = self.links.get_mut(slot.index()) {
                *links = Links::default();
            }
            self.entries.remove(slot)
        }

        pub(super) fn remove(&mut self, slot: Slot) -> Option<T> {
            // A child carried out of a removed parent will be linked at its
            // new parent when placed. Keep its generation until then.
            while let Some(child) = self.first_child(Some(slot)) {
                self.move_after(child, None, self.last);
            }
            self.remove_leaf(slot)
        }

        fn connect_left(&mut self, parent: Option<Slot>, prev: Option<Slot>, next: Option<Slot>) {
            if let Some(prev) = prev {
                if let Some(links) = self.links.get_mut(prev.index()) {
                    links.next = next;
                }
            } else if let Some(parent) = parent {
                if let Some(links) = self.links.get_mut(parent.index()) {
                    links.first = next;
                }
            } else {
                self.first = next;
            }
        }

        fn connect_right(&mut self, parent: Option<Slot>, next: Option<Slot>, prev: Option<Slot>) {
            if let Some(next) = next {
                if let Some(links) = self.links.get_mut(next.index()) {
                    links.prev = prev;
                }
            } else if let Some(parent) = parent {
                if let Some(links) = self.links.get_mut(parent.index()) {
                    links.last = prev;
                }
            } else {
                self.last = prev;
            }
        }

        pub(super) fn first_child(&self, parent: Option<Slot>) -> Option<Slot> {
            match parent {
                Some(slot) => self.links(slot)?.first,
                None => self.first,
            }
        }

        pub(super) fn next_sibling(&self, slot: Slot) -> Option<Slot> {
            self.links(slot)?.next
        }

        pub(super) fn previous_sibling(&self, slot: Slot) -> Option<Slot> {
            self.links(slot)?.prev
        }

        pub(super) fn follows(&self, slot: Slot, parent: Slot, previous: Option<Slot>) -> bool {
            self.links(slot)
                .is_some_and(|links| (links.parent, links.prev) == (Some(parent), previous))
        }

        pub(super) fn after_subtree(&self, mut slot: Slot) -> Option<Slot> {
            loop {
                let links = self.links(slot)?;
                if let Some(next) = links.next {
                    return Some(next);
                }
                slot = links.parent?;
            }
        }

        pub(super) fn next(&self, slot: Slot) -> Option<Slot> {
            self.first_child(Some(slot)).or_else(|| self.after_subtree(slot))
        }

        fn deepest_last(&self, mut slot: Slot) -> Slot {
            while let Some(last) = self.links(slot).and_then(|l| l.last) {
                slot = last;
            }
            slot
        }

        fn prev(&self, slot: Slot) -> Option<Slot> {
            let links = self.links(slot)?;
            links.prev.map(|s| self.deepest_last(s)).or(links.parent)
        }

        pub(super) fn parent(&self, slot: Slot) -> Option<Slot> {
            self.links(slot)?.parent
        }

        fn depth(&self, slot: Slot) -> usize {
            std::iter::successors(self.parent(slot), |s| self.parent(*s)).count()
        }

        /// Paint order for rare diagnostics. Align the depths, find the
        /// sibling branches that diverge, then search in both directions.
        pub(super) fn before(&self, mut a: Slot, mut b: Slot) -> bool {
            if a == b || self.entries.get(a).is_none() || self.entries.get(b).is_none() {
                return false;
            }
            let a_depth = self.depth(a);
            let b_depth = self.depth(b);
            for _ in 0..a_depth.saturating_sub(b_depth) {
                let Some(parent) = self.parent(a) else { return false };
                if parent == b {
                    return false;
                }
                a = parent;
            }
            for _ in 0..b_depth.saturating_sub(a_depth) {
                let Some(parent) = self.parent(b) else { return false };
                if parent == a {
                    return true;
                }
                b = parent;
            }
            while let (Some(pa), Some(pb)) = (self.parent(a), self.parent(b)) {
                if pa == pb {
                    break;
                }
                a = pa;
                b = pb;
            }
            let Some(links) = self.links(a) else { return false };
            let (mut left, mut right) = (links.prev, links.next);
            while left.is_some() || right.is_some() {
                if right == Some(b) {
                    return true;
                }
                if left == Some(b) {
                    return false;
                }
                left = left.and_then(|p| self.links(p)?.prev);
                right = right.and_then(|p| self.links(p)?.next);
            }
            false
        }

        pub(super) fn walk(&self) -> SlotWalk<'_, T> {
            SlotWalk {
                tree: self,
                front: self.first,
                back: self.last,
                from_back: false,
                remaining: self.entries.len(),
            }
        }
    }

    pub(super) struct SlotWalk<'a, T> {
        tree: &'a SlotTree<T>,
        front: Option<Slot>,
        back: Option<Slot>,
        from_back: bool,
        remaining: usize,
    }

    impl<'a, T> Iterator for SlotWalk<'a, T> {
        type Item = (Slot, &'a T);

        fn next(&mut self) -> Option<Self::Item> {
            self.remaining = self.remaining.checked_sub(1)?;
            let slot = self.front?;
            self.front = self.tree.next(slot);
            Some((slot, self.tree.entries.get(slot)?))
        }

        fn size_hint(&self) -> (usize, Option<usize>) {
            (self.remaining, Some(self.remaining))
        }
    }

    impl<T> DoubleEndedIterator for SlotWalk<'_, T> {
        fn next_back(&mut self) -> Option<Self::Item> {
            self.remaining = self.remaining.checked_sub(1)?;
            let slot = self.back?;
            let slot = if std::mem::replace(&mut self.from_back, true) {
                slot
            } else {
                self.tree.deepest_last(slot)
            };
            self.back = self.tree.prev(slot);
            Some((slot, self.tree.entries.get(slot)?))
        }
    }

    impl<T> ExactSizeIterator for SlotWalk<'_, T> {}

    #[test]
    #[cfg(test)]
    fn frame_slot_walk_checks_both_directions_after_moves() {
        let mut tree = SlotTree::default();
        let root = tree.insert('a', None, None).expect("root");
        let child = tree.insert('c', Some(root), None).expect("child");
        let before = tree.insert('b', Some(root), None).expect("sibling");
        let layer = tree.insert('d', None, Some(root)).expect("layer");
        assert!(tree.move_after(child, Some(layer), None));
        assert_eq!(tree.remove_leaf(before), Some('b'));
        let inserted = tree.insert('e', Some(layer), Some(child)).expect("inserted child");
        assert_eq!(inserted.index(), before.index());
        assert!(!tree.move_after(before, None, None));
        assert_eq!(tree.remove_leaf(before), None);
        assert_eq!(tree.remove_leaf(layer), None);
        assert_eq!(tree.walk().map(|(_, ch)| *ch).collect::<String>(), "adce");
        for (i, (a, _)) in tree.walk().enumerate() {
            for (j, (b, _)) in tree.walk().enumerate() {
                assert_eq!(tree.before(a, b), i < j);
            }
        }
        let backwards = |t: &SlotTree<char>| t.walk().rev().map(|(_, ch)| *ch).collect::<String>();
        assert_eq!(backwards(&tree), "ecda");
        let links = tree.links.get_mut(inserted.index()).expect("inserted child's links");
        links.prev = None;
        assert_ne!(backwards(&tree), "ecda");
    }
}

use slot_tree::SlotTree;

gui_api! {
    internal
    /// How a node's box is painted.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Look {
        /// Solid colour behind this node's content.
        pub background: Option<Color>,
        /// Used border thickness on each physical edge.
        pub border: Edges<f32>,
        /// Colour of the node's border, when painted.
        pub border_color: Option<Color>,
        /// Pattern used for all painted border sides.
        pub border_style: crate::style::BorderStyle,
        /// Its shape as asked; paint resolves its radii against the box it
        /// paints (`Shape::used`).
        pub shape: crate::shape::Shape,
        /// Shadows painted around the resolved outline.
        pub shadows: crate::style::Shadows,
        /// Optional outline drawn at its configured offset.
        pub ring: Option<Ring>,
        /// Additional edge, inset, border and backdrop painting.
        pub decoration: crate::shape::Decoration,
        /// How far past its border box it takes the pointer.
        pub hit_slop: Edges<f32>,
        /// Its own opacity (CSS `opacity`): below 1 it and its children paint
        /// aside as one group, composited at it, so an ancestor's is not theirs.
        pub opacity: f32,
        /// It paints nothing and takes no pointer: it or an ancestor is
        /// `invisible` or dormant, or an inline its paragraph's clamp hides.
        pub invisible: bool,
        /// Of those, dormancy alone ([`crate::Div::dormant`]) hides it: it is
        /// still a member of its lists ([`Frame::navigable`]).
        pub dormant: bool,
        /// Gradient, mask and filter operations for this node.
        pub effects: Effects,
        /// The scale and turn its painting takes, with its children's.
        pub transform: Painted,
        /// The content provided to the node that its effects resolve against
        /// (`currentColor`, the `ch` unit); without effects, its shape alone
        /// (no colour).
        pub text: ResolvedText,
    }
}

/// What a node draws inside its box.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    /// No independent content to draw inside this box.
    None,
    /// A shaped paragraph and its resolved typography.
    Text {
        /// Shared with the layout tree (and the leaf the layout pool
        /// measures), as `runs` is, so writing the node anew copies neither.
        content: Arc<str>,
        /// Typography used to shape and position the displayed text.
        text: ResolvedText,
        /// Parts of `content` styled on their own; empty when it has one style.
        runs: Rc<[Run]>,
        /// The boxes of its atomic inlines ([`crate::Text::child`]) in its
        /// lines, each on a [`crate::text::OBJECT`] of `content`: its
        /// children, which paint themselves. [`crate::text::readable`]
        /// gives `content` without them.
        boxes: Vec<InlineSlot>,
    },
    /// Rasterized vector icon.
    Icon {
        /// Icon glyph selected for this node.
        icon: Icon,
        /// Resolved tint applied to the icon.
        color: Color,
        /// Stroke thickness requested for the icon.
        stroke_width: f32,
    },
    /// Vector paths painted in declaration order.
    Figures(Vec<crate::figure::Figure>),
    /// A picture laid into the content box when painted.
    Drawn(crate::chunk::Drawing),
    /// Image clipped to the node's corners.
    Image {
        /// Source pixels to draw into the content box.
        source: crate::image::ImageSource,
        /// Resolved image clipping radii.
        radius: Corners,
    },
    /// Text field contents and presentation state.
    Input {
        /// What the input shows: its value with any composition in it,
        /// its text shared with its leaf ([`crate::edit::Shown`]).
        edit: crate::edit::Shown,
        /// The byte range of `edit.text` an input method is composing.
        preedit: Option<(usize, usize)>,
        /// Text displayed when the input has no value.
        placeholder: Arc<str>,
        /// Tint used for placeholder text.
        placeholder_color: Color,
        /// Highlight colour for the selected range.
        selection_color: Color,
        /// Colours of the value's lines, in place of the text's own.
        line_colors: Option<crate::LineColors>,
        /// Typography used to shape and position the displayed text.
        text: ResolvedText,
        /// Whether the field owns keyboard focus in this frame.
        focused: bool,
        /// Whether the field supports multiple lines.
        multiline: bool,
        /// Input mode advertised for the focused field.
        mode: InputMode,
    },
}

/// Scroll state of a scroll container.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scroll {
    /// The retained recording band in the scroller's content space.
    pub(crate) interest: Bounds,
    /// The offset as laid out and drawn, within the built bounds.
    pub offset: (f32, f32),
    /// What the offset moves its children by, in whole device pixels
    /// (ADR-0020): their paint space is the container's, this applied as a
    /// transform (ADR-0016), so scrolling records nothing again.
    pub applied: (f32, f32),
    /// Reachable distance on each axis. A reversed flex axis reaches it at a negative offset.
    pub max: (f32, f32),
    /// The offset exactly ([`crate::compositor::motion`]): what motion
    /// moves it from, on the UI's side and the compositor's.
    pub(crate) pos: crate::compositor::motion::Exact,
    /// Smallest logical offset on each axis.
    pub(crate) start: crate::compositor::motion::Exact,
    /// The upper signed endpoint in motion units.
    pub(crate) end: crate::compositor::motion::Exact,
    pub(crate) input: ScrollInput,
    /// Colour of the scrollbar thumb: the container's text colour, faded.
    pub thumb: Color,
    /// How many times the UI jumped the offset (`crate::scroll::Move`):
    /// another in a commit stops what the compositor moves by itself there
    /// (a fling), never the reader's input (ADR-0032, I4).
    pub generation: u64,
}

// Keep the permission bits alongside the optional list band's discriminant.
// Publishing them costs no additional bytes per frame node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ScrollInput {
    Ordinary((bool, bool)),
    Windowed((bool, bool), (i64, i64)),
}

impl ScrollInput {
    pub(super) fn new(axes: (bool, bool), band: Option<(i64, i64)>) -> Self {
        band.map_or(Self::Ordinary(axes), |band| Self::Windowed(axes, band))
    }
}

impl Scroll {
    /// CSS Overflow 3 §3.1 computes visible to auto alongside a scroll container.
    pub(crate) fn user_axes(overflow: taffy::Point<taffy::Overflow>) -> (bool, bool) {
        use taffy::Overflow::{Hidden, Scroll, Visible};
        let allows = |axis, other| axis == Scroll || (axis == Visible && matches!(other, Hidden | Scroll));
        (allows(overflow.x, overflow.y), allows(overflow.y, overflow.x))
    }

    /// The axes on which this container permits user scrolling.
    pub(crate) fn user_scroll(self) -> (bool, bool) {
        match self.input {
            ScrollInput::Ordinary(axes) | ScrollInput::Windowed(axes, _) => axes,
        }
    }

    pub(crate) fn built_y(self) -> Option<(i64, i64)> {
        match self.input {
            ScrollInput::Ordinary(_) => None,
            ScrollInput::Windowed(_, band) => Some(band),
        }
    }

    pub(crate) fn with_built_y(mut self, band: Option<(i64, i64)>) -> Self {
        self.input = ScrollInput::new(self.user_scroll(), band);
        self
    }
    /// The fields paint can keep while an offset changes.
    pub(crate) fn same_configuration(self, other: Self) -> bool {
        self == Self {
            offset: self.offset,
            applied: self.applied,
            pos: self.pos,
            interest: self.interest,
            ..other
        }
    }

    pub(crate) fn user_range(self) -> crate::compositor::motion::Range {
        self.program_range().for_user(self.pos, self.user_scroll())
    }

    pub(crate) fn program_range(self) -> crate::compositor::motion::Range {
        crate::compositor::motion::Range {
            start: self.start,
            end: self.end,
        }
    }
}

/// A node whose opacity and transform the compositor moves (ADR-0015):
/// what it samples, from what transform, and what places it (the offset of
/// the space above it, the side its layer opened on).
#[derive(Clone, Debug)]
pub struct Moving {
    /// Time functions sampled to animate this node.
    pub curves: std::sync::Arc<crate::motion::Curves>,
    /// Transform to which the sampled motion is applied.
    pub transform: crate::style::Transform,
    /// Accumulated displacement inherited from the space above the node.
    pub above: (f32, f32),
    pub(crate) opened: Option<crate::placement::Placement>,
}

impl PartialEq for Moving {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.curves, &other.curves)
            && self.transform == other.transform
            && self.above == other.above
            && self.opened == other.opened
    }
}

/// One laid-out node. Its geometry (its boxes, offset, clip and scroll)
/// is layout's to write and read only through a `Sight`.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameNode {
    pub(crate) row_stamp: super::engine::attr::RowStamp,
    pub(crate) span: Option<FrameSpan>,
    pub(crate) acting_text: bool,
    pub(crate) text_marks: Option<Rc<crate::text::PlacedMarks>>,
    /// Who it is across frames (ADR-0026, "Node identity").
    pub id: NodeId,
    /// Its last step in the tree: its key, or its place among its
    /// siblings. Its whole path is derived ([`Frame::path_of`]).
    pub seg: PathSeg,
    /// Optional static name assigned by the application for inspection.
    pub name: Option<&'static str>,
    /// The border box in layout space: `space` moved by `offset`.
    pub(in crate::layout) bounds: Bounds,
    /// The box inside padding and border, where text is laid out.
    pub(in crate::layout) content_box: Bounds,
    /// The border box in the node's paint space (ADR-0016): where its paint
    /// chunk records it, without the scroll offsets and moving translations
    /// above it, which are transforms of the property tree.
    pub(in crate::layout) space: Bounds,
    /// The content box in the paint space.
    pub(in crate::layout) space_content: Bounds,
    /// What takes the paint space to layout space: `bounds` is `space` moved
    /// by it.
    pub(in crate::layout) offset: (f32, f32),
    /// Its translation is moving (a transition or animation): it is in
    /// `offset`, not in `space`.
    pub translating: bool,
    /// The compositor moves its background, which its chunk holds at the
    /// start of its way.
    pub(crate) slides: bool,
    /// The compositor moves its opacity, transform and background (ADR-0015).
    pub moving: Option<Moving>,
    /// The clip within the nearest scroll space, for recording.
    pub(in crate::layout) clip: Option<Bounds>,
    /// The corner radii of that clip (the clipping ancestor's inner corners).
    pub clip_radius: Corners,
    /// Those corners' curve (the clipping ancestor's [`crate::Shape::curve`]).
    pub clip_curve: f32,
    /// The node whose padding box set `clip`: the clip property's owner.
    pub clipper: Option<usize>,
    /// The deferred root that owns this entry, or the main tree.
    pub(crate) layer_root: Option<Slot>,
    /// The nearest scroll ancestor in this layer.
    pub(crate) scroller: Option<Slot>,
    /// The parent within the same layer.
    pub parent: Option<usize>,
    /// Resolved box painting for this frame.
    pub look: Look,
    /// What is painted in the box's content area.
    pub content: Content,
    pub(in crate::layout) scroll: Option<Scroll>,
    /// Where its paint is charged and why it was last written (ADR-0051).
    pub(crate) charged: Charged,
}

/// What a frame node's ops are charged to (ADR-0051 §3.1, §3.2): the
/// component path that made it, and the cause it was last written for in
/// layout. Only a paint which records it spends the charge. Any two are equal, so a
/// frame compares by what it shows alone (a cold frame's included).
#[derive(Clone, Debug, Default)]
pub(crate) struct Charged {
    pub(crate) site: crate::profile::site::Site,
    pub(crate) cause: crate::profile::Cause,
    // Zero until a chunk records. All chunks of that same paint share the cause.
    pub(crate) recorded_in: std::cell::Cell<u64>,
}

impl Charged {
    pub(crate) fn record(&self, paint: u64) -> crate::profile::Cause {
        if self.recorded_in.get() == 0 {
            self.recorded_in.set(paint);
        }
        if self.recorded_in.get() == paint {
            self.cause
        } else {
            crate::profile::Cause::UNKNOWN
        }
    }
}

impl PartialEq for Charged {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

// ADR-0045 keeps sticky state off every non-sticky frame node; FIELD-ATTR
// adds its 16-byte attribution ([`Charged`], ADR-0051 §3.1). Each of its two
// resolved texts has 8 bytes for how an input's line is sized (D529).
#[cfg(target_pointer_width = "64")]
const _: [(); 1784] = [(); std::mem::size_of::<FrameNode>()];

/// A reader allowed a laid-out node's geometry (ADR-0015, "One reader of
/// what was shown"): its boxes, its offset, its clip and its scroll, and
/// the frame's viewport are read only through accessors that take one.
/// Each module that reads them holds its own, which only it can make
/// (a field private to it): layout writes them, paint, the compositor,
/// clip, effects, the overlay, accessibility and the devtools read them,
/// and the input side reads them through `interact::shown` alone, so a
/// dispatch that read the frame laid out where the frame shown was meant
/// does not compile. Code outside the engine (tests, tools) holds
/// [`crate::inspect::Outside`]; `tests/shown_reads.rs` checks the input
/// side names none but its own.
pub trait Sight: sight::Sealed + Copy {}

mod sight {
    /// The modules a [`super::Sight`] may be made in, named here alone.
    pub trait Sealed {}
}

/// Seal each reader's token in.
macro_rules! sights {
    ($($t:ty),* $(,)?) => {
        $(
            impl sight::Sealed for $t {}
            impl Sight for $t {}
        )*
    };
}

sights!(
    crate::paint::Sight,
    crate::access::Sight,
    crate::clip::Sight,
    crate::effects::Sight,
    crate::overlay::Sight,
    crate::devtools::Sight,
    crate::inspect::Sight,
    crate::inspect::Outside,
    crate::interact::shown::Sight,
);

impl FrameNode {
    /// The border box with every ancestor scroll at zero (`Sight`).
    #[must_use]
    pub fn bounds(&self, _: impl Sight) -> Bounds {
        self.bounds
    }

    /// The box inside padding and border (`Sight`).
    #[must_use]
    pub fn content_box(&self, _: impl Sight) -> Bounds {
        self.content_box
    }

    /// The border box in the node's paint space (`Sight`).
    #[must_use]
    pub fn space(&self, _: impl Sight) -> Bounds {
        self.space
    }

    /// The content box in the paint space (`Sight`).
    #[must_use]
    pub fn space_content(&self, _: impl Sight) -> Bounds {
        self.space_content
    }

    /// What takes the paint space to layout space (`Sight`).
    #[must_use]
    pub fn offset(&self, _: impl Sight) -> (f32, f32) {
        self.offset
    }

    /// What it may paint into, when an ancestor clips (`Sight`).
    #[must_use]
    pub fn clip(&self, _: impl Sight) -> Option<Bounds> {
        self.clip
    }

    /// Its scroll, as a scroll container (`Sight`).
    #[must_use]
    pub fn scroll(&self, _: impl Sight) -> Option<Scroll> {
        self.scroll
    }

    /// A test's stale or forced clip.
    #[cfg(test)]
    pub(crate) fn set_clip(&mut self, clip: Option<Bounds>) {
        self.clip = clip;
    }

    /// A test's content box moved by `dx` behind layout's back (in the
    /// window and in its paint space).
    #[cfg(test)]
    pub(crate) fn move_content(&mut self, dx: f32) {
        self.content_box.x += dx;
        self.space_content.x += dx;
    }

    /// The node in its paint space with `look`, as its chunk records it:
    /// at its space's place, unclipped and unscrolled (those are the
    /// chunk's state), unmoved, with no content and no parent.
    pub(crate) fn in_space(&self, look: Look) -> Self {
        Self {
            span: self.span.clone(),
            charged: self.charged.clone(),
            row_stamp: self.row_stamp,
            acting_text: self.acting_text,
            text_marks: self.text_marks.clone(),
            id: self.id,
            seg: self.seg,
            name: self.name,
            bounds: self.space,
            content_box: self.space_content,
            space: self.space,
            space_content: self.space_content,
            offset: (0.0, 0.0),
            translating: false,
            slides: self.slides,
            moving: None,
            clip: None,
            clip_radius: Corners::default(),
            clip_curve: crate::shape::ROUND,
            clipper: None,
            layer_root: self.layer_root,
            scroller: None,
            parent: None,
            look,
            content: Content::None,
            scroll: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FrameSpan {
    pub(crate) range: std::ops::Range<usize>,
    pub(crate) mark: Option<crate::MarkKey>,
    /// Line boxes relative to the union's top-left corner.
    pub(crate) fragments: std::sync::Arc<[Bounds]>,
}

/// The [`crate::Div::pointer_focus_scope`] nodes at or above a node, nearest
/// first, to the root (D332): empty outside every scope. Closed under
/// ancestry, so a scope is among the ones a node is inside exactly when it
/// is in this list. Shared, not copied: a node takes its parent's list as
/// it is, and only a scope node makes a new one. No depth is capped, since
/// a cap would change a value without saying so.
#[derive(Clone, Default)]
pub(crate) struct ScopeChain(Option<Rc<[NodeId]>>);

impl ScopeChain {
    fn ids(&self) -> &[NodeId] {
        self.0.as_deref().unwrap_or_default()
    }

    /// The nearest scope, none outside every scope.
    pub(crate) fn nearest(&self) -> Option<NodeId> {
        self.ids().first().copied()
    }

    /// Whether `scope` is one of them.
    pub(crate) fn contains(&self, scope: NodeId) -> bool {
        self.ids().contains(&scope)
    }

    /// Whether a node with this chain is open to a user whose own chain is
    /// `user`: it is outside every scope, or its nearest scope is one the
    /// user is inside (never one nested below the user's).
    pub(crate) fn open_to(&self, user: &Self) -> bool {
        self.nearest().is_none_or(|scope| user.contains(scope))
    }

    /// The chain of scope node `id` inside `outer`. `old`, this node's
    /// last chain, is taken again when it is this one, so a patch that
    /// changes nothing allocates nothing.
    pub(crate) fn entered(outer: &Self, id: NodeId, old: &Self) -> Self {
        if old.ids().split_first() == Some((&id, outer.ids())) {
            return old.clone();
        }
        Self(Some(std::iter::once(id).chain(outer.ids().iter().copied()).collect()))
    }
}

impl PartialEq for ScopeChain {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b) || a == b,
            (None, None) => true,
            _ => false,
        }
    }
}

/// What a node does, kept beside [`FrameNode`] because closures cannot be compared.
#[derive(Clone, Default)]
pub struct Behaviour {
    pub(crate) handlers: Handlers,
    pub(crate) focus: Option<FocusHandle>,
    /// The keyboard scopes the node is inside: what a pointer press must
    /// enter, and Tab and requests may leave.
    pub(crate) keyboard_scope: ScopeChain,
    /// It or an ancestor (or the anchor of its deferred subtree) is
    /// disabled ([`crate::Div::disabled`]), as `inert` is inherited and as
    /// a disabled `<fieldset>` disables what it holds: no focus, keys or
    /// activation, read as disabled; its own handlers do not run.
    pub(crate) disabled: bool,
    pub(crate) pass_through: bool,
    /// Its own mark ([`crate::Div::window_drag`]), not inherited: paint
    /// resolves what a press on it does to the window
    /// ([`crate::compositor::Hit::window`]).
    pub(crate) window_drag: bool,
    /// Its own mark ([`crate::Div::passes_secondary`]): a secondary click
    /// passes its handler by.
    pub(crate) passes_secondary: bool,
    /// Its own mark ([`crate::Div::takes_secondary_first`]): its handler
    /// runs before those of the nodes in it.
    pub(crate) secondary_first: bool,
    pub(crate) cursor: Option<Cursor>,
    pub(crate) field: Option<TextField>,
    /// The spans of a paragraph that act on the pointer (links).
    pub(crate) spans: Vec<SpanTarget>,
    /// Holds this scroll container's offset.
    pub(crate) scroll: Option<ScrollHandle>,
    /// What the render built its children from, for the handle's hook.
    pub(crate) scroll_built: Option<Rc<dyn std::any::Any>>,
    pub(crate) semantics: Semantics,
    /// Where hit testing and focus write what they do to the node.
    pub(crate) interaction: Option<crate::interact::NodeFlags>,
    /// It or an ancestor (or the anchor of its deferred subtree) is inert
    /// ([`crate::Div::inert`]): no hit (`pass_through`), no focus, no layer,
    /// no screen reader.
    pub(crate) inert: bool,
    /// Whether it is a Tab stop while it does not hold focus
    /// ([`crate::Div::tab_stop`]), read when Tab looks.
    pub(crate) tab_stop: crate::element::TabStop,
    /// Tab visits its children last first
    /// ([`crate::Div::tab_children_reversed`]).
    pub(crate) tab_reversed: bool,
    /// The area its text is selected in, and with which group
    /// ([`crate::Div::selection_area`]).
    pub(crate) selects: Option<Rc<crate::selection::InArea>>,
    /// The columns it takes as a cell of a row
    /// ([`crate::Div::selection_cells`]): none out of the row's flow.
    pub(crate) columns: u16,
}

/// A text range with its own cursor.
#[derive(Clone)]
pub(crate) struct SpanTarget {
    pub(crate) range: std::ops::Range<usize>,
    pub(crate) cursor: Cursor,
    /// Where its text lies in the window, one box per line it takes.
    pub(crate) boxes: Vec<Bounds>,
}

impl Behaviour {
    /// Whether a click may run on it or pass through it to its ancestors:
    /// not when it is disabled or unavailable ([`crate::Div::unavailable`]).
    pub(crate) fn takes_clicks(&self) -> bool {
        !self.disabled && !self.semantics.unavailable
    }
}

gui_api! {
    internal
    /// A layer: its root node and the box it was placed against.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Layer {
        /// Index of the layer's root in the frame node table.
        pub root: usize,
        /// The node it was declared in (its anchor): what its root's derived
        /// path ([`Frame::path_of`]) and "is below" ([`Frame::up`]) continue
        /// from.
        pub owner: Option<usize>,
        /// Window-space rectangle used to position the layer, if anchored.
        pub anchor: Option<Bounds>,
        /// The live invoker whose subtree its Tab stops follow
        /// ([`crate::Deferred::tab_after`]).
        pub tab_after: Option<crate::NodeRef>,
        /// The resolved span invoker when there is no explicit Tab target.
        pub(crate) tab_span: Option<NodeId>,
    }
}

/// A whole laid-out frame, in paint order: the main tree depth-first, then
/// each layer. Kept across passes by the layout tree, which writes in place
/// the nodes that changed and says which in `Frame::changes` (ADR-0013).
#[derive(Clone, Default)]
pub struct Frame {
    pub(super) refs: FrameRefs,
    pub(super) by_id: crate::hash::Map<NodeId, usize>,
    /// Generational entries and their independent paint-order links.
    slots: SlotTree<Option<FrameNode>>,
    sticky: crate::hash::Map<Slot, StickyLayout>,
    sticky_by_scroller: crate::hash::Map<Slot, crate::hash::Set<Slot>>,
    publication_order: RefCell<PublicationOrder>,
    pub(crate) row_roles: crate::hash::Map<NodeId, crate::access::RowRole>,
    pub(crate) row_faults: crate::hash::Map<NodeId, crate::access::RowFault>,
    /// Shared with the layout tree, which keeps each node's.
    pub(crate) behaviour: Vec<Option<Rc<Behaviour>>>,
    /// Layers presented above the main tree in stacking order.
    pub layers: Vec<Layer>,
    layer_numbers: crate::hash::Map<Slot, usize>,
    pub(in crate::layout) viewport: Bounds,
    /// The device pixels to the logical one it was laid out at
    /// ([`crate::layout::UiState::scale`]; zero when not known, logical pixels taken
    /// for device ones): hit testing keeps a device pixel of a clip as
    /// paint does.
    pub scale: f32,
    /// What changed since each reader last looked.
    order_epoch: u64,
    pub(crate) slot_changes: SlotChanges,
    /// In-place edits that may change focus publication. Structural edits
    /// use the order epoch and scroll-only edits leave focus intact.
    pub(crate) focus_revision: usize,
    /// The nodes that hold a scroll handle.
    pub(crate) handles: Vec<Slot>,
    /// First subscription in paint order. Rebuilt only with the subscriber order.
    pub(crate) handle_order: crate::hash::Map<crate::ScrollHandle, usize>,
    /// The nodes with window key handlers, in paint order.
    pub(crate) window_keys: Vec<Slot>,
    subscriber_order_dirty: bool,
    layer_policies: Vec<Slot>,
}

#[derive(Clone, Copy, PartialEq)]
struct StickyLayout {
    scroller: Slot,
    insets: crate::style::Sticky,
    margin: crate::style::Edges<f32>,
}

/// The order shared by readers that run at different times in publication.
/// Only addresses are kept here. The slot tree still owns every node.
#[derive(Clone, Default)]
struct PublicationOrder {
    valid: bool,
    log_end: usize,
    slots: Vec<Slot>,
    policies: Vec<Slot>,
    scrollers: Vec<Slot>,
    blinkers: Vec<Slot>,
}

/// Live slots for each attached name, kept in paint order. The common
/// single-carrier case fits inline. Report duplicates after publication.
#[derive(Clone, Default)]
pub(super) struct FrameRefs {
    carriers: crate::hash::Map<crate::NodeRef, smallvec::SmallVec<[Slot; 1]>>,
    duplicates: crate::hash::Set<crate::NodeRef>,
    reported: crate::hash::Set<crate::NodeRef>,
    order_dirty: bool,
}

impl FrameRefs {
    pub(super) fn detach(&mut self, name: crate::NodeRef, slot: Slot) {
        if let Some(v) = self.carriers.get_mut(&name) {
            if let Some(i) = v.iter().position(|&i| i == slot) {
                v.remove(i);
            }
            if v.len() < 2 {
                self.duplicates.remove(&name);
            }
            if v.is_empty() {
                self.carriers.remove(&name);
            }
        }
    }

    pub(super) fn attach(&mut self, name: crate::NodeRef, slot: Slot) {
        let v = self.carriers.entry(name).or_default();
        if !v.contains(&slot) {
            v.push(slot);
            if v.len() == 2 {
                self.duplicates.insert(name);
            }
            self.order_dirty |= v.len() >= 2;
        }
    }

    fn new_duplicates(&mut self) -> Vec<crate::NodeRef> {
        self.reported.retain(|r| self.duplicates.contains(r));
        let new: Vec<_> = self.duplicates.difference(&self.reported).copied().collect();
        self.reported.extend(new.iter().copied());
        new
    }
}

#[cfg(test)]
#[test]
fn duplicate_ref_is_reported_once_across_frames_and_rebuilds() {
    let name = crate::NodeRef::new();
    let mut refs = FrameRefs::default();
    let mut reports = Vec::new();
    let mut slots = super::identity::SlotTable::default();
    let first = slots.insert(()).expect("first slot");
    let second = slots.insert(()).expect("second slot");
    for _ in 0..3 {
        refs.attach(name, second);
        refs.attach(name, first);
        reports.extend(refs.new_duplicates());
        refs.detach(name, second);
        refs.detach(name, first);
    }
    assert_eq!(reports, [name]);
}

struct FrameEntries<'a> {
    slots: slot_tree::SlotWalk<'a, Option<FrameNode>>,
}

impl<'a> Iterator for FrameEntries<'a> {
    type Item = (usize, &'a FrameNode);

    fn next(&mut self) -> Option<Self::Item> {
        let (slot, node) = self.slots.next()?;
        Some((slot.index(), node.as_ref()?))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.slots.size_hint()
    }
}

impl DoubleEndedIterator for FrameEntries<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        let (slot, node) = self.slots.next_back()?;
        Some((slot.index(), node.as_ref()?))
    }
}

impl ExactSizeIterator for FrameEntries<'_> {}

impl Frame {
    pub(crate) fn with_current<R>(self: &Rc<Self>, work: impl FnOnce() -> R) -> R {
        struct Restore(Option<Rc<Frame>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                CURRENT_FRAME.set(self.0.take());
            }
        }
        let _restore = Restore(CURRENT_FRAME.with(|current| current.replace(Some(Rc::clone(self)))));
        work()
    }

    /// Map layout geometry through the scrollers committed with this frame.
    pub(crate) fn to_window(&self, slot: Slot, rect: Bounds) -> Bounds {
        let Some(node) = self.slots.get(slot).and_then(Option::as_ref) else {
            return rect;
        };
        let mut ancestor = node.scroller;
        let mut sum = crate::scene_types::ScrollSum::default();
        while let Some(node) = ancestor.and_then(|slot| self.slots.get(slot)).and_then(Option::as_ref) {
            if let Some(scroll) = node.scroll {
                sum = sum.then(scroll.applied, self.scale);
            }
            ancestor = node.scroller;
        }
        if !self.sticky.is_empty() {
            for ancestor in self.ancestors(slot.index()).filter_map(|i| self.address(i)) {
                if let Some(shift) = self.sticky_shift(ancestor) {
                    sum = sum.then(shift, self.scale);
                }
            }
        }
        let (x, y) = sum.logical(self.scale);
        rect.translated(x, y)
    }

    pub(super) fn set_sticky(
        &mut self,
        slot: Slot,
        scroller: Option<Slot>,
        insets: crate::style::Sticky,
        margin: crate::style::Edges<f32>,
    ) -> bool {
        let next = scroller
            .filter(|_| insets != crate::style::Sticky::default())
            .map(|scroller| StickyLayout {
                scroller,
                insets,
                margin,
            });
        if self.sticky.get(&slot).copied() == next {
            return false;
        }
        if let Some(StickyLayout { scroller: old, .. }) = self.sticky.remove(&slot)
            && let Some(slots) = self.sticky_by_scroller.get_mut(&old)
        {
            slots.remove(&slot);
            if slots.is_empty() {
                self.sticky_by_scroller.remove(&old);
            }
        }
        if let Some(next) = next {
            self.sticky.insert(slot, next);
            self.sticky_by_scroller.entry(next.scroller).or_default().insert(slot);
        }
        true
    }

    pub(crate) fn is_sticky(&self, i: usize) -> bool {
        !self.sticky.is_empty() && self.address(i).is_some_and(|slot| self.sticky.contains_key(&slot))
    }

    pub(crate) fn below_sticky(&self, id: NodeId) -> bool {
        !self.sticky.is_empty()
            && self
                .index_of(id)
                .is_some_and(|i| self.ancestors(i).any(|ancestor| self.is_sticky(ancestor)))
    }

    pub(crate) fn sticky_slots(&self) -> impl Iterator<Item = Slot> + '_ {
        self.sticky.keys().copied()
    }

    pub(crate) fn sticky_under(&self, scroller: Slot) -> impl Iterator<Item = Slot> + '_ {
        self.sticky_by_scroller.get(&scroller).into_iter().flatten().copied()
    }

    pub(crate) fn sticky_constraint(
        &self,
        slot: Slot,
    ) -> Option<(Slot, Option<Slot>, crate::compositor::sticky::Constraint)> {
        let &StickyLayout {
            scroller,
            insets,
            margin,
        } = self.sticky.get(&slot)?;
        let node = self.node(self.at_address(slot)?)?;
        let port_node = self.node(self.at_address(scroller)?)?;
        let scroll = port_node.scroll?;
        let parent = self.node(node.parent?)?;
        let port = port_node.content_box;
        let cage = if node.parent == Some(scroller.index()) {
            let inline = if port_node.look.text.direction == crate::style::Direction::Rtl {
                -1.0
            } else {
                1.0
            };
            let (first_x, first_y) = crate::compositor::motion::px2(scroll.start);
            let (last_x, last_y) = crate::compositor::motion::px2(scroll.end);
            port.union(&port.translated(first_x * inline, first_y))
                .union(&port.translated(last_x * inline, last_y))
        } else {
            parent.content_box
        };
        let relative = |b: Bounds| b.translated(-port.x, -port.y);
        let ancestor = self
            .ancestors(slot.index())
            .skip(1)
            .take_while(|&i| i != scroller.index())
            .filter_map(|i| self.address(i))
            .find(|a| self.sticky.get(a).is_some_and(|entry| entry.scroller == scroller));
        Some((
            scroller,
            ancestor,
            crate::compositor::sticky::Constraint {
                bounds: relative(node.bounds),
                cage: relative(cage.inset(margin.top, margin.right, margin.bottom, margin.left)),
                port: relative(port),
                insets,
            }
            .resolve_insets(parent.look.text.direction == crate::style::Direction::Rtl),
        ))
    }

    /// Independent constraint construction for the cold compositor and scenario referee.
    #[cfg(debug_assertions)]
    pub(crate) fn sticky_reference(&self, slot: Slot) -> Option<(Option<Slot>, crate::compositor::sticky::Constraint)> {
        let sticky = self.sticky.get(&slot)?;
        let index = self.at_address(slot)?;
        let node = self.node(index)?;
        let parent = self.node(node.parent?)?;
        let scroller = self
            .ancestors(index)
            .skip(1)
            .find(|&i| self.node(i).is_some_and(|n| n.scroll.is_some()))?;
        let viewport = self.node(scroller)?;
        let scroll = viewport.scroll?;
        let content = viewport.content_box;
        let rtl = viewport.look.text.direction == crate::style::Direction::Rtl;
        let margin = sticky.margin;
        let inset = |first: Option<f32>, last: Option<f32>, room: f32, reversed: bool| {
            let first = first.filter(|v| v.is_finite());
            let last = last.filter(|v| v.is_finite());
            match (first, last) {
                (Some(a), Some(b)) if reversed => (Some(a.min(room - b)), Some(b)),
                (Some(a), Some(b)) => (Some(a), Some(b.min(room - a))),
                _ => (first, last),
            }
        };
        let (left, right) = inset(
            sticky.insets.left,
            sticky.insets.right,
            content.width - node.bounds.width,
            parent.look.text.direction == crate::style::Direction::Rtl,
        );
        let (top, bottom) = inset(
            sticky.insets.top,
            sticky.insets.bottom,
            content.height - node.bounds.height,
            false,
        );
        let (mut x0, mut x1, mut y0, mut y1) = (
            parent.content_box.x - content.x,
            parent.content_box.right() - content.x,
            parent.content_box.y - content.y,
            parent.content_box.bottom() - content.y,
        );
        if node.parent == Some(scroller) {
            use crate::compositor::motion::px;
            let (left, right) = if rtl {
                (-px(scroll.end.0), -px(scroll.start.0))
            } else {
                (px(scroll.start.0), px(scroll.end.0))
            };
            x0 += left.min(0.0);
            x1 += right.max(0.0);
            y0 += px(scroll.start.1).min(0.0);
            y1 += px(scroll.end.1).max(0.0);
        }
        let ancestor = self
            .ancestors(index)
            .skip(1)
            .take_while(|&i| i != scroller)
            .filter_map(|i| self.address(i))
            .find(|slot| self.sticky.contains_key(slot));
        Some((
            ancestor,
            crate::compositor::sticky::Constraint {
                bounds: Bounds {
                    x: node.bounds.x - content.x,
                    y: node.bounds.y - content.y,
                    ..node.bounds
                },
                port: Bounds {
                    x: 0.0,
                    y: 0.0,
                    width: content.width,
                    height: content.height,
                },
                cage: Bounds {
                    x: x0 + margin.left,
                    y: y0 + margin.top,
                    width: (x1 - x0 - margin.left - margin.right).max(0.0),
                    height: (y1 - y0 - margin.top - margin.bottom).max(0.0),
                },
                insets: crate::style::Sticky {
                    top,
                    right,
                    bottom,
                    left,
                },
            },
        ))
    }

    pub(crate) fn sticky_shift(&self, slot: Slot) -> Option<(f32, f32)> {
        self.sticky_applied(slot).map(|(own, _)| own)
    }

    fn sticky_applied(&self, slot: Slot) -> Option<((f32, f32), (f32, f32))> {
        let (scroller, ancestor, constraint) = self.sticky_constraint(slot)?;
        let applied = self.node(self.at_address(scroller)?)?.scroll?.applied;
        let above = ancestor
            .and_then(|a| self.sticky_applied(a))
            .map_or((0.0, 0.0), |(_, total)| total);
        let own = constraint.displacement(applied, above, self.scale);
        Some((own, (above.0 + own.0, above.1 + own.1)))
    }

    pub(crate) fn window_rect(&self, index: usize, rect: Bounds) -> Bounds {
        self.address(index).map_or(rect, |slot| self.to_window(slot, rect))
    }

    /// The rectangular clipping envelope for window-space inspection.
    pub(crate) fn window_clip(&self, node: &FrameNode) -> Option<Bounds> {
        std::iter::successors(node.clipper, |&i| self.node(i)?.clipper)
            .filter_map(|i| Some(self.window_rect(i, crate::clip::clip_box(self.node(i)?))))
            .reduce(|a, b| a.intersect(&b))
    }

    /// What the scrollers around `node` may bring into view, in the content
    /// space of the nearest. Only those `same_space` takes count, from the
    /// nearest out: past a scale or turn a band measures another space.
    pub(crate) fn interest_of(&self, node: &FrameNode, same_space: impl Fn(Slot) -> bool) -> Option<Bounds> {
        let scroller = self.slots.get(node.scroller.filter(|&s| same_space(s))?)?.as_ref()?;
        let scroll = scroller.scroll?;
        let mut band = scroll.interest;
        let (mut x, mut y) = scroll.applied;
        let travel = |scroller: &FrameNode, scroll: Scroll| {
            let port = crate::clip::clip_box(scroller);
            (scroll.interest.width - port.width)
                .max(scroll.interest.height - port.height)
                .max(0.0)
        };
        let mut reach = travel(scroller, scroll);
        let mut ancestor = scroller.scroller;
        while let Some(parent) = ancestor
            .filter(|&slot| same_space(slot))
            .and_then(|slot| self.slots.get(slot))
            .and_then(Option::as_ref)
        {
            if let Some(scroll) = parent.scroll {
                // A committed offset may be at either edge of its band.
                // Reserve the whole travel between both edges for each inner scroll.
                band = band.intersect(&scroll.interest.outset(reach).translated(-x, -y));
                reach += travel(parent, scroll);
                x += scroll.applied.0;
                y += scroll.applied.1;
            }
            ancestor = parent.scroller;
        }
        Some(band)
    }
    pub(super) fn reserve_cold(&mut self, nodes: usize) {
        self.slots.reserve(nodes);
        self.publication_order.get_mut().slots.reserve(nodes);
        self.by_id.reserve(nodes);
        self.behaviour.reserve(nodes);
        self.slot_changes.trim(nodes);
    }
    pub(crate) fn len(&self) -> usize {
        self.slots.walk().len()
    }

    pub(crate) fn capacity_used(&self) -> usize {
        self.slots.capacity_used()
    }

    pub(crate) fn slot_bytes(&self) -> u64 {
        let order = self.publication_order.borrow();
        let ordered_slots = [&order.slots, &order.policies, &order.scrollers, &order.blinkers]
            .into_iter()
            .map(|slots| crate::inspect::bytes_of::<Slot>(slots.capacity()))
            .fold(0, u64::saturating_add);
        u64::try_from(self.slots.held_bytes())
            .unwrap_or(u64::MAX)
            .saturating_add(ordered_slots)
            .saturating_add(crate::inspect::bytes_of::<Option<Rc<Behaviour>>>(
                self.behaviour.capacity(),
            ))
    }

    pub(crate) fn first_root(&self) -> Option<usize> {
        self.slots.first_child(None).map(Slot::index)
    }

    pub(crate) fn layer_number(&self, node: &FrameNode) -> usize {
        node.layer_root
            .and_then(|root| self.layer_numbers.get(&root).copied())
            .unwrap_or(0)
    }

    /// The layer ordinal of the live entry at this address. Zero is the page.
    #[must_use]
    pub fn layer_of(&self, address: usize) -> Option<usize> {
        self.node(address).map(|node| self.layer_number(node))
    }

    pub(super) fn number_layer(&mut self, index: usize, number: usize) {
        if let Some(root) = self.address(index) {
            self.layer_numbers.insert(root, number);
        }
    }

    pub(crate) fn layer_identity(&self, i: usize) -> u64 {
        self.node(i)
            .and_then(|n| n.layer_root)
            .and_then(|root| self.at_address(root))
            .and_then(|i| self.node(i))
            .map_or(0, |root| root.id.published())
    }

    pub(super) fn first_child_of(&self, i: usize) -> Option<usize> {
        self.at_address(self.slots.first_child(Some(self.address(i)?))?)
    }

    pub(super) fn follows(&self, slot: Slot, parent: Slot, previous: Option<Slot>) -> bool {
        self.slots.follows(slot, parent, previous)
    }

    pub(crate) fn next_of(&self, i: usize) -> Option<usize> {
        self.at_address(self.slots.next(self.address(i)?)?)
    }

    pub(crate) fn previous_sibling_of(&self, i: usize) -> Option<usize> {
        self.at_address(self.slots.previous_sibling(self.address(i)?)?)
    }

    pub(crate) fn after_subtree_of(&self, i: usize) -> Option<usize> {
        self.at_address(self.slots.after_subtree(self.address(i)?)?)
    }

    pub(crate) fn children(&self, root: usize) -> impl Iterator<Item = (usize, &FrameNode)> {
        let child = self.address(root).and_then(|slot| self.slots.first_child(Some(slot)));
        std::iter::successors(child, |slot| self.slots.next_sibling(*slot))
            .map_while(|slot| {
                let i = self.at_address(slot)?;
                Some((i, self.node(i)?))
            })
            .inspect(count_walk)
    }

    pub(crate) fn subtree(&self, root: usize) -> impl Iterator<Item = (usize, &FrameNode)> {
        let start = self.address(root);
        let end = start.and_then(|slot| self.slots.after_subtree(slot));
        std::iter::successors(start, move |slot| {
            self.slots.next(*slot).filter(|&next| Some(next) != end)
        })
        .map_while(|slot| {
            let i = self.at_address(slot)?;
            Some((i, self.node(i)?))
        })
        .inspect(count_walk)
    }

    pub(crate) fn entries_from(&self, start: usize) -> impl Iterator<Item = (usize, &FrameNode)> {
        std::iter::successors(self.address(start), |slot| self.slots.next(*slot))
            .map_while(|slot| {
                let i = self.at_address(slot)?;
                Some((i, self.node(i)?))
            })
            .inspect(count_walk)
    }

    pub(crate) fn address(&self, index: usize) -> Option<Slot> {
        self.slots.live_slot(index)
    }

    pub(crate) fn at_address(&self, slot: Slot) -> Option<usize> {
        self.slots.get(slot)?.as_ref().map(|_| slot.index())
    }

    pub(super) fn set_address(
        &mut self,
        old: Option<Slot>,
        parent: Option<Slot>,
        previous: Option<Slot>,
    ) -> Result<Slot, SlotExhausted> {
        let previous = previous.filter(|&slot| Some(slot) != old);
        if let Some(slot) = old
            && self.slots.get(slot).is_some()
        {
            let previous_parent = self.slots.parent(slot);
            if self.slots.move_after(slot, parent, previous) {
                self.publication_order.get_mut().valid = false;
                if parent.is_some() && previous_parent.is_none() {
                    self.layer_numbers.remove(&slot);
                }
                self.slot_changes.push(SlotChange::Moved { slot, previous_parent });
                self.refs.order_dirty |= !self.refs.duplicates.is_empty();
                if !self.subscriber_order_dirty {
                    self.subscriber_order_dirty =
                        self.handles.iter().chain(&self.window_keys).any(|&child| {
                            std::iter::successors(Some(child), |&p| self.slots.parent(p)).any(|p| p == slot)
                        });
                }
            }
            Ok(slot)
        } else {
            let slot = self.slots.insert(None, parent, previous)?;
            self.publication_order.get_mut().valid = false;
            self.slot_changes.push(SlotChange::Inserted(slot));
            Ok(slot)
        }
    }

    pub(super) fn retire_address(&mut self, slot: Slot) {
        let parent = self.slots.parent(slot);
        if let Some(Some(node)) = self.slots.remove(slot) {
            self.set_sticky(
                slot,
                None,
                crate::style::Sticky::default(),
                crate::style::Edges::all(0.0),
            );
            self.publication_order.get_mut().valid = false;
            self.layer_numbers.remove(&slot);
            self.by_id.remove(&node.id);
            if let Some(behaviour) = self.behaviour.get_mut(slot.index()).and_then(Option::take) {
                if let Some(name) = behaviour.semantics.node {
                    self.refs.detach(name, slot);
                }
                if behaviour.scroll.is_some() {
                    self.handles.retain(|&i| i != slot);
                    self.subscriber_order_dirty = true;
                }
                if behaviour.handlers.window_key.is_some() {
                    self.window_keys.retain(|&i| i != slot);
                }
                if behaviour.handlers.layer.is_some() {
                    self.layer_policies.retain(|&at| at != slot);
                }
            }
            self.slot_changes.push(SlotChange::Removed {
                slot,
                parent,
                id: node.id,
                before: node.bounds,
                what: Some(crate::inspect::What::of(&node)),
            });
        }
    }

    pub(super) fn insert_node(&mut self, slot: Slot, node: FrameNode, behaviour: Rc<Behaviour>) {
        let index = slot.index();
        let Some(entry) = self.slots.get_mut(slot) else { return };
        self.by_id.insert(node.id, index);
        if let Some(name) = behaviour.semantics.node {
            self.refs.attach(name, slot);
        }
        if behaviour.handlers.window_key.is_some() {
            self.window_keys.push(slot);
            self.subscriber_order_dirty = true;
        }
        if behaviour.scroll.is_some() {
            self.handles.push(slot);
            self.subscriber_order_dirty = true;
        }
        if behaviour.handlers.layer.is_some() {
            self.layer_policies.push(slot);
        }
        *entry = Some(node);
        if self.behaviour.len() <= index {
            self.behaviour.resize_with(index.saturating_add(1), || None);
        }
        if let Some(entry) = self.behaviour.get_mut(index) {
            *entry = Some(behaviour);
        }
    }

    pub(super) fn change_subscriptions(&mut self, slot: Slot, key: Option<bool>, scroll: Option<bool>) {
        for (change, entries) in [(key, &mut self.window_keys), (scroll, &mut self.handles)] {
            if let Some(present) = change {
                entries.retain(|&i| i != slot);
                entries.extend(present.then_some(slot));
                self.subscriber_order_dirty = true;
            }
        }
    }

    pub(super) fn order_subscriptions(&mut self, live: bool) {
        if !std::mem::take(&mut self.subscriber_order_dirty) {
            return;
        }
        if self.handles.len() > 1 || self.window_keys.len() > 1 {
            let mut handles = std::mem::take(&mut self.handles);
            let mut keys = std::mem::take(&mut self.window_keys);
            handles.clear();
            keys.clear();
            for (i, _) in self.published_entries() {
                if let Some((b, slot)) = self.behaviour(i).zip(self.address(i)) {
                    handles.extend(b.scroll.is_some().then_some(slot));
                    keys.extend(b.handlers.window_key.is_some().then_some(slot));
                }
            }
            self.handles = handles;
            self.window_keys = keys;
        }
        // The index owns the route to feedback. A duplicated handle has
        // one subscription until its last slot disappears.
        let mut previous = std::mem::take(&mut self.handle_order);
        let window = crate::focus::window_id();
        for (rank, &slot) in self.handles.iter().enumerate() {
            if let Some(handle) = self
                .at_address(slot)
                .and_then(|i| self.behaviour(i))
                .and_then(|b| b.scroll)
                && let std::collections::hash_map::Entry::Vacant(slot) = self.handle_order.entry(handle)
            {
                slot.insert(rank);
                if live && previous.remove(&handle).is_none() {
                    handle.subscribe(window);
                }
            }
        }
        if live {
            for handle in previous.into_keys() {
                handle.unsubscribe(window);
            }
        }
    }

    pub(super) fn track_layer_policy(&mut self, slot: Slot, present: bool) {
        self.layer_policies.retain(|&old| old != slot);
        self.layer_policies.extend(present.then_some(slot));
    }

    pub(crate) fn has_layer_policies(&self) -> bool {
        !self.layer_policies.is_empty()
    }

    pub(crate) fn modal_regions(&self) -> impl Iterator<Item = (usize, usize)> {
        self.layer_policies.iter().filter_map(|&slot| {
            let i = self.at_address(slot)?;
            let layer = crate::layer::shown_policy(self, i)?;
            layer.is_modal().then_some((i, self.layer_number(self.node(i)?)))
        })
    }

    /// Whether a layer shown in this frame is dismissed by a press outside
    /// it ([`crate::DismissPolicy::pointer_outside`]): then no press moves
    /// the window (WINDOW-DRAG, D464), as the first press outside is that
    /// layer's to close. A branch layer counts as its policy says. O(the
    /// frame's layer policies).
    pub(crate) fn dismissable_open(&self) -> bool {
        self.layer_policies.iter().any(|&slot| {
            self.at_address(slot)
                .and_then(|i| crate::layer::shown_policy(self, i))
                .is_some_and(|layer| layer.policy().pointer_outside)
        })
    }

    pub(crate) fn entry_mut(&mut self, index: usize) -> Option<(&mut FrameNode, &mut Rc<Behaviour>)> {
        let slot = self.address(index)?;
        let node = self.slots.get_mut(slot)?.as_mut()?;
        let behaviour = self.behaviour.get_mut(index)?.as_mut()?;
        Some((node, behaviour))
    }

    pub(super) fn split_entry(&mut self, index: usize) -> Option<(&FrameNode, &mut Rc<Behaviour>)> {
        let slot = self.address(index)?;
        let node = self.slots.get(slot)?.as_ref()?;
        let behaviour = self.behaviour.get_mut(index)?.as_mut()?;
        Some((node, behaviour))
    }

    pub(crate) fn changed(&mut self, change: super::Changed) {
        if let Some(slot) = usize::try_from(change.index).ok().and_then(|index| self.address(index)) {
            let before = self.slot_changes.end();
            self.slot_changes.push(SlotChange::Changed {
                slot,
                before: change.before,
                repainted: change.repainted,
                scroll_only: change.scroll_only,
                interest_changed: change.interest_changed,
            });
            let order = self.publication_order.get_mut();
            if change.scroll_only && order.valid && order.log_end == before {
                order.log_end = self.slot_changes.end();
            }
            if !change.scroll_only {
                self.focus_revision = self.focus_revision.wrapping_add(1);
            }
        }
    }

    pub(super) fn next_publication(&self) -> Self {
        let mut slots = self.slots.clone();
        slots.clear();
        Self {
            slots,
            ..Self::default()
        }
    }

    pub(super) fn order_duplicate_refs(&mut self) {
        if !std::mem::take(&mut self.refs.order_dirty) {
            return;
        }
        let slots = &self.slots;
        for name in &self.refs.duplicates {
            if let Some(indices) = self.refs.carriers.get_mut(name) {
                indices.sort_unstable_by(|&a, &b| match a == b {
                    true => std::cmp::Ordering::Equal,
                    false if slots.before(a, b) => std::cmp::Ordering::Less,
                    false => std::cmp::Ordering::Greater,
                });
            }
        }
    }

    pub(super) fn report_duplicate_refs(&mut self) {
        let mut names = self.refs.new_duplicates();
        names.sort_unstable_by(|a, b| {
            let address = |name| self.ref_index(name).and_then(|i| self.address(i));
            match (address(*a), address(*b)) {
                (Some(a), Some(b)) if a != b => {
                    if self.before(a, b) {
                        std::cmp::Ordering::Less
                    } else {
                        std::cmp::Ordering::Greater
                    }
                }
                _ => std::cmp::Ordering::Equal,
            }
        });
        for name in names {
            eprintln!("gui: multiple live nodes carry {name:?}; using the first in tree order");
        }
    }

    /// Compare two live addresses for diagnostics in O(depth + sibling distance).
    pub(crate) fn before(&self, a: Slot, b: Slot) -> bool {
        self.slots.before(a, b)
    }

    /// The node at a frame-local address.
    pub(crate) fn node(&self, at: usize) -> Option<&FrameNode> {
        self.slots.get(self.address(at)?)?.as_ref()
    }

    /// Visit nodes with their addresses in paint order.
    pub(crate) fn entries(&self) -> impl DoubleEndedIterator<Item = (usize, &FrameNode)> + ExactSizeIterator {
        FrameEntries {
            slots: self.slots.walk(),
        }
        .inspect(count_walk)
    }

    fn prepare_publication(&self, mut visit: impl FnMut(usize, &FrameNode)) -> bool {
        let end = self.slot_changes.end();
        let mut order = self.publication_order.borrow_mut();
        if order.valid && order.log_end == end {
            return false;
        }
        order.slots.clear();
        order.policies.clear();
        order.scrollers.clear();
        order.blinkers.clear();
        order.slots.reserve(self.len().saturating_add(1));
        for (slot, node) in self.slots.walk().inspect(count_walk) {
            let Some(node) = node else { continue };
            let i = slot.index();
            order.slots.push(slot);
            if self.behaviour(i).is_some_and(|b| b.handlers.layer.is_some()) {
                order.policies.push(slot);
            }
            if node.scroll.is_some() {
                order.scrollers.push(slot);
            }
            if matches!(node.content, Content::Input { focused: true, .. }) {
                order.blinkers.push(slot);
            }
            visit(i, node);
        }
        order.log_end = end;
        order.valid = true;
        true
    }

    /// Focus publishes before layout hooks run. Build the shared order
    /// while it reads live entries, so paint can use the same addresses.
    pub(crate) fn visit_publication(&self, mut visit: impl FnMut(usize, &FrameNode)) {
        if !self.prepare_publication(&mut visit) {
            for (i, node) in self.published_entries() {
                visit(i, node);
            }
        }
    }

    fn projected_entries(&self, select: fn(&PublicationOrder) -> &[Slot]) -> impl Iterator<Item = (usize, &FrameNode)> {
        let ready = {
            let order = self.publication_order.borrow();
            order.valid && order.log_end == self.slot_changes.end()
        };
        if !ready {
            self.prepare_publication(|_, _| {});
        }
        let order = Ref::map(self.publication_order.borrow(), select);
        (0..order.len()).filter_map(move |at| {
            let slot = *order.get(at)?;
            Some((slot.index(), self.slots.get(slot)?.as_ref()?))
        })
    }

    pub(crate) fn published_entries(&self) -> impl Iterator<Item = (usize, &FrameNode)> {
        self.projected_entries(|order| &order.slots)
    }

    pub(crate) fn published_policies(&self) -> impl Iterator<Item = (usize, &FrameNode)> {
        self.projected_entries(|order| &order.policies)
    }

    pub(crate) fn published_scrollers(&self) -> impl Iterator<Item = (usize, &FrameNode)> {
        self.projected_entries(|order| &order.scrollers)
    }

    pub(crate) fn published_blinkers(&self) -> impl Iterator<Item = usize> {
        self.projected_entries(|order| &order.blinkers).map(|(i, _)| i)
    }

    /// Visit the frame's nodes in paint order, from the main root through
    /// the layers.
    pub fn walk(&self) -> impl DoubleEndedIterator<Item = &FrameNode> + ExactSizeIterator {
        self.entries().map(|(_, node)| node)
    }

    pub(crate) fn snapshot(&self) -> Vec<FrameNode> {
        let mut at = vec![None; self.capacity_used()];
        let mut nodes = Vec::with_capacity(self.len());
        for (i, node) in self.entries() {
            if let Some(slot) = at.get_mut(i) {
                *slot = Some(nodes.len());
            }
            let mut node = node.clone();
            node.parent = node.parent.and_then(|p| at.get(p).copied().flatten());
            node.clipper = node.clipper.and_then(|p| at.get(p).copied().flatten());
            nodes.push(node);
        }
        nodes
    }

    /// Mounted virtual rows with ambiguous item roles or inconsistent
    /// positions, in ascending node order.
    pub fn row_role_faults(&self) -> impl Iterator<Item = &crate::access::RowFault> {
        let mut faults: Vec<_> = self.row_faults.iter().map(|(&node, fault)| (node, fault)).collect();
        order_row_faults(&mut faults);
        faults.into_iter().map(|(_, fault)| fault)
    }

    pub(crate) fn ref_index(&self, name: crate::NodeRef) -> Option<usize> {
        self.at_address(*self.refs.carriers.get(&name)?.first()?)
    }
    /// The window's box it was laid out in (`Sight`).
    #[must_use]
    pub fn viewport(&self, _: impl Sight) -> Bounds {
        self.viewport
    }

    pub(crate) fn behaviour(&self, i: usize) -> Option<&Behaviour> {
        self.behaviour.get(i)?.as_deref()
    }

    /// Whether node `i` takes the pointer, the one rule the compositor's
    /// hit table and the tools that name what is hit both read: it lets
    /// no pointer through (not `pass_through`, which inert and
    /// `pass_through_all` imply) and is drawn (not `look.invisible`).
    #[must_use]
    pub(crate) fn takes_pointer(&self, i: usize) -> bool {
        self.behaviour(i).is_some_and(|b| !b.pass_through) && self.node(i).is_some_and(|n| !n.look.invisible)
    }

    /// Whether node `i` is shown, the one rule for whether a node can act:
    /// it and every ancestor are rendered (not `invisible`, not an atomic
    /// inline its paragraph's clamp or cut hides; both reach the subtree
    /// as `look.invisible`) and not inert. A node not shown takes no focus,
    /// key, activation or screen reader's action, and is no member of a
    /// list ([`crate::Members`]): it behaves as one not laid out.
    #[must_use]
    pub fn shown(&self, i: usize) -> bool {
        self.node(i)
            .zip(self.behaviour(i))
            .is_some_and(|(n, b)| !n.look.invisible && !b.inert)
    }

    /// Whether node `i` is a member of its lists ([`crate::Members`]):
    /// shown, or hidden by its dormancy alone ([`crate::Div::dormant`]),
    /// which its list's owner walks while it sleeps.
    #[must_use]
    pub fn navigable(&self, i: usize) -> bool {
        self.shown(i)
            || self
                .node(i)
                .zip(self.behaviour(i))
                .is_some_and(|(n, b)| n.look.dormant && !b.inert)
    }

    /// Which build of which frame its node indices are of: the same while
    /// nodes are only written in place, another once they came, went or
    /// moved (in any frame of the thread).
    pub(crate) fn epoch(&self) -> u64 {
        self.order_epoch
    }

    pub(crate) fn changed_order(&mut self) {
        self.order_epoch = super::changes::frame_epoch();
    }

    /// The boxes of the nodes that act on the pointer (a click, press, drag
    /// or hover handler, a cursor of their own, focus, a text field or an
    /// [`Interaction`](crate::Interaction) their look reads), in paint order: where a hover can change what the screen shows.
    #[must_use]
    pub fn pointer_targets(&self) -> Vec<Bounds> {
        self.entries()
            .filter_map(|(i, n)| Some((i, n, self.behaviour(i)?)))
            .filter(|(_, _, b)| {
                let h = &b.handlers;
                !b.disabled
                    && (h.click.is_some()
                        || h.mouse_down.is_some()
                        || h.drag.is_some()
                        || h.hover.is_some()
                        || b.cursor.is_some()
                        || b.focus.is_some()
                        || b.field.is_some()
                        || b.interaction.is_some())
            })
            .map(|(i, n, _)| self.window_rect(i, n.bounds))
            .collect()
    }

    /// Where the first pointer-taking span showing exactly `text` (a link)
    /// lies: the box of its first line.
    #[must_use]
    pub fn span_bounds(&self, text: &str) -> Option<Bounds> {
        self.entries().find_map(|(i, n)| {
            let span = n.span.as_ref()?;
            (self.shown(i) && self.span_text(i) == Some(text))
                .then(|| {
                    span.fragments
                        .first()
                        .map(|b| self.window_rect(i, b.translated(n.bounds.x, n.bounds.y)))
                })
                .flatten()
        })
    }

    pub(crate) fn span_text(&self, i: usize) -> Option<&str> {
        let n = self.node(i)?;
        let content = match &self.node(n.parent?)?.content {
            Content::Text { content, .. } => content,
            Content::Input { edit, .. } => &edit.text,
            _ => return None,
        };
        content.get(n.span.as_ref()?.range.clone())
    }

    /// The node and its ancestors within its layer, innermost first.
    pub fn ancestors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(i), |&n| self.node(n).and_then(|node| node.parent))
    }

    /// Node `i`'s parent; for a layer's root, the node the layer was
    /// declared in (ADR-0026: "is below" is a walk of parent links).
    #[must_use]
    pub fn up(&self, i: usize) -> Option<usize> {
        let n = self.node(i)?;
        n.parent.or_else(|| {
            let number = self.layer_number(n);
            let l = self.layers.get(number.checked_sub(1)?)?;
            // Written before `i`, so a walk up always ends.
            l.owner
                .filter(|&o| l.root == i && self.node(o).is_some_and(|owner| self.layer_number(owner) < number))
        })
    }

    /// The node and every node above it, through the layers it was
    /// declared in, innermost first.
    pub fn above(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(i), |&n| self.up(n))
    }

    /// Whether node `i` is node `of` or below it, through layers.
    #[must_use]
    pub fn is_below(&self, i: usize, of: usize) -> bool {
        self.above(i).any(|n| n == of)
    }

    /// Node `i`'s path, derived from its parent links (ADR-0026: a path is
    /// derived, not stored): what `@PATH` prints and selects.
    #[must_use]
    pub fn path_of(&self, i: usize) -> NodePath {
        let mut segs: Vec<PathSeg> = self.above(i).filter_map(|n| self.node(n).map(|n| n.seg)).collect();
        segs.reverse();
        NodePath::new(segs.into())
    }

    /// The address of the node `id` names in this frame.
    #[must_use]
    pub fn index_of(&self, id: NodeId) -> Option<usize> {
        self.by_id.get(&id).copied()
    }
}

pub(super) fn order_row_faults<T>(faults: &mut [(NodeId, T)]) {
    faults.sort_unstable_by_key(|(node, _)| *node);
}

#[cfg(test)]
#[test]
fn audit_r2_row_diagnostics_follow_node_order() {
    for seed in crate::testing::DRAIN_HASH_SEEDS {
        crate::testing::with_hash_seed(seed, || {
            let mut frame = Frame::default();
            for id in crate::testing::drain_order_keys() {
                let node = NodeId::from_published(u64::from(id) << 32 | 1).expect("a node");
                let fault = if id == 0 { "first" } else { "later" };
                frame.row_faults.insert(
                    node,
                    crate::access::RowFault {
                        list: "fixture",
                        component: fault,
                        site: std::panic::Location::caller(),
                        reason: fault,
                    },
                );
            }
            assert_eq!(frame.row_role_faults().next().map(|f| f.reason), Some("first"));
        });
    }
}
