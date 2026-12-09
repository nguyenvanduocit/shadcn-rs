//! Field detectors (ADR-0051 §3.7): pure rules over a frame's record, its
//! attribution entries and a fixed in-memory [`History`] of the last
//! [`HISTORY`] records. Each rule reads the record's counters, the same ones
//! `score.py --measure` reads (class 26), and each has a floor that keeps
//! ordinary operation silent (class 20). Rules that need several frames
//! find them by frame number and by time, never by position (class 24).
//! FIELD-DETECT wires [`evaluate`] at frame end.

use super::record::{Count, FrameRecord, Jank, UiTime};
use super::tally::Entry;
use super::{CauseKind, Op, RESIDENT};

/// A detector (§3.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Detector {
    /// Work in a frame nothing caused.
    SteadyRedraw,
    /// Ops on resident rows while only scrolling, 3 frames in a row.
    ScrollRowWork,
    /// A remount.
    Remount,
    /// Missed vblanks the app's work caused.
    OverBudget,
    /// Input shown late.
    InputLatency,
    /// Work that changed nothing.
    Waste,
}

/// Every detector, in bit order.
pub(crate) const DETECTORS: [Detector; 6] = [
    Detector::SteadyRedraw,
    Detector::ScrollRowWork,
    Detector::Remount,
    Detector::OverBudget,
    Detector::InputLatency,
    Detector::Waste,
];

impl Detector {
    /// Its bit in [`FrameRecord::detectors`] and in a frame's met conditions.
    pub(crate) fn bit(self) -> u32 {
        match self {
            Self::SteadyRedraw => 1,
            Self::ScrollRowWork => 2,
            Self::Remount => 4,
            Self::OverBudget => 8,
            Self::InputLatency => 16,
            Self::Waste => 32,
        }
    }

    /// The static name it is sent by.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::SteadyRedraw => "steady-redraw",
            Self::ScrollRowWork => "scroll-row-work",
            Self::Remount => "remount",
            Self::OverBudget => "over-budget",
            Self::InputLatency => "input-latency",
            Self::Waste => "waste",
        }
    }
}

/// How many past records the detectors see.
pub(crate) const HISTORY: usize = 8;
/// Frames in a row scroll-row-work needs.
pub(crate) const SCROLL_ROW_FRAMES: u64 = 3;
/// Misses (or waste frames) within [`WITHIN_NS`] that fire over-budget (or waste).
pub(crate) const REPEATS: usize = 3;
/// The span repeats are counted over: 1 s.
pub(crate) const WITHIN_NS: u64 = 1_000_000_000;
/// A frame this long fires over-budget at once: 50 ms.
pub(crate) const LONG_FRAME_NS: u64 = 50_000_000;
/// The latency floor: 50 ms (or 3 intervals, if longer).
pub(crate) const LATENCY_FLOOR_NS: u64 = 50_000_000;
/// Unchanged ops a frame needs before it can count as waste.
pub(crate) const WASTE_FLOOR: u64 = 64;
/// Bytes uploaded that count as waste while damage is under 1% of the window: 256 KB.
pub(crate) const UPLOAD_WASTE_BYTES: u64 = 256 * 1024;

/// A past frame: its record and the detector conditions it met.
#[derive(Clone, Copy, Debug, Default)]
struct Past {
    record: FrameRecord,
    met: u32,
}

/// The last [`HISTORY`] frames, a fixed ring, and per detector the work
/// starts of the last frames that met its condition: "3 within 1 s" spans
/// up to a second of frames, more than the records kept (133 ms at 60 Hz).
/// Nothing is allocated per frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct History {
    past: [Option<Past>; HISTORY],
    next: usize,
    /// Per detector (in [`DETECTORS`] order), newest first.
    recent: [[Option<u64>; REPEATS - 1]; DETECTORS.len()],
}

impl History {
    /// Remember a frame and the conditions it met ([`Verdict::met`]).
    pub(crate) fn push(&mut self, record: &FrameRecord, met: u32) {
        if let Some(slot) = self.past.get_mut(self.next) {
            *slot = Some(Past { record: *record, met });
        }
        self.next = self.next.wrapping_add(1).checked_rem(HISTORY).unwrap_or(0);
        for (d, recent) in DETECTORS.iter().zip(self.recent.iter_mut()) {
            if met & d.bit() != 0 {
                recent.rotate_right(1);
                if let Some(first) = recent.first_mut() {
                    *first = Some(record.t0_ns);
                }
            }
        }
    }

    fn iter(&self) -> impl Iterator<Item = &Past> + '_ {
        self.past.iter().flatten()
    }

    /// Whether frame `frame` is remembered and met `bit`.
    fn met_at(&self, frame: u64, bit: u32) -> bool {
        self.iter().any(|p| p.record.frame == frame && p.met & bit != 0)
    }

    /// How many remembered frames in the second before `t0_ns` (not at or
    /// after it) met `detector`'s condition, up to [`REPEATS`] − 1.
    fn met_within(&self, t0_ns: u64, detector: Detector) -> usize {
        let from = t0_ns.saturating_sub(WITHIN_NS);
        let at = DETECTORS.iter().position(|d| *d == detector);
        let recent = at.and_then(|i| self.recent.get(i));
        recent.map_or(0, |r| r.iter().flatten().filter(|t| **t >= from && **t < t0_ns).count())
    }
}

/// What a frame needs beyond its record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Context {
    /// The display's refresh interval, nanoseconds.
    pub(crate) interval_ns: u64,
    /// The window's area, physical pixels.
    pub(crate) window_px: u64,
}

/// The detectors' answer for a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Verdict {
    /// The detectors that fired ([`Detector::bit`]).
    pub(crate) fired: u32,
    /// The per-frame conditions the frame met, kept in the [`History`].
    pub(crate) met: u32,
}

/// Judge a frame: its record, its attribution entries and the history
/// before it. The caller pushes the frame into the history afterwards.
pub(crate) fn evaluate(history: &History, record: &FrameRecord, entries: &[Entry], cx: &Context) -> Verdict {
    let mut v = Verdict::default();
    let mut set = |d: Detector, met: bool, fired: bool| {
        if met {
            v.met |= d.bit();
        }
        if fired {
            v.fired |= d.bit();
        }
    };
    let steady = steady_redraw(record);
    set(Detector::SteadyRedraw, steady, steady);
    let rows = scroll_row_work_met(record, entries);
    set(Detector::ScrollRowWork, rows, rows && scroll_row_work(history, record));
    let remounted = remount(record);
    set(Detector::Remount, remounted, remounted);
    let missed = over_budget_miss(record);
    set(Detector::OverBudget, missed, over_budget(history, record, missed));
    let late = input_latency(record, cx.interval_ns);
    set(Detector::InputLatency, late, late);
    let wasted = waste_met(record);
    set(
        Detector::Waste,
        wasted,
        waste(history, record, wasted) || upload_waste(record, cx.window_px),
    );
    v
}

/// `steady-redraw`: nothing caused the frame (`cause_bits == 0`), yet it
/// laid out, recorded or encoded. Floor 1: any such work breaks an invariant.
pub(crate) fn steady_redraw(r: &FrameRecord) -> bool {
    r.cause_bits == 0
        && (r.count(Count::LayoutRan) > 0 || r.count(Count::ChunksRecorded) > 0 || r.count(Count::Encoded) > 0)
}

/// The scroll causes: a scroll, and the scrollbar's animation beside it.
fn scroll_only(cause_bits: u16) -> bool {
    let scroll = CauseKind::Scroll.bit();
    let allowed = scroll | CauseKind::Animation.bit();
    cause_bits & scroll != 0 && cause_bits & !allowed == 0
}

/// The per-frame condition of `scroll-row-work`: the frame was caused only
/// by scrolling, and an op ran on a resident node because of the scroll,
/// timed or counted only (a measure, a layout ask and a placement are row
/// work too). A property move is not: moving a row is the scroll itself.
/// The wiring marks [`RESIDENT`] only for nodes mounted before this frame
/// that are not the scroller, its scrollbar or a sticky entry.
pub(crate) fn scroll_row_work_met(r: &FrameRecord, entries: &[Entry]) -> bool {
    scroll_only(r.cause_bits)
        && entries.iter().any(|e| {
            e.flags & RESIDENT != 0
                && e.key.why.kind() == CauseKind::Scroll
                && e.key.op != Op::PropertyMove
                && e.count > 0
        })
}

/// `scroll-row-work` fires when the condition held on this frame and the
/// two frames before it, by frame number.
pub(crate) fn scroll_row_work(history: &History, r: &FrameRecord) -> bool {
    let bit = Detector::ScrollRowWork.bit();
    (1..SCROLL_ROW_FRAMES).all(|back| r.frame.checked_sub(back).is_some_and(|f| history.met_at(f, bit)))
}

/// `remount`: any remount (floor 1: a remount loses state).
pub(crate) fn remount(r: &FrameRecord) -> bool {
    r.count(Count::Remounts) > 0
}

/// The per-frame condition of `over-budget`: a vblank missed because of the
/// app's own work (UI CPU, render CPU or GPU), never the compositor or
/// stuffing.
pub(crate) fn over_budget_miss(r: &FrameRecord) -> bool {
    r.missed_vblanks > 0 && r.jank.is_app()
}

/// A frame whose work took [`LONG_FRAME_NS`] or more: shown-by less the
/// forgiven wait once joined, else the UI's own work (a forgiven wait is
/// never charged as work, class 25).
pub(crate) fn long_frame(r: &FrameRecord) -> bool {
    let forgiven = u64::from(r.time(UiTime::Forgiven));
    let work = if r.shown_ns > 0 {
        u64::from(r.shown_ns).saturating_sub(forgiven)
    } else {
        r.ui_work_ns()
    };
    work >= LONG_FRAME_NS && (r.jank.is_app() || r.jank == Jank::None)
}

/// `over-budget` fires at [`REPEATS`] misses within a second, or on one long frame.
pub(crate) fn over_budget(history: &History, r: &FrameRecord, missed: bool) -> bool {
    let repeats = missed && history.met_within(r.t0_ns, Detector::OverBudget).saturating_add(1) >= REPEATS;
    repeats || long_frame(r)
}

/// `input-latency`: the oldest input (a click, key or text; the wiring
/// joins only those) was shown more than max(3 intervals, 50 ms) after it came.
pub(crate) fn input_latency(r: &FrameRecord, interval_ns: u64) -> bool {
    let floor = interval_ns.saturating_mul(3).max(LATENCY_FLOOR_NS);
    r.inputs > 0 && u64::from(r.input_to_shown_us).saturating_mul(1_000) > floor
}

/// `input-latency` for a compositor scroll gesture: its p95 input-to-shown
/// over 2 intervals + 8 ms.
pub(crate) fn gesture_latency(p95_ns: u64, interval_ns: u64) -> bool {
    p95_ns > interval_ns.saturating_mul(2).saturating_add(8_000_000)
}

/// The unchanged ops and the timed ops that ran, over the counters that have an outcome.
fn outcome(r: &FrameRecord) -> (u64, u64) {
    let pairs = [
        (Count::BindingsRan, Count::BindingsUnchanged),
        (Count::LayoutRan, Count::LayoutUnchanged),
        (Count::Shaped, Count::ShapedUnchanged),
        (Count::ChunksRecorded, Count::ChunksUnchanged),
    ];
    pairs.iter().fold((0u64, 0u64), |(waste, ran), (r_, u)| {
        (
            waste.saturating_add(u64::from(r.count(*u))),
            ran.saturating_add(u64::from(r.count(*r_))),
        )
    })
}

/// The per-frame condition of `waste`: at least [`WASTE_FLOOR`] unchanged
/// ops, and at least half the ops with an outcome changed nothing.
pub(crate) fn waste_met(r: &FrameRecord) -> bool {
    let (waste, ran) = outcome(r);
    waste >= WASTE_FLOOR && waste.saturating_mul(2) >= ran
}

/// `waste` fires at [`REPEATS`] waste frames within a second.
pub(crate) fn waste(history: &History, r: &FrameRecord, met: bool) -> bool {
    met && history.met_within(r.t0_ns, Detector::Waste).saturating_add(1) >= REPEATS
}

/// `waste` by upload: [`UPLOAD_WASTE_BYTES`] or more uploaded while the
/// damage is under 1% of the window.
pub(crate) fn upload_waste(r: &FrameRecord, window_px: u64) -> bool {
    window_px > 0
        && u64::from(r.count(Count::UploadedBytes)) >= UPLOAD_WASTE_BYTES
        && u64::from(r.count(Count::DamagePx)).saturating_mul(100) < window_px
}
