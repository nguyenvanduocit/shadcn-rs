//! The present ledger (ADR-0051 §4.3): its failure classes and its seeded
//! generator, judged by a referee that models shown-by on its own.

use super::{Delivery, Draw, Gesture, Ledger, Outcome, PENDING, WheelTo, missed};
use crate::compositor::WheelPhase;
use crate::profile::record::PresentRecord;

use crate::observe::PresentInput;

const MS: u64 = 1_000_000;

impl Ledger {
    fn recording() -> Self {
        let mut ledger = Self::default();
        ledger.attach();
        ledger
    }

    fn wheel(&mut self, at: u64, phase: WheelPhase, delta: (f32, f32), to: WheelTo) -> u32 {
        use super::Boundary;
        use crate::compositor::WheelStep;
        let step = WheelStep {
            time: at,
            phase,
            precise: phase != WheelPhase::None,
            ..Default::default()
        };
        let began = if phase == WheelPhase::Touched {
            self.test_latch.touch(at);
            at
        } else {
            if phase == WheelPhase::Began {
                self.test_latch.begin();
            }
            let held = self.test_latch.held(&step, || None).is_some();
            self.test_latch.went(&step, None, Some(()), held).unwrap().began
        };
        self.wheel_observed(
            at,
            Boundary {
                scroller: None,
                moved: false,
                site: 0,
                began,
                open: self.test_latch.holds().is_some(),
            },
            delta,
            to,
        )
    }
}

fn member(input_seq: u32, arrival_ns: u64) -> PresentInput {
    PresentInput {
        input_seq,
        arrival_ns,
        kind: crate::observe::InputKind::Other,
    }
}

fn pairs(group: &[PresentInput]) -> Vec<(u32, u64)> {
    group.iter().map(|m| (m.input_seq, m.arrival_ns)).collect()
}

#[test]
fn a_sink_unwinding_after_delivery_never_repeats_a_record() {
    let mut ledger = Ledger::recording();
    let first = draw(1, None, 16 * MS, Outcome::Same, None);
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ledger.drawn(first, &mut |_| panic!("after delivery"));
    }));
    assert!(panic.is_err());
    let mut seen = Vec::new();
    ledger.drawn(draw(2, None, 32 * MS, Outcome::Same, None), &mut sink(&mut seen));
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].commit, 2);
}

#[test]
fn presents_after_the_feed_is_gone_are_dropped_not_blocked() {
    let (mut sink, feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    drop(feed);
    sink.send(&Delivery {
        drawn: None,
        record: PresentRecord {
            present_seq: 1,
            ..Default::default()
        },
        interval_ns: 0,
        gesture: None,
        members: Some(&[member(1, 42)]),
    });
    assert_eq!(sink.counts.dropped.load(std::sync::atomic::Ordering::Relaxed), 1);
}

#[test]
fn only_the_attached_windows_render_thread_writes_presents() {
    use crate::compositor::thread::ToRender;
    use std::sync::{Arc, mpsc::channel};
    let (a, rx) = channel();
    let (b, other) = channel();
    let (a, b) = (Arc::new(a), Arc::new(b));
    super::serve(Arc::downgrade(&b));
    super::serve(Arc::downgrade(&a));
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    assert!(other.try_recv().is_err());
    let ToRender::Presents(mut presents) = rx.try_recv().unwrap() else {
        panic!("expected pool attach")
    };
    // Replacing the UI pool closes its frame producer before the render
    // thread takes the replacement. The old feed must still accept its tail.
    let (replacement, _next_feed) = crate::profile::pool();
    replacement.attach();
    assert!(!feed.is_closed());
    presents.send(&Delivery {
        drawn: None,
        record: PresentRecord {
            present_seq: 1,
            commit: 71,
            inputs: 1,
            ..Default::default()
        },
        interval_ns: 0,
        gesture: None,
        members: Some(&[member(3, 42)]),
    });
    assert_eq!(
        feed.presents(|bytes, shows| {
            let members = shows.members;
            assert_eq!(PresentRecord::decode(bytes).unwrap().commit, 71);
            assert_eq!(members, &[member(3, 42)]);
        }),
        1
    );
    drop(presents);
    assert!(feed.is_closed());
}

#[test]
fn steady_present_bookkeeping_allocates_nothing() {
    let (mut sink, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    let mut l = Ledger::recording();
    let (_, allocations) = crate::heap::allocations(|| {
        for k in 1..=512 {
            l.input(k, crate::observe::InputKind::Other);
            l.granted(k);
            let mut frame = draw(k, Some(k), k * 16 * MS, Outcome::Presented, Some(k));
            frame.drawn = Some(crate::profile::DrawnCounts {
                encoded: k,
                ..Default::default()
            });
            l.drawn(frame, &mut |r| sink.send(r));
            l.shown(frame.target_ns, &mut |r| sink.send(r));
            l.gpu(k, MS, &mut |r| sink.send(r));
        }
    });
    assert_eq!(
        feed.drain(&mut |bytes, shows| {
            let members = shows.members;
            let r = PresentRecord::decode(bytes).unwrap();
            assert_eq!(members, &[member(r.present_seq, r.commit)]);
            assert_eq!(shows.drawn.unwrap().encoded, r.commit);
        }),
        512
    );
    assert_eq!(allocations, 0);
}

#[test]
fn field_detect_same_shows_atlas_bytes_once() {
    let mut ledger = Ledger::recording();
    let mut counts = Vec::new();
    for answers in [Some(1), None] {
        let mut attempt = draw(1, answers, MS, Outcome::Same, None);
        attempt.drawn = Some(crate::profile::DrawnCounts {
            atlas_bytes: 64,
            ..Default::default()
        });
        ledger.drawn(attempt, &mut |r| {
            let mut header = [0; crate::profile::record::PRESENT_RECORD_BYTES];
            r.record.encode(&mut header);
            let mut frame = [0; crate::profile::record::FRAME_RECORD_BYTES];
            crate::profile::record::FrameRecord {
                commit: 1,
                ..Default::default()
            }
            .encode(&mut frame);
            let mut shows = crate::profile::Shows::new(&[], r.interval_ns, None);
            shows.drawn = r.drawn;
            crate::profile::Joiner::default()
                .join(&mut frame, &header, &shows, &Default::default())
                .unwrap();
            let joined = crate::profile::record::FrameRecord::decode(&frame).unwrap();
            counts.push((
                r.drawn.is_some(),
                joined.count(crate::profile::record::Count::AtlasBytes),
            ));
        });
    }
    assert_eq!(counts, [(true, 64), (false, 0)]);
}

#[test]
fn touching_then_moving_is_one_gesture_across_idle() {
    let mut l = Ledger::recording();
    l.wheel(MS, WheelPhase::Touched, (0., 0.), WheelTo::Nowhere);
    l.idle(&|_, t| t, &mut |_| {});
    l.wheel(2 * MS, WheelPhase::Began, (1., 0.), WheelTo::Compositor);
    assert!(l.take_gesture().is_none());
    l.drawn(draw(1, None, 16 * MS, Outcome::Same, None), &mut |_| {});
    l.wheel(18 * MS, WheelPhase::Cancelled, (0., 0.), WheelTo::Nowhere);
    assert_eq!(l.take_gesture().unwrap().inputs, 3);
}

fn draw(commit: u64, answers: Option<u64>, target: u64, outcome: Outcome, gpu_tag: Option<u64>) -> Draw {
    Draw {
        composed: true,
        drawn: None,
        commit,
        answers,
        without_ui: answers.is_none(),
        renewed: false,
        vblank_ns: target.saturating_sub(16 * MS),
        target_ns: target,
        drawing_ns: target.saturating_sub(10 * MS),
        submitted_ns: target.saturating_sub(8 * MS),
        interval_ns: 16 * MS,
        outcome,
        gpu_tag,
        presented_tag: None,
    }
}

/// Collects what the ledger hands on.
fn sink(out: &mut Vec<PresentRecord>) -> impl FnMut(&Delivery<'_>) + '_ {
    |r| {
        let mut bytes = [0; crate::profile::record::PRESENT_RECORD_BYTES];
        r.record.encode(&mut bytes);
        out.push(PresentRecord::decode(&bytes).unwrap());
    }
}

/// The token rule: a commit answering grant 2 shows grant 1's inputs too
/// (its own commit was superseded before a draw), once, with the oldest
/// input's input-to-shown.
#[test]
fn a_superseded_commit_leaves_its_inputs_to_the_one_drawn() {
    let mut l = Ledger::recording();
    let mut out = Vec::new();
    let a = l.input(100 * MS, crate::observe::InputKind::Other);
    l.granted(1);
    let b = l.input(105 * MS, crate::observe::InputKind::Other);
    l.granted(2);
    l.drawn(
        draw(7, Some(2), 130 * MS, Outcome::Presented, None),
        &mut sink(&mut out),
    );
    assert!(out.is_empty(), "not shown yet");
    l.shown(131 * MS, &mut sink(&mut out));
    assert_eq!(out.len(), 1);
    let r = out[0];
    assert_eq!(
        (r.present_seq, r.inputs),
        (1, 2),
        "both inputs ({a}, {b}) shown first by commit 7"
    );
    assert_eq!(r.shown_ns, 131 * MS);
    assert_eq!(r.input_to_shown_us, 31_000, "from the oldest input");
    assert_eq!(r.commit, 7);
}

/// A present that failed hands its inputs to the next present (Chromium's
/// `should_keep_info`): shown by exactly one, never by none.
#[test]
fn a_failed_present_hands_its_inputs_to_the_next() {
    let mut l = Ledger::recording();
    let mut out = Vec::new();
    l.input(10 * MS, crate::observe::InputKind::Other);
    l.granted(1);
    l.drawn(draw(1, Some(1), 30 * MS, Outcome::Failed, None), &mut sink(&mut out));
    l.drawn(draw(1, None, 46 * MS, Outcome::Presented, None), &mut sink(&mut out));
    l.shown(47 * MS, &mut sink(&mut out));
    assert_eq!(out.len(), 2);
    assert_eq!((out[0].inputs, out[0].shown_ns), (0, 0), "the failed one shows nothing");
    assert_eq!((out[1].present_seq, out[1].inputs), (2, 1));
    assert_eq!(out[1].input_to_shown_us, 37_000);
}

/// Class 24: the second query set can finish before the first.
#[test]
fn gpu_time_joins_by_tag_not_by_order() {
    let mut l = Ledger::recording();
    let mut out = Vec::new();
    l.drawn(draw(1, None, 16 * MS, Outcome::Same, Some(5)), &mut sink(&mut out));
    l.drawn(draw(1, None, 32 * MS, Outcome::Same, Some(6)), &mut sink(&mut out));
    assert!(out.is_empty(), "both wait for their GPU time");
    l.gpu(6, 3 * MS, &mut sink(&mut out));
    assert!(out.is_empty(), "frame 5 may still complete after frame 6");
    l.gpu(5, 2 * MS, &mut sink(&mut out));
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].gpu_ns, 2_000_000, "frame 5's own");
    assert_eq!(out[1].gpu_ns, 3_000_000, "frame 6's own");
}

/// Class 13: shown-by that never comes leaves at most `PENDING` records
/// waiting; the oldest go as they are, counted, and every draw is handed on
/// once.
#[test]
fn pending_records_stay_bounded_when_shown_never_comes() {
    let mut l = Ledger::recording();
    let mut out = Vec::new();
    for i in 0..40u64 {
        l.drawn(
            draw(i, None, (i + 1) * 16 * MS, Outcome::Presented, None),
            &mut sink(&mut out),
        );
        assert!(l.len <= PENDING);
    }
    assert_eq!(out.len(), 40 - PENDING);
    assert_eq!(l.forced(), 40 - u64::try_from(PENDING).unwrap_or(0));
    assert!(out.iter().all(|r| r.flags & PresentRecord::ESTIMATED != 0));
    l.idle(&|_, t| t, &mut sink(&mut out));
    assert_eq!(out.len(), 40, "each draw once");
}

/// Class 25: the vblank wait is not render time: render time is drawing to
/// submitted, and an acquire that comes late moves shown-by only.
#[test]
fn the_acquire_wait_is_not_render_time() {
    let mut l = Ledger::recording();
    let mut out = Vec::new();
    l.drawn(draw(1, None, 32 * MS, Outcome::Presented, None), &mut sink(&mut out));
    l.shown(80 * MS, &mut sink(&mut out));
    let r = out[0];
    assert_eq!(r.submitted_ns - r.drawing_ns, 2 * MS);
    assert_eq!(r.shown_ns, 80 * MS);
    assert_eq!(missed(r.shown_ns, r.target_ns, 16 * MS), 3);
}

/// Idle before the next acquire: shown-by is predicted and flagged.
#[test]
fn going_idle_predicts_shown_by_and_flags_it() {
    let mut l = Ledger::recording();
    let mut out = Vec::new();
    l.input(10 * MS, crate::observe::InputKind::Other);
    l.granted(1);
    l.drawn(draw(1, Some(1), 32 * MS, Outcome::Presented, None), &mut sink(&mut out));
    l.idle(&|submitted, target| target.max(submitted), &mut sink(&mut out));
    assert_eq!(out[0].shown_ns, 32 * MS);
    assert_ne!(out[0].flags & PresentRecord::ESTIMATED, 0);
    assert_eq!(out[0].input_to_shown_us, 22_000);
}

/// One scroll gesture is one unit: its wheels, the frames shown while it
/// went on, their missed vblanks and its p95 input-to-shown, told once
/// its last frame is shown.
#[test]
fn a_scroll_gesture_is_one_unit() {
    let mut l = Ledger::recording();
    let mut out = Vec::new();
    let first = l.wheel(MS, WheelPhase::Began, (0.0, 3.0), WheelTo::Compositor);
    for i in 0..4u64 {
        l.wheel((2 + i * 16) * MS, WheelPhase::Changed, (0.0, 4.0), WheelTo::Compositor);
        let target = (16 + i * 16) * MS;
        l.drawn(draw(1, None, target, Outcome::Presented, None), &mut sink(&mut out));
        // The third frame shows a vblank late.
        let late = if i == 2 { 16 * MS } else { 0 };
        l.shown(target + late, &mut sink(&mut out));
    }
    l.wheel(70 * MS, WheelPhase::Cancelled, (0.0, 0.0), WheelTo::Compositor);
    assert_eq!(l.take_gesture(), None, "its last wheel is not shown yet");
    l.drawn(draw(1, None, 80 * MS, Outcome::Presented, None), &mut sink(&mut out));
    l.shown(80 * MS, &mut sink(&mut out));
    let g: Gesture = l.take_gesture().unwrap_or_default();
    assert_eq!(g.first_input_seq, first);
    assert_eq!(g.inputs, 6);
    assert_eq!(g.frames, 5);
    assert_eq!(g.missed, 1);
    assert!((g.distance - 19.0).abs() < 1e-3, "{}", g.distance);
    assert_eq!(
        g.latency_p95_us, 30_000,
        "the late frame's 30 ms: its bucket's end, capped at the worst"
    );
    assert_eq!(l.take_gesture(), None, "told once");
}

/// Unphased ticks persist across idle until their latch deadline.
#[test]
fn an_unphased_gesture_ends_when_the_latch_expires() {
    let mut l = Ledger::recording();
    let mut out = Vec::new();
    l.wheel(MS, WheelPhase::None, (0.0, 1.0), WheelTo::Compositor);
    l.wheel(2 * MS, WheelPhase::None, (0.0, 1.0), WheelTo::Compositor);
    l.drawn(draw(1, None, 16 * MS, Outcome::Presented, None), &mut sink(&mut out));
    l.idle(&|_, t| t, &mut sink(&mut out));
    assert!(l.take_gesture().is_none());
    assert!(!l.test_latch.expire(502 * MS), "500 ms is inclusive");
    assert!(l.test_latch.expire(502 * MS + 1));
    assert!(
        out.is_empty(),
        "last shown gesture present waits for the latch deadline"
    );
    l.close_gesture();
    let mut delivered = None;
    l.emit(&mut |d| delivered = d.gesture);
    let g = l.take_gesture().unwrap_or_default();
    assert_eq!(delivered, Some(g));
    assert_eq!((g.inputs, g.frames), (2, 1));
}

#[test]
fn a_failed_draw_leaves_the_last_shown_gesture_present_held() {
    let mut ledger = Ledger::recording();
    ledger.wheel(MS, WheelPhase::None, (0.0, 1.0), WheelTo::Compositor);
    let mut out = Vec::new();
    let mut collect = |d: &Delivery<'_>| out.push((d.record.present_seq, d.gesture));
    ledger.drawn(draw(1, None, 16 * MS, Outcome::Same, None), &mut collect);
    ledger.drawn(draw(1, None, 32 * MS, Outcome::Failed, None), &mut collect);
    ledger.close_gesture();
    ledger.emit(&mut collect);
    let done = ledger.take_gesture().unwrap();
    assert_eq!(out, [(1, Some(done)), (2, None)]);
}

#[test]
fn failed_draw_pressure_preserves_the_held_gesture_and_counts_drops() {
    let mut ledger = Ledger::recording();
    use crate::compositor::thread::ToRender;
    use std::sync::{Arc, mpsc::channel};
    let (tx, rx) = channel();
    let tx = Arc::new(tx);
    super::serve(Arc::downgrade(&tx));
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let ToRender::Presents(mut sender) = rx.try_recv().unwrap() else {
        panic!("expected present sink");
    };
    let mut send = |d: &Delivery<'_>| sender.send(d);
    ledger.wheel(MS, WheelPhase::None, (0.0, 1.0), WheelTo::Compositor);
    ledger.drawn(draw(1, None, 16 * MS, Outcome::Same, None), &mut send);
    for _ in 0..PENDING + 2 {
        ledger.drawn(draw(1, None, 32 * MS, Outcome::Failed, None), &mut send);
        assert!(ledger.len <= PENDING);
    }
    assert_eq!(feed.presents_dropped(), 3);
    assert_eq!(feed.presents(|_, _| {}), 0);
    assert!(ledger.test_latch.expire(501 * MS + 1));
    ledger.close_gesture();
    ledger.emit(&mut send);
    let done = ledger.take_gesture().unwrap();
    let mut seq = 0;
    assert_eq!(
        feed.presents(|bytes, shows| {
            seq += 1;
            assert_eq!(PresentRecord::decode(bytes).unwrap().present_seq, seq);
            assert_eq!(shows.gesture, (seq == 1).then_some(done));
        }),
        PENDING
    );
    assert_eq!(feed.presents_dropped(), 3);
}

#[test]
fn field_detect_r2_close_reports_a_gesture_without_pending_draws() {
    let mut l = Ledger::recording();
    use crate::compositor::thread::ToRender;
    use std::sync::{Arc, mpsc::channel};
    let (tx, rx) = channel();
    let tx = Arc::new(tx);
    super::serve(Arc::downgrade(&tx));
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let ToRender::Presents(mut sender) = rx.try_recv().unwrap() else {
        panic!("expected present sink")
    };
    let first = l.wheel(MS, WheelPhase::None, (0., 1.), WheelTo::Ui);
    if let Some(g) = l.finish(&mut |d| sender.send(d)) {
        sender.final_gesture(g);
    }
    let mut gestures = Vec::new();
    feed.gestures(|g| gestures.push(*g));
    feed.gestures(|_| panic!("duplicate gesture"));
    assert_eq!(feed.presents(|_, _| {}), 0);
    let observed = l.take_gesture().unwrap();
    assert_eq!(observed.first_input_seq, first);
    assert_eq!(gestures, [observed]);
}

/// What one draw should hand on, worked out by the referee alone.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Want {
    commit: u64,
    inputs: u32,
    present_seq: u32,
    shown_ns: u64,
    input_to_shown_us: u32,
    gpu_ns: u32,
    estimated: bool,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    /// Handed on to the UI: the grant it is the UI's input to.
    Ui(u64),
    /// Applied by the compositor before the draw numbered so.
    Wheel(usize),
}

#[derive(Clone, Copy, Debug)]
struct Taken {
    seq: u32,
    at: u64,
    kind: Kind,
    /// The draw that showed it first, once one did.
    shown_by: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
struct Drew {
    d: Draw,
    /// The acquire or idle that showed it: (time, estimated).
    shown: Option<(u64, bool)>,
    gpu: Option<u64>,
}

/// One seeded run: random inputs, wheels, grants, commits (superseding
/// some), draws (some failing), acquires, GPU times (some never coming)
/// and idles, through the ledger; then the referee's records, worked out
/// from the run's own log, against what the ledger handed on.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "at most 119 generated steps, each advancing by at most 6,001,000 ns"
)]
fn run(seed: u64, broken: bool, infer_first_count: bool) -> Result<(), String> {
    let mut rng = crate::testing::Rng::new(seed);
    let mut l = Ledger {
        broken,
        ..Ledger::recording()
    };
    let (mut sender, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    let mut send = |d: &Delivery<'_>| sender.send(d);
    let mut now = 1_000_000u64;
    let mut taken: Vec<Taken> = Vec::new();
    let mut seq = 0u32;
    let mut drew: Vec<Drew> = Vec::new();
    let (mut grants, mut answered, mut commit, mut tag) = (0u64, 0u64, 0u64, 0u64);
    let mut gpu_out: Vec<(usize, u64)> = Vec::new();
    let steps = 40 + rng.index(80);
    for _ in 0..steps {
        now = now.saturating_add(1_000 + rng.below(6 * MS));
        let roll = rng.below(100);
        // Keep shown-by and GPU times coming, so no record is forced out.
        let unshown = drew
            .iter()
            .filter(|d| d.shown.is_none() && d.d.outcome == Outcome::Presented)
            .count();
        let shown_due = drew
            .iter()
            .rev()
            .skip(PENDING - 2)
            .any(|d| d.shown.is_none() && d.d.outcome == Outcome::Presented);
        if shown_due || unshown >= 3 || (roll < 15 && unshown > 0) {
            l.shown(now, &mut send);
            for d in drew
                .iter_mut()
                .filter(|d| d.shown.is_none() && d.d.outcome == Outcome::Presented)
            {
                d.shown = Some((now.max(d.d.submitted_ns), false));
            }
            continue;
        }
        let gpu_due = gpu_out.first().is_some_and(|(j, _)| drew.len() - j >= PENDING - 1);
        if gpu_due || gpu_out.len() >= 3 || (roll < 25 && !gpu_out.is_empty()) {
            // The oldest comes back, or is skipped and the next comes.
            let skip = gpu_out.len() > 1 && rng.chance(0.3);
            let (i, t) = gpu_out[usize::from(skip)];
            let ns = 100_000 + rng.below(4 * MS);
            l.gpu(t, ns, &mut send);
            for (j, tj) in gpu_out.drain(..=usize::from(skip)) {
                if tj != t {
                    l.gpu(tj, 0, &mut send);
                }
                drew[j].gpu = Some(if j == i && tj == t { ns } else { 0 });
            }
            continue;
        }
        match roll {
            25..=49 => {
                seq += 1;
                if l.input(now, crate::observe::InputKind::Other) != seq {
                    return Err(format!("seed {seed}: expected UI input {seq}"));
                }
                taken.push(Taken {
                    seq,
                    at: now,
                    kind: Kind::Ui(grants + 1),
                    shown_by: None,
                });
            }
            50..=59 => {
                let to = match rng.below(10) {
                    0..=2 => WheelTo::Ui,
                    3 => WheelTo::Nowhere,
                    _ => WheelTo::Compositor,
                };
                seq += 1;
                if l.wheel(now, WheelPhase::Changed, (0.0, 1.0), to) != seq {
                    return Err(format!("seed {seed}: expected wheel {seq}"));
                }
                let kind = match to {
                    WheelTo::Ui => Some(Kind::Ui(grants + 1)),
                    WheelTo::Compositor => Some(Kind::Wheel(drew.len())),
                    // Moved nothing: no present shows it, and it is no
                    // input one owes.
                    WheelTo::Nowhere => None,
                };
                if let Some(kind) = kind {
                    taken.push(Taken {
                        seq,
                        at: now,
                        kind,
                        shown_by: None,
                    });
                }
            }
            60..=72 => {
                grants += 1;
                l.granted(grants);
            }
            _ => {
                // A commit answering a grant not answered yet, perhaps
                // superseding some; or a compositor-only draw.
                let answers = (grants > answered && rng.chance(0.6)).then(|| {
                    answered += 1 + rng.below(grants - answered);
                    commit += 1;
                    answered
                });
                let outcome = match rng.below(10) {
                    0 => Outcome::Failed,
                    1 | 2 => Outcome::Same,
                    _ => Outcome::Presented,
                };
                let gpu_tag = rng.chance(0.7).then(|| {
                    tag += 1;
                    tag
                });
                let d = Draw {
                    drawn: Some(crate::profile::DrawnCounts {
                        encoded: now,
                        uploaded_bytes: now % 1_024,
                        atlas_bytes: now % 256,
                        damage_px: now % 4_096,
                        damage_rects: now % 16,
                        layers: now % 8,
                        layers_kept: now % 4,
                        window_px: 4_096,
                    }),
                    composed: answers.is_some() || !now.is_multiple_of(5),
                    commit,
                    answers,
                    without_ui: answers.is_none(),
                    renewed: now.is_multiple_of(7),
                    vblank_ns: now,
                    target_ns: now + 16 * MS,
                    drawing_ns: now + MS,
                    submitted_ns: now + 2 * MS,
                    interval_ns: 16 * MS,
                    outcome,
                    gpu_tag,
                    presented_tag: None,
                };
                l.drawn(d, &mut send);
                if let Some(t) = gpu_tag {
                    gpu_out.push((drew.len(), t));
                }
                drew.push(Drew {
                    d,
                    shown: (outcome == Outcome::Same).then_some((d.target_ns, false)),
                    gpu: gpu_tag.is_none().then_some(0),
                });
            }
        }
    }
    // The thread goes idle; no GPU time comes for what is out.
    let predict = |submitted: u64, target: u64| target.max(submitted);
    l.idle(&predict, &mut send);
    for d in drew
        .iter_mut()
        .filter(|d| d.shown.is_none() && d.d.outcome == Outcome::Presented)
    {
        d.shown = Some((predict(d.d.submitted_ns, d.d.target_ns), true));
    }
    l.finish(&mut send);
    for (j, _) in gpu_out.drain(..) {
        drew[j].gpu = Some(0);
    }
    if l.forced() != 0 {
        return Err(format!("seed {seed}: {} records forced out", l.forced()));
    }
    // The referee: which draw shows each input first, by its own rule.
    let mut applied = 0;
    let mut latest_composed = None;
    for (j, d) in drew.iter().enumerate() {
        if d.d.composed {
            latest_composed = Some(j);
        }
        applied = applied.max(d.d.answers.unwrap_or(0));
        if d.d.outcome == Outcome::Failed {
            continue;
        }
        for t in taken.iter_mut().filter(|t| t.shown_by.is_none()) {
            let eligible = match t.kind {
                Kind::Wheel(before) => latest_composed.is_some_and(|last| before <= last),
                Kind::Ui(g) => g <= applied,
            };
            if eligible {
                t.shown_by = Some(j);
            }
        }
    }
    let want: Vec<Want> = drew
        .iter()
        .enumerate()
        .map(|(j, d)| {
            let mine: Vec<&Taken> = taken.iter().filter(|t| t.shown_by == Some(j)).collect();
            let (shown_ns, estimated) = d.shown.unwrap_or((0, false));
            let oldest = mine.iter().map(|t| t.at).min();
            Want {
                commit: d.d.commit,
                inputs: u32::try_from(mine.len()).unwrap_or(u32::MAX),
                present_seq: u32::try_from(j + 1).unwrap(),
                shown_ns,
                input_to_shown_us: oldest.map_or(0, |o| u32::try_from(shown_ns.saturating_sub(o) / 1_000).unwrap_or(0)),
                gpu_ns: u32::try_from(d.gpu.unwrap_or(0)).unwrap_or(u32::MAX),
                estimated,
            }
        })
        .collect();
    let mut out = Vec::new();
    let mut groups = Vec::new();
    let mut counts = Vec::new();
    feed.drain(&mut |bytes, shows| {
        let members = shows.members;
        out.push(PresentRecord::decode(bytes).unwrap());
        groups.push(pairs(members));
        counts.push(shows.drawn.map(|d| {
            [
                d.encoded,
                d.uploaded_bytes,
                d.atlas_bytes,
                d.damage_px,
                d.damage_rects,
                d.layers,
                d.layers_kept,
            ]
        }));
    });
    let got: Vec<Want> = out
        .iter()
        .map(|r| Want {
            commit: r.commit,
            inputs: u32::from(r.inputs),
            present_seq: r.present_seq,
            shown_ns: r.shown_ns,
            input_to_shown_us: r.input_to_shown_us,
            gpu_ns: r.gpu_ns,
            estimated: r.flags & PresentRecord::ESTIMATED != 0,
        })
        .collect();
    if got.len() != want.len() {
        return Err(format!("seed {seed}: {} records for {} draws", got.len(), want.len()));
    }
    for (j, (g, w)) in got.iter().zip(&want).enumerate() {
        if g != w {
            return Err(format!("seed {seed}: draw {j}: got {g:?}, want {w:?}"));
        }
        let draw = drew[j].d;
        // Work back to the commit's first attempt. Only its first showing
        // present can consume the exact attempts in that interval.
        let attempts = &drew[..=j];
        let start = attempts.iter().rposition(|a| a.d.answers.is_some());
        let expected_counts = start.and_then(|start| {
            let batch = &attempts[start..];
            (draw.outcome != Outcome::Failed && batch[..batch.len() - 1].iter().all(|a| a.d.outcome == Outcome::Failed))
                .then(|| {
                    let mut sum = [0; 7];
                    for attempt in batch.iter().filter(|a| a.d.composed) {
                        let n = attempt.d.vblank_ns;
                        for (total, work) in
                            sum.iter_mut()
                                .zip([n, n % 1_024, n % 256, n % 4_096, n % 16, n % 8, n % 4])
                        {
                            *total += work;
                        }
                    }
                    sum
                })
        });
        if counts[j] != expected_counts {
            return Err(format!(
                "seed {seed}: draw {j}: counts {:?}, expected {expected_counts:?}",
                counts[j]
            ));
        }
        let mut members = groups[j].clone();
        members.sort_unstable();
        if infer_first_count && let Some(&(first, _)) = members.first() {
            // Deliberately reconstruct the old contiguous range, keeping the timestamps.
            for (i, (seq, _)) in members.iter_mut().enumerate() {
                *seq = first + u32::try_from(i).unwrap();
            }
        }
        let expected: Vec<_> = taken
            .iter()
            .filter(|t| t.shown_by == Some(j))
            .map(|t| (t.seq, t.at))
            .collect();
        if members != expected {
            return Err(format!(
                "seed {seed}: draw {j}: got members {members:?}, expected {expected:?}"
            ));
        }
    }
    // Conservation: every input shown by at most one present, and every
    // input shown unless its grant was never answered.
    let shown: u32 = got.iter().map(|g| g.inputs).sum();
    let owed = taken.iter().filter(|t| t.shown_by.is_none()).count();
    if usize::try_from(shown).unwrap_or(0) + owed != taken.len() {
        return Err(format!(
            "seed {seed}: {shown} shown + {owed} owed != {} taken",
            taken.len()
        ));
    }
    Ok(())
}

/// The UI can answer a grant while diverted events still wait for its latch.
/// The oracle assigns each event by the UI turn that actually handled it.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "at most eight inputs within nine milliseconds"
)]
fn generated_recovery(seed: u64) {
    let mut rng = crate::testing::Rng::new(seed);
    let mut l = Ledger::recording();
    let (mut sender, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    let mut send = |d: &Delivery<'_>| sender.send(d);
    let n = 2 + rng.index(7);
    let cut = 1 + rng.index(n - 1);
    let mut held = Vec::new();
    for i in 0..n {
        let expected = u32::try_from(i + 1).unwrap();
        assert_eq!(l.ids.next(), expected);
        held.push(member(expected, (u64::from(expected) * MS) + rng.below(MS)));
    }
    // Zero released at the first commit. A prefix is handled only after
    // that commit, but before its draw. The suffix waits another turn.
    l.granted(1);
    l.recovery_commit();
    for &input in &held[..cut] {
        l.handled_recovery(input);
    }
    l.drawn(draw(1, Some(1), 16 * MS, Outcome::Same, None), &mut send);
    l.granted(2);
    l.recovery_commit();
    for &input in &held[cut..] {
        l.handled_recovery(input);
    }
    let failed = rng.chance(0.5);
    let outcome = if failed { Outcome::Failed } else { Outcome::Same };
    l.drawn(draw(2, Some(2), 32 * MS, outcome, None), &mut send);
    l.drawn(draw(2, None, 48 * MS, Outcome::Same, None), &mut send);
    l.granted(3);
    l.recovery_commit();
    l.drawn(draw(3, Some(3), 64 * MS, Outcome::Same, None), &mut send);

    let mut expected = [vec![], vec![], vec![], held[cut..].to_vec()];
    expected[1 + usize::from(failed)] = held[..cut].to_vec();
    let mut actual = Vec::new();
    feed.drain(&mut |b, shows| {
        let members = shows.members;
        let r = PresentRecord::decode(b).unwrap();
        assert_eq!(usize::try_from(r.present_seq).unwrap(), actual.len() + 1);
        actual.push(members.to_vec());
    });
    assert_eq!(actual, expected, "recovery seed {seed}");
    assert_eq!(feed.dropped(), 0);
}

/// Ended and a variable number of idle turns precede platform momentum.
/// No input reached a scroll target, so the observer can finish immediately
/// at the terminal phase. No intermediate idle may publish a gesture.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "at most twelve phases, spaced by less than 110 ms"
)]
fn generated_momentum(seed: u64) {
    let mut rng = crate::testing::Rng::new(seed);
    let mut l = Ledger::recording();
    let mut at = MS;
    let mut inputs = 0;
    let mut phases = vec![WheelPhase::Began];
    phases.extend(std::iter::repeat_n(WheelPhase::Changed, rng.index(5)));
    phases.extend([WheelPhase::Ended, WheelPhase::MomentumBegan]);
    phases.extend(std::iter::repeat_n(WheelPhase::Momentum, rng.index(5)));
    phases.push(WheelPhase::MomentumEnded);
    for phase in phases {
        at += (20 + rng.below(90)) * MS;
        l.wheel(at, phase, (0., 0.), WheelTo::Nowhere);
        inputs += 1;
        for _ in 0..=rng.index(4) {
            l.idle(&|_, target| target, &mut |_| {});
        }
        if phase != WheelPhase::MomentumEnded {
            assert!(l.take_gesture().is_none(), "early gesture at {phase:?}, seed {seed}");
        }
    }
    assert_eq!(l.take_gesture().unwrap().inputs, inputs);
    assert!(l.take_gesture().is_none());
}

#[test]
fn seeded_recovery_members_belong_to_the_handling_turn() {
    crate::testing::run_seeded(256, &[], generated_recovery);
}

#[test]
fn seeded_momentum_after_idle_stays_in_the_open_gesture() {
    crate::testing::run_seeded(256, &[], generated_momentum);
}

#[test]
fn seeded_gesture_keeps_the_first_moved_scroller_until_close() {
    use crate::IntoElement;
    let mut scene = crate::Scenario::measuring(|| crate::div().child(crate::div()).into_element(), 40, 40, 1.).unwrap();
    scene.settle().unwrap();
    let slots = [scene.last().address(0).unwrap(), scene.last().address(1).unwrap()];
    crate::testing::run_seeded(64, &[], |seed| {
        let mut rng = crate::testing::Rng::new(seed);
        let mut ledger = Ledger::recording();
        let mut expected = None;
        let mut fallback = None;
        for at in 1..=8 {
            let slot = slots.get(rng.index(3)).copied();
            let route = if rng.index(3) == 0 {
                WheelTo::Nowhere
            } else {
                WheelTo::Compositor
            };
            let delta = if rng.index(2) == 0 { (0., 0.) } else { (0., 1.) };
            fallback = slot.or(fallback);
            let moved = delta != (0., 0.) && rng.index(2) == 0;
            if route == WheelTo::Compositor && moved {
                expected.get_or_insert(slot);
            }
            ledger.wheel_observed(
                at,
                super::Boundary {
                    moved,
                    began: 1,
                    open: true,
                    scroller: slot,
                    site: slot.map_or(0, |slot| u32::try_from(slot.index()).unwrap() + 2),
                },
                delta,
                route,
            );
        }
        ledger.finish(&mut |_| {});
        let gesture = ledger.take_gesture().unwrap();
        let expected = expected.unwrap_or(fallback);
        assert_eq!(gesture.scroller, expected);
        assert_eq!(
            gesture.scroller_site,
            expected.map_or(0, |slot| u32::try_from(slot.index()).unwrap() + 2)
        );
    });
}

/// The dispatch area's present generator (ADR-0051 §4.3): every input is
/// shown by exactly one present, with the shown-by, input-to-shown and GPU
/// time the referee works out on its own.
#[test]
fn seeded_every_input_is_shown_by_exactly_one_present() {
    crate::testing::run_seeded(256, &[], |seed| {
        if let Err(e) = run(seed, false, false) {
            panic!("{e}");
        }
    });
}

/// The referee catches the broken variant: resolving only the grant a
/// commit answers (by position) leaves a superseded commit's inputs unshown.
#[test]
fn the_referee_catches_inputs_left_by_a_superseded_commit() {
    let caught = (0..256u64).filter(|seed| run(*seed, true, false).is_err()).count();
    eprintln!("broken grant rule caught by {caught}/256 seeds");
    assert!(caught > 0, "no seed of 256 caught the broken token rule");
}

/// Issue 867: decode exact input IDs from each emitted record and compare
/// them with the independent referee's assignments across mixed routes.
#[test]
fn seeded_exact_input_membership_from_the_wire() {
    // The original failing seed must pass on the Feed and fail under first/count.
    run(1, false, false).unwrap();
    assert!(run(1, false, true).unwrap_err().contains("draw 2: got members"));
    let caught = (0..256u64).filter(|&seed| run(seed, false, true).is_err()).count();
    eprintln!("first/count mutation caught by {caught}/256 seeds");
}

#[test]
fn interleaved_ui_and_compositor_inputs_keep_their_own_present() {
    let mut ledger = Ledger::recording();
    let (mut sender, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    assert_eq!(ledger.input(10, crate::observe::InputKind::Other), 1);
    assert_eq!(ledger.wheel(20, WheelPhase::Changed, (0., 1.), WheelTo::Compositor), 2);
    assert_eq!(ledger.input(30, crate::observe::InputKind::Other), 3);
    ledger.granted(1);
    for answer in [None, Some(1), Some(1)] {
        ledger.drawn(draw(1, answer, MS, Outcome::Same, None), &mut |d| sender.send(d));
    }
    ledger.finish(&mut |d| sender.send(d));
    let mut seen = Vec::new();
    feed.drain(&mut |header, shows| {
        let members = shows.members;
        seen.push((PresentRecord::decode(header).unwrap().present_seq, pairs(members)));
    });
    assert_eq!(seen, [(1, vec![(2, 20)]), (2, vec![(1, 10), (3, 30)]), (3, vec![])]);
}

#[test]
fn partial_answers_after_a_burst_of_grants_keep_every_boundary() {
    let mut ledger = Ledger::recording();
    for token in 1..=16 {
        ledger.input(token, crate::observe::InputKind::Other);
        ledger.granted(token);
    }
    for token in 1..=16 {
        ledger.drawn(draw(token, Some(token), MS, Outcome::Same, None), &mut |d| {
            assert_eq!(d.members.unwrap(), &[member(u32::try_from(token).unwrap(), token)]);
        });
    }
}

#[test]
fn membership_pressure_drops_whole_presents_and_recovers() {
    let mut ledger = Ledger::recording();
    let (mut sender, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    let mut send = |d: &Delivery<'_>| sender.send(d);
    let cap = u64::try_from(super::members::CAPACITY).unwrap();
    // One oversized UI group, followed by one that fits the entire member channel.
    for at in 0..=cap {
        ledger.input(at, crate::observe::InputKind::Other);
    }
    ledger.granted(1);
    ledger.drawn(draw(1, Some(1), MS, Outcome::Same, None), &mut send);
    for at in 0..cap {
        ledger.input(at, crate::observe::InputKind::Other);
    }
    ledger.granted(2);
    ledger.drawn(draw(2, Some(2), MS, Outcome::Same, None), &mut send);
    ledger.input(12, crate::observe::InputKind::Other);
    ledger.granted(3);
    ledger.drawn(draw(3, Some(3), MS, Outcome::Same, None), &mut send);
    assert_eq!(feed.dropped(), 2);
    assert_eq!(
        feed.drain(&mut |bytes, shows| {
            let members = shows.members;
            assert_eq!(PresentRecord::decode(bytes).unwrap().present_seq, 2);
            assert_eq!(members.len(), super::members::CAPACITY);
            for (i, m) in members.iter().enumerate() {
                let (seq, arrival) = (m.input_seq, m.arrival_ns);
                assert_eq!(arrival, u64::try_from(i).unwrap());
                assert_eq!(u64::from(seq), cap.saturating_add(2).saturating_add(arrival));
            }
        }),
        1
    );
    let seq = ledger.input(42, crate::observe::InputKind::Other);
    ledger.granted(4);
    ledger.drawn(draw(4, Some(4), MS, Outcome::Same, None), &mut send);
    assert_eq!(
        feed.drain(&mut |_, shows| assert_eq!(shows.members, &[member(seq, 42)])),
        1
    );
}

#[test]
fn exhausted_window_ids_never_reappear_in_the_feed() {
    let mut ledger = Ledger {
        ids: std::sync::Arc::new(super::InputIds(std::sync::atomic::AtomicU32::new(u32::MAX - 1))),
        ..Default::default()
    };
    let (mut sender, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    let mut send = |d: &Delivery<'_>| sender.send(d);
    for token in 1..=2 {
        ledger.input(token, crate::observe::InputKind::Other);
        ledger.granted(token);
        ledger.drawn(draw(token, Some(token), MS, Outcome::Same, None), &mut send);
    }
    ledger.present_seq = u32::MAX - 1;
    for _ in 0..2 {
        ledger.drawn(draw(2, None, MS, Outcome::Same, None), &mut send);
    }
    let mut seen = Vec::new();
    feed.drain(&mut |bytes, shows| {
        let members = shows.members;
        seen.push((PresentRecord::decode(bytes).unwrap().present_seq, pairs(members)));
    });
    assert_eq!(seen, [(1, vec![(u32::MAX, 1)]), (u32::MAX, vec![])]);
    assert_eq!(feed.dropped(), 2);
}

#[test]
fn mixed_route_bursts_allocate_nothing_on_the_render_thread() {
    let mut ledger = Ledger::recording();
    let (mut sender, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    let (_, allocations) = crate::heap::allocations(|| {
        for token in 1..=128 {
            for at in 0..16 {
                ledger.input(at, crate::observe::InputKind::Other);
                ledger.wheel(at, WheelPhase::Changed, (0., 1.), WheelTo::Compositor);
            }
            ledger.granted(token);
            for answer in [None, Some(token)] {
                ledger.drawn(draw(token, answer, MS, Outcome::Same, None), &mut |d| sender.send(d));
            }
        }
    });
    ledger.finish(&mut |d| sender.send(d));
    assert_eq!(allocations, 0);
    assert_eq!(feed.dropped(), 0);
    assert_eq!(feed.drain(&mut |_, shows| assert_eq!(shows.members.len(), 16)), 256);
}

#[test]
fn a_failed_draw_carries_exhausted_grants_without_poisoning_later_presents() {
    let mut ledger = Ledger::recording();
    let (mut sender, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    let mut send = |d: &Delivery<'_>| sender.send(d);
    let cap = u64::try_from(super::members::CAPACITY).unwrap();
    let first_lost = cap.saturating_add(1);
    let last_lost = cap.saturating_add(2);
    for token in 1..=last_lost {
        ledger.input(token, crate::observe::InputKind::Other);
        ledger.granted(token);
    }
    ledger.drawn(draw(1, Some(cap), MS, Outcome::Same, None), &mut send);
    ledger.drawn(draw(2, Some(first_lost), MS, Outcome::Failed, None), &mut send);
    ledger.drawn(draw(3, None, MS, Outcome::Same, None), &mut send);
    ledger.drawn(draw(4, Some(last_lost), MS, Outcome::Same, None), &mut send);
    ledger.drawn(draw(5, None, MS, Outcome::Same, None), &mut send);
    let mut received = Vec::new();
    feed.drain(&mut |bytes, shows| {
        let members = shows.members;
        received.push((PresentRecord::decode(bytes).unwrap().present_seq, members.len()));
    });
    assert_eq!(received, [(1, super::members::CAPACITY), (2, 0), (5, 0)]);
    assert_eq!(feed.dropped(), 2);
}

#[test]
fn a_resize_fallback_only_shows_inputs_already_in_its_canvas() {
    let mut ledger = Ledger::recording();
    let (mut sender, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    let mut send = |d: &Delivery<'_>| sender.send(d);
    ledger.input(10, crate::observe::InputKind::Other);
    ledger.granted(1);
    ledger.drawn(draw(1, Some(1), MS, Outcome::Failed, None), &mut send);
    ledger.wheel(20, WheelPhase::Changed, (0., 1.), WheelTo::Compositor);
    ledger.drawn(
        Draw {
            composed: false,
            ..draw(1, None, 2 * MS, Outcome::Presented, None)
        },
        &mut send,
    );
    ledger.shown(3 * MS, &mut send);
    ledger.drawn(draw(1, None, 4 * MS, Outcome::Same, None), &mut send);
    ledger.finish(&mut send);
    let mut groups = Vec::new();
    feed.drain(&mut |_, shows| groups.push(pairs(shows.members)));
    assert_eq!(groups, [vec![], vec![(1, 10)], vec![(2, 20)]]);
}

#[test]
fn unresolved_gpu_sets_are_lost_instead_of_timed_zero() {
    let mut l = Ledger::recording();
    let (mut tx, mut feed) = super::present_channel(std::sync::Arc::new(|_| {}));
    let mut send = |d: &Delivery<'_>| tx.send(d);
    for i in 1..=12 {
        l.drawn(draw(i, None, i * MS, Outcome::Same, Some(i)), &mut send);
    }
    l.gpu_gone(&mut send);
    l.drawn(draw(13, None, 13 * MS, Outcome::Same, None), &mut send);
    l.drawn(draw(14, None, 14 * MS, Outcome::Same, Some(14)), &mut send);
    l.gpu(14, 0, &mut send);
    let mut out = Vec::new();
    feed.drain(&mut |b, _| out.push(PresentRecord::decode(b).unwrap()));
    assert_eq!(feed.gpu_times_lost(), 12);
    assert_eq!(feed.dropped(), 0);
    assert_eq!(out.len(), 14);
    let (timed, lost) = (PresentRecord::GPU_TIMED, PresentRecord::GPU_LOST);
    assert!(out[..12].iter().all(|r| r.flags & lost != 0 && r.flags & timed == 0));
    assert_eq!(out[12].flags & (timed | lost), 0);
    assert_eq!(out[13].flags & (timed | lost), timed);

    // A single GPU submission followed by a burst of no-damage draws:
    // only its own record loses timing when the eighth later draw evicts it.
    let mut emit = |d: &Delivery<'_>| tx.send(d);
    l.drawn(draw(15, None, 15 * MS, Outcome::Same, Some(15)), &mut emit);
    for i in 16..=25 {
        l.drawn(draw(i, None, i * MS, Outcome::Same, None), &mut emit);
    }
    l.gpu(15, 999, &mut emit);
    let mut states = Vec::new();
    feed.drain(&mut |b, _| states.push(PresentRecord::decode(b).unwrap().flags & (timed | lost)));
    assert_eq!(states, [lost, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(feed.gpu_times_lost(), 13);
}

#[cfg(debug_assertions)]
#[test]
fn a_detached_ledger_only_reserves_small_bookkeeping() {
    let (_, bytes) = crate::heap::allocated_bytes(Ledger::default);
    eprintln!("detached ledger allocated {bytes} bytes");
    assert!(bytes < 8192, "detached ledger allocated {bytes} bytes");
}
