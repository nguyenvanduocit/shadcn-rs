//! FIELD-TYPES tests: the failure classes of docs/failure-classes.md these
//! types touch (named `class<N>_…`), the new class of ADR-0051 §11.3 (work
//! charged where it was paid), and a unit test for every rule.

use std::panic::{AssertUnwindSafe, Location, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};

use super::detect::{self, Context, DETECTORS, Detector, History};
use super::fold::{Cost, Encoded, Profile, Stack, decode_profile};
use super::record::{
    BLOCK_BYTES, BLOCK_ENTRIES, BLOCK_ENTRY_BYTES, BLOCK_HEADER_BYTES, BlockScratch, Count, DecodeError,
    FRAME_RECORD_BYTES, FrameRecord, Jank, PRESENT_RECORD_BYTES, PresentRecord, UiTime, decode_block, encode_block,
    top_entries,
};
use super::site::{MAX_SITES, Name, NameId, Names, Page, PageName, Pages, Site, Sites};
use super::span::{Faults, MAX_DEPTH, Profiler};
use super::tally::{Entry, TALLY_ENTRIES, Tally};
use super::*;

/// A fake clock: each read is 10 ns after the last.
macro_rules! ticking {
    () => {{
        static T: AtomicU64 = AtomicU64::new(0);
        fn tick() -> u64 {
            T.fetch_add(10, Ordering::Relaxed).wrapping_add(10)
        }
        tick as fn() -> u64
    }};
}

fn sites() -> (Sites, Site, Site, Site) {
    let mut s = Sites::new();
    let app = s.intern(Site::ROOT, "App");
    let a = s.intern(app, "A");
    let b = s.intern(app, "B");
    (s, app, a, b)
}

fn find(entries: &[Entry], key: Key) -> Option<Entry> {
    entries.iter().find(|e| e.key == key).copied()
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

// ---- failure classes -------------------------------------------------------

/// Class 1: a panic inside a timed op unwinds its guards; the stack is
/// empty after, both ops are counted once, and the parent's self time
/// excludes the panicking child's.
#[test]
fn class1_panic_in_timed_op_keeps_stack_and_tally() {
    let (_, _, a, b) = sites();
    let p = Profiler::with_clock(ticking!());
    let outer = Key::new(a, Cause::theme(), Phase::Build, Op::Body);
    let inner = Key::new(b, Cause::theme(), Phase::Build, Op::Binding);
    let r = catch_unwind(AssertUnwindSafe(|| {
        let _o = p.span(outer); // t=10
        let _i = p.span(inner); // t=20
        panic!("binding panicked");
        // unwinding: inner ends t=30, outer ends t=40
    }));
    assert!(r.is_err());
    assert_eq!(p.depth(), 0);
    let entries = p.entries().unwrap();
    let o = find(&entries, outer).unwrap();
    let i = find(&entries, inner).unwrap();
    assert_eq!((o.count, i.count), (1, 1));
    assert_eq!(i.self_ns, 10);
    assert_eq!(o.self_ns, 20, "the parent's self time excludes its child's");
    drop(entries);
    assert_eq!(p.faults(), Faults::default());
    // The next frame behaves as if nothing happened.
    p.reset();
    drop(p.span(outer));
    assert_eq!(p.entries().unwrap().len(), 1);
}

/// Class 2: a handler that writes and runs a binding inside its span nests;
/// the inner op charges its own key and the outer's self time excludes it.
#[test]
fn class2_reentrant_span_nests() {
    let (_, _, a, b) = sites();
    let mut names = Names::default();
    let signal = names.intern(Name::Label("count"));
    let p = Profiler::with_clock(ticking!());
    let handler = Key::new(a, Cause::input(InputKind::Pointer, 7), Phase::Input, Op::Handler);
    let binding = Key::new(b, Cause::signal(signal), Phase::Input, Op::Binding);
    {
        let _h = p.span(handler); // 10
        p.count(Key::new(a, Cause::signal(signal), Phase::Input, Op::LayoutAsk), 0, 1, 0);
        {
            let mut bind = p.span(binding); // 20
            bind.unchanged(true);
            assert_eq!(p.depth(), 2);
        } // 30
    } // 40
    let entries = p.entries().unwrap();
    let h = find(&entries, handler).unwrap();
    let w = find(&entries, binding).unwrap();
    assert_eq!((h.count, h.unchanged, h.self_ns, h.max_ns), (1, 0, 20, 20));
    assert_eq!((w.count, w.unchanged, w.self_ns, w.max_ns), (1, 1, 10, 10));
    // First-touch order is execution order: the handler, the ask, the binding.
    let order: Vec<Op> = entries.iter().map(|e| e.key.op).collect();
    assert_eq!(order, [Op::Handler, Op::LayoutAsk, Op::Binding]);
}

/// Class 3: site ids are never reused; a path interned again (a remount, a
/// disposed instance's successor) gets the same id, and new paths never take
/// an old id.
#[test]
fn class3_site_ids_stable_and_never_reused() {
    let (mut s, app, a, b) = sites();
    let row = s.intern(a, "Row");
    let before = s.len();
    assert_eq!(s.intern(Site::ROOT, "App"), app);
    assert_eq!(s.intern(app, "A"), a);
    assert_eq!(s.intern(a, "Row"), row);
    assert_eq!(s.len(), before, "a known path allocates no id");
    let cell = s.intern(row, "Cell");
    assert!(![Site::ROOT, Site::OTHER, app, a, b, row].contains(&cell));
    assert_eq!(s.path(cell), "App>A>Row>Cell");
    assert_eq!(s.parent(cell), Some(row));
    assert_eq!(s.parent(Site::ROOT), None);
    assert_eq!(s.name(row).map(|n| n.name()), Some("Row"));
    let delta: Vec<_> = s
        .since(before)
        .map(|(site, parent, name)| (site, parent, name.name()))
        .collect();
    assert_eq!(delta, vec![(cell, row, "Cell")]);
    // An unknown parent folds into <other>, counted.
    assert_eq!(s.intern(Site::from_raw(999_999), "X"), Site::OTHER);
    assert_eq!(s.folded(), 1);
    // Names and pages are as stable.
    let mut names = Names::default();
    let here = Location::caller();
    let n1 = names.intern(Name::At(here));
    let n2 = names.intern(Name::Label("x"));
    assert_eq!(names.intern(Name::At(here)), n1);
    assert_eq!(names.get(n2), Some(Name::Label("x")));
    assert_eq!(names.get(NameId::OTHER), None);
    assert_eq!(names.since(1).collect::<Vec<_>>(), vec![(n2, Name::Label("x"))]);
    let mut pages = Pages::default();
    let p1 = pages.intern(PageName::Site(a));
    let p2 = pages.intern(PageName::Named("Settings"));
    assert_ne!(p1, p2);
    assert_eq!(pages.intern(PageName::Site(a)), p1);
    assert_eq!(pages.get(p2), Some(PageName::Named("Settings")));
    assert_eq!(pages.get(Page::NONE), None);
}

/// Class 4: top-N ties are ordered by `(site, op)`, whatever the input order.
#[test]
fn class4_top_entries_ties_ordered_by_site_then_op() {
    let e = |site: u32, op: Op, ns: u64| {
        Entry::of(
            Key::new(Site::from_raw(site), Cause::theme(), Phase::Layout, op),
            0,
            1,
            0,
            ns,
            ns,
        )
    };
    let a = [
        e(9, Op::Shape, 5),
        e(3, Op::Shape, 5),
        e(3, Op::LayoutRun, 5),
        e(7, Op::Record, 50),
        e(1, Op::Body, 1),
    ];
    let mut b = a;
    b.reverse();
    let mut c = a;
    c.rotate_left(2);
    let pick = |xs: &[Entry]| {
        let mut out = [Entry::default(); 3];
        let n = top_entries(xs, &mut out);
        out.iter()
            .take(n)
            .map(|e| (e.key.site.raw(), e.key.op))
            .collect::<Vec<_>>()
    };
    let want = vec![(7, Op::Record), (3, Op::LayoutRun), (3, Op::Shape)];
    assert_eq!(pick(&a), want);
    assert_eq!(pick(&b), want);
    assert_eq!(pick(&c), want);
    // Top writes: most writes first, ties by name id, any input order.
    let w = [
        (NameId::from_raw(5), 3),
        (NameId::from_raw(2), 3),
        (NameId::from_raw(9), 70_000),
        (NameId::from_raw(1), 1),
    ];
    let mut r1 = FrameRecord::default();
    r1.set_top_writes(&w);
    let mut rev = w;
    rev.reverse();
    let mut r2 = FrameRecord::default();
    r2.set_top_writes(&rev);
    assert_eq!(r1.top_writes, r2.top_writes);
    let got: Vec<_> = r1.top_writes.iter().take(4).map(|t| (t.name.raw(), t.writes)).collect();
    assert_eq!(got, vec![(9, u16::MAX), (2, 3), (5, 3), (1, 1)]);
    assert_ne!(
        r1.flags & FrameRecord::SATURATED,
        0,
        "70,000 writes do not fit a u16: flagged"
    );
}

/// Class 13: 20,000 distinct paths keep the interner bounded; the paths past
/// the bound fold into `<parent>>…`, counted, and the fold absorbs its
/// descendants.
#[test]
fn class13_interner_bounded_at_20k_paths() {
    // `sites()` named 3: App, A, B.
    let (mut s, app, _, _) = sites();
    let mut last = Site::ROOT;
    for i in 0..20_000 {
        last = s.intern(app, leak(format!("C{i}")));
    }
    assert_eq!(
        s.len(),
        2 + MAX_SITES + 1,
        "root, <other>, the named sites and one fold site"
    );
    assert_eq!(s.path(last), "App>…");
    assert_eq!(s.folded(), 20_000 - (MAX_SITES as u64 - 3));
    assert_eq!(s.intern(last, "Deeper"), last, "a fold site absorbs its descendants");
    let mut names = Names::default();
    for i in 0..20_000 {
        names.intern(Name::Label(leak(format!("s{i}"))));
    }
    assert_eq!(names.len(), 16_384);
    assert_eq!(names.folded(), 20_000 - 16_384);
    assert_eq!(names.intern(Name::Label("new")), NameId::OTHER);
    let mut pages = Pages::default();
    for i in 0..5_000u32 {
        pages.intern(PageName::Site(Site::from_raw(i)));
    }
    assert_eq!(pages.intern(PageName::Named("late")), Page::OTHER);
    assert_eq!(pages.folded(), 5_000 - 4_096 + 1);
}

/// Class 13: a tally charged more distinct keys than it holds folds the rest,
/// in two levels, and every op stays counted exactly once.
#[test]
fn class13_tally_folds_conserve_every_op() {
    let mut t = Tally::new();
    let mut charged = 0u32;
    // 3,000 distinct sites, every why kind, phase and op: past both reserves.
    for i in 0..3_000u32 {
        let kind = CAUSE_KINDS[(i % 11) as usize];
        let why = match kind {
            CauseKind::Signal => Cause::signal(NameId::from_raw(i)),
            CauseKind::Input => Cause::input(InputKind::Key, i),
            _ => Cause::mount(Site::from_raw(i)),
        };
        let key = Key::new(
            Site::from_raw(i.wrapping_add(10)),
            why,
            PHASES[(i % 11) as usize],
            OPS[(i % 19) as usize],
        );
        t.charge(key, 0, 2, 1, Some(5));
        charged = charged.wrapping_add(2);
    }
    let entries = t.entries();
    assert!(entries.len() <= TALLY_ENTRIES);
    let sum: u32 = entries.iter().map(|e| e.count).sum();
    assert_eq!(sum, charged, "every op counted exactly once");
    let waste: u32 = entries.iter().map(|e| e.unchanged).sum();
    assert_eq!(waste, charged / 2);
    let folded: u32 = entries.iter().filter(|e| e.flags & FOLDED != 0).map(|e| e.count).sum();
    assert_eq!(t.folded(), folded);
    assert!(folded > 0);
    assert!(
        entries
            .iter()
            .filter(|e| e.flags & FOLDED != 0)
            .all(|e| e.key.site == Site::OTHER)
    );
    assert!(
        entries
            .iter()
            .any(|e| e.key.site == Site::OTHER && e.key.why == Cause::UNKNOWN),
        "level 2 used"
    );
    assert_eq!(
        entries.iter().filter(|e| e.flags & FOLDED == 0).count(),
        super::tally::regular_capacity()
    );
    // A reset clears what was touched; the next frame starts empty.
    let epoch = t.epoch();
    t.reset();
    assert!(t.entries().is_empty());
    assert_eq!(t.folded(), 0);
    assert_ne!(t.epoch(), epoch);
    t.charge(Key::default(), 0, 1, 0, None);
    assert_eq!(t.entries().len(), 1);
}

/// Class 13 and invariant 2: a steady frame of spans, counts, a reset and a
/// block encode allocates nothing.
#[test]
fn class13_steady_frame_allocates_nothing() {
    let (_, _, a, b) = sites();
    let p = Profiler::new();
    let mut scratch = BlockScratch::new();
    let mut block = [0u8; BLOCK_BYTES];
    let mut record = [0u8; FRAME_RECORD_BYTES];
    let frame = |p: &Profiler, scratch: &mut BlockScratch, block: &mut [u8], record: &mut [u8; FRAME_RECORD_BYTES]| {
        for i in 0..300u32 {
            let site = if i % 2 == 0 { a } else { b };
            let mut s = p.span(Key::new(site, Cause::scroll(a), Phase::Layout, Op::LayoutRun));
            s.unchanged(i % 3 == 0);
            p.count(
                Key::new(site, Cause::scroll(a), Phase::Layout, Op::LayoutAsk),
                RESIDENT,
                1,
                0,
            );
        }
        let n = {
            let entries = p.entries().unwrap();
            encode_block(&entries, scratch, block).unwrap()
        };
        let mut r = FrameRecord::default();
        r.add_count(Count::LayoutRan, 300);
        r.encode(record);
        p.reset();
        n
    };
    frame(&p, &mut scratch, &mut block, &mut record);
    let (n, allocs) = crate::heap::allocations(|| frame(&p, &mut scratch, &mut block, &mut record));
    assert_eq!(n, BLOCK_HEADER_BYTES + 4 * BLOCK_ENTRY_BYTES);
    assert_eq!(allocs, 0, "a steady frame allocates nothing");
}

/// Class 20: the detectors stay silent on ordinary frames: idle, a click
/// that writes and lays out, a compositor scroll that only moves, rows
/// entering a list, an animation, a frame late by the compositor.
#[test]
fn class20_detectors_silent_on_ordinary_frames() {
    let cx = Context {
        interval_ns: 16_666_667,
        window_px: 1280 * 800,
    };
    let mut h = History::default();
    let (_, _, a, b) = sites();
    for frame in 1..=40u64 {
        let mut r = FrameRecord {
            frame,
            t0_ns: frame * 16_666_667,
            ..FrameRecord::default()
        };
        let mut entries = Vec::new();
        match frame % 5 {
            0 => {} // idle: nothing ran
            1 => {
                r.cause_bits = CauseKind::Input.bit() | CauseKind::Signal.bit();
                r.inputs = 1;
                r.set_joined(12_000_000, 2_000_000, 1_000_000, 20_000);
                r.add_count(Count::BindingsRan, 40);
                r.add_count(Count::BindingsUnchanged, 10);
                r.add_count(Count::LayoutRan, 30);
                r.add_count(Count::ChunksRecorded, 12);
                r.add_count(Count::UploadedBytes, 300_000);
                r.add_count(Count::DamagePx, 200_000);
            }
            2 => {
                r.cause_bits = CauseKind::Scroll.bit() | CauseKind::Animation.bit();
                r.add_count(Count::ChunksMoved, 50);
                entries.push(Entry::of(
                    Key::new(b, Cause::scroll(a), Phase::Paint, Op::PropertyMove),
                    RESIDENT,
                    50,
                    0,
                    0,
                    0,
                ));
                entries.push(Entry::of(
                    Key::new(b, Cause::scroll(a), Phase::Build, Op::Setup),
                    ENTERING,
                    2,
                    0,
                    9,
                    5,
                ));
            }
            3 => {
                r.cause_bits = CauseKind::Animation.bit();
                r.add_count(Count::LayoutRan, 3);
                r.add_count(Count::ChunksRecorded, 1);
            }
            _ => {
                r.cause_bits = CauseKind::Timer.bit();
                r.set_missed(1, Jank::Compositor);
            }
        }
        let v = detect::evaluate(&h, &r, &entries, &cx);
        assert_eq!(v.fired, 0, "frame {frame} fired {:#b}", v.fired);
        h.push(&r, v.met);
    }
}

/// Class 24: repeated conditions are found by frame number and time, never
/// by position: old misses and non-consecutive scroll frames do not fire.
#[test]
fn class24_repeats_by_frame_and_time_not_position() {
    let mut h = History::default();
    let miss = |frame: u64, t0: u64| {
        let mut r = FrameRecord {
            frame,
            t0_ns: t0,
            cause_bits: CauseKind::Signal.bit(),
            ..FrameRecord::default()
        };
        r.set_missed(1, Jank::UiCpu);
        r
    };
    // Two misses 2 s ago and one now: not 3 within 1 s.
    for (f, t) in [(1, 0), (2, 100_000_000)] {
        let r = miss(f, t);
        h.push(&r, Detector::OverBudget.bit());
    }
    let now = miss(3, 2_100_000_000);
    assert!(!detect::over_budget(&h, &now, true));
    // Two within the second before: fires.
    let r = miss(4, 1_500_000_000);
    h.push(&r, Detector::OverBudget.bit());
    let r = miss(5, 1_900_000_000);
    h.push(&r, Detector::OverBudget.bit());
    assert!(detect::over_budget(&h, &now, true));
    // A later frame in the history does not count for an earlier one.
    let early = miss(6, 1_600_000_000);
    let mut h2 = History::default();
    h2.push(&miss(7, 1_700_000_000), Detector::OverBudget.bit());
    h2.push(&miss(8, 1_800_000_000), Detector::OverBudget.bit());
    assert!(!detect::over_budget(&h2, &early, true));
    // Scroll-row-work needs frames n-1 and n-2, not the last two pushed.
    let mut h3 = History::default();
    let bit = Detector::ScrollRowWork.bit();
    h3.push(
        &FrameRecord {
            frame: 10,
            ..FrameRecord::default()
        },
        bit,
    );
    h3.push(
        &FrameRecord {
            frame: 12,
            ..FrameRecord::default()
        },
        bit,
    );
    assert!(!detect::scroll_row_work(
        &h3,
        &FrameRecord {
            frame: 13,
            ..FrameRecord::default()
        }
    ));
    h3.push(
        &FrameRecord {
            frame: 11,
            ..FrameRecord::default()
        },
        bit,
    );
    assert!(detect::scroll_row_work(
        &h3,
        &FrameRecord {
            frame: 13,
            ..FrameRecord::default()
        }
    ));
}

/// Class 25: a forgiven wait (a lock, a queue) is not charged as work.
#[test]
fn class25_forgiven_wait_not_charged_as_work() {
    let mut r = FrameRecord {
        cause_bits: CauseKind::Signal.bit(),
        ..FrameRecord::default()
    };
    r.set_time(UiTime::Forgiven, 60_000_000);
    r.set_time(UiTime::Build, 5_000_000);
    r.set_time(UiTime::Shape, 3_000_000);
    r.set_time(UiTime::Layout, 4_000_000);
    assert_eq!(
        r.ui_work_ns(),
        9_000_000,
        "work excludes the wait and shape (inside layout)"
    );
    assert!(!detect::long_frame(&r));
    r.set_joined(70_000_000, 0, 0, 0);
    assert!(!detect::long_frame(&r), "shown-by less the forgiven wait is 10 ms");
    r.set_time(UiTime::Build, 55_000_000);
    r.set_joined(0, 0, 0, 0);
    assert!(detect::long_frame(&r));
    r.set_missed(4, Jank::Stuffing);
    assert!(!detect::long_frame(&r), "stuffing is not the app's");
}

/// New class (ADR-0051 §11.3): work is charged where it was paid, not where
/// it was caused. A write in A's handler lays out B: the layout names B as
/// its site and A's signal as its why, and A's handler is not charged it.
#[test]
fn work_charged_where_paid_not_where_caused() {
    let (_, _, a, b) = sites();
    let mut names = Names::default();
    let a_signal = names.intern(Name::Label("a.open"));
    let p = Profiler::with_clock(ticking!());
    let handler = Key::new(a, Cause::input(InputKind::Pointer, 1), Phase::Input, Op::Handler);
    let layout = Key::new(b, Cause::signal(a_signal), Phase::Layout, Op::LayoutRun);
    {
        let _h = p.span(handler);
        let _l = p.span(layout);
    }
    let entries = p.entries().unwrap();
    let l = find(&entries, layout).unwrap();
    assert_eq!(
        (l.key.site, l.key.why.kind(), l.key.why.id()),
        (b, CauseKind::Signal, a_signal.raw())
    );
    assert!(entries.iter().all(|e| !(e.key.site == a && e.key.op == Op::LayoutRun)));
    assert!(entries.iter().all(|e| !(e.key.site == b && e.key.op == Op::Handler)));
    assert_eq!(find(&entries, handler).unwrap().self_ns, 20);
    assert_eq!(l.self_ns, 10);
}

// ---- units: vocabulary -----------------------------------------------------

#[test]
fn cause_packs_kind_and_id() {
    let site = Site::from_raw(77);
    let cases = [
        (Cause::signal(NameId::from_raw(5)), CauseKind::Signal, 5),
        (Cause::scroll(site), CauseKind::Scroll, 77),
        (Cause::resize(3), CauseKind::Resize, 3),
        (Cause::animation(site), CauseKind::Animation, 77),
        (Cause::mail(site), CauseKind::Mail, 77),
        (Cause::timer(site), CauseKind::Timer, 77),
        (Cause::mount(site), CauseKind::Mount, 77),
        (Cause::theme(), CauseKind::Theme, 0),
        (Cause::engine(EngineReason::DeviceLost), CauseKind::Engine, 2),
        (Cause::UNKNOWN, CauseKind::Unknown, 0),
    ];
    for (c, kind, id) in cases {
        assert_eq!((c.kind(), c.id()), (kind, id));
        assert_eq!(Cause::from_raw(c.raw()), Some(c));
        assert_eq!(c.kind_only(), Cause::from_raw(u32::from(kind.code()) << 28).unwrap());
    }
    // An input keeps its kind and the sequence's low 24 bits.
    let i = Cause::input(InputKind::Text, 0x0123_4567);
    assert_eq!((i.kind(), i.id()), (CauseKind::Input, (2 << 24) | 0x23_4567));
    for (k, code) in [
        (InputKind::Pointer, 0),
        (InputKind::Key, 1),
        (InputKind::Wheel, 3),
        (InputKind::Drag, 4),
        (InputKind::Hover, 5),
        (InputKind::Touch, 6),
        (InputKind::Other, 7),
    ] {
        assert_eq!(Cause::input(k, 0).id() >> 24, code);
    }
    for r in [EngineReason::Evicted, EngineReason::Fonts, EngineReason::Other] {
        assert_eq!(Cause::engine(r).kind(), CauseKind::Engine);
    }
    // Kinds past the table do not read back.
    assert_eq!(Cause::from_raw(11 << 28), None);
    assert_eq!(Cause::from_raw(0xF000_0000), None);
    // One cause bit per kind.
    let bits: u16 = CAUSE_KINDS.iter().map(|k| k.bit()).fold(0, |a, b| {
        assert_eq!(a & b, 0);
        a | b
    });
    assert_eq!(bits.count_ones(), 11);
    for k in CAUSE_KINDS {
        assert_eq!(CauseKind::from_code(k.code()), Some(k));
    }
    assert_eq!(CauseKind::from_code(11), None);
}

#[test]
fn ops_and_phases_round_trip_and_timed_set_matches_adr() {
    for op in OPS {
        assert_eq!(Op::from_code(op.code()), Some(op));
    }
    assert_eq!(Op::from_code(20), None);
    for ph in PHASES {
        assert_eq!(Phase::from_code(ph.code()), Some(ph));
    }
    assert_eq!(Phase::from_code(11), None);
    let timed: Vec<Op> = OPS.into_iter().filter(|o| o.timed()).collect();
    assert_eq!(
        timed,
        [
            Op::Setup,
            Op::Body,
            Op::Binding,
            Op::Effect,
            Op::Handler,
            Op::MailAnswer,
            Op::TimerRun,
            Op::LayoutRun,
            Op::Shape,
            Op::Record,
            Op::Encode,
            Op::Upload
        ]
    );
    assert_eq!(super::span::timed_ops(), 12);
}

// ---- units: spans ----------------------------------------------------------

#[test]
fn span_counts_untimed_ops_without_the_stack() {
    let p = Profiler::with_clock(ticking!());
    let key = Key::new(Site::ROOT, Cause::theme(), Phase::Layout, Op::Measure);
    {
        let mut s = p.span(key);
        s.flag(RESIDENT);
        s.unchanged(true);
        assert_eq!(p.depth(), 0);
    }
    let e = find(&p.entries().unwrap(), key).unwrap();
    assert_eq!((e.count, e.unchanged, e.self_ns, e.flags), (1, 1, 0, RESIDENT));
}

#[test]
fn span_past_max_depth_is_counted_not_timed() {
    let p = Profiler::with_clock(ticking!());
    let key = Key::new(Site::ROOT, Cause::theme(), Phase::Build, Op::Body);
    let mut guards = Vec::new();
    for _ in 0..MAX_DEPTH + 3 {
        guards.push(p.span(key));
    }
    assert_eq!(p.depth(), MAX_DEPTH);
    while let Some(g) = guards.pop() {
        drop(g);
    }
    assert_eq!(p.depth(), 0);
    assert_eq!(p.faults().deep, 3);
    let e = find(&p.entries().unwrap(), key).unwrap();
    assert_eq!(e.count, (MAX_DEPTH + 3) as u32);
}

/// A guard leaked above another (hostile: `mem::forget`) is repaired at the
/// next exit below it and counted; a guard dropped after its frame was
/// discarded charges a count, never another span's time.
#[test]
fn span_out_of_order_exit_is_repaired_and_counted() {
    let p = Profiler::with_clock(ticking!());
    let outer = Key::new(Site::ROOT, Cause::theme(), Phase::Build, Op::Body);
    let inner = Key::new(Site::OTHER, Cause::theme(), Phase::Build, Op::Effect);
    let other = Key::new(Site::OTHER, Cause::theme(), Phase::Build, Op::Setup);
    let o = p.span(outer);
    let i = p.span(inner);
    drop(o); // out of order: the inner frame is discarded
    assert_eq!(p.depth(), 0);
    assert_eq!(p.faults().lost, 1);
    let x = p.span(other); // takes depth 1 again
    drop(i); // its frame is gone: counted only, `other` untouched
    assert_eq!(p.depth(), 1);
    drop(x);
    let entries = p.entries().unwrap();
    assert_eq!(find(&entries, inner).unwrap().count, 1);
    assert_eq!(find(&entries, inner).unwrap().self_ns, 0);
    assert_eq!(find(&entries, other).unwrap().count, 1);
    assert!(find(&entries, other).unwrap().self_ns > 0);
}

#[test]
fn span_charges_refused_while_entries_are_read_are_counted_busy() {
    let p = Profiler::with_clock(ticking!());
    let key = Key::new(Site::ROOT, Cause::theme(), Phase::Build, Op::Body);
    let view = p.entries().unwrap();
    drop(p.span(key));
    assert_eq!(p.depth(), 0, "the span pops though its charge is refused");
    p.count(key, 0, 1, 0);
    p.reset();
    drop(view);
    assert_eq!(p.faults().busy, 3, "the span's charge, the count, the reset");
    assert!(
        p.entries().unwrap().is_empty(),
        "a refused charge is counted busy, never half-written"
    );
}

/// A span open across a frame's reset charges the new frame, not a stale entry.
#[test]
fn span_open_across_reset_charges_the_new_frame() {
    let p = Profiler::with_clock(ticking!());
    let a = Key::new(Site::ROOT, Cause::theme(), Phase::Build, Op::Body);
    let b = Key::new(Site::OTHER, Cause::theme(), Phase::Build, Op::Setup);
    let s = p.span(a);
    p.reset();
    drop(p.span(b));
    drop(s);
    let entries = p.entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(find(&entries, a).unwrap().count, 1);
    assert_eq!(find(&entries, b).unwrap().count, 1);
    assert_eq!(p.folded(), 0);
}

// ---- units: records --------------------------------------------------------

fn full_record() -> FrameRecord {
    let mut r = FrameRecord {
        flags: 0,
        window: 3,
        frame: 0x0102_0304_0506_0708,
        commit: 99,
        t0_ns: 123_456_789,
        page: Page::from_raw(7),
        cause_bits: CauseKind::Scroll.bit() | CauseKind::Input.bit(),
        first_input_seq: 41,
        inputs: 2,
        detectors: Detector::Waste.bit(),
        ..FrameRecord::default()
    };
    for (i, t) in super::record::UI_TIMES.iter().enumerate() {
        r.set_time(*t, 1_000 + i as u64);
    }
    for (i, c) in super::record::COUNTS.iter().enumerate() {
        r.set_count(*c, 10 + i as u64);
    }
    r.set_joined(16_000_000, 4_000_000, 2_000_000, 21_000);
    r.set_missed(2, Jank::Gpu);
    r.set_top_writes(&[(NameId::from_raw(4), 9), (NameId::from_raw(8), 2)]);
    r
}

/// Issue 928, class 26 (D389): a record's UI time is one judgement. What the
/// detectors read in memory equals what a consumer reads from the encoded
/// record, over seeded records, and is the outer phases only; a short or
/// foreign-version record has none.
#[test]
fn a_records_ui_time_is_one_judgement_in_memory_and_encoded() {
    let mut rng = crate::random::Rng::new(928);
    for _ in 0..256 {
        let mut r = FrameRecord::default();
        let mut outer = 0u64;
        for t in super::record::UI_TIMES {
            let ns = rng.below(1 << 32);
            r.set_time(t, ns);
            if matches!(
                t,
                UiTime::Input | UiTime::TimersMail | UiTime::Build | UiTime::Layout | UiTime::Paint | UiTime::Commit
            ) {
                outer = outer.saturating_add(ns);
            }
        }
        let mut buf = [0u8; FRAME_RECORD_BYTES];
        r.encode(&mut buf);
        assert_eq!(r.ui_work_ns(), outer);
        assert_eq!(super::ui_work_ns(&buf), Some(outer));
        assert_eq!(super::ui_work_ns(&buf[..FRAME_RECORD_BYTES - 1]), None, "short");
        buf[0] = 2;
        assert_eq!(super::ui_work_ns(&buf), None, "another version");
    }
}

#[test]
fn frame_record_round_trips_little_endian() {
    let r = full_record();
    let mut buf = [0u8; FRAME_RECORD_BYTES];
    r.encode(&mut buf);
    assert_eq!(buf[0], 1, "version byte");
    assert_eq!(
        &buf[8..16],
        &0x0102_0304_0506_0708u64.to_le_bytes(),
        "frame at 8, little-endian"
    );
    assert_eq!(FrameRecord::decode(&buf), Ok(r));
    assert_eq!(r.time(UiTime::Layout), 1_005);
    assert_eq!(r.count(Count::LateWrites), 10 + 37);
    let mut bad = buf;
    bad[0] = 2;
    assert_eq!(FrameRecord::decode(&bad), Err(DecodeError::Version(2)));
    bad = buf;
    bad[98] = 9;
    assert_eq!(FrameRecord::decode(&bad), Err(DecodeError::Code));
    assert_eq!(FrameRecord::decode(&buf[..383]), Err(DecodeError::Short));
    assert!(buf[328..].iter().all(|b| *b == 0), "the pad is zero");
}

#[test]
fn frame_record_clips_and_flags_never_wraps() {
    let mut r = FrameRecord::default();
    r.set_time(UiTime::Build, 5_000_000_000);
    assert_eq!(r.time(UiTime::Build), u32::MAX);
    assert_ne!(r.flags & FrameRecord::SATURATED, 0);
    let mut r = FrameRecord::default();
    r.set_count(Count::UploadedBytes, u64::from(u32::MAX));
    assert_eq!(r.flags, 0, "a value that fits is not flagged");
    r.add_count(Count::UploadedBytes, 1);
    assert_eq!(r.count(Count::UploadedBytes), u32::MAX);
    assert_ne!(r.flags & FrameRecord::SATURATED, 0);
    let mut r = FrameRecord::default();
    r.set_missed(70_000, Jank::UiCpu);
    assert_eq!((r.missed_vblanks, r.jank), (u16::MAX, Jank::UiCpu));
    assert_ne!(r.flags & FrameRecord::SATURATED, 0);
    let mut r = FrameRecord::default();
    r.set_joined(1, 2, u64::MAX, 4);
    assert_eq!(r.render_ns, u32::MAX);
    assert_ne!(r.flags & FrameRecord::SATURATED, 0);
}

#[test]
fn present_record_round_trips() {
    let mut p = PresentRecord {
        flags: PresentRecord::WITHOUT_UI | PresentRecord::RENEWED,
        commit: 12,
        vblank_ns: 1,
        target_ns: 2,
        drawing_ns: 3,
        submitted_ns: 4,
        shown_ns: 5,
        gpu_ns: 0,
        present_seq: 6,
        inputs: 7,
        input_to_shown_us: 9,
    };
    p.set_gpu(800);
    let mut buf = [0u8; PRESENT_RECORD_BYTES];
    p.encode(&mut buf);
    assert_eq!(buf.len(), 64);
    assert_eq!(buf[0], 2);
    assert_eq!(buf[2..4], 7u16.to_le_bytes());
    assert_eq!(buf[56..60], 6u32.to_le_bytes());
    assert_eq!(buf[60..64], 9u32.to_le_bytes());
    assert_eq!(PresentRecord::decode(&buf), Ok(p));
    assert_eq!(PresentRecord::decode(&buf[..10]), Err(DecodeError::Short));
    let mut bad = buf;
    bad[0] = 1;
    assert_eq!(PresentRecord::decode(&bad), Err(DecodeError::Version(1)));
    p.set_gpu(u64::MAX);
    assert_eq!(p.gpu_ns, u32::MAX);
    assert_ne!(p.flags & PresentRecord::SATURATED, 0);
}

#[test]
fn block_round_trips_and_flags_clipped_times() {
    let (_, _, a, b) = sites();
    let entries = [
        Entry::of(
            Key::new(a, Cause::theme(), Phase::Build, Op::Body),
            ENTERING,
            3,
            1,
            900,
            500,
        ),
        Entry::of(
            Key::new(b, Cause::scroll(a), Phase::Layout, Op::LayoutRun),
            RESIDENT,
            5,
            0,
            5_000_000_000,
            7,
        ),
    ];
    let mut scratch = BlockScratch::new();
    let mut out = [0u8; BLOCK_BYTES];
    let n = encode_block(&entries, &mut scratch, &mut out).unwrap();
    assert_eq!(n, BLOCK_HEADER_BYTES + 2 * BLOCK_ENTRY_BYTES);
    let (back, folded) = decode_block(&out[..n]).unwrap();
    assert_eq!(folded, 0);
    assert_eq!(back[0], entries[0]);
    assert_eq!(back[1].self_ns, u64::from(u32::MAX));
    assert_eq!(back[1].flags, RESIDENT | SATURATED);
    assert_eq!(encode_block(&entries, &mut scratch, &mut out[..20]), None);
    assert_eq!(decode_block(&[9, 0, 0, 0]), Err(DecodeError::Version(9)));
}

fn many(n: u32, distinct_kinds: bool) -> Vec<Entry> {
    (0..n)
        .map(|i| {
            let why = if distinct_kinds {
                Cause::from_raw(u32::from(CAUSE_KINDS[(i % 11) as usize].code()) << 28).unwrap()
            } else {
                Cause::theme()
            };
            let phase = PHASES[((i / 11) % 11) as usize];
            let op = OPS[((i / 121) % 19) as usize];
            Entry::of(
                Key::new(Site::from_raw(i.wrapping_add(10)), why, phase, op),
                0,
                2,
                1,
                u64::from(i),
                u64::from(i),
            )
        })
        .collect()
}

/// More than 256 entries: the least self time folds, every op stays counted,
/// and the encoding does not depend on anything but the entries.
#[test]
fn block_folds_least_self_time_and_conserves_counts() {
    let entries = many(600, false);
    let mut scratch = BlockScratch::new();
    let mut out = [0u8; BLOCK_BYTES];
    let n = encode_block(&entries, &mut scratch, &mut out).unwrap();
    let (back, folded) = decode_block(&out[..n]).unwrap();
    assert!(back.len() <= BLOCK_ENTRIES);
    assert_eq!(back.iter().map(|e| e.count).sum::<u32>(), 1_200);
    assert_eq!(back.iter().map(|e| e.unchanged).sum::<u32>(), 600);
    let kept: Vec<_> = back.iter().filter(|e| e.flags & FOLDED == 0).collect();
    let folds: Vec<_> = back.iter().filter(|e| e.flags & FOLDED != 0).collect();
    assert_eq!(folded, folds.iter().map(|e| e.count).sum::<u32>());
    let least_kept = kept.iter().map(|e| e.self_ns).min().unwrap();
    assert!(
        least_kept >= 600 - kept.len() as u64,
        "the entries with the most self time are kept"
    );
    // Kept entries keep first-touch order.
    assert!(kept.windows(2).all(|w| w[0].key.site < w[1].key.site));
    // Same bytes again (scratch reused).
    let mut again = [0u8; BLOCK_BYTES];
    assert_eq!(encode_block(&entries, &mut scratch, &mut again), Some(n));
    assert_eq!(out[..n], again[..n]);
}

/// So many fold keys that even `(<other>, why-kind, phase, op)` does not
/// fit: the second level `(<other>, phase, op)` does.
#[test]
fn block_second_level_fold_fits() {
    let entries = many(1_000, true);
    let mut scratch = BlockScratch::new();
    let mut out = [0u8; BLOCK_BYTES];
    let n = encode_block(&entries, &mut scratch, &mut out).unwrap();
    let (back, _) = decode_block(&out[..n]).unwrap();
    assert!(back.len() <= BLOCK_ENTRIES);
    assert_eq!(back.iter().map(|e| e.count).sum::<u32>(), 2_000);
    assert!(
        back.iter()
            .filter(|e| e.flags & FOLDED != 0)
            .all(|e| e.key.why == Cause::UNKNOWN)
    );
}

// ---- units: folded profile -------------------------------------------------

fn profile_of(pages: u16, entries: &[Entry]) -> Profile {
    let mut p = Profile::default();
    for page in 1..=pages {
        p.add(Page::from_raw(page), entries);
    }
    p
}

#[test]
fn profile_accumulates_and_round_trips() {
    let (_, _, a, b) = sites();
    let e1 = Entry::of(Key::new(a, Cause::theme(), Phase::Build, Op::Body), 0, 2, 1, 100, 70);
    let e2 = Entry::of(Key::new(b, Cause::theme(), Phase::Build, Op::Body), 0, 1, 0, 40, 40);
    let mut p = Profile::default();
    p.add(Page::from_raw(1), &[e1, e2]);
    p.add(Page::from_raw(1), &[Entry::of(e1.key, 0, 3, 0, 300, 200)]);
    let s1 = Stack {
        page: Page::from_raw(1),
        why: Cause::theme(),
        phase: Phase::Build,
        site: a,
        op: Op::Body,
    };
    assert_eq!(
        p.stacks().get(&s1),
        Some(&Cost {
            count: 5,
            unchanged: 1,
            self_ns: 400,
            max_ns: 200
        })
    );
    let mut out = Vec::new();
    let enc = p.encode(10_000, &mut out).unwrap();
    assert_eq!(
        enc,
        Encoded {
            bytes: out.len(),
            stacks: 2,
            folded: 0
        }
    );
    let (back, folded) = decode_profile(&out).unwrap();
    assert_eq!(folded, 0);
    assert_eq!(back, p.stacks().iter().map(|(s, c)| (*s, *c)).collect::<Vec<_>>());
    assert_eq!(decode_profile(&out[..out.len() - 1]), None);
    p.clear();
    assert!(p.stacks().is_empty());
}

/// Past its share the profile folds the stacks with the least self time,
/// counts the folds, conserves every total, keeps the costly stacks whole,
/// and gives the same bytes whatever order the frames came in.
#[test]
fn profile_folds_to_its_share_deterministically() {
    let entries = many(500, false);
    let p = profile_of(1, &entries);
    let mut full = Vec::new();
    p.encode(usize::MAX, &mut full).unwrap();
    let share = full.len() / 3;
    let mut out = Vec::new();
    let enc = p.encode(share, &mut out).unwrap();
    assert!(out.len() <= share);
    assert!(enc.folded > 0);
    let (back, folded) = decode_profile(&out).unwrap();
    assert_eq!(folded, enc.folded as u64);
    let total = |xs: &[(Stack, Cost)]| {
        xs.iter().fold((0u64, 0u64, 0u64), |(c, u, s), (_, x)| {
            (c + x.count, u + x.unchanged, s + x.self_ns)
        })
    };
    let all: Vec<_> = p.stacks().iter().map(|(s, c)| (*s, *c)).collect();
    assert_eq!(total(&back), total(&all));
    // The most costly stack is kept whole.
    let top = all.iter().max_by_key(|(_, c)| c.self_ns).unwrap();
    assert!(back.contains(top));
    // Order-independent.
    let mut reversed = entries;
    reversed.reverse();
    let mut out2 = Vec::new();
    profile_of(1, &reversed).encode(share, &mut out2).unwrap();
    assert_eq!(out, out2);
}

#[test]
fn profile_second_level_and_too_small() {
    let p = profile_of(40, &many(50, false));
    let mut out = Vec::new();
    // 40 pages x 11 phases of first-level folds do not fit 300 bytes; the
    // second level, one per phase, does.
    let enc = p.encode(300, &mut out).unwrap();
    let (back, _) = decode_profile(&out).unwrap();
    assert!(back.iter().all(|(s, _)| s.site == Site::OTHER && s.op == Op::Other));
    assert!(
        back.iter().any(|(s, _)| s.page == Page::OTHER),
        "the second level was used"
    );
    assert_eq!(enc.stacks, back.len());
    let all = p.stacks().values().fold(0u64, |n, c| n + c.count);
    assert_eq!(back.iter().fold(0u64, |n, (_, c)| n + c.count), all);
    let mut none = Vec::new();
    let err = p.encode(5, &mut none).unwrap_err();
    assert!(err.needed > 5);
    assert!(none.is_empty(), "nothing written when it cannot fit");
}

// ---- units: detectors ------------------------------------------------------

fn cx() -> Context {
    Context {
        interval_ns: 16_666_667,
        window_px: 1_000_000,
    }
}

#[test]
fn detector_bits_and_names_are_distinct() {
    let bits = DETECTORS.iter().fold(0u32, |a, d| {
        assert_eq!(a & d.bit(), 0);
        a | d.bit()
    });
    assert_eq!(bits.count_ones(), 6);
    let names: std::collections::BTreeSet<_> = DETECTORS.iter().map(|d| d.name()).collect();
    assert_eq!(names.len(), 6);
}

#[test]
fn steady_redraw_fires_on_work_without_cause() {
    let mut r = FrameRecord::default();
    assert!(!detect::steady_redraw(&r), "an idle frame is silent");
    r.add_count(Count::Encoded, 1);
    assert!(!detect::steady_redraw(&r), "startup draw feedback cannot cause UI work");
    r.add_count(Count::LayoutRan, 1);
    assert!(detect::steady_redraw(&r));
    assert_eq!(
        detect::evaluate(&History::default(), &r, &[], &cx()).fired,
        Detector::SteadyRedraw.bit()
    );
    r.cause_bits = CauseKind::Timer.bit();
    assert!(!detect::steady_redraw(&r));
}

#[test]
fn scroll_row_work_fires_after_three_frames_in_a_row() {
    let (_, _, a, b) = sites();
    let row = [Entry::of(
        Key::new(b, Cause::scroll(a), Phase::Layout, Op::Shape),
        RESIDENT,
        1,
        0,
        9,
        9,
    )];
    let mut h = History::default();
    let mut fired = Vec::new();
    for frame in 1..=4u64 {
        let r = FrameRecord {
            frame,
            cause_bits: CauseKind::Scroll.bit() | CauseKind::Animation.bit(),
            ..FrameRecord::default()
        };
        let v = detect::evaluate(&h, &r, &row, &cx());
        fired.push(v.fired & Detector::ScrollRowWork.bit() != 0);
        h.push(&r, v.met);
    }
    assert_eq!(fired, [false, false, true, true]);
    // Not while a write also caused the frame; not for entering rows.
    let r = FrameRecord {
        cause_bits: CauseKind::Scroll.bit() | CauseKind::Signal.bit(),
        ..FrameRecord::default()
    };
    assert!(!detect::scroll_row_work_met(&r, &row));
    let r = FrameRecord {
        cause_bits: CauseKind::Scroll.bit(),
        ..FrameRecord::default()
    };
    let entering = [Entry::of(row[0].key, ENTERING, 1, 0, 9, 9)];
    assert!(!detect::scroll_row_work_met(&r, &entering));
    assert!(detect::scroll_row_work_met(&r, &row));
}

#[test]
fn remount_fires_at_one() {
    let mut r = FrameRecord {
        cause_bits: CauseKind::Signal.bit(),
        ..FrameRecord::default()
    };
    assert!(!detect::remount(&r));
    r.add_count(Count::Remounts, 1);
    assert_eq!(
        detect::evaluate(&History::default(), &r, &[], &cx()).fired,
        Detector::Remount.bit()
    );
}

#[test]
fn over_budget_counts_app_misses_only() {
    let mut r = FrameRecord {
        cause_bits: CauseKind::Signal.bit(),
        ..FrameRecord::default()
    };
    r.set_missed(1, Jank::RenderCpu);
    assert!(detect::over_budget_miss(&r));
    r.set_missed(1, Jank::Compositor);
    assert!(!detect::over_budget_miss(&r));
    r.set_missed(0, Jank::UiCpu);
    assert!(!detect::over_budget_miss(&r));
    let mut h = History::default();
    let mut fired = Vec::new();
    for frame in 1..=3u64 {
        let mut r = FrameRecord {
            frame,
            t0_ns: frame * 100_000_000,
            ..FrameRecord::default()
        };
        r.cause_bits = CauseKind::Signal.bit();
        r.set_missed(1, Jank::Gpu);
        let v = detect::evaluate(&h, &r, &[], &cx());
        fired.push(v.fired == Detector::OverBudget.bit());
        h.push(&r, v.met);
    }
    assert_eq!(fired, [false, false, true]);
    // One long frame fires at once.
    let mut long = FrameRecord {
        cause_bits: CauseKind::Signal.bit(),
        ..FrameRecord::default()
    };
    long.set_time(UiTime::Build, 50_000_000);
    assert!(detect::over_budget(&History::default(), &long, false));
}

/// "3 within 1 s" spans a second of frames, not the 8 records the history
/// keeps (133 ms at 60 Hz): misses 20 frames apart still add up.
#[test]
fn repeats_within_a_second_reach_past_the_record_history() {
    let mut h = History::default();
    let mut fired = Vec::new();
    for frame in 1..=41u64 {
        let mut r = FrameRecord {
            frame,
            t0_ns: frame * 16_666_667,
            ..FrameRecord::default()
        };
        r.cause_bits = CauseKind::Animation.bit();
        if frame % 20 == 1 {
            r.set_missed(1, Jank::UiCpu);
        }
        let v = detect::evaluate(&h, &r, &[], &cx());
        fired.push(v.fired & Detector::OverBudget.bit() != 0);
        h.push(&r, v.met);
    }
    assert_eq!(fired.iter().filter(|f| **f).count(), 1);
    assert!(fired[40], "the third miss in 0.67 s fires");
}

#[test]
fn input_latency_floor_is_max_of_three_intervals_and_50ms() {
    let mut r = FrameRecord {
        inputs: 1,
        ..FrameRecord::default()
    };
    r.set_joined(0, 0, 0, 50_000);
    assert!(!detect::input_latency(&r, 16_666_667), "exactly 50 ms is within");
    r.set_joined(0, 0, 0, 50_001);
    assert!(detect::input_latency(&r, 16_666_667));
    assert!(!detect::input_latency(&r, 25_000_000), "at 40 Hz the floor is 75 ms");
    r.set_joined(0, 0, 0, 75_001);
    assert!(detect::input_latency(&r, 25_000_000));
    r.inputs = 0;
    assert!(!detect::input_latency(&r, 25_000_000), "no input, no latency");
    assert!(!detect::gesture_latency(41_333_334, 16_666_667));
    assert!(detect::gesture_latency(41_333_335, 16_666_667));
}

#[test]
fn waste_fires_at_three_frames_within_a_second_or_on_a_wasted_upload() {
    let wasted = |frame: u64| {
        let mut r = FrameRecord {
            frame,
            t0_ns: frame * 16_000_000,
            ..FrameRecord::default()
        };
        r.cause_bits = CauseKind::Animation.bit();
        r.add_count(Count::LayoutRan, 100);
        r.add_count(Count::LayoutUnchanged, 64);
        r
    };
    assert!(detect::waste_met(&wasted(1)));
    let mut half = wasted(1);
    half.add_count(Count::ChunksRecorded, 30);
    assert!(!detect::waste_met(&half), "64 of 130 is under half");
    let mut few = FrameRecord::default();
    few.add_count(Count::BindingsRan, 63);
    few.add_count(Count::BindingsUnchanged, 63);
    assert!(!detect::waste_met(&few), "under the floor of 64");
    let mut h = History::default();
    let mut fired = Vec::new();
    for f in 1..=3 {
        let r = wasted(f);
        let v = detect::evaluate(&h, &r, &[], &cx());
        fired.push(v.fired == Detector::Waste.bit());
        h.push(&r, v.met);
    }
    assert_eq!(fired, [false, false, true]);
    let mut up = FrameRecord::default();
    up.add_count(Count::UploadedBytes, 256 * 1024);
    up.add_count(Count::DamagePx, 9_999);
    assert_eq!(
        detect::frame_end(&History::default(), &up, &[]).fired,
        0,
        "the upload verdict belongs to the present"
    );
    assert!(detect::upload_waste(&up, 1_000_000));
    up.add_count(Count::DamagePx, 1);
    assert!(!detect::upload_waste(&up, 1_000_000), "1% damage is not waste");
    assert!(!detect::upload_waste(&up, 0));
}

// ---- r2 regressions ----------------------------------------------------------

fn header_folded(block: &[u8]) -> u32 {
    u32::from_le_bytes(block[4..8].try_into().unwrap())
}

/// Conservation through folding (r2, both reviewers): the block header's
/// folded count is exactly the ops in the block's FOLDED entries; an entry
/// the tally already folded is not counted again when the block folds it.
#[test]
fn conservation_block_header_counts_each_folded_op_once() {
    let mut entries: Vec<Entry> = (0..300u32)
        .map(|i| {
            let key = Key::new(Site::from_raw(i + 10), Cause::theme(), Phase::Layout, Op::LayoutRun);
            Entry::of(key, 0, 1, 0, 1_000 + u64::from(i), 1)
        })
        .collect();
    // Ten entries the tally folded, with no self time: the block folds them again.
    for op in [Op::Body, Op::Setup, Op::Effect, Op::Binding, Op::Handler] {
        for phase in [Phase::Build, Phase::Effects] {
            let key = Key::new(Site::OTHER, Cause::theme().kind_only(), phase, op);
            entries.push(Entry::of(key, FOLDED, 5, 0, 0, 0));
        }
    }
    let mut scratch = BlockScratch::new();
    let mut out = [0u8; BLOCK_BYTES];
    let n = encode_block(&entries, &mut scratch, &mut out).unwrap();
    let (back, folded) = decode_block(&out[..n]).unwrap();
    let in_folds: u32 = back.iter().filter(|e| e.flags & FOLDED != 0).map(|e| e.count).sum();
    assert_eq!(folded, in_folds);
    assert_eq!(header_folded(&out[..n]), in_folds);
    assert_eq!(back.iter().map(|e| e.count).sum::<u32>(), 350);
}

/// Conservation through folding (r2, Claude): ops charged to a real
/// `(<other>, …)` key that a fold later shares are counted as folded, so the
/// tally's folded count is always the ops in its FOLDED entries.
#[test]
fn conservation_tally_fold_into_an_existing_other_key_is_flagged() {
    let mut t = Tally::new();
    let shared = Key::new(Site::OTHER, Cause::theme().kind_only(), Phase::Paint, Op::Record);
    t.charge(shared, 0, 3, 0, None);
    for i in 0..super::tally::regular_capacity() as u32 {
        let key = Key::new(Site::from_raw(i + 10), Cause::theme(), Phase::Build, Op::Body);
        t.charge(key, 0, 1, 0, None);
    }
    // The table is full: a new key of the shared fold folds into it.
    let late = Key::new(Site::from_raw(999_999), Cause::theme(), Phase::Paint, Op::Record);
    t.charge(late, 0, 2, 0, None);
    let e = t.entries().iter().find(|e| e.key == shared).copied().unwrap();
    assert_eq!(e.count, 5);
    assert_ne!(e.flags & FOLDED, 0, "an entry that holds folded ops is flagged");
    let folds = t.entries().iter().filter(|e| e.flags & FOLDED != 0);
    let in_folds: u32 = folds.map(|e| e.count).sum();
    assert_eq!(t.folded(), in_folds);
}

/// Conservation through repair (r2, Codex): a span closed out of order
/// absorbs the discarded spans above it, including the time their children
/// were already charged, so every nanosecond is charged once.
#[test]
fn conservation_out_of_order_repair_charges_each_ns_once() {
    let p = Profiler::with_clock(ticking!());
    let a = Key::new(Site::ROOT, Cause::theme(), Phase::Build, Op::Body);
    let b = Key::new(Site::OTHER, Cause::theme(), Phase::Build, Op::Effect);
    let d = Key::new(Site::OTHER, Cause::theme(), Phase::Build, Op::Binding);
    let sa = p.span(a); // 10
    let sb = p.span(b); // 20
    drop(p.span(d)); // 30..40: d charged 10, b's children 10
    drop(sa); // 50: b discarded; a absorbs it
    drop(sb); // counted only
    let entries = p.entries().unwrap();
    let total: u64 = entries.iter().map(|e| e.self_ns).sum();
    assert_eq!(total, 40, "the run took 40 ns from a's start to its end");
    assert_eq!(find(&entries, d).unwrap().self_ns, 10);
    assert_eq!(find(&entries, a).unwrap().self_ns, 30);
    assert_eq!(find(&entries, b).unwrap().count, 1);
}

/// Conservation through folding (r2, Codex): a block fold whose count sum
/// passes `u32::MAX` is clipped and flagged, never silently.
#[test]
fn conservation_block_fold_saturation_is_flagged() {
    let mut entries: Vec<Entry> = (0..300u32)
        .map(|i| {
            let key = Key::new(Site::from_raw(i + 10), Cause::theme(), Phase::Layout, Op::LayoutRun);
            Entry::of(key, 0, 1, 0, 1_000_000 + u64::from(i), 1)
        })
        .collect();
    for i in 0..100u32 {
        let key = Key::new(Site::from_raw(i + 5_000), Cause::theme(), Phase::Paint, Op::Record);
        entries.push(Entry::of(key, 0, u32::MAX / 50, u32::MAX / 50, 0, 0));
    }
    let mut scratch = BlockScratch::new();
    let mut out = [0u8; BLOCK_BYTES];
    let n = encode_block(&entries, &mut scratch, &mut out).unwrap();
    let (back, _) = decode_block(&out[..n]).unwrap();
    let fold = back.iter().find(|e| e.key.op == Op::Record).copied().unwrap();
    assert_eq!(fold.count, u32::MAX);
    assert_eq!(fold.flags, FOLDED | SATURATED);
}

/// Class 2 (r2, Codex): closing a span while an attribution view is alive
/// still pops it; it never stays on the stack into the next frame.
#[test]
fn class2_span_closed_while_a_view_is_alive_pops() {
    let p = Profiler::with_clock(ticking!());
    let key = Key::new(Site::ROOT, Cause::theme(), Phase::Build, Op::Body);
    let s = p.span(key);
    let view = p.entries().unwrap();
    drop(s);
    drop(view);
    p.reset();
    assert_eq!(p.depth(), 0);
    drop(p.span(key));
    assert_eq!(p.depth(), 0);
    assert_eq!(find(&p.entries().unwrap(), key).unwrap().count, 1);
}

/// Wire bounds before decode (r2, both reviewers): a varint past `u64::MAX`
/// (a tenth byte over 1) is refused, not wrapped.
#[test]
fn wire_bounds_varint_past_u64_is_refused() {
    let mut bytes = vec![1u8];
    bytes.extend([0xFF; 9]);
    bytes.push(0x02); // folded: 2^64 + ...
    bytes.push(0); // no stacks
    assert_eq!(decode_profile(&bytes), None);
    let mut ok = vec![1u8];
    ok.extend([0xFF; 9]);
    ok.push(0x01); // u64::MAX exactly
    ok.push(0);
    assert_eq!(decode_profile(&ok).map(|(s, f)| (s.len(), f)), Some((0, u64::MAX)));
}

/// Wire bounds before decode (r2, Codex): a block that claims more entries
/// than a block holds is refused before any entry is read.
#[test]
fn wire_bounds_block_count_over_the_cap_is_refused() {
    let entries = many(10, false);
    let mut scratch = BlockScratch::new();
    let mut out = vec![0u8; BLOCK_HEADER_BYTES + 257 * BLOCK_ENTRY_BYTES];
    encode_block(&entries, &mut scratch, &mut out).unwrap();
    out[2..4].copy_from_slice(&257u16.to_le_bytes());
    let base = &out[BLOCK_HEADER_BYTES..BLOCK_HEADER_BYTES + BLOCK_ENTRY_BYTES].to_vec();
    for i in 10..257 {
        let at = BLOCK_HEADER_BYTES + i * BLOCK_ENTRY_BYTES;
        out[at..at + BLOCK_ENTRY_BYTES].copy_from_slice(base);
    }
    assert!(decode_block(&out).is_err());
}

/// Class 13 (r2, Codex; D300): interning past `MAX_SITES` allocates nothing,
/// fold sites included.
#[test]
fn class13_site_overflow_allocates_nothing() {
    let mut s = Sites::new();
    let names: Vec<&'static str> = (0..MAX_SITES + 200).map(|i| leak(format!("S{i}"))).collect();
    let mut parents = Vec::new();
    for name in names.iter().take(MAX_SITES) {
        parents.push(s.intern(Site::ROOT, name));
    }
    let late = &names[MAX_SITES..];
    let (_, allocs) = crate::heap::allocations(|| {
        for (i, name) in late.iter().enumerate() {
            s.intern(parents[i % 64], name);
        }
    });
    assert_eq!(allocs, 0);
    assert_eq!(s.folded(), 200);
}

/// D392: a site shows its body's last path segment without generic
/// arguments; what it cannot read it shows whole. Display only.
#[test]
fn a_body_shows_its_short_type_name() {
    use super::site::short_type_name;
    for (ty, shown) in [
        ("app::card::{{closure}}", "card"),
        ("app::item<alloc::string::String>::{{closure}}", "item"),
        ("app::f::<u8>::{{closure}}", "f"),
        ("<app::Panel as app::A>::card::{{closure}}", "card"),
        ("fn() -> gui::element::Element", "Element"),
        ("app::map<fn(u8) -> u8>::{{closure}}", "map"),
        ("app::glyph<'x'>::{{closure}}", "glyph"),
    ] {
        assert_eq!(short_type_name(ty), shown, "{ty}");
    }
}

/// A body key for the interner tests: one type and call site, told apart
/// by `label`.
fn body(label: &'static str) -> super::site::Key {
    super::site::Key::Body(super::site::Body {
        type_id: std::any::TypeId::of::<fn() -> u8>(),
        at: Location::caller(),
        ty: "app::card::{{closure}}",
        label: Some(label),
    })
}

/// Class 13 (D395 §3; review r1 finding 3): a known body is its site with
/// no allocation, below the cap and past it; past the cap a new body folds
/// with none. The interner that checks the cap first is caught.
#[test]
fn class13_a_known_body_past_the_cap_is_itself_and_allocates_nothing() {
    let labels: Vec<&'static str> = (0..=MAX_SITES).map(|n| leak(format!("b{n}"))).collect();
    let mut s = Sites::new();
    let first = s.intern_as(Site::ROOT, body(labels[0]));
    let (again, allocs) = crate::heap::allocations(|| s.intern_as(Site::ROOT, body(labels[0])));
    assert_eq!((again, allocs), (first, 0), "a known body below the cap");
    for label in labels.iter().take(MAX_SITES).skip(1) {
        s.intern_as(Site::ROOT, body(label));
    }
    let ((known, late), allocs) = crate::heap::allocations(|| {
        (
            s.intern_as(Site::ROOT, body(labels[0])),
            s.intern_as(Site::ROOT, body(labels[MAX_SITES])),
        )
    });
    assert_eq!(known, first, "a known body past the cap");
    assert_eq!(s.name(late).map(|n| n.name()), Some(super::site::FOLD_NAME));
    assert_eq!(allocs, 0);
    assert_eq!(s.folded(), 1);
    s.broken = Some(super::site::Broken::CapFirst);
    assert_ne!(
        s.intern_as(Site::ROOT, body(labels[0])),
        first,
        "the cap-first variant is caught"
    );
}

/// Class 13 (D395 §3): a body's code and kind, and the scrub they read,
/// allocate nothing; a new site allocates only its tables' growth, so one
/// that fits in them allocates nothing.
#[test]
fn class13_a_new_site_allocates_only_its_tables_growth() {
    let key = |label| match body(label) {
        super::site::Key::Body(b) => b,
        super::site::Key::Engine(_) => unreachable!("a body"),
    };
    let b = key("Card");
    let path = "/home/u/.cargo/registry/src/index.crates.io-0/app-1.0/src/card.rs";
    let ((code, kind, segments), allocs) = crate::heap::allocations(|| {
        (
            super::site::code_of(&b),
            super::site::kind_of(b.ty, b.label, path),
            crate::field::scrubbed_segments(path).count(),
        )
    });
    assert_eq!(allocs, 0, "the code, the kind and the scrub");
    assert_ne!((code, kind), (0, 0));
    assert_eq!(segments, 3, "app-1.0/src/card.rs");
    let mut s = Sites::new();
    s.intern_as(Site::ROOT, body("a"));
    let (second, allocs) = crate::heap::allocations(|| s.intern_as(Site::ROOT, body("b")));
    assert_eq!(allocs, 0, "a new site that fits in its tables");
    assert_eq!(s.name(second).map(|n| n.name()), Some("b"));
}

/// Review r1 finding 4: a session's names die with it. 1,000 sessions that
/// each name ten bodies leave the process's live heap where it started (r1
/// leaked a built name per site: 14 bytes each, 140,000 here). Other tests
/// allocate meanwhile, so the least growth of eight trials is judged.
#[test]
fn class13_dropped_sessions_leave_the_heap_where_it_started() {
    let live = || i128::try_from(smelt_perf::alloc::snapshot().current_bytes).unwrap_or(i128::MAX);
    let labels: [&'static str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    let session = || {
        let mut s = Sites::new();
        let app = s.intern(Site::ROOT, "app");
        for label in labels {
            s.intern_as(app, body(label));
        }
        drop(s);
    };
    session();
    let least = (0..8)
        .map(|_| {
            let before = live();
            for _ in 0..1_000 {
                session();
            }
            live().saturating_sub(before)
        })
        .min()
        .unwrap_or(i128::MAX);
    assert!(least < 70_000, "{least} bytes kept by 1,000 dropped sessions");
}

/// Class 13 (r2, Claude): the window profile is bounded in memory between
/// clears, folding past its cap, counted, with every total kept.
#[test]
fn class13_profile_bounded_between_clears() {
    let mut p = Profile::default();
    let mut ops = 0u64;
    for i in 0..20_000u32 {
        let phase = PHASES[(i % 11) as usize];
        let key = Key::new(Site::from_raw(i + 10), Cause::theme(), phase, Op::Shape);
        p.add(Page::from_raw(1 + (i % 3) as u16), &[Entry::of(key, 0, 2, 1, 7, 7)]);
        ops += 2;
    }
    assert!(p.stacks().len() <= 9_300, "{} stacks", p.stacks().len());
    assert!(p.stacks().len() <= super::fold::MAX_HELD);
    assert_eq!(p.stacks().values().map(|c| c.count).sum::<u64>(), ops);
    assert_eq!(p.folded(), 20_000 - super::fold::MAX_STACKS as u64);
    // The header's folded count holds the folds on arrival too.
    let mut out = Vec::new();
    p.encode(usize::MAX, &mut out).unwrap();
    assert_eq!(decode_profile(&out).unwrap().1, p.folded());
    p.clear();
    assert_eq!((p.stacks().len(), p.folded()), (0, 0));
}

/// ADR-0051 §3.7 (r2, Codex): scroll-row-work counts resident ops that are
/// counted but not timed, such as a measure.
#[test]
fn scroll_row_work_counts_untimed_resident_ops() {
    let (_, _, a, b) = sites();
    let r = FrameRecord {
        cause_bits: CauseKind::Scroll.bit(),
        ..FrameRecord::default()
    };
    let row = |phase: Phase, op: Op| {
        let key = Key::new(b, Cause::scroll(a), phase, op);
        [Entry::of(key, RESIDENT, 1, 0, 0, 0)]
    };
    assert!(detect::scroll_row_work_met(&r, &row(Phase::Layout, Op::Measure)));
    let moved = row(Phase::Paint, Op::PropertyMove);
    assert!(!detect::scroll_row_work_met(&r, &moved), "a move is the scroll");
}
