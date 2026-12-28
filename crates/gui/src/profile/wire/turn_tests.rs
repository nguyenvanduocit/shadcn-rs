//! TIMER-SPAN (D334; ADR-0051 §3.4; research gpui-hang-journal R1, R2):
//! a timer's run and a mail handler's answer are timed ops, their time is
//! the frame's timers-and-mail time, and a turn of them that changes
//! nothing on screen yet runs 50 ms or more ends a record of its own
//! (commit 0), which the worker finishes unshown, over budget, with the
//! delivery's site in its attribution. GPUI's founding bug (zed#63035): a
//! stall with no frame in progress was invisible.
//!
//! The spans read a clock the test moves ([`spend`]), so each delivery
//! lasts exactly as long as the test says, with no sleep.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use super::super::detect::Joiner;
use super::super::record::{FRAME_RECORD_BYTES, FrameRecord, UiTime, decode_block};
use super::super::tally::Entry;
use super::super::{CauseKind, Op};
use super::{depth, site_labelled, site_path};
use crate::prelude::*;
use crate::reactive::Signal;
use crate::{div, once, text};

const MS: u64 = 1_000_000;
/// The over-budget bit (ADR-0051 §3.7).
const OVER_BUDGET: u32 = 8;
/// The input-latency bit.
const INPUT_LATENCY: u32 = 16;

crate::engine::engine_local! {
    /// The spans' clock in these tests, in native ticks.
    [Fresh] static TICKS: Cell<u64> = const { Cell::new(0) };
}

fn fake_ticks() -> u64 {
    TICKS.get()
}

/// The thread's spans read [`fake_ticks`] while it lives.
struct FakeClock;

impl FakeClock {
    fn install() -> Self {
        super::set_span_clock(Some(fake_ticks));
        Self
    }
}

impl Drop for FakeClock {
    fn drop(&mut self) {
        super::set_span_clock(None);
    }
}

/// `ms` milliseconds pass on the spans' clock.
fn spend(ms: u64) {
    let base = crate::clock::Timebase::native();
    let ticks = ms
        .saturating_mul(MS)
        .saturating_mul(u64::from(base.1))
        .div_ceil(u64::from(base.0).max(1));
    TICKS.set(TICKS.get().saturating_add(ticks));
}

fn scenario<E: IntoElement>(view: impl FnOnce() -> E + Clone + 'static) -> crate::Scenario {
    let mut s = crate::Scenario::measuring(view, 200, 120, 1.0).expect("a scenario");
    if crate::app::cold_check_asked() {
        s.check_cold(true);
    }
    s.frame("mount").expect("mounted");
    s
}

/// Take the engine's due mark, as the live loop does after a turn.
fn take_due_mark() {
    let _due = crate::component::take_due();
}

/// What the pool holds now, each block copied.
fn blocks(feed: &mut crate::profile::Feed) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    feed.drain(|block, _| out.push(block.to_vec()));
    out
}

fn record(block: &[u8]) -> FrameRecord {
    FrameRecord::decode(block).expect("a record")
}

fn entries(block: &[u8]) -> Vec<Entry> {
    decode_block(block.get(FRAME_RECORD_BYTES..).expect("attribution"))
        .expect("an attribution block")
        .0
}

/// The records of turns that made no frame.
fn unframed(blocks: &[Vec<u8>]) -> Vec<Vec<u8>> {
    blocks.iter().filter(|b| record(b).commit == 0).cloned().collect()
}

fn timers_mail(block: &[u8]) -> u64 {
    u64::from(record(block).time(UiTime::TimersMail))
}

/// The one no-frame record: 60 ms of timers and mail, over budget once the
/// worker finishes it unshown, its delivery of `op` at a site under `named`.
fn assert_one_long_turn(blocks: &[Vec<u8>], op: Op, kind: CauseKind, named: &str) {
    let mut unframed = unframed(blocks);
    assert_eq!(unframed.len(), 1, "one record of the turn that made no frame");
    let block = unframed.first_mut().expect("one");
    assert!(timers_mail(block) >= 60 * MS, "timers and mail {}", timers_mail(block));
    assert_ne!(Joiner::default().unshown(block) & OVER_BUDGET, 0, "over budget");
    let attribution = entries(block);
    let delivery = attribution.iter().find(|e| e.key.op == op);
    let delivery = delivery.unwrap_or_else(|| panic!("a {op:?} entry in {attribution:?}"));
    assert_eq!(delivery.key.why.kind(), kind);
    assert!(
        site_labelled(delivery.key.site, named),
        "charged where it ran: {}",
        site_path(delivery.key.site)
    );
    assert!(delivery.self_ns >= 60 * MS, "timed: {}", delivery.self_ns);
}

#[test]
fn timer_span_r2_a_long_timer_that_changes_nothing_ends_one_unshown_record() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = scenario(|| {
        once::component(|| {
            crate::clock::after(Duration::from_millis(10), || spend(60));
            div().size(px(10.0))
        })
        .named("Ticker")
    });
    blocks(&mut feed);
    s.wait(Duration::from_millis(20));
    assert_one_long_turn(&blocks(&mut feed), Op::TimerRun, CauseKind::Timer, "Ticker");
    let frame = s.frame("after").unwrap();
    assert_eq!(
        frame.record.record.time(UiTime::TimersMail),
        0,
        "the turn's time is charged once"
    );
}

#[test]
fn timer_span_r2_a_long_mail_answer_that_changes_nothing_ends_one_unshown_record() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let sender = Rc::new(RefCell::new(None));
    let keep = Rc::clone(&sender);
    let mut s = scenario(move || {
        let keep = Rc::clone(&keep);
        once::component(move || {
            *keep.borrow_mut() = Some(crate::mailbox::mailbox(|_: u32| spend(60)));
            div().size(px(10.0))
        })
        .named("Inbox")
    });
    blocks(&mut feed);
    sender.borrow().as_ref().unwrap().send(1).unwrap();
    // The frame delivers what arrived in a turn of its own first.
    let frame = s.frame("mail").unwrap();
    let blocks = blocks(&mut feed);
    assert_one_long_turn(&blocks, Op::MailAnswer, CauseKind::Mail, "Inbox");
    assert_eq!(blocks.len(), 2, "the turn's record and the frame's");
    assert_eq!(frame.record.record.time(UiTime::TimersMail), 0, "charged once");
}

/// R1: a delivery that changes the screen is the next frame's work.
#[test]
fn timer_span_r1_a_timer_that_changes_the_screen_is_its_frames_time() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let shown = Signal::labeled("shown", 0_u32);
    let mut s = scenario(move || {
        once::component(move || {
            crate::clock::after(Duration::from_millis(10), move || {
                spend(70);
                shown.update(|v| *v = v.saturating_add(1));
            });
            crate::text_bound(move || shown.get().to_string())
        })
        .named("Clock")
    });
    blocks(&mut feed);
    s.wait(Duration::from_millis(20));
    assert!(blocks(&mut feed).is_empty(), "no record before its frame");
    let frame = s.frame("tick").unwrap();
    assert_eq!(u64::from(frame.record.record.time(UiTime::TimersMail)), 70 * MS);
    let timers: Vec<Entry> = frame
        .record
        .entries
        .iter()
        .filter(|e| e.key.op == Op::TimerRun)
        .copied()
        .collect();
    assert_eq!(timers.len(), 1, "{timers:?}");
    assert!(timers.iter().all(|e| site_labelled(e.key.site, "Clock")));
    assert!(unframed(&blocks(&mut feed)).is_empty());
}

/// Class 20: idle timers that change nothing never add up toward a later
/// frame's budget (GPUI's zed#65057: idle wake-ups summed into a budget).
#[test]
fn timer_span_class20_short_idle_timers_never_add_up() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let idle = Signal::labeled("unread", 0_u32);
    let mut s = scenario(|| text("idle"));
    blocks(&mut feed);
    for _ in 0..12 {
        s.act("arm", || {
            crate::clock::after(Duration::from_millis(1), move || {
                spend(10);
                idle.update(|v| *v = v.saturating_add(1));
            });
        });
        s.wait(Duration::from_millis(2));
    }
    assert!(blocks(&mut feed).is_empty(), "no turn reached the floor");
    let frame = s.frame("later").unwrap();
    assert_eq!(frame.record.record.time(UiTime::TimersMail), 0);
    let mut drained = blocks(&mut feed);
    assert_eq!(drained.len(), 1);
    let block = drained.first_mut().unwrap();
    assert_eq!(Joiner::default().unshown(block) & OVER_BUDGET, 0, "silent");
}

/// Class 1: a long timer that panics still closes its span and ends its
/// turn's record.
#[test]
fn timer_span_class1_a_panicking_long_timer_still_ends_its_record() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = scenario(|| {
        once::component(|| {
            crate::clock::after(Duration::from_millis(10), || {
                spend(60);
                panic!("a timer that fails");
            });
            div().size(px(10.0))
        })
        .named("Failing")
    });
    blocks(&mut feed);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.wait(Duration::from_millis(20))));
    assert!(failed.is_err(), "the turn raises the timer's panic");
    assert_eq!(depth(), 0, "no span left open");
    assert_one_long_turn(&blocks(&mut feed), Op::TimerRun, CauseKind::Timer, "Failing");
}

/// Per drawn frame, whether it is judged late for the inputs it names, had
/// each come 557 ms before it was shown.
fn late_frames(feed: &mut crate::profile::Feed) -> Vec<bool> {
    use crate::observe::{InputKind, PresentInput};
    use crate::profile::record::{PRESENT_RECORD_BYTES, PresentRecord};
    let mut late = Vec::new();
    feed.drain(|block, handled| {
        let commit = record(block).commit;
        if commit == 0 {
            return;
        }
        let mut present = [0; PRESENT_RECORD_BYTES];
        PresentRecord {
            commit,
            shown_ns: 558 * MS,
            target_ns: 558 * MS,
            ..Default::default()
        }
        .encode(&mut present);
        let came: Vec<PresentInput> = handled
            .seqs
            .iter()
            .map(|&input_seq| PresentInput {
                input_seq,
                arrival_ns: MS,
                kind: InputKind::Key,
            })
            .collect();
        let shows = crate::profile::Shows::new(&came, 16 * MS, None);
        let bits = Joiner::default().join(&mut block.to_vec(), &present, &shows, handled);
        late.push(bits.expect("shown") & INPUT_LATENCY != 0);
    });
    late
}

/// Issue 1246: a key that draws nothing, then a caret's blink half a second
/// later. The blink's frame does not answer the key.
#[test]
fn an_input_that_draws_nothing_is_not_the_next_frames() {
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let caret = Signal::labeled("caret", false);
    let mut s = scenario(move || crate::text_bound(move || caret.get().to_string()));
    s.act("arm", || {
        crate::clock::after(Duration::from_millis(500), move || caret.set(true));
    });
    blocks(&mut feed);
    s.send(crate::window::Input::Key(crate::KeyEvent::for_test(
        crate::Key::Character("x".into()),
        None,
        crate::Modifiers::default(),
    )));
    s.wait(Duration::from_millis(500));
    s.frame("blink").unwrap();
    assert_eq!(late_frames(&mut feed), [false]);
}

/// The other side of issue 1246: a click whose frame comes late is late,
/// though a key that drew nothing and an idle timer ran in between.
#[test]
fn an_input_whose_frame_is_delayed_is_still_that_frames() {
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let open = Signal::labeled("open", false);
    let mut s = scenario(move || {
        div()
            .size(px(100.0))
            .on_click(move |_| open.set(true))
            .child(crate::text_bound(move || open.get().to_string()))
    });
    s.act("arm", || {
        crate::clock::after(Duration::from_millis(100), || {});
    });
    blocks(&mut feed);
    s.send(crate::window::Input::MouseDown { x: 5.0, y: 5.0 });
    s.send(crate::window::Input::MouseUp { x: 5.0, y: 5.0 });
    s.send(crate::window::Input::Key(crate::KeyEvent::for_test(
        crate::Key::Character("x".into()),
        None,
        crate::Modifiers::default(),
    )));
    s.wait(Duration::from_millis(500));
    s.frame("opened").unwrap();
    assert_eq!(late_frames(&mut feed), [true]);
}

/// Class 2: a timer that runs the timers due inside itself is one
/// delivery's time, its nested one timed as its own op within it.
#[test]
fn timer_span_class2_a_nested_delivery_is_timed_once() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = scenario(|| {
        once::component(|| {
            crate::clock::after(Duration::from_millis(10), || {
                spend(30);
                crate::clock::run_due_timers();
            });
            crate::clock::after(Duration::from_millis(10), || spend(30));
            div().size(px(10.0))
        })
        .named("Nested")
    });
    blocks(&mut feed);
    s.wait(Duration::from_millis(20));
    let drained = blocks(&mut feed);
    let unframed = unframed(&drained);
    assert_eq!(unframed.len(), 1);
    let block = unframed.first().unwrap();
    assert_eq!(timers_mail(block), 60 * MS, "the outer delivery's time, once");
    let runs: u32 = entries(block)
        .iter()
        .filter(|e| e.key.op == Op::TimerRun)
        .map(|e| e.count)
        .sum();
    assert_eq!(runs, 2);
}

/// Class 16: a timer set in one window, run in another window's turn, ends
/// a record of its own window, never of the window whose turn ran it.
#[test]
fn timer_span_class16_another_windows_timer_ends_its_own_record() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut a = scenario(|| text("a"));
    let mut b = scenario(|| text("b"));
    a.act("name", || crate::profile::page("window a"));
    b.act("arm", || {
        crate::profile::page("window b");
        crate::clock::after(Duration::from_millis(10), || spend(60));
    });
    let b_id = b.read(|| crate::focus::window_id().get());
    blocks(&mut feed);
    a.wait(Duration::from_millis(20));
    let unframed = unframed(&blocks(&mut feed));
    assert_eq!(unframed.len(), 1);
    let r = record(unframed.first().unwrap());
    assert_ne!(b_id, 0);
    assert_eq!(
        super::page_name(r.page),
        Some(super::super::site::PageName::Named("window b")),
        "what window b gathered, not window a"
    );
    let frame = a.frame("a").unwrap();
    assert_eq!(frame.record.record.time(UiTime::TimersMail), 0);
    assert_ne!(r.window, frame.record.record.window, "not window a's number");
    let frame = b.frame("b").unwrap();
    assert_eq!(frame.record.record.time(UiTime::TimersMail), 0, "charged once");
    // The record names its window as a frame's does (`app::end_profile`, issue 927).
    assert_eq!(r.window, frame.record.record.window);
}

// ── review r1 regressions (docs/m10/review-timer-span-r1-findings.md) ────

fn window_page(block: &[u8]) -> Option<super::super::site::PageName> {
    super::page_name(record(block).page)
}

/// Codex 1 (D3): the floor is on the window's whole UI time in the turn,
/// not only on its deliveries': a no-op timer, then 75 ms of other work.
#[test]
fn timer_span_r1_codex1_a_long_turn_with_a_short_delivery_ends_one_record() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = scenario(|| text("idle"));
    blocks(&mut feed);
    s.act("long turn", || {
        crate::clock::after(Duration::ZERO, || {});
        assert!(crate::clock::run_due_timers());
        spend(75);
    });
    let mut unframed = unframed(&blocks(&mut feed));
    assert_eq!(unframed.len(), 1, "the long turn ends one record");
    let block = unframed.first_mut().unwrap();
    assert_eq!(record(block).ui_work_ns(), 75 * MS, "the turn's whole UI time");
    assert_ne!(Joiner::default().unshown(block) & OVER_BUDGET, 0);
}

/// Codex 2, Claude C3 (D2): window B's timer run inside window A's timer is
/// B's work, charged to B, never lost.
#[test]
fn timer_span_r1_codex2_a_nested_timer_of_another_window_is_charged_to_it() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut a = scenario(|| text("a"));
    let mut b = scenario(|| text("b"));
    a.act("arm", || {
        crate::profile::page("window a");
        crate::clock::after(Duration::ZERO, || {
            spend(5);
            crate::clock::run_due_timers();
        });
    });
    b.act("arm", || {
        crate::profile::page("window b");
        crate::clock::after(Duration::ZERO, || spend(75));
    });
    blocks(&mut feed);
    a.act("deliver", || {
        crate::clock::run_due_timers();
    });
    let unframed = unframed(&blocks(&mut feed));
    assert_eq!(unframed.len(), 1, "B's long timer ends one record");
    let block = unframed.first().unwrap();
    assert_eq!(
        window_page(block),
        Some(super::super::site::PageName::Named("window b"))
    );
    assert_eq!(timers_mail(block), 75 * MS, "B's own time, once");
    // A's own 5 ms changed nothing and stayed under the floor: let go.
    let a_frame = a.frame("a").unwrap();
    assert_eq!(a_frame.record.record.time(UiTime::TimersMail), 0, "never B's time");
}

/// Codex 3, Claude C2 (D1): a frame pending in window A does not keep
/// window B's long no-op timer from ending B's record.
#[test]
fn timer_span_r1_codex3_a_dirty_window_leaves_another_windows_long_turn_recorded() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let shown = Signal::labeled("shown", false);
    let mut a = scenario(move || crate::text_bound(move || shown.get().to_string()));
    let mut b = scenario(|| text("b"));
    b.act("arm", || {
        crate::profile::page("window b");
        crate::clock::after(Duration::ZERO, || spend(75));
    });
    blocks(&mut feed);
    a.act("dirty A", || {
        shown.set(true);
        assert!(crate::clock::run_due_timers());
    });
    let unframed = unframed(&blocks(&mut feed));
    assert_eq!(unframed.len(), 1, "B is idle while A needs a frame");
    assert_eq!(
        window_page(unframed.first().unwrap()),
        Some(super::super::site::PageName::Named("window b"))
    );
    let b_frame = b.frame("b").unwrap();
    assert_eq!(b_frame.record.record.time(UiTime::TimersMail), 0, "charged once");
}

/// Codex 4 (D2): a timer an input handler drains is the input's time, not
/// also the timers': a window's UI time never exceeds the time that passed.
/// Real time, as the reviewer ran it: the input's routing reads it too.
#[test]
fn timer_span_r1_codex4_a_timer_drained_by_an_input_is_charged_once() {
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = scenario(|| {
        div().size(px(100.0)).on_click(|_| {
            crate::clock::after(Duration::ZERO, || std::thread::sleep(Duration::from_millis(75)));
            assert!(crate::clock::run_due_timers());
        })
    });
    blocks(&mut feed);
    let start = std::time::Instant::now();
    s.click(10.0, 10.0);
    s.frame("after click").unwrap();
    let elapsed = u64::try_from(start.elapsed().as_nanos()).unwrap();
    let charged: u64 = blocks(&mut feed)
        .iter()
        .map(|b| {
            let r = record(b);
            u64::from(r.time(UiTime::Input)).saturating_add(u64::from(r.time(UiTime::TimersMail)))
        })
        .sum();
    assert!(charged >= 75 * MS, "the timer's time is charged: {charged}");
    assert!(charged <= elapsed, "{charged} ns of input and timers in {elapsed} ns");
}

/// Claude C1 (D1): a frame stays pending across turns after the engine took
/// its due mark: a click, then a 60 ms timer before the frame that shows
/// the click. The frame keeps the click (its input, its cause) and the
/// timer's time; no record of its own takes them.
#[test]
fn timer_span_r1_claude1_a_frame_pending_across_turns_keeps_its_input() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let clicks = Signal::labeled("clicks", 0_u32);
    let mut s = scenario(move || {
        div()
            .size(px(100.0))
            .on_click(move |_| clicks.update(|n| *n = n.saturating_add(1)))
            .child(crate::text_bound(move || clicks.get().to_string()))
    });
    s.act("arm", || {
        crate::clock::after(Duration::from_millis(10), || spend(60));
    });
    blocks(&mut feed);
    s.click(10.0, 10.0);
    // As the live loop does: the engine's due mark is taken after the turn.
    take_due_mark();
    s.wait(Duration::from_millis(20));
    take_due_mark();
    let frame = s.frame("shows the click").unwrap();
    let drained = blocks(&mut feed);
    assert!(unframed(&drained).is_empty(), "no record took the pending frame's work");
    let r = frame.record.record;
    assert!(r.inputs >= 1, "the click is the frame's: {}", r.inputs);
    assert_ne!(r.cause_bits & CauseKind::Input.bit(), 0);
    assert_eq!(r.detectors & 1, 0, "not a steady redraw");
    assert_eq!(u64::from(r.time(UiTime::TimersMail)), 60 * MS);
}

/// Codex 5, Claude C4 (D4): every record has its own number: a turn's
/// record between two frames takes the next one, and the frames after it
/// go on from there, so (window, frame) is unique and contiguous.
#[test]
fn timer_span_r1_codex5_every_record_has_its_own_number() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = scenario(|| {
        once::component(|| {
            crate::clock::after(Duration::from_millis(10), || spend(60));
            div().size(px(10.0))
        })
    });
    s.frame("before").unwrap();
    s.wait(Duration::from_millis(20));
    s.frame("after").unwrap();
    s.frame("later").unwrap();
    let numbers: Vec<(u16, u64, u64)> = blocks(&mut feed)
        .iter()
        .map(|b| {
            let r = record(b);
            (r.window, r.frame, r.commit)
        })
        .collect();
    assert!(numbers.iter().any(|n| n.2 == 0), "a turn's record: {numbers:?}");
    for pair in numbers.windows(2) {
        let [(w0, f0, _), (w1, f1, _)] = pair else {
            unreachable!()
        };
        assert_eq!(w0, w1);
        assert_eq!(f0.saturating_add(1), *f1, "contiguous and unique: {numbers:?}");
    }
}

/// D1: a control node's source written in a timer marks its instance, and
/// the mark makes a frame due in the instance's window: the timer's time
/// is that frame's, no record of its own.
#[test]
fn timer_span_r1_a_marked_instance_makes_its_windows_frame_due() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let which = Signal::labeled("which", false);
    let mut s = scenario(move || {
        crate::component::dynamic_view(move || which.get(), |on: &bool| text(if *on { "on" } else { "off" }))
    });
    s.act("arm", || {
        crate::clock::after(Duration::from_millis(1), move || {
            spend(60);
            which.set(true);
        });
    });
    blocks(&mut feed);
    s.wait(Duration::from_millis(2));
    take_due_mark();
    assert!(unframed(&blocks(&mut feed)).is_empty(), "the frame due has the timer");
    let frame = s.frame("shows it").unwrap();
    assert_eq!(u64::from(frame.record.record.time(UiTime::TimersMail)), 60 * MS);
}

/// NIT (D4): the profile switched off and on again drops what it gathered,
/// not the window's record numbers: a turn's record after it is numbered
/// past every record before it.
#[test]
fn timer_span_r1_nit_numbers_go_on_across_off_and_on() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = scenario(|| text("idle"));
    s.frame("more").unwrap();
    let long_turn = |s: &mut crate::Scenario| {
        s.act("arm", || {
            crate::clock::after(Duration::from_millis(1), || spend(60));
        });
        s.wait(Duration::from_millis(2));
    };
    long_turn(&mut s);
    let before: Vec<u64> = blocks(&mut feed).iter().map(|b| record(b).frame).collect();
    super::set_on(false);
    super::set_on(true);
    long_turn(&mut s);
    let after = unframed(&blocks(&mut feed));
    assert_eq!(after.len(), 1);
    let last = before.iter().copied().max().unwrap();
    assert!(
        record(after.first().unwrap()).frame > last,
        "{before:?} then {}",
        record(after.first().unwrap()).frame
    );
}

/// Plausible (Claude): a window closed inside its own timer. Its time goes
/// with it; nothing is charged to the window whose turn ran the timer, and
/// no span stays open.
#[test]
fn timer_span_r1_a_window_closed_in_its_own_timer_charges_no_other_window() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut a = scenario(|| text("a"));
    let mut b = scenario(|| text("b"));
    let b_salt = b.read(|| crate::focus::window_id().get());
    b.act("arm", || {
        crate::clock::after(Duration::ZERO, move || {
            spend(60);
            super::window_gone(b_salt);
        });
    });
    blocks(&mut feed);
    a.act("deliver", || {
        crate::clock::run_due_timers();
    });
    assert_eq!(depth(), 0, "no span left open");
    let drained = blocks(&mut feed);
    assert!(drained.iter().all(|b| timers_mail(b) == 0), "no other window took it");
    let frame = a.frame("a").unwrap();
    assert_eq!(frame.record.record.time(UiTime::TimersMail), 0);
}

/// A window whose box drains a 75 ms timer from its hover handler as the
/// pointer comes over it.
fn hover_drains_a_timer() -> crate::Scenario {
    scenario(|| {
        div().size(px(40.0)).on_hover(|over| {
            if over {
                crate::clock::after(Duration::ZERO, || spend(75));
                assert!(crate::clock::run_due_timers());
            }
        })
    })
}

/// The frame after a turn whose redraw only the pipeline knew of carries
/// the turn's 75 ms timer as `time` (an input's own, D2, else timers and
/// mail), and no record of its own took it.
fn assert_the_frame_carries_the_timer(s: &mut crate::Scenario, feed: &mut crate::profile::Feed, time: UiTime) {
    let frame = s.frame("redrawn").unwrap();
    let drained = blocks(feed);
    let turns: Vec<(u64, u64)> = unframed(&drained)
        .iter()
        .map(|b| {
            let r = record(b);
            let ms = u64::from(r.time(UiTime::Input)).saturating_add(u64::from(r.time(UiTime::TimersMail))) / MS;
            (r.commit, ms)
        })
        .collect();
    assert!(turns.is_empty(), "no record of the turn's own, (commit, ms): {turns:?}");
    let carried = u64::from(frame.record.record.time(time));
    assert!(carried >= 75 * MS, "the frame carries the timer as {time:?}: {carried}");
}

/// TIMER-SPAN-REDRAW (D337, issue 943; Codex r2 repro): a rehover whose
/// hover handler drains a 75 ms timer asks a frame (the hover boundary
/// moved), which only the pipeline knew of: the frame is due in the
/// profile too, so that frame carries the timer, not a commit-0 record.
#[test]
fn timer_span_redraw_a_rehover_that_drains_a_timer_makes_its_frame_due() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = hover_drains_a_timer();
    // The pointer comes to rest where the frame it came under showed
    // nothing: hover is worked out again in the frame on screen.
    let empty = crate::compositor::Shown::Frame(std::sync::Arc::new(crate::compositor::Presented::default()));
    s.send_shown(crate::window::Input::PointerMoved { x: 10.0, y: 10.0 }, empty);
    blocks(&mut feed);
    let shown = s.shown();
    assert!(s.pipeline_mut().converge(&shown), "the hover moved: a frame follows");
    assert_the_frame_carries_the_timer(&mut s, &mut feed, UiTime::TimersMail);
}

/// Class 1: a hover handler that drains the timer and then panics leaves
/// the same answer: the hover moved, its frame is due and carries the timer.
#[test]
fn timer_span_redraw_class1_a_panicking_rehover_handler_still_makes_its_frame_due() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = scenario(|| {
        div().size(px(40.0)).on_hover(|over| {
            if over {
                crate::clock::after(Duration::ZERO, || spend(75));
                crate::clock::run_due_timers();
                panic!("a hover handler fails");
            }
        })
    });
    let empty = crate::compositor::Shown::Frame(std::sync::Arc::new(crate::compositor::Presented::default()));
    s.send_shown(crate::window::Input::PointerMoved { x: 10.0, y: 10.0 }, empty);
    blocks(&mut feed);
    let shown = s.shown();
    let pipeline = s.pipeline_mut();
    let turn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pipeline.converge(&shown)));
    assert!(turn.is_err(), "the turn goes on with the handler's panic");
    assert_eq!(depth(), 0, "no span left open");
    assert_the_frame_carries_the_timer(&mut s, &mut feed, UiTime::TimersMail);
}

/// The same for input whose only redraw is the engine's own state (a hover
/// boundary: no signal written), the exit a press at a held scroll edge
/// takes too (`cancel_held_scroll`'s `Outcome::redraw`).
#[test]
fn timer_span_redraw_an_input_whose_redraw_is_engine_state_makes_its_frame_due() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let mut s = hover_drains_a_timer();
    blocks(&mut feed);
    let out = s.send(crate::window::Input::PointerMoved { x: 10.0, y: 10.0 });
    assert!(out.redraw, "the hover moved: a frame follows");
    assert_the_frame_carries_the_timer(&mut s, &mut feed, UiTime::Input);
}

/// Motion: a frame that asks for the next (a layout transition running,
/// `clock::request_frame`) leaves that frame due, so a 60 ms timer that
/// changes nothing before it is that frame's, not a commit-0 record.
#[test]
fn timer_span_redraw_a_running_motion_keeps_the_next_frame_due() {
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let wide = Signal::labeled("wide", false);
    let mut s = scenario(move || {
        div()
            .transition(crate::motion::Properties::ALL)
            .width(move || px(if wide.get() { 100.0 } else { 10.0 }))
            .height(px(10.0))
    });
    s.play_motion();
    s.act("widen", || wide.set(true));
    s.frame("moves").unwrap();
    s.act("arm", || {
        crate::clock::after(Duration::ZERO, || spend(60));
    });
    take_due_mark();
    blocks(&mut feed);
    s.act("deliver", || {
        assert!(crate::clock::run_due_timers());
    });
    take_due_mark();
    let frame = s.frame("moves on").unwrap();
    let drained = blocks(&mut feed);
    let turns: Vec<u64> = unframed(&drained).iter().map(|b| timers_mail(b) / MS).collect();
    assert!(turns.is_empty(), "no record of the turn's own: {turns:?}");
    assert_eq!(u64::from(frame.record.record.time(UiTime::TimersMail)), 60 * MS);
}

/// A live (unscripted) window whose box fades over 30 ms in a motion the
/// compositor runs alone, waited out to its end in real time with a 75 ms
/// timer due; `run` then runs that timer as the live loop's UI thread
/// does, in a turn sampled now. The frame that lays out the fade's end
/// must carry the timer: no record of the turn's own (Codex r1, class 26:
/// the turn's end heard only `dirty || animating`, and the motion's end
/// was decided after it).
fn assert_a_composited_end_is_due_before(run: impl FnOnce(&mut crate::app::Pipeline)) {
    use crate::compositor::{Headless, MainFrame};
    let _clock = FakeClock::install();
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let fade = Signal::new(false);
    let mut p = crate::app::Pipeline::new(
        move || {
            div()
                .size(px(40.0))
                .duration_ms(30.0)
                .transition(crate::motion::Properties::OPACITY)
                .opacity(move || if fade.get() { 0.2 } else { 1.0 })
        },
        false,
    );
    let gpu = crate::gpu::GpuRenderer::headless().expect("a renderer");
    let mut h = Headless::new(gpu, crate::text::Glyphs::for_os(), false);
    let mut report = Default::default();
    let mut draw = |p: &mut crate::app::Pipeline| {
        p.draw_with(
            &mut h,
            MainFrame::at(crate::clock::current_nanos()),
            (64, 64),
            1.0,
            &mut report,
        );
    };
    draw(&mut p);
    p.act("fade", || fade.set(true));
    draw(&mut p);
    assert!(!crate::clock::scripted(), "real time");
    let end = p.motion().wake_at().expect("the compositor runs the fade");
    std::thread::sleep(crate::clock::instant_of(end).saturating_duration_since(std::time::Instant::now()));
    p.act("arm", || {
        crate::clock::after(Duration::ZERO, || spend(75));
    });
    blocks(&mut feed);
    {
        let _turn = crate::clock::Turn::at(std::time::Instant::now());
        run(&mut p);
    }
    draw(&mut p);
    let rows: Vec<(u64, u64)> = blocks(&mut feed)
        .iter()
        .map(|b| (record(b).commit, timers_mail(b) / MS))
        .collect();
    assert!(
        matches!(rows.as_slice(), [(commit, 75)] if *commit != 0),
        "one record, the fade's last frame, carries the timer, (commit, ms): {rows:?}"
    );
}

/// The live loop's idle: it drains the timer, and its `Wake` asks the frame.
#[test]
fn timer_span_redraw_a_composited_motion_end_is_due_before_the_idle_timer_turn() {
    assert_a_composited_end_is_due_before(|p| {
        assert!(p.idle().redraw, "the fade ended: a frame is due");
    });
}

/// An input's turn start drains the timer (`window::start_ui_turn`), before
/// the loop idles again.
#[test]
fn timer_span_redraw_a_composited_motion_end_is_due_before_an_inputs_timer_turn() {
    assert_a_composited_end_is_due_before(|p| {
        assert!(p.drain_timers(), "the timer ran");
    });
}

/// The generated script's windows, by the page each names.
const PAGES: [&str; 2] = ["window a", "window b"];

/// One timer of a generated step: its window, how long it runs, whether it
/// changes what its window shows, and whether it runs the timers due with
/// it inside itself (the other window's too: a nested cross-window run).
#[derive(Clone, Copy, Debug)]
struct Delivery {
    window: usize,
    ms: u64,
    visible: bool,
    nests: bool,
}

/// One generated step.
#[derive(Clone, Debug)]
enum Step {
    /// The window draws a frame.
    Frame(usize),
    /// Timers, each armed in its window, run in one turn of the window.
    Timers(usize, Vec<Delivery>),
    /// A click in the window whose handler runs `ms`, changes the screen
    /// when `visible`, then runs `nested` (due now) inside itself.
    Click {
        window: usize,
        ms: u64,
        visible: bool,
        nested: Vec<Delivery>,
    },
    /// A redraw only the pipeline knows of (TIMER-SPAN-REDRAW, D337): the
    /// pointer, resting over the window's box, comes under a frame that
    /// showed nothing (hover leaves the box), then hover is worked out
    /// again in the frame on screen (a rehover: hover comes back), whose
    /// handler runs `nested` (due now) inside itself.
    Rehover { window: usize, nested: Vec<Delivery> },
    /// A fade the compositor runs alone (TIMER-SPAN-REDRAW D1): the
    /// window's box fades and draws its first frame, the clock reaches the
    /// fade's end, and the window idles as the live loop does, running
    /// `nested` (due now) in its timer turn: the end is a frame only the
    /// pipeline knows of, due before that turn runs.
    MotionEnds { window: usize, nested: Vec<Delivery> },
}

/// A record's input and timers-and-mail time, ns.
type Times = (u64, u64);

/// The referee, from the script alone (it reads nothing of `wire`): per
/// window, whether a frame is due (a level, until the window draws) and
/// the input and timers-and-mail time its next frame carries. Each handler
/// is charged to its own window, once: a timer run inside a click of its
/// own window is the click's, one of the other window is that window's
/// timers. A window's share of a turn it handled something in goes to its
/// next frame when one is due; else it is a record of its own at 50 ms or
/// more, and let go below. A frame is due after a press (its pressed state
/// shows: the engine's, no signal written) and after hover moves on or
/// off the box (a rehover too), as after a visible change, and once a
/// composited fade reaches its end (before the turn that idles past it).
#[derive(Default)]
struct Referee {
    due: [bool; PAGES.len()],
    pending: [Times; PAGES.len()],
}

/// Charge window `w` a handler's `input` and `mail` ns in a turn.
fn share(shares: &mut [Option<Times>; PAGES.len()], w: usize, input: u64, mail: u64) {
    if let Some(s) = shares.get_mut(w) {
        let (i, m) = s.unwrap_or_default();
        *s = Some((i.saturating_add(input), m.saturating_add(mail)));
    }
}

impl Referee {
    /// The records a step that draws no frame ends, (window, times), and
    /// the time the step spent.
    fn turn(&mut self, step: &Step) -> (Vec<(usize, Times)>, u64) {
        let mut shares = [None; PAGES.len()];
        let (clicked, timers) = match step {
            Step::Frame(_) => return (Vec::new(), 0),
            Step::Timers(_, timers) => (None, timers),
            Step::Click { window, ms, nested, .. } => {
                share(&mut shares, *window, ms.saturating_mul(MS), 0);
                // A press redraws, whatever its handler wrote.
                self.due[*window] = true;
                (Some(*window), nested)
            }
            Step::Rehover { window, nested } | Step::MotionEnds { window, nested } => {
                // Hover left the box and came back, or the fade ended: a
                // frame is due, before what runs. Neither routes input:
                // what runs is timers.
                self.due[*window] = true;
                (None, nested)
            }
        };
        for d in timers {
            let ns = d.ms.saturating_mul(MS);
            if clicked == Some(d.window) {
                share(&mut shares, d.window, ns, 0);
            } else {
                share(&mut shares, d.window, 0, ns);
            }
            self.due[d.window] |= d.visible;
        }
        let mut records = Vec::new();
        let mut spent = 0_u64;
        for (w, s) in shares.iter().enumerate() {
            let Some((input, mail)) = *s else { continue };
            let total = input.saturating_add(mail);
            spent = spent.saturating_add(total);
            if self.due[w] {
                let p = &mut self.pending[w];
                *p = (p.0.saturating_add(input), p.1.saturating_add(mail));
            } else if total >= LONG {
                records.push((w, (input, mail)));
            }
        }
        (records, spent)
    }

    /// Window `w`'s box was written to fade: a visible change, no time.
    fn fade(&mut self, w: usize) {
        self.due[w] = true;
    }

    /// What window `w`'s frame carries.
    fn frame(&mut self, w: usize) -> Times {
        self.due[w] = false;
        std::mem::take(&mut self.pending[w])
    }
}

/// The floor a turn's record needs (`detect::LONG_FRAME_NS`, restated).
const LONG: u64 = 50 * MS;

/// A number below `n` from `next`.
fn roll(next: &mut dyn FnMut() -> u64, n: u64) -> u64 {
    next().checked_rem(n).unwrap_or(0)
}

/// Up to `most` timers from `next`.
fn deliveries(most: u64, next: &mut dyn FnMut() -> u64) -> Vec<Delivery> {
    let count = roll(next, most.saturating_add(1));
    (0..count)
        .map(|_| Delivery {
            window: usize::from(roll(next, 2) == 1),
            ms: roll(next, 40),
            visible: roll(next, 5) == 0,
            nests: roll(next, 3) == 0,
        })
        .collect()
}

/// The next step of a script from `next`.
fn generate(next: &mut dyn FnMut() -> u64) -> Step {
    let window = usize::from(roll(next, 2) == 1);
    match roll(next, 10) {
        0 | 1 => Step::Frame(window),
        8 => Step::Rehover {
            window,
            nested: deliveries(2, next),
        },
        9 => Step::MotionEnds {
            window,
            nested: deliveries(2, next),
        },
        2..=4 => {
            let mut timers = deliveries(2, next);
            if timers.is_empty() {
                timers.push(Delivery {
                    window,
                    ms: roll(next, 60),
                    visible: false,
                    nests: false,
                });
            }
            Step::Timers(window, timers)
        }
        _ => Step::Click {
            window,
            ms: roll(next, 60),
            visible: roll(next, 4) == 0,
            nested: deliveries(2, next),
        },
    }
}

/// Arm `d` in its window, due `after` from now.
fn arm(s: &mut crate::Scenario, d: Delivery, after: Duration, shown: Signal<u32>, unread: Signal<u32>) {
    s.act("arm", move || {
        crate::clock::after(after, move || {
            spend(d.ms);
            if d.visible {
                shown.update(|v| *v = v.saturating_add(1));
            } else {
                unread.update(|v| *v = v.saturating_add(1));
            }
            if d.nests {
                crate::clock::run_due_timers();
            }
        });
    });
}

/// Window `s` draws a frame: what it carries, its one record drained.
fn draw(s: &mut crate::Scenario, feed: &mut crate::profile::Feed, why: &str) -> Times {
    let report = s.frame("frame").unwrap();
    let r = report.record.record;
    assert_eq!(blocks(feed).len(), 1, "{why}: one frame record");
    (u64::from(r.time(UiTime::Input)), u64::from(r.time(UiTime::TimersMail)))
}

/// How the live path is broken for the referee to catch, if it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Broken {
    /// Not broken.
    No,
    /// Short turns that changed nothing keep their time (zed#65057's bug).
    KeepsIdleTime,
    /// A composited motion's end is decided after the idle timer turn
    /// (TIMER-SPAN-REDRAW D1 reverted, Codex r1).
    DecidesLate,
}

/// The seeded generator (D334, review r1): two windows; steps of timers
/// (armed in either window, run in one turn of either, some running the
/// rest nested inside themselves, across windows), clicks (their handler's
/// own time, a screen change, timers of either window run inside it),
/// rehovers (a redraw only the pipeline knows of, timers of either window
/// run inside the hover handler; D337), composited fades that end before
/// an idle timer turn (D337 r2) and frames of either window, the engine's
/// due mark taken after every turn as the live loop does, so frames stay
/// due across turns. Every step's records are judged against [`Referee`],
/// and the time charged never exceeds the time spent (each nanosecond
/// once, D2). A `broken` live path must disagree with the referee.
/// Returns whether every step agreed.
fn seeded_turns(broken: Broken, seeds: u64, steps: usize) -> bool {
    let _clock = FakeClock::install();
    super::keep_idle_mail(broken == Broken::KeepsIdleTime);
    let (sink, mut feed) = crate::profile::pool();
    sink.attach();
    let shown = [Signal::labeled("shown a", 0_u32), Signal::labeled("shown b", 0_u32)];
    let faded = [Signal::labeled("faded a", false), Signal::labeled("faded b", false)];
    let unread = Signal::labeled("unread", 0_u32);
    let clicks: [Rc<Cell<(u64, bool)>>; 2] = Default::default();
    let mut windows: Vec<crate::Scenario> = (0..PAGES.len())
        .map(|w| {
            let shown = shown[w];
            let faded = faded[w];
            let click = Rc::clone(&clicks[w]);
            let mut s = scenario(move || {
                let click = Rc::clone(&click);
                div()
                    .size(px(100.0))
                    .duration_ms(30.0)
                    .transition(crate::motion::Properties::OPACITY)
                    .opacity(move || if faded.get() { 0.2 } else { 1.0 })
                    .on_click(move |_| {
                        let (ms, visible) = click.get();
                        spend(ms);
                        if visible {
                            shown.update(|v| *v = v.saturating_add(1));
                        }
                        crate::clock::run_due_timers();
                    })
                    .on_hover(|over| {
                        if over {
                            crate::clock::run_due_timers();
                        }
                    })
                    .child(crate::text_bound(move || shown.get().to_string()))
            });
            s.act("name", || crate::profile::page(PAGES[w]));
            // The fade takes its time on the scenario's clock.
            s.play_motion();
            // The pointer rests over the target: a click changes no hover.
            s.hover(10.0, 10.0);
            s
        })
        .collect();
    crate::app::decide_late(broken == Broken::DecidesLate);
    let broken = broken != Broken::No;
    let mut agreed = true;
    let (mut spent, mut charged) = (0_u64, 0_u64);
    // What the run covered: turn records, frames that carried a turn's
    // time, steps whose handlers ran in both windows, rehovers, fades
    // ended before an idle timer turn that ran a timer.
    let (mut turn_records, mut carried, mut crossed, mut rehovers) = (0_usize, 0_usize, 0_usize, 0_usize);
    let mut ends = 0_usize;
    for seed in 1..=seeds {
        let mut random = seed;
        let mut next = move || {
            random = random
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            random.checked_shr(33).unwrap_or(0)
        };
        let mut referee = Referee::default();
        for s in &mut windows {
            s.frame("start").unwrap();
        }
        take_due_mark();
        blocks(&mut feed);
        for at in 0..steps {
            let step = generate(&mut next);
            let mut agree = |same: bool, what: &dyn Fn() -> String| {
                agreed &= same;
                assert!(broken || same, "seed {seed} step {at} {step:?}: {}", what());
            };
            if let Step::Frame(w) = step {
                let got = draw(&mut windows[w], &mut feed, &format!("seed {seed} step {at}"));
                let want = referee.frame(w);
                charged = charged.saturating_add(got.0.saturating_add(got.1));
                carried = carried.saturating_add(usize::from(got != (0, 0)));
                agree(got == want, &|| format!("frame {got:?} want {want:?}"));
                continue;
            }
            match &step {
                Step::Frame(_) => {}
                Step::Timers(x, timers) => {
                    crossed = crossed.saturating_add(usize::from(timers.iter().any(|d| d.window != *x)));
                    for d in timers {
                        arm(
                            &mut windows[d.window],
                            *d,
                            Duration::from_millis(1),
                            shown[d.window],
                            unread,
                        );
                    }
                    windows[*x].wait(Duration::from_millis(2));
                }
                Step::Click {
                    window,
                    ms,
                    visible,
                    nested,
                } => {
                    crossed = crossed.saturating_add(usize::from(nested.iter().any(|d| d.window != *window)));
                    for d in nested {
                        arm(&mut windows[d.window], *d, Duration::ZERO, shown[d.window], unread);
                    }
                    clicks[*window].set((*ms, *visible));
                    windows[*window].click(10.0, 10.0);
                }
                Step::Rehover { window, nested } => {
                    crossed = crossed.saturating_add(usize::from(nested.iter().any(|d| d.window != *window)));
                    for d in nested {
                        arm(&mut windows[d.window], *d, Duration::ZERO, shown[d.window], unread);
                    }
                    let s = &mut windows[*window];
                    let empty =
                        crate::compositor::Shown::Frame(std::sync::Arc::new(crate::compositor::Presented::default()));
                    s.send_shown(crate::window::Input::PointerMoved { x: 10.0, y: 10.0 }, empty);
                    let on_screen = s.shown();
                    assert!(
                        s.pipeline_mut().converge(&on_screen),
                        "seed {seed} step {at}: hover came back"
                    );
                    rehovers = rehovers.saturating_add(1);
                }
                Step::MotionEnds { window, nested } => {
                    let w = *window;
                    // The box fades (a visible change) and draws the
                    // fade's first frame: the compositor runs the rest.
                    let fade = faded[w];
                    windows[w].act("fade", move || fade.update(|v| *v = !*v));
                    take_due_mark();
                    referee.fade(w);
                    let got = draw(&mut windows[w], &mut feed, &format!("seed {seed} step {at}"));
                    let want = referee.frame(w);
                    charged = charged.saturating_add(got.0.saturating_add(got.1));
                    agree(got == want, &|| format!("the fade's first frame {got:?} want {want:?}"));
                    let end = windows[w].pipeline_mut().motion().wake_at();
                    let end = end.unwrap_or_else(|| panic!("seed {seed} step {at}: the compositor runs the fade"));
                    // The clock reaches the fade's end; then the timers
                    // are due, and the window idles as the live loop does.
                    windows[w].at(end);
                    crossed = crossed.saturating_add(usize::from(nested.iter().any(|d| d.window != w)));
                    for d in nested {
                        arm(&mut windows[d.window], *d, Duration::ZERO, shown[d.window], unread);
                    }
                    let wake = windows[w].pipeline_mut().idle();
                    assert!(wake.redraw, "seed {seed} step {at}: the fade ended, a frame is due");
                    ends = ends.saturating_add(usize::from(!nested.is_empty()));
                }
            }
            // As the live loop does after a turn.
            take_due_mark();
            let (want, step_spent) = referee.turn(&step);
            spent = spent.saturating_add(step_spent);
            let drained = blocks(&mut feed);
            let mut got: Vec<(usize, Times)> = drained
                .iter()
                .map(|b| {
                    let r = record(b);
                    assert_eq!(r.commit, 0, "seed {seed} step {at}: only turn records");
                    let page = super::page_name(r.page);
                    let w = PAGES
                        .iter()
                        .position(|p| page == Some(super::super::site::PageName::Named(p)));
                    let times = (u64::from(r.time(UiTime::Input)), u64::from(r.time(UiTime::TimersMail)));
                    charged = charged.saturating_add(times.0.saturating_add(times.1));
                    (w.unwrap_or(usize::MAX), times)
                })
                .collect();
            got.sort_unstable();
            turn_records = turn_records.saturating_add(got.len());
            let mut want = want;
            want.sort_unstable();
            agree(got == want, &|| format!("records {got:?} want {want:?}"));
            // D2: what the records hold was spent, once.
            assert!(
                broken || charged <= spent,
                "seed {seed} step {at}: {charged} ns charged of {spent} spent"
            );
        }
    }
    super::keep_idle_mail(false);
    crate::app::decide_late(false);
    eprintln!(
        "TIMER-SPAN-GEN broken={broken} seeds={seeds} steps={steps} agreed={agreed} turn_records={turn_records} \
         frames_carrying={carried} cross_window_steps={crossed} rehovers={rehovers} fade_ends_with_timers={ends}"
    );
    agreed
}

/// 64 seeds of 32 steps, plain and under `GUI_COLD_CHECK=1`.
#[test]
fn timer_span_seeded_turns_match_the_referee() {
    assert!(seeded_turns(Broken::No, 64, 32));
}

/// The referee is independent: a live path that keeps short idle turns'
/// time (the bug class 20 names) disagrees with it.
#[test]
fn timer_span_seeded_referee_catches_kept_idle_time() {
    assert!(!seeded_turns(Broken::KeepsIdleTime, 8, 32));
}

/// A live path that decides a composited fade's end after the idle timer
/// turn (TIMER-SPAN-REDRAW D1 reverted) disagrees with it.
#[test]
fn timer_span_seeded_referee_catches_a_fade_end_decided_late() {
    assert!(!seeded_turns(Broken::DecidesLate, 8, 32));
}

/// Issue 927: a record names its window by the session's dense number for
/// it, never by the engine's window id clipped to `u16` (ids past it are
/// ordinary: a thread leases them in blocks of 2^16). Two windows of one
/// session, a frame's record and a turn's alike, stay apart.
#[test]
fn a_record_names_its_window_by_its_dense_session_number() {
    // This thread leases the first block of window ids; the next thread's are past `u16`.
    let _first = scenario(|| text("first"));
    std::thread::spawn(|| {
        let _clock = FakeClock::install();
        let (sink, mut feed) = crate::profile::pool();
        sink.attach();
        let mut a = scenario(|| text("a"));
        let mut b = scenario(|| text("b"));
        let ids = [
            a.read(|| crate::focus::window_id().get()),
            b.read(|| crate::focus::window_id().get()),
        ];
        assert!(ids.iter().all(|id| *id > u64::from(u16::MAX)), "ids past u16: {ids:?}");
        let mounts: Vec<u16> = blocks(&mut feed).iter().map(|b| record(b).window).collect();
        assert_eq!(mounts, vec![1, 2], "each window's mount, numbered densely");
        b.act("arm", || {
            crate::clock::after(Duration::from_millis(10), || spend(60));
        });
        a.wait(Duration::from_millis(20));
        let turn = unframed(&blocks(&mut feed));
        assert_eq!(turn.len(), 1);
        assert_eq!(record(turn.first().unwrap()).window, 2, "b's turn record is b's");
        a.act("touch", || crate::profile::page("a"));
        let frame = a.frame("a").unwrap();
        assert_eq!(frame.record.record.window, 1);
        let sent: Vec<u16> = blocks(&mut feed).iter().map(|b| record(b).window).collect();
        assert!(sent.iter().all(|w| *w == 1), "a's frame: {sent:?}");
    })
    .join()
    .unwrap();
}

/// Issue 927 review r2 (Codex): a live window keeps its session number
/// across a pause of the profile, also when windows' turns ran while it
/// was off; only a newly attached pool numbers them again.
#[test]
fn a_pause_keeps_the_same_window_in_the_same_feed() {
    std::thread::spawn(|| {
        let mut a = scenario(|| text("a"));
        let mut b = scenario(|| text("b"));
        a.settle().unwrap();
        b.settle().unwrap();
        let (sink, mut feed) = crate::profile::pool();
        sink.attach();
        let mut frames = |a: &mut crate::Scenario, b: &mut crate::Scenario| {
            a.frame("same").unwrap();
            b.frame("same").unwrap();
            blocks(&mut feed)
                .iter()
                .map(|block| record(block).window)
                .collect::<Vec<u16>>()
        };
        assert_eq!(frames(&mut a, &mut b), vec![1, 2], "numbered in the feed");
        crate::profile::enable(false);
        crate::profile::enable(true);
        assert_eq!(frames(&mut a, &mut b), vec![1, 2], "a pause keeps them (Codex's repro)");
        // Turns of both windows run while off, in another order: the
        // windows switch with the profile off.
        crate::profile::enable(false);
        b.frame("same").unwrap();
        a.frame("same").unwrap();
        b.frame("same").unwrap();
        crate::profile::enable(true);
        assert_eq!(frames(&mut a, &mut b), vec![1, 2], "switches made while off keep them");
        // A new pool numbers the windows again, b first now.
        let (sink, mut feed) = crate::profile::pool();
        sink.attach();
        b.frame("same").unwrap();
        a.frame("same").unwrap();
        let again: Vec<u16> = blocks(&mut feed).iter().map(|block| record(block).window).collect();
        assert_eq!(again, vec![1, 2], "a new session numbers anew");
    })
    .join()
    .unwrap();
}

/// Review r2 fix, D300 off: with the profile off from the start, windows
/// mount and take turns without the profile making a slot for any of them
/// or allocating on a switch (as before the fix: off moves nothing).
#[test]
fn windows_mounted_and_switched_while_off_get_no_slot() {
    std::thread::spawn(|| {
        crate::profile::enable(false);
        let mut a = scenario(|| text("a"));
        let mut b = scenario(|| text("b"));
        for _ in 0..3 {
            a.frame("same").unwrap();
            b.frame("same").unwrap();
        }
        let ids = [
            a.read(|| crate::focus::window_id().get()),
            b.read(|| crate::focus::window_id().get()),
        ];
        let ((), made) = crate::heap::allocations(|| {
            for id in [ids[0], ids[1], 0, ids[1], ids[0]] {
                super::window(id);
            }
        });
        assert_eq!(made, 0, "a switch while off allocates nothing");
        let slots = super::FIELD.try_with_arena(|f| f.parked.borrow().len()).unwrap();
        assert_eq!(slots, 0, "off, no window gets a slot");
        crate::profile::enable(true);
    })
    .join()
    .unwrap();
}

/// Issue 927 review F1 (D300): a session numbers a window it first sees
/// without growing anything on the UI thread. Windows mounted before the
/// pool attached (warm: no slot is made for them now) and a window seen
/// later are numbered without an allocation; a number asked while the
/// profile is off is given to no one, so it neither allocates nor moves
/// the session's count.
#[test]
fn a_window_first_numbered_by_its_session_allocates_nothing() {
    std::thread::spawn(|| {
        let mut a = scenario(|| text("a"));
        let mut b = scenario(|| text("b"));
        let mut c = scenario(|| text("c"));
        for _ in 0..3 {
            a.frame("warm").unwrap();
            b.frame("warm").unwrap();
            c.frame("warm").unwrap();
        }
        let (sink, mut feed) = crate::profile::pool();
        sink.attach();
        // Attached after mount: each window's first number, from inside its turn.
        let number = |s: &mut crate::Scenario| {
            s.read(|| crate::heap::allocations(|| super::window_number(crate::focus::window_id().get())))
        };
        assert_eq!(number(&mut a), (1, 0), "a warm window's first number");
        assert_eq!(number(&mut a), (1, 0), "kept");
        assert_eq!(number(&mut b), (2, 0), "a later window's first number");
        // Off, a number is no one's: nothing allocated, nothing counted.
        crate::profile::enable(false);
        let (_, off) = number(&mut c);
        assert_eq!(off, 0, "off, numbering allocates nothing");
        crate::profile::enable(true);
        assert_eq!(number(&mut c), (3, 0), "the number asked while off was given to no one");
        assert_eq!(number(&mut c), (3, 0), "kept");
        drop(blocks(&mut feed));
    })
    .join()
    .unwrap();
}
