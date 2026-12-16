//! The fixed records (ADR-0051 §4): [`FrameRecord`] (one per UI main frame,
//! [`FRAME_RECORD_BYTES`]), the attribution block (§4.2, at most
//! [`BLOCK_ENTRIES`] entries) and [`PresentRecord`] (one per render-thread
//! frame, [`PRESENT_RECORD_BYTES`]). All little-endian, each led by a version
//! byte. A value too large for its field is clipped to the field's maximum
//! and flagged ([`FrameRecord::SATURATED`], [`super::SATURATED`]), never
//! wrapped or silently changed.

use super::site::{NameId, Page};
use super::tally::Entry;
use super::{CAUSE_KINDS, Cause, FOLDED, Key, OPS, Op, PHASES, Phase, SATURATED, Site, clip_u16, clip_u32};

/// A frame record's size.
pub(crate) const FRAME_RECORD_BYTES: usize = 384;
/// A present record's size.
pub(crate) const PRESENT_RECORD_BYTES: usize = 64;
/// The most entries an attribution block holds.
pub(crate) const BLOCK_ENTRIES: usize = 256;
/// An attribution entry's size: site 4, why 4, phase 1, op 1, flags 2, count
/// 4, unchanged 4, self 4, max 4.
pub(crate) const BLOCK_ENTRY_BYTES: usize = 28;
/// An attribution block's header: version 1, flags 1, entries 2, folded ops 4.
pub(crate) const BLOCK_HEADER_BYTES: usize = 8;
/// A pool block (§4): one frame's record and its largest attribution block fit in one.
pub(crate) const BLOCK_BYTES: usize = 8 * 1024;
/// The records' format version.
pub(crate) const VERSION: u8 = 1;
/// Wire version of the fixed-size present record.
pub(crate) const PRESENT_VERSION: u8 = 2;

const _: () = assert!(FRAME_RECORD_BYTES + BLOCK_HEADER_BYTES + BLOCK_ENTRIES * BLOCK_ENTRY_BYTES <= BLOCK_BYTES);

/// Why a record could not be read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DecodeError {
    /// Fewer bytes than the record needs.
    Short,
    /// A version this build does not read.
    Version(u8),
    /// A field holds a code no enum names.
    Code,
    /// A count or value past what the format allows.
    Bounds,
}

/// A frame's UI-thread times (§4.1, "UI phases"), nanoseconds each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UiTime {
    /// Input handling.
    Input,
    /// Timers and mail.
    TimersMail,
    /// Effects.
    Effects,
    /// Build.
    Build,
    /// Bindings.
    Bindings,
    /// Layout.
    Layout,
    /// Text shaping (within layout).
    Shape,
    /// Paint record.
    Paint,
    /// Commit.
    Commit,
    /// A wait forgiven as not work: a lock or queue (Android forgives dequeue; class 25).
    Forgiven,
}

/// Every UI time, in field order.
pub(crate) const UI_TIMES: [UiTime; 10] = [
    UiTime::Input,
    UiTime::TimersMail,
    UiTime::Effects,
    UiTime::Build,
    UiTime::Bindings,
    UiTime::Layout,
    UiTime::Shape,
    UiTime::Paint,
    UiTime::Commit,
    UiTime::Forgiven,
];

impl UiTime {
    fn index(self) -> usize {
        UI_TIMES.iter().position(|t| *t == self).unwrap_or(0)
    }

    /// Sum outer phases. Shape runs inside layout, bindings inside build or layout,
    /// and effect callbacks inside the phase that runs them. Paint excludes commit.
    /// Forgiven waits are reported separately.
    pub(crate) fn is_work(self) -> bool {
        matches!(
            self,
            Self::Input | Self::TimersMail | Self::Build | Self::Layout | Self::Paint | Self::Commit
        )
    }
}

/// A frame's UI time, the one judgement of it (D389, class 26): the sum of
/// the disjoint outer phases ([`UiTime::is_work`]) of `times`, in field
/// order. Effects, bindings and shape run nested inside them; forgiven is
/// not work.
fn outer_sum(times: &[u32; UI_TIMES.len()]) -> u64 {
    UI_TIMES
        .iter()
        .zip(times)
        .filter(|(t, _)| t.is_work())
        .map(|(_, ns)| u64::from(*ns))
        .fold(0, u64::saturating_add)
}

/// The UI time of an encoded frame record (ADR-0051 §4.1, a [`super::Feed`]
/// block starts with one), nanoseconds: the sum of its outer phases (input,
/// timers and mail, build, layout, paint, commit). Effects, bindings and
/// shape run inside those and are not added again; a forgiven wait is not
/// work. Every consumer that totals a record's UI time (the frame
/// detectors, a long task, a window summary) reads this one sum. `None`
/// when `record` is shorter than a record or of another version.
#[must_use]
pub fn ui_work_ns(record: &[u8]) -> Option<u64> {
    let r = Reader {
        buf: record.get(..FRAME_RECORD_BYTES)?,
    };
    if r.u8(at::VERSION).ok()? != VERSION {
        return None;
    }
    let mut times = [0u32; UI_TIMES.len()];
    for (i, t) in times.iter_mut().enumerate() {
        *t = r.u32(at::TIMES.saturating_add(i.saturating_mul(4))).ok()?;
    }
    Some(outer_sum(&times))
}

/// A frame's counters (§4.1, "counts"): the same counters `score.py --measure` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Count {
    /// Signal writes.
    Writes,
    /// Effects run.
    Effects,
    /// Setups.
    Setups,
    /// Unmounts.
    Unmounts,
    /// Remounts.
    Remounts,
    /// Bindings run.
    BindingsRan,
    /// Bindings whose value was unchanged.
    BindingsUnchanged,
    /// Layout asks.
    LayoutAsks,
    /// Layout runs.
    LayoutRan,
    /// Layout runs whose answer was unchanged.
    LayoutUnchanged,
    /// Placements.
    Placements,
    /// Measures.
    Measures,
    /// Visits resolved.
    VisitsResolved,
    /// Visits walked.
    VisitsWalked,
    /// Visits placed.
    VisitsPlaced,
    /// Text runs shaped.
    Shaped,
    /// Shapes whose key was unchanged.
    ShapedUnchanged,
    /// Glyphs shaped.
    Glyphs,
    /// Chunks in the frame.
    Chunks,
    /// Chunks recorded.
    ChunksRecorded,
    /// Chunks relaid.
    ChunksRelaid,
    /// Chunks repainted.
    ChunksRepainted,
    /// Chunks recorded with an unchanged signature.
    ChunksUnchanged,
    /// Chunks moved.
    ChunksMoved,
    /// Chunks visited.
    ChunksVisited,
    /// Encodes.
    Encoded,
    /// Bytes uploaded to GPU buffers, excluding atlas texture writes.
    UploadedBytes,
    /// Bytes uploaded to glyph and icon atlas textures, excluding buffer writes.
    AtlasBytes,
    /// Damaged pixels.
    DamagePx,
    /// Damage rectangles.
    DamageRects,
    /// Layers.
    Layers,
    /// Layers kept.
    LayersKept,
    /// Nodes.
    Nodes,
    /// Accessibility nodes sent.
    AccessSent,
    /// UI-thread allocations.
    Allocations,
    /// UI-thread bytes allocated.
    AllocatedBytes,
    /// Duplicate keys.
    DuplicateKeys,
    /// Late writes.
    LateWrites,
}

/// Every count, in field order.
pub(crate) const COUNTS: [Count; 38] = [
    Count::Writes,
    Count::Effects,
    Count::Setups,
    Count::Unmounts,
    Count::Remounts,
    Count::BindingsRan,
    Count::BindingsUnchanged,
    Count::LayoutAsks,
    Count::LayoutRan,
    Count::LayoutUnchanged,
    Count::Placements,
    Count::Measures,
    Count::VisitsResolved,
    Count::VisitsWalked,
    Count::VisitsPlaced,
    Count::Shaped,
    Count::ShapedUnchanged,
    Count::Glyphs,
    Count::Chunks,
    Count::ChunksRecorded,
    Count::ChunksRelaid,
    Count::ChunksRepainted,
    Count::ChunksUnchanged,
    Count::ChunksMoved,
    Count::ChunksVisited,
    Count::Encoded,
    Count::UploadedBytes,
    Count::AtlasBytes,
    Count::DamagePx,
    Count::DamageRects,
    Count::Layers,
    Count::LayersKept,
    Count::Nodes,
    Count::AccessSent,
    Count::Allocations,
    Count::AllocatedBytes,
    Count::DuplicateKeys,
    Count::LateWrites,
];

impl Count {
    fn index(self) -> usize {
        COUNTS.iter().position(|c| *c == self).unwrap_or(0)
    }
}

/// Why a frame missed its vblank (§3.7, Android `JankTracker`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Jank {
    /// On time, or not yet joined.
    #[default]
    None,
    /// The UI thread's work.
    UiCpu,
    /// The render thread's work.
    RenderCpu,
    /// The GPU.
    Gpu,
    /// The compositor's scheduling: not the app's.
    Compositor,
    /// Buffer stuffing: not the app's.
    Stuffing,
}

const JANKS: [Jank; 6] = [
    Jank::None,
    Jank::UiCpu,
    Jank::RenderCpu,
    Jank::Gpu,
    Jank::Compositor,
    Jank::Stuffing,
];

impl Jank {
    fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::UiCpu => 1,
            Self::RenderCpu => 2,
            Self::Gpu => 3,
            Self::Compositor => 4,
            Self::Stuffing => 5,
        }
    }

    /// Whether the app's own work missed (UI, render or GPU), not the compositor's or stuffing.
    pub(crate) fn is_app(self) -> bool {
        matches!(self, Self::UiCpu | Self::RenderCpu | Self::Gpu)
    }
}

/// One of the frame's most written signals (§4.1, "top writes").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TopWrite {
    /// The signal's name.
    pub(crate) name: NameId,
    /// Its writes this frame (clipped at `u16::MAX`, flagged).
    pub(crate) writes: u16,
}

/// How many top writes a record keeps.
pub(crate) const TOP_WRITES: usize = 8;

/// One UI main frame (§4.1): a fixed [`FRAME_RECORD_BYTES`] once encoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FrameRecord {
    /// [`FrameRecord::SATURATED`] and others.
    pub(crate) flags: u8,
    /// The window.
    pub(crate) window: u16,
    /// The frame number.
    pub(crate) frame: u64,
    /// The commit sequence it produced (joins its [`PresentRecord`]).
    pub(crate) commit: u64,
    /// Session-monotonic work start: the later of the grant and the first invalidation.
    pub(crate) t0_ns: u64,
    /// The page.
    pub(crate) page: Page,
    /// One bit per [`super::CauseKind`] that caused work.
    pub(crate) cause_bits: u16,
    /// The first input's sequence.
    pub(crate) first_input_seq: u32,
    /// Inputs handled.
    pub(crate) inputs: u32,
    /// The UI times by [`UiTime`] ([`FrameRecord::time`], [`FrameRecord::set_time`]).
    pub(crate) times: [u32; UI_TIMES.len()],
    /// Shown-by, nanoseconds from `t0` (joined later).
    pub(crate) shown_ns: u32,
    /// GPU time of its commit (joined by sequence).
    pub(crate) gpu_ns: u32,
    /// Render-thread time of its commit.
    pub(crate) render_ns: u32,
    /// Vblanks missed.
    pub(crate) missed_vblanks: u16,
    /// Why it missed.
    pub(crate) jank: Jank,
    /// The oldest input's input-to-shown, microseconds.
    pub(crate) input_to_shown_us: u32,
    /// The counters by [`Count`] ([`FrameRecord::count`], [`FrameRecord::set_count`]).
    pub(crate) counts: [u32; COUNTS.len()],
    /// The detectors that fired ([`super::detect::Detector::bit`]).
    pub(crate) detectors: u32,
    /// The most written signals, most writes first.
    pub(crate) top_writes: [TopWrite; TOP_WRITES],
}

/// Field offsets, in order.
mod at {
    pub(super) const VERSION: usize = 0;
    pub(super) const FLAGS: usize = 1;
    pub(super) const WINDOW: usize = 2;
    pub(super) const PAGE: usize = 4;
    pub(super) const CAUSE: usize = 6;
    pub(super) const FRAME: usize = 8;
    pub(super) const COMMIT: usize = 16;
    pub(super) const T0: usize = 24;
    pub(super) const FIRST_INPUT: usize = 32;
    pub(super) const INPUTS: usize = 36;
    pub(super) const TIMES: usize = 40;
    pub(super) const SHOWN: usize = 80;
    pub(super) const GPU: usize = 84;
    pub(super) const RENDER: usize = 88;
    pub(super) const INPUT_TO_SHOWN: usize = 92;
    pub(super) const MISSED: usize = 96;
    pub(super) const JANK: usize = 98;
    pub(super) const COUNTS: usize = 104;
    pub(super) const DETECTORS: usize = 256;
    pub(super) const TOP_WRITES: usize = 264;
    pub(super) const END: usize = 328;
}

impl Default for FrameRecord {
    fn default() -> Self {
        Self {
            flags: 0,
            window: 0,
            frame: 0,
            commit: 0,
            t0_ns: 0,
            page: Page::NONE,
            cause_bits: 0,
            first_input_seq: 0,
            inputs: 0,
            times: [0; UI_TIMES.len()],
            shown_ns: 0,
            gpu_ns: 0,
            render_ns: 0,
            missed_vblanks: 0,
            jank: Jank::None,
            input_to_shown_us: 0,
            counts: [0; COUNTS.len()],
            detectors: 0,
            top_writes: [TopWrite::default(); TOP_WRITES],
        }
    }
}

const _: () = assert!(at::TIMES + 4 * UI_TIMES.len() == at::SHOWN);
const _: () = assert!(at::COUNTS + 4 * COUNTS.len() == at::DETECTORS);
const _: () = assert!(at::TOP_WRITES + 8 * TOP_WRITES == at::END);
const _: () = assert!(at::END <= FRAME_RECORD_BYTES);

impl FrameRecord {
    /// A value did not fit its field and was clipped to its maximum.
    pub(crate) const SATURATED: u8 = 1;

    /// A UI time, nanoseconds.
    pub(crate) fn time(&self, t: UiTime) -> u32 {
        self.times.get(t.index()).copied().unwrap_or(0)
    }

    /// Set a UI time, clipped (and flagged) past `u32::MAX` ns.
    pub(crate) fn set_time(&mut self, t: UiTime, ns: u64) {
        let (v, clipped) = clip_u32(ns);
        if let Some(slot) = self.times.get_mut(t.index()) {
            *slot = v;
        }
        self.saturate(clipped);
    }

    /// Total of the disjoint UI work intervals (see [`UiTime::is_work`]).
    pub(crate) fn ui_work_ns(&self) -> u64 {
        outer_sum(&self.times)
    }

    /// A counter.
    pub(crate) fn count(&self, c: Count) -> u32 {
        self.counts.get(c.index()).copied().unwrap_or(0)
    }

    /// Set a counter, clipped (and flagged) past `u32::MAX`.
    pub(crate) fn set_count(&mut self, c: Count, n: u64) {
        let (v, clipped) = clip_u32(n);
        if let Some(slot) = self.counts.get_mut(c.index()) {
            *slot = v;
        }
        self.saturate(clipped);
    }

    /// Add to a counter, clipped (and flagged) past `u32::MAX`.
    pub(crate) fn add_count(&mut self, c: Count, n: u64) {
        self.set_count(c, u64::from(self.count(c)).saturating_add(n));
    }

    /// Set the joined timings, each clipped and flagged if it does not fit.
    pub(crate) fn set_joined(&mut self, shown_ns: u64, gpu_ns: u64, render_ns: u64, input_to_shown_us: u64) {
        let fields = [shown_ns, gpu_ns, render_ns, input_to_shown_us].map(clip_u32);
        let [(shown, a), (gpu, b), (render, c), (latency, d)] = fields;
        self.shown_ns = shown;
        self.gpu_ns = gpu;
        self.render_ns = render;
        self.input_to_shown_us = latency;
        self.saturate(a || b || c || d);
    }

    /// Set the missed vblanks, clipped and flagged past `u16::MAX`.
    pub(crate) fn set_missed(&mut self, missed: u64, jank: Jank) {
        let (v, clipped) = clip_u16(missed);
        self.missed_vblanks = v;
        self.jank = jank;
        self.saturate(clipped);
    }

    /// Keep the [`TOP_WRITES`] most written of `writes` (`(name, writes)`),
    /// most writes first, ties by name id, so equal inputs in any order
    /// give equal records (class 4). Allocates nothing.
    pub(crate) fn set_top_writes(&mut self, writes: &[(NameId, u32)]) {
        let mut top: [(NameId, u32); TOP_WRITES] = [(NameId::OTHER, 0); TOP_WRITES];
        let mut len = 0usize;
        for &(name, n) in writes {
            if n == 0 {
                continue;
            }
            let ahead = |a: (NameId, u32), b: (NameId, u32)| a.1 > b.1 || (a.1 == b.1 && a.0 < b.0);
            let Some(pos) = top.iter().take(len).position(|t| ahead((name, n), *t)).or(Some(len)) else {
                continue;
            };
            if pos >= TOP_WRITES {
                continue;
            }
            // Shift down by one, dropping the last if full.
            let mut i = len.min(TOP_WRITES.saturating_sub(1));
            while i > pos {
                let prev = top.get(i.saturating_sub(1)).copied();
                if let (Some(slot), Some(prev)) = (top.get_mut(i), prev) {
                    *slot = prev;
                }
                i = i.saturating_sub(1);
            }
            if let Some(slot) = top.get_mut(pos) {
                *slot = (name, n);
            }
            len = len.saturating_add(1).min(TOP_WRITES);
        }
        let mut clipped = false;
        for (slot, (name, n)) in self.top_writes.iter_mut().zip(top) {
            let (writes, c) = clip_u16(u64::from(n));
            clipped |= c;
            *slot = TopWrite { name, writes };
        }
        self.saturate(clipped);
    }

    fn saturate(&mut self, clipped: bool) {
        if clipped {
            self.flags |= Self::SATURATED;
        }
    }

    /// Write it, little-endian, into `out`.
    pub(crate) fn encode(&self, out: &mut [u8; FRAME_RECORD_BYTES]) {
        out.fill(0);
        let mut w = Writer { buf: out };
        w.u8(at::VERSION, VERSION);
        w.u8(at::FLAGS, self.flags);
        w.u16(at::WINDOW, self.window);
        w.u16(at::PAGE, self.page.raw());
        w.u16(at::CAUSE, self.cause_bits);
        w.u64(at::FRAME, self.frame);
        w.u64(at::COMMIT, self.commit);
        w.u64(at::T0, self.t0_ns);
        w.u32(at::FIRST_INPUT, self.first_input_seq);
        w.u32(at::INPUTS, self.inputs);
        for (i, t) in self.times.iter().enumerate() {
            w.u32(at::TIMES.saturating_add(i.saturating_mul(4)), *t);
        }
        w.u32(at::SHOWN, self.shown_ns);
        w.u32(at::GPU, self.gpu_ns);
        w.u32(at::RENDER, self.render_ns);
        w.u32(at::INPUT_TO_SHOWN, self.input_to_shown_us);
        w.u16(at::MISSED, self.missed_vblanks);
        w.u8(at::JANK, self.jank.code());
        for (i, c) in self.counts.iter().enumerate() {
            w.u32(at::COUNTS.saturating_add(i.saturating_mul(4)), *c);
        }
        w.u32(at::DETECTORS, self.detectors);
        for (i, t) in self.top_writes.iter().enumerate() {
            let base = at::TOP_WRITES.saturating_add(i.saturating_mul(8));
            w.u32(base, t.name.raw());
            w.u16(base.saturating_add(4), t.writes);
        }
    }

    /// Read one back.
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let r = Reader {
            buf: bytes.get(..FRAME_RECORD_BYTES).ok_or(DecodeError::Short)?,
        };
        let version = r.u8(at::VERSION)?;
        if version != VERSION {
            return Err(DecodeError::Version(version));
        }
        let jank = JANKS
            .get(usize::from(r.u8(at::JANK)?))
            .copied()
            .ok_or(DecodeError::Code)?;
        let mut times = [0u32; UI_TIMES.len()];
        for (i, t) in times.iter_mut().enumerate() {
            *t = r.u32(at::TIMES.saturating_add(i.saturating_mul(4)))?;
        }
        let mut counts = [0u32; COUNTS.len()];
        for (i, c) in counts.iter_mut().enumerate() {
            *c = r.u32(at::COUNTS.saturating_add(i.saturating_mul(4)))?;
        }
        let mut top_writes = [TopWrite::default(); TOP_WRITES];
        for (i, t) in top_writes.iter_mut().enumerate() {
            let base = at::TOP_WRITES.saturating_add(i.saturating_mul(8));
            *t = TopWrite {
                name: NameId::from_raw(r.u32(base)?),
                writes: r.u16(base.saturating_add(4))?,
            };
        }
        Ok(Self {
            flags: r.u8(at::FLAGS)?,
            window: r.u16(at::WINDOW)?,
            frame: r.u64(at::FRAME)?,
            commit: r.u64(at::COMMIT)?,
            t0_ns: r.u64(at::T0)?,
            page: Page::from_raw(r.u16(at::PAGE)?),
            cause_bits: r.u16(at::CAUSE)?,
            first_input_seq: r.u32(at::FIRST_INPUT)?,
            inputs: r.u32(at::INPUTS)?,
            times,
            shown_ns: r.u32(at::SHOWN)?,
            gpu_ns: r.u32(at::GPU)?,
            render_ns: r.u32(at::RENDER)?,
            missed_vblanks: r.u16(at::MISSED)?,
            jank,
            input_to_shown_us: r.u32(at::INPUT_TO_SHOWN)?,
            counts,
            detectors: r.u32(at::DETECTORS)?,
            top_writes,
        })
    }
}

/// One render-thread frame (§4.3), compositor-only frames included: a
/// fixed [`PRESENT_RECORD_BYTES`] once encoded. Times are session-monotonic
/// nanoseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PresentRecord {
    /// [`PresentRecord::WITHOUT_UI`], [`PresentRecord::RENEWED`].
    pub(crate) flags: u8,
    /// The commit shown.
    pub(crate) commit: u64,
    /// The vblank it was timed to.
    pub(crate) vblank_ns: u64,
    /// The present it targeted.
    pub(crate) target_ns: u64,
    /// When drawing started.
    pub(crate) drawing_ns: u64,
    /// When it was submitted.
    pub(crate) submitted_ns: u64,
    /// Shown-by: when the next acquire returned (0: it never showed, its
    /// present failed and its inputs went on to the next).
    pub(crate) shown_ns: u64,
    /// GPU time of the frame that drew it, joined by its timing tag
    /// (clipped and flagged past `u32::MAX`; 0 when not timed).
    pub(crate) gpu_ns: u32,
    /// Nonzero present identity within the session and OS window (D316).
    pub(crate) present_seq: u32,
    /// How many it shows first (clipped and flagged past `u16::MAX`).
    pub(crate) inputs: u16,
    /// Shown-by minus the arrival of the oldest of those inputs,
    /// microseconds (offset 60, the former pad; clipped and flagged).
    pub(crate) input_to_shown_us: u32,
}

impl PresentRecord {
    /// Drawn without a UI frame (a compositor-only frame).
    pub(crate) const WITHOUT_UI: u8 = 1;
    /// A renewed present of the same commit.
    pub(crate) const RENEWED: u8 = 2;
    /// The completed gesture crossed its input-to-shown floor (D319).
    pub(crate) const GESTURE_LATENCY: u8 = 64;
    /// A value did not fit its field and was clipped.
    pub(crate) const SATURATED: u8 = 4;
    /// Shown-by was predicted from the fitted vsync (the first vblank after
    /// its submit), not taken from an acquire: the thread went idle first.
    pub(crate) const ESTIMATED: u8 = 8;
    /// A timestamp set resolved. A measured zero duration is valid.
    pub(crate) const GPU_TIMED: u8 = 16;
    /// A set was sealed but the record left the ledger before it resolved.
    pub(crate) const GPU_LOST: u8 = 32;
    /// Drawn offscreen for a hidden window a devtools request waited on
    /// (ADR-0056): it entered the timeline, nothing was shown.
    pub(crate) const OFFSCREEN: u8 = 128;

    /// Set the GPU time, clipped and flagged past `u32::MAX` ns.
    pub(crate) fn set_gpu(&mut self, ns: u64) {
        let (v, clipped) = clip_u32(ns);
        self.gpu_ns = v;
        self.flags |= Self::GPU_TIMED;
        if clipped {
            self.flags |= Self::SATURATED;
        }
    }

    /// Set the inputs shown first, clipped and flagged past `u16::MAX`.
    pub(crate) fn set_inputs(&mut self, count: u32) {
        let (v, clipped) = clip_u16(u64::from(count));
        self.inputs = v;
        if clipped {
            self.flags |= Self::SATURATED;
        }
    }

    /// Set input-to-shown from nanoseconds, clipped and flagged past `u32::MAX` µs.
    pub(crate) fn set_input_to_shown(&mut self, ns: u64) {
        let (v, clipped) = clip_u32(ns / 1_000);
        self.input_to_shown_us = v;
        if clipped {
            self.flags |= Self::SATURATED;
        }
    }

    /// Write it, little-endian, into `out`.
    pub(crate) fn encode(&self, out: &mut [u8; PRESENT_RECORD_BYTES]) {
        out.fill(0);
        let mut w = Writer { buf: out };
        w.u8(0, PRESENT_VERSION);
        w.u8(1, self.flags);
        w.u16(2, self.inputs);
        w.u32(4, self.gpu_ns);
        w.u64(8, self.commit);
        w.u64(16, self.vblank_ns);
        w.u64(24, self.target_ns);
        w.u64(32, self.drawing_ns);
        w.u64(40, self.submitted_ns);
        w.u64(48, self.shown_ns);
        w.u32(56, self.present_seq);
        w.u32(60, self.input_to_shown_us);
    }

    /// Read one back.
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let r = Reader {
            buf: bytes.get(..PRESENT_RECORD_BYTES).ok_or(DecodeError::Short)?,
        };
        let version = r.u8(0)?;
        if version != PRESENT_VERSION {
            return Err(DecodeError::Version(version));
        }
        Ok(Self {
            flags: r.u8(1)?,
            inputs: r.u16(2)?,
            gpu_ns: r.u32(4)?,
            commit: r.u64(8)?,
            vblank_ns: r.u64(16)?,
            target_ns: r.u64(24)?,
            drawing_ns: r.u64(32)?,
            submitted_ns: r.u64(40)?,
            shown_ns: r.u64(48)?,
            present_seq: r.u32(56)?,
            input_to_shown_us: r.u32(60)?,
        })
    }
}

/// Space for fitting a frame's entries into a block, allocated once
/// ([`BlockScratch::new`]) so that encoding allocates nothing.
#[derive(Debug)]
pub(crate) struct BlockScratch {
    order: Vec<u16>,
    keep: Vec<bool>,
    folds: Vec<Entry>,
    seen: Vec<u64>,
}

impl Default for BlockScratch {
    fn default() -> Self {
        Self::new()
    }
}

/// Fold codes at the first level, `(why-kind, phase, op)`, and the second, `(phase, op)`.
const KIND_FOLDS: usize = CAUSE_KINDS.len() * PHASES.len() * OPS.len();

impl BlockScratch {
    /// Scratch for any tally.
    pub(crate) fn new() -> Self {
        let n = super::tally::TALLY_ENTRIES;
        Self {
            order: Vec::with_capacity(n),
            keep: Vec::with_capacity(n),
            folds: Vec::with_capacity(BLOCK_ENTRIES),
            seen: vec![0; KIND_FOLDS.div_ceil(64)],
        }
    }
}

/// The fold of `key` at `level` (1: `(<other>, why-kind, phase, op)`, 2:
/// `(<other>, unknown, phase, op)`), and its code in the `seen` bitset.
fn fold_key(key: Key, level: u8) -> (Key, usize) {
    let why = if level == 1 {
        key.why.kind_only()
    } else {
        Cause::UNKNOWN
    };
    let kind = usize::from(why.kind().code());
    let code = kind
        .saturating_mul(PHASES.len())
        .saturating_add(usize::from(key.phase.code()))
        .saturating_mul(OPS.len())
        .saturating_add(usize::from(key.op.code()));
    (Key::new(Site::OTHER, why, key.phase, key.op), code)
}

fn mark(seen: &mut [u64], code: usize) -> bool {
    let (word, bit) = (code.checked_div(64).unwrap_or(0), code.checked_rem(64).unwrap_or(0));
    let Some(w) = seen.get_mut(word) else {
        return false;
    };
    let m = 1u64.checked_shl(u32::try_from(bit).unwrap_or(0)).unwrap_or(0);
    let new = *w & m == 0;
    *w |= m;
    new
}

/// Write `entries` (a frame's, in first-touch order) as an attribution
/// block into `out`; returns the bytes written, or `None` if `out` is
/// smaller than the block.
///
/// At most [`BLOCK_ENTRIES`] entries are written. Past that, the entries
/// with the least self time (ties: the later touched) fold into `(<other>,
/// why-kind, phase, op)`, or into `(<other>, phase, op)` if even those are
/// too many. Every op stays counted (§4.2, class 13), and the header's
/// folded count is exactly the ops in the written [`FOLDED`] entries, the
/// tally's own folds included, each counted once ([`BLOCK_FOLDED`],
/// [`BLOCK_SATURATED`]). Kept entries keep first-touch order; folds follow,
/// in the order their first member was touched.
pub(crate) fn encode_block(entries: &[Entry], scratch: &mut BlockScratch, out: &mut [u8]) -> Option<usize> {
    let n = entries.len();
    scratch.keep.clear();
    scratch.keep.resize(n, true);
    scratch.folds.clear();
    if n > BLOCK_ENTRIES {
        choose_folds(entries, scratch);
    }
    let kept = scratch.keep.iter().filter(|k| **k).count();
    let total = kept.saturating_add(scratch.folds.len());
    let size = BLOCK_HEADER_BYTES.saturating_add(total.saturating_mul(BLOCK_ENTRY_BYTES));
    let out = out.get_mut(..size)?;
    let kept_entries = || entries.iter().zip(&scratch.keep).filter(|(_, k)| **k).map(|(e, _)| e);
    // The folded ops are exactly those in the FOLDED entries written: an
    // entry the tally folded and the block folds again is counted once.
    let mut folded = 0u32;
    let mut clipped = false;
    let written = kept_entries().chain(scratch.folds.iter());
    for e in written.filter(|e| e.flags & FOLDED != 0) {
        let (sum, c) = super::tally::add_u32(folded, e.count);
        folded = sum;
        clipped |= c;
    }
    let mut w = Writer { buf: out };
    w.u8(0, VERSION);
    let folded_flag = if folded > 0 { BLOCK_FOLDED } else { 0 };
    w.u8(1, folded_flag | if clipped { BLOCK_SATURATED } else { 0 });
    w.u16(2, u16::try_from(total).unwrap_or(u16::MAX));
    w.u32(4, folded);
    let mut at = BLOCK_HEADER_BYTES;
    for e in kept_entries().chain(scratch.folds.iter()) {
        write_entry(&mut w, at, e);
        at = at.saturating_add(BLOCK_ENTRY_BYTES);
    }
    Some(size)
}

/// Block header flags: some entries hold folded ops.
pub(crate) const BLOCK_FOLDED: u8 = 1;
/// Block header flags: the folded count was clipped at `u32::MAX`.
pub(crate) const BLOCK_SATURATED: u8 = 2;

#[cold]
#[inline(never)]
fn choose_folds(entries: &[Entry], scratch: &mut BlockScratch) {
    // Most self time first; ties by first touch: what is folded first is
    // the least self time, the later touched.
    scratch.order.clear();
    scratch
        .order
        .extend((0..entries.len()).filter_map(|i| u16::try_from(i).ok()));
    scratch.order.sort_unstable_by(|a, b| {
        let (ea, eb) = (entries.get(usize::from(*a)), entries.get(usize::from(*b)));
        let (sa, sb) = (ea.map_or(0, |e| e.self_ns), eb.map_or(0, |e| e.self_ns));
        sb.cmp(&sa).then(a.cmp(b))
    });
    for level in [1u8, 2] {
        // Keep the first `k` in that order, fold the rest: the largest `k`
        // with `k` + the rest's distinct folds within the block.
        scratch.seen.iter_mut().for_each(|w| *w = 0);
        let mut distinct = 0usize;
        let mut k = scratch.order.len();
        while k.saturating_add(distinct) > BLOCK_ENTRIES && k > 0 {
            k = k.saturating_sub(1);
            let Some(e) = scratch.order.get(k).and_then(|i| entries.get(usize::from(*i))) else {
                continue;
            };
            if mark(&mut scratch.seen, fold_key(e.key, level).1) {
                distinct = distinct.saturating_add(1);
            }
        }
        if k.saturating_add(distinct) <= BLOCK_ENTRIES {
            return apply_folds(entries, scratch, k, level);
        }
    }
}

fn apply_folds(entries: &[Entry], scratch: &mut BlockScratch, k: usize, level: u8) {
    for i in scratch.order.iter().skip(k) {
        if let Some(keep) = scratch.keep.get_mut(usize::from(*i)) {
            *keep = false;
        }
    }
    for (e, keep) in entries.iter().zip(&scratch.keep) {
        if *keep {
            continue;
        }
        let (key, _) = fold_key(e.key, level);
        let fold = match scratch.folds.iter().position(|f| f.key == key) {
            Some(at) => scratch.folds.get_mut(at),
            None => {
                scratch.folds.push(Entry::of(key, FOLDED, 0, 0, 0, 0));
                scratch.folds.last_mut()
            }
        };
        if let Some(f) = fold {
            let (count, a) = super::tally::add_u32(f.count, e.count);
            let (unchanged, b) = super::tally::add_u32(f.unchanged, e.unchanged);
            let (self_ns, c) = match f.self_ns.checked_add(e.self_ns) {
                Some(v) => (v, false),
                None => (u64::MAX, true),
            };
            f.flags |= e.flags;
            if a || b || c {
                f.flags |= SATURATED;
            }
            f.count = count;
            f.unchanged = unchanged;
            f.self_ns = self_ns;
            f.max_ns = f.max_ns.max(e.max_ns);
        }
    }
}

fn write_entry(w: &mut Writer<'_>, at: usize, e: &Entry) {
    let (self_ns, a) = clip_u32(e.self_ns);
    let (max_ns, b) = clip_u32(e.max_ns);
    let flags = if a || b { e.flags | SATURATED } else { e.flags };
    w.u32(at, e.key.site.raw());
    w.u32(at.saturating_add(4), e.key.why.raw());
    w.u8(at.saturating_add(8), e.key.phase.code());
    w.u8(at.saturating_add(9), e.key.op.code());
    w.u16(at.saturating_add(10), flags);
    w.u32(at.saturating_add(12), e.count);
    w.u32(at.saturating_add(16), e.unchanged);
    w.u32(at.saturating_add(20), self_ns);
    w.u32(at.saturating_add(24), max_ns);
}

/// A block read back: its entries and the ops folded.
pub(crate) fn decode_block(bytes: &[u8]) -> Result<(Vec<Entry>, u32), DecodeError> {
    let r = Reader { buf: bytes };
    let version = r.u8(0)?;
    if version != VERSION {
        return Err(DecodeError::Version(version));
    }
    let n = usize::from(r.u16(2)?);
    // Bounds before reading: no more entries than a block holds, and the
    // bytes for every one of them.
    if n > BLOCK_ENTRIES {
        return Err(DecodeError::Bounds);
    }
    let size = BLOCK_HEADER_BYTES.saturating_add(n.saturating_mul(BLOCK_ENTRY_BYTES));
    if bytes.len() < size {
        return Err(DecodeError::Short);
    }
    let folded = r.u32(4)?;
    let mut entries = Vec::with_capacity(n);
    for i in 0..n {
        let at = BLOCK_HEADER_BYTES.saturating_add(i.saturating_mul(BLOCK_ENTRY_BYTES));
        let why = Cause::from_raw(r.u32(at.saturating_add(4))?).ok_or(DecodeError::Code)?;
        let phase = Phase::from_code(r.u8(at.saturating_add(8))?).ok_or(DecodeError::Code)?;
        let op = Op::from_code(r.u8(at.saturating_add(9))?).ok_or(DecodeError::Code)?;
        let key = Key::new(Site::from_raw(r.u32(at)?), why, phase, op);
        entries.push(Entry::of(
            key,
            r.u16(at.saturating_add(10))?,
            r.u32(at.saturating_add(12))?,
            r.u32(at.saturating_add(16))?,
            u64::from(r.u32(at.saturating_add(20))?),
            u64::from(r.u32(at.saturating_add(24))?),
        ));
    }
    Ok((entries, folded))
}

/// Copy the `out.len()` entries with the most self time into `out`, most
/// first; ties ordered by `(site, op)`, then why and phase, so equal inputs
/// in any order give one answer (§5, class 4). Returns how many were copied.
pub(crate) fn top_entries(entries: &[Entry], out: &mut [Entry]) -> usize {
    let rank = |e: &Entry| {
        (
            std::cmp::Reverse(e.self_ns),
            e.key.site,
            e.key.op,
            e.key.why,
            e.key.phase,
        )
    };
    let mut len = 0usize;
    for e in entries {
        let pos = out.iter().take(len).position(|o| rank(e) < rank(o)).unwrap_or(len);
        if pos >= out.len() {
            continue;
        }
        let end = len.min(out.len().saturating_sub(1));
        if let Some(window) = out.get_mut(pos..=end) {
            window.rotate_right(1);
        }
        if let Some(slot) = out.get_mut(pos) {
            *slot = *e;
        }
        len = len.saturating_add(1).min(out.len());
    }
    len
}

/// Little-endian writes at fixed offsets; the layouts are checked at compile
/// time to fit, so a write out of bounds is skipped, never a panic.
struct Writer<'a> {
    buf: &'a mut [u8],
}

impl Writer<'_> {
    fn put<const N: usize>(&mut self, at: usize, bytes: [u8; N]) {
        if let Some(dst) = self.buf.get_mut(at..at.saturating_add(N)) {
            dst.copy_from_slice(&bytes);
        }
    }
    fn u8(&mut self, at: usize, v: u8) {
        self.put(at, [v]);
    }
    fn u16(&mut self, at: usize, v: u16) {
        self.put(at, v.to_le_bytes());
    }
    fn u32(&mut self, at: usize, v: u32) {
        self.put(at, v.to_le_bytes());
    }
    fn u64(&mut self, at: usize, v: u64) {
        self.put(at, v.to_le_bytes());
    }
}

struct Reader<'a> {
    buf: &'a [u8],
}

impl Reader<'_> {
    fn get<const N: usize>(&self, at: usize) -> Result<[u8; N], DecodeError> {
        self.buf
            .get(at..at.saturating_add(N))
            .and_then(|b| <[u8; N]>::try_from(b).ok())
            .ok_or(DecodeError::Short)
    }
    fn u8(&self, at: usize) -> Result<u8, DecodeError> {
        self.get::<1>(at).map(|[b]| b)
    }
    fn u16(&self, at: usize) -> Result<u16, DecodeError> {
        self.get(at).map(u16::from_le_bytes)
    }
    fn u32(&self, at: usize) -> Result<u32, DecodeError> {
        self.get(at).map(u32::from_le_bytes)
    }
    fn u64(&self, at: usize) -> Result<u64, DecodeError> {
        self.get(at).map(u64::from_le_bytes)
    }
}
