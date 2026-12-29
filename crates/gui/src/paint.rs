//! Recording a [`Frame`] as a scene (ADR-0016): one paint chunk per
//! node (its shadows, rounded background and border, focus ring, text, icon,
//! paths or text input) and one per scrollbar thumb, each recorded in its
//! node's paint space, and the property trees the chunks paint under:
//! transforms (scroll offsets, moving translations, scales and turns), clips
//! (one per clipping node, shared by everything it clips) and effects
//! (opacity, masks, filters).
//!
//! A chunk is kept across frames and recorded again only when what it is
//! recorded from changed, which is how Blink's style diff splits a change
//! (`StyleDifference`): a node whose box size changed was laid out again
//! (`NeedsLayout`), one whose paint changed is recorded again (`NeedsPaint`),
//! and one whose offset, opacity, transform or clip alone changed writes a
//! property tree entry (`NeedsProperty`) and records nothing. Scrolling and
//! opacity or transform animation therefore record nothing again. A chunk
//! records what lies within 4000 pixels of its clip (Chromium's cull rect,
//! `kPixelDistanceToRecord`), and again only when its clip leaves that. The
//! clips and scroll bands that count lie under the same scales and turns as
//! the node: one above a scale measures another space, so what only such a
//! one bounds is recorded whole, once, at whatever scale it shows (D561).
//! Box edges snap on the recording grid. A transform motion moves that grid
//! with the chunk, including at its deadline. What the chunks become in pixels is the
//! renderer's ([`crate::gpu`]).

use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use crate::clock;
use crate::color::Color;
use crate::compositor::Commit;
use crate::compositor::{
    Compositing, Hit, HitTarget, MovingNode, NodeKey, RecipientGeometry, ScrollNode, ShownText, ThumbNode, WindowPart,
};
use crate::effects;
use crate::figure::{Path, PathBuilder, PathStyle, Stroke, fitted_dash};
use crate::geometry::{Bounds, NodeId};
use crate::inspect::{PaintStats, Repaint};
use crate::layout::{Content, Frame, FrameNode, Look, ReadAt, Since, SlotChange, input_text, text_width};
use crate::scene::{
    Chunk, ChunkId, Clip, ClipNode, Display, EffectNode, Gradient, GroupTransform, Item, Properties, Scene, State,
    TransformNode,
};
use crate::style::{BackgroundClip, BorderStyle, Corners, Direction, Edges, ResolvedText};
use crate::text::band::{Band, Lines};
use crate::text::{Paragraph, Target, TextSystem, physical, physical_pos};

/// Paint's reader of laid-out geometry ([`crate::layout::Sight`]).
#[derive(Clone, Copy)]
pub(crate) struct Sight(());

/// Paint's [`Sight`].
const SIGHT: Sight = Sight(());

/// The caret shows for this long, then hides for as long.
const BLINK: f32 = 0.53;

/// How long a caret blinks, in seconds, after it was last focused, moved
/// or typed at: then it stays shown, and nothing wakes to draw it (GTK's
/// `gtk-cursor-blink-timeout`, 10 s, restarted by each interaction). A
/// caret that blinks for as long as it has focus (Blink's `FrameCaret`,
/// VS Code, Flutter) keeps an idle window drawing twice a second forever.
/// A component's own caret blinks by it too ([`crate::Animation::caret_blink`]).
pub(crate) const CARET_BLINK_TIMEOUT: f32 = 10.0;

/// When the focused inputs' carets began to blink, and whether the window
/// has the keyboard focus: a caret blinks only in the active window, and
/// shows in none other (Blink's `FrameSelection::FocusedOrActiveStateChanged`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct CaretClock {
    /// When they began, nanoseconds on the frame clock: the blink's phase
    /// is the span from it ([`clock::span`]), exact at any uptime.
    since: u64,
    active: bool,
}

impl CaretClock {
    /// Whether a focused caret shows at `t`: from `since`, shown for
    /// [`BLINK`], hidden for as long, and so on, until it stays shown.
    fn shows(self, t: impl clock::Moment) -> bool {
        let e = clock::span(self.since, t.nanos());
        self.active && (e < 0.0 || e >= CARET_BLINK_TIMEOUT || (e / BLINK).floor().rem_euclid(2.0) < 1.0)
    }

    /// How long after `t` a focused caret next shows or hides; none while
    /// it stays as it is (blinked out, or in an inactive window).
    fn next_change(self, t: impl clock::Moment) -> Option<f32> {
        let e = clock::span(self.since, t.nanos()).max(0.0);
        if !self.active || e >= CARET_BLINK_TIMEOUT {
            return None;
        }
        let next = (e / BLINK).floor().mul_add(BLINK, BLINK).min(CARET_BLINK_TIMEOUT);
        Some(next - e)
    }
}

/// The carets of the focused inputs: when they began to blink, what each
/// input showed then (its text's revision, caret and selection), by its
/// overlay chunk's id, and the window's activation then. A change of any
/// restarts the blink, shown.
#[derive(Clone, Debug, Default)]
struct Caret {
    clock: CaretClock,
    marks: Vec<(u64, crate::edit::ShownMark)>,
    activation: u64,
    /// A finger holds it: each record restarts the blink, so it stays shown.
    held: bool,
}

/// How far past its clip a chunk records (Chromium's
/// `kPixelDistanceToRecord`): a scroll within it records nothing again.
pub(crate) const CULL_MARGIN: f32 = 4000.0;

/// What recording keeps across frames: each node's chunk, the ids of the
/// property tree nodes, and the caret's blink timer.
#[derive(Default)]
pub struct Painter {
    blink: Option<clock::TimerId>,
    caret: Caret,
    /// The window has not the keyboard focus ([`Painter::set_window_active`]),
    /// and how many times it gained it.
    window_inactive: bool,
    activations: u64,
    chunks: crate::hash::Map<ChunkId, Retained>,
    /// The most room [`Self::chunks`] has had: what its table holds, as it
    /// never shrinks. Its `capacity()` is not: a removed entry leaves a
    /// tombstone that counts against it until the next rehash, so it falls
    /// as chunks come and go, by how their ids hash (K4GREEN).
    chunk_room: usize,
    transforms: Ids,
    clips: Ids,
    effects: Ids,
    frame: u64,
    stats: PaintStats,
    /// Where the last [`Painter::record`] recorded again or moved what it kept.
    painted: Vec<Repaint>,
    /// The tables of what the compositor moves, as last recorded: kept
    /// (the same `Arc`s) while equal, so a commit leaves them out.
    compositing: Compositing,
    /// The thumbs placed, by scroll container.
    thumb_nodes: crate::hash::Map<NodeKey, ThumbNode>,
    /// Each scroll container of the last tables, by its identity (its key
    /// and the component instance whose output it is), as the instance it
    /// is ([`ScrollNode::instance`]): one that leaves them and comes back
    /// under the same key, or whose component another replaced at its key,
    /// is a new one.
    scroll_instances: crate::hash::Map<(NodeKey, Option<crate::reactive::OwnerId>), ScrollMount>,
    /// The last map of them emptied, kept for the next layout's
    /// ([`Self::mount_scrollers`]).
    scroll_spare: crate::hash::Map<(NodeKey, Option<crate::reactive::OwnerId>), ScrollMount>,
    /// Frame changes already reconciled into the scroll mounts.
    scroll_read: ReadAt,
    scroll_epoch: u64,
    /// The instance the next new scroll container is.
    next_scroll: u64,
    /// The scene as last recorded (and committed).
    scene: Scene,
    /// Where it read the frame's changes up to, and what it recorded for.
    read: ReadAt,
    target: Option<((u32, u32), f32, u64, Color)>,
    /// Per frame node, as last recorded: its property state, where its
    /// subtree ends, its chunk's and its thumb's place in the scene, whether
    /// its effect's region is its subtree's, its hit box.
    placed: Vec<Placed>,
    rewrite_seen: Vec<u64>,
    ordered_dirty: Vec<u64>,
    changed_parent: Vec<bool>,
    chunk_of: Vec<Option<usize>>,
    thumb_of: Vec<Option<usize>>,
    /// Per frame node, its overlay chunk's place in the scene (a border
    /// over its content, painted after its subtree).
    overlay_of: Vec<Option<usize>>,
    region: Vec<bool>,
    hit_rect: Vec<Option<HitBox>>,
    /// Shown modal regions in the recorded hit table, in frame order.
    modal_regions: Vec<usize>,
    /// Per frame node, what the pointer over it inherits as the last
    /// tables had it ([`Pointer`]). One table for both, as they resolve
    /// alike: a table each grows apart when the frame grows (D384).
    pointer_of: Vec<Pointer>,
    /// Per frame node, the text its box shows input
    /// ([`crate::compositor::ShownText`]), and the last tables' while new
    /// ones are made: one kept while it shows the same.
    shown_text: Vec<Option<Arc<ShownText>>>,
    shown_text_was: Vec<Option<Arc<ShownText>>>,
    /// Scratch: the tables' texts as made, by the place of their box in
    /// the hit table ([`Compositing::texts`]).
    texts: Vec<(u32, Arc<ShownText>)>,
    /// Previous recipient tables, kept until the painter can reuse their
    /// allocation after the compositor lets them go.
    retired_recipients: std::collections::VecDeque<Arc<[RecipientGeometry]>>,
    /// Focused inputs, whose caret blinks.
    blinkers: Vec<usize>,
    /// Scratch: the nodes a record visits.
    work: Vec<usize>,
    /// Displays chunks no longer show, until the renderer lets go of them,
    /// and those it let go of, empty, to record into ([`Painter::blank`]).
    retired: Vec<Arc<Display>>,
    ready: Pool,
    /// Scratch kept across records, so a repaint allocates nothing: what
    /// in-place writes replaced, the chunks recorded again and their
    /// places, the scroll containers visited and their thumbs, the ids
    /// written, the displays of chunks that left.
    undo: Vec<Undo>,
    rewritten: Vec<(usize, Chunk)>,
    thumb_work: Vec<usize>,
    thumb_chunks: Vec<Chunk>,
    ids: (Vec<u32>, Vec<u32>, Vec<u32>),
    gone: Vec<Arc<Display>>,
    /// Scratch: the displays the renderer let go of, being taken back.
    freed: Vec<Arc<Display>>,
    /// Scratch: the items of a chunk whose size is not known before it is
    /// recorded (new, or not `steady`), the most it held over the records
    /// since [`AGE`] was last counted, and for how many records its room
    /// was large and past twice that.
    recording: Vec<Item>,
    recording_peak: usize,
    recording_wide: u32,
    /// Scratch kept across whole records (issue 249), as GPUI keeps last
    /// frame's buffers: the chunk list and property trees of the scene the
    /// last whole record replaced, emptied, which the next whole record
    /// fills; and the compositor's tables as [`Self::tables`] makes them,
    /// compared with those kept. Each is by place within one record only,
    /// emptied before it is filled.
    spare_chunks: Vec<Chunk>,
    spare_props: Option<Properties>,
    tables_work: TablesWork,
    /// Scratch: the nodes a record in place visited, whose table entries a
    /// patch makes again ([`Self::patch_tables`]), and what it writes.
    table_visit: Vec<usize>,
    patch: TablePatch,
}

/// What a patch of the compositor's tables writes, gathered before any is
/// written ([`Painter::patch_tables`]): by place in each table.
#[derive(Default)]
struct TablePatch {
    hits: Vec<(u32, Hit)>,
    texts: Vec<(u32, Arc<ShownText>)>,
    scrollers: Vec<(usize, ScrollNode)>,
    moving: Vec<(usize, MovingNode)>,
    recipients: Vec<RecipientGeometry>,
    drawings: Vec<(NodeKey, Option<crate::compositor::ShownDrawing>)>,
    /// Per node visited: its hit box and the text its box shows.
    nodes: Vec<(usize, Option<HitBox>, Option<Arc<ShownText>>)>,
}

impl TablePatch {
    fn clear(&mut self) {
        self.hits.clear();
        self.texts.clear();
        self.scrollers.clear();
        self.moving.clear();
        self.recipients.clear();
        self.drawings.clear();
        self.nodes.clear();
    }
}

/// What [`Painter::tables`] makes the tables in, kept for its room.
#[derive(Default)]
struct TablesWork {
    scrollers: Vec<ScrollNode>,
    hits: Vec<Hit>,
    recipients: Vec<RecipientGeometry>,
    moving: Vec<MovingNode>,
    /// Per frame node: the scroll container it is in, whether a wheel
    /// handler is on it or an ancestor below that container, and the
    /// component instance whose output it is.
    scroller_of: Vec<Option<u32>>,
    wheel_below: Vec<bool>,
    instance_of: Vec<Option<crate::reactive::OwnerId>>,
    /// Per frame node: its box's place in the hit table, and its place in
    /// the moving nodes' (what a patch writes, [`Painter::patch_tables`]).
    hit_of: Vec<Option<u32>>,
    moving_of: Vec<Option<u32>>,
    /// Per frame node: its slot and the slot it is in
    /// ([`crate::compositor::ShownAbove`]).
    above: Vec<Option<(crate::layout::Slot, Option<crate::layout::Slot>)>>,
    /// The modal floor the tables were walked at.
    floor: usize,
    /// The frame they were walked in showed a layer that a press outside
    /// dismisses ([`Compositing::dismiss_open`]).
    dismiss_open: bool,
    /// The moving nodes whose two resting grids differ, by frame node, in
    /// frame order (so a search finds one), with their place in `moving`.
    grids: Vec<(usize, (usize, GridChange))>,
    /// Per frame node, when some moving node has destination recordings
    /// (`grids` not empty): whether it is in such a node's subtree or above
    /// it, what those recordings and phases read ([`Painter::record_endpoints`]).
    /// Empty when none has.
    ends_near: Vec<bool>,
    /// The drawings hit-tested, in frame order, then by key.
    drawings: Vec<(NodeKey, crate::compositor::ShownDrawing)>,
}

/// What the pointer over a node inherits from its parent unless the node
/// sets its own: the cursor it shows ([`crate::compositor::Hit::cursor`],
/// [`Painter::cursor_at`]) and what a press on it does to the window
/// ([`crate::compositor::Hit::window`], [`Painter::window_at`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pointer {
    cursor: Option<crate::style::Cursor>,
    window: WindowPart,
}

/// What one node puts in the compositor's tables ([`Painter::entry`]).
struct Entry {
    /// Whether the window-sized barrier of the modal floor comes before it
    /// (the floor layer's root).
    barrier: bool,
    cursor: Option<crate::style::Cursor>,
    window: WindowPart,
    instance: Option<crate::reactive::OwnerId>,
    routes_wheel: bool,
    /// The scroll container it is in, itself when it is one.
    within: Option<u32>,
    scroll: Option<ScrollEntry>,
    drawing: Option<crate::compositor::ShownDrawing>,
    hit_box: Option<HitBox>,
    hit: Option<Hit>,
    recipient: Option<RecipientGeometry>,
    text: Option<Arc<ShownText>>,
    moving: Option<(MovingNode, Option<GridChange>)>,
    /// Its slot and the slot it is in ([`crate::compositor::ShownAbove`]).
    above: Option<(crate::layout::Slot, Option<crate::layout::Slot>)>,
}

impl Entry {
    const fn pointer(&self) -> Pointer {
        Pointer {
            cursor: self.cursor,
            window: self.window,
        }
    }
}

/// A scroll container's entry, its instance not yet given: its identity
/// and the handle its mount is made by ([`scroll_mount`]).
struct ScrollEntry {
    node: ScrollNode,
    identity: (NodeKey, Option<crate::reactive::OwnerId>),
    handle: Option<crate::ScrollHandle>,
}

struct TableRecording {
    work: TablesWork,
    was: crate::hash::Map<(NodeKey, Option<crate::reactive::OwnerId>), ScrollMount>,
    floor: usize,
}

/// How many empty displays are kept to record into at least: what a burst
/// of repaints frees is reused by the next, and more is let go. Past it
/// the pool follows the working set ([`Pool::caps`]).
const READY: usize = 512;

/// How many bytes of items the displays kept to record into may hold
/// between them at least, with those still waiting for the renderer to let
/// go of them: more is let go. Large displays ([`LARGE_BYTES`]) are kept
/// apart, outside it. Past it the pool follows the working set.
const READY_BYTES: usize = 2 << 20;

/// A display whose room is past this many bytes is large: it is kept to
/// record into in a slot of its own ([`LARGE`]), outside [`READY_BYTES`],
/// so the one chunk that needs it (a long text) takes it back each repaint
/// and small chunks keep their pool; taken back, it is cut to what it last
/// held (and [`SLACK`] past twice that keeps its room).
const LARGE_BYTES: usize = 256 << 10;

/// How many large displays are kept to record into: the chunk being
/// recorded again takes one back while the renderer still draws the one
/// it replaced.
const LARGE: usize = 2;

/// The room past twice what a display last held that it may keep.
const SLACK: usize = 16;

/// How many records a display may wait unused to be recorded into before
/// it is let go: what a repaint frees, the next takes, and what no record
/// takes for this long was room a burst grew. The scratch a chunk records
/// into keeps a large room no longer used for as long.
const AGE: u32 = 8;

/// The empty displays kept to record into, by size class: class 0 holds
/// those with no room, class `k` those with room for `2^(k-1)` to `2^k - 1`
/// items. A chunk recorded takes one of the class whose least room holds
/// what it records, and a new display gets the class's least room, so two
/// chunks of different sizes recorded each frame (a hover leaving one row
/// for another) each take back a display of its own class, none grows
/// nor is cut again, and a small chunk never takes the room a big one
/// needs. Taking and keeping are O(1); each class is oldest first, so
/// aging drops from its front.
#[derive(Default)]
struct Pool {
    classes: Vec<std::collections::VecDeque<Pooled>>,
    /// How many displays the classes hold, and the bytes of their room.
    count: usize,
    bytes: usize,
    /// The large displays kept ([`LARGE`]), and the bytes of their room.
    large: Vec<Pooled>,
    large_bytes: usize,
    /// The records passed, to age by.
    now: u64,
    /// The small displays this record took (or made, none kept), and the
    /// bytes of their room: the working set.
    taken: (usize, usize),
    /// The most taken by a record in this window of [`AGE`] records and
    /// the one before: what the pool keeps room for ([`Pool::caps`]).
    peak: [(usize, usize); 2],
}

/// A display kept to record into, and the record it was kept at.
struct Pooled {
    display: Arc<Display>,
    at: u64,
}

impl Pooled {
    fn room(&self) -> usize {
        self.display.items.capacity()
    }

    fn stale(&self, now: u64) -> bool {
        now.saturating_sub(self.at) > u64::from(AGE)
    }
}

fn item_bytes(n: usize) -> usize {
    n.saturating_mul(std::mem::size_of::<Item>())
}

/// How many nodes a whole record paints between a check's cancellation
/// points: few enough that a slice stays far under the input budget
/// (ADR-0028's +2 ms), many enough that live paint pays one test per run
/// of them.
const CANCEL_EVERY: usize = 64;

/// Whether a display with room for `room` items is large ([`LARGE_BYTES`]).
fn large(room: usize) -> bool {
    item_bytes(room) > LARGE_BYTES
}

/// The size class of a display with room for `room` items.
fn class_of(room: usize) -> usize {
    usize::try_from(usize::BITS.saturating_sub(room.leading_zeros())).unwrap_or(usize::MAX)
}

/// The class whose every display has room for `want` items.
fn class_for(want: usize) -> usize {
    match want.checked_sub(1) {
        None => 0,
        Some(below) => class_of(below).saturating_add(1),
    }
}

/// The room a display taken for `want` items has at least, and a new one
/// is given: its class's least, or as many when large.
fn room_for(want: usize) -> usize {
    if want == 0 {
        0
    } else {
        match want.checked_next_power_of_two() {
            Some(room) if !large(room) => room,
            _ => want,
        }
    }
}

/// Whether the display taken for `held` items holds `recorded`, and the
/// one taken for `recorded` holds `held`: both want one of the same class,
/// or, large, no more than the one held.
fn like(held: usize, recorded: usize) -> bool {
    class_for(held) == class_for(recorded) && (!large(room_for(held)) || recorded <= held)
}

impl Pool {
    /// A display with room for `want` items, the latest kept of its class;
    /// a large one, the smallest that holds them.
    fn take(&mut self, want: usize) -> Option<Arc<Display>> {
        if large(room_for(want)) {
            let at = self
                .large
                .iter()
                .enumerate()
                .filter(|(_, p)| p.room() >= want)
                .min_by_key(|(_, p)| p.room())
                .map(|(at, _)| at)?;
            let p = self.large.swap_remove(at);
            self.large_bytes = self.large_bytes.saturating_sub(item_bytes(p.room()));
            return Some(p.display);
        }
        self.taken = (
            self.taken.0.saturating_add(1),
            self.taken.1.saturating_add(item_bytes(room_for(want))),
        );
        let p = self.classes.get_mut(class_for(want))?.pop_back()?;
        self.count = self.count.saturating_sub(1);
        self.bytes = self.bytes.saturating_sub(item_bytes(p.room()));
        Some(p.display)
    }

    /// Keep `display`, empty, beside the `waiting` bytes of small displays
    /// the renderer has yet to let go of, within [`READY`] displays and
    /// [`READY_BYTES`]: past them the oldest of the largest class kept
    /// gives way to a smaller one, so what a full pool holds is the room
    /// most chunks need, and stays so cycle after cycle. A large display
    /// takes the place of the oldest large one kept.
    fn keep(&mut self, display: Arc<Display>, waiting: usize) {
        let room = display.items.capacity();
        let bytes = item_bytes(room);
        let kept = Pooled { display, at: self.now };
        if large(room) {
            if self.large.len() >= LARGE
                && let Some(at) = self
                    .large
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, p)| p.at)
                    .map(|(at, _)| at)
            {
                let gone = self.large.swap_remove(at);
                self.large_bytes = self.large_bytes.saturating_sub(item_bytes(gone.room()));
            }
            self.large.push(kept);
            self.large_bytes = self.large_bytes.saturating_add(bytes);
            return;
        }
        let class = class_of(room);
        let (most, most_bytes) = self.caps();
        while self.count >= most || self.bytes.saturating_add(waiting).saturating_add(bytes) > most_bytes {
            let above = class.saturating_add(1);
            let Some(gone) = self
                .classes
                .get_mut(above..)
                .and_then(|c| c.iter_mut().rev().find(|c| !c.is_empty()))
                .and_then(std::collections::VecDeque::pop_front)
            else {
                return;
            };
            self.count = self.count.saturating_sub(1);
            self.bytes = self.bytes.saturating_sub(item_bytes(gone.room()));
        }
        if self.classes.len() <= class {
            self.classes.resize_with(class.saturating_add(1), Default::default);
        }
        if let Some(c) = self.classes.get_mut(class) {
            c.push_back(kept);
            self.count = self.count.saturating_add(1);
            self.bytes = self.bytes.saturating_add(bytes);
        }
    }

    /// How many small displays, and bytes of their room, the pool keeps:
    /// [`READY`] and [`READY_BYTES`], or twice what a recent record took
    /// if more, so a repaint of more chunks than those (a thousand rows
    /// recorded again) takes back what the last freed, and allocates
    /// nothing. Recent: this window of [`AGE`] records and the one before,
    /// so once repaints shrink the caps do, and with [`AGE`] what an idle
    /// pool holds.
    fn caps(&self) -> (usize, usize) {
        let [a, b] = self.peak;
        let count = a.0.max(b.0).max(self.taken.0);
        let bytes = a.1.max(b.1).max(self.taken.1);
        (
            READY.max(count.saturating_mul(2)),
            READY_BYTES.max(bytes.saturating_mul(2)),
        )
    }

    /// One record passed: what waited [`AGE`] records unused is let go.
    fn age(&mut self) {
        let [now_peak, _] = &mut self.peak;
        *now_peak = (now_peak.0.max(self.taken.0), now_peak.1.max(self.taken.1));
        self.taken = (0, 0);
        if self.now.is_multiple_of(u64::from(AGE)) {
            let [last, _] = self.peak;
            self.peak = [(0, 0), last];
        }
        self.now = self.now.saturating_add(1);
        let now = self.now;
        for c in &mut self.classes {
            while let Some(p) = c.front().filter(|p| p.stale(now)) {
                self.bytes = self.bytes.saturating_sub(item_bytes(p.room()));
                self.count = self.count.saturating_sub(1);
                c.pop_front();
            }
        }
        let mut gone = 0_usize;
        self.large.retain(|p| {
            let keep = !p.stale(now);
            if !keep {
                gone = gone.saturating_add(item_bytes(p.room()));
            }
            keep
        });
        self.large_bytes = self.large_bytes.saturating_sub(gone);
    }

    /// The bytes of the room kept.
    fn held(&self) -> usize {
        self.bytes.saturating_add(self.large_bytes)
    }
}

/// A chunk kept across frames, and what it was recorded from.
struct Retained {
    input: Input,
    display: Arc<Display>,
    /// The text pieces it shows, kept shaped while it lives.
    pieces: Vec<u64>,
    /// Its properties as last painted: a change alone is `NeedsProperty`.
    properties: Moved,
    seen: u64,
    /// Whether a display with room for what it last held holds what it
    /// records next: it held as many the last time, so it records straight
    /// into one (`Painter::chunk`).
    steady: bool,
}

/// What a chunk is recorded from.
enum Input {
    /// The prior input was taken for recording. If drawing unwinds, the
    /// old display has no matching input and the retry must record again.
    Recording,
    /// A node's box and content, as in its paint space.
    Node {
        node: Box<FrameNode>,
        snap: bool,
        caret: bool,
        scale: f32,
        text: u64,
        /// What it recorded within (its space), `None` all of it.
        cull: Option<Bounds>,
    },
    /// A scroll container's thumb: its box (in the container's space), how
    /// far it scrolls, its colour.
    Thumb {
        space: Bounds,
        max: (f32, f32),
        thumb: Color,
        scale: f32,
    },
}

#[derive(Clone, Copy)]
struct ScrollMount {
    instance: u64,
    handle: Option<crate::ScrollHandle>,
}

fn scroll_mount(next: &mut u64, was: Option<&ScrollMount>, handle: Option<crate::ScrollHandle>) -> ScrollMount {
    if let Some(mount) = was.filter(|mount| mount.handle == handle) {
        return *mount;
    }
    *next = next.wrapping_add(1);
    ScrollMount {
        instance: *next,
        handle,
    }
}

/// What may change about a node without recording it again.
#[derive(Clone, Copy, PartialEq)]
struct Moved {
    offset: (f32, f32),
    opacity: f32,
    transform: crate::style::Painted,
    clip: Option<Bounds>,
}

impl Moved {
    fn of(node: &FrameNode) -> Self {
        Self {
            offset: node.offset(SIGHT),
            opacity: node.look.opacity,
            transform: node.look.transform,
            clip: node.clip(SIGHT),
        }
    }
}

/// Ids kept for keys across frames, freed when a frame no longer has them.
#[derive(Default)]
struct Ids {
    by_key: crate::hash::Map<u64, (u32, u64)>,
    free: Vec<u32>,
    /// One past the highest id handed out.
    next: u32,
}

impl Ids {
    fn id(&mut self, key: u64, frame: u64) -> u32 {
        if let Some((id, seen)) = self.by_key.get_mut(&key) {
            *seen = frame;
            return *id;
        }
        let id = self.free.pop().unwrap_or_else(|| {
            // 0 is the root.
            self.next = self.next.max(1).saturating_add(1);
            self.next.saturating_sub(1)
        });
        self.by_key.insert(key, (id, frame));
        id
    }

    /// Free the ids `frame` did not ask for.
    fn sweep(&mut self, frame: u64) {
        let free = &mut self.free;
        self.by_key.retain(|_, (id, seen)| {
            let keep = *seen == frame;
            if !keep {
                free.push(*id);
            }
            keep
        });
    }

    fn forget(&mut self, key: u64) -> Option<u32> {
        let (id, _) = self.by_key.remove(&key)?;
        self.free.push(id);
        Some(id)
    }

    fn len(&self) -> usize {
        usize::try_from(self.next.max(1)).unwrap_or(1)
    }
}

/// What a key names for a node.
#[derive(Hash)]
enum Role {
    Chunk,
    Endpoint {
        overlay: bool,
        stage: usize,
    },
    /// What it paints over its subtree.
    Overlay,
    Thumb,
    /// The transform of its own moving translation, scale or turn.
    Transform,
    /// The transform its children paint under: its scroll offset.
    Content,
    ThumbTransform,
    /// The thumb's opacity, which the compositor fades.
    ThumbEffect,
    Clip,
    Effect,
    Sticky,
}

pub(crate) fn paint_keys(id: NodeId) -> [u64; 3] {
    [Role::Chunk, Role::Overlay, Role::Thumb].map(|role| key(id, role))
}

fn key(id: NodeId, role: Role) -> u64 {
    // The node's published id (one word, ADR-0026), with the role: a fixed
    // seed, so a chunk's id is the same in every frame.
    let mut h = foldhash::fast::FixedState::with_seed(0x9a1e_7c0d).build_hasher();
    id.published().hash(&mut h);
    role.hash(&mut h);
    h.finish()
}

/// Whether the look paints the same, its opacity, transform, mask and
/// filters aside (properties of the effect and transform trees), and so its
/// background's position when it `slides`.
fn same_look(a: &Look, b: &Look, slides: bool) -> bool {
    let same_image = match (&a.effects.background_image, &b.effects.background_image) {
        (Some(a), Some(b)) if slides => a.gradient == b.gradient && a.size == b.size && a.position[1] == b.position[1],
        (a, b) => a == b,
    };
    a.background == b.background
        && a.border == b.border
        && a.border_color == b.border_color
        && a.border_style == b.border_style
        && a.shape == b.shape
        && a.shadows == b.shadows
        && a.ring == b.ring
        && a.decoration == b.decoration
        && a.invisible == b.invisible
        && same_image
        && a.text == b.text
}

/// The node as its chunk records it: in its paint space, unclipped (its
/// clip is the chunk's state), its properties aside.
fn in_space(node: &FrameNode) -> FrameNode {
    let mut n = bare_in_space(node);
    n.content = node.content.clone();
    n
}

/// [`in_space`] written over `into`, the buffers of its content kept: a
/// chunk recorded again keeps what it records from without allocating.
fn in_space_into(node: &FrameNode, into: &mut FrameNode) {
    let mut content = std::mem::replace(&mut into.content, Content::None);
    match (&mut content, &node.content) {
        (
            Content::Text {
                content: c,
                text: t,
                runs: r,
                boxes: b,
            },
            Content::Text {
                content: from,
                text,
                runs,
                boxes,
            },
        ) => {
            c.clone_from(from);
            *t = text.clone();
            r.clone_from(runs);
            b.clone_from(boxes);
        }
        (to, from) => to.clone_from(from),
    }
    *into = bare_in_space(node);
    into.content = content;
}

/// [`in_space`] without its content.
fn bare_in_space(node: &FrameNode) -> FrameNode {
    let mut look = node.look.clone();
    look.opacity = 1.0;
    look.transform = crate::style::Painted {
        scale: 1.0,
        scale_x: 1.0,
        scale_y: 1.0,
        rotate: 0.0,
        origin: (0.0, 0.0),
    };
    look.effects.filters.clear();
    look.effects.mask = None;
    if node.slides
        && let Some(image) = &mut look.effects.background_image
    {
        image.position[0] = crate::style::Calc::default();
    }
    node.in_space(look)
}

/// Whether the caret of a text input shows now, its blink as `caret` says:
/// none while anything is selected, as macOS, iOS and browsers have it.
fn caret_on(node: &FrameNode, caret: CaretClock) -> bool {
    match &node.content {
        Content::Input {
            focused, mode, edit, ..
        } => *focused && !mode.read_only && !edit.has_selection() && caret.shows(clock::frame_nanos()),
        _ => false,
    }
}

/// The window's background: the root's own colour when it paints the whole
/// window opaque (the page's colour, dark in a dark scheme), else
/// `fallback`. The canvas is cleared to it, and so is what a resize shows
/// beyond the last frame until the UI lays out at the new size.
#[must_use]
pub fn window_background(frame: &Frame, size: (u32, u32), scale: f32, fallback: Color) -> Color {
    let Some(root) = frame.first_root().and_then(|i| frame.node(i)) else {
        return fallback;
    };
    let (w, h) = (
        crate::convert::u32_to_f32(size.0) / scale.max(1e-3),
        crate::convert::u32_to_f32(size.1) / scale.max(1e-3),
    );
    let b = root.bounds(SIGHT);
    let covers = b.x <= 0.0 && b.y <= 0.0 && b.x + b.width >= w - 0.5 && b.y + b.height >= h - 0.5;
    match root.look.background {
        Some(c) if covers && c.to_rgba()[3] >= 1.0 && root.look.opacity >= 1.0 && !root.look.invisible => {
            c.normalized()
        }
        _ => fallback,
    }
}

/// What restarts a focused input's blink when it changes: what it shows,
/// by its overlay chunk's id (the chunk that draws its caret).
fn caret_mark(node: &FrameNode) -> Option<(u64, crate::edit::ShownMark)> {
    match &node.content {
        Content::Input { edit, .. } => Some((key(node.id, Role::Overlay), edit.mark())),
        _ => None,
    }
}

/// How this node's two resting grids differ. An integer displacement of a
/// recording is already supplied by its transform on the compositor.
#[derive(Clone, Copy)]
struct GridChange {
    at: u64,
    residue: (f32, f32),
    flight_snap: bool,
    rest_snap: bool,
}

impl GridChange {
    fn of(node: &FrameNode, scale: f32) -> Option<Self> {
        let m = node.moving.as_ref()?;
        let at = m.curves.track_end()?;
        let bounds = node.space(SIGHT);
        let size = (bounds.width, bounds.height);
        let from = m.curves.recording_transform(m.transform);
        let to = m.curves.destination_transform(m.transform);
        let a = from.offset(size, m.opened);
        let b = to.offset(size, m.opened);
        let delta = (b.0 - a.0, b.1 - a.1);
        let pixels = crate::geometry::device_rounded(delta, scale);
        let residue = (delta.0 - pixels.0, delta.1 - pixels.1);
        let flight_snap = from.painted(bounds, m.opened).is_identity();
        let rest_snap = to.painted(bounds, m.opened).is_identity();
        (residue != (0.0, 0.0) || flight_snap != rest_snap).then_some(Self {
            at,
            residue,
            flight_snap,
            rest_snap,
        })
    }
}

fn recording_snaps(n: &FrameNode) -> bool {
    n.moving
        .as_ref()
        .filter(|_| n.translating)
        .map_or(n.look.transform.is_identity(), |m| {
            m.curves
                .recording_transform(m.transform)
                .painted(n.space(SIGHT), m.opened)
                .is_identity()
        })
}

/// What the property trees and the chunk of each node are, per node.
#[derive(Clone, Copy, Default, PartialEq)]
struct Placed {
    /// The transform it paints under, and the one its children do.
    transform: u32,
    content: u32,
    effect: u32,
    clip: u32,
    /// The transform of the nearest scale or turn it paints under, its own
    /// included (0 for none): boxes compare only within one.
    space: u32,
    /// Under a scale or turn, the clip its children record by: its own box
    /// if it clips them (none for a scroller, which has a band), else the
    /// one it records by itself. Every level holds it, so its change visits
    /// all it clips.
    port: Option<Bounds>,
    /// Its recording space has a pixel grid for snapping box edges.
    snap: bool,
    /// A text input's own clip, its padding box (0 for none): what its
    /// content paints under, as Chrome clips an input's or a textarea's.
    field: u32,
    mixed_grid: bool,
}

/// Where [`Painter::place`] writes property entries: the table being made
/// (a whole record), or the scene's own, with what each write replaced so a
/// record that cannot go on in place puts it back.
struct Writes<'a> {
    props: &'a mut Properties,
    undo: Option<&'a mut Vec<Undo>>,
}

/// A property entry as it was before an in-place write.
enum Undo {
    Transform(u32, Option<TransformNode>),
    Clip(u32, Option<ClipNode>),
    Effect(u32, Option<EffectNode>),
}

impl Writes<'_> {
    fn transform(&mut self, id: u32, t: TransformNode) {
        let old = put(&mut self.props.transforms, id, t);
        if let (Some(u), Some(old)) = (&mut self.undo, old) {
            u.push(Undo::Transform(id, old));
        }
    }

    fn clip(&mut self, id: u32, c: ClipNode) {
        let old = put(&mut self.props.clips, id, c);
        if let (Some(u), Some(old)) = (&mut self.undo, old) {
            u.push(Undo::Clip(id, old));
        }
    }

    fn clip_bounds(&mut self, id: u32, owner: &FrameNode) {
        if let Some(mut clip) = usize::try_from(id).ok().and_then(|i| self.props.clips.get(i)).copied() {
            clip.clip.bounds = crate::clip::clip_box(owner);
            self.clip(id, clip);
        }
    }

    fn effect(&mut self, id: u32, e: EffectNode) {
        let old = put(&mut self.props.effects, id, e);
        if let (Some(u), Some(old)) = (&mut self.undo, old) {
            u.push(Undo::Effect(id, old));
        }
    }
}

/// Write `t` at `id`; what was there when it differs (`Some(None)` past the end).
fn put<T: Default + Clone + PartialEq>(v: &mut Vec<T>, id: u32, t: T) -> Option<Option<T>> {
    let i = usize::try_from(id).ok()?;
    if let Some(slot) = v.get_mut(i) {
        if *slot == t {
            return None;
        }
        return Some(Some(std::mem::replace(slot, t)));
    }
    v.resize(i.saturating_add(1), T::default());
    if let Some(slot) = v.get_mut(i) {
        *slot = t;
    }
    Some(None)
}

/// What a record that started in place found it cannot do there (a chunk
/// or thumb appears or goes, an input gains or loses focus): the frame is
/// recorded whole.
struct Whole;

impl Placed {
    /// The state its chunk paints under.
    fn state(self) -> State {
        State {
            transform: self.transform,
            clip: self.clip,
            effect: self.effect,
        }
    }

    /// The state its overlay chunk paints under: a text input's content
    /// (recorded there) under its scroll offset (its content transform, as
    /// a scroll container's children are), within the input's own clip.
    fn over_state(self) -> State {
        if self.field == 0 {
            return self.state();
        }
        State {
            transform: self.content,
            clip: self.field,
            ..self.state()
        }
    }
}

// Counted in test builds only (`HIT-MEASURE`); a build without them adds
// nothing to a record.
#[cfg(any(test, feature = "testing"))]
crate::engine::engine_local! {
    /// Walks of the whole frame for the compositor's tables on this
    /// thread ([`Painter::tables`]): the frame report's
    /// `PaintStats::table_walks`, summed over every frame and every painter
    /// made for a hit before a frame is shown.
    [Fork] static TABLE_WALKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Nodes a patch of the tables looked at to tell whether a moving
    /// node's destination recordings need the walk
    /// ([`Painter::gather_patch`]): the nodes it visited, when some moving
    /// node has them, else none.
    [Fork] static ENDPOINT_CHECKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Table walks on this thread so far ([`TABLE_WALKS`]).
#[cfg(any(test, feature = "testing"))]
pub(crate) fn table_walks() -> u64 {
    TABLE_WALKS.with(std::cell::Cell::get)
}

/// Nodes looked at for destination recordings so far ([`ENDPOINT_CHECKS`]).
#[cfg(any(test, feature = "testing"))]
pub(crate) fn endpoint_checks() -> u64 {
    ENDPOINT_CHECKS.with(std::cell::Cell::get)
}

#[cfg(test)]
crate::engine::engine_local! {
    /// Tests: a patch of the tables drops one box it should write (the
    /// broken variant the cold referee must catch).
    [Fork] static BROKEN_PATCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A focused input: its caret blinks.
fn is_blinker(node: &FrameNode) -> bool {
    matches!(node.content, Content::Input { focused: true, .. })
}

/// The box the compositor hit-tests a node by.
fn hit_box(node: &FrameNode) -> HitBox {
    (node.space(SIGHT), node.look.shape, node.look.hit_slop)
}

/// A shown, pointer-transparent node can still receive a routed event or
/// hold the focus that positions an input method.
fn receives_geometry(frame: &Frame, i: usize, node: &FrameNode) -> bool {
    !node.look.invisible
        && frame.behaviour(i).is_some_and(|b| {
            let h = &b.handlers;
            b.pass_through
                && !b.inert
                && (b.focus.is_some()
                    || b.field.is_some()
                    || h.click.is_some()
                    || h.mouse_down.is_some()
                    || h.drag.is_some()
                    || h.secondary_click.is_some()
                    || h.pointer.is_some()
                    || h.wheel.is_some()
                    || h.long_press.is_some()
                    || h.release.is_some()
                    || h.touch.is_some())
        })
}

/// `b` (laid out in the window) from the corner of `node`'s border box.
fn from_corner(node: &FrameNode, b: Bounds) -> Bounds {
    Bounds {
        x: b.x - node.bounds(SIGHT).x,
        y: b.y - node.bounds(SIGHT).y,
        ..b
    }
}

fn shown_drawing(node: &FrameNode) -> Option<crate::compositor::ShownDrawing> {
    let Content::Drawn(d) = &node.content else { return None };
    crate::chunk::plot::PlotPicture::interactive(d)?;
    let b = node.bounds(SIGHT);
    Some(crate::compositor::ShownDrawing {
        picture: d.clone(),
        area: node.content_box(SIGHT),
        origin: (b.x, b.y),
    })
}

/// Cursor regions of the paragraph, relative to its corner.
fn span_boxes<'a>(
    frame: &'a Frame,
    i: usize,
    node: &'a FrameNode,
) -> impl Iterator<Item = crate::compositor::ShownCursor> + 'a {
    frame
        .behaviour(i)
        .into_iter()
        .flat_map(|b| b.spans.iter())
        .flat_map(move |s| {
            s.boxes.iter().map(move |b| crate::compositor::ShownCursor {
                cursor: s.cursor,
                rect: from_corner(node, *b),
            })
        })
}

/// [`ShownText::Field`]'s `scrolls`: the id of the content transform
/// paint writes for a scrolling field, `content` (its box's offset plus
/// the scroll applied; [`ShownText::scrolled`] takes the box's transform
/// off it). It is a transform id, not a scroll amount. `None` for a
/// field that does not scroll.
fn scrolls(node: &FrameNode, content: u32) -> Option<u32> {
    node.scroll(SIGHT).map(|_| content)
}

/// The text node `i`'s box shows input as laid out now
/// ([`ShownText`]): a field's, or a paragraph's spans that take the
/// pointer; `None` for neither. `content`: the content transform paint
/// placed it with.
fn shown_text(frame: &Frame, i: usize, node: &FrameNode, content: u32) -> Option<ShownText> {
    if let Some(span) = &node.span {
        return Some(ShownText::Fragments(Arc::clone(&span.fragments)));
    }
    match &node.content {
        Content::Input {
            edit,
            text,
            focused,
            multiline,
            preedit,
            ..
        } => Some(ShownText::Field {
            content: Arc::clone(&edit.text),
            text: text.clone(),
            area: from_corner(node, node.content_box(SIGHT)),
            multiline: *multiline,
            focused: *focused,
            scrolls: scrolls(node, content),
            offsets: edit.offsets(*preedit),
            caret: edit.caret,
            selection: edit.selection(),
            preedit: *preedit,
        }),
        Content::Text {
            content,
            text,
            runs,
            boxes,
        } if selectable(frame, i) => Some(ShownText::Paragraph {
            cursors: span_boxes(frame, i, node).collect(),
            content: Arc::clone(content),
            runs: runs.iter().cloned().collect(),
            boxes: boxes.iter().copied().collect(),
            text: text.clone(),
            area: from_corner(node, node.content_box(SIGHT)),
        }),
        _ if frame.behaviour(i).is_some_and(|b| !b.spans.is_empty()) => {
            Some(ShownText::Cursors(span_boxes(frame, i, node).collect()))
        }
        _ => None,
    }
}

/// Whether the text of node `i` can be selected ([`crate::SelectionArea`]).
fn selectable(frame: &Frame, i: usize) -> bool {
    frame.behaviour(i).is_some_and(|b| b.selects.is_some())
}

/// Whether node `i` shows input the text `was` holds (`None`: none), by
/// comparison alone: a frame that changes no text makes nothing.
fn shows_text(frame: &Frame, i: usize, node: &FrameNode, content_at: u32, was: Option<&ShownText>) -> bool {
    if let Some(span) = &node.span {
        return matches!(was, Some(ShownText::Fragments(boxes)) if **boxes == *span.fragments);
    }
    match (&node.content, was) {
        (
            Content::Input {
                edit,
                text,
                focused,
                multiline,
                preedit: shown_preedit,
                ..
            },
            Some(ShownText::Field {
                content,
                text: t,
                area,
                multiline: m,
                focused: f,
                scrolls: s,
                offsets,
                caret,
                selection,
                preedit,
            }),
        ) => {
            (Arc::ptr_eq(&edit.text, content) || *edit.text == **content)
                && edit.offsets(*shown_preedit) == *offsets
                && text == t
                && from_corner(node, node.content_box(SIGHT)) == *area
                && multiline == m
                && focused == f
                && scrolls(node, content_at) == *s
                && edit.caret == *caret
                && edit.selection() == *selection
                && shown_preedit == preedit
        }
        (Content::Input { .. }, _) => false,
        (
            Content::Text {
                content,
                text,
                runs,
                boxes,
            },
            Some(ShownText::Paragraph {
                cursors,
                content: c,
                runs: r,
                boxes: b,
                text: t,
                area,
            }),
        ) => {
            selectable(frame, i)
                && (Arc::ptr_eq(content, c) || **content == **c)
                && text == t
                && **runs == **r
                && **boxes == **b
                && from_corner(node, node.content_box(SIGHT)) == *area
                && span_boxes(frame, i, node).eq(cursors.iter().copied())
        }
        (Content::Text { .. }, _) if selectable(frame, i) => false,
        (_, Some(ShownText::Paragraph { .. })) => false,
        (_, Some(ShownText::Cursors(boxes))) => {
            frame.behaviour(i).is_some_and(|b| !b.spans.is_empty())
                && span_boxes(frame, i, node).eq(boxes.iter().copied())
        }
        (_, Some(ShownText::Field { .. } | ShownText::Fragments(_))) => false,
        (_, None) => frame.behaviour(i).is_none_or(|b| b.spans.is_empty()),
    }
}

/// What the compositor hit-tests a node by, as the UI does
/// ([`crate::shape::takes_pointer`]): its border box in its paint space,
/// its shape and its hit slop.
type HitBox = (Bounds, crate::shape::Shape, crate::style::Edges<f32>);

/// Whether the node paints over its subtree.
fn has_overlay(node: &FrameNode) -> bool {
    node.look.decoration.overlay.is_some() || matches!(node.content, Content::Input { .. })
}

/// A scroll container that shows a thumb.
fn has_thumb(node: &FrameNode) -> bool {
    node.scroll(SIGHT)
        .is_some_and(|s| s.user_scroll().1 && s.max.1 > 0.0 && !s.thumb.is_transparent())
}

/// Where the current recording covers the entire scrollport. Round the
/// edges inward on the device grid, which is also where the offset is drawn.
fn recording_range(
    node: &FrameNode,
    scroll: crate::layout::Scroll,
    scale: f32,
) -> Option<crate::compositor::motion::Range> {
    use crate::compositor::motion::{Range, units2};
    if matches!(node.content, Content::Input { .. }) {
        return None;
    }
    let port = crate::clip::clip_box(node);
    let left = scroll.interest.x - port.x;
    let right = scroll.interest.right() - port.right();
    let (first_x, last_x) = if node.look.text.direction == crate::style::Direction::Rtl {
        (-right, -left)
    } else {
        (left, right)
    };
    let first_y = scroll.interest.y - port.y;
    let last_y = scroll.interest.bottom() - port.bottom();
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let ceil = |px: f32| (px * scale).ceil() / scale;
    let floor = |px: f32| (px * scale).floor() / scale;
    let logical = scroll.program_range();
    let mut recorded = Range {
        start: logical.clamp(units2((ceil(first_x), ceil(first_y)))),
        end: logical.clamp(units2((floor(last_x), floor(last_y)))),
    };
    if scroll.built_y().is_some() {
        // Paint records the full built vertical window. The list's exact
        // built bounds already limit the drawn offset on this axis.
        recorded.start.1 = logical.start.1;
        recorded.end.1 = logical.end.1;
    }
    Some(recorded)
}

/// The ids of the transforms, clips and effects in-place writes (`undo`)
/// changed, each list sorted and without repeats.
fn written_ids(undo: &[Undo], t: &mut Vec<u32>, c: &mut Vec<u32>, e: &mut Vec<u32>) {
    t.clear();
    c.clear();
    e.clear();
    for u in undo {
        match u {
            Undo::Transform(id, _) => t.push(*id),
            Undo::Clip(id, _) => c.push(*id),
            Undo::Effect(id, _) => e.push(*id),
        }
    }
    for ids in [t, c, e] {
        ids.sort_unstable();
        ids.dedup();
    }
}

/// Put back what an in-place write replaced.
fn restore<T: Default>(v: &mut [T], id: u32, old: Option<T>) {
    if let Some(slot) = usize::try_from(id).ok().and_then(|i| v.get_mut(i)) {
        *slot = old.unwrap_or_default();
    }
}

impl Painter {
    /// Record `frame` over `background`, `size` physical pixels at `scale`
    /// physical pixels per logical pixel, and say what changed since the
    /// last record as a commit (ADR-0015); with `resend`, the whole scene.
    ///
    /// Only the nodes the frame says changed since the last record are
    /// visited (ADR-0013), with the subtrees whose property state moved
    /// and the groups whose region holds them: a clean subtree is not
    /// walked, its chunks stand as kept. A frame rebuilt since (nodes came,
    /// went or moved) is walked whole, reusing every chunk whose input
    /// did not change.
    ///
    /// The commit is written into `commit` (one the renderer gave back,
    /// emptied), and each chunk recorded again into a display the renderer
    /// let go of: a repaint of what was painted before allocates nothing.
    #[expect(clippy::too_many_arguments, reason = "a frame, its target, and the commit to write")]
    pub fn record(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        size: (u32, u32),
        scale: f32,
        background: Color,
        resend: bool,
        commit: &mut Commit,
    ) {
        self.frame = self.frame.saturating_add(1);
        crate::layout::engine::attr::begin(crate::profile::Cause::UNKNOWN);
        let _recorded = crate::layout::engine::attr::Finish;
        self.stats = PaintStats::default();
        self.painted.clear();
        commit.clear();
        self.reclaim();
        let target = (size, scale, text.generation(), background);
        let log = frame.slot_changes.since(&mut self.read);
        // A failed record has consumed the slot log and may have moved
        // buffers out of the scene. Rebuild from the frame on its retry.
        let same = self.target.take() == Some(target) && !resend;
        match log {
            Since::Logged(log) if same => {
                if self.record_scroll_only(frame, log, commit) {
                    self.target = Some(target);
                    self.stats.chunks = self.scene.chunks.len();
                    return;
                }
                if log.iter().any(|c| !matches!(c, SlotChange::Changed { .. }))
                    || log.iter().any(|c| {
                        matches!(
                            c,
                            SlotChange::Changed {
                                interest_changed: true,
                                ..
                            }
                        )
                    })
                    || self.record_changes(frame, log, text, size, scale, commit).is_err()
                {
                    self.prepare_order_edit(frame, log, text);
                    self.record_ordered(frame, text, size, scale, background, commit, false);
                }
            }
            Since::Logged(_) | Since::Rebuilt | Since::FellBehind => {
                self.record_ordered(frame, text, size, scale, background, commit, true);
            }
        }
        if resend {
            commit.between(&Scene::default(), &self.scene);
        }
        #[cfg(test)]
        {
            self.stats.prop_writes = commit.properties.count();
        }
        self.stats.chunks = self.scene.chunks.len();
        self.target = Some(target);
    }

    /// Scroll-only writes preserve the hit table and every recording that
    /// still fits its interest band. Validate the entire log before editing.
    fn record_scroll_only(&mut self, frame: &Frame, log: &[SlotChange], commit: &mut Commit) -> bool {
        if log.is_empty()
            || self
                .blinkers
                .iter()
                .any(|&i| frame.node(i).is_some_and(|n| self.caret_changed(n)))
        {
            return false;
        }
        let mut writes = smallvec::SmallVec::<[(usize, ScrollNode); 4]>::new();
        for change in log {
            let SlotChange::Changed {
                slot,
                scroll_only: true,
                interest_changed: false,
                ..
            } = *change
            else {
                return false;
            };
            let Some(i) = frame.at_address(slot) else { return false };
            let Some(node) = frame.node(i) else { return false };
            let Some(scroll) = node.scroll(SIGHT) else { return false };
            let Some(at) = self
                .tables_work
                .scroller_of
                .get(i)
                .copied()
                .flatten()
                .and_then(|i| usize::try_from(i).ok())
            else {
                return false;
            };
            let Some(old) = self.compositing.scrollers.get(at) else {
                return false;
            };
            let previous = crate::layout::Scroll {
                max: old.max,
                start: old.start,
                end: old.end,
                thumb: old.thumb_color,
                generation: old.generation,
                ..scroll.with_built_y(old.built_y)
            };
            if old.slot != Some(slot)
                || old.user_scroll != scroll.user_scroll()
                || !previous.same_configuration(scroll)
                || matches!(node.content, Content::Input { .. })
                || matches!(node.look.effects.mask, Some(crate::style::MaskImage::ScrollFade(_)))
            {
                return false;
            }
            writes.push((
                at,
                ScrollNode {
                    offset: scroll.offset,
                    applied: scroll.applied,
                    pos: scroll.pos,
                    ..old.clone()
                },
            ));
        }
        let mut written = std::mem::take(&mut self.ids.0);
        written.clear();
        for (at, next) in writes {
            let props = &mut self.scene.properties;
            let mut content = *props.transform(next.content);
            content.scroll = next.applied;
            if put(&mut props.transforms, next.content, content).is_some() {
                written.push(next.content);
            }
            if let Some(thumb) = next.thumb {
                let mut transform = *props.transform(thumb.transform);
                transform.offset.1 = thumb.top.1 + thumb.travel * (next.offset.1 / next.max.1);
                if put(&mut props.transforms, thumb.transform, transform).is_some() {
                    written.push(thumb.transform);
                }
            }
            if self.compositing.scrollers.get(at) != Some(&next)
                && let Some(entry) = Arc::make_mut(&mut self.compositing.scrollers).get_mut(at)
            {
                *entry = next;
                commit.scroll_writes.extend(u32::try_from(at).ok());
            }
        }
        commit.properties.written(&self.scene.properties, (&written, &[], &[]));
        #[cfg(test)]
        {
            self.stats.prop_writes = commit.properties.count();
        }
        self.ids.0 = written;
        if !commit.scroll_writes.is_empty() {
            self.scene.compositing.scrollers.clone_from(&self.compositing.scrollers);
            commit.scrollers = Some(Arc::clone(&self.compositing.scrollers));
        }
        commit.size = self.scene.size;
        commit.scale = self.scene.scale;
        commit.background = self.scene.background;
        self.schedule_blink();
        true
    }

    /// A display to hold `want` items: one the renderer let go of
    /// ([`Pool::take`]), emptied, else a new one of that room.
    fn blank(&mut self, want: usize) -> Arc<Display> {
        match self.ready.take(want) {
            Some(mut d) => {
                let m = Arc::get_mut(&mut d);
                debug_assert!(m.is_some(), "the pool holds only displays nothing else shares");
                if let Some(m) = m {
                    m.renew();
                }
                d
            }
            None => Arc::new(Display::new(Vec::with_capacity(room_for(want)))),
        }
    }

    /// Keep `display`, which a chunk no longer shows, to record into once
    /// the renderer lets go of it.
    fn retire(&mut self, display: Arc<Display>) {
        self.retired.push(display);
    }

    /// Take back the displays the renderer let go of since the last record
    /// (it drew what replaced them), emptied at once so what their items
    /// held (an image) goes with them; those it still draws wait.
    ///
    /// A display keeps its room, so the chunk that takes it back records
    /// into it without allocating ([`Pool`]); one with a large room is cut
    /// to what it last held, and one no record took for [`AGE`] records is
    /// let go, so the pool holds what recent repaints use, within
    /// [`READY`] displays and [`READY_BYTES`], and [`LARGE`] large ones.
    /// Whether one is kept does not hang on where it sits among those
    /// retired: all those let go of are kept beside the small ones the
    /// renderer still draws.
    fn reclaim(&mut self) {
        self.ready.age();
        self.trim_recording();
        let mut freed = std::mem::take(&mut self.freed);
        freed.extend(self.retired.extract_if(.., |d| Arc::get_mut(d).is_some()));
        let waiting = self.retired.iter().fold(0_usize, |n, d| {
            let room = d.items.capacity();
            if large(room) {
                n
            } else {
                n.saturating_add(item_bytes(room))
            }
        });
        for mut d in freed.drain(..) {
            if let Some(m) = Arc::get_mut(&mut d) {
                let held = m.items.len();
                m.items.clear();
                if large(m.items.capacity()) && m.items.capacity() > held.saturating_mul(2).saturating_add(SLACK) {
                    m.items.shrink_to(held);
                }
                self.ready.keep(d, waiting);
            }
        }
        self.freed = freed;
    }

    /// One record passed: the scratch a chunk records into, when its room
    /// was large and past twice the most it held for [`AGE`] records, is
    /// cut to that.
    fn trim_recording(&mut self) {
        let room = self.recording.capacity();
        let peak = std::mem::take(&mut self.recording_peak);
        if large(room) && room > peak.saturating_mul(2).saturating_add(SLACK) {
            self.recording_wide = self.recording_wide.saturating_add(1);
            if self.recording_wide >= AGE {
                self.recording.shrink_to(peak);
                self.recording_wide = 0;
            }
        } else {
            self.recording_wide = 0;
        }
    }

    /// The scene as last recorded.
    #[must_use]
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// The mount the scroll container at `key`, of the component instance
    /// `owner`, is in the tables as last recorded ([`ScrollNode::instance`]):
    /// what the compositor's scroll for it must name to be taken in
    /// (ADR-0033); none when no such container is there.
    pub(crate) fn scroll_instance(&self, key: NodeKey, owner: Option<crate::reactive::OwnerId>) -> Option<u64> {
        self.scroll_instances.get(&(key, owner)).map(|mount| mount.instance)
    }

    /// Take in the scroll containers `frame` laid out, painted or not: one
    /// gone from it is unmounted, and one at its identity later is a new
    /// mount ([`ScrollNode::instance`]), though no paint saw the gap (a UI
    /// behind its input lays out each input's change). What the compositor
    /// moved the old one by then names a mount that is gone (ADR-0033).
    pub(crate) fn mount_scrollers(&mut self, frame: &crate::layout::Frame) {
        let same_epoch = std::mem::replace(&mut self.scroll_epoch, frame.epoch()) == frame.epoch();
        let changes = frame.slot_changes.since(&mut self.scroll_read);
        if same_epoch
            && matches!(changes, Since::Logged(log)
            if log.iter().all(|c| matches!(c, SlotChange::Changed { scroll_only: true, .. })))
        {
            return;
        }
        let mut was = std::mem::take(&mut self.scroll_instances);
        let mut now = std::mem::take(&mut self.scroll_spare);
        for (i, node) in frame.published_scrollers() {
            let identity = (NodeKey::of(node.id), crate::interact::owner_of(frame, i));
            let handle = frame.behaviour(i).and_then(|b| b.scroll);
            let mount = scroll_mount(&mut self.next_scroll, was.get(&identity), handle);
            now.insert(identity, mount);
        }
        for ((key, owner), previous) in &was {
            if let Some(handle) = previous.handle
                && now
                    .get(&(*key, *owner))
                    .is_none_or(|mount| mount.handle != Some(handle))
            {
                handle.unmounted(*key);
            }
        }
        was.clear();
        self.scroll_spare = was;
        self.scroll_instances = now;
    }

    fn prepare_order_edit(&mut self, frame: &Frame, changes: &[SlotChange], text: &mut TextSystem) {
        self.ids.0.clear();
        self.ids.1.clear();
        self.ids.2.clear();
        self.ordered_dirty.resize(frame.capacity_used(), 0);
        for &change in changes {
            let (previous_parent, removed) = match change {
                SlotChange::Removed { id, parent, .. } => (parent, Some(id)),
                SlotChange::Moved { previous_parent, .. } => (previous_parent, None),
                _ => (None, None),
            };
            if let Some(id) = removed {
                for role in [Role::Chunk, Role::Overlay, Role::Thumb] {
                    if let Some(kept) = self.chunks.remove(&ChunkId::new(key(id, role))) {
                        text.unpin(&kept.pieces);
                        self.retire(kept.display);
                    }
                }
                for role in [Role::Transform, Role::Content, Role::ThumbTransform, Role::Sticky] {
                    self.ids.0.extend(self.transforms.forget(key(id, role)));
                }
                for role in [Role::Effect, Role::ThumbEffect] {
                    self.ids.2.extend(self.effects.forget(key(id, role)));
                }
                self.ids.1.extend(self.clips.forget(key(id, Role::Clip)));
            }
            for slot in [Some(change.slot()), previous_parent].into_iter().flatten() {
                if let Some(i) = frame.at_address(slot) {
                    if matches!(
                        change,
                        SlotChange::Changed {
                            interest_changed: true,
                            ..
                        }
                    ) {
                        for (i, _) in frame.subtree(i) {
                            if let Some(mark) = self.ordered_dirty.get_mut(i) {
                                *mark = self.frame;
                            }
                        }
                    }
                    if let Some(mark) = self.ordered_dirty.get_mut(i) {
                        *mark = self.frame;
                    }
                    for a in frame.ancestors(i).skip(1) {
                        if self.region.get(a).copied().unwrap_or(false)
                            && let Some(mark) = self.ordered_dirty.get_mut(a)
                        {
                            *mark = self.frame;
                        }
                    }
                }
            }
        }
    }

    /// Materialize the renderer's order from the frame links. On an edit,
    /// only dirty entries and affected descendants go through recording.
    #[expect(
        clippy::too_many_arguments,
        reason = "the target and whether it needs a full recording"
    )]
    fn record_ordered(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        size: (u32, u32),
        scale: f32,
        background: Color,
        commit: &mut Commit,
        whole: bool,
    ) {
        let now = self.frame;
        // Into the buffers of the scene the last whole record replaced.
        let mut chunks = std::mem::take(&mut self.spare_chunks);
        chunks.clear();
        let mut scene = Scene {
            size,
            scale,
            background: Some(background),
            properties: Properties {
                transforms: Vec::new(),
                clips: Vec::new(),
                effects: Vec::new(),
            },
            chunks,
            compositing: self.compositing.clone(),
        };
        let mut props = self.spare_props.take().unwrap_or_default();
        if whole {
            // As `Properties::default`: the roots alone.
            props.transforms.clear();
            props.transforms.push(TransformNode::default());
            props.clips.clear();
            props.clips.push(ClipNode::default());
            props.effects.clear();
            props.effects.push(EffectNode::default());
        } else {
            props.transforms.clone_from(&self.scene.properties.transforms);
            props.clips.clone_from(&self.scene.properties.clips);
            props.effects.clone_from(&self.scene.properties.effects);
            for id in self.ids.0.drain(..) {
                put(&mut props.transforms, id, TransformNode::default());
            }
            for id in self.ids.1.drain(..) {
                put(&mut props.clips, id, ClipNode::default());
            }
            for id in self.ids.2.drain(..) {
                put(&mut props.effects, id, EffectNode::default());
            }
            for was in self.compositing.scrollers.iter() {
                let retired = was
                    .slot
                    .and_then(|slot| frame.at_address(slot))
                    .and_then(|i| frame.node(i))
                    .is_none_or(|node| node.scroll(SIGHT).is_none());
                if retired {
                    put(&mut props.transforms, was.content, TransformNode::default());
                }
            }
        }
        let n = frame.capacity_used();
        if whole {
            self.placed.clear();
            self.chunk_of.clear();
            self.overlay_of.clear();
            self.region.clear();
        }
        self.placed.resize(n, Placed::default());
        self.rewrite_seen.resize(n, 0);
        self.changed_parent.resize(n, false);
        self.chunk_of.resize(n, None);
        self.thumb_of.clear();
        self.thumb_of.resize(n, None);
        self.overlay_of.resize(n, None);
        // Nodes whose overlay paints once their subtree has.
        let mut over: Vec<(usize, Placed, Option<usize>, bool)> = Vec::new();
        self.region.resize(n, false);
        // The focused inputs first: their carets' blink is known before
        // their chunks are recorded.
        self.blinkers.clear();
        self.blinkers.extend(frame.published_blinkers());
        self.follow_caret(frame);
        self.thumb_nodes.clear();
        let mut thumbs: Vec<usize> = Vec::new();
        let generation = text.generation();
        let mut layer = 0;
        let mut tables = self.begin_tables(frame);
        for (sequence, (i, node)) in frame.published_entries().enumerate() {
            // A check's paint can be given up every so many nodes, so no
            // slice of it is a whole paint (ADR-0028, ADR-0034 S10). What
            // it recorded is its own painter's, dropped with it.
            if sequence % CANCEL_EVERY == 0 {
                crate::engine::cancel_point();
            }
            self.overlays(frame, &mut over, Some(i), &mut scene, scale, generation, text);
            let node_layer = frame.layer_number(node);
            if node_layer != layer {
                // A layer's thumbs paint over all of it.
                self.thumbs(
                    frame,
                    &thumbs,
                    &mut scene.chunks,
                    size,
                    &mut Writes {
                        props: &mut props,
                        undo: None,
                    },
                    scale,
                    true,
                );
                thumbs.clear();
                layer = node_layer;
            }
            let inherited = node
                .parent
                .and_then(|p| self.changed_parent.get(p))
                .copied()
                .unwrap_or(false);
            let attempted = self.rewrite_seen.get(i) == Some(&now);
            let dirty = whole
                || inherited
                || attempted
                || self.ordered_dirty.get(i) == Some(&now)
                || (is_blinker(node) && self.caret_changed(node));
            let was = self.placed.get(i).copied().unwrap_or_default();
            let up = node.parent.and_then(|p| self.placed.get(p).copied()).unwrap_or(Placed {
                snap: true,
                ..Placed::default()
            });
            let p = if dirty {
                self.stats.visited = self.stats.visited.saturating_add(1);
                if let Some(region) = self.region.get_mut(i) {
                    *region = false;
                }
                self.place(
                    frame,
                    node,
                    i,
                    up,
                    &mut Writes {
                        props: &mut props,
                        undo: None,
                    },
                    scale,
                )
            } else {
                was
            };
            if let Some(changed) = self.changed_parent.get_mut(i) {
                *changed = p != was || attempted;
            }
            if let Some(slot) = self.placed.get_mut(i) {
                *slot = p;
            }
            self.table_entry(frame, i, node, scale, &mut tables);
            if has_thumb(node) {
                thumbs.push(i);
            }
            let chunk = if dirty {
                let display = self.chunk(frame, node, Role::Chunk, p.snap, p.space, scale, generation, text);
                (!display.items.is_empty()).then_some(Chunk {
                    id: ChunkId::new(key(node.id, Role::Chunk)),
                    state: p.state(),
                    display,
                })
            } else {
                self.chunk_of
                    .get(i)
                    .copied()
                    .flatten()
                    .and_then(|at| self.scene.chunks.get(at))
                    .cloned()
            };
            if let Some(c) = self.chunk_of.get_mut(i) {
                *c = chunk.as_ref().map(|_| scene.chunks.len());
            }
            scene.chunks.extend(chunk);
            if has_overlay(node) {
                over.push((i, p, frame.after_subtree_of(i), dirty));
            } else if let Some(at) = self.overlay_of.get_mut(i) {
                *at = None;
            }
        }
        self.overlays(frame, &mut over, None, &mut scene, scale, generation, text);
        self.thumbs(
            frame,
            &thumbs,
            &mut scene.chunks,
            size,
            &mut Writes {
                props: &mut props,
                undo: None,
            },
            scale,
            true,
        );
        self.finish_tables(frame, text, scale, generation, tables);
        self.keep_compositing();
        self.keep_sticky(frame);
        scene.compositing = self.compositing.clone();
        // What left the frame lets go of its text and ids, and its display
        // is kept to record into.
        // Every insert of the record is behind: the table's room now is
        // the most it will hold until the next record grows it.
        self.chunk_room = self.chunk_room.max(self.chunks.capacity());
        if whole {
            let mut gone = std::mem::take(&mut self.gone);
            self.chunks.retain(|_, r| {
                let keep = r.seen == now;
                if !keep {
                    text.unpin(&r.pieces);
                    gone.push(Arc::clone(&r.display));
                }
                keep
            });
            for d in gone.drain(..) {
                self.retire(d);
            }
            self.gone = gone;
            self.transforms.sweep(now);
            self.clips.sweep(now);
            self.effects.sweep(now);
        }
        props.transforms.resize(self.transforms.len(), TransformNode::default());
        props.clips.resize(self.clips.len(), ClipNode::default());
        props.effects.resize(self.effects.len(), EffectNode::default());
        scene.properties = props;
        self.schedule_blink();
        commit.between(&self.scene, &scene);
        let Scene {
            mut chunks, properties, ..
        } = std::mem::replace(&mut self.scene, scene);
        // Emptied now: a display it held goes back to the pool as soon as
        // the renderer lets go of it.
        chunks.clear();
        self.spare_chunks = chunks;
        self.spare_props = Some(properties);
    }

    /// Record in place what `log` says changed since the last record: each
    /// such node's property entries and chunk, the subtrees whose property
    /// state moved with them, the groups whose region holds them, and the
    /// inputs whose caret blinked. `Err` leaves the scene as it was.
    fn record_changes(
        &mut self,
        frame: &Frame,
        log: &[SlotChange],
        text: &mut TextSystem,
        size: (u32, u32),
        scale: f32,
        commit: &mut Commit,
    ) -> Result<(), Whole> {
        let generation = text.generation();
        // The blink as of this frame, before any caret is recorded (focus
        // that moved records it all again, and follows it there).
        self.follow_caret(frame);
        let mut work = std::mem::take(&mut self.work);
        work.clear();
        for c in log {
            let Some(i) = frame.at_address(c.slot()) else { continue };
            work.push(i);
            // A group whose region is its subtree's holds what moved in it.
            for a in frame.ancestors(i).skip(1) {
                if self.region.get(a).copied().unwrap_or(false) {
                    work.push(a);
                }
            }
        }
        for &b in &self.blinkers {
            if frame.node(b).is_some_and(|n| self.caret_changed(n)) {
                work.push(b);
            }
        }
        work.sort_unstable_by_key(|&i| (frame.ancestors(i).count(), i));
        work.dedup();
        self.table_visit.clear();
        let mut undo = std::mem::take(&mut self.undo);
        undo.clear();
        let mut rewritten = std::mem::take(&mut self.rewritten);
        rewritten.clear();
        // Out while the nodes write it, an empty one (no roots: nothing
        // allocated) in its place.
        let mut props = std::mem::replace(
            &mut self.scene.properties,
            Properties {
                transforms: Vec::new(),
                clips: Vec::new(),
                effects: Vec::new(),
            },
        );
        let result = self.rewrite(
            frame,
            &work,
            &mut props,
            &mut undo,
            &mut rewritten,
            text,
            generation,
            size,
            scale,
        );
        self.scene.properties = props;
        self.work = work;
        let out = match result {
            Ok(compositing) => {
                for (at, chunk) in rewritten.drain(..) {
                    if let Some(slot) = self.scene.chunks.get_mut(at) {
                        *slot = chunk.clone();
                    }
                    commit.chunks.push(chunk);
                }
                let props = &mut self.scene.properties;
                props.transforms.resize(
                    self.transforms.len().max(props.transforms.len()),
                    TransformNode::default(),
                );
                props
                    .clips
                    .resize(self.clips.len().max(props.clips.len()), ClipNode::default());
                props
                    .effects
                    .resize(self.effects.len().max(props.effects.len()), EffectNode::default());
                let (t, c, e) = &mut self.ids;
                written_ids(&undo, t, c, e);
                commit.properties.written(props, (t, c, e));
                let before = self.compositing.clone();
                if compositing {
                    // The entries of the nodes visited, made again and
                    // written where they are; a walk of the whole frame
                    // only for a change the patch cannot make alone.
                    let visit = std::mem::take(&mut self.table_visit);
                    let patched = self.patch_tables(frame, &visit, scale);
                    self.table_visit = visit;
                    if !patched {
                        self.tables(frame, text, scale, generation);
                        self.keep_compositing();
                    }
                    self.scene.compositing = self.compositing.clone();
                } else {
                    for &i in &self.work {
                        let Some(node) = frame.node(i) else { continue };
                        if !matches!(node.content, Content::Drawn(_)) {
                            continue;
                        }
                        let key = NodeKey::of(node.id);
                        let next = shown_drawing(node).filter(|_| frame.takes_pointer(i));
                        if self.compositing.drawings.get(&key) != next.as_ref() {
                            let table = Arc::make_mut(&mut self.compositing.drawings);
                            if let Some(entry) = next {
                                table.insert(key, entry);
                            } else {
                                table.remove(&key);
                            }
                        }
                    }
                    if !Arc::ptr_eq(&before.drawings, &self.compositing.drawings) {
                        self.scene.compositing.drawings = self.compositing.drawings.clone();
                    }
                }
                self.keep_sticky(frame);
                self.scene.compositing.sticky.clone_from(&self.compositing.sticky);
                self.schedule_blink();
                commit.tables(&self.scene, &before);
                Ok(())
            }
            Err(whole) => {
                // Put back what was written in place: the whole record
                // compares with the scene as committed.
                commit.chunks.clear();
                let props = &mut self.scene.properties;
                for u in undo.drain(..).rev() {
                    match u {
                        Undo::Transform(id, old) => restore(&mut props.transforms, id, old),
                        Undo::Clip(id, old) => restore(&mut props.clips, id, old),
                        Undo::Effect(id, old) => restore(&mut props.effects, id, old),
                    }
                }
                Err(whole)
            }
        };
        rewritten.clear();
        self.rewritten = rewritten;
        undo.clear();
        self.undo = undo;
        out
    }

    /// Place and record the nodes of `work` (ascending) and the subtrees
    /// whose property state moved: the chunks to write into the scene (at
    /// their place in it), and whether the compositor's tables changed.
    #[expect(clippy::too_many_arguments, reason = "what a record reads")]
    fn rewrite(
        &mut self,
        frame: &Frame,
        work: &[usize],
        props: &mut Properties,
        undo: &mut Vec<Undo>,
        chunks: &mut Vec<(usize, Chunk)>,
        text: &mut TextSystem,
        generation: u64,
        size: (u32, u32),
        scale: f32,
    ) -> Result<bool, Whole> {
        let mut thumbs = std::mem::take(&mut self.thumb_work);
        thumbs.clear();
        let result = self
            .rewrite_nodes(frame, work, props, undo, chunks, &mut thumbs, text, generation, scale)
            .and_then(|compositing| {
                self.rewrite_thumbs(frame, &thumbs, props, undo, chunks, size, scale)?;
                Ok(compositing)
            });
        self.thumb_work = thumbs;
        result
    }

    /// The thumbs of the scroll containers `rewrite` visited, at their
    /// places. Sized as the frame: a thumb's region is clipped to it.
    #[expect(clippy::too_many_arguments, reason = "what a record reads")]
    fn rewrite_thumbs(
        &mut self,
        frame: &Frame,
        thumbs: &[usize],
        props: &mut Properties,
        undo: &mut Vec<Undo>,
        chunks: &mut Vec<(usize, Chunk)>,
        size: (u32, u32),
        scale: f32,
    ) -> Result<(), Whole> {
        if thumbs.is_empty() {
            return Ok(());
        }
        let mut recorded = std::mem::take(&mut self.thumb_chunks);
        recorded.clear();
        self.thumbs(
            frame,
            thumbs,
            &mut recorded,
            size,
            &mut Writes {
                props,
                undo: Some(undo),
            },
            scale,
            false,
        );
        let mut out = Ok(());
        for (&i, chunk) in thumbs.iter().zip(recorded.drain(..)) {
            let Some(c) = self.thumb_of.get(i).copied().flatten() else {
                out = Err(Whole);
                break;
            };
            let kept = self.scene.chunks.get(c);
            if kept.is_none_or(|k| k.state != chunk.state || !Arc::ptr_eq(&k.display, &chunk.display)) {
                chunks.push((c, chunk));
            }
        }
        recorded.clear();
        self.thumb_chunks = recorded;
        out
    }

    /// The nodes `rewrite` visits: their chunks into `chunks`, the scroll
    /// containers among them into `thumbs`; whether the compositor's tables
    /// changed.
    #[expect(clippy::too_many_arguments, reason = "what a record reads")]
    fn rewrite_nodes(
        &mut self,
        frame: &Frame,
        work: &[usize],
        props: &mut Properties,
        undo: &mut Vec<Undo>,
        chunks: &mut Vec<(usize, Chunk)>,
        thumbs: &mut Vec<usize>,
        text: &mut TextSystem,
        generation: u64,
        scale: f32,
    ) -> Result<bool, Whole> {
        let mut compositing = false;
        let mut next = work.iter().copied();
        let mut descendants = None;
        let mut end = None;
        self.rewrite_seen.resize(frame.capacity_used(), 0);
        loop {
            let within = descendants.is_some();
            let Some(i) = descendants.take().or_else(|| next.next()) else {
                break;
            };
            if within {
                descendants = frame.next_of(i).filter(|&after| Some(after) != end);
            }
            let Some(seen) = self.rewrite_seen.get_mut(i) else {
                return Err(Whole);
            };
            if *seen == self.frame {
                continue;
            }
            *seen = self.frame;
            let Some(node) = frame.node(i) else {
                return Err(Whole);
            };
            self.stats.visited = self.stats.visited.saturating_add(1);
            self.table_visit.push(i);
            let up = node.parent.and_then(|p| self.placed.get(p).copied()).unwrap_or(Placed {
                snap: true,
                ..Placed::default()
            });
            let was = self.placed.get(i).copied().unwrap_or_default();
            let p = self.place(
                frame,
                node,
                i,
                up,
                &mut Writes {
                    props: &mut *props,
                    undo: Some(&mut *undo),
                },
                scale,
            );
            if p != was {
                // What its subtree paints under moved with it.
                if !within {
                    end = frame.after_subtree_of(i);
                    descendants = frame.next_of(i).filter(|&after| Some(after) != end);
                }
                compositing = true;
            }
            if let Some(slot) = self.placed.get_mut(i) {
                *slot = p;
            }
            if is_blinker(node) != self.blinkers.contains(&i)
                || has_thumb(node) != self.thumb_of.get(i).is_some_and(Option::is_some)
                || has_overlay(node) != self.overlay_of.get(i).is_some_and(Option::is_some)
            {
                return Err(Whole);
            }
            compositing |= p.mixed_grid
                || was.mixed_grid
                || node.scroll(SIGHT).is_some()
                || node.moving.is_some()
                || self.hit_changed(frame, i, node)
                || self.text_changed(frame, i, node);
            if has_thumb(node) {
                thumbs.push(i);
            }
            if let Some(c) = self.overlay_of.get(i).copied().flatten() {
                let chunk = Chunk {
                    id: ChunkId::new(key(node.id, Role::Overlay)),
                    state: p.over_state(),
                    display: self.chunk(frame, node, Role::Overlay, p.snap, p.space, scale, generation, text),
                };
                let kept = self.scene.chunks.get(c);
                if kept.is_none_or(|k| k.state != chunk.state || !Arc::ptr_eq(&k.display, &chunk.display)) {
                    chunks.push((c, chunk));
                }
            }
            let display = self.chunk(frame, node, Role::Chunk, p.snap, p.space, scale, generation, text);
            match (self.chunk_of.get(i).copied().flatten(), display.items.is_empty()) {
                (Some(c), false) => {
                    let chunk = Chunk {
                        id: ChunkId::new(key(node.id, Role::Chunk)),
                        state: p.state(),
                        display,
                    };
                    let kept = self.scene.chunks.get(c);
                    if kept.is_none_or(|k| k.state != chunk.state || !Arc::ptr_eq(&k.display, &chunk.display)) {
                        chunks.push((c, chunk));
                    }
                }
                (None, true) => {}
                _ => return Err(Whole),
            }
        }
        // A layer's dismiss policy changed in place: what every press does
        // to the window changes with it (`Compositing::dismiss_open`).
        compositing |= frame.dismissable_open() != self.tables_work.dismiss_open;
        Ok(compositing)
    }

    /// Whether node `i`'s input geometry or cursor changed.
    fn hit_changed(&self, frame: &Frame, i: usize, node: &FrameNode) -> bool {
        let takes = frame.takes_pointer(i);
        self.modal_regions.binary_search(&i).is_ok()
            != crate::layer::shown_policy(frame, i).is_some_and(|l| l.is_modal())
            || takes.then(|| hit_box(node)) != self.hit_rect.get(i).copied().flatten()
            || !takes && self.recipient_changed(frame, i, node)
            || Pointer {
                cursor: self.cursor_at(frame, i, node),
                window: self.window_at(frame, i, node),
            } != self.pointer_of.get(i).copied().unwrap_or_default()
    }

    // The rewrite already compares placed transform IDs, and text_changed
    // checks text even when this box stays the same.
    fn recipient_changed(&self, frame: &Frame, i: usize, node: &FrameNode) -> bool {
        let was = RecipientGeometry::find(&self.compositing.recipients, NodeKey::of(node.id));
        if receives_geometry(frame, i, node) {
            was.is_none_or(|r| r.rect != node.space(SIGHT) || r.target.owner != crate::interact::owner_of(frame, i))
        } else {
            was.is_some()
        }
    }

    /// The cursor node `i` shows: its own, or its parent's as the last
    /// tables had it, or over text a drag selects, with neither, the text
    /// one. A node whose own cursor changed is visited, so its tables are
    /// made again, and every node under it resolved afresh.
    fn cursor_at(&self, frame: &Frame, i: usize, node: &FrameNode) -> Option<crate::style::Cursor> {
        let own = frame.behaviour(i);
        let read = own.is_some_and(|b| b.selects.is_some()) && matches!(node.content, Content::Text { .. });
        own.and_then(|b| b.cursor)
            .or_else(|| node.parent.and_then(|q| self.pointer_of.get(q)?.cursor))
            .or(read.then_some(crate::style::Cursor::Text))
    }

    /// What a press on node `i` does to the window (WINDOW-DRAG, D464):
    /// `App` when it handles presses ([`crate::interact::handles_presses`],
    /// a disabled one too), `Drag` when it is marked
    /// ([`crate::Div::window_drag`]), else its parent's as the last tables
    /// had it. A layer's root has no parent in the frame, so a layer never
    /// inherits the mark of the node it is anchored in. A node whose own
    /// answer changed is visited, so every node under it is resolved
    /// afresh, as [`Self::cursor_at`].
    fn window_at(&self, frame: &Frame, i: usize, node: &FrameNode) -> WindowPart {
        let scrolls = node.scroll(SIGHT).is_some_and(|s| {
            let (x, y) = s.user_scroll();
            x || y
        });
        match frame.behaviour(i) {
            Some(b) if crate::interact::handles_presses(b, scrolls) => WindowPart::App,
            Some(b) if b.window_drag => WindowPart::Drag,
            _ => node
                .parent
                .and_then(|q| self.pointer_of.get(q))
                .map(|p| p.window)
                .unwrap_or_default(),
        }
    }

    /// Whether the text node `i`'s box shows input changed
    /// ([`ShownText`]).
    fn text_changed(&self, frame: &Frame, i: usize, node: &FrameNode) -> bool {
        let was = self.shown_text.get(i).and_then(Option::as_deref);
        if frame.takes_pointer(i) || receives_geometry(frame, i, node) {
            let content = self.placed.get(i).map_or(0, |p| p.content);
            !shows_text(frame, i, node, content, was)
        } else {
            was.is_some()
        }
    }

    /// Whether `node`'s caret shows otherwise than its overlay chunk, the
    /// one that draws it, recorded it. (Its box chunk draws none of the
    /// content and keeps through a blink, so what it holds of the caret is
    /// as old as its own last recording, not the caret drawn.)
    fn caret_changed(&self, node: &FrameNode) -> bool {
        let id = ChunkId::new(key(node.id, Role::Overlay));
        self.chunks.get(&id).is_some_and(
            |r| matches!(&r.input, Input::Node { caret, .. } if *caret != caret_on(node, self.caret.clock)),
        )
    }

    /// The compositor's tables of the whole frame: scroll containers (with
    /// their thumbs), the boxes it hit-tests, the nodes it moves.
    /// Made into [`Self::tables_work`], which [`Self::keep_compositing`]
    /// keeps.
    fn tables(&mut self, frame: &Frame, text: &mut TextSystem, scale: f32, generation: u64) {
        let mut recording = self.begin_tables(frame);
        for (i, node) in frame.published_entries() {
            self.table_entry(frame, i, node, scale, &mut recording);
        }
        self.finish_tables(frame, text, scale, generation, recording);
    }

    /// Make again the table entries of the nodes `visited` (all a record in
    /// place visited, the subtrees whose placement moved included) and write
    /// each where it is, in place of [`Self::tables`]'s walk of the whole
    /// frame: `O(visited)`, besides copying a changed table (each is shared
    /// with the compositor, so one changed is a new allocation). The hit
    /// index is made from the one before, only the spaces of the boxes
    /// written packed again ([`crate::clip::HitIndex::rebuilt`]).
    ///
    /// A change that moves another node's entry, or adds or takes one, is
    /// the walk's (false: nothing is written): a node's cursor, component
    /// instance, wheel routing or scroll container (its subtree inherits
    /// them), a box that comes to take the pointer or stops, a scroll
    /// container or moving node that comes or goes or changes how its
    /// subtree routes the wheel, a text that comes or goes, a modal layer, a
    /// box's target or modal floor (the reach index), and a motion with
    /// destination recordings in flight (they record whole subtrees). Each
    /// entry is made by [`Self::entry`], the walk's own rule (class 26: one
    /// path to one judgement); the cold check compares the tables with a
    /// cold walk's, by value ([`scene_differs`]).
    fn patch_tables(&mut self, frame: &Frame, visited: &[usize], scale: f32) -> bool {
        let mut patch = std::mem::take(&mut self.patch);
        patch.clear();
        let ok = self.gather_patch(frame, visited, scale, &mut patch);
        if ok {
            self.apply_patch(&mut patch);
        }
        patch.clear();
        self.patch = patch;
        ok
    }

    /// The entries [`Self::patch_tables`] writes, into `patch`; false when
    /// only a walk makes the change.
    fn gather_patch(&self, frame: &Frame, visited: &[usize], scale: f32, patch: &mut TablePatch) -> bool {
        let work = &self.tables_work;
        let c = &self.compositing;
        // A moving node's destination recordings and phases are made by the
        // walk alone (`record_endpoints`): a node visited in a grid root's
        // subtree, or above one, changes what they read. Only the nodes
        // visited are looked at, not every moving node (review r1 P2): a
        // grid that comes or goes is a moving node's own change, so it is
        // visited (`GridChange::of` reads the node alone).
        if !work.ends_near.is_empty() {
            #[cfg(any(test, feature = "testing"))]
            ENDPOINT_CHECKS.with(|n| {
                n.set(n.get().saturating_add(u64::try_from(visited.len()).unwrap_or(u64::MAX)));
            });
            if visited.iter().any(|&i| work.ends_near.get(i).copied().unwrap_or(true)) {
                return false;
            }
        }
        // The modal layers the last walk had, at its floor.
        let mut regions = 0_usize;
        let mut floor = 0;
        for (i, layer) in frame.modal_regions() {
            if self.modal_regions.binary_search(&i).is_err() {
                return false;
            }
            regions = regions.saturating_add(1);
            floor = floor.max(layer);
        }
        if regions != self.modal_regions.len() || floor != work.floor {
            return false;
        }
        // A layer a press outside dismisses that opened or closed, or whose
        // policy changed, changes what every press does to the window.
        if frame.dismissable_open() != work.dismiss_open {
            return false;
        }
        for &i in visited {
            let Some(node) = frame.node(i) else { return false };
            let own = work.scroller_of.get(i).copied().flatten();
            let was = self.shown_text.get(i).cloned().flatten();
            let entry = self.entry(frame, i, node, scale, floor, work, &c.scrollers, own, was);
            let inherits_alike = self.pointer_of.get(i) == Some(&entry.pointer())
                && work.instance_of.get(i) == Some(&entry.instance)
                && work.wheel_below.get(i) == Some(&entry.routes_wheel)
                && work.scroller_of.get(i) == Some(&entry.within)
                && work.above.get(i) == Some(&entry.above);
            if !inherits_alike {
                return false;
            }
            let key = NodeKey::of(node.id);
            // Its hit box (and the text it shows), where the walk put it.
            let hit_at = work.hit_of.get(i).copied().flatten();
            match (&entry.hit, hit_at) {
                (None, None) => {}
                (Some(h), Some(at)) => {
                    let Some(old) = usize::try_from(at).ok().and_then(|at| c.hits.get(at)) else {
                        return false;
                    };
                    if (old.target, old.below_modal) != (h.target, h.below_modal) {
                        return false;
                    }
                    if old != h {
                        patch.hits.push((at, *h));
                    }
                    let shown = c.texts.binary_search_by_key(&at, |t| t.0).ok();
                    match (&entry.text, shown.and_then(|t| c.texts.get(t))) {
                        (None, None) => {}
                        (Some(t), Some(old)) => {
                            if !Arc::ptr_eq(t, &old.1) {
                                patch.texts.push((at, Arc::clone(t)));
                            }
                        }
                        _ => return false,
                    }
                }
                _ => return false,
            }
            // Its geometry, when it receives input through a box it lets
            // the pointer through.
            match (&entry.recipient, RecipientGeometry::find(&c.recipients, key)) {
                (None, None) => {}
                (Some(r), Some(old)) => {
                    if old != r {
                        patch.recipients.push(r.clone());
                    }
                }
                _ => return false,
            }
            // Its scroll container, the same mount, routing alike.
            let was_scroller = own
                .and_then(|at| c.scrollers.get(usize::try_from(at).ok()?))
                .filter(|s| s.key == key);
            match (entry.scroll, was_scroller) {
                (None, None) => {}
                (Some(mut s), Some(old)) => {
                    let Some(mount) = self.scroll_instances.get(&s.identity) else {
                        return false;
                    };
                    if mount.handle != s.handle {
                        return false;
                    }
                    s.node.instance = mount.instance;
                    s.node.thumb = self.thumb_nodes.get(&key).copied();
                    let routing = |n: &ScrollNode| {
                        (
                            n.key,
                            n.owner,
                            n.slot,
                            n.instance,
                            n.parent,
                            n.wheel,
                            n.wheel_above,
                            n.below_modal,
                        )
                    };
                    if routing(old) != routing(&s.node) {
                        return false;
                    }
                    if *old != s.node
                        && let Some(at) = own.and_then(|at| usize::try_from(at).ok())
                    {
                        patch.scrollers.push((at, s.node));
                    }
                }
                _ => return false,
            }
            // Its motion, with no destination recordings.
            let moving_at = work.moving_of.get(i).copied().flatten();
            match (entry.moving, moving_at) {
                (None, None) => {}
                (Some((m, None)), Some(at)) => {
                    let at = usize::try_from(at).unwrap_or(usize::MAX);
                    let Some(old) = c.moving.get(at).filter(|old| old.key == key) else {
                        return false;
                    };
                    if *old != m {
                        patch.moving.push((at, m));
                    }
                }
                _ => return false,
            }
            if c.drawings.get(&key) != entry.drawing.as_ref() {
                patch.drawings.push((key, entry.drawing));
            }
            patch.nodes.push((i, entry.hit_box, entry.text));
        }
        true
    }

    /// Write what [`Self::gather_patch`] gathered: each table that changed
    /// a new `Arc`, the hit index made from the one before.
    fn apply_patch(&mut self, patch: &mut TablePatch) {
        #[cfg(test)]
        if BROKEN_PATCH.with(std::cell::Cell::get) {
            // The broken variant the cold referee must catch: a box that
            // moved keeps its old entry.
            patch.hits.pop();
        }
        let c = &mut self.compositing;
        if !patch.hits.is_empty() {
            let hits = Arc::make_mut(&mut c.hits);
            let mut changed = Vec::with_capacity(patch.hits.len());
            for (at, h) in patch.hits.drain(..) {
                if let Some(slot) = usize::try_from(at).ok().and_then(|at| hits.get_mut(at)) {
                    *slot = h;
                    changed.push(at);
                }
            }
            // Only the spaces of the boxes written are packed again.
            c.hit_index = crate::layout::index_step(|| Arc::new(c.hit_index.rebuilt(&c.hits, Some(&changed))));
        }
        if !patch.texts.is_empty() {
            let texts = Arc::make_mut(&mut c.texts);
            for (at, t) in patch.texts.drain(..) {
                if let Ok(k) = texts.binary_search_by_key(&at, |e| e.0)
                    && let Some(slot) = texts.get_mut(k)
                {
                    slot.1 = t;
                }
            }
        }
        if !patch.recipients.is_empty() {
            let table = Arc::make_mut(&mut c.recipients);
            for r in patch.recipients.drain(..) {
                if let Ok(k) = table.binary_search_by_key(&r.target.key, |e| e.target.key)
                    && let Some(slot) = table.get_mut(k)
                {
                    *slot = r;
                }
            }
        }
        if !patch.scrollers.is_empty() {
            let table = Arc::make_mut(&mut c.scrollers);
            for (at, s) in patch.scrollers.drain(..) {
                if let Some(slot) = table.get_mut(at) {
                    *slot = s;
                }
            }
        }
        if !patch.moving.is_empty() {
            let table = Arc::make_mut(&mut c.moving);
            for (at, m) in patch.moving.drain(..) {
                if let Some(slot) = table.get_mut(at) {
                    *slot = m;
                }
            }
        }
        if !patch.drawings.is_empty() {
            let table = Arc::make_mut(&mut c.drawings);
            for (key, d) in patch.drawings.drain(..) {
                match d {
                    Some(d) => {
                        table.insert(key, d);
                    }
                    None => {
                        table.remove(&key);
                    }
                }
            }
        }
        for (i, hit_box, text) in patch.nodes.drain(..) {
            if let Some(at) = self.hit_rect.get_mut(i) {
                *at = hit_box;
            }
            if let Some(at) = self.shown_text.get_mut(i) {
                *at = text;
            }
        }
    }

    fn begin_tables(&mut self, frame: &Frame) -> TableRecording {
        #[cfg(test)]
        {
            self.stats.table_walks = self.stats.table_walks.saturating_add(1);
        }
        #[cfg(any(test, feature = "testing"))]
        TABLE_WALKS.with(|n| n.set(n.get().saturating_add(1)));
        // Last record's buffers, emptied: nothing of its tables is read.
        let mut work = std::mem::take(&mut self.tables_work);
        let TablesWork {
            scrollers,
            hits,
            recipients,
            moving,
            scroller_of,
            wheel_below,
            instance_of,
            hit_of,
            moving_of,
            above,
            floor: _,
            dismiss_open: _,
            grids,
            ends_near,
            drawings,
        } = &mut work;
        scrollers.clear();
        hits.clear();
        recipients.clear();
        moving.clear();
        grids.clear();
        ends_near.clear();
        drawings.clear();
        hit_of.clear();
        moving_of.clear();
        above.clear();
        // The scroll container each node is in, itself when it is one.
        scroller_of.clear();
        // Whether a wheel handler is on the node or on an ancestor below
        // its scroll container (the container itself excluded).
        wheel_below.clear();
        // The component instance whose output each node is in (the nearest
        // marked root above it, itself included): the node's identity, with
        // its path, which a wheel the UI is handed names.
        instance_of.clear();
        let was = std::mem::take(&mut self.scroll_instances);
        std::mem::swap(&mut self.scroll_instances, &mut self.scroll_spare);
        self.scroll_instances.clear();
        self.hit_rect.clear();
        self.pointer_of.clear();
        std::mem::swap(&mut self.shown_text, &mut self.shown_text_was);
        self.shown_text.clear();
        self.texts.clear();
        // Below the top modal layer the wheel scrolls nothing (ADR-0024):
        // a window-sized hit in no scroll container, under that layer.
        self.modal_regions.clear();
        let mut floor = 0;
        for (i, layer) in frame.modal_regions() {
            self.modal_regions.push(i);
            floor = floor.max(layer);
        }
        self.modal_regions.sort_unstable();
        // One entry a node each: sized once for the frame, not doubled up
        // to it (the shown text's buffer is the other of a pair that swaps,
        // and may come back smaller than the nodes).
        let n = frame.capacity_used();
        self.pointer_of.resize(n, Pointer::default());
        self.hit_rect.resize(n, None);
        self.shown_text.resize(n, None);
        instance_of.resize(n, None);
        wheel_below.resize(n, false);
        scroller_of.resize(n, None);
        hit_of.resize(n, None);
        moving_of.resize(n, None);
        above.resize(n, None);
        work.floor = floor;
        work.dismiss_open = frame.dismissable_open();
        TableRecording { work, was, floor }
    }

    /// What node `i` puts in the compositor's tables: the one rule the
    /// walk ([`Self::table_entry`]) and the patch ([`Self::patch_tables`])
    /// both read. Its parent's resolved state is read from `work` (a walk
    /// resolves parents first; a patch reads the last walk's, which holds
    /// while no node it visits changes what its subtree inherits), the
    /// scroll container around it from `scrollers`, at the modal `floor`.
    /// `was` is the text its box showed in the last tables, kept while it
    /// shows the same. A scroll container's instance (its mount) and its
    /// thumb are its caller's to fill.
    #[expect(clippy::too_many_arguments, reason = "what an entry reads")]
    fn entry(
        &self,
        frame: &Frame,
        i: usize,
        node: &FrameNode,
        scale: f32,
        floor: usize,
        work: &TablesWork,
        scrollers: &[ScrollNode],
        own_scroller: Option<u32>,
        was: Option<Arc<ShownText>>,
    ) -> Entry {
        let node_layer = frame.layer_number(node);
        let below_modal = node_layer < floor;
        // Its parent's is resolved already (parents come first).
        let cursor = self.cursor_at(frame, i, node);
        let window = self.window_at(frame, i, node);
        let p = self.placed.get(i).copied().unwrap_or_default();
        let around = node.parent.and_then(|q| work.scroller_of.get(q).copied().flatten());
        let handles = frame.behaviour(i).is_some_and(|b| b.handlers.wheel.is_some());
        let instance = frame
            .behaviour(i)
            .and_then(|b| b.handlers.instance)
            .or_else(|| node.parent.and_then(|q| work.instance_of.get(q).copied().flatten()));
        // The run below a scroller ends at it. The scroller summarizes
        // its own handler and the rest of the path.
        let inherited = node.parent.is_some_and(|q| {
            frame.node(q).is_some_and(|n| n.scroll(SIGHT).is_none())
                && work.wheel_below.get(q).copied().unwrap_or(false)
        });
        let routes_wheel = node.scroll(SIGHT).is_none() && (handles || inherited);
        // Its identity as the UI names it (`interact::owner_of`).
        let owner = instance.or_else(|| frame.behaviour(i).and_then(|b| b.handlers.owner));
        let scroll = node.scroll(SIGHT).map(|sc| {
            let key = NodeKey::of(node.id);
            let wheel_above = inherited
                || around
                    .and_then(|i| scrollers.get(usize::try_from(i).ok()?))
                    .is_some_and(|s: &ScrollNode| s.wheel || s.wheel_above);
            ScrollEntry {
                node: ScrollNode {
                    key,
                    site: node.charged.site.raw(),
                    slot: frame.address(i),
                    owner,
                    instance: 0,
                    content: p.content,
                    offset: sc.offset,
                    applied: sc.applied,
                    max: sc.max,
                    pos: sc.pos,
                    start: sc.start,
                    end: sc.end,
                    user_scroll: sc.user_scroll(),
                    built_y: sc.built_y(),
                    recorded: recording_range(node, sc, scale),
                    rtl: node.look.text.direction == crate::style::Direction::Rtl,
                    generation: sc.generation,
                    thumb: None,
                    thumb_color: sc.thumb,
                    parent: around,
                    wheel: handles,
                    wheel_above,
                    below_modal,
                },
                identity: (key, owner),
                handle: frame.behaviour(i).and_then(|b| b.scroll),
            }
        });
        let within = if scroll.is_some() { own_scroller } else { around };
        let takes = frame.takes_pointer(i);
        let receives = !takes && receives_geometry(frame, i, node);
        // The text its box shows input: the one the last tables had,
        // while it shows the same.
        let text = (takes || receives)
            .then(|| match was {
                Some(t) if shows_text(frame, i, node, p.content, Some(&t)) => Some(t),
                _ => shown_text(frame, i, node, p.content).map(Arc::new),
            })
            .flatten();
        let target = HitTarget {
            key: NodeKey::of(node.id),
            slot: frame.address(i),
            owner,
        };
        let hit = takes.then(|| {
            let (rect, shape, slop) = hit_box(node);
            Hit {
                rect,
                shape,
                slop,
                transform: p.transform,
                clip: p.clip,
                effect: p.effect,
                scroller: within,
                wheel: routes_wheel,
                target,
                cursor,
                drawing: matches!(node.content, Content::Drawn(_)),
                below_modal,
                window,
            }
        });
        let recipient = receives.then(|| RecipientGeometry {
            target,
            rect: node.space(SIGHT),
            transform: p.transform,
            text: text.clone(),
        });
        let moving = node.moving.as_ref().map(|m| {
            (
                MovingNode {
                    key: NodeKey::of(node.id),
                    transform: Some(p.transform),
                    effect: Some(p.effect),
                    moving: m.clone(),
                    space: node.space(SIGHT),
                    invisible: node.look.invisible,
                    turns: m.curves.turns(),
                    endpoints: Vec::new(),
                    phases: Vec::new(),
                },
                GridChange::of(node, scale),
            )
        });
        Entry {
            barrier: node.parent.is_none() && node_layer == floor && floor > 0,
            cursor,
            window,
            instance,
            routes_wheel,
            within,
            scroll,
            drawing: takes.then(|| shown_drawing(node)).flatten(),
            hit_box: takes.then(|| hit_box(node)),
            hit,
            recipient,
            text,
            moving,
            above: frame
                .address(i)
                .map(|slot| (slot, frame.up(i).and_then(|up| frame.address(up)))),
        }
    }

    fn table_entry(&mut self, frame: &Frame, i: usize, node: &FrameNode, scale: f32, recording: &mut TableRecording) {
        let floor = recording.floor;
        let own = u32::try_from(recording.work.scrollers.len()).ok();
        let was = self.shown_text_was.get_mut(i).and_then(Option::take);
        let entry = self.entry(
            frame,
            i,
            node,
            scale,
            floor,
            &recording.work,
            &recording.work.scrollers,
            own,
            was,
        );
        let TableRecording { work, was, .. } = recording;
        let TablesWork {
            scrollers,
            hits,
            recipients,
            moving,
            scroller_of,
            wheel_below,
            instance_of,
            hit_of,
            moving_of,
            above,
            grids,
            drawings,
            ..
        } = work;
        if let Some(at) = above.get_mut(i) {
            *at = entry.above;
        }
        if entry.barrier {
            hits.push(Hit {
                rect: frame.viewport(SIGHT),
                shape: crate::shape::Shape::default(),
                slop: crate::style::Edges::all(0.0),
                transform: 0,
                clip: 0,
                effect: 0,
                scroller: None,
                wheel: false,
                target: HitTarget {
                    key: NodeKey::new(0),
                    slot: None,
                    owner: None,
                },
                cursor: None,
                drawing: false,
                below_modal: false,
                // The barrier is the modal layer's: a press on it is the
                // app's (the layer's, which may dismiss it).
                window: WindowPart::App,
            });
        }
        if let Some(at) = self.pointer_of.get_mut(i) {
            *at = entry.pointer();
        }
        if let Some(at) = instance_of.get_mut(i) {
            *at = entry.instance;
        }
        if let Some(at) = wheel_below.get_mut(i) {
            *at = entry.routes_wheel;
        }
        if let Some(ScrollEntry {
            mut node,
            identity,
            handle,
        }) = entry.scroll
        {
            let mount = scroll_mount(&mut self.next_scroll, was.get(&identity), handle);
            self.scroll_instances.insert(identity, mount);
            node.instance = mount.instance;
            scrollers.push(node);
        }
        if let Some(at) = scroller_of.get_mut(i) {
            *at = entry.within;
        }
        if let Some(d) = entry.drawing {
            drawings.push((NodeKey::of(node.id), d));
        }
        if let Some(at) = self.hit_rect.get_mut(i) {
            *at = entry.hit_box;
        }
        if let Some(h) = entry.hit {
            let place = u32::try_from(hits.len()).ok();
            if let (Some(t), Some(at)) = (&entry.text, place) {
                self.texts.push((at, Arc::clone(t)));
            }
            if let Some(at) = hit_of.get_mut(i) {
                *at = place;
            }
            hits.push(h);
        } else if let Some(r) = entry.recipient {
            recipients.push(r);
        }
        if let Some(at) = self.shown_text.get_mut(i) {
            *at = entry.text;
        }
        if let Some((m, grid)) = entry.moving {
            if let Some(grid) = grid {
                grids.push((i, (moving.len(), grid)));
            }
            if let Some(at) = moving_of.get_mut(i) {
                *at = u32::try_from(moving.len()).ok();
            }
            moving.push(m);
        }
    }

    fn finish_tables(
        &mut self,
        frame: &Frame,
        text: &mut TextSystem,
        scale: f32,
        generation: u64,
        recording: TableRecording,
    ) {
        let TableRecording { mut work, mut was, .. } = recording;
        let TablesWork {
            drawings,
            grids,
            ends_near,
            moving,
            scrollers,
            ..
        } = &mut work;
        // What the destination recordings read: each grid root's subtree
        // and its ancestors (a patch that visits none keeps them).
        if !grids.is_empty() {
            ends_near.resize(frame.capacity_used(), false);
            for &(root, _) in grids.iter() {
                for i in frame.subtree(root).map(|(i, _)| i).chain(frame.ancestors(root)) {
                    if let Some(near) = ends_near.get_mut(i) {
                        *near = true;
                    }
                }
            }
        }
        // Each thumb paints over its layer, after that layer's nodes.
        for scroller in scrollers {
            scroller.thumb = self.thumb_nodes.get(&scroller.key).copied();
        }
        // By key, one each: the last of a key wins, as an insert does (a
        // stable sort of the list reversed puts it first).
        drawings.reverse();
        drawings.sort_by_key(|(k, _)| *k);
        drawings.dedup_by_key(|(k, _)| *k);
        let kept = &self.compositing.drawings;
        if kept.len() != drawings.len()
            || !kept
                .iter()
                .zip(drawings.iter())
                .all(|((a, x), (b, y))| a == b && x == y)
        {
            self.compositing.drawings = Arc::new(drawings.iter().cloned().collect());
        }
        was.clear();
        self.scroll_spare = was;
        self.record_endpoints(frame, grids, moving, text, scale, generation);
        self.tables_work = work;
    }

    // Only subtrees with incompatible grids need an extra recording. Nested
    // tracks may finish on different frames; each distinct deadline gets
    // the combined recording phase of the ancestors that have finished.
    fn record_endpoints(
        &mut self,
        frame: &Frame,
        grids: &[(usize, (usize, GridChange))],
        moving: &mut [MovingNode],
        text: &mut TextSystem,
        scale: f32,
        generation: u64,
    ) {
        let mut outer = None;
        for &(root, (owner, _)) in grids {
            if outer.is_some_and(|p| frame.ancestors(root).any(|a| a == p)) {
                continue;
            }
            outer = Some(root);
            for (i, node) in frame.subtree(root) {
                let Some(entry) = moving.get_mut(owner) else { continue };
                let mut deadlines = Vec::new();
                let mut fixed_snap = true;
                for a in frame.ancestors(i) {
                    if let Some((_, (_, grid))) = grids.iter().find(|(i, _)| *i == a) {
                        deadlines.push(*grid);
                    } else if let Some(n) = frame.node(a) {
                        fixed_snap &= recording_snaps(n);
                    }
                }
                deadlines.sort_unstable_by_key(|g| g.at);
                let mut shift = (0.0, 0.0);
                let mut previous = (shift, fixed_snap && deadlines.iter().all(|g| g.flight_snap));
                for (stage, group) in deadlines.chunk_by(|a, b| a.at == b.at).enumerate() {
                    let Some(first) = group.first() else { continue };
                    for grid in group {
                        shift.0 += grid.residue.0;
                        shift.1 += grid.residue.1;
                    }
                    let snap = fixed_snap
                        && deadlines
                            .iter()
                            .all(|g| if g.at <= first.at { g.rest_snap } else { g.flight_snap });
                    if previous == (shift, snap) {
                        continue;
                    }
                    if shift != previous.0
                        && let Some(p) = self.placed.get(i)
                    {
                        let parent = node.parent.and_then(|j| self.placed.get(j)).map_or(0, |up| up.content);
                        for (transform, inherited) in [(p.transform, parent), (p.content, p.transform)] {
                            if transform != inherited {
                                entry.phases.push(crate::compositor::EndpointPhase {
                                    at: first.at,
                                    transform,
                                    shift,
                                });
                            }
                        }
                    }
                    previous = (shift, snap);
                    let dest = node.shifted_recording(shift);
                    let indices = [
                        self.chunk_of.get(i).copied().flatten(),
                        self.overlay_of.get(i).copied().flatten(),
                    ];
                    for (overlay, index) in [false, true].into_iter().zip(indices) {
                        let Some(index) = index else {
                            continue;
                        };
                        let cache_id = ChunkId::new(key(node.id, Role::Endpoint { overlay, stage }));
                        let display = self.chunk(
                            frame,
                            &dest,
                            Role::Endpoint { overlay, stage },
                            snap,
                            self.placed.get(i).map_or(0, |p| p.space),
                            scale,
                            generation,
                            text,
                        );
                        entry.endpoints.push(crate::compositor::Endpoint {
                            at: first.at,
                            index,
                            cache_id,
                            display,
                        });
                    }
                }
            }
        }
        for m in moving {
            m.endpoints.sort_by_key(|e| e.at);
            m.phases.sort_by_key(|p| p.at);
        }
        for e in self.compositing.moving.iter().flat_map(|m| &m.endpoints) {
            if self.chunks.get(&e.cache_id).is_some_and(|r| r.seen != self.frame)
                && let Some(old) = self.chunks.remove(&e.cache_id)
            {
                text.unpin(&old.pieces);
                self.retired.push(old.display);
            }
        }
    }

    /// Keep the compositor's tables, each the same `Arc` while equal, and
    /// their index ([`crate::compositor::TableIndex`]) made again only
    /// when what it indexes changed: a scroller's place or a hit's reach,
    /// not an offset (at the cost of the comparison already made).
    fn keep_compositing(&mut self) {
        self.keep_recipients();
        let c = &mut self.compositing;
        let work = &mut self.tables_work;
        c.dismiss_open = work.dismiss_open;
        if *c.above != *work.above {
            c.above = Arc::from(work.above.as_slice());
        }
        let (scrollers, hits) = (&work.scrollers, &work.hits);
        let mut reindex = false;
        if *c.scrollers != **scrollers {
            reindex |= !c
                .scrollers
                .iter()
                .map(|s| s.instance)
                .eq(scrollers.iter().map(|s| s.instance));
            c.scrollers = std::sync::Arc::from(scrollers.as_slice());
        }
        if *c.hits != **hits {
            let reach = |h: &Hit| (h.target, h.below_modal);
            reindex |= !c.hits.iter().map(reach).eq(hits.iter().map(reach));
            c.hits = std::sync::Arc::from(hits.as_slice());
            // Made here, once, with the table, from the one it replaces:
            // only the spaces whose boxes changed are packed again.
            c.hit_index = crate::layout::index_step(|| Arc::new(c.hit_index.rebuilt(&c.hits, None)));
        }
        if reindex {
            c.index = std::sync::Arc::new(crate::compositor::TableIndex::of(&c.scrollers, &c.hits));
        }
        // Moved, not copied: a moving node holds its endpoints' lists.
        if *c.moving != *work.moving {
            c.moving = std::sync::Arc::from(std::mem::take(&mut work.moving));
        }
        let same = |a: &(u32, Arc<ShownText>), b: &(u32, Arc<ShownText>)| a.0 == b.0 && Arc::ptr_eq(&a.1, &b.1);
        if c.texts.len() != self.texts.len() || !c.texts.iter().zip(&self.texts).all(|(a, b)| same(a, b)) {
            c.texts = std::sync::Arc::from(self.texts.as_slice());
        }
    }

    /// Reuse table storage only after its presentation and commit readers
    /// let go. A count change clears the old size class, and retained old
    /// frames can pin at most a timeline's worth of buffers in this pool.
    fn keep_recipients(&mut self) {
        let next = &mut self.tables_work.recipients;
        next.sort_unstable_by_key(|r| r.target.key);
        let current = &mut self.compositing.recipients;
        if **current == **next {
            return;
        }
        if current.len() != next.len() {
            self.retired_recipients.clear();
            *current = Arc::from(next.as_slice());
            return;
        }
        for retired in &mut self.retired_recipients {
            if let Some(table) = Arc::get_mut(retired) {
                table.clone_from_slice(next);
                std::mem::swap(current, retired);
                return;
            }
        }
        if self.retired_recipients.len() == crate::compositor::KEPT {
            self.retired_recipients.pop_front();
        }
        self.retired_recipients
            .push_back(std::mem::replace(current, Arc::from(next.as_slice())));
    }

    fn keep_sticky(&mut self, frame: &Frame) {
        if frame.sticky_slots().next().is_none() && self.compositing.sticky.entries.is_empty() {
            return;
        }
        use crate::compositor::sticky::{Entry, Group, Table};
        let mut next = Table::default();
        // This is reached only for a recording edit. The scroll-only commit
        // keeps the table, including the boxes of every retained list row.
        for slot in frame.sticky_slots() {
            let Some((scroller, ancestor, constraint)) = frame.sticky_constraint(slot) else {
                continue;
            };
            let Some((node, scroll)) = frame.node(slot.index()).zip(self.placed.get(scroller.index())) else {
                continue;
            };
            let Some(&(transform, _)) = self.transforms.by_key.get(&key(node.id, Role::Sticky)) else {
                continue;
            };
            #[cfg(debug_assertions)]
            if let Some(reference) = frame.sticky_reference(slot) {
                next.reference.insert(slot, reference);
            }
            next.entries.insert(
                slot,
                Entry {
                    transform,
                    ancestor,
                    constraint,
                },
            );
            next.by_content.insert(scroll.content, scroller);
            next.groups
                .entry(scroller)
                .or_insert_with(|| Group {
                    content: scroll.content,
                    slots: Vec::new(),
                })
                .slots
                .push(slot);
        }
        for group in next.groups.values_mut() {
            group
                .slots
                .sort_unstable_by_key(|slot| (frame.ancestors(slot.index()).count(), *slot));
        }
        if *self.compositing.sticky != next {
            self.compositing.sticky = Arc::new(next);
        }
    }

    /// What the last [`Painter::record`] did.
    #[must_use]
    pub fn stats(&self) -> PaintStats {
        self.stats
    }

    /// The chunks kept and the bytes they hold: each chunk's record, its
    /// items and its pieces' ids, and the displays kept to record into
    /// again (the memory report's paint owner).
    #[must_use]
    pub fn held(&self) -> (usize, u64) {
        let size = |n: usize, each: usize| u64::try_from(n.saturating_mul(each)).unwrap_or(u64::MAX);
        let room = self.chunk_room.max(self.chunks.capacity());
        let table = size(room, std::mem::size_of::<(ChunkId, Retained)>());
        let bytes = self.chunks.values().fold(table, |n, r| {
            n.saturating_add(size(r.display.items.capacity(), std::mem::size_of::<Item>()))
                .saturating_add(size(r.pieces.capacity(), std::mem::size_of::<u64>()))
        });
        // The displays kept to record into again, and those waiting for the
        // renderer to let go of them.
        let bytes = bytes.saturating_add(u64::try_from(self.ready.held()).unwrap_or(u64::MAX));
        let bytes = self.retired.iter().fold(bytes, |n, d| {
            n.saturating_add(size(d.items.capacity(), std::mem::size_of::<Item>()))
        });
        // The scratch a chunk of unknown size records into.
        let bytes = bytes.saturating_add(size(self.recording.capacity(), std::mem::size_of::<Item>()));
        (self.chunks.len(), bytes)
    }

    /// Where the last [`Painter::record`] recorded chunks again, or moved,
    /// faded or clipped what it kept, in window coordinates (paint flashing).
    #[must_use]
    pub fn painted(&self) -> &[Repaint] {
        &self.painted
    }

    /// The property tree nodes `node` (at `i`) makes, under `up`, its parent's.
    fn place(
        &mut self,
        frame: &Frame,
        node: &FrameNode,
        i: usize,
        up: Placed,
        w: &mut Writes<'_>,
        scale: f32,
    ) -> Placed {
        let now = self.frame;
        let t = node.look.transform;
        // A scale or turn the compositor moves keeps its matrix throughout.
        let turns = node.moving.as_ref().is_some_and(|m| m.curves.turns());
        let matrix = (turns || !t.is_identity()).then_some(GroupTransform {
            origin: (
                (node.bounds(SIGHT).x + t.origin.0) * scale,
                (node.bounds(SIGHT).y + t.origin.1) * scale,
            ),
            scale: t.scales(),
            rotate: t.rotate,
        });
        let sticky = if frame.is_sticky(i) {
            let id = self.transforms.id(key(node.id, Role::Sticky), now);
            w.transform(
                id,
                TransformNode {
                    parent: up.content,
                    offset: node.offset(SIGHT),
                    ..TransformNode::default()
                },
            );
            id
        } else {
            up.content
        };
        let transform = if node.translating || matrix.is_some() || node.moving.is_some() {
            let id = self.transforms.id(key(node.id, Role::Transform), now);
            w.transform(
                id,
                TransformNode {
                    parent: sticky,
                    offset: node.offset(SIGHT),
                    scroll: (0.0, 0.0),
                    matrix,
                },
            );
            id
        } else {
            sticky
        };
        // The clip of the node that clips it: that node's own padding box
        // and corners, within the clip it lies in itself (one tree of
        // clips, ADR-0016: the shaders multiply each one's coverage, so a
        // rounded clip inside another keeps both one's corners; the clip
        // layout intersected, `node.clip`, only culls).
        // A node is clipped when it has a clipper, as hit testing has it
        // (`clip::hit_in`, which reads this clip).
        let clip = match node.clipper {
            Some(c) => {
                let owner = frame.node(c);
                let id = owner.map_or(0, |o| self.clips.id(key(o.id, Role::Clip), now));
                let up = self.placed.get(c);
                let space = up.map_or(0, |o| o.transform);
                // One chain across transforms: each clip carries its own
                // space ([`ClipNode::transform`]), so the clip a transformed
                // group lies in is its clips' parent as any other is.
                let parent = up.map_or(0, |o| o.clip);
                let bounds = owner.map_or(Bounds::default(), crate::clip::clip_box);
                w.clip(
                    id,
                    ClipNode {
                        clip: Clip {
                            bounds,
                            radius: node.clip_radius,
                            curve: node.clip_curve,
                        },
                        transform: space,
                        parent,
                    },
                );
                id
            }
            None => 0,
        };
        let effect = if effects::grouped(node) || node.moving.is_some() {
            let id = self.effects.id(key(node.id, Role::Effect), now);
            let opacity = if node.look.invisible { 0.0 } else { node.look.opacity };
            let blur_motion = node.moving.as_ref().is_some_and(|m| m.curves.blurs());
            let subtree =
                matrix.is_some() || node.look.opacity < 1.0 || blur_motion || node.look.effects.filters.has_blur();
            if let Some(r) = self.region.get_mut(i) {
                *r = subtree;
            }
            let region = if subtree {
                effects::subtree_region(frame, i, scale)
            } else {
                effects::group_region(node, scale)
            };
            w.effect(
                id,
                EffectNode {
                    parent: up.effect,
                    opacity,
                    backdrop: node
                        .look
                        .decoration
                        .backdrop
                        .filter(|b| !b.is_identity())
                        .map(|_| ChunkId::new(key(node.id, Role::Chunk))),
                    filters: node.look.effects.filters.clone(),
                    blur_motion,
                    mask: effects::mask_gradient(node),
                    slide: match &node.look.effects.background_image {
                        Some(image) if node.slides => image.position[0].fraction,
                        _ => 0.0,
                    },
                    transform,
                    transformed: matrix.is_some(),
                    region,
                    clip,
                },
            );
            id
        } else {
            if let Some(r) = self.region.get_mut(i) {
                *r = false;
            }
            up.effect
        };
        let content = match node.scroll(SIGHT) {
            Some(s) => {
                let id = self.transforms.id(key(node.id, Role::Content), now);
                w.transform(
                    id,
                    TransformNode {
                        parent: transform,
                        offset: node.offset(SIGHT),
                        scroll: s.applied,
                        matrix: None,
                    },
                );
                id
            }
            None => transform,
        };
        // A text input clips its content (its text scrolled under its
        // content transform, as a scroll container's children are) to its
        // padding box, moving with it, within the clip of the container
        // around it, which stays with that container ([`ClipNode::parent`]):
        // as what is between them scrolls or moves, what comes into the
        // container shows.
        // Layout gives every direct child the same inherited clipper.
        // The next frame node is the first child if its parent is this one.
        let clips = frame
            .next_of(i)
            .and_then(|next| frame.node(next))
            .is_some_and(|child| child.parent == Some(i) && child.clipper == Some(i));
        let field = if matches!(node.content, Content::Input { .. }) {
            let b = node.bounds(SIGHT);
            let radius = node.look.shape.used(b.width, b.height);
            let (padding, radius) = border_inner(b, radius, node.look.border).unwrap_or((b, radius));
            let id = self.clips.id(key(node.id, Role::Clip), now);
            w.clip(
                id,
                ClipNode {
                    clip: Clip {
                        bounds: padding,
                        radius,
                        curve: node.look.shape.curve(),
                    },
                    transform,
                    parent: clip,
                },
            );
            id
        } else {
            // A viewport can resize while its clipped nodes keep their chunks.
            // Refresh the clip's padding box when placing the viewport itself.
            if clips && let Some(&(id, _)) = self.clips.by_key.get(&key(node.id, Role::Clip)) {
                w.clip_bounds(id, node);
            }
            0
        };
        let space = if matrix.is_some() { transform } else { up.space };
        Placed {
            transform,
            content,
            effect,
            clip,
            space,
            port: if clips {
                (space != 0 && node.scroll(SIGHT).is_none()).then(|| crate::clip::clip_box(node))
            } else {
                up.port.filter(|_| up.space == space)
            },
            field,
            mixed_grid: up.mixed_grid || GridChange::of(node, scale).is_some(),
            snap: up.snap && recording_snaps(node),
        }
    }

    /// `node`'s chunk: as kept when nothing it is recorded from changed,
    /// else recorded again.
    #[expect(clippy::too_many_arguments, reason = "recording context and the chunk it describes")]
    fn chunk(
        &mut self,
        frame: &Frame,
        node: &FrameNode,
        role: Role,
        snap: bool,
        space: u32,
        scale: f32,
        generation: u64,
        text: &mut TextSystem,
    ) -> Arc<Display> {
        let now = self.frame;
        let overlay = matches!(role, Role::Overlay | Role::Endpoint { overlay: true, .. });
        let id = ChunkId::new(key(node.id, role));
        let caret = caret_on(node, self.caret.clock);
        // What it may record: what its clip shows, and a margin.
        // A text input's content (its overlay chunk) lies under its scroll.
        let scrolled = match (overlay, &node.content, node.scroll(SIGHT)) {
            (true, Content::Input { .. }, Some(s)) => s.applied,
            _ => (0.0, 0.0),
        };
        let same_space = |i: usize| self.placed.get(i).is_some_and(|p| p.space == space);
        let mut clip = if space == 0 {
            node.clip(SIGHT)
        } else {
            // Layout intersects the clips of every space into `node.clip`.
            // Under a scale the nearest clipper's own box stands for them.
            node.parent
                .filter(|&p| same_space(p))
                .and_then(|p| self.placed.get(p)?.port)
        };
        if overlay && matches!(node.content, Content::Input { .. }) {
            // An input clips its own content even when no ancestor clips it:
            // a long text records the lines its box shows, not all of them.
            let field = crate::clip::clip_box(node);
            clip = Some(clip.map_or(field, |ancestor| ancestor.intersect(&field)));
        }
        let visible =
            clip.map(|c| c.translated(-node.offset(SIGHT).0 - scrolled.0, -node.offset(SIGHT).1 - scrolled.1));
        let margin = visible.map(|v| v.outset(CULL_MARGIN));
        let interest = frame
            .interest_of(node, |scroller| same_space(scroller.index()))
            .map(|band| band.translated(-node.offset(SIGHT).0 - scrolled.0, -node.offset(SIGHT).1 - scrolled.1));
        let band = if frame.below_sticky(node.id) {
            // A pinned box can remain visible long after its recording
            // position leaves the regular scrolling interest band.
            None
        } else {
            interest.map_or(margin, |band| Some(margin.map_or(band, |clip| clip.intersect(&band))))
        };
        let moved = Moved::of(node);
        if let Some(r) = self.chunks.get_mut(&id)
            && let Input::Node {
                node: was,
                snap: s,
                caret: c,
                scale: k,
                text: g,
                cull,
            } = &r.input
        {
            // A text input's box chunk draws none of its content (its
            // overlay chunk does): a keystroke or a blink keeps it.
            // The handles of what is selected in it are the box's: they hang
            // out of the field its content is clipped to.
            let boxed = !overlay && matches!(node.content, Content::Input { .. });
            let same = was.space(SIGHT) == node.space(SIGHT)
                && was.space_content(SIGHT) == node.space_content(SIGHT)
                && *s == snap
                && (boxed || *c == caret)
                && *k == scale
                && *g == generation
                && match boxed {
                    true => handles(was).eq(handles(node)),
                    false => was.content == node.content && was.text_marks == node.text_marks,
                }
                && was.span == node.span
                && was.slides == node.slides
                && same_look(&was.look, &node.look, node.slides);
            let needed = if interest.is_some() { band } else { visible };
            let within = match (cull, needed) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(r), Some(v)) => r.holds(&v),
            };
            if same && within {
                r.seen = now;
                if r.properties != moved {
                    self.stats.moved = self.stats.moved.saturating_add(1);
                    self.painted.push(Repaint {
                        chunk: id.get(),
                        bounds: node.bounds(SIGHT),
                        recorded: false,
                    });
                    r.properties = moved;
                }
                return Arc::clone(&r.display);
            }
            if was.space(SIGHT).width == node.space(SIGHT).width && was.space(SIGHT).height == node.space(SIGHT).height
            {
                self.stats.repainted = self.stats.repainted.saturating_add(1);
            } else {
                self.stats.relaid = self.stats.relaid.saturating_add(1);
            }
        }
        self.stats.recorded = self.stats.recorded.saturating_add(1);
        let mut op = crate::layout::engine::attr::open_row(
            crate::profile::Op::Record,
            node.charged.site,
            node.charged.record(self.frame),
            crate::layout::engine::attr::pass(),
            node.row_stamp,
        );
        self.painted.push(Repaint {
            chunk: id.get(),
            bounds: node.bounds(SIGHT),
            recorded: true,
        });
        let cull = band;
        // A chunk that held as many the last time it recorded (`steady`)
        // records straight into a display with room for that (`Pool`);
        // one new, previously empty or whose size changed, into scratch
        // first. An empty recording can then keep its published display.
        let last = self.chunks.get(&id).map(|r| (r.display.items.len(), r.steady));
        op.resume_shape(self.chunks.get(&id).and_then(|r| r.pieces.last().copied()));
        let mut display = match last {
            Some((held, true)) if held > 0 => Some(self.blank(held)),
            _ => None,
        };
        let mut scratch = std::mem::take(&mut self.recording);
        scratch.clear();
        let shared = display.as_mut().is_some_and(|d| Arc::get_mut(d).is_none());
        debug_assert!(!shared, "a display just taken is shared with nothing");
        if shared {
            display = None;
        }
        let direct = display.as_mut().and_then(Arc::get_mut);
        let room = direct.as_ref().map(|d| d.items.capacity());
        let items: &mut Vec<Item> = match direct {
            Some(d) => &mut d.items,
            None => &mut scratch,
        };
        // Reuse the old box and content buffers, but publish this input
        // together with the display only after the picture has drawn.
        let view = match self
            .chunks
            .get_mut(&id)
            .map(|r| std::mem::replace(&mut r.input, Input::Recording))
        {
            Some(Input::Node { node: mut kept, .. }) => {
                in_space_into(node, &mut kept);
                kept
            }
            _ => Box::new(in_space(node)),
        };
        text.clear_drawn();
        let mut target = Target {
            items,
            scale,
            size: (u32::MAX / 4, u32::MAX / 4),
            cull,
            snap,
        };
        if overlay {
            if !view.look.invisible {
                // A text input's content, under its own clip.
                if matches!(view.content, Content::Input { .. }) {
                    record_content(&mut target, &view, text, caret);
                }
                record_overlay(&mut target, &view);
            }
        } else {
            record_node(&view, &mut target, text, cull, caret);
        }
        let sliding = if overlay {
            None
        } else {
            effects::sliding(&view, target.items, text)
        };
        let recorded = target.items.len();
        // It stays steady while the display taken for what it held the
        // last time holds what it recorded now, and the other way round
        // (a chunk that grows and shrinks by turns records through scratch).
        let grew = room.is_some_and(|room| target.items.capacity() != room);
        let steady = !grew && last.is_none_or(|(held, _)| like(held, recorded));
        let mut display = match display {
            Some(d) => d,
            None => {
                self.recording_peak = self.recording_peak.max(recorded);
                if let Some(old) = self
                    .chunks
                    .get(&id)
                    .filter(|r| recorded == 0 && r.display.items.is_empty() && r.display.site == node.charged.site)
                {
                    Arc::clone(&old.display)
                } else {
                    let mut d = self.blank(recorded);
                    let m = Arc::get_mut(&mut d);
                    debug_assert!(m.is_some(), "a display just taken is shared with nothing");
                    if let Some(m) = m {
                        m.items.append(&mut scratch);
                        d
                    } else {
                        Arc::new(Display::new(std::mem::take(&mut scratch)))
                    }
                }
            }
        };
        self.recording = scratch;
        if let Some(d) = Arc::get_mut(&mut display) {
            d.site = node.charged.site;
            d.sliding = sliding;
        }
        if op.active() {
            op.unchanged(self.chunks.get(&id).is_some_and(|r| r.display.items == display.items));
        }
        text.pin_drawn();
        let input = Input::Node {
            node: view,
            snap,
            caret,
            scale,
            text: generation,
            cull,
        };
        let replaced = match self.chunks.entry(id) {
            std::collections::hash_map::Entry::Occupied(entry) => {
                let r = entry.into_mut();
                r.input = input;
                text.unpin(&r.pieces);
                text.swap_drawn(&mut r.pieces);
                r.properties = moved;
                r.seen = now;
                r.steady = steady;
                Some(std::mem::replace(&mut r.display, Arc::clone(&display)))
            }
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(Retained {
                    input,
                    display: Arc::clone(&display),
                    pieces: text.take_drawn(),
                    properties: moved,
                    seen: now,
                    steady,
                });
                None
            }
        };
        if let Some(old) = replaced
            && !Arc::ptr_eq(&old, &display)
        {
            self.retire(old);
        }
        display
    }

    /// The overlay chunks of the nodes in `over` whose subtree ends before
    /// node `before` (all of them at `None`), innermost first: each paints
    /// over its whole subtree, under the node's own state.
    #[expect(clippy::too_many_arguments, reason = "what a record reads")]
    fn overlays(
        &mut self,
        frame: &Frame,
        over: &mut Vec<(usize, Placed, Option<usize>, bool)>,
        before: Option<usize>,
        scene: &mut Scene,
        scale: f32,
        generation: u64,
        text: &mut TextSystem,
    ) {
        while let Some(&(j, p, end, dirty)) = over.last() {
            if before.is_some() && before != end {
                break;
            }
            over.pop();
            let Some(node) = frame.node(j) else { continue };
            let chunk = if dirty {
                let display = self.chunk(frame, node, Role::Overlay, p.snap, p.space, scale, generation, text);
                Some(Chunk {
                    id: ChunkId::new(key(node.id, Role::Overlay)),
                    state: p.over_state(),
                    display,
                })
            } else {
                self.overlay_of
                    .get(j)
                    .copied()
                    .flatten()
                    .and_then(|at| self.scene.chunks.get(at))
                    .cloned()
            };
            if let Some(c) = self.overlay_of.get_mut(j) {
                *c = chunk.as_ref().map(|_| scene.chunks.len());
            }
            scene.chunks.extend(chunk);
        }
    }

    /// The thumbs of `scrollers`, each a chunk under a transform its scroll
    /// offset moves: scrolling records nothing again.
    #[expect(clippy::too_many_arguments, reason = "what a record reads")]
    fn thumbs(
        &mut self,
        frame: &Frame,
        scrollers: &[usize],
        out: &mut Vec<Chunk>,
        size: (u32, u32),
        w: &mut Writes<'_>,
        scale: f32,
        whole: bool,
    ) {
        let now = self.frame;
        for &i in scrollers {
            let (Some(node), Some(p)) = (frame.node(i), self.placed.get(i).copied()) else {
                continue;
            };
            let Some(scroll) = node.scroll(SIGHT) else { continue };
            let b = node.space(SIGHT).snapped(scale);
            let content_h = b.height + scroll.max.1;
            let thumb_h = (b.height * b.height / content_h).max(20.0);
            let travel = (b.height - thumb_h - 4.0).max(0.0);
            let mut origin = node.offset(SIGHT);
            if scroll.start.1 < 0 && scroll.end.1 == 0 && scroll.built_y().is_none() {
                // Column-reverse starts at the bottom. Negative offsets
                // carry its thumb up from the same origin.
                origin.1 += travel;
            }
            let along = travel * (scroll.offset.1 / scroll.max.1);
            let transform = self.transforms.id(key(node.id, Role::ThumbTransform), now);
            w.transform(
                transform,
                TransformNode {
                    // Under the container's own transform: what moves it moves its thumb.
                    parent: p.transform,
                    offset: (origin.0, origin.1 + along),
                    scroll: (0.0, 0.0),
                    matrix: None,
                },
            );
            // An overlay scrollbar (Chrome's on macOS, cc's
            // `ScrollbarAnimationController`): hidden at rest, shown by the
            // compositor while the user scrolls it, then faded out. Its
            // opacity is this effect's, which only the compositor moves.
            let effect = self.effects.id(key(node.id, Role::ThumbEffect), now);
            let track = Bounds {
                x: node.bounds(SIGHT).right() - 8.0,
                width: 8.0,
                ..node.bounds(SIGHT)
            };
            w.effect(
                effect,
                EffectNode {
                    parent: p.effect,
                    opacity: 0.0,
                    // The container's: its region is the track, which the
                    // thumb moves along, not with.
                    transform: p.transform,
                    // The track: wherever along it the thumb is.
                    region: if node.scroller.is_some() {
                        effects::pixel_cover(track, scale)
                    } else {
                        effects::physical_rect(track, scale, size)
                    },
                    ..EffectNode::default()
                },
            );
            self.thumb_nodes.insert(
                NodeKey::of(node.id),
                ThumbNode {
                    transform,
                    effect,
                    top: origin,
                    travel,
                },
            );
            let id = ChunkId::new(key(node.id, Role::Thumb));
            let same = self.chunks.get(&id).is_some_and(|r| {
                matches!(r.input, Input::Thumb { space, max, thumb, scale: k }
                    if space == node.space(SIGHT) && max == scroll.max && thumb == scroll.thumb && k == scale)
            });
            let display = if let Some(r) = self.chunks.get_mut(&id).filter(|_| same) {
                r.seen = now;
                Arc::clone(&r.display)
            } else {
                self.stats.recorded = self.stats.recorded.saturating_add(1);
                let site = crate::profile::wire::intern_site(node.charged.site, "gui::Scrollbar");
                let mut op = crate::layout::engine::attr::open(
                    crate::profile::Op::Record,
                    site,
                    node.charged.record(self.frame),
                    crate::layout::engine::attr::pass(),
                );
                self.painted.push(Repaint {
                    chunk: id.get(),
                    bounds: Bounds {
                        x: node.bounds(SIGHT).right() - 8.0,
                        width: 8.0,
                        ..node.bounds(SIGHT)
                    },
                    recorded: true,
                });
                let thumb = Bounds {
                    x: b.right() - 8.0,
                    y: b.y + 2.0,
                    width: 6.0,
                    height: thumb_h,
                };
                let mut display = self.blank(1);
                if let Some(d) = Arc::get_mut(&mut display) {
                    d.site = site;
                    d.items.push(Item::RoundedRect {
                        bounds: thumb,
                        radius: Corners::all(3.0),
                        color: scroll.thumb,
                    });
                }
                if op.active() {
                    op.unchanged(self.chunks.get(&id).is_some_and(|r| r.display.items == display.items));
                }
                if let Some(old) = self.chunks.insert(
                    id,
                    Retained {
                        input: Input::Thumb {
                            space: node.space(SIGHT),
                            max: scroll.max,
                            thumb: scroll.thumb,
                            scale,
                        },
                        display: Arc::clone(&display),
                        pieces: Vec::new(),
                        properties: Moved::of(node),
                        seen: now,
                        steady: true,
                    },
                ) {
                    self.retire(old.display);
                }
                display
            };
            if whole && let Some(t) = self.thumb_of.get_mut(i) {
                *t = Some(out.len());
            }
            out.push(Chunk {
                id,
                state: State {
                    transform,
                    clip: p.clip,
                    effect,
                },
                display,
            });
        }
    }

    /// The scene `frame` records into from nothing (the debug check that
    /// incremental paint equals cold): nothing it records stays pinned or
    /// scheduled.
    /// Its carets blink as this painter's do, from when they began.
    #[cfg(debug_assertions)]
    pub(crate) fn cold(
        &self,
        frame: &Frame,
        text: &mut TextSystem,
        size: (u32, u32),
        scale: f32,
        background: Color,
    ) -> Scene {
        let mut p = Self {
            caret: self.caret.clone(),
            window_inactive: self.window_inactive,
            activations: self.activations,
            ..Self::default()
        };
        p.record(frame, text, size, scale, background, true, &mut Commit::default());
        p.cancel_blink();
        for r in p.chunks.values() {
            text.unpin(&r.pieces);
        }
        std::mem::take(&mut p.scene)
    }

    /// The scene `frame` records into from nothing, by a painter with no
    /// history: what input to a frame no renderer presented is hit-tested
    /// against ([`crate::interact::hit`]), its boxes and property trees as
    /// paint makes them for any frame.
    pub(crate) fn fresh(frame: &Frame, text: &mut TextSystem, size: (u32, u32), scale: f32) -> Scene {
        let mut p = Self::default();
        p.record(frame, text, size, scale, Color::WHITE, true, &mut Commit::default());
        p.cancel_blink();
        for r in p.chunks.values() {
            text.unpin(&r.pieces);
        }
        std::mem::take(&mut p.scene)
    }

    /// Whether the window has the keyboard focus: a caret shows and blinks
    /// only while it has, read at the next record.
    pub fn set_window_active(&mut self, active: bool) {
        if active && self.window_inactive {
            self.activations = self.activations.wrapping_add(1);
        }
        self.window_inactive = !active;
    }

    /// Whether a finger holds the caret, read at the next record.
    pub(crate) fn hold_caret(&mut self, held: bool) {
        self.caret.held = held;
    }

    /// Restart the blink, shown, when the window gained or lost the focus
    /// (both, between two records, included) or a focused input's text,
    /// caret or selection changed since the last record (focus moved to
    /// another input included).
    fn follow_caret(&mut self, frame: &Frame) {
        let active = !self.window_inactive;
        let marks = &self.caret.marks;
        let same = !self.caret.held
            && active == self.caret.clock.active
            && self.activations == self.caret.activation
            && marks.len() == self.blinkers.len()
            && self
                .blinkers
                .iter()
                .zip(marks)
                .all(|(&b, mark)| frame.node(b).and_then(caret_mark).as_ref() == Some(mark));
        if same {
            return;
        }
        self.caret.clock = CaretClock {
            since: clock::frame_nanos(),
            active,
        };
        self.caret.activation = self.activations;
        self.caret.marks.clear();
        for &b in &self.blinkers {
            if let Some(mark) = frame.node(b).and_then(caret_mark) {
                self.caret.marks.push(mark);
            }
        }
    }

    #[cfg(all(debug_assertions, any(test, feature = "testing")))]
    pub(crate) fn visible_caret_at(&self, at: u64) -> bool {
        !self.blinkers.is_empty() && self.caret.clock.shows(at)
    }

    fn cancel_blink(&mut self) {
        if let Some(t) = self.blink.take() {
            clock::cancel(t);
        }
    }

    /// Wake for the next time a focused caret shows or hides, if it will.
    fn schedule_blink(&mut self) {
        self.cancel_blink();
        if self.blinkers.is_empty() {
            return;
        }
        if let Some(next) = self.caret.clock.next_change(clock::frame_nanos()) {
            self.blink = Some(clock::after(Duration::from_secs_f32(next.max(0.01)), || {}));
        }
    }
}

/// Record one node's box and content into `target` (its paint space); `cull`
/// is what may be recorded, `caret` whether a text input's caret shows.
fn record_node(node: &FrameNode, target: &mut Target<'_>, text: &mut TextSystem, cull: Option<Bounds>, caret: bool) {
    if node.look.invisible {
        return;
    }
    if let Some(c) = cull
        && c.intersect(&node.bounds(SIGHT).outset(16.0)).is_empty()
    {
        return;
    }
    record_box(target, node, text);
    // A text input's content is its overlay chunk's, clipped ([`Placed::field`]).
    match node.content {
        Content::Input { .. } => record_handles(target, node, node.content_box(SIGHT)),
        _ => record_content(target, node, text, caret),
    }
}

/// The handles of what is selected in `node`.
fn handles(node: &FrameNode) -> impl Iterator<Item = &crate::text::handle::Handle> {
    node.text_marks.iter().flat_map(|m| &m.handles)
}

fn record_box(target: &mut Target<'_>, node: &FrameNode, text: &mut TextSystem) {
    if let Some(span) = &node.span {
        if let Some(ring) = node.look.ring.filter(|r| r.width > 0.0 && !r.color.is_transparent()) {
            let origin = node.bounds(SIGHT);
            let far = ring.offset + ring.width;
            for b in span.fragments.iter() {
                let b = target.snapped(b.translated(origin.x, origin.y));
                band(
                    target,
                    (b.outset(far), ring.radii(Corners::default(), far)),
                    (b.outset(ring.offset), ring.radii(Corners::default(), ring.offset)),
                    1.0,
                    ring.color,
                );
            }
        }
        return;
    }
    let Look {
        background,
        border,
        border_color,
        shape,
        shadows,
        ring,
        decoration,
        ..
    } = &node.look;
    let b = target.snapped(node.bounds(SIGHT));
    // The radii the box gets (CSS's overlapping-curves rule, against the
    // box as painted, as Blink constrains them on the snapped border box).
    let radius = shape.used(b.width, b.height);
    let k = shape.curve();
    // What lies behind, filtered, under all the node paints: its shadows
    // fall outside the box and the backdrop only inside it.
    if let Some(backdrop) = decoration.backdrop.filter(|d| !d.is_identity()) {
        target.items.push(Item::Backdrop {
            bounds: b,
            radius,
            curve: k,
            backdrop,
        });
    }
    for s in shadows.iter().filter(|s| !s.color.is_transparent()) {
        target.items.push(Item::Shadow {
            bounds: b,
            radius,
            curve: k,
            shadow: *s,
        });
    }
    if let Some(ring) = ring.filter(|r| r.width > 0.0 && !r.color.is_transparent()) {
        // A band `offset` out from the border box, its corners grown from
        // the shape's as Chrome grows a spread's or an outline's.
        let (near, far) = (ring.offset, ring.offset + ring.width);
        band(
            target,
            (b.outset(far), ring.radii(radius, far)),
            (b.outset(near), ring.radii(radius, near)),
            k,
            ring.color,
        );
    }
    // Where the whole background shows, its colour and its image alike: the
    // border box, or inside the border along its inner corners
    // (`bg-clip-padding`).
    let clip = if decoration.background_clip == BackgroundClip::PaddingBox {
        border_inner(b, radius, *border).unwrap_or((b, radius))
    } else {
        (b, radius)
    };
    // A background clipped to the text is painted with the text.
    if let Some(bg) = background.filter(|c| !c.is_transparent())
        && decoration.background_clip != BackgroundClip::Text
    {
        fill(target, clip.0, clip.1, k, bg);
    }
    if let Some(img) = effects::box_background(node) {
        effects::record_background(target, node, img, clip, text);
    }
    if let Some(color) = border_color.filter(|c| !c.is_transparent()) {
        if node.look.border_style == BorderStyle::Solid {
            border_band(target, b, radius, *border, k, color);
        } else {
            patterned_border(target, b, radius, k, *border, node.look.border_style, color);
        }
    }
    if let Some(layer) = &decoration.inset {
        // Placed against the padding box, as an absolute pseudo-element's
        // `inset-*` is.
        let padding = border_inner(b, radius, *border).map_or(b, |(p, _)| p);
        record_inset(target, padding, layer);
    }
    if let Some(bar) = decoration
        .edge_bar
        .filter(|e| e.width > 0.0 && !e.color.is_transparent())
    {
        use crate::element::Side;
        let w = bar.width.min(b.width).min(b.height);
        let bounds = match bar.side {
            Side::Top => Bounds { height: w, ..b },
            Side::Bottom => Bounds {
                y: b.bottom() - w,
                height: w,
                ..b
            },
            Side::Left => Bounds { width: w, ..b },
            Side::Right => Bounds {
                x: b.right() - w,
                width: w,
                ..b
            },
        };
        target.items.push(Item::Rect {
            bounds,
            color: bar.color,
        });
    }
}

/// Whether `node` paints a box of its own, one that can be seen apart from
/// what it holds: what [`record_box`] and the overlay chunk draw for it. A
/// background or an image clipped to its text is none.
pub(crate) fn paints_box(node: &FrameNode) -> bool {
    let look = &node.look;
    let shows = |c: Option<Color>| c.is_some_and(|c| !c.is_transparent());
    let shadowed = |s: &crate::style::Shadows| s.iter().any(|s| !s.color.is_transparent());
    let bordered = |w: Edges<f32>, c| shows(c) && [w.top, w.right, w.bottom, w.left].iter().any(|w| *w > 0.0);
    let colored = |i: &crate::style::BackgroundImage| {
        let mut stops = i.gradient.stops.iter();
        stops.any(|s| shows(Some(s.color.resolve(look.text.color))))
    };
    let of = &look.decoration;
    node.span.is_none()
        && ((shows(look.background) && of.background_clip != BackgroundClip::Text)
            || effects::box_background(node).is_some_and(colored)
            || bordered(look.border, look.border_color)
            || shadowed(&look.shadows)
            || look.ring.is_some_and(|r| r.width > 0.0 && shows(Some(r.color)))
            || of.backdrop.is_some_and(|b| !b.is_identity())
            || of.edge_bar.is_some_and(|b| b.width > 0.0 && shows(Some(b.color)))
            || of.overlay.is_some_and(|b| b.width > 0.0 && shows(Some(b.color)))
            || of.inset.as_ref().is_some_and(|l| {
                shows(l.background) || bordered(Edges::all(l.border), l.border_color) || shadowed(&l.shadows)
            }))
}

/// `b` filled in `color`, its corners of used radii `radius` curving as `k`.
fn fill(target: &mut Target<'_>, b: Bounds, radius: Corners, k: f32, color: Color) {
    if (k - crate::shape::ROUND).abs() > f32::EPSILON && !radius.is_zero() {
        target.items.push(Item::Superellipse {
            outer: b,
            outer_radius: radius,
            inner: Bounds::default(),
            inner_radius: Corners::default(),
            k,
            color,
        });
    } else {
        target.items.push(Item::RoundedRect {
            bounds: b,
            radius,
            color,
        });
    }
}

/// What lies between `outer` and `inner` (each a box and its radii), in `color`.
fn band(target: &mut Target<'_>, outer: (Bounds, Corners), inner: (Bounds, Corners), k: f32, color: Color) {
    if (k - crate::shape::ROUND).abs() > f32::EPSILON && !outer.1.is_zero() {
        target.items.push(Item::Superellipse {
            outer: outer.0,
            outer_radius: outer.1,
            inner: inner.0,
            inner_radius: inner.1,
            k,
            color,
        });
    } else {
        target.items.push(Item::Band {
            outer: outer.0,
            outer_radius: outer.1,
            inner: inner.0,
            inner_radius: inner.1,
            color,
        });
    }
}

/// A border of `widths` inside `b` (used radii `radius`): its inner edge's
/// corners are the outer ones less the wider of the two sides meeting there.
fn border_band(target: &mut Target<'_>, b: Bounds, radius: Corners, widths: Edges<f32>, k: f32, color: Color) {
    if let Some(inner) = border_inner(b, radius, widths) {
        band(target, (b, radius), inner, k, color);
    }
}

/// The resulting path lives in the retained display list. Its coordinates
/// are local to the snapped box, so a move can keep the same raster path.
fn patterned_border(
    target: &mut Target<'_>,
    b: Bounds,
    radius: Corners,
    k: f32,
    widths: Edges<f32>,
    style: BorderStyle,
    color: Color,
) {
    if b.is_empty() || !b.width.is_finite() || !b.height.is_finite() {
        return;
    }
    let dotted = style == BorderStyle::Dotted;
    let width = |w: f32, extent: f32| {
        let limit = if dotted { b.width.min(b.height) } else { extent };
        if w.is_finite() { w.clamp(0.0, limit) } else { 0.0 }
    };
    let top = width(widths.top, b.height);
    let right = width(widths.right, b.width);
    let bottom = width(widths.bottom, b.height);
    let left = width(widths.left, b.width);
    let widths = [top, right, bottom, left];
    if widths == [0.0; 4] {
        return;
    }
    let uniform = widths == [top; 4];
    let local = Bounds { x: 0.0, y: 0.0, ..b };
    let mut emit = |path, w| {
        let stroke = if dotted { Stroke::round(w) } else { Stroke::new(w) };
        target.items.push(Item::Path {
            origin: (b.x, b.y),
            path,
            style: PathStyle::stroke(Gradient::Solid(color), stroke),
        });
    };
    let half = Edges {
        top: top * 0.5,
        right: right * 0.5,
        bottom: bottom * 0.5,
        left: left * 0.5,
    };
    let Some((center, mut radii)) = border_inner(local, radius, half) else {
        return;
    };
    if !uniform
        && !radius.is_zero()
        && let Some((inner, inner_radii)) = border_inner(
            local,
            radius,
            Edges {
                top,
                right,
                bottom,
                left,
            },
        )
        && !inner.is_empty()
    {
        // Corresponding points of the two contours are linear in the box
        // edges and corner radius. Average the solid band's *used* radii,
        // including corners where the inner radius collapsed to zero.
        let inner_radii = crate::shape::Shape::Rounded(inner_radii).used(inner.width, inner.height);
        radii = Corners {
            top_left: f32::midpoint(radius.top_left, inner_radii.top_left),
            top_right: f32::midpoint(radius.top_right, inner_radii.top_right),
            bottom_right: f32::midpoint(radius.bottom_right, inner_radii.bottom_right),
            bottom_left: f32::midpoint(radius.bottom_left, inner_radii.bottom_left),
        };
    }
    if uniform && radius != Corners::default() && !center.is_empty() {
        let path = if k == 1.0 {
            Path::rounded_rect(center, radii)
        } else {
            Path::superellipse(center, radii, k)
        }
        .build();
        emit(pattern_border_path(path, top, dotted, true), top);
        return;
    }
    let rounded = !radii.is_zero() && !center.is_empty();
    let sides = if rounded {
        if k == crate::shape::ROUND {
            rounded_border_sides(center, radii)
        } else {
            Path::superellipse_sides(center, radii, k)
        }
    } else {
        // At square corners a dot's centre needs room for its own cap.
        // For butt marks the horizontal sides own the corners.
        let ends = |a: f32, c: f32, extent: f32, cap: f32| {
            let far = (extent - cap).max(cap);
            let start = a.clamp(cap, far);
            (start, (extent - c).clamp(start, far))
        };
        let [
            (top_l, top_r),
            (right_t, right_b),
            (bottom_l, bottom_r),
            (left_t, left_b),
        ] = if dotted {
            [
                ends(half.left, half.right, b.width, half.top),
                ends(half.top, half.bottom, b.height, half.right),
                ends(half.left, half.right, b.width, half.bottom),
                ends(half.top, half.bottom, b.height, half.left),
            ]
        } else {
            let bottom_edge = (b.height - bottom).max(top);
            [(0.0, b.width), (top, bottom_edge), (0.0, b.width), (top, bottom_edge)]
        };
        [
            ((top_l, half.top), (top_r, half.top)),
            ((b.width - half.right, right_t), (b.width - half.right, right_b)),
            ((bottom_r, b.height - half.bottom), (bottom_l, b.height - half.bottom)),
            ((half.left, left_b), (half.left, left_t)),
        ]
        .map(|((x, y), (u, v))| Path::builder().move_to(x, y).line_to(u, v).build())
    };
    let mut combined = Path::builder();
    for (side, w) in sides.into_iter().zip(widths) {
        if w <= 0.0 {
            continue;
        }
        let side = if dotted && rounded {
            dot_centers(&side, local, w / 2.0)
        } else {
            side
        };
        if side.is_empty() {
            continue;
        }
        let side = pattern_border_path(side, w, dotted, false);
        if uniform {
            combined = combined.append_contours(&side);
        } else {
            emit(side, w);
        }
    }
    if uniform {
        emit(combined.build(), top);
    }
}

/// Shorten a rounded side to where its dot centres have room for a full cap.
/// Each straight or corner segment is monotonic on both axes.
fn dot_centers(side: &Path, b: Bounds, cap: f32) -> Path {
    let mut path = Path::builder();
    let mut pen = None;
    for c in side.subpaths().into_iter().flat_map(|s| s.curves) {
        let start = c.start();
        let end = c.end();
        let mut from = 0.0_f32;
        let mut to = 1.0_f32;
        for (axis, (a, z, extent)) in start
            .into_iter()
            .zip(end)
            .zip([b.width, b.height])
            .map(|((a, z), extent)| (a, z, extent))
            .enumerate()
        {
            let (low, high) = (cap, extent - cap);
            if a.max(z) < low || a.min(z) > high {
                to = -1.0;
                break;
            }
            let find = |edge, increasing| {
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..24 {
                    let mid = f32::midpoint(lo, hi);
                    if (c.eval(mid).get(axis).copied().unwrap_or(0.0) < edge) == increasing {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                (lo, hi)
            };
            if a < low || a > high {
                from = from.max(find(a.clamp(low, high), a < z).1);
            }
            if z < low || z > high {
                to = to.min(find(z.clamp(low, high), a < z).0);
            }
        }
        if from <= to {
            let piece = c.segment(from, to);
            let [x, y] = piece.start();
            if pen != Some([x, y]) {
                path = path.move_to(x, y);
            }
            path = path.curve(&piece);
            pen = Some(piece.end());
        }
    }
    path.build()
}

/// Split a rounded centreline at the diagonals of its corners when width
/// differs by side. A uniform rounded border uses the closed contour above.
fn rounded_border_sides(b: Bounds, r: Corners) -> [Path; 4] {
    let r = crate::shape::Shape::Rounded(r).used(b.width, b.height);
    let path = Path::rounded_rect(b, r).build();
    let mut curves = path.subpaths().into_iter().flat_map(|s| s.curves);
    let sections = [r.top_right, r.bottom_right, r.bottom_left, r.top_left]
        .map(|radius| (curves.next(), if radius > 0.0 { curves.next() } else { None }));
    let [top, right, bottom, left] = sections;
    [(left.1, top), (top.1, right), (right.1, bottom), (bottom.1, left)].map(|(before, (straight, after))| {
        let mut path = PathBuilder::default();
        for (j, c) in before
            .map(|c| c.segment(0.5, 1.0))
            .into_iter()
            .chain(straight)
            .chain(after.map(|c| c.segment(0.0, 0.5)))
            .enumerate()
        {
            if j == 0 {
                let [x, y] = c.start();
                path = path.move_to(x, y);
            }
            path = path.curve(&c);
        }
        path.build()
    })
}

fn pattern_border_path(path: Path, width: f32, dotted: bool, closed: bool) -> Path {
    let length = path.dash_length();
    if dotted && length <= f64::from(width) {
        let [l, t, r, b] = path.bounds();
        let (x, y) = (f32::midpoint(l, r), f32::midpoint(t, b));
        return Path::builder().move_to(x, y).line_to(x, y).build();
    }
    let mark = if dotted { 0.0 } else { width * 3.0 };
    fitted_dash(length, mark, width * 2.0, closed)
        .map(|dash| path.dashed(&dash))
        .unwrap_or(path)
}

/// The inner edge of a border of `widths` inside `b` (used radii
/// `radius`), `None` when no side has width.
fn border_inner(b: Bounds, radius: Corners, widths: Edges<f32>) -> Option<(Bounds, Corners)> {
    let w = widths;
    if !(w.top > 0.0 || w.right > 0.0 || w.bottom > 0.0 || w.left > 0.0) {
        return None;
    }
    let inner = b.inset(w.top, w.right, w.bottom, w.left);
    let inner_radius = Corners {
        top_left: (radius.top_left - w.top.max(w.left)).max(0.0),
        top_right: (radius.top_right - w.top.max(w.right)).max(0.0),
        bottom_right: (radius.bottom_right - w.bottom.max(w.right)).max(0.0),
        bottom_left: (radius.bottom_left - w.bottom.max(w.left)).max(0.0),
    };
    Some((inner, inner_radius))
}

/// An inset layer of a node whose border box is `b`: its shadows, fill and
/// border, its shape resolved against its own box.
fn record_inset(target: &mut Target<'_>, b: Bounds, layer: &crate::shape::InsetLayer) {
    let e = layer.inset;
    let at = b.inset(e.top, e.right, e.bottom, e.left);
    if at.is_empty() {
        return;
    }
    let at = target.snapped(at);
    let radius = layer.shape.used(at.width, at.height);
    let k = layer.shape.curve();
    for s in layer.shadows.iter().filter(|s| !s.color.is_transparent()) {
        target.items.push(Item::Shadow {
            bounds: at,
            radius,
            curve: k,
            shadow: *s,
        });
    }
    if let Some(bg) = layer.background.filter(|c| !c.is_transparent()) {
        fill(target, at, radius, k, bg);
    }
    if let Some(color) = layer.border_color.filter(|c| !c.is_transparent()) {
        border_band(target, at, radius, Edges::all(layer.border), k, color);
    }
}

/// The border a node paints over its content and children
/// ([`crate::shape::OverlayBorder`]), along its shape, blended with what
/// lies below as it asks.
pub(crate) fn record_overlay(target: &mut Target<'_>, node: &FrameNode) {
    let Some(o) = node
        .look
        .decoration
        .overlay
        .filter(|o| o.width > 0.0 && !o.color.is_transparent())
    else {
        return;
    };
    let b = target.snapped(node.bounds(SIGHT));
    let radius = node.look.shape.used(b.width, b.height);
    let k = node.look.shape.curve();
    // Along the padding box's edge and its inner corners, as an absolute
    // `after:inset-0` with the node's corners is.
    let (b, radius) = border_inner(b, radius, node.look.border).unwrap_or((b, radius));
    if o.blend == crate::shape::Blend::Normal {
        border_band(target, b, radius, Edges::all(o.width), k, o.color);
        return;
    }
    if let Some((inner, inner_radius)) = border_inner(b, radius, Edges::all(o.width)) {
        target.items.push(Item::Blended {
            outer: b,
            outer_radius: radius,
            inner,
            inner_radius,
            curve: k,
            color: o.color,
            blend: o.blend,
        });
    }
}

/// Record what the node holds.
fn record_content(target: &mut Target<'_>, node: &FrameNode, text: &mut TextSystem, caret_shown: bool) {
    let marks = node.text_marks.as_ref().map_or(&[][..], |m| m.fragments.as_slice());
    match &node.content {
        Content::None => {}
        Content::Figures(shapes) => {
            let b = target.snapped(node.bounds(SIGHT));
            for shape in shapes {
                target.items.push(Item::Path {
                    origin: (b.x, b.y),
                    path: shape.path.clone(),
                    style: shape.style.clone(),
                });
            }
        }
        Content::Drawn(d) => {
            let key = foldhash::fast::FixedState::with_seed(0x51c7_d2a9).hash_one(node.id.published());
            d.shape(text);
            d.draw(node.content_box(SIGHT), target.scale, key, target.items);
        }
        Content::Image { source, radius } => {
            target.items.push(Item::Image {
                source: source.clone(),
                bounds: target.snapped(node.bounds(SIGHT)),
                radius: *radius,
                curve: node.look.shape.curve(),
            });
        }
        Content::Text {
            content,
            text: t,
            runs,
            boxes,
        } => {
            let area = &node.content_box(SIGHT);
            let p = Paragraph { content, runs, boxes };
            record_mark_fills(target, marks, *area);
            if node.look.decoration.background_clip == BackgroundClip::Text {
                effects::record_text_through(target, node, text, p, t, text_width(t, area));
            } else {
                text.draw_with_marks(
                    target,
                    p,
                    t,
                    text_width(t, area),
                    (area.x, area.y),
                    1.0,
                    (marks, area.x, None),
                    None,
                );
            }
            record_handles(target, node, *area);
        }
        Content::Icon {
            icon,
            color,
            stroke_width,
        } => {
            let scale = target.scale;
            let side = node.bounds(SIGHT).width.min(node.bounds(SIGHT).height);
            target.items.push(Item::Icon {
                icon: *icon,
                size: physical(side, scale),
                color: *color,
                stroke_width: *stroke_width,
                x: physical_pos(node.bounds(SIGHT).x + (node.bounds(SIGHT).width - side) / 2.0, scale),
                y: physical_pos(node.bounds(SIGHT).y + (node.bounds(SIGHT).height - side) / 2.0, scale),
            });
        }
        Content::Input {
            edit,
            preedit,
            placeholder,
            placeholder_color,
            selection_color,
            line_colors,
            text: t,
            focused,
            multiline,
            ..
        } => {
            let area = &node.content_box(SIGHT);
            // Under the field's scroll offset (its content transform) and
            // clipped to it ([`Placed::field`]): laid out unscrolled.
            let it = input_text(text, &edit.text, t, *area, *multiline, *focused, (0.0, 0.0));
            let (line_t, width, origin) = (it.t, it.width, it.origin);
            let caret = text.caret(&edit.text, &line_t, width, edit.caret);
            record_mark_fills(target, marks, *area);
            if *focused && edit.has_selection() {
                let (from, to) = edit.selection();
                let mut boxes = text.selection(&*edit.text, &line_t, width, from, to);
                if *multiline {
                    let breaks = |part: Option<&str>, at: fn(&str) -> bool| part.is_some_and(at);
                    // From the end of a line, its line break is the first
                    // thing selected.
                    if breaks(edit.text.get(from..to), |t| t.starts_with('\n'))
                        && !breaks(edit.text.get(..from), |t| t.is_empty() || t.ends_with('\n'))
                    {
                        let end = text.caret(&edit.text, &line_t, width, from);
                        boxes.insert(
                            0,
                            Bounds {
                                x: end.x,
                                y: end.y,
                                width: 0.0,
                                height: end.height,
                            },
                        );
                    }
                    let band = Band {
                        after: breaks(edit.text.get(..to), |t| t.ends_with('\n')),
                        ..Band::default()
                    };
                    band.fill(
                        &mut boxes,
                        Lines {
                            width: area.width,
                            height: area.height,
                            rtl: line_t.direction == Direction::Rtl,
                        },
                    );
                }
                for r in boxes {
                    let b = Bounds {
                        x: origin.0 + r.x,
                        y: origin.1 + r.y,
                        ..r
                    };
                    target.fill_rect(behind_lines(target, b), *selection_color);
                }
            }
            if edit.text.is_empty() {
                text.draw(
                    target,
                    &**placeholder,
                    &ResolvedText {
                        color: *placeholder_color,
                        ..line_t.clone()
                    },
                    width,
                    origin,
                    1.0,
                );
            } else {
                let runs: Vec<_> = edit
                    .labels()
                    .iter()
                    .map(|chip| crate::text::Run {
                        range: chip.range.clone(),
                        text: ResolvedText {
                            color: chip.color,
                            ..line_t.clone()
                        },
                        background: Some(chip.color.opacity(0.14)),
                        radius: 6.,
                        padding: crate::style::Edges {
                            top: 2.,
                            bottom: 2.,
                            left: 0.,
                            right: 0.,
                        },
                    })
                    .collect();
                text.draw_with_marks(
                    target,
                    crate::text::Paragraph::new(&edit.text, &runs),
                    &line_t,
                    width,
                    origin,
                    1.0,
                    (marks, area.x, None),
                    line_colors.as_ref().map(|colors| crate::text::Shades {
                        colors,
                        offsets: edit.offsets(*preedit),
                    }),
                );
            }
            for chip in edit.labels().iter() {
                let start = text.caret(&edit.text, &line_t, width, chip.range.start);
                let scale = target.scale;
                let side = 14.;
                target.items.push(Item::Icon {
                    icon: chip.icon,
                    size: physical(side, scale),
                    color: chip.color,
                    stroke_width: 2.,
                    x: physical_pos(origin.0 + start.x + 7., scale),
                    y: physical_pos(origin.1 + start.y + (start.height - side) / 2., scale),
                });
            }
            // What an input method is composing is underlined, as a
            // browser marks a composition, until it is committed.
            if let Some((from, to)) = *preedit {
                for r in text.selection(&*edit.text, &line_t, width, from, to) {
                    let b = Bounds {
                        x: origin.0 + r.x,
                        y: origin.1 + r.y + r.height - 1.0,
                        width: r.width,
                        height: 1.0,
                    };
                    target.fill_rect(b, t.color);
                }
            }
            if caret_shown {
                let b = Bounds {
                    // Kept in a box its text wraps or is aligned in (one
                    // that scrolls holds its caret's pixel: `field_reach`).
                    x: if width.is_some() {
                        (origin.0 + caret.x).min(area.right() - 1.0)
                    } else {
                        origin.0 + caret.x
                    },
                    y: origin.1 + caret.y,
                    width: 1.0,
                    height: caret.height,
                };
                target.fill_rect(b, t.color);
            }
        }
    }
}

#[cfg(test)]
crate::engine::engine_local! {
    [Fork] static MARK_FILLS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn take_mark_fills() -> u64 {
    MARK_FILLS.with(|count| count.replace(0))
}

/// `b`, filled behind a line of text, on device pixels as boxes are: two clear
/// fills that met inside a pixel would show a paler line there. Where one
/// line's fill ends and the next one's starts are worked out apart and may
/// differ in their last bit, so both are taken to the 1/64 px Blink keeps
/// (`LayoutUnit`) first: one edge, on one side of the half of a pixel.
fn behind_lines(target: &Target<'_>, b: Bounds) -> Bounds {
    target.snapped(b.snapped(crate::text::LAYOUT_UNITS))
}

fn record_mark_fills(target: &mut Target<'_>, marks: &[crate::text::MarkFragment], area: Bounds) {
    let cull = target.cull;
    let first = cull.map_or(0, |cull| {
        marks.partition_point(|mark| area.y + mark.rect.bounds.bottom() <= cull.y)
    });
    let visible = marks
        .get(first..)
        .unwrap_or_default()
        .iter()
        .take_while(|mark| cull.is_none_or(|cull| area.y + mark.rect.bounds.y < cull.bottom()));
    for mark in visible {
        if let Some(color) = mark.fill {
            #[cfg(test)]
            MARK_FILLS.with(|count| count.set(count.get().saturating_add(1)));
            let b = mark.rect.bounds.translated(area.x, area.y);
            target.fill_rect(behind_lines(target, b), color);
        }
    }
}

/// The handles of what is selected in a node whose text's box is `area`: over
/// the text of a paragraph, under that of an input.
fn record_handles(target: &mut Target<'_>, node: &FrameNode, area: Bounds) {
    use crate::text::handle::{knob, line};
    for h in handles(node) {
        let at = h.at.translated(area.x, area.y);
        target.fill_rect(line(at), h.color);
        let knob = knob(h.end, at);
        fill(
            target,
            knob,
            Corners::all(knob.width / 2.0),
            crate::shape::ROUND,
            h.color,
        );
    }
}

/// What differs between two scenes recorded from one frame, with property
/// ids read as what they name (ids are kept across frames, so two painters
/// number them apart); `None` when they paint the same. Only what the window
/// shows is compared: a kept chunk recorded within its old cull rect holds
/// less (or more) beyond the window than one recorded now, and records
/// again before that part can show.
pub(crate) fn scene_differs(frame: &Frame, a: &Scene, b: &Scene) -> Option<String> {
    let a = &*crate::compositor::resolve_layout_scene(a);
    let b = &*crate::compositor::resolve_layout_scene(b);
    // Compare the actual wheel-routing tables. Transform IDs and scroll
    // instance numbers belong to their painter, while node keys survive
    // the cold record.
    let barrier = |s: &Scene| s.compositing.hits.iter().position(|h| h.target.key == NodeKey::new(0));
    let blocked_hits = |h: &&Hit| h.below_modal;
    let blocked_scroll = |s: &&ScrollNode| s.below_modal;
    if barrier(a) != barrier(b)
        || !a
            .compositing
            .hits
            .iter()
            .filter(blocked_hits)
            .map(|h| h.target.key)
            .eq(b.compositing.hits.iter().filter(blocked_hits).map(|h| h.target.key))
        || !a
            .compositing
            .scrollers
            .iter()
            .filter(blocked_scroll)
            .map(|s| s.key)
            .eq(b.compositing.scrollers.iter().filter(blocked_scroll).map(|s| s.key))
    {
        return Some("modal floor differs in the compositor hit or scroll table".into());
    }
    let recipients_a = &a.compositing.recipients;
    let recipients_b = &b.compositing.recipients;
    if recipients_a.len() != recipients_b.len() {
        return Some("pointer-transparent recipient table has a different length".into());
    }
    for (x, y) in recipients_a.iter().zip(recipients_b.iter()) {
        let origin_a = a.properties.transform(x.transform).offset;
        let origin_b = b.properties.transform(y.transform).offset;
        if x.target.key != y.target.key
            || x.rect.translated(origin_a.0, origin_a.1) != y.rect.translated(origin_b.0, origin_b.1)
            || !a
                .properties
                .matrices(x.transform, 0)
                .eq(b.properties.matrices(y.transform, 0))
            || !same_recipient_text(x, &a.properties, y, &b.properties)
        {
            return Some(format!("recipient geometry differs at {:?}", x.target.key));
        }
    }
    if let Some(d) = tables_differ(frame, a, b) {
        return Some(d);
    }
    type Shown<'s> = (Vec<&'s Item>, Vec<crate::scene::Depends>);
    /// A chunk's items the window shows, under all its state depends on,
    /// read as values ([`Properties::depends`]: every clip, transform and
    /// effect its state reaches, not only its own, its groups numbered in
    /// `groups`).
    fn shown<'s>(s: &'s Scene, c: &'s Chunk, groups: &mut crate::scene::Groups) -> Option<Shown<'s>> {
        let p = &s.properties;
        let turned = p.matrices(c.state.transform, 0).next().is_some();
        let o = p.transform(c.state.transform).offset;
        let (mut x_min, mut y_min) = (0.0_f32, 0.0_f32);
        let (mut w, mut h) = (
            crate::convert::u32_to_f32(s.size.0),
            crate::convert::u32_to_f32(s.size.1),
        );
        // Within each clip of its chain too, each moved into window pixels
        // by its own transform before they are intersected (a scrolled
        // child clip lies elsewhere in its own space than in its parent's).
        // A clip under a scale or turn is not culled by.
        for (_, k) in p.clip_chain(c.state.clip) {
            if p.matrices(k.transform, 0).next().is_some() {
                continue;
            }
            let t = p.transform(k.transform).offset;
            let b = k.clip.bounds.translated(t.0, t.1);
            x_min = x_min.max(b.x * s.scale);
            y_min = y_min.max(b.y * s.scale);
            w = w.min(b.right() * s.scale);
            h = h.min(b.bottom() * s.scale);
        }
        // Clips that do not meet leave nothing to paint, whatever an item
        // reaches (one spanning both would pass each bound on its own).
        if x_min >= w || y_min >= h {
            return None;
        }
        let items: Vec<&Item> = c
            .display
            .items
            .iter()
            .filter(|item| {
                turned
                    || item.reach(s.scale).is_none_or(|r| {
                        let (x0, y0) = (o.0.mul_add(s.scale, r[0]), o.1.mul_add(s.scale, r[1]));
                        let (x1, y1) = (o.0.mul_add(s.scale, r[2]), o.1.mul_add(s.scale, r[3]));
                        x1 > x_min && y1 > y_min && x0 < w && y0 < h
                    })
            })
            .collect();
        (!items.is_empty()).then(|| (items, p.depends(c.state, groups)))
    }
    let name = |id: ChunkId| {
        frame
            .entries()
            .find_map(|(i, n)| {
                [Role::Chunk, Role::Overlay, Role::Thumb]
                    .into_iter()
                    .any(|r| key(n.id, r) == id.get())
                    .then_some(i)
            })
            .map_or_else(|| format!("{id:?}"), |i| frame.path_of(i).to_string())
    };
    if a.background != b.background || a.size != b.size || a.scale != b.scale {
        return Some("the target".to_owned());
    }
    fn list(s: &Scene) -> Vec<(ChunkId, Shown<'_>)> {
        // One numbering of its effect groups a scene, in paint order.
        let mut groups = crate::scene::Groups::default();
        s.chunks
            .iter()
            .filter_map(|c| shown(s, c, &mut groups).map(|x| (c.id, x)))
            .collect()
    }
    let (x, y) = (list(a), list(b));
    if x.len() != y.len() {
        let ids = |l: &[(ChunkId, Shown<'_>)]| l.iter().map(|c| c.0).collect::<std::collections::BTreeSet<_>>();
        let (i, j) = (ids(&x), ids(&y));
        return Some(format!(
            "{} chunks shown against {}: only here {:?}, only there {:?}",
            x.len(),
            y.len(),
            i.difference(&j).take(8).map(|&c| name(c)).collect::<Vec<_>>(),
            j.difference(&i)
                .take(8)
                .map(|&c| format!(
                    "{} (here {:?}, there {:?})",
                    name(c),
                    a.chunks
                        .iter()
                        .find(|k| k.id == c)
                        .map(|k| (k.display.items.len(), a.properties.transform(k.state.transform).offset)),
                    b.chunks
                        .iter()
                        .find(|k| k.id == c)
                        .map(|k| (k.display.items.len(), b.properties.transform(k.state.transform).offset))
                ))
                .collect::<Vec<_>>()
        ));
    }
    for ((ia, (items_a, state_a)), (ib, (items_b, state_b))) in x.iter().zip(&y) {
        if ia != ib {
            return Some(format!("chunk {} where {} is", name(*ia), name(*ib)));
        }
        if items_a != items_b {
            return Some(format!(
                "chunk {}'s items:\n{items_a:?}\nagainst\n{items_b:?}",
                name(*ia)
            ));
        }
        if state_a != state_b {
            return Some(format!("chunk {}'s state: {state_a:?} against {state_b:?}", name(*ia)));
        }
    }
    None
}

/// Cold text comparisons read the scroll transform's value. Its ID is
/// assigned by each painter independently, like the border box's ID.
fn same_recipient_text(x: &RecipientGeometry, a: &Properties, y: &RecipientGeometry, b: &Properties) -> bool {
    let (Some(left), Some(right)) = (&x.text, &y.text) else {
        return x.text.is_none() && y.text.is_none();
    };
    same_text(left, a, x.transform, right, b, y.transform)
}

/// Whether two shown texts are the same, a field's scroll read as the
/// value its transform has (each painter numbers transforms its own way),
/// each from the box it is shown in (`boxed_a`, `boxed_b`).
fn same_text(left: &ShownText, a: &Properties, boxed_a: u32, right: &ShownText, b: &Properties, boxed_b: u32) -> bool {
    let without_scroll_id = |t: &ShownText| {
        let mut t = t.clone();
        if let ShownText::Field { scrolls, .. } = &mut t {
            *scrolls = None;
        }
        t
    };
    left.scrolled(a, boxed_a) == right.scrolled(b, boxed_b) && without_scroll_id(left) == without_scroll_id(right)
}

/// What differs between two scenes' hit, scroll, moving and text tables,
/// each entry read as a value: its property state as what it depends on
/// ([`Properties::depends`], ids being each painter's own), a box's scroll
/// container by its key. The cold referee of the tables a record patches
/// in place ([`Painter::patch_tables`]): a cold record walks the frame
/// whole, never patches. Scroll instances are each painter's own and are
/// not compared. A container's `recorded` range is the window its content
/// was last recorded for, which a live painter keeps from an earlier offset
/// while a scroll stays inside it and a cold one records afresh at the
/// present offset (history, not a value of the frame): it is judged by
/// what it promises instead, that the live recording covers the offset it
/// is drawn at. A plain container's extents (`max`, `start`, `end`) are
/// values of the frame and are compared; a virtual list's are estimates
/// from the rows it has measured so far, which a cold layout has not, so
/// they are judged against the list's own live layout (`frame`, `a`'s),
/// with the range it built: an entry the patch left stale differs from it
/// (review r1 P1).
fn tables_differ(frame: &Frame, a: &Scene, b: &Scene) -> Option<String> {
    let (ca, cb) = (&a.compositing, &b.compositing);
    let mut groups = (crate::scene::Groups::default(), crate::scene::Groups::default());
    let state = |h: &Hit| State {
        transform: h.transform,
        clip: h.clip,
        effect: h.effect,
    };
    let scroller_key = |c: &Compositing, s: Option<u32>| {
        s.map(|i| usize::try_from(i).ok().and_then(|i| c.scrollers.get(i)).map(|n| n.key))
    };
    if ca.hits.len() != cb.hits.len() {
        return Some(format!("{} hits against {}", ca.hits.len(), cb.hits.len()));
    }
    if ca.dismiss_open != cb.dismiss_open {
        return Some(format!(
            "a layer a press outside dismisses: shown {} against {}",
            ca.dismiss_open, cb.dismiss_open
        ));
    }
    // A node's slot is its own frame's address: a cold frame numbers its
    // slots its own way. Its key and its owner name it in both.
    let named = |t: &HitTarget| (t.key, t.owner);
    for (i, (x, y)) in ca.hits.iter().zip(cb.hits.iter()).enumerate() {
        let same = named(&x.target) == named(&y.target)
            && x.rect == y.rect
            && x.shape == y.shape
            && x.slop == y.slop
            && x.wheel == y.wheel
            && x.cursor == y.cursor
            && x.window == y.window
            && x.drawing == y.drawing
            && x.below_modal == y.below_modal
            && scroller_key(ca, x.scroller) == scroller_key(cb, y.scroller)
            && a.properties.depends(state(x), &mut groups.0) == b.properties.depends(state(y), &mut groups.1);
        if !same {
            return Some(format!("hit {i} differs:\n{x:?}\nagainst\n{y:?}"));
        }
    }
    // What each hit was in, by the hits among it: slots are each frame's own.
    let by_slot = |c: &Compositing| -> crate::hash::Map<crate::layout::Slot, NodeKey> {
        c.hits
            .iter()
            .filter_map(|h| Some((h.target.slot?, h.target.key)))
            .collect()
    };
    let (keys_a, keys_b) = (by_slot(ca), by_slot(cb));
    for (x, y) in ca.hits.iter().zip(cb.hits.iter()) {
        let (Some(slot_a), Some(slot_b)) = (x.target.slot, y.target.slot) else {
            continue;
        };
        let above_a = crate::compositor::above_in(&ca.above, slot_a).map(|s| keys_a.get(&s));
        let above_b = crate::compositor::above_in(&cb.above, slot_b).map(|s| keys_b.get(&s));
        if !above_a.eq(above_b) {
            return Some(format!("what the hit {:?} was in differs", x.target.key));
        }
    }
    if ca.texts.len() != cb.texts.len() {
        return Some(format!("{} hit texts against {}", ca.texts.len(), cb.texts.len()));
    }
    for (x, y) in ca.texts.iter().zip(cb.texts.iter()) {
        let boxed = |c: &Compositing, at: u32| {
            usize::try_from(at)
                .ok()
                .and_then(|at| c.hits.get(at))
                .map_or(0, |h| h.transform)
        };
        if x.0 != y.0 || !same_text(&x.1, &a.properties, boxed(ca, x.0), &y.1, &b.properties, boxed(cb, y.0)) {
            return Some(format!("the text of hit {} differs", x.0));
        }
    }
    if ca.scrollers.len() != cb.scrollers.len() {
        return Some(format!(
            "{} scroll containers against {}",
            ca.scrollers.len(),
            cb.scrollers.len()
        ));
    }
    // The live layout's scroll state of each virtual list, by key: read
    // from the frame, not from any table.
    let mut lists: Option<crate::hash::Map<NodeKey, crate::layout::Scroll>> = None;
    for (x, y) in ca.scrollers.iter().zip(cb.scrollers.iter()) {
        let at = |p: &Properties, t: u32| p.transform(t).offset;
        let estimated = x.built_y.is_some();
        let extents = |s: &ScrollNode| (s.max, s.start, s.end);
        if estimated {
            let lists = lists.get_or_insert_with(|| {
                frame
                    .published_entries()
                    .filter_map(|(_, n)| {
                        n.scroll(SIGHT)
                            .filter(|s| s.built_y().is_some())
                            .map(|s| (NodeKey::of(n.id), s))
                    })
                    .collect()
            });
            let laid = lists.get(&x.key).map(|s| ((s.max, s.start, s.end), s.built_y()));
            if laid != Some((extents(x), x.built_y)) {
                return Some(format!(
                    "virtual list {:?}'s extents differ from its live layout's {laid:?}:\n{x:?}",
                    x.key
                ));
            }
        }
        if x.recorded.is_some_and(|r| r.clamp(x.pos) != x.pos) {
            return Some(format!(
                "scroll container {:?}'s recording does not cover the offset it is drawn at:\n{x:?}",
                x.key
            ));
        }
        let same = x.key == y.key
            && estimated == y.built_y.is_some()
            && (estimated || extents(x) == extents(y))
            && x.owner == y.owner
            && x.offset == y.offset
            && x.applied == y.applied
            && x.pos == y.pos
            && x.user_scroll == y.user_scroll
            && x.built_y == y.built_y
            && x.rtl == y.rtl
            && x.generation == y.generation
            && x.thumb_color == y.thumb_color
            && x.thumb.map(|t| (t.top, t.travel)) == y.thumb.map(|t| (t.top, t.travel))
            && scroller_key(ca, x.parent) == scroller_key(cb, y.parent)
            && x.wheel == y.wheel
            && x.wheel_above == y.wheel_above
            && x.below_modal == y.below_modal
            && at(&a.properties, x.content) == at(&b.properties, y.content);
        if !same {
            return Some(format!("scroll container {:?} differs:\n{x:?}\nagainst\n{y:?}", x.key));
        }
    }
    if ca.moving.len() != cb.moving.len() {
        return Some(format!("{} moving nodes against {}", ca.moving.len(), cb.moving.len()));
    }
    for (x, y) in ca.moving.iter().zip(cb.moving.iter()) {
        let same = x.key == y.key
            && x.moving == y.moving
            && x.space == y.space
            && x.invisible == y.invisible
            && x.turns == y.turns
            && x.endpoints.len() == y.endpoints.len();
        if !same {
            return Some(format!("moving node {:?} differs", x.key));
        }
    }
    if ca.drawings != cb.drawings {
        return Some("the drawings hit-tested differ".into());
    }
    None
}

#[cfg(test)]
#[expect(clippy::arithmetic_side_effects, reason = "test rooms are far from overflowing")]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[derive(Debug)]
    struct TestPicture {
        black: bool,
        panic_on_draw: Arc<AtomicBool>,
    }

    impl PartialEq for TestPicture {
        fn eq(&self, other: &Self) -> bool {
            self.black == other.black && Arc::ptr_eq(&self.panic_on_draw, &other.panic_on_draw)
        }
    }

    impl crate::chunk::Picture for TestPicture {
        fn draw(&self, area: Bounds, _: f32, _: u64, items: &mut Vec<Item>) {
            if self.black {
                items.push(Item::Rect {
                    bounds: area,
                    color: Color::BLACK,
                });
                assert!(
                    !self.panic_on_draw.swap(false, Ordering::Relaxed),
                    "picture panicked after emitting its rectangle"
                );
            }
        }
    }

    fn picture_scene(black: crate::Signal<bool>) -> (crate::Scenario, Arc<AtomicBool>) {
        use crate::prelude::*;
        let panic_on_draw = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&panic_on_draw);
        let mut scene = crate::Scenario::measuring(
            move || {
                crate::div().background(Color::WHITE).child(
                    crate::drawing(move || {
                        crate::chunk::Drawing::new(TestPicture {
                            black: black.get(),
                            panic_on_draw: Arc::clone(&flag),
                        })
                    })
                    .width(40.0)
                    .height(40.0),
                )
            },
            40,
            40,
            1.0,
        )
        .unwrap();
        scene.settle().unwrap();
        (scene, panic_on_draw)
    }

    #[test]
    fn recovered_picture_frame_shows_black_at_center() {
        let black = crate::Signal::new(false);
        let (mut scene, panic_on_draw) = picture_scene(black);
        assert_eq!(scene.shot(false).unwrap().pixel(20, 20), Some([255; 4]));
        scene.act("show black", || black.set(true));
        panic_on_draw.store(true, Ordering::Relaxed);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scene.settle())).is_err());
        assert!(!panic_on_draw.load(Ordering::Relaxed));
        scene.settle().unwrap();
        assert_eq!(scene.shot(false).unwrap().pixel(20, 20), Some([0, 0, 0, 255]));
    }

    #[test]
    fn retry_after_picture_panic_matches_fresh_recording() {
        let black = crate::Signal::new(false);
        let (mut scene, panic_on_draw) = picture_scene(black);
        let mut painter = Painter::default();
        let mut text = TextSystem::new();
        let mut commit = Commit::default();
        let mut record = |p: &mut Painter, f: &Frame| {
            p.record(f, &mut text, (40, 40), 1.0, Color::WHITE, true, &mut commit);
            p.scene()
                .items()
                .filter(|i| matches!(i, Item::Rect { color, .. } if *color == Color::BLACK))
                .count()
        };
        assert_eq!(record(&mut painter, scene.last()), 0);
        scene.act("show black", || black.set(true));
        scene.settle().unwrap();
        panic_on_draw.store(true, Ordering::Relaxed);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| record(&mut painter, scene.last()))).is_err());
        assert!(!panic_on_draw.load(Ordering::Relaxed));
        let expected = record(&mut Painter::default(), scene.last());
        assert_eq!(expected, 1);
        assert_eq!(record(&mut painter, scene.last()), expected);
    }

    #[test]
    fn resizing_a_former_clip_owner_does_no_gpu_work() {
        use crate::div;
        use crate::prelude::*;
        use crate::style::{Overflow, Position};

        let overflow = crate::Signal::new(Overflow::Hidden);
        let height = crate::Signal::new(180.0);
        let mut scene = crate::Scenario::measuring(
            move || {
                div().child(
                    div()
                        .position(Position::Relative)
                        .width(140.0)
                        .height(move || height.get())
                        .overflow(move || overflow.get())
                        .child(
                            div()
                                .position(Position::Absolute)
                                .top(0.0)
                                .left(0.0)
                                .width(60.0)
                                .height(200.0)
                                .background(Color::BLACK),
                        ),
                )
            },
            300,
            400,
            1.0,
        )
        .unwrap();
        scene.settle().unwrap();
        assert!(scene.parts().0.chunks.iter().any(|chunk| chunk.state.clip != 0));
        scene.act("remove overflow clipping", || overflow.set(Overflow::Visible));
        scene.settle().unwrap();
        assert!(scene.parts().0.chunks.iter().all(|chunk| chunk.state.clip == 0));
        let before = scene.parts().1.gpu.read_canvas().unwrap();

        scene.act("shrink the former clip owner", || height.set(110.0));
        let report = scene.frame("shrink without clipping").unwrap();
        let after = scene.parts().1.gpu.read_canvas().unwrap();
        assert!(before == after, "resizing the wrapper leaves the framebuffer identical");
        assert_eq!(
            (
                report.paint.prop_writes,
                report.drawn.clips_written,
                report.drawn.uploaded,
                report.drawn.damage
            ),
            (0, 0, 0, 0),
            "the former clip contributes no property writes, uploads or redraws",
        );

        scene.act("restore overflow clipping", || overflow.set(Overflow::Hidden));
        scene.settle().unwrap();
        let committed = scene.compositor().committed();
        let clip = committed.properties.clip(committed.chunks[0].state.clip).unwrap();
        assert_eq!(clip.clip.bounds.height.to_bits(), 110.0_f32.to_bits());
    }

    #[test]
    fn fx_stroke_pattern_geometry_is_bounded_and_rejects_invalid_widths() {
        let mut items = Vec::new();
        let mut target = Target {
            items: &mut items,
            scale: 1.5,
            size: (96, 96),
            cull: None,
            snap: true,
        };
        let mut b = Bounds {
            x: 0.0,
            y: 0.0,
            width: 96.0,
            height: 96.0,
        };
        for width in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            patterned_border(
                &mut target,
                b,
                Corners::all(6.0),
                1.0,
                Edges::all(width),
                BorderStyle::Dashed,
                Color::BLACK,
            );
            assert!(target.items.is_empty(), "width {width}");
        }
        b.width = 10_000_000.0;
        patterned_border(
            &mut target,
            b,
            Corners::all(6.0),
            1.0,
            Edges::all(0.125),
            BorderStyle::Dotted,
            Color::BLACK,
        );
        let [Item::Path { path, .. }] = target.items.as_slice() else {
            panic!("a uniform rounded border has one path");
        };
        assert!(path.verbs().len() > 8000, "sub-pixel widths still paint");
        assert!(path.verbs().len() <= 16_386, "huge perimeters have bounded geometry");
        assert!(path.points().iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    #[expect(clippy::print_stdout, reason = "the report records deterministic work counts")]
    fn axis_scale_animates_without_layout_or_setup() {
        use crate::prelude::*;
        use std::cell::Cell;
        use std::rc::Rc;

        let scale = crate::Signal::new(1.0);
        let clicks = Rc::new(Cell::new(0));
        let seen = Rc::clone(&clicks);
        let mut s = crate::Scenario::measuring(
            move || {
                let seen = Rc::clone(&seen);
                crate::div().size(pct(100.0)).child(crate::component(move || {
                    crate::div()
                        .width(100.0)
                        .height(40.0)
                        .background(Color::BLACK)
                        .origin(crate::style::Origin::At([crate::style::Calc::default(); 2]))
                        .duration_ms(200.0)
                        .ease(crate::motion::Easing::Linear)
                        .transition(crate::motion::Properties::TRANSFORM)
                        .scale_y(0.5)
                        .scale_x(|| 3.0)
                        .scale_x(move || scale.get())
                        .role(accesskit::Role::Button)
                        .on_click({
                            let seen = Rc::clone(&seen);
                            move |_| seen.set(seen.get() + 1)
                        })
                }))
            },
            240,
            120,
            1.0,
        )
        .expect("a scenario");
        s.play_motion();
        s.settle().expect("mounted");
        let before = crate::component::stats();
        s.act("one binding changes", || scale.set(2.0));
        let start = s.frame("transition starts").expect("a frame");
        assert_eq!(start.bindings, 1);
        assert_eq!(start.layout.ran, Default::default());
        let mut bindings = 0;
        let mut measures = 0;
        let mut placements = 0;
        for ms in [25, 50, 100, 200] {
            s.at(std::time::Duration::from_millis(ms));
            let tick = s.frame("a tick").expect("a frame");
            bindings += tick.bindings;
            measures += tick.layout.measures;
            placements += tick.layout.placements;
            assert_eq!(tick.layout.ran, Default::default());
        }
        let after = crate::component::stats();
        let setups = after.setups - before.setups;
        let unmounts = after.unmounts - before.unmounts;
        println!(
            "AXIS_SCALE-MEASURE playback: setups {setups} unmounts {unmounts} bindings {bindings} measures {measures} placements {placements}"
        );
        assert_eq!((setups, unmounts, bindings, measures, placements), (0, 0, 0, 0, 0));
        s.click(150.0, 10.0);
        s.click(150.0, 30.0);
        assert_eq!(clicks.get(), 1, "hit area is 200×20");
        let access = s.pipeline_mut().access_tree(1.0, "axis scale");
        let (id, _) = access
            .nodes
            .iter()
            .find(|(_, node)| node.role() == accesskit::Role::Button)
            .expect("accessible button");
        let id = *id;
        let tree = accesskit_consumer::Tree::new(access, true);
        let bounds = tree
            .state()
            .node_by_tree_local_id(id, accesskit::TreeId::ROOT)
            .and_then(|node| node.bounding_box())
            .expect("accessible button bounds");
        assert_eq!((bounds.width(), bounds.height()), (200.0, 20.0));
    }

    #[test]
    fn a_caret_blinks_from_its_last_change_until_it_has_been_idle_a_while() {
        let c = CaretClock {
            since: clock::nanos_of(100.0),
            active: true,
        };
        assert!(c.shows(100.0) && c.shows(100.5), "shown at once, for a blink");
        assert!(!c.shows(100.6), "then hidden");
        assert_eq!(c.next_change(100.0), Some(BLINK));
        // 10.2 s on is in a hidden half (the 20th), past the timeout: shown,
        // and nothing more to wake for.
        assert!(c.shows(110.2));
        assert_eq!(c.next_change(110.2), None);
        // The last wake is the timeout itself, in a half that would hide.
        let late = 100.0 + CARET_BLINK_TIMEOUT - 0.1;
        assert!((c.next_change(late).unwrap() - 0.1).abs() < 1e-3);
        // An inactive window shows no caret, and wakes for none.
        let inactive = CaretClock { active: false, ..c };
        assert!(!inactive.shows(100.0));
        assert_eq!(inactive.next_change(100.0), None);
    }

    #[test]
    fn text_range_mark_fill_and_wave_share_the_text_chunk_in_layer_order() {
        use crate::element::IntoElement;
        use crate::style::{DecorationLines, DecorationStyle, TextDecoration};
        use crate::styled::Styled;
        use crate::{TextMark, TextRange};
        let field = crate::TextField::new("marked text");
        field.edit.update(|edit| {
            edit.place(1, false);
            edit.place(4, true);
        });
        let fill = Color::hex(0x00ff_dd00);
        let select = Color::hex(0x0000_44ff);
        let wave = TextDecoration::new(&ResolvedText::root(Color::hex(0x00ee_1122)))
            .lines(DecorationLines::UNDERLINE)
            .style(DecorationStyle::Wavy);
        let field_node = crate::text_input(&field)
            .width(160.0)
            .selection_color(Some(select))
            .marks(vec![TextMark::new(1, TextRange::new(0..6)).fill(fill).line(wave)])
            .into_element();
        let mut text = TextSystem::new();
        let state = crate::layout::UiState {
            focused: Some(field.focus.id()),
            ..Default::default()
        };
        let frame = crate::layout::layout(
            &field_node,
            160.0,
            40.0,
            &state,
            &mut crate::motion::Motion::default(),
            &mut text,
        );
        let scene = Painter::fresh(&frame, &mut text, (160, 40), 1.0);
        let content = scene
            .chunks
            .iter()
            .find(|chunk| {
                chunk
                    .display
                    .items
                    .iter()
                    .any(|item| matches!(item, Item::Glyph { .. }))
            })
            .expect("field content chunk");
        let items = &content.display.items;
        let rect = |of| {
            items
                .iter()
                .position(|item| matches!(item, Item::Rect { color, .. } if *color == of))
        };
        let under = rect(fill).expect("mark fill is in the field content chunk");
        let selection = rect(select).expect("selection fill is in the same chunk");
        let glyph = items
            .iter()
            .position(|item| matches!(item, Item::Glyph { .. }))
            .expect("glyph");
        let wave = items
            .iter()
            .position(|item| matches!(item, Item::Path { .. }))
            .expect("wavy underline");
        assert!(under < selection && selection < glyph && glyph < wave);
    }

    /// With nothing above it that clips, a keystroke would otherwise draw
    /// the whole text again.
    #[test]
    fn an_unclipped_long_input_records_what_its_box_shows() {
        use crate::element::IntoElement;
        use crate::prelude::*;

        let field = crate::TextField::new("line\n".repeat(10_000));
        let node = crate::text_input(&field)
            .multiline()
            .width(200.0)
            .height(600.0)
            .line_height(20.0)
            .into_element();
        let mut text = TextSystem::new();
        let state = crate::layout::UiState::default();
        let mut motion = crate::motion::Motion::default();
        let frame = crate::layout::layout(&node, 200.0, 600.0, &state, &mut motion, &mut text);
        let scene = Painter::fresh(&frame, &mut text, (200, 600), 1.0);
        let lowest = scene
            .chunks
            .iter()
            .flat_map(|chunk| chunk.display.items.iter())
            .filter_map(|item| match item {
                Item::Glyph { y, .. } => Some(*y),
                _ => None,
            })
            .max()
            .expect("the first lines are drawn");
        assert!((600..4700).contains(&lowest), "the lowest line recorded is at {lowest}");
    }

    #[test]
    fn text_range_mark_line_paints_over_background_clipped_text() {
        use crate::element::IntoElement;
        use crate::style::{DecorationLines, DecorationStyle, TextDecoration};
        use crate::styled::Styled;
        use crate::{TextMark, TextRange};

        let wave = TextDecoration::new(&ResolvedText::root(Color::BLACK))
            .lines(DecorationLines::UNDERLINE)
            .style(DecorationStyle::Wavy);
        let paragraph = crate::text("marked text")
            .background(Color::WHITE)
            .background_clip(BackgroundClip::Text)
            .marks(vec![TextMark::new(1, TextRange::new(0..6)).line(wave)])
            .into_element();
        let mut text = TextSystem::new();
        let frame = crate::layout::layout(
            &paragraph,
            160.0,
            40.0,
            &crate::layout::UiState::default(),
            &mut crate::motion::Motion::default(),
            &mut text,
        );
        let scene = Painter::fresh(&frame, &mut text, (160, 40), 1.0);
        let items = scene
            .chunks
            .iter()
            .flat_map(|chunk| &chunk.display.items)
            .collect::<Vec<_>>();
        let glyphs = items
            .iter()
            .position(|item| matches!(item, Item::TextThrough { .. }))
            .expect("glyph mask");
        let wave = items
            .iter()
            .position(|item| matches!(item, Item::Path { .. }))
            .expect("mark line");
        assert!(glyphs < wave);
    }

    /// A caret blinks the same at 262,144 s of uptime (three days, where an
    /// f32 of seconds steps by 1/64 s) as at 1 s: shown and hidden at the
    /// same frames, its next change due at the same time to 1e-4 s.
    #[test]
    fn a_caret_blinks_the_same_at_any_uptime() {
        let ms = |n: u64| n * 1_000_000;
        let blinks = |base: u64| {
            let c = CaretClock {
                since: base + 4_321,
                active: true,
            };
            (0..200_u64)
                .map(|k| {
                    let t = base + ms(7 * k) + 999;
                    (c.shows(t), c.next_change(t))
                })
                .collect::<Vec<_>>()
        };
        let near = blinks(1_000_000_000);
        let far = blinks(262_144 * 1_000_000_000);
        for (k, (a, b)) in near.iter().zip(&far).enumerate() {
            let close = match (a.1, b.1) {
                (Some(x), Some(y)) => (x - y).abs() <= 1e-4,
                (x, y) => x == y,
            };
            assert!(a.0 == b.0 && close, "frame {k}: {a:?} at 1 s, {b:?} at 262,144 s");
        }
    }

    #[test]
    fn a_focused_caret_stops_blinking_once_idle_and_blinks_again_when_typed_at() {
        use crate::div;
        use crate::prelude::*;
        let field = crate::TextField::new("");
        let mut s = crate::app::Scenario::measuring(
            move || {
                div()
                    .padding(10.0)
                    .child(crate::text_input(&field).width(120.0))
                    .into_element()
            },
            200,
            60,
            1.0,
        )
        .expect("a scenario");
        // Its frames recorded cold blink as the live ones do.
        s.check_cold(true);
        s.settle().unwrap();
        s.click(40.0, 20.0);
        s.settle().unwrap();
        let blinks = || clock::next_deadline().is_some();
        assert!(blinks(), "focused: the caret blinks");
        s.at(5.0);
        s.settle().unwrap();
        assert!(blinks(), "still blinking 5 s on");
        s.at(30.0);
        s.settle().unwrap();
        assert!(!blinks(), "idle past the timeout: shown, and nothing wakes for it");
        s.type_text("a");
        s.settle().unwrap();
        assert!(blinks(), "typed at: it blinks again");
        s.at(31.0);
        s.settle().unwrap();
        s.set_window_active(false);
        s.settle().unwrap();
        assert!(!blinks(), "the window lost focus: no caret, nothing wakes");
        s.set_window_active(true);
        s.settle().unwrap();
        assert!(blinks(), "back: it blinks again");
        s.at(60.0);
        s.settle().unwrap();
        assert!(!blinks(), "idle again");
        // Away and back between two frames: it blinks again all the same.
        s.set_window_active(false);
        s.set_window_active(true);
        s.settle().unwrap();
        assert!(blinks(), "refocused between two frames: it blinks again");
    }

    #[test]
    fn the_window_background_is_the_roots_when_it_fills_the_window() {
        // A dark page: what a resize shows past the last frame is dark too.
        use crate::div;
        use crate::prelude::*;
        let dark = Color::hex(0x09090b);
        // The root takes the window; a dark box inside a root of no colour
        // is not the window's.
        let root = |own: bool| {
            move || {
                if own {
                    div().size(pct(100.0)).background(dark).into_element()
                } else {
                    div()
                        .child(div().width(50.0).height(20.0).background(dark))
                        .into_element()
                }
            }
        };
        for (own, want) in [(true, dark), (false, Color::WHITE)] {
            let mut s = crate::app::Scenario::measuring(root(own), 200, 100, 2.0).expect("a scenario");
            s.check_cold(true);
            s.settle().unwrap();
            s.frame("shown").expect("a frame");
            assert_eq!(s.parts().0.background, Some(want), "the root's own colour: {own}");
        }
    }

    fn display(room: usize) -> Arc<Display> {
        Arc::new(Display::new(Vec::with_capacity(room)))
    }

    /// A display that held as many items as its room.
    fn filled(room: usize) -> Arc<Display> {
        let item = Item::RoundedRect {
            bounds: Bounds::default(),
            radius: Corners::all(0.0),
            color: Color::BLACK,
        };
        Arc::new(Display::new(vec![item; room]))
    }

    /// Rooms past [`LARGE_BYTES`].
    fn large_room() -> usize {
        LARGE_BYTES / std::mem::size_of::<Item>() + 1
    }

    fn rooms(pool: &mut Pool, wants: &[usize]) -> Vec<Option<usize>> {
        wants
            .iter()
            .map(|&w| pool.take(w).map(|d| d.items.capacity()))
            .collect()
    }

    #[test]
    fn a_display_is_taken_from_the_class_whose_least_room_holds_what_is_wanted() {
        let mut pool = Pool::default();
        for want in [3, 9, 1000, 0] {
            pool.keep(display(room_for(want)), 0);
        }
        assert_eq!(pool.count, 4);
        // A want of 2 takes from class 2 (rooms 2 to 3), which holds none:
        // the display of room 4 is class 3's, for a want of 3 to 4.
        assert_eq!(
            rooms(&mut pool, &[2, 4, 16, 600, 0, 1]),
            [None, Some(4), Some(16), Some(1024), Some(0), None]
        );
        assert_eq!((pool.count, pool.bytes), (0, 0));
    }

    #[test]
    fn the_pool_keeps_room_for_its_working_set_and_lets_it_go_idle() {
        // Records that each take a thousand displays: the thousand freed
        // are kept, past READY; idle, the caps fall back and what waited
        // goes.
        let mut pool = Pool::default();
        for _ in 0..3 {
            for _ in 0..1000 {
                pool.take(4);
            }
            for _ in 0..1000 {
                pool.keep(display(4), 0);
            }
            pool.age();
        }
        assert!(pool.count >= 1000, "{} kept", pool.count);
        for _ in 0..3 * AGE {
            pool.age();
        }
        assert_eq!(pool.caps(), (READY, READY_BYTES));
        assert_eq!(pool.count, 0);
    }

    #[test]
    fn each_class_lets_go_of_what_waited_past_its_age() {
        let mut pool = Pool::default();
        pool.keep(display(8), 0);
        pool.age();
        pool.keep(display(8), 0);
        pool.keep(display(large_room()), 0);
        for _ in 1..AGE {
            pool.age();
        }
        assert_eq!((pool.count, pool.large.len()), (2, 1));
        pool.age();
        assert_eq!(
            (pool.count, pool.large.len()),
            (1, 1),
            "the older of class 4 goes first"
        );
        pool.age();
        assert_eq!((pool.count, pool.large.len(), pool.held()), (0, 0, 0));
    }

    #[test]
    fn a_full_pool_lets_the_oldest_of_its_largest_class_give_way() {
        let mut pool = Pool::default();
        let big = room_for(large_room() / 4);
        for _ in 0..64 {
            pool.keep(display(big), 0);
        }
        let fit = pool.count;
        assert!(fit < 64 && pool.bytes <= READY_BYTES, "{fit} kept");
        // Beside displays waiting for the renderer that fill the rest.
        let waiting = READY_BYTES - pool.bytes - item_bytes(4) + 1;
        pool.keep(display(4), waiting);
        assert_eq!(pool.count, fit, "one big gave way to the small one");
        assert_eq!(rooms(&mut pool, &[3]), [Some(4)]);
        // One no smaller than any kept is let go instead.
        pool.keep(display(big), READY_BYTES);
        assert_eq!(pool.count, fit - 1);
    }

    /// The large displays the renderer still draws stay out of the small
    /// displays' bytes, and whether one let go of is kept does not hang on
    /// where it sits among those retired.
    #[test]
    fn large_displays_are_kept_apart_from_the_small_ones() {
        for held_first in [true, false] {
            let mut painter = Painter::default();
            let drawn = filled(large_room() * 8);
            let small = display(16);
            let freed_large = filled(large_room());
            assert!(item_bytes(drawn.items.capacity()) > READY_BYTES);
            let mut retired = vec![Arc::clone(&drawn), small, freed_large];
            if !held_first {
                retired.reverse();
            }
            painter.retired = retired;
            painter.reclaim();
            assert_eq!(painter.retired.len(), 1, "the drawn one waits");
            assert_eq!((painter.ready.count, painter.ready.large.len()), (1, 1));
            assert_eq!(painter.ready.bytes, item_bytes(16));
            let held = painter.held().1;
            let want = item_bytes(16) + item_bytes(large_room()) + item_bytes(drawn.items.capacity());
            assert!(held >= u64::try_from(want).unwrap_or(u64::MAX), "held {held}");
        }
    }

    #[test]
    fn the_large_slots_keep_the_latest_large_displays() {
        let mut pool = Pool::default();
        for k in 1..=3 {
            pool.keep(display(large_room() * k), 0);
            pool.age();
        }
        assert_eq!(pool.large.len(), LARGE);
        assert_eq!(
            rooms(&mut pool, &[large_room()]),
            [Some(large_room() * 2)],
            "the oldest gave way"
        );
        assert_eq!(pool.held(), item_bytes(large_room() * 3));
    }

    /// The scratch a chunk of unknown size records into counts as held,
    /// and a large room it no longer uses is let go after [`AGE`] records.
    #[test]
    fn a_large_scratch_left_unused_is_cut() {
        let mut painter = Painter {
            recording: Vec::with_capacity(large_room()),
            ..Painter::default()
        };
        let before = painter.held().1;
        assert!(before >= u64::try_from(item_bytes(large_room())).unwrap_or(u64::MAX));
        for _ in 1..AGE {
            painter.recording_peak = 1;
            painter.reclaim();
        }
        assert_eq!(painter.recording.capacity(), large_room());
        // Used to the full once: it counts again from there.
        painter.recording_peak = large_room();
        painter.reclaim();
        for _ in 0..AGE {
            painter.reclaim();
        }
        assert!(painter.recording.capacity() < large_room());
        assert!(painter.held().1 < before);
    }

    /// Two scenes whose chunk has the same items, the same leaf clip and
    /// the same transform, but whose leaf clip lies within a rounded parent
    /// with other corners (an incremental scene that kept the wrong
    /// parent), or a parent elsewhere, paint differently: the cold check
    /// compares the whole clip chain a chunk lies in, each clip's own
    /// transform chain with it.
    #[test]
    fn the_cold_check_sees_a_clip_ancestor_that_differs() {
        let rounded = |r: f32| Clip {
            bounds: Bounds {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
            },
            radius: Corners::all(r),
            curve: crate::shape::ROUND,
        };
        let leaf = Clip {
            bounds: Bounds {
                x: 10.0,
                y: 10.0,
                width: 80.0,
                height: 80.0,
            },
            ..Clip::default()
        };
        let mut a = Scene::new((100, 100), 1.0, Some(Color::WHITE));
        let moved = a.add_transform((0.0, 0.0), None);
        let outer = a.add_clip(rounded(12.0), moved);
        let inner = a.add_clip(leaf, 0);
        if let Some(c) = usize::try_from(inner).ok().and_then(|i| a.properties.clips.get_mut(i)) {
            c.parent = outer;
        }
        a.push_under(
            State {
                transform: 0,
                clip: inner,
                effect: 0,
            },
            vec![Item::Rect {
                bounds: Bounds {
                    x: 0.0,
                    y: 0.0,
                    width: 100.0,
                    height: 100.0,
                },
                color: Color::BLACK,
            }],
        );
        let frame = Frame::default();
        assert_eq!(scene_differs(&frame, &a, &a.clone()), None, "the same scene");
        let outer_at = usize::try_from(outer).unwrap_or(0);
        let mut corners = a.clone();
        corners.properties.clips[outer_at].clip.radius = Corners::all(4.0);
        assert!(
            scene_differs(&frame, &a, &corners).is_some(),
            "a parent clip's corners differ"
        );
        let mut placed = a.clone();
        placed.properties.transforms[usize::try_from(moved).unwrap_or(0)].offset = (0.0, 6.0);
        assert!(
            scene_differs(&frame, &a, &placed).is_some(),
            "a parent clip's transform differs"
        );
    }

    #[test]
    fn the_cold_referee_rejects_a_broken_recipient_table() {
        use crate::prelude::*;

        let field = crate::TextField::new("cold");
        let mut s = crate::Scenario::measuring(
            move || crate::text_input(&field).size(100.0).scale(0.5).pass_through(),
            200,
            200,
            1.0,
        )
        .expect("scenario");
        s.frame("transparent field").expect("a frame");
        let scene = s.parts().0.clone();
        let frame = s.last();
        assert_eq!(scene_differs(frame, &scene, &scene.clone()), None);

        let mut dropped = scene.clone();
        dropped.compositing.recipients = Arc::default();
        assert!(scene_differs(frame, &scene, &dropped).is_some(), "a dropped table");

        let mut moved = scene.clone();
        let row = Arc::make_mut(&mut moved.compositing.recipients)
            .first_mut()
            .expect("a recipient");
        row.rect.x += 4.0;
        assert!(scene_differs(frame, &scene, &moved).is_some(), "a shifted rectangle");

        let mut changed_text = scene.clone();
        let text = Arc::make_mut(&mut changed_text.compositing.recipients)
            .first_mut()
            .and_then(|row| row.text.as_mut())
            .expect("presented text");
        let content = match Arc::make_mut(text) {
            ShownText::Field { content, .. } => Some(content),
            _ => None,
        }
        .expect("field text");
        *content = Arc::from("warm");
        assert!(scene_differs(frame, &scene, &changed_text).is_some(), "different text");
    }

    /// HIT-TABLE-INCREMENTAL (class 11): the cold referee reads the hit,
    /// scroll, moving and text tables by value (ids resolved), so a patch
    /// that misses an entry, or writes one wrong, differs from the cold
    /// walk. Each broken variant is caught; the scene itself is not.
    #[test]
    fn the_cold_referee_rejects_a_broken_hit_scroll_moving_or_text_table() {
        use crate::element::div;
        use crate::prelude::*;

        let field = crate::TextField::new("cold");
        let mut s = crate::Scenario::measuring(
            move || {
                div()
                    .width(200.0)
                    .height(200.0)
                    .child(
                        div()
                            .width(100.0)
                            .height(60.0)
                            .overflow_y(crate::style::Overflow::Scroll)
                            .children((0..10).map(|_| div().height(20.0).on_click(|_| {}))),
                    )
                    .child(crate::text_input(&field).width(100.0).height(30.0))
                    .child(
                        div().width(20.0).height(20.0).on_click(|_| {}).animation(
                            crate::Animation::new(
                                vec![
                                    crate::motion::Keyframe::new(0.0, crate::motion::Pose::default().scale(Some(0.5))),
                                    crate::motion::Keyframe::new(1.0, crate::motion::Pose::default().scale(Some(1.0))),
                                ],
                                1.0,
                                crate::Easing::Linear,
                            )
                            .infinite(),
                        ),
                    )
                    .into_element()
            },
            200,
            200,
            1.0,
        )
        .expect("scenario");
        s.play_motion();
        s.frame("tables").expect("a frame");
        let scene = s.parts().0.clone();
        let frame = s.last();
        assert_eq!(scene_differs(frame, &scene, &scene.clone()), None, "the same scene");
        assert!(!scene.compositing.moving.is_empty(), "a moving node");
        assert!(!scene.compositing.scrollers.is_empty(), "a scroll container");
        assert!(!scene.compositing.texts.is_empty(), "a field's text");
        type Break = (&'static str, fn(&mut Compositing));
        let broken: [Break; 13] = [
            ("what a node was in", |c| {
                if let Some(at) = Arc::make_mut(&mut c.above).last_mut().and_then(Option::as_mut) {
                    at.1 = None;
                }
            }),
            // Review r1 P1: a plain container's extents are the frame's.
            ("a plain scroller's end", |c| {
                if let Some(sc) = Arc::make_mut(&mut c.scrollers).first_mut() {
                    assert!(sc.built_y.is_none(), "a plain container");
                    sc.end.1 = sc.end.1.saturating_add(crate::compositor::motion::units(5.0));
                }
            }),
            ("a plain scroller's max", |c| {
                if let Some(sc) = Arc::make_mut(&mut c.scrollers).first_mut() {
                    sc.max.1 += 5.0;
                }
            }),
            ("a hit shifted", |c| {
                if let Some(h) = Arc::make_mut(&mut c.hits).last_mut() {
                    h.rect.y += 3.0;
                }
            }),
            ("a hit's cursor", |c| {
                if let Some(h) = Arc::make_mut(&mut c.hits).last_mut() {
                    h.cursor = Some(crate::style::Cursor::Grab);
                }
            }),
            ("a hit dropped", |c| {
                let mut v = c.hits.to_vec();
                v.pop();
                c.hits = Arc::from(v);
            }),
            ("a hit's wheel routing", |c| {
                if let Some(h) = Arc::make_mut(&mut c.hits).last_mut() {
                    h.wheel = !h.wheel;
                }
            }),
            // WINDOW-DRAG: a stale window part, and a stale light-dismiss
            // flag, are each caught by the cold referee (class 11).
            ("a hit's window part", |c| {
                if let Some(h) = Arc::make_mut(&mut c.hits).last_mut() {
                    h.window = match h.window {
                        WindowPart::App => WindowPart::Drag,
                        WindowPart::Drag => WindowPart::App,
                    };
                }
            }),
            ("the light-dismiss flag", |c| {
                c.dismiss_open = !c.dismiss_open;
            }),
            ("a scroller's offset", |c| {
                if let Some(sc) = Arc::make_mut(&mut c.scrollers).first_mut() {
                    sc.offset.1 += 5.0;
                }
            }),
            ("a scroller's wheel routing", |c| {
                if let Some(sc) = Arc::make_mut(&mut c.scrollers).first_mut() {
                    sc.wheel_above = !sc.wheel_above;
                }
            }),
            ("a moving node's sampled transform", |c| {
                if let Some(m) = Arc::make_mut(&mut c.moving).first_mut() {
                    m.moving.transform.scale += 0.25;
                }
            }),
            ("a text dropped", |c| {
                c.texts = Arc::from(Vec::new());
            }),
        ];
        for (what, brk) in broken {
            let mut b = scene.clone();
            brk(&mut b.compositing);
            assert!(scene_differs(frame, &scene, &b).is_some(), "{what}");
        }
        // The live side's recording, judged by what it promises: it covers
        // the offset it is drawn at (no cold value to compare it with).
        let mut live = scene.clone();
        let sc = Arc::make_mut(&mut live.compositing.scrollers)
            .first_mut()
            .expect("the scroll container");
        let mut r = sc.recorded.expect("a recorded range");
        assert_eq!(r.clamp(sc.pos), sc.pos, "it covers its offset");
        r.start.1 = sc.pos.1.saturating_add(crate::compositor::motion::units(1.0));
        r.end.1 = r.end.1.max(r.start.1);
        sc.recorded = Some(r);
        let caught = scene_differs(frame, &live, &scene).expect("a recording short of its offset");
        assert!(caught.contains("does not cover"), "{caught}");
    }

    /// Review r1 P1 (class 11): a virtual list's extents are estimates a
    /// cold layout has not made, so the referee judges them against the
    /// list's own live layout: the scene passes, a live entry left stale
    /// (its `end` or the range it built) is caught, and a cold one whose
    /// estimate differs is not a difference.
    #[test]
    fn the_cold_referee_judges_a_virtual_lists_extents_by_its_own_layout() {
        use crate::element::div;
        use crate::prelude::*;

        let list = crate::list::ListState::new(24.0);
        let mut s = crate::Scenario::measuring(
            move || {
                div()
                    .width(200.0)
                    .child(
                        crate::list::virtual_each(&list, || 1_000, |i| i, |_| div().height(24.0).on_click(|_| {}))
                            .height(200.0),
                    )
                    .into_element()
            },
            200,
            200,
            1.0,
        )
        .expect("scenario");
        s.frame("list").expect("a frame");
        let scene = s.parts().0.clone();
        let frame = s.last();
        assert_eq!(scene_differs(frame, &scene, &scene.clone()), None, "the same scene");
        let at = scene
            .compositing
            .scrollers
            .iter()
            .position(|sc| sc.built_y.is_some())
            .expect("a virtual list");
        let units = crate::compositor::motion::units(48.0);
        // A cold estimate of another end is not a difference.
        let mut cold = scene.clone();
        if let Some(sc) = Arc::make_mut(&mut cold.compositing.scrollers).get_mut(at) {
            sc.end.1 = sc.end.1.saturating_add(units);
            sc.max.1 += 48.0;
        }
        assert_eq!(scene_differs(frame, &scene, &cold), None, "an estimate of its own");
        // A live entry unlike the list's live layout is.
        type Break = (&'static str, fn(&mut ScrollNode, i64));
        let broken: [Break; 3] = [
            ("its end", |sc, u| sc.end.1 = sc.end.1.saturating_add(u)),
            ("its max", |sc, _| sc.max.1 += 48.0),
            ("the range it built", |sc, u| {
                sc.built_y = sc.built_y.map(|(a, b)| (a, b.saturating_add(u)));
            }),
        ];
        for (what, brk) in broken {
            let mut live = scene.clone();
            if let Some(sc) = Arc::make_mut(&mut live.compositing.scrollers).get_mut(at) {
                brk(sc, units);
            }
            let caught = scene_differs(frame, &live, &scene).unwrap_or_default();
            assert!(caught.contains("live layout"), "{what}: {caught}");
        }
    }

    /// HIT-TABLE-INCREMENTAL (class 26): one box of twenty widened alone is
    /// hit where its frame now lays it out and paints it, and not where it
    /// was, though the tables were patched, not walked: the patched entry
    /// is the one the walk would make, through the one hit rule.
    #[test]
    fn a_box_resized_alone_is_hit_where_it_is_painted_without_a_walk() {
        use crate::element::div;
        use crate::prelude::*;

        let wide = crate::Signal::new(40.0_f32);
        let mut s = crate::Scenario::measuring(
            move || {
                div()
                    .width(200.0)
                    .children((0..20).map(|i| {
                        let row = div().height(10.0).flex_shrink(0.0).on_click(|_| {});
                        if i == 5 {
                            row.width(move || wide.get())
                        } else {
                            row.width(40.0)
                        }
                    }))
                    .into_element()
            },
            200,
            200,
            1.0,
        )
        .expect("scenario");
        s.frame("rows").expect("a frame");
        // The page takes the pointer everywhere; a row is 10 high.
        let row_at = |p: &crate::compositor::Presented, at: (f32, f32)| {
            crate::clip::hit_in(p, at, |_| true)
                .and_then(|t| p.hits.iter().find(|h| h.target == t).copied())
                .filter(|h| h.rect.height == 10.0)
                .map(|h| h.target)
        };
        let at = (60.0, 55.0);
        assert!(row_at(&s.presented(), at).is_none(), "past the row's end");
        let walks = table_walks();
        s.act("widen", || wide.set(80.0));
        s.settle().expect("settled");
        assert_eq!(table_walks().saturating_sub(walks), 0, "the tables patched, not walked");
        let p = s.presented();
        let hit = row_at(&p, at).expect("the widened row");
        let laid = s
            .last()
            .entries()
            .find(|(_, n)| NodeKey::of(n.id) == hit.key)
            .map(|(_, n)| n.bounds(SIGHT))
            .expect("the node hit");
        assert!(
            laid.x <= at.0 && at.0 <= laid.right() && laid.y <= at.1 && at.1 <= laid.bottom(),
            "hit where laid out: {laid:?}"
        );
        assert!(row_at(&p, (60.0, 45.0)).is_none(), "the row above keeps its width");
    }

    /// HIT-TABLE-INCREMENTAL r1 C1 (class 13): one row of forty rounded
    /// changes its hit's shape alone, not its rectangle, slop or space: the
    /// table entry is written and the hit index keeps every space, none
    /// packed again (only an index input, a box's bounds or its space,
    /// repacks one).
    #[test]
    fn rounding_one_row_keeps_the_spatial_index() {
        use crate::element::div;
        use crate::prelude::*;
        use crate::style::Corners;

        let radius = crate::Signal::new(0.0_f32);
        let mut s = crate::Scenario::measuring(
            move || {
                div()
                    .children((0..40).map(|i| {
                        let row = div().width(80.0).height(10.0).on_click(|_| {});
                        if i == 5 {
                            row.radius(move || Corners::all(radius.get()))
                        } else {
                            row
                        }
                    }))
                    .into_element()
            },
            100,
            400,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("settled");
        let before = s.presented();
        let (walks, spaces) = (table_walks(), crate::clip::spaces_built());
        s.act("round one row", || radius.set(4.0));
        s.settle().expect("settled");
        let after = s.presented();
        assert!(after.commit > before.commit, "the rounding was committed");
        assert_eq!(before.hits.len(), after.hits.len());
        assert!(
            before
                .hits
                .iter()
                .zip(after.hits.iter())
                .any(|(a, b)| a.shape != b.shape),
            "one hit's shape changed"
        );
        for (a, b) in before.hits.iter().zip(after.hits.iter()) {
            assert_eq!((a.rect, a.slop, a.transform), (b.rect, b.slop, b.transform));
        }
        assert_eq!(table_walks().saturating_sub(walks), 0, "patched, not walked");
        assert_eq!(
            crate::clip::spaces_built().saturating_sub(spaces),
            0,
            "no space repacked for a shape"
        );
    }

    /// HIT-TABLE-INCREMENTAL r1 P2 (class 13): a moving node with
    /// destination recordings (a scale transition that comes to rest on
    /// another pixel grid) in one subtree, and a box resized in another:
    /// the tables are patched, not walked, and the endpoint test looks at
    /// the nodes the record visited, not at every moving node. Checked
    /// cold every frame.
    #[test]
    fn a_resize_beside_a_moving_node_with_endpoints_is_patched() {
        use crate::element::div;
        use crate::prelude::*;

        let wide = crate::Signal::new(40.0_f32);
        let inner = crate::Signal::new(10.0_f32);
        let scale = crate::Signal::new(0.95_f32);
        let mut s = crate::Scenario::measuring(
            move || {
                div()
                    .width(200.0)
                    .child(
                        div()
                            .width(60.0)
                            .height(60.0)
                            .on_click(|_| {})
                            .scale(move || scale.get())
                            .transition(crate::Properties::TRANSFORM)
                            .duration_ms(200.0)
                            .ease(crate::Easing::Linear)
                            .background(crate::Color::WHITE)
                            .child(
                                div()
                                    .width(move || inner.get())
                                    .height(10.0)
                                    .background(crate::Color::BLACK)
                                    .on_click(|_| {}),
                            ),
                    )
                    .children((0..20).map(|i| {
                        let row = div().height(10.0).flex_shrink(0.0).on_click(|_| {});
                        if i == 5 {
                            row.width(move || wide.get())
                        } else {
                            row.width(40.0)
                        }
                    }))
                    .into_element()
            },
            200,
            400,
            1.0,
        )
        .expect("scenario");
        s.check_cold(true);
        s.play_motion();
        s.settle().expect("mounted");
        scale.set(1.0);
        s.settle().expect("the transition started");
        let ends = |s: &mut crate::Scenario| {
            s.parts()
                .0
                .compositing
                .moving
                .iter()
                .map(|m| m.endpoints.len())
                .sum::<usize>()
        };
        assert!(
            ends(&mut s) > 0,
            "a moving node with destination recordings: {} moving, {} committed",
            s.parts().0.compositing.moving.len(),
            s.compositor().committed().compositing.moving.len()
        );
        let (walks, checks) = (table_walks(), endpoint_checks());
        wide.set(80.0);
        let visited = s.frame("widen").expect("a frame").paint.visited;
        s.settle().expect("settled");
        assert!(ends(&mut s) > 0, "its recordings kept");
        assert_eq!(table_walks().saturating_sub(walks), 0, "patched, not walked");
        let looked = endpoint_checks().saturating_sub(checks);
        assert!(
            looked > 0 && looked <= u64::try_from(visited).unwrap_or(u64::MAX),
            "the endpoint test looked at the {visited} nodes visited: {looked}"
        );
        // A box inside the moving subtree changes what its destination
        // recording holds: that is the walk's to record again.
        let walks = table_walks();
        inner.set(20.0);
        s.settle().expect("settled");
        assert!(ends(&mut s) > 0, "its recordings made again");
        assert!(
            table_walks().saturating_sub(walks) > 0,
            "a box under the moving node walks"
        );
    }

    /// A page whose row 5 is `wide` wide, checked cold every frame, after
    /// one frame and a widening of that row: `Err` with the cold check's
    /// panic when a frame differs from one built cold.
    fn widened_cold(broken: bool) -> Result<(), String> {
        use crate::element::div;
        use crate::prelude::*;

        let wide = crate::Signal::new(40.0_f32);
        let mut s = crate::Scenario::measuring(
            move || {
                div()
                    .width(200.0)
                    .children((0..20).map(|i| {
                        let row = div().height(10.0).flex_shrink(0.0).on_click(|_| {});
                        if i == 5 {
                            row.width(move || wide.get())
                        } else {
                            row.width(40.0)
                        }
                    }))
                    .into_element()
            },
            200,
            200,
            1.0,
        )
        .expect("scenario");
        s.check_cold(true);
        s.frame("rows").expect("a frame");
        BROKEN_PATCH.with(|b| b.set(broken));
        let walks = table_walks();
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            s.act("widen", || wide.set(80.0));
            s.settle().expect("settled");
        }));
        BROKEN_PATCH.with(|b| b.set(false));
        assert_eq!(table_walks().saturating_sub(walks), 0, "patched, not walked");
        out.map_err(|e| {
            e.downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default()
        })
    }

    /// HIT-TABLE-INCREMENTAL (class 11): the cold check judges the tables a
    /// record patched against a cold walk's. The patch passes; a patch that
    /// drops the box it moved (the broken variant) is caught.
    #[test]
    #[cfg(debug_assertions)]
    fn the_cold_check_catches_a_patch_that_drops_a_moved_box() {
        assert_eq!(widened_cold(false), Ok(()), "the patch equals the cold walk");
        let caught = widened_cold(true).expect_err("the broken patch is caught");
        assert!(caught.contains("hit "), "caught by the tables' referee: {caught}");
    }

    fn square(at: f32, size: f32) -> Bounds {
        Bounds {
            x: 0.0,
            y: at,
            width: size,
            height: size,
        }
    }

    fn black(bounds: Bounds) -> Vec<Item> {
        vec![Item::Rect {
            bounds,
            color: Color::BLACK,
        }]
    }

    /// Two chunks under one 50% group composite as one layer (where they
    /// overlap, 50%); under two equal 50% groups, each its own (75%). The
    /// cold check sees which chunks share a group, and an effect's output
    /// clip (where its layer is cut once composited).
    #[test]
    fn the_cold_check_sees_an_effects_group_and_its_output_clip() {
        let half = EffectNode {
            opacity: 0.5,
            ..EffectNode::default()
        };
        let under = |effect: u32| State {
            transform: 0,
            clip: 0,
            effect,
        };
        let mut one = Scene::new((100, 100), 1.0, Some(Color::WHITE));
        let g = one.add_effect(half.clone());
        one.push_under(under(g), black(square(0.0, 60.0)));
        one.push_under(under(g), black(square(30.0, 60.0)));
        let mut two = one.clone();
        let g2 = two.add_effect(half.clone());
        if let Some(c) = two.chunks.last_mut() {
            c.state.effect = g2;
        }
        let frame = Frame::default();
        assert_eq!(scene_differs(&frame, &one, &one.clone()), None, "the same scene");
        assert!(scene_differs(&frame, &one, &two).is_some(), "one group is not two");
        let mut cut = Scene::new((100, 100), 1.0, Some(Color::WHITE));
        let c = cut.add_clip(
            Clip {
                bounds: square(0.0, 50.0),
                ..Clip::default()
            },
            0,
        );
        let g = cut.add_effect(EffectNode { clip: c, ..half });
        cut.push_under(under(g), black(square(0.0, 60.0)));
        let mut wider = cut.clone();
        wider.properties.clips[usize::try_from(c).unwrap_or(0)].clip.bounds = square(0.0, 80.0);
        assert!(
            scene_differs(&frame, &cut, &wider).is_some(),
            "an output clip that differs"
        );
    }

    /// A chunk inside two clips that do not meet ([0, 10] within [20, 30])
    /// paints nothing, though its item spans both: a scene without it is
    /// the same scene.
    #[test]
    fn the_cold_check_shows_nothing_inside_clips_that_do_not_meet() {
        let mut a = Scene::new((100, 100), 1.0, Some(Color::WHITE));
        let outer = a.add_clip(
            Clip {
                bounds: square(20.0, 10.0),
                ..Clip::default()
            },
            0,
        );
        let inner = a.add_clip(
            Clip {
                bounds: square(0.0, 10.0),
                ..Clip::default()
            },
            0,
        );
        if let Some(n) = usize::try_from(inner).ok().and_then(|i| a.properties.clips.get_mut(i)) {
            n.parent = outer;
        }
        let without = a.clone();
        a.push_under(
            State {
                transform: 0,
                clip: inner,
                effect: 0,
            },
            black(Bounds {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 30.0,
            }),
        );
        assert_eq!(
            scene_differs(&Frame::default(), &a, &without),
            None,
            "nothing of it shows"
        );
    }

    /// A clip scrolled with its content (its bounds in content space, far
    /// below its parent's) still shows in the window: the cold check moves
    /// each clip of the chain into window pixels before it culls by them,
    /// so what paints there is compared.
    #[test]
    fn the_cold_check_culls_by_each_clip_where_it_shows() {
        let mut a = Scene::new((100, 100), 1.0, Some(Color::WHITE));
        let viewport = a.add_clip(
            Clip {
                bounds: square(0.0, 100.0),
                ..Clip::default()
            },
            0,
        );
        let scrolled = a.add_transform((0.0, -200.0), None);
        let inner = a.add_clip(
            Clip {
                bounds: square(200.0, 80.0),
                ..Clip::default()
            },
            scrolled,
        );
        if let Some(n) = usize::try_from(inner).ok().and_then(|i| a.properties.clips.get_mut(i)) {
            n.parent = viewport;
        }
        a.push_under(
            State {
                transform: scrolled,
                clip: inner,
                effect: 0,
            },
            black(square(200.0, 80.0)),
        );
        let frame = Frame::default();
        assert_eq!(scene_differs(&frame, &a, &a.clone()), None, "the same scene");
        // Scrolled a pixel further, the same rows show elsewhere.
        let mut b = a.clone();
        b.properties.transforms[usize::try_from(scrolled).unwrap_or(0)].offset = (0.0, -201.0);
        assert!(
            scene_differs(&frame, &a, &b).is_some(),
            "a scrolled clip's content is compared"
        );
    }
}
