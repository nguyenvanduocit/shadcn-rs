//! Field profile (ADR-0051): every op of engine work counted under where it
//! ran (its `Site`), why it ran (its `Cause`: ADR-0051's "why"), its
//! `Phase` and its outcome (`unchanged` is waste), with self time from
//! spans on the ops that cost more than a clock read.
//!
//! The pieces, in the order a frame meets them:
//!
//! - `site` interns the static names that leave the process: a component
//!   path once per session (§3.1), a signal's label or creation `Location`
//!   (§3.2), a page (§3.6). Ids are never reused.
//! - `span::Profiler` holds the frame's `tally::Tally` (a fixed table
//!   keyed `(site, phase, op, why)`, §3.4) and the span stack. A
//!   `span::Span` is a drop guard: no allocation, no lock, and a panic
//!   unwinds it like any guard.
//! - `wire` is the UI thread's profile and the hooks the engine's counting
//!   sites call (FIELD-WIRE): sites per instance, causes on writes and
//!   marks, spans on setups, bodies, bindings, effects and handlers, and
//!   the frame's record at its end, written into the pool.
//! - `record` holds the fixed records of §4, little-endian with a version
//!   byte, and the frame's attribution block (§4.2).
//! - [`pool`] is the pool of 64 blocks of 8 KB a [`Sink`] fills on the UI
//!   thread and a [`Feed`] drains off it (§4): no allocation, no lock, no
//!   wait on the UI side; a frame with no free block is dropped and counted.
//! - [`WindowProfile`] folds blocks into the window's profile off the UI
//!   thread (§6) and encodes it within a byte share, folding the stacks with
//!   the least self time first and counting the folds.
//! - `detect` holds the detector rules (§3.7) over a fixed 8-record
//!   history; FIELD-DETECT wires them at frame end.
//!
//! Nothing here sends (§2.4): gui-telemetry reads the records and the
//! interners' deltas. The type is `Cause`, not `Why`: `Why` names the old
//! render path's type, which the scoreboard counts as legacy.

// FIELD-WIRE wires the UI thread's part of these (wire.rs); the detectors,
// the present record and the off-thread decoders are FIELD-DETECT's,
// FIELD-PRESENT's and gui-telemetry's to call.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "FIELD-DETECT wires the detectors at frame end")
)]
pub(crate) mod detect;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "decoding a profile is the consumer's (FIELD-SEND-A)")
)]
pub(crate) mod fold;
mod pool;
#[cfg_attr(not(test), expect(dead_code, reason = "the present record is FIELD-PRESENT's"))]
pub(crate) mod record;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "names are read back off the UI thread (FIELD-SEND-A)")
)]
pub(crate) mod site;
#[cfg_attr(not(test), expect(dead_code, reason = "a scoped span and outcomes are FIELD-ATTR's"))]
pub(crate) mod span;
pub(crate) mod tally;
pub(crate) mod wire;

pub use detect::Joiner;
pub use record::ui_work_ns;

/// Exact UI input identities retained with one frame, in routing order.
#[derive(Clone, Copy, Debug, Default)]
#[non_exhaustive]
pub struct Handled<'a> {
    /// UI sequences explicitly observed for this frame, up to 128.
    pub seqs: &'a [u32],
    /// More inputs were routed than fit in the retained set.
    pub truncated: bool,
}

impl<'a> Handled<'a> {
    /// Borrow the saved membership of a frame retained by the worker.
    #[must_use]
    pub fn new(seqs: &'a [u32], truncated: bool) -> Self {
        Self { seqs, truncated }
    }
}

/// GPU work performed by one draw, before the wire counters are narrowed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DrawnCounts {
    /// Chunks encoded again.
    pub encoded: u64,
    /// Bytes uploaded to GPU buffers, excluding atlas texture writes.
    pub uploaded_bytes: u64,
    /// Bytes uploaded to glyph and icon atlas textures, excluding buffer writes.
    pub atlas_bytes: u64,
    /// Physical pixels damaged.
    pub damage_px: u64,
    /// Merged damage rectangles.
    pub damage_rects: u64,
    /// Layers drawn.
    pub layers: u64,
    /// Previously drawn layers composited.
    pub layers_kept: u64,
    /// Physical window area used for this draw's damage fraction.
    pub(crate) window_px: u64,
}

impl DrawnCounts {
    pub(crate) fn attempt(drawn: &crate::scene_types::Drawn, size: (u32, u32)) -> Option<Self> {
        let work = Self::from_draw(drawn, size);
        let empty = Self {
            window_px: work.window_px,
            ..Self::default()
        };
        (drawn.submitted || work != empty).then_some(work)
    }

    pub(crate) fn accumulate(&mut self, attempt: Self) {
        self.encoded = self.encoded.saturating_add(attempt.encoded);
        self.uploaded_bytes = self.uploaded_bytes.saturating_add(attempt.uploaded_bytes);
        self.atlas_bytes = self.atlas_bytes.saturating_add(attempt.atlas_bytes);
        self.damage_px = self.damage_px.saturating_add(attempt.damage_px);
        self.damage_rects = self.damage_rects.saturating_add(attempt.damage_rects);
        self.layers = self.layers.saturating_add(attempt.layers);
        self.layers_kept = self.layers_kept.saturating_add(attempt.layers_kept);
        self.window_px = attempt.window_px;
    }

    fn from_draw(drawn: &crate::scene_types::Drawn, (w, h): (u32, u32)) -> Self {
        let count = |n| u64::try_from(n).unwrap_or(u64::MAX);
        Self {
            encoded: count(drawn.encoded),
            uploaded_bytes: drawn.uploaded,
            atlas_bytes: drawn.atlas_bytes,
            damage_px: drawn.damage,
            damage_rects: count(drawn.damage_rects),
            layers: count(drawn.layers),
            layers_kept: count(drawn.layers_kept),
            window_px: u64::from(w).saturating_mul(u64::from(h)),
        }
    }
}

/// In-process facts delivered with one window's serialized present.
#[derive(Debug)]
#[non_exhaustive]
pub struct Shows<'a> {
    /// Accumulated draw counts on the first present that shows this UI commit.
    pub drawn: Option<DrawnCounts>,
    /// Inputs first shown by this present.
    pub members: &'a [crate::observe::PresentInput],
    /// Display interval when the draw was made, in nanoseconds.
    pub interval_ns: u64,
    /// The scroll gesture whose end this present reports.
    pub gesture: Option<crate::observe::ScrollGesture>,
}
impl<'a> Shows<'a> {
    /// Borrow the members of a retained present with its original draw interval and gesture.
    #[must_use]
    pub fn new(
        members: &'a [crate::observe::PresentInput],
        interval_ns: u64,
        gesture: Option<crate::observe::ScrollGesture>,
    ) -> Self {
        Self {
            drawn: None,
            members,
            interval_ns,
            gesture,
        }
    }
}
pub use pool::{Feed, FeedWaker, NameDelta, PageLabel, SignalName, Sink, pool};
pub use site::SiteName;
use site::{NameId, Site};

/// Name the page the current window's frame records carry from now on
/// (ADR-0051 §3.6, D315), until [`page_clear`]: it wins over every
/// automatic claim ([`auto_page`]). The name leaves the process: a static
/// name, never user content. Outside a window's turn it does nothing
/// (counted).
pub fn page(name: &'static str) {
    wire::set_page(Some(name));
}

/// Stop naming the current window's page ([`page`]): its automatic page
/// shows again. Outside a window's turn it does nothing (counted).
pub fn page_clear() {
    wire::set_page(None);
}

/// Claim the current window's automatic page for the calling scope
/// (ADR-0051 §3.6, D315): a `Tabs` or a `Sidebar` claims in its setup and
/// labels the claim with [`AutoPage::name`] or [`AutoPage::site`]. Of the
/// live claims, the one nearest the window's root wins, the earliest among
/// equals; the explicit [`page`] wins over all. Dropping the token (its
/// scope unmounting) releases the claim. Off, or outside a window's turn,
/// the token claims nothing.
pub fn auto_page() -> AutoPage {
    AutoPage {
        claim: crate::engine::Ends::new(Claim(wire::claim_page())),
        _thread: std::marker::PhantomData,
    }
}

/// The component site current at the call (D315): what labels an automatic
/// page by where its panel's content is, when it has no static name.
#[must_use]
pub fn page_site() -> PageSite {
    PageSite(wire::page_site())
}

/// Where a page's content is: a component's site, as [`page_site`] gave
/// it. Opaque; it leaves the process as a component path, a static name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageSite(Site);

/// A scope's claim on its window's automatic page ([`auto_page`]). Dropping
/// it releases the claim; once its window is gone, nothing.
#[derive(Debug)]
#[must_use = "the claim is released when the token drops: hold it for the scope's life"]
pub struct AutoPage {
    /// The window and the claim's id; `None` when it claimed nothing.
    /// Released in the world that claimed it (ADR-0035 D1): a token dropped
    /// inside a check does not end a live claim.
    claim: crate::engine::Ends<Claim>,
    /// Kept on the thread that claimed: the claim is that thread's.
    _thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl AutoPage {
    /// Label the claim with a static name (a route name).
    pub fn name(&self, name: &'static str) {
        if let Some((window, id)) = self.claim.0 {
            wire::label_page(window, id, Some(site::PageName::Named(name)));
        }
    }

    /// Label the claim with a component site ([`page_site`]).
    pub fn site(&self, at: PageSite) {
        if let Some((window, id)) = self.claim.0 {
            wire::label_page(window, id, Some(site::PageName::Site(at.0)));
        }
    }

    /// Clear the label: while the claim wins, the window has no page.
    pub fn clear(&self) {
        if let Some((window, id)) = self.claim.0 {
            wire::label_page(window, id, None);
        }
    }
}

/// An [`AutoPage`]'s claim: the window and the claim's id, `None` when it
/// claimed nothing.
#[derive(Debug)]
struct Claim(Option<(u64, u32)>);

impl crate::engine::Ending for Claim {
    fn end(self) {
        if let Some((window, id)) = self.0 {
            wire::release_page(window, id);
        }
    }
}

/// Switch this thread's profile on or off (on by default): off, no op is
/// counted or timed and no record is written, D300's "telemetry off".
/// Set it before the window mounts: what mounts while it is off has no
/// site.
pub fn enable(on: bool) {
    wire::set_on(on);
}

/// One frame's record and attribution (ADR-0051 §3.5), in
/// [`crate::inspect::FrameReport::record`]: what the frame did, by where,
/// why and which op, with the counts D300 judges.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub(crate) record: record::FrameRecord,
    pub(crate) entries: Vec<tally::Entry>,
    pub(crate) timed: u64,
    pub(crate) shared: u64,
    pub(crate) touches: u64,
    pub(crate) folded: u32,
}

impl Frame {
    /// One bit per kind of cause that started work this frame (§3.2:
    /// `1 << code`, Unknown 0, Signal 1, Input 2, Scroll 3, Resize 4,
    /// Animation 5, Mail 6, Timer 7, Mount 8, Theme 9, Engine 10).
    #[must_use]
    pub fn cause_bits(&self) -> u16 {
        self.record.cause_bits
    }

    /// Timed ops this frame (span pairs: what D300's added time counts).
    #[must_use]
    pub fn timed_ops(&self) -> u64 {
        self.timed
    }

    /// Timed ops that reused their preceding sibling's close timestamp.
    #[cfg(any(test, feature = "testing"))]
    #[doc(hidden)]
    #[must_use]
    pub fn shared_boundaries(&self) -> u64 {
        self.shared
    }

    /// Tally touches this frame (keys found or made, entries charged).
    #[must_use]
    pub fn tally_touches(&self) -> u64 {
        self.touches
    }

    /// Ops charged this frame, timed or counted.
    #[must_use]
    pub fn ops(&self) -> u64 {
        self.entries.iter().map(|e| u64::from(e.count)).sum()
    }

    /// Attribution entries this frame (distinct `(site, cause, phase, op)`).
    #[must_use]
    pub fn entries(&self) -> usize {
        self.entries.len()
    }

    /// Signal writes this frame.
    #[must_use]
    pub fn writes(&self) -> u64 {
        u64::from(self.record.count(record::Count::Writes))
    }

    /// The record as it travels (ADR-0051 §4.1, 384 bytes little-endian).
    #[must_use]
    pub fn encode(&self) -> [u8; record::FRAME_RECORD_BYTES] {
        let mut out = [0u8; record::FRAME_RECORD_BYTES];
        self.record.encode(&mut out);
        out
    }
}

/// A window's profile (ADR-0051 §6), folded off the UI thread from the
/// blocks a [`Feed`] drains: stacks keyed `(page, cause, phase, site, op)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowProfile(fold::Profile);

impl WindowProfile {
    /// An empty profile.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Fold one block ([`Feed::drain`]) in; `false` when it does not read
    /// as a record and an attribution block.
    pub fn add(&mut self, block: &[u8]) -> bool {
        let Ok(rec) = record::FrameRecord::decode(block) else {
            return false;
        };
        let Some(rest) = block.get(record::FRAME_RECORD_BYTES..) else {
            return false;
        };
        match record::decode_block(rest) {
            Ok((entries, _)) => {
                self.0.add(rec.page, &entries);
                true
            }
            Err(_) => false,
        }
    }

    /// Encode it into `out` (appended) within `share` bytes, folding the
    /// stacks with the least self time first: the bytes written, or `None`
    /// when even the fully folded profile does not fit (nothing written).
    pub fn encode(&self, share: usize, out: &mut Vec<u8>) -> Option<usize> {
        self.0.encode(share, out).ok().map(|e| e.bytes)
    }

    /// Distinct stacks held.
    #[must_use]
    pub fn stacks(&self) -> usize {
        self.0.stacks().len()
    }

    /// Additions folded on arrival this window.
    #[must_use]
    pub fn folded(&self) -> u64 {
        self.0.folded()
    }

    /// Start the next window.
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// D300's unit costs on this machine, for `FIELD-OBS-MEASURE`: the
/// nanoseconds `n` span pairs (open and close of a timed op) and `n` tally
/// touches (a counted op) took, on a profiler of their own.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
#[must_use]
pub fn span_cost(n: u32) -> (u64, u64) {
    let p = span::Profiler::new();
    let key = Key::new(Site::ROOT, Cause::UNKNOWN, Phase::Build, Op::Body);
    let counted = Key::new(Site::ROOT, Cause::UNKNOWN, Phase::Layout, Op::LayoutAsk);
    let now = || crate::clock::nanos(std::time::Instant::now());
    let at = now();
    for _ in 0..n {
        let t = p.open(key);
        p.close(&t);
    }
    let spans = now().saturating_sub(at);
    let at = now();
    for _ in 0..n {
        p.count(counted, 0, 1, 0);
    }
    (spans, now().saturating_sub(at))
}

/// This thread's spans and UI times read `now` (native ticks) from here on,
/// until `None` sets the real clock back: a measure's own clock, so a
/// scripted workload writes the same records every run (issue 925). Time is
/// a measurement: nothing but the profile reads this clock. While it is
/// scripted, a layout pass runs on this thread alone, as a cold frame does,
/// so its clock reads and its shape caches keep one order.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub fn set_span_clock(now: Option<fn() -> u64>) {
    wire::set_span_clock(now);
}

/// Nanoseconds for `n` adjacent timed sibling transitions, on a private
/// profiler. A transition closes one op and opens the next at that instant.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
#[must_use]
pub fn sibling_span_cost(n: u32) -> u64 {
    let p = span::Profiler::new();
    let key = Key::new(Site::ROOT, Cause::UNKNOWN, Phase::Layout, Op::Binding);
    let mut previous = p.open(key);
    let at = wire::real_ns();
    for _ in 0..n {
        let boundary = p.close(&previous);
        previous = p.open_after(key, boundary);
    }
    let ns = wire::real_ns().saturating_sub(at);
    p.close(&previous);
    ns
}

/// Nanoseconds to scale the accumulated and worst durations of `n` entries at publication.
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
#[must_use]
pub fn entry_conversion_cost(n: u32) -> u64 {
    let scale = std::hint::black_box(crate::clock::Timebase::native());
    let at = wire::real_ns();
    for i in 1..=n {
        let entry = tally::Entry::of(Key::default(), 0, 2, 0, u64::from(i) * 2, u64::from(i));
        let wire = entry.in_nanos(scale);
        std::hint::black_box((wire.self_ns, wire.max_ns, wire.flags));
    }
    wire::real_ns().saturating_sub(at)
}

/// What made an op necessary (§3.2), as a `u32`: a 4-bit [`CauseKind`] and a
/// 28-bit id. `0` is [`Cause::UNKNOWN`]: no mark was recorded, which the
/// profile shows rather than guesses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Cause(u32);

/// The id bits of a [`Cause`].
const WHY_ID_BITS: u32 = 28;
const WHY_ID_MASK: u32 = 0x0FFF_FFFF;
/// The input sequence bits an [`Cause::input`] keeps (the low ones).
const INPUT_SEQ_MASK: u32 = 0x00FF_FFFF;

/// The kind of a [`Cause`] (§3.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum CauseKind {
    /// No mark was recorded for the op.
    #[default]
    Unknown,
    /// A signal write; the id is its [`NameId`].
    Signal,
    /// A handler for an input; the id is the [`InputKind`] and the input sequence's low bits.
    Input,
    /// A scroll offset moved content; the id is the scroller's site.
    Scroll,
    /// The window's size or scale changed; the id is the window.
    Resize,
    /// A transition or motion ticked; the id is the animating node's site.
    Animation,
    /// A job's answer was delivered; the id is the mailbox's site.
    Mail,
    /// A timer fired; the id is its owner's site.
    Timer,
    /// The node is new this frame; the id is the mounting instance's site.
    Mount,
    /// A design or theme provider changed.
    Theme,
    /// Engine-internal work; the id is an [`EngineReason`].
    Engine,
}

/// Every kind, in code order.
pub(crate) const CAUSE_KINDS: [CauseKind; 11] = [
    CauseKind::Unknown,
    CauseKind::Signal,
    CauseKind::Input,
    CauseKind::Scroll,
    CauseKind::Resize,
    CauseKind::Animation,
    CauseKind::Mail,
    CauseKind::Timer,
    CauseKind::Mount,
    CauseKind::Theme,
    CauseKind::Engine,
];

impl CauseKind {
    /// Its 4-bit code.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::Signal => 1,
            Self::Input => 2,
            Self::Scroll => 3,
            Self::Resize => 4,
            Self::Animation => 5,
            Self::Mail => 6,
            Self::Timer => 7,
            Self::Mount => 8,
            Self::Theme => 9,
            Self::Engine => 10,
        }
    }

    /// The kind of a code, if it names one.
    pub(crate) fn from_code(code: u8) -> Option<Self> {
        CAUSE_KINDS.get(usize::from(code)).copied()
    }

    /// Its bit in a frame's `cause_bits` (§4.1).
    pub(crate) fn bit(self) -> u16 {
        1u16.checked_shl(u32::from(self.code())).unwrap_or(0)
    }
}

/// The kind of input a handler ran for (§3.2, `Input`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum InputKind {
    /// A pointer press, release or click.
    Pointer,
    /// A key.
    Key,
    /// Text input (typed, composed or pasted).
    Text,
    /// A wheel handed to the UI.
    Wheel,
    /// A drag.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "a drag is told from a press by FIELD-PRESENT's gesture join")
    )]
    Drag,
    /// A hover move.
    Hover,
    /// A touch or gesture.
    Touch,
    /// Anything else.
    Other,
}

impl InputKind {
    fn code(self) -> u32 {
        match self {
            Self::Pointer => 0,
            Self::Key => 1,
            Self::Text => 2,
            Self::Wheel => 3,
            Self::Drag => 4,
            Self::Hover => 5,
            Self::Touch => 6,
            Self::Other => 7,
        }
    }
}

/// Why the engine did work of its own (§3.2, `Engine`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "engine work is typed where it starts (FIELD-ATTR)")
)]
pub(crate) enum EngineReason {
    /// A cache evicted what it held.
    Evicted,
    /// The GPU device was lost and rebuilt.
    DeviceLost,
    /// Fonts changed.
    Fonts,
    /// Anything else the engine starts on its own.
    Other,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "engine work is typed where it starts (FIELD-ATTR)")
)]
impl EngineReason {
    fn code(self) -> u32 {
        match self {
            Self::Evicted => 1,
            Self::DeviceLost => 2,
            Self::Fonts => 3,
            Self::Other => 4,
        }
    }
}

/// The causes whose sources are wired after FIELD-WIRE: a scroll, a resize
/// and an animation are typed where layout and present charge their work
/// (FIELD-ATTR, FIELD-PRESENT); mail, timers, theme and engine work where
/// they deliver. FIELD-WIRE marks their kinds on the frame
/// ([`wire::caused`]).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "FIELD-ATTR and FIELD-PRESENT type these causes")
)]
impl Cause {
    /// A scroll of the scroller at `scroller`.
    pub(crate) fn scroll(scroller: Site) -> Self {
        Self::new(CauseKind::Scroll, scroller.raw())
    }

    /// A resize of window `window`.
    pub(crate) fn resize(window: u16) -> Self {
        Self::new(CauseKind::Resize, u32::from(window))
    }

    /// A tick of the animation at `site`.
    pub(crate) fn animation(site: Site) -> Self {
        Self::new(CauseKind::Animation, site.raw())
    }

    /// An answer delivered to the mailbox at `site`.
    pub(crate) fn mail(site: Site) -> Self {
        Self::new(CauseKind::Mail, site.raw())
    }

    /// A timer of the owner at `site`.
    pub(crate) fn timer(site: Site) -> Self {
        Self::new(CauseKind::Timer, site.raw())
    }

    /// A design or theme change.
    pub(crate) fn theme() -> Self {
        Self::new(CauseKind::Theme, 0)
    }

    /// Engine work for `reason`.
    pub(crate) fn engine(reason: EngineReason) -> Self {
        Self::new(CauseKind::Engine, reason.code())
    }
}

impl Cause {
    /// Keep the first known cause. Mount is a fallback until a real mark arrives.
    pub(crate) fn mark(&mut self, cause: Self) {
        if *self == Self::UNKNOWN
            || (self.kind() == CauseKind::Mount && cause != Self::UNKNOWN && cause.kind() != CauseKind::Mount)
        {
            *self = cause;
        }
    }

    /// No mark: the op's cause was not recorded.
    pub(crate) const UNKNOWN: Self = Self(0);

    /// A kind and an id. Every id the constructors pass fits in 28 bits:
    /// sites and names are bounded far below it by their interners, and an
    /// input's sequence keeps its low 24 bits by definition (§3.2).
    fn new(kind: CauseKind, id: u32) -> Self {
        let kind = u32::from(kind.code()).checked_shl(WHY_ID_BITS).unwrap_or(0);
        Self(kind | (id & WHY_ID_MASK))
    }

    /// A write to the signal named `name`.
    pub(crate) fn signal(name: NameId) -> Self {
        Self::new(CauseKind::Signal, name.raw())
    }

    /// A handler for input `seq` of kind `kind` (the sequence's low 24 bits).
    pub(crate) fn input(kind: InputKind, seq: u32) -> Self {
        let kind = kind.code().checked_shl(24).unwrap_or(0);
        Self::new(CauseKind::Input, kind | (seq & INPUT_SEQ_MASK))
    }

    /// A mount by the instance at `site`.
    pub(crate) fn mount(site: Site) -> Self {
        Self::new(CauseKind::Mount, site.raw())
    }

    /// Its kind (an undefined code reads as [`CauseKind::Unknown`]; a decoded
    /// `Cause` is checked by [`Cause::from_raw`]).
    pub(crate) fn kind(self) -> CauseKind {
        let code = self.0.checked_shr(WHY_ID_BITS).unwrap_or(0);
        u8::try_from(code)
            .ok()
            .and_then(CauseKind::from_code)
            .unwrap_or_default()
    }

    /// Its 28-bit id.
    pub(crate) fn id(self) -> u32 {
        self.0 & WHY_ID_MASK
    }

    /// The `u32` it travels as.
    pub(crate) fn raw(self) -> u32 {
        self.0
    }

    /// A `Cause` read back, if its kind is defined.
    pub(crate) fn from_raw(raw: u32) -> Option<Self> {
        let code = u8::try_from(raw.checked_shr(WHY_ID_BITS).unwrap_or(0)).ok()?;
        CauseKind::from_code(code).map(|_| Self(raw))
    }

    /// Its kind alone, the id dropped: what a fold keeps (§3.4).
    pub(crate) fn kind_only(self) -> Self {
        Self::new(self.kind(), 0)
    }
}

/// A unit of engine work (§3.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Op {
    /// A component's setup.
    #[default]
    Setup,
    /// A body run.
    Body,
    /// An unmount.
    Unmount,
    /// A remount: an instance of a site and key path unmounted this frame or the last, mounted again.
    Remount,
    /// A binding run.
    Binding,
    /// An effect run.
    Effect,
    /// An input handler.
    Handler,
    /// A job's answer delivered.
    MailAnswer,
    /// A timer's callback.
    TimerRun,
    /// A layout ask, cache hits included (counted only).
    LayoutAsk,
    /// A layout run.
    LayoutRun,
    /// A measure (counted only).
    Measure,
    /// A placement (counted only).
    Place,
    /// A text shape.
    Shape,
    /// A chunk recorded.
    Record,
    /// A property-tree move (counted only).
    PropertyMove,
    /// A GPU encode.
    Encode,
    /// A GPU upload.
    Upload,
    /// An accessibility send.
    AccessSend,
    /// Ops folded together by a full profile (§6): never charged by a counting site.
    Other,
}

/// Every op, in code order.
pub(crate) const OPS: [Op; 20] = [
    Op::Setup,
    Op::Body,
    Op::Unmount,
    Op::Remount,
    Op::Binding,
    Op::Effect,
    Op::Handler,
    Op::MailAnswer,
    Op::TimerRun,
    Op::LayoutAsk,
    Op::LayoutRun,
    Op::Measure,
    Op::Place,
    Op::Shape,
    Op::Record,
    Op::PropertyMove,
    Op::Encode,
    Op::Upload,
    Op::AccessSend,
    Op::Other,
];

impl Op {
    /// Its `u8` code.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Setup => 0,
            Self::Body => 1,
            Self::Unmount => 2,
            Self::Remount => 3,
            Self::Binding => 4,
            Self::Effect => 5,
            Self::Handler => 6,
            Self::MailAnswer => 7,
            Self::TimerRun => 8,
            Self::LayoutAsk => 9,
            Self::LayoutRun => 10,
            Self::Measure => 11,
            Self::Place => 12,
            Self::Shape => 13,
            Self::Record => 14,
            Self::PropertyMove => 15,
            Self::Encode => 16,
            Self::Upload => 17,
            Self::AccessSend => 18,
            Self::Other => 19,
        }
    }

    /// The op of a code, if it names one.
    pub(crate) fn from_code(code: u8) -> Option<Self> {
        OPS.get(usize::from(code)).copied()
    }

    /// Whether a span times it (§3.4): its typical cost is well above a
    /// clock read. Every other op is counted only.
    pub(crate) fn timed(self) -> bool {
        matches!(
            self,
            Self::Setup
                | Self::Body
                | Self::Binding
                | Self::Effect
                | Self::Handler
                | Self::MailAnswer
                | Self::TimerRun
                | Self::LayoutRun
                | Self::Shape
                | Self::Record
                | Self::Encode
                | Self::Upload
        )
    }
}

/// Where in a frame an op ran (§3.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Phase {
    /// UI thread: input handling.
    #[default]
    Input,
    /// UI thread: effects.
    Effects,
    /// UI thread: build (setups, bodies, bindings).
    Build,
    /// UI thread: layout.
    Layout,
    /// UI thread: paint record.
    Paint,
    /// UI thread: commit.
    Commit,
    /// Render thread: compose.
    Compose,
    /// Render thread: encode.
    Encode,
    /// Render thread: upload.
    Upload,
    /// GPU.
    Gpu,
    /// Present.
    Present,
}

/// Every phase, in code order.
pub(crate) const PHASES: [Phase; 11] = [
    Phase::Input,
    Phase::Effects,
    Phase::Build,
    Phase::Layout,
    Phase::Paint,
    Phase::Commit,
    Phase::Compose,
    Phase::Encode,
    Phase::Upload,
    Phase::Gpu,
    Phase::Present,
];

impl Phase {
    /// Its `u8` code.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Input => 0,
            Self::Effects => 1,
            Self::Build => 2,
            Self::Layout => 3,
            Self::Paint => 4,
            Self::Commit => 5,
            Self::Compose => 6,
            Self::Encode => 7,
            Self::Upload => 8,
            Self::Gpu => 9,
            Self::Present => 10,
        }
    }

    /// The phase of a code, if it names one.
    pub(crate) fn from_code(code: u8) -> Option<Self> {
        PHASES.get(usize::from(code)).copied()
    }
}

/// What an op is charged under in the tally (§3.4): where it ran, why, in
/// which phase, and what it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Key {
    /// The component path that owns the node the op ran on.
    pub(crate) site: Site,
    /// The invalidation at the root of the op's chain.
    pub(crate) why: Cause,
    /// The phase it ran in.
    pub(crate) phase: Phase,
    /// The op.
    pub(crate) op: Op,
}

impl Key {
    /// A key.
    pub(crate) fn new(site: Site, why: Cause, phase: Phase, op: Op) -> Self {
        Self { site, why, phase, op }
    }
}

/// Entry flags (§4.2): the op ran on a node mounted before this frame.
pub(crate) const RESIDENT: u16 = 1;
/// Entry flags: the op ran on a node new this frame.
pub(crate) const ENTERING: u16 = 2;
/// Entry flags: a value did not fit its field and was clipped to the field's maximum.
pub(crate) const SATURATED: u16 = 4;
/// Entry flags: the entry holds ops folded from other keys (§3.4, §4.2).
pub(crate) const FOLDED: u16 = 8;

/// A value in a `u32` field, with whether it had to be clipped: a clip is
/// flagged, never silent.
fn clip_u32(value: u64) -> (u32, bool) {
    match u32::try_from(value) {
        Ok(v) => (v, false),
        Err(_) => (u32::MAX, true),
    }
}

/// A value in a `u16` field, with whether it had to be clipped.
fn clip_u16(value: u64) -> (u16, bool) {
    match u16::try_from(value) {
        Ok(v) => (v, false),
        Err(_) => (u16::MAX, true),
    }
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    reason = "test values are small"
)]
mod tests;
