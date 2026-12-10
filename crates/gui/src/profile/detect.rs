//! Field detectors (ADR-0051 §3.7): pure rules over a frame's record, its
//! attribution entries and a fixed in-memory [`History`] of the last
//! [`HISTORY`] records. Each rule reads the record's counters, the same ones
//! `score.py --measure` reads (class 26), and each has a floor that keeps
//! ordinary operation silent (class 20). Rules that need several frames
//! find them by frame number and by time, never by position (class 24).
//! [`frame_end`] runs before publication. [`Joiner`] runs on the worker.

use super::record::{Count, FrameRecord, Jank, UiTime};
use super::tally::Entry;
use super::{CauseKind, Op, RESIDENT};

/// Finishes the field records of one OS window on the telemetry worker.
#[derive(Debug, Default)]
pub struct Joiner {
    history: History,
    unjudged: u64,
}

impl Joiner {
    /// Finish a drained frame on the first successful present covering its commit.
    pub fn join(
        &mut self,
        frame: &mut [u8],
        present: &[u8],
        shows: &super::Shows<'_>,
        handled: &super::Handled<'_>,
    ) -> Option<u32> {
        use crate::observe::InputKind;
        let p = super::record::PresentRecord::decode(present).ok()?;
        let mut r = FrameRecord::decode(frame).ok()?;
        if r.commit == 0 || p.commit < r.commit || p.shown_ns == 0 {
            return None;
        }
        let bytes = frame.get_mut(..super::record::FRAME_RECORD_BYTES)?.try_into().ok()?;
        if handled.truncated {
            self.count_unretained(r.inputs, handled.seqs.len());
        }
        let mut latency_ns = 0;
        let mut eligible_ns = 0;
        for m in shows.members {
            if handled.seqs.contains(&m.input_seq) {
                let elapsed = p.shown_ns.saturating_sub(m.arrival_ns);
                latency_ns = latency_ns.max(elapsed);
                if matches!(m.kind, InputKind::Click | InputKind::Key | InputKind::Text) {
                    eligible_ns = eligible_ns.max(elapsed);
                }
            }
        }
        let missed = crate::compositor::present::missed(p.shown_ns, p.target_ns, shows.interval_ns);
        let render = p.submitted_ns.saturating_sub(p.drawing_ns);
        let gpu = u64::from(p.gpu_ns);
        let jank = if missed == 0 {
            Jank::None
        } else if r.t0_ns.saturating_add(r.ui_work_ns()) > p.target_ns {
            Jank::UiCpu
        } else if p.drawing_ns <= p.target_ns && p.submitted_ns > p.target_ns {
            Jank::RenderCpu
        } else if gpu != 0 && p.submitted_ns <= p.target_ns && p.submitted_ns.saturating_add(gpu) > p.target_ns {
            Jank::Gpu
        } else if u64::from(r.time(UiTime::Forgiven)) >= shows.interval_ns && shows.interval_ns > 0 {
            Jank::Stuffing
        } else {
            Jank::Compositor
        };
        r.set_joined(p.shown_ns.saturating_sub(r.t0_ns), gpu, render, latency_ns / 1_000);
        r.set_missed(u64::from(missed), jank);
        if let Some(d) = shows.drawn.filter(|_| p.commit == r.commit) {
            for (count, value) in [
                (Count::Encoded, d.encoded),
                (Count::UploadedBytes, d.uploaded_bytes),
                (Count::AtlasBytes, d.atlas_bytes),
                (Count::DamagePx, d.damage_px),
                (Count::DamageRects, d.damage_rects),
                (Count::Layers, d.layers),
                (Count::LayersKept, d.layers_kept),
            ] {
                r.set_count(count, value);
            }
            if upload_waste(&r, d.window_px) {
                r.detectors |= Detector::Waste.bit();
            }
        }
        let verdict = joined(&self.history, &r, late_input(eligible_ns, shows.interval_ns));
        r.detectors |= verdict.fired;
        self.history.push(&r, verdict.met);
        r.encode(bytes);
        Some(r.detectors)
    }

    fn count_unretained(&mut self, inputs: u32, retained: usize) {
        let count = u64::from(inputs).saturating_sub(u64::try_from(retained).unwrap_or(u64::MAX));
        self.unjudged = self.unjudged.saturating_add(count);
    }

    /// Number of UI inputs beyond the retained set on finished frames.
    #[must_use]
    pub fn unjudged_inputs(&self) -> u64 {
        self.unjudged
    }

    /// Check the latency of a completed gesture delivered without a present.
    pub fn gesture(&mut self, g: &crate::observe::ScrollGesture) -> bool {
        gesture_latency(g.latency_p95_us.saturating_mul(1_000), g.interval_ns)
    }

    /// Mark the present when its completed scroll gesture exceeds the latency floor.
    pub fn shown(&mut self, present: &mut [u8], shows: &super::Shows<'_>) -> bool {
        if super::record::PresentRecord::decode(present).is_err()
            || !shows
                .gesture
                .is_some_and(|g| gesture_latency(g.latency_p95_us.saturating_mul(1_000), shows.interval_ns))
        {
            return false;
        }
        if let Some(flags) = present.get_mut(1) {
            *flags |= super::record::PresentRecord::GESTURE_LATENCY;
            return true;
        }
        false
    }

    /// Finish a frame using UI work alone after the worker stops waiting for a present.
    pub fn unshown(&mut self, frame: &mut [u8]) -> u32 {
        let Ok(mut r) = FrameRecord::decode(frame) else {
            return 0;
        };
        let Some(bytes) = frame
            .get_mut(..super::record::FRAME_RECORD_BYTES)
            .and_then(|b| b.try_into().ok())
        else {
            return 0;
        };
        self.count_unretained(r.inputs, super::pool::HANDLED_MAX);
        if long_frame(&r) {
            r.detectors |= Detector::OverBudget.bit();
        }
        r.encode(bytes);
        self.history.push(&r, 0);
        r.detectors
    }
}

#[cfg(test)]
mod join_tests {
    use super::*;
    use crate::observe::{InputKind, PresentInput};
    use crate::profile::Shows;
    use crate::profile::record::{FRAME_RECORD_BYTES, PRESENT_RECORD_BYTES, PresentRecord};

    fn feedback_frame(
        commit: u64,
        shown_commit: u64,
        flags: u8,
        drawn: Option<crate::profile::DrawnCounts>,
    ) -> FrameRecord {
        let mut bytes = [0; FRAME_RECORD_BYTES];
        FrameRecord {
            commit,
            ..Default::default()
        }
        .encode(&mut bytes);
        let mut header = [0; PRESENT_RECORD_BYTES];
        PresentRecord {
            commit: shown_commit,
            flags,
            shown_ns: 1,
            ..Default::default()
        }
        .encode(&mut header);
        let mut shows = Shows::new(&[], 16_000_000, None);
        shows.drawn = drawn;
        Joiner::default()
            .join(&mut bytes, &header, &shows, &Default::default())
            .unwrap();
        FrameRecord::decode(&bytes).unwrap()
    }

    #[test]
    fn field_detect_feedback_charges_only_the_drawn_commit() {
        let draw = Some(crate::profile::DrawnCounts {
            encoded: 173,
            uploaded_bytes: UPLOAD_WASTE_BYTES,
            window_px: 1_000_000,
            atlas_bytes: 82,
            damage_px: 31,
            damage_rects: 2,
            layers: 4,
            layers_kept: 3,
        });
        for (commit, presented, flags, counts, expected) in [
            (1, 2, 0, draw, 0),
            (2, 2, 0, draw, 173),
            (3, 3, PresentRecord::RENEWED, None, 0),
            (4, 4, 0, None, 0),
            (5, 5, PresentRecord::WITHOUT_UI, draw, 173),
            (6, 6, PresentRecord::WITHOUT_UI, None, 0),
        ] {
            let got = feedback_frame(commit, presented, flags, counts);
            assert_eq!(got.count(Count::Encoded), expected);
            let counters = [
                Count::UploadedBytes,
                Count::AtlasBytes,
                Count::DamagePx,
                Count::DamageRects,
                Count::Layers,
                Count::LayersKept,
            ];
            assert_eq!(
                counters.map(|c| got.count(c)),
                if expected == 0 {
                    [0; 6]
                } else {
                    [262_144, 82, 31, 2, 4, 3]
                }
            );
            assert_eq!(got.detectors, if expected == 0 { 0 } else { Detector::Waste.bit() });
        }
    }

    #[test]
    fn field_detect_join_classifies_misses_and_uses_window_history() {
        let mut joiner = Joiner::default();
        let shows = Shows {
            members: &[],
            drawn: None,
            interval_ns: 16_000_000,
            gesture: None,
        };
        for (i, expected) in [
            Jank::Compositor,
            Jank::UiCpu,
            Jank::Stuffing,
            Jank::Gpu,
            Jank::RenderCpu,
        ]
        .into_iter()
        .enumerate()
        {
            let seq = u32::try_from(i + 1).unwrap();
            let t0 = u64::from(seq) * 100_000_000;
            let mut r = FrameRecord {
                commit: 11,
                frame: u64::from(seq),
                t0_ns: t0,
                ..FrameRecord::default()
            };
            let mut p = PresentRecord {
                commit: 11,
                present_seq: seq,
                target_ns: t0 + 16_000_000,
                drawing_ns: t0 + 8_000_000,
                submitted_ns: t0 + 10_000_000,
                shown_ns: t0 + 32_000_000,
                ..PresentRecord::default()
            };
            match expected {
                Jank::UiCpu => r.set_time(UiTime::Build, 18_000_000),
                Jank::Stuffing => r.set_time(UiTime::Forgiven, 20_000_000),
                Jank::Gpu => p.gpu_ns = 8_000_000,
                Jank::RenderCpu => p.submitted_ns += 8_000_000,
                _ => {}
            }
            let mut frame = [0; FRAME_RECORD_BYTES];
            let mut header = [0; PRESENT_RECORD_BYTES];
            r.encode(&mut frame);
            p.encode(&mut header);
            assert_eq!(
                joiner.join(&mut frame, &header, &shows, &crate::profile::Handled::default()),
                Some(if i == 4 { 8 } else { 0 })
            );
            let got = FrameRecord::decode(&frame).unwrap();
            assert_eq!((got.jank, got.missed_vblanks), (expected, 1));
        }
    }

    #[test]
    fn field_detect_unshown_and_gesture_thresholds_are_independent() {
        let mut joiner = Joiner::default();
        for (ns, bits) in [(49_999_999, 1), (50_000_000, 9)] {
            let mut r = FrameRecord {
                detectors: 1,
                ..FrameRecord::default()
            };
            r.set_time(UiTime::Layout, ns);
            let mut frame = [0; FRAME_RECORD_BYTES];
            r.encode(&mut frame);
            assert_eq!(joiner.unshown(&mut frame), bits);
            assert_eq!(FrameRecord::decode(&frame).unwrap().detectors, bits);
        }
        let p = PresentRecord {
            present_seq: 7,
            shown_ns: 1,
            flags: PresentRecord::WITHOUT_UI,
            ..PresentRecord::default()
        };
        for (us, late) in [(40_000, false), (40_001, true)] {
            let shows = Shows {
                members: &[],
                drawn: None,
                interval_ns: 16_000_000,
                gesture: Some(crate::observe::ScrollGesture {
                    first_input_seq: 8,
                    latency_p95_us: us,
                    interval_ns: 16_000_000,
                    ..Default::default()
                }),
            };
            let mut bytes = [0; PRESENT_RECORD_BYTES];
            p.encode(&mut bytes);
            assert_eq!(joiner.shown(&mut bytes, &shows), late);
            assert_eq!(joiner.gesture(shows.gesture.as_ref().unwrap()), late);
            assert_eq!(
                PresentRecord::decode(&bytes).unwrap().flags,
                1 | if late { 64 } else { 0 }
            );
        }
    }

    #[test]
    fn field_detect_join_matches_commit_and_only_eligible_members() {
        let r = FrameRecord {
            commit: 4,
            frame: 9,
            t0_ns: 2_000_000,
            first_input_seq: 2,
            inputs: 3,
            detectors: 4,
            ..FrameRecord::default()
        };
        let mut bytes = [0; FRAME_RECORD_BYTES];
        r.encode(&mut bytes);
        let original = bytes;
        let mut p = PresentRecord {
            commit: 3,
            shown_ns: 91_000_000,
            target_ns: 91_000_000,
            ..PresentRecord::default()
        };
        let mut header = [0; PRESENT_RECORD_BYTES];
        p.encode(&mut header);
        let members = [
            PresentInput {
                input_seq: 1,
                arrival_ns: 1,
                kind: InputKind::Key,
            },
            PresentInput {
                input_seq: 2,
                arrival_ns: 2,
                kind: InputKind::Scroll,
            },
            PresentInput {
                input_seq: 4,
                arrival_ns: 31_000_000,
                kind: InputKind::Text,
            },
        ];
        let shows = Shows {
            members: &members,
            drawn: None,
            interval_ns: 10_000_000,
            gesture: None,
        };
        let mut joiner = Joiner::default();
        assert_eq!(
            joiner.join(
                &mut bytes,
                &header,
                &shows,
                &crate::profile::Handled::new(&[2, 3, 4], false)
            ),
            None
        );
        assert_eq!(bytes, original);
        p.commit = 5;
        p.encode(&mut header);
        assert_eq!(
            joiner.join(
                &mut bytes,
                &header,
                &shows,
                &crate::profile::Handled::new(&[2, 3, 4], false)
            ),
            Some(4 | 16)
        );
        let joined = FrameRecord::decode(&bytes).unwrap();
        assert_eq!((joined.shown_ns, joined.input_to_shown_us), (89_000_000, 90_999));
        let scroll_only = Shows::new(&members[..2], shows.interval_ns, None);
        bytes = original;
        assert_eq!(
            joiner.join(
                &mut bytes,
                &header,
                &scroll_only,
                &crate::profile::Handled::new(&[2, 3, 4], false)
            ),
            Some(4)
        );
        assert_eq!(FrameRecord::decode(&bytes).unwrap().input_to_shown_us, 90_999);
    }
}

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
#[cfg(test)]
pub(crate) fn evaluate(history: &History, record: &FrameRecord, entries: &[Entry], cx: &Context) -> Verdict {
    let ui = frame_end(history, record, entries);
    let shown = joined(history, record, input_latency(record, cx.interval_ns));
    Verdict {
        met: ui.met | shown.met,
        fired: ui.fired
            | shown.fired
            | if upload_waste(record, cx.window_px) {
                Detector::Waste.bit()
            } else {
                0
            },
    }
}

fn joined(history: &History, record: &FrameRecord, late: bool) -> Verdict {
    let missed = over_budget_miss(record);
    let latency = if late { Detector::InputLatency.bit() } else { 0 };
    Verdict {
        met: latency | if missed { Detector::OverBudget.bit() } else { 0 },
        fired: latency
            | if over_budget(history, record, missed) {
                Detector::OverBudget.bit()
            } else {
                0
            },
    }
}

pub(crate) fn frame_end(history: &History, record: &FrameRecord, entries: &[Entry]) -> Verdict {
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
    let wasted = waste_met(record);
    set(Detector::Waste, wasted, waste(history, record, wasted));
    v
}

/// `steady-redraw`: nothing caused the frame (`cause_bits == 0`), yet it
/// laid out or recorded chunks. Floor 1: any such work breaks an invariant.
pub(crate) fn steady_redraw(r: &FrameRecord) -> bool {
    r.cause_bits == 0 && (r.count(Count::LayoutRan) > 0 || r.count(Count::ChunksRecorded) > 0)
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

/// A long UI, render or GPU work interval. The stages can overlap.
pub(crate) fn long_frame(r: &FrameRecord) -> bool {
    let work = r.ui_work_ns().max(u64::from(r.render_ns)).max(u64::from(r.gpu_ns));
    work >= LONG_FRAME_NS && (r.jank.is_app() || r.jank == Jank::None)
}

/// `over-budget` fires at [`REPEATS`] misses within a second, or on one long frame.
pub(crate) fn over_budget(history: &History, r: &FrameRecord, missed: bool) -> bool {
    let repeats = missed && history.met_within(r.t0_ns, Detector::OverBudget).saturating_add(1) >= REPEATS;
    repeats || long_frame(r)
}

/// `input-latency`: the oldest input (a click, key or text; the wiring
/// joins only those) was shown more than max(3 intervals, 50 ms) after it came.
#[cfg(test)]
pub(crate) fn input_latency(r: &FrameRecord, interval_ns: u64) -> bool {
    r.inputs > 0 && late_input(u64::from(r.input_to_shown_us).saturating_mul(1_000), interval_ns)
}

fn late_input(eligible_ns: u64, interval_ns: u64) -> bool {
    eligible_ns > interval_ns.saturating_mul(3).max(LATENCY_FLOOR_NS)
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
