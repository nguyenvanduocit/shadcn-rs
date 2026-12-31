//! A scroll container whose offset code holds: [`ScrollHandle`] says where the
//! container and its children were laid out and how far it scrolls, moves it,
//! and publishes changes during layout feedback (the DOM's `scrollTop`,
//! `getBoundingClientRect` and `ResizeObserver`
//! in one, as GPUI's `ScrollHandle`). A container without one keeps its offset
//! in the frame's interaction state, moved only by the wheel.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use crate::compositor::NodeKey;
use crate::element::ElementKey;
use crate::engine::{ForkSlab, SlabId};
use crate::focus::WindowId;
use crate::geometry::{Bounds, NodeId};
use crate::profile::{Cause, CauseKind, site::Site, wire};
use crate::style::Edges;

/// Run a component scroll command without subscribing the caller to its
/// implementation reads. Evaluate the caller's arguments before entering.
#[inline]
pub fn command<R>(name: &'static str, run: impl FnOnce() -> R) -> R {
    let _command = crate::reactive::LayoutFeedback::command(name);
    run()
}

/// All three scroll holders publish a changed offset as a scroll at the owning node.
pub(crate) fn offset_changed(site: Site) -> wire::Within {
    wire::caused(CauseKind::Scroll);
    wire::enter(site, Cause::scroll(site))
}

/// A scroll container as last laid out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScrollLayout {
    /// Device pixels per logical pixel at this placement.
    pub(crate) scale: f32,
    /// Which node the container is (ADR-0026).
    pub id: crate::geometry::NodeId,
    /// Where it sits in the tree (until the windowed list, K4c, reads `id`).
    pub path: crate::geometry::NodePath,
    /// The border box with ancestor scroll offsets at zero.
    pub bounds: Bounds,
    /// Insets between the scroll container's border and its content.
    pub padding: Edges<f32>,
    /// The offset shown, within `0..=max` on each axis.
    pub offset: (f32, f32),
    /// The largest offset on each axis.
    pub max: (f32, f32),
    /// The children, in order.
    pub children: Vec<ScrollChild>,
    /// The target exactly ([`crate::compositor::motion`]), before the
    /// owned list's display clamp.
    pub(crate) pos: Exact,
    /// The first logical offset exactly.
    pub(crate) start: Exact,
    /// The largest offset exactly.
    pub(crate) end: Exact,
    /// It was placed where what the reader reads went ([`crate::layout::Reading`]).
    pub(crate) reading_moved: bool,
}

use crate::compositor::motion::{self, Exact};

impl ScrollLayout {
    /// A virtual list may change the origin of its coordinate band on a distant jump.
    fn distance_from_start(&self) -> (u64, u64) {
        (self.pos.0.abs_diff(self.start.0), self.pos.1.abs_diff(self.start.1))
    }
}

/// A child of a scroll container.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ScrollChild {
    /// Stable child key, when the element supplied one.
    pub key: Option<ElementKey>,
    /// Its border box from the container's top-left corner, unscrolled.
    pub bounds: Bounds,
    /// The focused node is it or inside it.
    pub focus_within: bool,
}

/// What the render built the container's children from, as it handed it
/// ([`crate::Div::track_scroll_built`]).
pub(crate) type Built = Rc<dyn std::any::Any>;
type Hook = Rc<dyn Fn(&ScrollLayout, Option<&Built>) -> bool>;
type Reveal = Rc<dyn Fn(ElementKey) -> bool>;
type Take = Rc<dyn Fn(&Built) -> bool>;

#[cfg(test)]
crate::engine::engine_local! {
    [Shared("test instrumentation counts live scroll assignments on this thread")]
    static OFFSET_WRITES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn offset_writes() -> u64 {
    OFFSET_WRITES.get()
}

#[cfg(test)]
pub(crate) fn counted_offset_write() {
    if !crate::engine::forking() {
        OFFSET_WRITES.set(OFFSET_WRITES.get().saturating_add(1));
    }
}
type Wheeled = Rc<dyn Fn()>;

/// A referenced part measured inside a direct child of the scroll container.
#[derive(Clone, Copy)]
pub(crate) struct PartAt {
    pub child: usize,
    pub in_row: f32,
    pub height: f32,
    pub row_top: f32,
    pub row_height: f32,
    pub built_end: f32,
    pub content_start: f32,
    pub viewport: f32,
}

impl PartAt {
    /// The window-local offset and its upper bound for a viewport target.
    pub(crate) fn scroll_at(self, y: f32) -> (f64, f64) {
        let max = (f64::from(self.built_end) - f64::from(self.content_start) - f64::from(self.viewport)).max(0.0);
        let local = (f64::from(self.row_top) + (f64::from(self.in_row) - f64::from(y))).clamp(0.0, max);
        (local, max)
    }
}

/// Logical room from the part's centre to the two content edges.
#[derive(Clone, Copy)]
pub(crate) struct Room {
    pub above: f64,
    pub below: f64,
    pub up: Reach,
    pub down: Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    Enough,
    End,
    Capped,
}

/// A scan's measured room, and how many more rows each unfinished side needs.
pub(crate) struct Fill {
    pub room: Room,
    pub more: (u64, u64),
}

/// The pending request on an owned Over layer.
pub(crate) struct OverOpening {
    pub revision: u64,
    pub width: Option<f32>,
}

/// Interprets a virtual scroller's local coordinates for layer placement.
pub(crate) trait ScrollOwner {
    fn alignment_overlays(&self) -> (Option<crate::NodeRef>, Option<crate::NodeRef>);
    fn overlay_insets(&self, part: PartAt, y: f32, depths: (f32, f32)) -> (f32, f32);
    fn room(&self) -> Option<Room>;
    fn opening(&self) -> Option<OverOpening>;
    fn fill(
        &self,
        part: PartAt,
        needs: (f64, f64),
        available: f64,
        depths: (f32, f32),
        height: &dyn Fn(usize) -> Option<f32>,
        rebuilds: u8,
    ) -> Option<Fill>;
    fn align(&self, part: PartAt, y: f32, room: Room);
    fn extend_alignment_window(&self, part: PartAt, width: f32, more: (u64, u64));
}

/// The two kinds of UI write to a scroll offset (ADR-0032). Every write
/// is an assignment in program order: the last one made wins, and none is
/// refused. The writer says which it makes: where a write comes from (a
/// layout hook, code between layouts) does not tell, since a hook may
/// flush a program's pending `scroll_to` and code between layouts may
/// splice rows under the place shown.
///
/// The compositor's scroll is a displacement the UI takes in before it
/// handles any input that came after it (ADR-0032, I2): what it took is in
/// the offset a write starts from, and what it had not taken yet lands on
/// top of the place written, as Chromium's main thread's scroll offset is
/// a base its compositor's delta rides on (`cc/trees/property_tree.cc`,
/// `PushScrollUpdatesFromMainThread`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    /// The UI chose a new place to show (a program's `scroll_to`, a text
    /// field's caret brought into view): a new generation, which tells the
    /// compositor to stop what it moves by itself there (a fling, a
    /// prediction past the last sample), as Chromium's clobbering commit
    /// does (`commit_state.h`, `scrollers_clobbering_active_value`); its
    /// reach goes. What the reader's own input moved is never dropped.
    Jump,
    /// The UI moved the content under the same place shown (a virtual
    /// list building another window of rows, a clamp, a list held at its
    /// end, the UI's own wheel): the offset changes by what moved, nothing
    /// else, and a gesture and its fling go on (as Chrome's scroll
    /// anchoring adjustments do not stop a fling).
    Rebase,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EndHold {
    Released,
    Persistent,
    /// Inside the follow tolerance. Keep the reader's exact position
    /// until a placement increases the end of this range.
    Near(i64),
    ThroughFrame(u32),
}

pub(crate) const DEFAULT_END_TOLERANCE: f32 = 0.5;

impl EndHold {
    /// D435. Compare the distance on the motion grid, before rounding
    /// either endpoint to a display pixel.
    pub(crate) fn following(pos: i64, end: i64, within: f32) -> Self {
        if motion::px(end.saturating_sub(pos)) <= within {
            if pos == end { Self::Persistent } else { Self::Near(end) }
        } else {
            Self::Released
        }
    }

    fn targets_end(self, end: i64) -> bool {
        match self.current() {
            Self::Released => false,
            Self::Near(previous) => end > previous,
            Self::Persistent | Self::ThroughFrame(_) => true,
        }
    }

    fn current(self) -> Self {
        if let Self::ThroughFrame(frame) = self
            && frame != crate::reactive::frame_number()
        {
            return Self::Released;
        }
        self
    }
}

/// Placement of a requested child within its scroll container.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// Move only far enough to show the child.
    #[default]
    Nearest,
    /// Align the child's leading edge with the padded viewport.
    Start,
    /// Centre the child in the padded viewport.
    Center,
    /// Align the child's trailing edge with the padded viewport.
    End,
}

impl Align {
    fn target(self, layout: &ScrollLayout, child: Bounds) -> Exact {
        let axis = |offset: f32, leading: f32, trailing: f32, size: f32, origin: f32, length: f32| {
            let start = origin - leading;
            let end = origin + length - (size - trailing);
            match self {
                Self::Start => start,
                Self::Center => (start + end) * 0.5,
                Self::End => end,
                // A child covering the viewport is already visible.
                Self::Nearest => offset.clamp(start.min(end), start.max(end)),
            }
        };
        let p = layout.padding;
        let x = axis(
            layout.offset.0,
            p.left,
            p.right,
            layout.bounds.width,
            child.x,
            child.width,
        );
        let y = axis(
            layout.offset.1,
            p.top,
            p.bottom,
            layout.bounds.height,
            child.y,
            child.height,
        );
        motion::Range {
            start: layout.start,
            end: layout.end,
        }
        .clamp(motion::units2((x, y)))
    }
}

#[derive(Clone, Copy)]
struct Outputs {
    layout: crate::Signal<Option<Rc<ScrollLayout>>>,
    offset: crate::Signal<(f32, f32)>,
    wheels: crate::Signal<u64>,
    at_end: crate::Signal<bool>,
}

impl Outputs {
    fn new() -> Self {
        crate::reactive::detached(|| Self {
            layout: crate::Signal::labeled("scroll layout", None),
            offset: crate::Signal::labeled("shown scroll offset", (0.0, 0.0)),
            wheels: crate::Signal::labeled("scroll wheels", 0),
            at_end: crate::Signal::labeled("scroll at end", false),
        })
    }

    fn publish(self, layout: Option<Rc<ScrollLayout>>, wheels: u64, within: f32) {
        crate::batch(|| {
            if let Some(l) = &layout {
                self.offset.set(l.offset);
            }
            self.at_end.set(
                layout
                    .as_ref()
                    .is_some_and(|l| EndHold::following(l.pos.1, l.end.1, within) != EndHold::Released),
            );
            self.layout.set(layout);
            self.wheels.set(wheels);
        });
    }
}

/// Only one command can be outstanding. Edge speculation and reveal
/// correction belong to the request that created them.
#[derive(Clone, Copy)]
enum Pending {
    Offset {
        target: Exact,
        edge: bool,
    },
    Reveal {
        key: ElementKey,
        align: Align,
        target: Option<Exact>,
    },
    End,
}

#[derive(Clone, Copy, Default)]
struct Request {
    generation: u64,
    pending: Option<Pending>,
}

impl State {
    fn target(&self) -> Exact {
        match self.request.pending {
            Some(
                Pending::Offset { target, .. }
                | Pending::Reveal {
                    target: Some(target), ..
                },
            ) => target,
            Some(Pending::End) => (self.pos.0, i64::MAX),
            _ => self.pos,
        }
    }

    fn edge_request(&self) -> bool {
        matches!(self.request.pending, Some(Pending::Offset { edge: true, .. }))
    }
}

/// A scroll handle's state, in [`HANDLES`].
struct State {
    outputs: Outputs,
    request: Request,
    /// Bumped when the offset is set other than by a layout: the layout
    /// that placed the container reads it, so a wheel or `scroll_to`
    /// places that container again and nothing else (ADR-0013).
    moved: crate::Signal<u64>,
    /// Site of the mounted scroller and whether its offset changed before its layout hooks ran.
    site: Site,
    scroll_pending: bool,
    /// Exact position of the last placement, independent of its geometry cache.
    pos: Exact,
    /// Held at its end on each axis ([`ScrollHandle::keep_at`]): each
    /// layout puts it at that layout's end, until it is moved.
    end: (bool, EndHold),
    /// A plain scroller re-arms the vertical hold on reaching its end.
    /// Virtual lists own their policy in data coordinates.
    follow_end: bool,
    within: f32,
    /// The container as last laid out, its children with it: replaced
    /// whole by a layout that differs (in place while live holds it alone),
    /// never written in part, so a check's copy shares it.
    laid: Option<Rc<ScrollLayout>>,
    /// What a list shows at its top, as last placed.
    reading: Rc<crate::layout::Reading>,
    window: WindowId,
    /// The frame subscribes once per handle. It can keep that subscription
    /// through a change of physical mount or the loss of the scroll box.
    subscription: Option<WindowId>,
    attachment: Attachment,
    glide: Option<Exact>,
    /// Geometry or reader intent has not yet been published.
    dirty: bool,
    /// How many times the reader scrolled it (its wheel, the UI's or the
    /// compositor's), never reset: what shows an overlay scrollbar.
    wheels: u64,
    /// What was added to the offset ([`ScrollHandle::add`]: the reader's
    /// scroll) since it was last put or taken ([`ScrollHandle::take_added`]):
    /// a virtual list holding a jump not yet shown lays it on top of the
    /// jump's anchor (ADR-0032 I5), not over it.
    added: Exact,
    owner: Option<Rc<dyn ScrollOwner>>,
    hook: Option<Hook>,
    /// Takes in what the render built the children from, after each layout
    /// pass that laid them out ([`ScrollHandle::on_built`]).
    take: Option<Take>,
    /// Brings the child keyed so into view (a virtual list's row, built or not).
    reveal: Option<Reveal>,
    /// Told each time the reader scrolls it, moved or not
    /// ([`ScrollHandle::on_wheel`]).
    on_wheel: Option<Wheeled>,
    /// How far the compositor may scroll it, at its speed, before the
    /// commit after this frame's shows (ADR-0015): what a virtual list
    /// builds beyond its viewport that way.
    reach: (f32, f32),
    /// ([`ScrollHandle::made_in`]).
    made_in: Option<crate::reactive::OwnerId>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Attachment {
    New,
    Mounted(NodeKey),
    Unmounted,
}

// A logged value (ADR-0034 S7, audited): `&State` changes nothing; every
// callback is called, never replaced, through it.
crate::engine::fork_value_audited!(State);
impl crate::engine::parts_seal::Sealed for State {}
impl crate::engine::Parts for State {
    /// Each callback and the layout on its own box (S9, review r17): two
    /// callbacks whose captures panic as they drop are two faults, never
    /// one unwind into another. Shared ones (live holds them too) are let
    /// go of at once.
    /// Every field is named (the drain lint): one added states how it drops.
    fn parts(self, out: &mut Vec<Box<dyn std::any::Any>>) {
        let Self {
            outputs,
            request,
            moved,
            site,
            scroll_pending,
            pos,
            end,
            follow_end,
            within,
            laid,
            reading,
            window,
            subscription,
            attachment,
            glide,
            dirty,
            wheels,
            added,
            owner,
            hook,
            take,
            reveal,
            on_wheel,
            reach,
            made_in,
        } = self;
        laid.parts(out);
        reading.parts(out);
        owner.parts(out);
        hook.parts(out);
        take.parts(out);
        reveal.parts(out);
        on_wheel.parts(out);
        // Data: nothing to drop.
        let _data = (
            outputs,
            request,
            moved,
            site,
            scroll_pending,
            pos,
            end,
            follow_end,
            within,
            window,
            subscription,
            attachment,
            glide,
            dirty,
            wheels,
            added,
            reach,
            made_in,
        );
    }
}
impl crate::engine::sealed::Sealed for State {}
impl crate::engine::ForkClone for State {
    /// O(1): the last layout and its children are shared (a count bumped),
    /// and so is each callback, by identity (`Rc`: a count bumped, never a
    /// closure copied, so the copy holds no callback live does not); the
    /// rest is `Copy`. Every field is named, so one added states its cost.
    fn fork_clone(&self) -> Self {
        let Self {
            outputs,
            request,
            moved,
            site,
            scroll_pending,
            pos,
            end,
            follow_end,
            within,
            laid,
            reading,
            window,
            subscription,
            attachment,
            glide,
            dirty,
            wheels,
            added,
            owner,
            hook,
            take,
            reveal,
            on_wheel,
            reach,
            made_in,
        } = self;
        Self {
            outputs: *outputs,
            request: *request,
            moved: *moved,
            site: *site,
            scroll_pending: *scroll_pending,
            pos: *pos,
            end: *end,
            follow_end: *follow_end,
            within: *within,
            laid: laid.as_ref().map(Rc::clone),
            reading: Rc::clone(reading),
            window: *window,
            subscription: *subscription,
            attachment: *attachment,
            glide: *glide,
            dirty: *dirty,
            wheels: *wheels,
            added: *added,
            owner: owner.as_ref().map(Rc::clone),
            hook: hook.as_ref().map(Rc::clone),
            take: take.as_ref().map(Rc::clone),
            reveal: reveal.as_ref().map(Rc::clone),
            on_wheel: on_wheel.as_ref().map(Rc::clone),
            reach: *reach,
            made_in: *made_in,
        }
    }
}

crate::engine::engine_local! {
    /// Every scroll handle's state, by its id (ADR-0028, rule 4: a handle
    /// is an id): what a cold layout writes through a handle is the fork's.
    [Fork(log)] static HANDLES: RefCell<ForkSlab<State>> = RefCell::default();
}

/// The pending request for each mount, with the first commit that sent it.
pub(crate) type GlideRequests = BTreeMap<NodeId, (ScrollHandle, Option<u64>)>;

/// Holds one scroll container's offset (see [`crate::Div::track_scroll`]):
/// a `Copy` handle, owned by the scope it is made in (made outside any,
/// it lives until [`Self::dispose`]). Once its owner ended it is inert: it
/// reads as never laid out, and writes nothing.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollHandle(SlabId);

impl Default for ScrollHandle {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for ScrollHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScrollHandle")
            .field("offset", &self.read(|s| motion::px2(s.pos)))
            .finish_non_exhaustive()
    }
}

impl ScrollHandle {
    /// Create an unattached handle for reading and driving scroll state.
    #[must_use]
    pub fn new() -> Self {
        let state = State {
            outputs: Outputs::new(),
            request: Request::default(),
            moved: crate::reactive::detached(|| crate::Signal::labeled("scroll offset", 0)),
            site: wire::site(),
            scroll_pending: false,
            pos: (0, 0),
            end: (false, EndHold::Released),
            follow_end: false,
            within: DEFAULT_END_TOLERANCE,
            laid: None,
            reading: Rc::default(),
            window: crate::focus::window_id(),
            subscription: None,
            attachment: Attachment::New,
            glide: None,
            dirty: false,
            wheels: 0,
            added: (0, 0),
            owner: None,
            hook: None,
            take: None,
            reveal: None,
            on_wheel: None,
            reach: (0.0, 0.0),
            made_in: crate::reactive::field_owner(),
        };
        let me = Self(crate::engine::allocate(&HANDLES, state));
        crate::engine::owned_by_scope(move || me.dispose());
        me
    }

    /// Let its state go now: it is inert from here on.
    pub fn dispose(self) {
        // `try_with`: a holder may drop it as the thread's state is torn
        // down, when the state is gone already.
        if let Ok(Some(s)) = HANDLES.try_with(|h| h.with_mut(|h| h.remove(self.0))) {
            s.outputs.layout.dispose_quietly();
            s.outputs.offset.dispose_quietly();
            s.outputs.wheels.dispose_quietly();
            s.outputs.at_end.dispose_quietly();
            s.moved.dispose_quietly();
        }
    }

    /// Whether its owner has not ended.
    #[must_use]
    pub fn is_alive(self) -> bool {
        HANDLES.with_borrow(|h| h.contains(self.0))
    }

    /// The scope it was made in, which it ends with; `None` outside one.
    pub(crate) fn made_in(self) -> Option<crate::reactive::OwnerId> {
        self.read(|s| s.made_in).flatten()
    }

    /// How many scroll handles this thread holds (tests: what a component
    /// made goes with it).
    #[doc(hidden)]
    #[must_use]
    #[cfg(any(test, feature = "testing"))]
    pub fn live() -> usize {
        HANDLES.with_borrow(|h| h.len())
    }

    /// Clear the geometry cache. Preserve the applied position, pending
    /// command, generation, follow policy and accepted reader steps.
    #[track_caller]
    pub fn reset(&self) {
        let _command = crate::reactive::LayoutFeedback::command("ScrollHandle::reset");
        self.used();
        if self.reject_owned_write("ScrollHandle::reset") {
            return;
        }
        self.write(|s| {
            s.laid = None;
            s.dirty = true;
        });
        self.moved();
    }

    fn read<R>(self, f: impl FnOnce(&State) -> R) -> Option<R> {
        HANDLES.with_borrow(|h| h.read(self.0, f))
    }

    /// Write its state (nothing once it is gone). `f` reaches no handle.
    fn write<R>(self, f: impl FnOnce(&mut State) -> R) -> Option<R> {
        HANDLES.with_borrow(|h| h.write(self.0, f))
    }

    /// Its owner's code uses it: gone, that is a bug, loud in a debug build
    /// ([`crate::engine::check_alive`]). The public scroll requests can
    /// arrive late and disregard an ended target.
    #[track_caller]
    #[inline]
    fn used(self) {
        #[cfg(debug_assertions)]
        crate::engine::check_alive(self.is_alive(), "scroll handle");
    }

    /// The offset published by the most recent feedback step.
    #[must_use]
    #[track_caller]
    pub fn offset(&self) -> (f32, f32) {
        self.used();
        self.read(|s| s.outputs.offset).map(|v| v.get()).unwrap_or_default()
    }

    /// Allow the vertical end to be followed on growth. Enabling this
    /// preserves the reader's position. Use [Self::scroll_to_end] to jump.
    pub fn follow_end(&self, follow: bool) {
        let _command = crate::reactive::LayoutFeedback::command("ScrollHandle::follow_end");
        self.configure_end(Some(follow), None);
    }

    /// Set the logical pixel tolerance for [Self::at_end] and following
    /// growth. The default is 0.5 px, including when follow is disabled.
    pub fn set_end_tolerance(&self, px: f32) {
        let _command = crate::reactive::LayoutFeedback::command("ScrollHandle::set_end_tolerance");
        if !px.is_finite() || px < 0.0 {
            crate::field::fault("invalid-end-tolerance", "ScrollHandle::set_end_tolerance", "scroll");
            return;
        }
        self.configure_end(None, Some(px));
    }

    fn configure_end(&self, follow: Option<bool>, within: Option<f32>) {
        if !self.accepts_scroll_write() || self.reject_owned_write("scroll end policy") {
            return;
        }
        let changed = self.write(|s| {
            let follow = follow.unwrap_or(s.follow_end);
            let within = within.unwrap_or(s.within);
            if s.follow_end == follow && s.within == within {
                return false;
            }
            s.follow_end = follow;
            s.within = within;
            s.dirty = true;
            // D436. A policy change neither issues nor cancels a request.
            // Only the placement before this update can arm a hold.
            s.end.1 = match &s.laid {
                Some(l) if follow && s.request.pending.is_none() => EndHold::following(l.pos.1, l.end.1, within),
                _ => EndHold::Released,
            };
            true
        });
        if changed == Some(true) {
            self.moved();
        }
    }

    /// Jump to the next layout's vertical end, keeping the follow permission.
    pub fn scroll_to_end(&self) {
        let _command = crate::reactive::LayoutFeedback::command("ScrollHandle::scroll_to_end");
        if !self.accepts_scroll_write() || self.reject_owned_write("ScrollHandle::scroll_to_end") {
            return;
        }
        self.write(|s| {
            Self::jumped(s);
            s.request.pending = Some(Pending::End);
            s.end.1 = EndHold::Released;
            s.added = (0, 0);
        });
        self.moved();
    }

    /// Reveal a keyed direct child as soon as it is laid out. A later
    /// jump or reader gesture supersedes the request.
    #[track_caller]
    pub fn reveal_child(&self, key: ElementKey, align: Align) {
        let _command = crate::reactive::LayoutFeedback::command("ScrollHandle::reveal_child");
        self.used();
        if !self.accepts_scroll_write() || self.reject_owned_write("ScrollHandle::reveal_child") {
            return;
        }
        self.write(|s| {
            Self::jumped(s);
            s.end = (false, EndHold::Released);
            s.request.pending = Some(Pending::Reveal {
                key,
                align,
                target: None,
            });
        });
        // Even an unchanged viewport can already have the requested child.
        self.moved();
    }

    /// A request survives missing geometry and a correction pass. Retire
    /// it only when the frame shows the clamped destination (D413).
    fn place_child(&self, layout: &ScrollLayout, key: ElementKey, align: Align) -> bool {
        let Some(child) = layout.children.iter().find(|c| c.key == Some(key)) else {
            return false;
        };
        let target = align.target(layout, child.bounds);
        if target == layout.pos {
            self.write(|s| s.request.pending = None);
            return false;
        }
        self.write(|s| {
            s.request.pending = Some(Pending::Reveal {
                key,
                align,
                target: Some(target),
            });
            s.end = (false, EndHold::Released);
        });
        self.moved();
        true
    }

    /// Run a component command with the live position (including pending
    /// jumps) and the last placement's range and viewport. The position in
    /// the placement itself may already be out of date.
    #[inline]
    pub fn command<R>(&self, name: &'static str, run: impl FnOnce((f32, f32), Option<&ScrollLayout>) -> R) -> R {
        let _command = crate::reactive::LayoutFeedback::command(name);
        let (offset, layout) = self.command_inputs();
        run(offset, layout.as_deref())
    }

    fn command_inputs(&self) -> ((f32, f32), Option<Rc<ScrollLayout>>) {
        self.read(|s| (motion::px2(Self::pos_now(s)), s.laid.clone()))
            .unwrap_or_default()
    }

    /// Scroll to `offset`; the next layout clamps it to what the content
    /// allows. A jump to the settled offset does no work. If the compositor
    /// is moving, a jump to that same offset still stops the motion. Late requests
    /// after the scroller unmounts or its window closes are ignored.
    pub fn scroll_to(&self, offset: (f32, f32)) {
        let _command = crate::reactive::LayoutFeedback::command("ScrollHandle::scroll_to");
        if !self.accepts_scroll_write() || self.reject_owned_write("ScrollHandle::scroll_to") {
            return;
        }
        let pos = motion::units2(offset);
        let settled = self
            .read(|s| {
                let layout = s.laid.as_ref()?;
                let range = motion::Range {
                    start: layout.start,
                    end: layout.end,
                };
                let idle = (s.request.pending.is_none() || s.edge_request())
                    && s.glide.is_none()
                    && s.reach == (0., 0.)
                    && s.end == (false, EndHold::Released);
                let at_target = (s.target() == layout.pos || s.edge_request()) && range.clamp(pos) == layout.pos;
                (idle && at_target).then_some((s.target(), layout.pos, s.window))
            })
            .flatten();
        let Some((requested, shown, window)) = settled else {
            self.put(offset, Move::Jump);
            return;
        };
        if requested != pos {
            // Before placement, an append can still extend the range. A
            // feedback command has already seen this pass's clamp. Retire
            // it at that position even if the next pass grows the range.
            let target = if crate::reactive::LayoutFeedback::active_for(window) {
                shown
            } else {
                pos
            };
            self.write(|s| {
                s.request.pending = (pos != shown).then_some(Pending::Offset { target, edge: true });
            });
            self.mark_feedback();
        }
    }

    /// Glide from the offset currently shown to `offset` on the render
    /// thread. A retarget preserves velocity. Reader scrolling on this
    /// container takes over from the shown position. The scroll range bounds
    /// the target and reduced motion uses [`Self::scroll_to`].
    /// Before the first layout the request jumps. Late requests are ignored.
    pub fn glide_to(&self, offset: (f32, f32)) {
        let _command = crate::reactive::LayoutFeedback::command("ScrollHandle::glide_to");
        if !self.accepts_scroll_write() || self.reject_owned_write("ScrollHandle::glide_to") {
            return;
        }
        let mounted = self.read(|s| s.laid.as_ref().map(|l| (s.window, l.id))).flatten();
        let Some((window, id)) = mounted.filter(|_| !crate::untracked(crate::environment::reduced_motion)) else {
            self.put(offset, Move::Jump);
            return;
        };
        if crate::focus::edit_glide_requests(window, |requests| requests.insert(id, (*self, None))).is_none() {
            return;
        }
        self.write(|s| {
            Self::jumped(s);
            s.end = (false, EndHold::Released);
            s.glide = Some(motion::units2(offset));
        });
        self.moved();
    }

    pub(crate) fn glide_request(self, id: NodeId) -> Option<(u64, Exact)> {
        self.read(|s| {
            (s.attachment == Attachment::Mounted(NodeKey::of(id))).then_some((s.request.generation, s.glide?))
        })
        .flatten()
    }

    fn accepts_scroll_write(&self) -> bool {
        self.read(|s| (s.attachment != Attachment::Unmounted).then_some(s.window))
            .flatten()
            .is_some_and(crate::focus::accepts_scroll_writes)
    }

    pub(crate) fn set_owner(&self, owner: impl ScrollOwner + 'static) {
        let previous = self.write(|s| s.owner.replace(Rc::new(owner)));
        drop(previous);
    }

    pub(crate) fn owner(&self) -> Option<Rc<dyn ScrollOwner>> {
        self.read(|s| s.owner.clone()).flatten()
    }

    fn reject_owned_write(&self, writer: &'static str) -> bool {
        if self.read(|s| s.owner.is_some()) != Some(true) {
            return false;
        }
        eprintln!("gui: {writer} tried to write a scroll offset owned by a virtual list");
        crate::field::fault("scroll-owner-write", writer, "scroll");
        true
    }

    /// The frame stopped carrying this handle at `key`. A handle can
    /// already have been laid out in another mount in the same pass.
    pub(crate) fn unmounted(&self, key: NodeKey) {
        let window = crate::focus::window_id();
        self.write(|s| {
            if s.window == window && s.attachment == Attachment::Mounted(key) {
                s.glide = None;
                s.attachment = Attachment::Unmounted;
                if matches!(s.request.pending, Some(Pending::Reveal { .. })) {
                    s.request.pending = None;
                }
                s.scroll_pending = false;
            }
        });
    }

    /// A UI-routed scroll takes over from the offset already pulled in.
    fn interrupt_glide(&self) {
        if self.read(|s| s.glide.is_some()) == Some(true) {
            self.write(Self::jumped);
            self.moved();
        }
    }

    /// Put it at `offset` (`f32::MAX` on an axis: its end) as `kind` says,
    /// as a virtual list places its window: its offset is the window's, so
    /// an offset equal to the one it has may be another place (two rows
    /// far apart at the same height in their windows), and a
    /// [`Move::Jump`] there is a new generation all the same. Held at its
    /// end already, it stays at the end of whatever layout places it next
    /// (decided by the next layout, not the last one this reads: content
    /// added since has moved the end, and the end it is held at moves
    /// with it); a [`Move::Rebase`] there is no move at all.
    pub(crate) fn keep_at(&self, offset: (f32, f32), kind: Move) {
        let Some((at, end)) = self.read(|s| (s.target(), s.laid.as_ref().map(|l| l.end))) else {
            return;
        };
        // Exactly ([`motion`]): deep in a long list an `f32` of pixels
        // tells no two nearby places apart.
        let held = |want: f32, at: i64, end: Option<i64>| {
            motion::units(want) == at || (want == f32::MAX && end.is_some_and(|e| at >= e))
        };
        if !(held(offset.0, at.0, end.map(|e| e.0)) && held(offset.1, at.1, end.map(|e| e.1))) {
            self.put(offset, kind);
            return;
        }
        // Held: an axis held at its end is placed at each layout's end
        // ([`Self::wanted_for_end`]) until it moves or its owner releases the hold.
        self.write(|s| {
            if kind == Move::Jump {
                Self::jumped(s);
                s.request.pending = Some(Pending::Offset {
                    target: at,
                    edge: false,
                });
            }
            let end_y = if offset.1 != f32::MAX {
                EndHold::Released
            } else if kind == Move::Rebase && matches!(s.end.1.current(), EndHold::ThroughFrame(_)) {
                s.end.1
            } else {
                EndHold::Persistent
            };
            s.end = (offset.0 == f32::MAX, end_y);
        });
        if kind == Move::Jump {
            // The commit carries the new generation.
            self.moved();
        }
    }

    /// Hold the measured vertical end across layouts, or release it at its
    /// exact laid-out position. Neither operation assigns a scroll offset.
    pub(crate) fn hold_end_y(&self, hold: EndHold) {
        let hold = hold.current();
        if self.read(|s| s.end.1 != hold) == Some(true) {
            self.write(|s| s.end.1 = hold);
        }
    }

    /// The one way the UI side writes the offset, as a jump or a rebase
    /// ([`Move`]), an assignment in program order (ADR-0032, I5): a
    /// rebase to where it is writes nothing. A place written in pixels
    /// lands on the grid ([`motion::units`]): a jump to 0.1 px is a whole
    /// number of units, and motion from there is exact. Whether it wrote.
    fn put(&self, offset: (f32, f32), kind: Move) -> bool {
        let pos = motion::units2(offset);
        let wrote = self.write(|s| {
            if s.target() == pos && kind == Move::Rebase {
                return false;
            }
            if kind == Move::Jump {
                Self::jumped(s);
            }
            #[cfg(test)]
            if s.target() != pos {
                counted_offset_write();
            }
            s.request.pending = Some(Pending::Offset {
                target: pos,
                edge: false,
            });
            s.end = (false, EndHold::Released);
            s.added = (0, 0);
            true
        });
        if wrote != Some(true) {
            return false;
        }
        self.moved();
        true
    }

    /// A jump: a new generation, and how far the compositor may scroll it,
    /// measured from where it was, goes.
    fn jumped(s: &mut State) {
        s.request.pending = None;
        s.reach = (0.0, 0.0);
        s.glide = None;
        s.request.generation = s.request.generation.wrapping_add(1);
        s.added = (0, 0);
    }

    /// Start a jump that will be assigned when the new list band is laid out.
    pub(crate) fn retire_motion(&self) {
        self.write(Self::jumped);
        self.moved();
    }

    /// Stop the motion of the presented generation at the held edge. The
    /// list owner still needs the net displacement since it last read it.
    pub(crate) fn stop_at_drawn(&self, pos: Exact, generation: u64) -> bool {
        let stopped = self.write(|s| {
            if s.request.generation != generation {
                return false;
            }
            let from = Self::pos_now(s);
            let added = motion::add2(s.added, motion::sub2(pos, from));
            Self::jumped(s);
            #[cfg(test)]
            if s.target() != pos {
                counted_offset_write();
            }
            s.request.pending = Some(Pending::Offset {
                target: pos,
                edge: false,
            });
            s.end = (false, EndHold::Released);
            s.added = added;
            true
        });
        if stopped == Some(true) {
            self.moved();
            return true;
        }
        false
    }

    /// What the reader's scroll added since the offset was last put or
    /// this was last called, cleared ([`State::added`]).
    pub(crate) fn take_added(&self) -> (f32, f32) {
        if self.read(|s| s.added).is_none_or(|a| a == (0, 0)) {
            return (0.0, 0.0);
        }
        motion::px2(self.write(|s| std::mem::take(&mut s.added)).unwrap_or_default())
    }

    /// Where the UI holds it now, exactly, as a write starts from: its end
    /// when held there (the range last laid out).
    fn pos_now(s: &State) -> Exact {
        let end = s.laid.as_ref().map_or(s.pos, |l| l.end);
        let at = s.target();
        (
            if s.end.0 { end.0 } else { at.0 },
            if s.end.1.targets_end(end.1) { end.1 } else { at.1 },
        )
    }

    /// Move it by `delta` units ([`motion`]), the compositor's scroll the UI
    /// took in (ADR-0032, I2) or its own wheel's: added exactly to where
    /// the UI has it now (what it took before, a jump made since), clamped
    /// to the range last laid out; a container held at its end it moves
    /// off it. Whether it moved.
    pub(crate) fn add(&self, delta: Exact) -> bool {
        if delta == (0, 0) {
            return false;
        }
        let moved = self.write(|s| {
            let range = s.laid.as_ref().map_or(
                motion::Range {
                    start: (0, 0),
                    end: (i64::MAX, i64::MAX),
                },
                |l| motion::Range {
                    start: l.start,
                    end: l.end,
                },
            );
            let from = Self::pos_now(s);
            let to = range.clamp(motion::add2(from, delta));
            // What moved it, clamped first (Opus r9 nit): a push past an
            // edge adds nothing to what a list lays on its anchor.
            s.added = motion::add2(s.added, motion::sub2(to, from));
            if to == s.target() && s.end == (false, EndHold::Released) {
                return false;
            }
            #[cfg(test)]
            if s.target() != to {
                counted_offset_write();
            }
            s.request.pending = Some(Pending::Offset {
                target: to,
                edge: false,
            });
            s.end = (
                false,
                if s.follow_end {
                    EndHold::following(to.1, range.end.1, s.within)
                } else {
                    EndHold::Released
                },
            );
            true
        });
        if moved == Some(true) {
            self.moved();
            return true;
        }
        false
    }

    /// The reader scrolled it (its wheel, the UI's or the compositor's),
    /// whether or not that moved it: a wheel held against its edge shows
    /// its overlay scrollbar as one that moves it does (Chrome's overlay
    /// scrollbars flash on every scroll the container takes). Counted
    /// apart from the offset written, so a wheel that writes nothing still
    /// counts. The private thumb hook runs immediately, and owners
    /// observe the count in the next frame's feedback step.
    fn wheeled(&self, steps: u32) {
        if steps == 0 {
            return;
        }
        let Some(told) = self.write(|s| {
            if matches!(s.request.pending, Some(Pending::Reveal { .. })) {
                s.request.pending = None;
            }
            s.dirty = true;
            s.wheels = s.wheels.wrapping_add(u64::from(steps));
            s.on_wheel.clone()
        }) else {
            return;
        };
        self.mark_feedback();
        crate::component::frame_due();
        if let Some(f) = told {
            let _scroll = self.scroll_scope();
            f();
        }
    }

    /// Run `f` each time the reader scrolls it (its wheel, the UI's or the
    /// compositor's, a finger's pan), moved or held against its edge: what
    /// shows an overlay scrollbar of the owner's own. A wheel against its
    /// edge places nothing again, so this is how the owner hears of it.
    pub(crate) fn on_wheel(&self, f: impl Fn() + 'static) {
        let kept = crate::engine::Kept::new(crate::engine::Site::Wheel);
        let f: Wheeled = Rc::new(move || {
            let _called = kept.call(&f);
        });
        let _was = self.write(|s| s.on_wheel.replace(f));
    }

    pub(crate) fn scroll_scope(&self) -> wire::Within {
        let site = self.read(|s| s.site).unwrap_or_default();
        wire::enter(site, Cause::scroll(site))
    }

    pub(crate) fn subscribe(&self, window: WindowId) {
        if self.write(|s| {
            s.subscription = Some(window);
            s.dirty
        }) == Some(true)
        {
            crate::focus::mark_scroll(window, *self);
        }
    }

    pub(crate) fn unsubscribe(&self, window: WindowId) {
        self.write(|s| {
            if s.subscription == Some(window) {
                s.subscription = None;
            }
        });
    }

    /// A command can arrive outside its subscriber's window turn.
    pub(crate) fn mark_feedback(&self) {
        if let Some(window) = self.read(|s| s.subscription).flatten() {
            crate::focus::mark_scroll(window, *self);
        }
    }

    fn moved(&self) {
        self.mark_feedback();
        if let Some((moved, site)) = self.read(|s| (s.moved, s.site)) {
            let _scroll = wire::enter(site, Cause::scroll(site));
            moved.update(|m| *m = m.wrapping_add(1));
        }
    }

    /// The offset the next layout puts it at, read by that layout: a set
    /// offset places the container again. Exactly ([`motion`]); an axis
    /// held at its end is `i64::MAX`, which the layout clamps to its end.
    #[cfg(test)]
    pub(crate) fn wanted(&self) -> Exact {
        self.wanted_for_end(i64::MIN)
    }

    pub(crate) fn wanted_for_end(&self, vertical_end: i64) -> Exact {
        let Some((moved, at, end)) = self.read(|s| (s.moved, s.target(), s.end)) else {
            return (0, 0);
        };
        moved.with(|_| ());
        (
            if end.0 { i64::MAX } else { at.0 },
            if end.1.targets_end(vertical_end) {
                i64::MAX
            } else {
                at.1
            },
        )
    }

    /// The offset as of now, what was taken in since the last layout
    /// included; none once the handle is gone.
    #[must_use]
    pub(crate) fn now(&self) -> Option<Exact> {
        self.read(Self::pos_now)
    }

    /// How many times the offset was set other than by the compositor's scroll.
    #[must_use]
    pub(crate) fn generation(&self) -> u64 {
        self.read(|s| s.request.generation).unwrap_or(0)
    }

    /// An edge request jumps only if this placement can actually move it.
    pub(crate) fn generation_at(&self, pos: Exact) -> u64 {
        self.read(|s| {
            let jumped = s.edge_request() && s.pos != pos;
            s.request.generation.wrapping_add(u64::from(jumped))
        })
        .unwrap_or(0)
    }

    /// The container as last laid out; `None` before its first layout.
    #[must_use]
    #[track_caller]
    pub fn layout(&self) -> Option<ScrollLayout> {
        self.used();
        self.read(|s| s.outputs.layout)?.with(|l| l.as_deref().cloned())
    }

    /// Whether the last published placement was within the configured
    /// tolerance of the vertical end. False before the first placement.
    #[must_use]
    #[track_caller]
    pub fn at_end(&self) -> bool {
        self.used();
        self.read(|s| s.outputs.at_end).is_some_and(|v| v.get())
    }

    pub(crate) fn accepted_steps(&self) -> u64 {
        self.read(|s| s.wheels).unwrap_or_default()
    }

    /// Accepted reader steps through the last layout, including gestures
    /// clamped at an edge. Programmatic jumps do not advance this counter.
    #[must_use]
    #[track_caller]
    pub fn wheels(&self) -> u64 {
        self.used();
        self.read(|s| s.outputs.wheels).map_or(0, |v| v.get())
    }

    /// Install the virtual list's engine step for its placed children and build plan.
    pub(crate) fn on_layout_built(&self, f: impl Fn(&ScrollLayout, Option<&Built>) -> bool + 'static) {
        let hook: Hook = Rc::new(f);
        let _was = self.write(|s| s.hook.replace(hook));
    }

    /// Run `f` on what the render built the children from
    /// ([`crate::Div::track_scroll_built`]) after every layout pass that laid
    /// them out, the frame's last one too, before the hooks: what the frame
    /// shows is what its owner holds. The same `built` may come again. It
    /// returns whether it put the container elsewhere (the pass lays it out
    /// again at once, so the frame paints its rows where they are).
    pub(crate) fn on_built(&self, f: impl Fn(&Built) -> bool + 'static) {
        let take: Take = Rc::new(f);
        // What it held is dropped once the state is let go.
        let _was = self.write(|s| s.take.replace(take));
    }

    pub(crate) fn take_built(&self, built: Option<&Built>) -> bool {
        let Some((take, pending, site, edge)) =
            self.read(|s| (s.take.clone(), s.scroll_pending, s.site, s.edge_request()))
        else {
            return false;
        };
        if edge {
            // The pass reused this viewport. Its published range is still current.
            self.write(|s| {
                s.request.pending = None;
            });
        }
        let (Some(take), Some(built)) = (take, built) else {
            return false;
        };
        let _scroll = pending.then(|| wire::enter(site, Cause::scroll(site)));
        take(built)
    }

    /// Let `f` bring the child keyed `key` into view when assistive
    /// technology asks for it (`ScrollIntoView`): a container whose children
    /// are not all built (a virtual list) knows where one lies. It returns
    /// whether it scrolled.
    #[track_caller]
    pub fn on_reveal(&self, f: impl Fn(ElementKey) -> bool + 'static) {
        let _command = crate::reactive::LayoutFeedback::command("ScrollHandle::on_reveal");
        self.used();
        // A caller's closure, through the gate: a fork scrolls nothing; its
        // owner, taken now, is asked as it would run (ADR-0036).
        let kept = crate::engine::Kept::new(crate::engine::Site::Reveal);
        let reveal: Reveal = Rc::new(move |key| kept.call(|| f(key)).unwrap_or(false));
        let _was = self.write(|s| s.reveal.replace(reveal));
    }

    /// Bring the child keyed `key` into view through [`Self::on_reveal`];
    /// `None` when the container has no such hook.
    pub(crate) fn reveal(&self, key: ElementKey) -> Option<bool> {
        let f = self.read(|s| s.reveal.clone()).flatten();
        f.map(|f| f(key))
    }

    /// What the list showed at its top when it was last placed.
    pub(crate) fn reading(&self) -> Rc<crate::layout::Reading> {
        self.read(|s| Rc::clone(&s.reading)).unwrap_or_default()
    }

    pub(crate) fn set_reading(&self, reading: crate::layout::Reading) {
        let _was = self.write(|s| std::mem::replace(&mut s.reading, Rc::new(reading)));
    }

    pub(crate) fn laid_out(&self, layout: ScrollLayout) {
        let window = crate::focus::window_id();
        self.write(|s| {
            // Exactly where the layout put it: the clamp of an exact place,
            // never its pixels read back (a list deep down would round).
            let attachment = Attachment::Mounted(NodeKey::of(layout.id));
            let attached = s.window != window || s.attachment != attachment;
            if attached {
                s.glide = None;
            }
            #[cfg(test)]
            if s.target() != layout.pos {
                counted_offset_write();
            }
            let scrolled = s.attachment == attachment
                && s.window == window
                && s.laid
                    .as_ref()
                    .is_some_and(|last| last.distance_from_start() != layout.distance_from_start());
            if s.edge_request() && s.pos != layout.pos {
                Self::jumped(s);
            }
            s.scroll_pending |= scrolled;
            if !matches!(s.request.pending, Some(Pending::Reveal { .. })) {
                s.request.pending = None;
            }
            s.pos = layout.pos;
            s.end.1 = if s.follow_end {
                EndHold::following(layout.pos.1, layout.end.1, s.within)
            } else {
                s.end.1.current()
            };
            s.window = window;
            s.attachment = attachment;
            s.site = wire::site();
            if s.laid.as_deref() == Some(&layout) && !attached {
                return;
            }
            // In place while it is live's alone (no allocation); a new one
            // where a check's copy shares it, which is left as it was.
            match s.laid.as_mut().and_then(Rc::get_mut) {
                Some(laid) => *laid = layout,
                None => s.laid = Some(Rc::new(layout)),
            }
            crate::focus::mark_scroll(window, *self);
            s.dirty = true;
        });
    }

    /// The UI's own wheel scrolled it by `delta`, added to where the UI has
    /// it now as the compositor's scroll taken in is ([`Self::add`]; held
    /// against its edge: counted all the same, nothing written, nothing
    /// placed again): the reader's scroll, not a jump, so what the
    /// compositor moves by itself goes on.
    pub(crate) fn wheel(&self, delta: Exact) -> bool {
        self.interrupt_glide();
        let moved = self.add(delta);
        self.wheeled(1);
        moved
    }

    /// The reader scrolled it by `steps` wheel steps, each told once (the
    /// UI's own wheel against its edge, one; the compositor's, as many as
    /// the UI took in, [`crate::compositor::ScrollDelta::steps`]),
    /// whether or not they moved it: counted, nothing written (a scroll
    /// asked since still lands).
    pub(crate) fn wheeled_by(&self, steps: u32) {
        // Intent alone needs feedback even when placement can be reused.
        self.wheeled(steps);
    }

    /// How far the compositor may scroll it before the commit after this
    /// frame's shows, signed as an offset moves (zero when it is still).
    #[must_use]
    #[track_caller]
    pub(crate) fn reach(&self) -> (f32, f32) {
        self.used();
        self.read(|s| s.reach).unwrap_or((0.0, 0.0))
    }

    pub(crate) fn set_reach(&self, reach: (f32, f32)) {
        if self.write(|s| std::mem::replace(&mut s.reach, reach) != reach) == Some(true) {
            self.mark_feedback();
        }
    }

    /// Publish the plain scroller before advancing its virtual list, if any. All calls
    /// out are made after releasing the slab borrow.
    pub(crate) fn after_layout(&self, built: Option<&Built>) -> bool {
        let Some((hook, laid, pending, site, update, child)) = self.read(|s| {
            (
                s.hook.clone(),
                s.laid.clone(),
                s.scroll_pending,
                s.site,
                s.dirty.then_some((s.outputs, s.wheels, s.within)),
                match s.request.pending {
                    Some(Pending::Reveal { key, align, .. }) => Some((key, align)),
                    _ => None,
                },
            )
        }) else {
            return false;
        };
        if pending || update.is_some() {
            self.write(|s| {
                s.scroll_pending = false;
                s.dirty = false;
            });
        }
        let _scroll = pending.then(|| offset_changed(site));
        let publish = crate::reactive::LayoutFeedback::can_relayout();
        if !publish && child.is_some() {
            self.mark_feedback();
        }
        let corrected = child
            .filter(|_| publish)
            .zip(laid.as_deref())
            .is_some_and(|((key, align), l)| self.place_child(l, key, align));
        if let Some((outputs, wheels, within)) = update {
            if publish {
                outputs.publish(laid.clone(), wheels, within);
            } else {
                let placed = laid.clone();
                let handle = *self;
                crate::reactive::LayoutFeedback::defer(Box::new(move || {
                    if handle.is_alive() {
                        outputs.publish(placed, wheels, within);
                    }
                }));
            }
        }
        let requested = match (hook, laid) {
            (Some(f), Some(l)) if self.is_alive() => f(&l, built),
            _ => false,
        };
        corrected || requested
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Scenario;
    use crate::prelude::*;
    use crate::{Signal, div};

    /// A list 100 high whose content is `rows` rows of 20, its offset held
    /// by `handle`.
    fn list(handle: &ScrollHandle, rows: Signal<u32>) -> Scenario {
        let handle = *handle;
        Scenario::measuring(
            move || {
                div()
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&handle)
                    .child(div().height(move || 20.0 * f32::from(u16::try_from(rows.get()).unwrap_or(0))))
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario")
    }

    fn glide_tick(s: &mut Scenario, ms: u64) {
        let at = std::time::Duration::from_millis(ms);
        s.at(at);
        s.compositor_frame(crate::clock::Moment::nanos(at));
    }

    #[test]
    fn a_reveal_from_changed_scroll_geometry_reaches_the_presented_frame() {
        let (handle, rows, mut s) = glide_list();
        s.act("reveal the new child when its geometry is available", || {
            crate::watch(
                move || handle.layout(),
                move |layout, _| {
                    if layout.as_ref().is_some_and(|l| l.max.1 == 1920.0 && l.offset.1 == 0.0) {
                        handle.scroll_to((0.0, 120.0));
                    }
                },
            );
            rows.set(101);
        });
        s.frame("new child and reveal").expect("presented");
        assert_eq!(shown_y(&s, handle), 120.0);
    }

    #[test]
    fn class2_59_scroll_outputs_wait_for_feedback_and_keep_the_applied_offset() {
        let (h, rows, mut scene) = glide_list();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let events = seen.clone();
        let owner = crate::watch(
            move || h.layout(),
            move |layout, _| {
                let l = layout.as_ref().unwrap();
                if l.offset.1 == 0.0 {
                    h.scroll_to((0.0, 120.0));
                }
                events.borrow_mut().push((l.offset.1, h.offset().1));
            },
        );
        scene.act("grow", || rows.set(101));
        scene.frame("request and applied answer").unwrap();
        assert_eq!(*seen.borrow(), [(0.0, 0.0), (120.0, 120.0)]);
        assert_eq!(shown_y(&scene, h), 120.0);
        owner.dispose();
    }

    #[test]
    fn class9_59_scroll_outputs_reveal_a_late_key_once() {
        let h = ScrollHandle::new();
        let present = Signal::new(false);
        let extra = Signal::new(0.0);
        let mut scene = Scenario::measuring(
            move || {
                div()
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&h)
                    .child(div().height(180.0))
                    .child(crate::component::show(
                        move || present.get(),
                        || div().key(42).height(20.0),
                    ))
                    .child(div().height(move || extra.get()))
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .unwrap();
        scene.settle().unwrap();
        scene.act("request absent child", || {
            h.reveal_child(42, super::Align::Start);
        });
        scene.frame("not yet").unwrap();
        assert_eq!(shown_y(&scene, h), 0.0);
        scene.act("key arrives", || present.set(true));
        scene.frame("reveal clamps at the end").unwrap();
        assert_eq!(shown_y(&scene, h), 100.0);
        scene.act("range grows", || extra.set(200.0));
        scene.frame("retired into the clamped offset").unwrap();
        assert_eq!(shown_y(&scene, h), 100.0);
        // The keyed row now spans 180..200 in the 100 px viewport.
        for (align, y) in [
            (super::Align::Center, 140.0),
            (super::Align::Nearest, 140.0),
            (super::Align::Start, 180.0),
            (super::Align::End, 100.0),
        ] {
            scene.act("reveal existing key", || h.reveal_child(42, align));
            scene.frame("alignment").unwrap();
            assert_eq!(shown_y(&scene, h), y);
        }
    }

    #[test]
    fn class11_13_57_scroll_outputs_count_every_accepted_step_and_sleep_at_rest() {
        let (h, _, mut scene) = glide_list();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let samples = seen.clone();
        let owner = crate::Effect::new(move || samples.borrow_mut().push((h.wheels(), h.offset())));
        scene.act("three accepted steps at the top", || h.wheeled_by(3));
        scene.frame("intent alone").unwrap();
        assert_eq!(shown_y(&scene, h), 0.0);
        for _ in 0..4 {
            scene.frame("at rest").unwrap();
        }
        assert_eq!(*seen.borrow(), [(0, (0.0, 0.0)), (3, (0.0, 0.0))]);
        owner.dispose();
    }

    fn request_glide(s: &mut Scenario, h: ScrollHandle, y: f32) {
        s.act("glide", || h.glide_to((0.0, y)));
        s.settle().expect("glide committed");
    }

    fn glide_commit_without_presenting(s: &mut Scenario, ms: u64) {
        let at = std::time::Duration::from_millis(ms);
        s.at(at);
        s.parts().1.hold = true;
        s.frame_for(crate::clock::Moment::nanos(at)).expect("commit built");
        let (_, headless) = s.parts();
        assert!(headless.release_undrawn(crate::clock::Moment::nanos(at)));
        headless.hold = false;
    }

    #[test]
    fn glide_r2_ignores_a_jump_that_never_presented() {
        let (h, _, mut s) = glide_list();
        s.act("jump", || h.scroll_to((0.0, 300.0)));
        glide_commit_without_presenting(&mut s, 10);
        s.parts().1.draw_observed(10_000_000_u64, false);
        assert_eq!(shown_y(&s, h), 0.0);
        request_glide(&mut s, h, 600.0);
        assert_eq!(shown_y(&s, h), 0.0);
    }

    #[test]
    fn glide_r2_back_to_back_retargets_keep_velocity() {
        let (h, _, mut s) = glide_list();
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, 79);
        let before = shown_y(&s, h);
        glide_tick(&mut s, 80);
        let at = shown_y(&s, h);
        s.act("first retarget", || h.glide_to((0.0, 400.0)));
        glide_commit_without_presenting(&mut s, 80);
        request_glide(&mut s, h, 10.0);
        assert_eq!(shown_y(&s, h), at);
        glide_tick(&mut s, 81);
        let after = shown_y(&s, h);
        assert!(
            at > before && (after - 2.0 * at + before).abs() < 0.1,
            "{before}, {at}, {after}"
        );
    }

    #[test]
    fn glide_r2_wheel_starts_where_its_stamp_showed() {
        use crate::compositor::{WheelInput, WheelPhase, Wheeled};
        for queued in [100_u64, 400] {
            let (h, _, mut s) = glide_list();
            request_glide(&mut s, h, 600.0);
            glide_tick(&mut s, 80);
            let old = shown_y(&s, h);
            let seen = s.shown().seen();
            glide_tick(&mut s, queued);
            assert!(shown_y(&s, h) > old);
            let wheel = s.compositor().wheel_input(WheelInput {
                point: (50.0, 50.0),
                delta: (0.0, 20.0),
                time: 90_000_000,
                precise: false,
                phase: WheelPhase::None,
                seen,
            });
            assert!(matches!(wheel, Wheeled::Scrolled));
            glide_tick(&mut s, queued.saturating_add(10));
            assert!(
                (shown_y(&s, h) - old - 20.0).abs() < 0.002,
                "queued {queued} ms, shown {}, input saw {old}",
                shown_y(&s, h)
            );
            assert!(s.take_pull());
            s.settle().expect("wheel committed");
            assert!((h.offset().1 - old - 20.0).abs() < 0.002);
        }
    }

    #[test]
    fn glide_r2_panicking_scroll_handler_does_not_apply_the_pull_twice() {
        let (h, _, mut s) = glide_list();
        s.hover(50.0, 50.0);
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, 80);
        let calls = Rc::new(std::cell::Cell::new(0));
        let told = Rc::clone(&calls);
        s.act("install scroll handler", || {
            h.on_wheel(move || {
                told.set(told.get() + 1);
                if told.get() == 1 {
                    panic!("scroll handler failed");
                }
            })
        });
        assert!(s.wheel(20.0));
        let shown = shown_y(&s, h);
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.take_pull()));
        assert!(panic.is_err());
        s.settle().expect("commit after the callback fault");
        assert_eq!(calls.get(), 1);
        assert_eq!(shown_y(&s, h), shown);
        glide_tick(&mut s, 700);
        assert_eq!(shown_y(&s, h), shown);
    }

    #[test]
    fn glide_r2_stationary_pointer_wakes_only_on_row_changes() {
        let h = ScrollHandle::new();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .size(100.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&h)
                    .children((0..12_u64).map(|i| div().key(i).height(100.0).on_hover(|_| {})))
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("mounted");
        s.compositor().timeline().point(Some((50.0, 50.0)));
        request_glide(&mut s, h, 600.0);
        let c = s.compositor();
        let mut row = 0.0;
        let mut wakes = 0;
        for ms in (5..=400_u64).step_by(5) {
            let at = ms.saturating_mul(1_000_000);
            c.tick(at);
            c.compose(at);
            let drawn = c.presented();
            let scroll = drawn.scroll.first().expect("scroll container");
            let next = ((50.0 - scroll.applied.1) / 100.0).floor();
            let wake = c.did_present() && c.timeline().tell();
            assert_eq!(wake, next != row, "row {row} to {next} at {ms} ms");
            if wake {
                c.timeline().look();
                wakes += 1;
            }
            row = next;
        }
        assert_eq!(wakes, 6);
    }

    fn glide_list() -> (ScrollHandle, Signal<u32>, Scenario) {
        let handle = ScrollHandle::new();
        let rows = Signal::new(100);
        let mut s = list(&handle, rows);
        s.settle().expect("mounted");
        (handle, rows, s)
    }

    #[test]
    fn glide_display_ticks_move_without_ui_work() {
        let (h, _, mut s) = glide_list();
        s.act("start glide", || h.glide_to((0.0, 600.0)));
        s.settle().expect("request committed");
        let commit = s.pipeline_mut().committed();
        let _ = s.take_reports();
        for ms in [16, 80, 160, 320, 480] {
            glide_tick(&mut s, ms);
            if ms <= 320 && s.compositor_needs_ui() {
                s.settle().expect("a UI wake during the glide");
            }
            if ms == 80 {
                let y = shown_y(&s, h);
                assert!(y > 0.0 && y < 600.0, "intermediate presented offset {y}");
            }
        }
        let reports = s.take_reports();
        let bindings = reports.iter().map(|r| r.bindings).sum::<u64>();
        let ui_redraws = s.pipeline_mut().committed() - commit;
        println!(
            "GLIDE-MEASURE display ticks: frames {} bindings {bindings} ui_redraws {ui_redraws}",
            reports.len()
        );
        assert_eq!((reports.len(), bindings, ui_redraws), (5, 0, 0));
        assert_eq!(shown_y(&s, h), 600.0);
        assert!(s.compositor_needs_ui(), "the endpoint is handed back once");
        s.settle().expect("endpoint committed");
        assert_eq!(h.offset().1, 600.0);
        assert!(!s.compositor_needs_ui());
    }

    fn shown_y(s: &Scenario, handle: ScrollHandle) -> f32 {
        let key = NodeKey::of(handle.layout().expect("laid out").id);
        s.presented()
            .scroll
            .iter()
            .find(|p| p.key == key)
            .expect("presented")
            .offset
            .1
    }

    #[test]
    fn glide_keeps_velocity_on_reverse_retarget() {
        let (h, _, mut s) = glide_list();
        s.act("start", || h.glide_to((0.0, 600.0)));
        s.settle().expect("request committed");
        glide_tick(&mut s, 79);
        let before = shown_y(&s, h);
        glide_tick(&mut s, 80);
        let at = shown_y(&s, h);
        s.act("reverse", || h.glide_to((0.0, 10.0)));
        s.settle().expect("retarget committed");
        assert_eq!(shown_y(&s, h), at);
        glide_tick(&mut s, 81);
        let after = shown_y(&s, h);
        assert!(
            at > before && (after - 2.0 * at + before).abs() < 0.1,
            "{before}, {at}, {after}"
        );
        glide_tick(&mut s, 600);
        assert_eq!(shown_y(&s, h), 10.0);
    }

    #[test]
    fn glide_ends_at_a_newly_unreachable_target() {
        let (h, rows, mut s) = glide_list();
        s.act("start", || h.glide_to((0.0, 1_000.0)));
        s.settle().expect("request committed");
        glide_tick(&mut s, 60);
        assert!(shown_y(&s, h) < 500.0);
        s.act("shrink", || rows.set(30));
        s.settle().expect("shrink committed");
        assert_eq!(shown_y(&s, h), 500.0);
        s.act("grow", || rows.set(100));
        s.settle().expect("growth committed");
        glide_tick(&mut s, 700);
        assert_eq!(shown_y(&s, h), 500.0);
    }

    #[test]
    fn glide_retargets_from_the_latest_shown_offset() {
        let (h, _, mut s) = glide_list();
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, 100);
        let original = shown_y(&s, h);
        s.act("retarget", || h.glide_to((0.0, 30.0)));
        // The compositor displays another frame before taking the commit.
        glide_tick(&mut s, 125);
        let shown = shown_y(&s, h);
        assert!(shown > original);
        s.settle().expect("retarget committed");
        assert_eq!(shown_y(&s, h), shown);
        glide_tick(&mut s, 700);
        assert_eq!(shown_y(&s, h), 30.0);
    }

    #[test]
    fn glide_gives_way_to_wheel_and_touch_drag() {
        use crate::events::{TouchEvent, TouchPhase};
        use crate::window::Input;
        let (h, _, mut s) = glide_list();
        s.hover(50.0, 50.0);
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, 80);
        let at = shown_y(&s, h);
        assert!(at > 0.0 && at < 600.0);
        assert!(s.wheel(20.0));
        assert!((shown_y(&s, h) - at - 20.0).abs() < 0.002);
        glide_tick(&mut s, 500);
        assert!((shown_y(&s, h) - at - 20.0).abs() < 0.002);

        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, 580);
        let at = shown_y(&s, h);
        for (phase, y) in [(TouchPhase::Started, 80.0), (TouchPhase::Moved, 20.0)] {
            s.send(Input::Touch(TouchEvent {
                id: 1,
                kind: crate::layer::PointerKind::Touch,
                phase,
                x: 50.0,
                y,
            }));
        }
        s.settle().expect("drag committed");
        let dragged = shown_y(&s, h);
        assert!(dragged > at && dragged < 600.0, "at {at}, dragged {dragged}");
        glide_tick(&mut s, 1_100);
        assert_eq!(shown_y(&s, h), dragged);
    }

    #[test]
    fn glide_key_handler_jumps_and_ends_it() {
        let h = ScrollHandle::new();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .size(100.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&h)
                    .focusable()
                    .on_key_down(move |_| {
                        h.scroll_to((0.0, 40.0));
                        true
                    })
                    .child(div().height(2_000.0))
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("mounted");
        s.click(50.0, 50.0);
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, 80);
        assert!(shown_y(&s, h) > 0.0 && shown_y(&s, h) < 600.0);
        s.press(crate::events::NamedKey::ArrowDown, crate::events::Modifiers::default());
        s.settle().expect("jump committed");
        assert_eq!(shown_y(&s, h), 40.0);
        glide_tick(&mut s, 500);
        assert_eq!(shown_y(&s, h), 40.0);
    }

    #[test]
    fn glide_late_writes_after_window_close_are_inert() {
        late_scroll_after_close(80, false);
    }

    fn late_scroll_after_close(at_ms: u64, cold: bool) {
        let (_, _, mut other) = glide_list();
        let (h, _, mut s) = glide_list();
        if cold {
            other.check_cold(true);
            s.check_cold(true);
        }
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, at_ms);
        assert!(s.take_pull());
        let shown = h.offset();
        s.pipeline_mut().close().expect("closed");
        other.act("late smooth request", || h.glide_to((0.0, 900.0)));
        let after_smooth = h.offset();
        other.act("late instant request", || h.scroll_to((0.0, 750.0)));
        assert_eq!((after_smooth, h.offset()), (shown, shown));
        h.dispose();
        other.act("late writes after scope disposal", || {
            h.glide_to((0.0, 100.0));
            h.scroll_to((0.0, 100.0));
        });
    }

    #[test]
    fn glide_stops_when_the_scroller_unmounts() {
        unmount_during_glide(80, 160, false);
    }

    fn unmount_during_glide(presented_ms: u64, unmount_ms: u64, cold: bool) {
        let h = ScrollHandle::new();
        let mounted = Signal::new(true);
        let mut s = Scenario::measuring(
            move || {
                div().child(crate::component::show(
                    move || mounted.get(),
                    move || {
                        div()
                            .size(100.0)
                            .overflow_y(Overflow::Scroll)
                            .track_scroll(&h)
                            .child(div().height(2_000.0))
                    },
                ))
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        if cold {
            s.check_cold(true);
        }
        s.settle().expect("mounted");
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, presented_ms);
        let at = shown_y(&s, h);
        assert!(at > 0.0 && at < 600.0);
        s.act("unmount", || mounted.set(false));
        s.at(std::time::Duration::from_millis(unmount_ms));
        s.settle().expect("unmount committed");
        let unmounted = motion::px2(h.wanted()).1;
        s.act("late writes on detached scroller", || {
            h.glide_to((0.0, 900.0));
            h.scroll_to((0.0, 750.0));
        });
        let after_requests = motion::px2(h.wanted()).1;
        s.act("remount", || mounted.set(true));
        s.settle().expect("remount committed");
        glide_tick(&mut s, 500);
        assert_eq!((unmounted, after_requests, h.offset().1), (at, at, at));
        h.dispose();
    }

    #[test]
    fn glide_keeps_running_when_its_target_remains_reachable() {
        let (h, rows, mut s) = glide_list();
        request_glide(&mut s, h, 400.0);
        glide_tick(&mut s, 60);
        let before = shown_y(&s, h);
        s.act("shrink", || rows.set(30));
        s.settle().expect("range shrink committed");
        assert_eq!(shown_y(&s, h), before);
        glide_tick(&mut s, 120);
        assert!(shown_y(&s, h) > before && shown_y(&s, h) < 400.0);
        glide_tick(&mut s, 600);
        assert_eq!(shown_y(&s, h), 400.0);
    }

    #[test]
    fn glide_honors_reduced_motion_during_and_before_a_run() {
        let (h, _, mut s) = glide_list();
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, 80);
        assert!(shown_y(&s, h) > 0.0 && shown_y(&s, h) < 600.0);
        s.act("reduce motion", || crate::environment::set_reduced_motion(true));
        s.settle().expect("reduced motion committed");
        assert_eq!(shown_y(&s, h), 600.0);
        request_glide(&mut s, h, 50.0);
        assert_eq!(shown_y(&s, h), 50.0);
        assert_eq!(h.offset().1, 50.0);
        s.act("restore motion", || crate::environment::set_reduced_motion(false));
    }

    #[test]
    fn glide_wheel_callback_can_start_a_new_glide() {
        let (h, _, mut s) = glide_list();
        s.hover(50.0, 50.0);
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, 90);
        let shown = shown_y(&s, h);
        h.on_wheel(move || {
            assert!((motion::px2(h.wanted()).1 - shown - 20.0).abs() < 0.002);
            h.glide_to((0.0, 450.0));
        });
        assert!(s.wheel(20.0));
        s.settle().expect("wheel and its callback committed");
        assert!((shown_y(&s, h) - shown - 20.0).abs() < 0.002);
        glide_tick(&mut s, 200);
        assert!(shown_y(&s, h) > shown + 20.0);
        glide_tick(&mut s, 600);
        assert_eq!(shown_y(&s, h), 450.0);
    }

    #[test]
    fn glide_wheel_on_a_nested_scroller_leaves_its_ancestor_running() {
        let outer = ScrollHandle::new();
        let inner = ScrollHandle::new();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .size(100.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&outer)
                    .child(
                        div()
                            .size(100.0)
                            .overflow_y(Overflow::Scroll)
                            .track_scroll(&inner)
                            .child(div().height(900.0)),
                    )
                    .child(div().height(2_000.0))
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("mounted");
        s.hover(50.0, 20.0);
        s.act("glide both", || {
            outer.glide_to((0.0, 200.0));
            inner.glide_to((0.0, 500.0));
        });
        s.settle().expect("both requests committed");
        glide_tick(&mut s, 40);
        let inner_before = shown_y(&s, inner);
        assert!(inner_before > 0.0);
        assert!(s.wheel(20.0));
        s.settle().expect("wheel committed");
        assert!((shown_y(&s, inner) - inner_before - 20.0).abs() < 0.002);
        glide_tick(&mut s, 600);
        assert_eq!(shown_y(&s, outer), 200.0);
        assert!((shown_y(&s, inner) - inner_before - 20.0).abs() < 0.002);
    }

    #[test]
    fn glide_request_survives_an_aborted_commit() {
        let (h, _, mut s) = glide_list();
        s.act("glide", || h.glide_to((0.0, 600.0)));
        s.frame_aborted().expect("request's first commit dropped");
        s.settle().expect("full recommit");
        glide_tick(&mut s, 600);
        assert_eq!(shown_y(&s, h), 600.0);
    }

    #[test]
    #[cfg(debug_assertions)]
    fn glide_midflight_fork_reads_the_ui_commit_and_leaves_the_curve_running() {
        let (h, _, mut s) = glide_list();
        request_glide(&mut s, h, 600.0);
        glide_tick(&mut s, 80);
        let before = shown_y(&s, h);
        assert!(before > h.offset().1);
        s.check_now();
        assert_eq!(h.offset().1, 0.0);
        assert_eq!(shown_y(&s, h), before);
        glide_tick(&mut s, 160);
        assert!(shown_y(&s, h) > before);
        s.settle().expect("take the last shown offset");
        assert_eq!(h.offset().1, shown_y(&s, h));
        s.check_now();
        glide_tick(&mut s, 500);
        assert_eq!(shown_y(&s, h), 600.0);
    }

    #[test]
    fn glide_seeded_frames_match_the_position_referee() {
        // A cubic Bézier in pixels, evaluated with de Casteljau rather
        // than the compositor's Hermite polynomial and integer account.
        struct Curve {
            p: [f64; 4],
            start: u64,
            seconds: f64,
        }
        impl Curve {
            fn new(from: f64, to: f64, velocity: f64, start: u64) -> Self {
                let seconds = ((to - from).abs().sqrt() / 60.0).clamp(0.08, 0.4);
                Self {
                    p: [from, from + velocity * seconds / 3.0, to, to],
                    start,
                    seconds,
                }
            }

            fn at(&self, ns: u64) -> (f64, f64) {
                let u = (crate::convert::u64_to_f64(ns - self.start) / 1e9 / self.seconds).min(1.0);
                let lerp = |a: f64, b: f64| a * (1.0 - u) + b * u;
                let a = lerp(self.p[0], self.p[1]);
                let b = lerp(self.p[1], self.p[2]);
                let c = lerp(self.p[2], self.p[3]);
                let d = lerp(a, b);
                let e = lerp(b, c);
                (lerp(d, e), 3.0 * (e - d) / self.seconds)
            }

            fn speed(&self, ns: u64, end: f64) -> f64 {
                let (at, velocity) = self.at(ns);
                if (0.0..=end).contains(&at) { velocity } else { 0.0 }
            }
        }
        crate::testing::run_seeded(8, &[], |seed| {
            let mut rng = crate::random::seeded::Rng::new(seed);
            let (h, rows, mut s) = glide_list();
            s.hover(50.0, 50.0);
            let mut curve: Option<Curve> = None;
            let mut end = 1900.0_f64;
            let mut pos = 0.0_f64;
            let mut ms = 0_u64;
            for step in 0..28 {
                ms += 1 + rng.below(150);
                let at = std::time::Duration::from_millis(ms);
                let mut ns = crate::clock::Moment::nanos(at);
                if rng.below(3) == 0 {
                    s.at(at);
                    s.parts().1.draw_observed(ns, false);
                } else {
                    glide_tick(&mut s, ms);
                    assert_eq!(s.presented().present_at, ns);
                    if let Some(run) = &curve {
                        let (sample, speed) = run.at(ns);
                        pos = sample.clamp(0.0, end);
                        if speed == 0.0 && sample == run.p[3] {
                            curve = None;
                        }
                    }
                }
                let check = |s: &Scenario, want: f64| {
                    let shown = f64::from(shown_y(s, h));
                    assert!(
                        (shown - want).abs() < 0.01,
                        "seed {seed} step {step}: {shown} != {want}"
                    );
                };
                check(&s, pos);
                match rng.below(6) {
                    0 | 1 => {
                        let mut velocity = curve.as_ref().map_or(0.0, |run| run.speed(ns, end));
                        if rng.below(2) == 0 {
                            let intermediate = f32::from(u16::try_from(rng.below(1500)).expect("intermediate target"));
                            s.act("first retarget", || h.glide_to((0.0, intermediate)));
                            glide_commit_without_presenting(&mut s, ms);
                            let first = Curve::new(pos, f64::from(intermediate).min(end), velocity, ns);
                            // Some retargets arrive before the first draw.
                            // Others replace a curve already sampled by a
                            // draw that failed to present.
                            if rng.below(2) == 0 {
                                s.parts().1.draw_observed(ns, false);
                                ms += 1 + rng.below(40);
                                let at = std::time::Duration::from_millis(ms);
                                s.at(at);
                                ns = crate::clock::Moment::nanos(at);
                                velocity = first.speed(ns, end);
                            }
                            if pos == first.p[3] {
                                velocity = 0.0;
                            }
                        }
                        let want = f32::from(u16::try_from(rng.below(1500)).expect("target"));
                        request_glide(&mut s, h, want);
                        let to = f64::from(want).min(end);
                        assert_eq!(s.presented().present_at, ns);
                        curve = (pos != to).then(|| Curve::new(pos, to, velocity, ns));
                    }
                    2 => {
                        s.wheel(17.0);
                        pos = (pos + 17.0).min(end);
                        curve = None;
                        // The next action is ordered after this input. If
                        // left in flight, ADR-0032 puts it on a later jump.
                        s.take_pull();
                    }
                    3 => {
                        let want = f32::from(u16::try_from(rng.below(1400)).expect("jump target"));
                        s.act("jump", || h.scroll_to((0.0, want)));
                        s.settle().expect("jump committed");
                        pos = f64::from(want).min(end);
                        curve = None;
                    }
                    4 => {
                        let count = u16::try_from(6 + rng.below(96)).expect("content height");
                        s.act("resize", || rows.set(u32::from(count)));
                        s.settle().expect("resize committed");
                        end = f64::from(count) * 20.0 - 100.0;
                        if curve.as_ref().is_some_and(|run| run.p[3] > end) {
                            pos = end;
                            curve = None;
                        } else {
                            pos = curve.as_ref().map_or(pos, |run| run.at(ns).0).clamp(0.0, end);
                        }
                    }
                    _ => {}
                }
                check(&s, pos);
            }
            h.dispose();
            let presented = 30 + rng.below(80);
            let unmount = presented + 20 + rng.below(70);
            unmount_during_glide(presented, unmount, true);
            late_scroll_after_close(presented, true);
        });
    }

    /// Opus r11. One handle occurs twice. The first frame dispatches each
    /// handle once and the next dispatches only the dirty one.
    #[test]
    fn a_frame_of_twenty_thousand_tracked_lists_runs_each_hook_once_in_linear_time() {
        const N: usize = 20_000;
        let handles: Vec<ScrollHandle> = (0..N).map(|_| ScrollHandle::new()).collect();
        let shared = handles[0];
        let page = {
            let handles = handles.clone();
            move || {
                div()
                    .width(100.0)
                    .height(100.0)
                    .children(handles.iter().chain([&shared]).map(|h| {
                        div()
                            .width(4.0)
                            .height(0.01)
                            .flex_shrink(0.0)
                            .overflow_y(Overflow::Scroll)
                            .track_scroll(h)
                            .child(div().height(1.0))
                    }))
                    .into_element()
            }
        };
        let mut s = Scenario::measuring(page, 100, 100, 1.0).expect("a scenario");
        let before = crate::app::HANDLE_VISITS.with(std::cell::Cell::get);
        let t = std::time::Instant::now();
        s.frame("first").expect("a frame");
        let took = t.elapsed();
        let visits = crate::app::HANDLE_VISITS.with(std::cell::Cell::get) - before;
        eprintln!("{N} tracked handles: {visits} visited, frame {took:?}");
        assert_eq!(visits, N);
        assert!(handles.iter().all(|h| h.layout().is_some()), "every list laid out");
        // Only the one dirty handle runs on a subsequent frame.
        let before = crate::app::HANDLE_VISITS.with(std::cell::Cell::get);
        s.act("one scrolls", || handles[7].scroll_to((0.0, 0.5)));
        let t = std::time::Instant::now();
        s.frame("scrolled").expect("a frame");
        let took = t.elapsed();
        let visits = crate::app::HANDLE_VISITS.with(std::cell::Cell::get) - before;
        eprintln!("then a frame after one scrolled: {visits} visited, {took:?}");
        assert_eq!(visits, 1);
    }

    /// Opus r9 nit: scroll taken in past an edge adds to what the reader
    /// moved only what moved it ([`ScrollHandle::take_added`]): 10 rows
    /// of 20 in 100 reach 100; at 90, 30 more moves it 10.
    #[test]
    fn what_is_added_is_what_moved_it_within_its_range() {
        let (h, rows) = (ScrollHandle::new(), Signal::new(10_u32));
        let mut s = list(&h, rows);
        s.frame("first").expect("a frame");
        h.add(motion::units2((0.0, 90.0)));
        s.frame("at 90").expect("a frame");
        let _ = h.take_added();
        assert!(h.add(motion::units2((0.0, 30.0))));
        assert_eq!(motion::px2(h.wanted()), (0.0, 100.0));
        assert_eq!(h.take_added(), (0.0, 10.0), "what moved it");
    }

    /// The program scrolls a list the compositor was scrolling: its reach
    /// (how far the compositor might scroll it, measured from where it
    /// was) goes at once, read in the same frame, before any layout.
    #[test]
    fn a_scroll_asked_for_drops_the_reach_at_once() {
        let h = ScrollHandle::new();
        h.set_reach((0.0, 300.0));
        h.scroll_to((0.0, 50.0));
        assert_eq!(h.reach(), (0.0, 0.0), "measured from where it no longer is");
        // A scroll to where its handle says it is is a jump all the same:
        // the compositor may have scrolled it on from there meanwhile.
        h.set_reach((0.0, 300.0));
        h.scroll_to((0.0, 50.0));
        assert_eq!(h.reach(), (0.0, 0.0), "a scroll to where it is jumps too");
    }

    /// A list held at its end, as one following its end is, when rows are
    /// added and it is held there again before the next layout (the last
    /// layout, which it reads, is stale): the next layout puts it at the
    /// new end, and that is no write (no new generation: what the
    /// compositor scrolled from there still lands).
    #[test]
    fn a_list_held_at_its_end_stays_there_as_rows_come() {
        let (h, rows) = (ScrollHandle::new(), Signal::new(10_u32));
        let mut s = list(&h, rows);
        s.frame("first").expect("a frame");
        h.scroll_to((0.0, f32::MAX));
        s.frame("at the end").expect("a frame");
        assert_eq!(h.offset(), (0.0, 100.0));
        let generation = h.generation();
        s.act("rows come", || {
            rows.set(20);
            h.keep_at((0.0, f32::MAX), Move::Rebase);
        });
        s.frame("grown").expect("a frame");
        assert_eq!(h.offset(), (0.0, 300.0), "at the new end");
        assert_eq!(h.generation(), generation, "and no write");
        // Moved by the program, it is held no more.
        s.act("away", || h.scroll_to((0.0, 40.0)));
        s.frame("away").expect("a frame");
        s.act("more rows", || rows.set(30));
        s.frame("more").expect("a frame");
        assert_eq!(h.offset(), (0.0, 40.0), "where the program put it");
    }

    /// A wheel gesture that took a list to its end goes on against it: the
    /// list moves no more, but the reader still scrolls it, so its overlay
    /// scrollbar shows ([`ScrollHandle::wheels`]), through the compositor
    /// that took the wheel and the main frame that tells the UI.
    #[test]
    fn a_wheel_against_the_end_counts_as_a_scroll() {
        let (h, rows) = (ScrollHandle::new(), Signal::new(10_u32));
        let mut s = list(&h, rows);
        s.hover(50.0, 50.0);
        s.frame("first").expect("a frame");
        assert!(s.wheel(500.0), "to its end");
        s.frame("scrolled").expect("a frame");
        assert_eq!(h.offset(), (0.0, 100.0));
        let wheels = h.wheels();
        let placed = || h.read(|s| s.moved.get_untracked());
        let before = placed();
        assert!(s.wheel(30.0), "the gesture's next turn, latched to it, is taken");
        s.frame("against the end").expect("a frame");
        assert_eq!(h.offset(), (0.0, 100.0), "nothing moved");
        assert!(h.wheels() > wheels, "but it was scrolled");
        assert_eq!(placed(), before, "and it was not placed again");
    }

    #[test]
    fn a_wheel_against_the_leading_answer_syncs_the_other_answer() {
        let (leader, other) = (ScrollHandle::new(), ScrollHandle::new());
        let answer = |handle| {
            div()
                .width(100.0)
                .height(100.0)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&handle)
                .child(div().height(300.0))
        };
        let mut scene = Scenario::measuring(
            move || {
                div()
                    .display(Display::Flex)
                    .child(answer(leader))
                    .child(answer(other))
                    .into_element()
            },
            200,
            100,
            1.0,
        )
        .expect("two answers");
        scene.hover(50.0, 50.0);
        scene.frame("open answers").unwrap();
        assert!(scene.wheel(300.0));
        scene.frame("reader reaches the end with sync off").unwrap();
        assert_eq!(shown_y(&scene, leader), 200.0);
        assert_eq!(shown_y(&scene, other), 0.0);
        scene.act("enable synchronized scrolling", || {
            crate::watch(
                move || (leader.wheels(), leader.layout()),
                move |(wheels, layout), (previous, _)| {
                    if wheels != previous
                        && let Some(layout) = layout
                    {
                        other.scroll_to(layout.offset);
                    }
                },
            );
        });
        let before = leader.wheels();
        assert!(scene.wheel(30.0));
        scene.frame("another wheel at the same edge").unwrap();
        assert!(leader.wheels() > before);
        assert_eq!(shown_y(&scene, other), 200.0);
    }

    /// A list held at its end, wheeled against it (the compositor's wheel
    /// moved nothing, its main frame says only that it was wheeled): it is
    /// still held there, and rows that come keep it at the new end.
    #[test]
    fn a_wheel_against_a_held_end_keeps_it_held() {
        let (h, rows) = (ScrollHandle::new(), Signal::new(10_u32));
        let mut s = list(&h, rows);
        s.hover(50.0, 50.0);
        s.frame("first").expect("a frame");
        h.scroll_to((0.0, f32::MAX));
        s.frame("at the end").expect("a frame");
        assert_eq!(h.offset(), (0.0, 100.0));
        s.act("held there", || h.keep_at((0.0, f32::MAX), Move::Rebase));
        s.frame("held").expect("a frame");
        let wheels = h.wheels();
        assert!(s.wheel(30.0), "a wheel against the end is taken");
        s.frame("against the end").expect("a frame");
        assert!(h.wheels() > wheels, "it was scrolled");
        s.act("rows come", || rows.set(20));
        s.frame("grown").expect("a frame");
        assert_eq!(h.offset(), (0.0, 300.0), "still held at its end");
    }

    /// Two lists: the program jumps the first twice, the reader turns the
    /// wheel over the second, then the program, between inputs, jumps the
    /// second before the UI took the turn in. The UI takes the compositor's
    /// scroll in before each input and each frame (ADR-0032), not before
    /// its own work: the turn lands on top of the jump, from it, and the
    /// first list's jumps touch nothing of the second's.
    #[test]
    fn a_turn_not_yet_taken_lands_on_a_jump_made_between_inputs() {
        let (a, b) = (ScrollHandle::new(), ScrollHandle::new());
        let list = |h: ScrollHandle| {
            div()
                .width(100.0)
                .height(100.0)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&h)
                .child(div().height(2_000.0))
        };
        let mut s = Scenario::measuring(
            move || {
                div()
                    .display(Display::Flex)
                    .child(list(a))
                    .child(list(b))
                    .into_element()
            },
            200,
            100,
            1.0,
        )
        .expect("a scenario");
        s.hover(150.0, 50.0);
        s.frame("first").expect("a frame");
        s.act("jump the first twice", || {
            a.scroll_to((0.0, 100.0));
            a.scroll_to((0.0, 200.0));
        });
        assert!(s.wheel(40.0), "the turn over the second");
        s.act("jump the second", || b.scroll_to((0.0, 500.0)));
        s.frame("both come").expect("a frame");
        assert_eq!(b.offset(), (0.0, 540.0), "the turn lands on the jump");
        assert_eq!(a.offset(), (0.0, 200.0));
        s.frame("after").expect("a frame");
        assert_eq!(b.offset(), (0.0, 540.0), "once");
    }

    /// A list over 2,000 of content whose key handler jumps it to its top
    /// ("Top") and whose drag handler writes three places in a row.
    fn top_on_key(h: ScrollHandle) -> Scenario {
        Scenario::measuring(
            move || {
                div()
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&h)
                    .focusable()
                    .on_key_down(move |_| {
                        h.scroll_to((0.0, 0.0));
                        true
                    })
                    .on_drag(move |e| {
                        if e.phase == crate::events::DragPhase::Move {
                            h.scroll_to((0.0, 10.0));
                            h.scroll_to((0.0, 20.0));
                            h.scroll_to((0.0, 30.0));
                        }
                    })
                    .child(div().height(2_000.0))
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario")
    }

    fn arrow() -> crate::window::Input {
        crate::window::Input::Key(crate::events::KeyEvent {
            key: crate::events::Key::Named(crate::events::NamedKey::Home),
            repeat: false,
            text: None,
            modifiers: crate::events::Modifiers::default(),
        })
    }

    /// Three writes a handler makes in a row, under one input: the last
    /// one made stands (ADR-0032, I5: writes are assignments in program
    /// order, none refused; Codex r7 1).
    #[test]
    fn field_accept_key_and_drag_assign_the_scroll_offset() {
        let h = ScrollHandle::new();
        let mut s = top_on_key(h);
        s.click(50., 50.);
        s.settle().expect("focused");
        s.drag((50., 50.), (50., 80.));
        let drag = s.frame("drag").expect("frame");
        assert_eq!(h.offset().1, 30.);
        assert_eq!(
            drag.record.cause_bits() & (CauseKind::Scroll.bit() | CauseKind::Signal.bit()),
            CauseKind::Scroll.bit()
        );
        s.send(arrow());
        let key = s.frame("home").expect("frame");
        assert_eq!(h.offset().1, 0.);
        assert_eq!(
            key.record.cause_bits() & (CauseKind::Scroll.bit() | CauseKind::Signal.bit()),
            CauseKind::Scroll.bit()
        );
    }

    #[test]
    fn writes_one_handler_makes_end_at_the_last() {
        let h = ScrollHandle::new();
        let mut s = top_on_key(h);
        s.frame("first").expect("a frame");
        s.drag((50.0, 50.0), (50.0, 80.0));
        assert_eq!(h.offset(), (0.0, 30.0), "the last write");
        s.frame("laid").expect("a frame");
        assert_eq!(h.offset(), (0.0, 30.0));
    }

    /// The reader turns the wheel, then presses the key that jumps to the
    /// top, while the UI is stalled (it handles neither before both are
    /// sent, and the render thread applies the wheel at once), then turns
    /// it again before the UI gets to the key. The key is handled after
    /// what the turn before it moved, taken in first (I2), so it ends at
    /// the top whatever the stall; the turn after it moves from there.
    #[test]
    fn a_turn_before_a_key_is_taken_before_it_however_late() {
        let h = ScrollHandle::new();
        let mut s = top_on_key(h);
        s.click(50.0, 50.0);
        s.frame("focused").expect("a frame");
        assert!(s.wheel(300.0), "the turn before");
        let key = s.queue(arrow());
        assert!(s.wheel(40.0), "the turn after, applied before the UI gets to the key");
        // 500 ms of stall: the compositor draws, the UI does nothing.
        crate::clock::advance_to(
            std::time::Duration::from_nanos(crate::clock::current_nanos()) + std::time::Duration::from_millis(500),
        );
        s.handle(key);
        assert_eq!(
            motion::px2(h.wanted()),
            (0.0, 0.0),
            "the key's place: the turn before it was taken first"
        );
        s.frame("after").expect("a frame");
        assert_eq!(h.offset(), (0.0, 40.0), "the turn after moves from the jump");
    }

    /// The key first, then the turn: the turn moves from the jump.
    #[test]
    fn a_turn_after_a_key_moves_from_its_jump() {
        let h = ScrollHandle::new();
        let mut s = top_on_key(h);
        s.click(50.0, 50.0);
        s.frame("focused").expect("a frame");
        assert!(s.wheel(300.0));
        s.frame("scrolled").expect("a frame");
        assert_eq!(h.offset(), (0.0, 300.0));
        s.send(arrow());
        assert!(s.wheel(40.0));
        s.frame("after").expect("a frame");
        assert_eq!(h.offset(), (0.0, 40.0), "from the top");
    }

    /// The UI thread's own loop ([`crate::window::run_ui_loop`]) handing
    /// what it takes to a scenario's pipeline, as the window's handler
    /// does, with the wheel number the loop hands on; `at_idle` runs, by
    /// the count of the loop's turns, what happens meanwhile (a program's
    /// jump, a wheel on the render thread).
    struct Through<'a> {
        s: &'a mut Scenario,
        idles: usize,
        at_idle: Vec<(usize, Meanwhile<'a>)>,
    }

    /// What happens meanwhile, at one of the loop's turns.
    type Meanwhile<'a> = Box<dyn FnOnce(&mut Scenario) + 'a>;

    impl crate::window::WindowHandler for Through<'_> {
        fn frame(
            &mut self,
            _: &mut dyn crate::compositor::Compose,
            _: crate::compositor::MainFrame,
            _: (u32, u32),
            _: f32,
        ) {
        }
        fn take_scroll(&mut self, pulled: crate::compositor::Pulled) -> bool {
            self.s.pipeline_mut().take_pulled(&pulled)
        }
        fn take_gesture(&mut self, gesture: crate::compositor::HandedGesture) {
            self.s.pipeline_mut().take_gesture(gesture);
        }
        fn input(&mut self, input: crate::window::Input, _: &crate::compositor::Shown) -> bool {
            let shown = self.s.shown();
            self.s.pipeline_mut().input_shown(input, &shown).redraw
        }
        fn cursor(&self) -> crate::style::Cursor {
            crate::style::Cursor::Default
        }
        fn ime_target(&mut self) -> Option<crate::interact::ImeTarget> {
            None
        }
        #[expect(clippy::unreachable, reason = "no screen reader connects in the test")]
        fn access_update(&mut self, _: f32, _: &str) -> accesskit::TreeUpdate {
            unreachable!("no screen reader connects")
        }
        fn access_reset(&mut self) {}
        fn idle(&mut self, _: &mut dyn crate::compositor::Compose) -> crate::window::Wake {
            self.idles = self.idles.saturating_add(1);
            let idles = self.idles;
            let due: Vec<_> = self.at_idle.extract_if(.., |(n, _)| *n == idles).collect();
            for (_, f) in due {
                f(self.s);
            }
            crate::window::Wake {
                redraw: false,
                animating: false,
                next_timer: None,
            }
        }
        fn focused(&mut self) -> bool {
            false
        }
        fn renderer_lost(&mut self) {}
        fn chrome(&mut self, _: crate::window::Chrome) -> bool {
            false
        }
        fn window_actions(&mut self) -> Vec<crate::window::WindowAction> {
            Vec::new()
        }
    }

    /// `input` as the platform thread hands it on, at `at` ms, after the
    /// platform sent the render thread its wheels up to the one numbered
    /// `wheels`.
    fn platform(s: &Scenario, input: crate::window::Input, at: u64) -> crate::window::ToUi {
        let at = crate::clock::instant_of(at.saturating_mul(1_000_000));
        crate::window::ToUi::Input(input, at, crate::compositor::Pulled::default(), s.shown().seen())
    }

    /// A list 100 high over 2,000 of content, its offset held by `h`.
    fn list_of(h: ScrollHandle) -> impl Fn() -> crate::Element + Clone {
        move || {
            div()
                .width(100.0)
                .height(100.0)
                .overflow_y(Overflow::Scroll)
                .track_scroll(&h)
                .child(div().height(2_000.0))
                .into_element()
        }
    }

    /// A thumb dragged (a held button's move, resampled by the UI loop
    /// and sent with the next frame) jumps its list; a wheel turned after
    /// the pointer moved but before that frame goes on from the jump: the
    /// held move carries the wheels sent before it (none), so it takes in
    /// nothing of the later wheel, which lands on the jump (Codex r6 2).
    #[test]
    fn a_wheel_after_a_held_drag_move_goes_on_from_its_jump() {
        let h = ScrollHandle::new();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&h)
                    .on_drag(move |e| {
                        if e.phase == crate::events::DragPhase::Move {
                            h.scroll_to((0.0, 100.0));
                        }
                    })
                    .child(div().height(2_000.0))
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.hover(50.0, 50.0);
        s.frame("first").expect("a frame");
        use crate::window::Input;
        let msgs = vec![
            platform(&s, Input::MouseDown { x: 50.0, y: 50.0 }, 10),
            platform(&s, Input::PointerMoved { x: 50.0, y: 80.0 }, 20),
            crate::window::ToUi::Render(crate::compositor::thread::FromRender::Begin(
                crate::compositor::MainFrame::at(50_000_000_u64),
            )),
        ];
        let mut through = Through {
            s: &mut s,
            idles: 0,
            // After the move is held, before the frame takes it: the
            // wheel, on the render thread, at 30 ms.
            at_idle: vec![(
                3,
                Box::new(|s: &mut Scenario| {
                    crate::clock::advance_to(std::time::Duration::from_millis(30));
                    assert!(s.wheel(40.0), "the wheel scrolls");
                }),
            )],
        };
        crate::window::run_ui_loop(&mut through, msgs);
        assert!(through.at_idle.is_empty(), "the wheel turned");
        drop(through);
        assert_eq!(
            motion::px2(h.wanted()),
            (0.0, 100.0),
            "the move jumped it, the wheel not taken"
        );
        s.frame("the jump comes").expect("a frame");
        s.frame("the wheel after it").expect("a frame");
        assert_eq!(h.offset(), (0.0, 140.0), "the wheel goes on from the jump");
    }

    /// A finger down, then the program jumps the list, then the finger
    /// moves past the slop and pans: writes are made in program order,
    /// none refused (ADR-0032, I5), so the pan moves the list from where
    /// the jump put it (Codex r6 5, under the causal order).
    #[test]
    fn a_pan_after_a_jump_moves_from_it_though_it_began_before() {
        let h = ScrollHandle::new();
        let mut s = Scenario::measuring(list_of(h), 100, 100, 1.0).expect("a scenario");
        s.frame("first").expect("a frame");
        use crate::events::{TouchEvent, TouchPhase};
        use crate::window::Input;
        let touch = |phase, y| {
            Input::Touch(TouchEvent {
                id: 1,
                kind: crate::layer::PointerKind::Touch,
                phase,
                x: 50.0,
                y,
            })
        };
        let msgs = vec![
            platform(&s, touch(TouchPhase::Started, 80.0), 10),
            platform(&s, touch(TouchPhase::Moved, 20.0), 30),
            platform(&s, touch(TouchPhase::Moved, 0.0), 40),
        ];
        let mut through = Through {
            s: &mut s,
            idles: 0,
            at_idle: vec![(
                2,
                Box::new(move |_: &mut Scenario| {
                    crate::clock::advance_to(std::time::Duration::from_millis(20));
                    h.scroll_to((0.0, 500.0));
                }),
            )],
        };
        crate::window::run_ui_loop(&mut through, msgs);
        assert!(through.at_idle.is_empty(), "the program jumped");
        drop(through);
        let panned = motion::px2(h.wanted());
        assert!(panned.1 > 500.0, "the pan moved it on from the jump: {panned:?}");
        s.frame("after").expect("a frame");
        assert_eq!(h.offset(), panned);
    }

    /// A key handler's write made after a program jump (its key pressed
    /// before the jump, handled after it): writes are assignments in the
    /// order made (ADR-0032, I5), so the handler's, made last, stands
    /// (Codex r6 3, under the causal order).
    #[test]
    fn a_handler_write_made_after_a_jump_stands() {
        let h = ScrollHandle::new();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(100.0)
                    .height(100.0)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&h)
                    .focusable()
                    .on_key_down(move |_| {
                        h.scroll_to((0.0, 10.0));
                        true
                    })
                    .child(div().height(2_000.0))
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.click(50.0, 50.0);
        s.frame("focused").expect("a frame");
        crate::clock::advance_to(std::time::Duration::from_millis(100));
        s.act("the program jumps", || h.scroll_to((0.0, 500.0)));
        let key = crate::events::KeyEvent {
            key: crate::events::Key::Named(crate::events::NamedKey::ArrowDown),
            repeat: false,
            text: None,
            modifiers: crate::events::Modifiers::default(),
        };
        s.send(crate::window::Input::Key(key));
        s.frame("both").expect("a frame");
        assert_eq!(h.offset(), (0.0, 10.0), "the write made last stands");
    }

    /// A wheel the OS timed at zero, turned after a jump made at 10 s (an
    /// OS clock that is not the frame clock, or one set back): no clock
    /// orders anything, so a wheel turned after is after the jump, and
    /// scrolls on from it (Codex r6 9, r7 7).
    #[test]
    fn a_clock_set_back_keeps_input_after_the_jump_before_it() {
        let h = ScrollHandle::new();
        let mut s = Scenario::measuring(list_of(h), 100, 100, 1.0).expect("a scenario");
        s.hover(50.0, 50.0);
        s.frame("first").expect("a frame");
        crate::clock::script(std::time::Duration::from_secs(10));
        s.act("jump", || h.scroll_to((0.0, 500.0)));
        s.frame("jumped").expect("a frame");
        let c = s.compositor();
        let seen = c.present_last();
        let w = c.wheel_input(crate::compositor::WheelInput {
            point: (50.0, 50.0),
            delta: (0.0, 40.0),
            time: 0,
            precise: false,
            phase: crate::compositor::WheelPhase::None,
            seen,
        });
        assert!(
            matches!(w, crate::compositor::Wheeled::Scrolled),
            "the wheel scrolls: {w:?}"
        );
        s.frame("wheeled").expect("a frame");
        assert_eq!(h.offset(), (0.0, 540.0), "on from the jump");
    }

    /// A key that moves a text field's caret past its box asks the field
    /// to bring it into view at the next layout: the move that layout
    /// makes is one jump (one new generation), whenever layout gets to it.
    #[test]
    fn a_caret_brought_into_view_is_one_jump() {
        let field = crate::TextField::new("a long value that runs well past the end of its narrow box, and on");
        let mut s = Scenario::measuring(
            move || div().child(crate::text_input(&field).width(60.0)).into_element(),
            200,
            100,
            1.0,
        )
        .expect("a scenario");
        s.frame("first").expect("a frame");
        s.click(10.0, 10.0);
        s.frame("focused").expect("a frame");
        let end = crate::events::KeyEvent {
            key: crate::events::Key::Named(crate::events::NamedKey::End),
            repeat: false,
            text: None,
            modifiers: crate::events::Modifiers::default(),
        };
        let before = field.scroll_generation();
        s.send(crate::window::Input::Key(end));
        s.frame("revealed").expect("a frame");
        assert!(field.offset().0 > 0.0, "the caret was brought into view");
        assert_eq!(field.scroll_generation(), before.wrapping_add(1), "one jump");
    }

    /// A handle is its making scope's: passed out of a scope that ended,
    /// its owner's code using it is a loud bug (in a debug build), not a
    /// handle that silently does nothing; the engine's own reads stay quiet.
    #[test]
    #[cfg(debug_assertions)]
    fn a_handle_used_after_its_scope_ended_is_a_loud_bug() {
        let scope = crate::Scope::new();
        let h = scope.run(ScrollHandle::new);
        h.scroll_to((0.0, 10.0));
        scope.dispose();
        assert!(!h.is_alive());
        assert_eq!(h.generation(), 0, "the engine reads it quietly");
        assert!(format!("{h:?}").contains("None"), "and its Debug");
        h.scroll_to((0.0, 20.0));
        h.glide_to((0.0, 20.0));
        let used = std::panic::catch_unwind(|| h.offset());
        let message = used
            .expect_err("loud")
            .downcast::<String>()
            .map(|m| *m)
            .unwrap_or_default();
        assert!(message.contains("scroll handle was disposed"), "{message}");
        // Made outside any scope, it lives until disposed by hand.
        let free = ScrollHandle::new();
        crate::Scope::new().dispose();
        free.scroll_to((0.0, 5.0));
        assert_eq!(motion::px2(free.wanted()), (0.0, 5.0));
        assert_eq!(free.offset(), (0.0, 0.0));
        free.dispose();
    }

    /// Reset drops only geometry. Pending movement and its generation survive.
    #[test]
    fn a_reset_handle_reads_as_never_laid_out() {
        let h = ScrollHandle::new();
        h.laid_out(ScrollLayout {
            offset: (0.0, 40.0),
            max: (0.0, 100.0),
            pos: motion::units2((0.0, 40.0)),
            end: motion::units2((0.0, 100.0)),
            ..ScrollLayout::default()
        });
        h.wheel(motion::units2((0.0, 50.0)));
        h.after_layout(None);
        let (generation, wheels) = (h.generation(), h.wheels());
        assert_eq!(wheels, 1);
        h.reset();
        assert!(h.layout().is_some(), "the previously published geometry");
        h.after_layout(None);
        assert_eq!(h.layout(), None);
        assert_eq!(h.offset(), (0.0, 40.0));
        assert_eq!(motion::px2(h.wanted()), (0.0, 90.0));
        assert_eq!(h.generation(), generation);
        assert_eq!(h.wheels(), wheels);
        h.dispose();
    }

    /// A scroll a fork made (ADR-0028, the alias test) is its own: after
    /// it the handle, and a copy made before it, read what they read
    /// before, and a handle the fork made is gone.
    #[cfg(debug_assertions)]
    #[test]
    fn a_scroll_a_fork_made_is_put_back() {
        let (h, rows) = (ScrollHandle::new(), Signal::new(30_u32));
        let mut s = list(&h, rows);
        s.hover(50.0, 50.0);
        s.frame("first").expect("a frame");
        assert!(s.wheel(60.0));
        s.frame("scrolled").expect("a frame");
        let held = |h: ScrollHandle| {
            (
                h.offset(),
                h.generation(),
                h.wheels(),
                h.reach(),
                h.layout(),
                h.wanted(),
            )
        };
        let alias = h;
        let before = held(h);
        let made = {
            let _cold = crate::engine::ColdFrame::begin();
            h.scroll_to((0.0, 200.0));
            h.add(motion::units2((0.0, 10.0)));
            h.set_reach((0.0, 90.0));
            assert_ne!(held(alias), before, "the fork sees its writes through any copy");
            ScrollHandle::new()
        };
        assert_eq!(held(h), before, "put back");
        assert_eq!(held(alias), before, "the copy made before reads the same");
        assert!(!made.is_alive(), "what the fork made went with it");
        s.frame("after").expect("a frame");
        assert_eq!(h.offset(), before.0, "the live list stays where it was");
    }

    /// A fork's jumps go with it: the live run counts its generations after
    /// a check as it would have without it (rule 3 of ADR-0028).
    #[cfg(debug_assertions)]
    #[test]
    fn a_fork_leaves_the_live_generations_as_they_were() {
        let run = |check: bool| {
            let mut s = list(&ScrollHandle::new(), Signal::new(30_u32));
            s.frame("first").expect("a frame");
            let h = ScrollHandle::new();
            h.scroll_to((0.0, 10.0));
            if check {
                let _cold = crate::engine::ColdFrame::begin();
                for k in 0..5_u8 {
                    h.scroll_to((0.0, f32::from(k)));
                }
            }
            h.scroll_to((0.0, 20.0));
            let after = (h.generation(), h.offset());
            h.dispose();
            after
        };
        assert_eq!(run(true), run(false), "the same after a check as without it");
    }

    /// ADR-0034, S7: a check's first write to a handle laid out with many
    /// children copies none of them: its copy shares the last layout and
    /// the callbacks (by identity), and live reads as it did after.
    #[cfg(debug_assertions)]
    #[test]
    fn a_checks_first_write_to_a_handle_shares_its_layout_and_callbacks() {
        let h = ScrollHandle::new();
        let children = (0..20_000_u64)
            .map(|i| ScrollChild {
                key: Some(i),
                bounds: Bounds::default(),
                focus_within: false,
            })
            .collect();
        h.laid_out(ScrollLayout {
            max: (0.0, 100.0),
            children,
            end: motion::units2((0.0, 100.0)),
            ..ScrollLayout::default()
        });
        h.on_wheel(|| ());
        let roots = |h: ScrollHandle| {
            h.read(|s| {
                (
                    s.laid.clone().expect("laid out"),
                    s.on_wheel.clone().expect("a callback"),
                )
            })
            .expect("alive")
        };
        let (laid, wheel) = roots(h);
        let (shared, bytes) = crate::engine::in_cold_frame(|| {
            crate::heap::allocated_bytes(|| {
                h.set_reach((0.0, 12.0));
                assert_eq!(h.reach(), (0.0, 12.0), "the check reads its write");
                let (l, w) = roots(h);
                Rc::ptr_eq(&l, &laid) && Rc::ptr_eq(&w, &wheel)
            })
        });
        assert!(shared, "the check's copy shares the layout and the callback");
        // The 20,000 children are about a megabyte: the copy is the
        // fork's own bookkeeping.
        assert!(bytes < 8 * 1024, "{bytes} bytes for one write to one handle");
        assert_eq!(h.reach(), (0.0, 0.0), "live is as it was");
        assert_eq!(roots(h).0.children.len(), 20_000);
        assert_eq!(
            Rc::strong_count(&laid),
            2,
            "live's and this test's: the check's copy is gone"
        );
        h.dispose();
    }
}
