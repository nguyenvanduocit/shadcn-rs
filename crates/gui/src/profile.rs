//! Field profile (ADR-0051): every op of engine work counted under where it
//! ran (its [`Site`]), why it ran (its [`Cause`]: ADR-0051's "why"), its
//! [`Phase`] and its outcome (`unchanged` is waste), with self time from
//! spans on the ops that cost more than a clock read.
//!
//! The pieces, in the order a frame meets them:
//!
//! - [`site`] interns the static names that leave the process: a component
//!   path once per session (§3.1), a signal's label or creation `Location`
//!   (§3.2), a page (§3.6). Ids are never reused.
//! - [`span::Profiler`] holds the frame's [`tally::Tally`] (a fixed table
//!   keyed `(site, phase, op, why)`, §3.4) and the span stack. A
//!   [`span::Span`] is a drop guard: no allocation, no lock, and a panic
//!   unwinds it like any guard.
//! - [`record`] holds the fixed records of §4, little-endian with a version
//!   byte, and the frame's attribution block (§4.2).
//! - [`fold::Profile`] folds blocks into the window's profile off the UI
//!   thread (§6) and encodes it within a byte share, folding the stacks with
//!   the least self time first and counting the folds.
//! - [`detect`] holds the detector rules (§3.7) over a fixed 8-record
//!   history; FIELD-DETECT wires them at frame end.
//!
//! Nothing here sends (§2.4): gui-telemetry reads the records and the
//! interners' deltas. The type is `Cause`, not `Why`: `Why` names the old
//! render path's type, which the scoreboard counts as legacy.

pub(crate) mod detect;
pub(crate) mod fold;
pub(crate) mod record;
pub(crate) mod site;
pub(crate) mod span;
pub(crate) mod tally;

use site::{NameId, Site};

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

impl Cause {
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

    /// A mount by the instance at `site`.
    pub(crate) fn mount(site: Site) -> Self {
        Self::new(CauseKind::Mount, site.raw())
    }

    /// A design or theme change.
    pub(crate) fn theme() -> Self {
        Self::new(CauseKind::Theme, 0)
    }

    /// Engine work for `reason`.
    pub(crate) fn engine(reason: EngineReason) -> Self {
        Self::new(CauseKind::Engine, reason.code())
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
