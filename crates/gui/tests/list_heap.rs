//! A long list scrolled over the same rows again and again holds a flat heap
//! (issue 34, failure class 13): a 10M-row list at 300×400, rounds of 50
//! wheel steps and one jump back, the boundaries (a shrink, a remount, a
//! jump to rows never visited before), and seeded rounds of wheels, jumps,
//! count changes and remounts.
//!
//! The referee is the process's live heap (`gui::heap::now`), read after
//! a round, never the engine's own records. A store that grows by a fixed
//! amount a round must reallocate between round [`WARM`] and [`ROUNDS`]
//! (see there), so growth between the two is judged against [`SLACK`];
//! where rows never visited before are measured, the extent tree's own
//! bytes added (issue #1076, counted to the byte) are allowed beside it.
//! The scenario's own frame reports, kept by design until
//! [`Scenario::take_reports`], are drained each round. Test-only leaks (32
//! bytes a round, 32 bytes a row, 2 bits a new row) show what the referee
//! catches.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

use gui::Signal;
use gui::app::Scenario;
use gui::list::extent_tree::units;
use gui::list::{ExtentTree, ListState, virtual_each};
use gui::prelude::*;
use gui::{Color, Element, div, text};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

const ROWS: u64 = 10_000_000;
/// Rounds of warm-up. The layout tree's node tables (hash tables by path
/// and by id) grow once more when their deleted slots fill, up to 70 KB at
/// a step, as late as round 53 of 200 in these cases, and never after (all
/// cases flat from round 64 to 200, release).
const WARM: usize = 64;
/// Rounds in all; growth from [`WARM`] to here is judged. A store that
/// grows by a fixed amount a round has, after it last grew, a capacity
/// under 2.3 times its length (a vector doubles; a hash table grows past
/// 7/8 full to twice that); by round 160 its length is 2.5 times what it
/// was at 64, so it has grown again, by at least what it held at 64.
const ROUNDS: usize = 160;
/// What the judged rounds may add: a leak of 32 bytes a round holds 2 KB at
/// round 64 and is caught ([`class13_the_heap_referee_catches_32_bytes_a_round`]).
const SLACK: u64 = 1024;
/// Warm-up and rounds in all of a round that jumps to rows never visited
/// before, in the same ratio: the text system's table of pinned pieces
/// steps once more there (2,176 bytes at round 128), and holds from round
/// 160 to 640 (dhat, release).
const AFRESH_WARM: usize = 160;
const AFRESH_ROUNDS: usize = 400;
/// Rows between one round's far jump and the next's: 400 rounds stay
/// within the list.
const STRIDE: u64 = 15_013;

/// A test-only leak ([`LEAKED`]): none, 32 bytes a round, 32 bytes a row
/// built, or 2 bits a row built that no earlier round visited (a byte for
/// every fourth: a bitset of the rows seen, grown as they are).
const NO_LEAK: u8 = 0;
const LEAK_A_ROUND: u8 = 1;
const LEAK_A_ROW: u8 = 2;
const LEAK_2_BITS_A_NEW_ROW: u8 = 3;
static LEAK: AtomicU8 = AtomicU8::new(NO_LEAK);
static LEAKED: Mutex<Vec<[u8; 32]>> = Mutex::new(Vec::new());
static LEAKED_BITS: Mutex<(u64, Vec<u8>)> = Mutex::new((0, Vec::new()));

fn leak(when: u8) {
    if LEAK.load(Ordering::Relaxed) == when {
        LEAKED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(std::hint::black_box([when; 32]));
    }
}

/// Row `i` was built: the leaks of a row.
fn leak_row(i: u64) {
    leak(LEAK_A_ROW);
    // The far rows of [`Step::JumpAfresh`] are visited by one round alone.
    if LEAK.load(Ordering::Relaxed) == LEAK_2_BITS_A_NEW_ROW && i >= STRIDE {
        let mut bits = LEAKED_BITS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (rows, set) = &mut *bits;
        if rows.is_multiple_of(4) {
            set.push(0);
        }
        let bits: u8 = match *rows % 4 {
            0 => 0b01,
            1 => 0b0100,
            2 => 0b01_0000,
            _ => 0b0100_0000,
        };
        if let Some(last) = set.last_mut() {
            *last |= std::hint::black_box(bits);
        }
        *rows = rows.saturating_add(1);
    }
}

/// Row `i`: of two heights (a second line on every seventh), or of one.
fn row(i: u64, one_height: bool) -> Element {
    leak_row(i);
    if one_height {
        return div()
            .height(36.0)
            .padding_x(16.0)
            .child(text(format!("Row {i}")))
            .into_element();
    }
    let d = div()
        .padding_x(16.0)
        .padding_y(8.0)
        .border_bottom(1.0)
        .border_color(Color::BLACK)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .child(text(format!("Row {i}")).font_weight(500));
    let d = if i.is_multiple_of(7) {
        d.child(text(format!("{i} is a multiple of seven")).text_size(14.0))
    } else {
        d
    };
    d.into_element()
}

/// The list's state, its row count, whether it is mounted, and whether its
/// rows are of one height.
#[derive(Clone, Copy)]
struct Page {
    state: ListState,
    count: Signal<u64>,
    shown: Signal<bool>,
    one_height: bool,
}

fn scenario(p: Page) -> Scenario {
    let page = move || {
        div()
            .size(pct(100.0))
            .child(gui::component::show(
                move || p.shown.get(),
                move || {
                    virtual_each(
                        &p.state,
                        move || p.count.get(),
                        |i| i,
                        move |r| row(r.key(), p.one_height),
                    )
                    .size(pct(100.0))
                },
            ))
            .into_element()
    };
    let mut s = Scenario::measuring(page, 300, 400, 1.0).expect("a scenario");
    s.settle().expect("settled");
    s.hover(150.0, 200.0);
    s
}

fn live() -> u64 {
    gui::heap::now().expect("the counting allocator is installed").live
}

/// One step of a round.
#[derive(Clone, Copy, Debug)]
enum Step {
    Wheel(f32),
    /// To a fraction of the list, in thousandths.
    Jump(u16),
    /// To rows no earlier round visited: row `round × STRIDE`.
    JumpAfresh,
    /// The row count, as a share of [`ROWS`] in thousandths (at least one row).
    Count(u16),
    /// Unmount the list and mount it again.
    Remount,
}

fn apply(s: &mut Scenario, p: Page, step: Step, round: u64) {
    match step {
        Step::Wheel(dy) => {
            s.wheel(dy);
        }
        Step::Jump(at) => s.act("jump", || p.state.scroll_to_fraction(f64::from(at) / 1000.0)),
        Step::JumpAfresh => s.act("jump afresh", || {
            p.state.scroll_to_row(round.saturating_add(1).saturating_mul(STRIDE));
        }),
        Step::Count(share) => s.act("count", || {
            p.count.set((ROWS / 1000).saturating_mul(u64::from(share)).max(1));
        }),
        Step::Remount => {
            s.act("unmount", || p.shown.set(false));
            s.settle().expect("settled");
            s.act("mount", || p.shown.set(true));
        }
    }
    s.settle().expect("settled");
}

/// The builds a case's heap is judged in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Builds {
    /// Debug and release: the issue's own shape, so a store a debug build
    /// alone keeps is judged too.
    All,
    /// Release alone: a debug round costs about four times as much; a
    /// debug build runs the case's steps for two rounds.
    Release,
}

/// Whether the heap is judged in this run: never under the cold check,
/// which keeps its own snapshots and makes each frame many times dearer;
/// there each case runs two rounds, every step checked against a cold
/// rebuild.
fn heap_judged(builds: Builds) -> bool {
    !gui::app::cold_check_asked() && (builds == Builds::All || !cfg!(debug_assertions))
}

/// After each round: the live heap, the list's extent tree runs and the
/// heap bytes the tree holds ([`ListState::extent_heap_bytes`], pinned to
/// the allocator's count by
/// [`the_extent_trees_heap_bytes_are_what_the_allocator_counts`]).
struct Rounds {
    /// The rounds of warm-up; those after are judged.
    warm: usize,
    live: Vec<u64>,
    runs: Vec<usize>,
    tree: Vec<u64>,
}

/// [`ROUNDS`] rounds of `round` ([`AFRESH_ROUNDS`] for one that jumps to
/// rows never visited; two where the heap is not judged), each round's
/// frame reports drained and the list put back as it was found, with the
/// test-only leak `leaking`.
fn judged(round: &[Step], one_height: bool, leaking: u8, builds: Builds) -> Rounds {
    let afresh = round.iter().any(|s| matches!(s, Step::JumpAfresh));
    let rounds = if afresh {
        (AFRESH_WARM, AFRESH_ROUNDS)
    } else {
        (WARM, ROUNDS)
    };
    judged_for(round, one_height, leaking, builds, rounds)
}

/// [`judged`] over `(warm, all)` rounds.
fn judged_for(round: &[Step], one_height: bool, leaking: u8, builds: Builds, (warm, all): (usize, usize)) -> Rounds {
    let rounds = if heap_judged(builds) { all } else { 2 };
    let p = Page {
        state: ListState::new(36.0),
        count: Signal::new(ROWS),
        shown: Signal::new(true),
        one_height,
    };
    let mut s = scenario(p);
    LEAK.store(leaking, Ordering::Relaxed);
    let mut out = Rounds {
        warm,
        live: Vec::with_capacity(rounds),
        runs: Vec::with_capacity(rounds),
        tree: Vec::with_capacity(rounds),
    };
    for n in 0..rounds {
        let n = u64::try_from(n).unwrap_or(u64::MAX);
        for &step in round {
            apply(&mut s, p, step, n);
        }
        apply(&mut s, p, Step::Count(1000), n);
        apply(&mut s, p, Step::Jump(0), n);
        drop(s.take_reports());
        leak(LEAK_A_ROUND);
        out.live.push(live());
        out.runs.push(p.state.runs());
        out.tree
            .push(u64::try_from(p.state.extent_heap_bytes()).unwrap_or(u64::MAX));
    }
    LEAK.store(NO_LEAK, Ordering::Relaxed);
    drop(s);
    p.state.dispose();
    *LEAKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Vec::new();
    *LEAKED_BITS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = (0, Vec::new());
    out
}

/// What the heap grew by from the last round of warm-up to the last, what it may grow
/// by ([`SLACK`], and with `tree` set the bytes the extent tree added, issue
/// #1076), and each round it grew in (1-based) with by how much.
fn verdict(r: &Rounds, tree: bool) -> (u64, u64, Vec<(usize, u64)>) {
    let steps = r
        .live
        .windows(2)
        .enumerate()
        .filter_map(|(i, w)| match w {
            [a, b] if b > a => Some((i.saturating_add(2), b.saturating_sub(*a))),
            _ => None,
        })
        .collect();
    let since = |v: &[u64]| {
        v.last()
            .zip(v.get(r.warm.saturating_sub(1)))
            .map_or(0, |(end, warm)| end.saturating_sub(*warm))
    };
    let grew = since(&r.live);
    let tree_allowed = if tree { since(&r.tree) } else { 0 };
    (grew, SLACK.saturating_add(tree_allowed), steps)
}

fn assert_flat(what: &str, round: &[Step], one_height: bool, tree: bool, builds: Builds) {
    let r = judged(round, one_height, NO_LEAK, builds);
    if !heap_judged(builds) {
        return;
    }
    let (grew, allowed, steps) = verdict(&r, tree);
    eprintln!(
        "{what}: grew {grew} of {allowed} allowed from round {} to {}; runs {:?} -> {:?}, tree bytes {:?} -> {:?}; grew at (round, bytes) {steps:?}",
        r.warm,
        r.live.len(),
        r.runs.get(r.warm.saturating_sub(1)),
        r.runs.last(),
        r.tree.get(r.warm.saturating_sub(1)),
        r.tree.last()
    );
    assert!(
        grew <= allowed,
        "{what}: the live heap grew {grew} bytes from round {} to round {}, {allowed} allowed; it grew at (round, bytes) {steps:?}",
        r.warm,
        r.live.len()
    );
}

fn assert_caught(what: &str, round: &[Step], one_height: bool, tree: bool, leaking: u8, builds: Builds) {
    let r = judged(round, one_height, leaking, builds);
    if !heap_judged(builds) {
        return;
    }
    let (grew, allowed, steps) = verdict(&r, tree);
    eprintln!("{what}: grew {grew} of {allowed} allowed; grew at (round, bytes) {steps:?}");
    assert!(
        grew > allowed,
        "{what}: grew only {grew} bytes, {allowed} allowed: {steps:?}"
    );
}

/// Issue 34: 50 wheel steps and a jump back, over the same rows each round.
fn class13_a_list_scrolled_over_the_same_rows_holds_a_flat_heap() {
    assert_flat(
        "50 wheels and back",
        &[Step::Wheel(100.0); 50],
        false,
        false,
        Builds::All,
    );
}

/// The boundaries: a list that shrinks under its window and grows back, a
/// jump far away and back, and a remount, each beside 50 wheel steps.
fn class13_a_shrink_a_far_jump_and_a_remount_hold_a_flat_heap() {
    let wheels = [Step::Wheel(100.0); 50];
    for (what, extra) in [
        ("shrink", Step::Count(0)),
        ("far jump", Step::Jump(731)),
        ("remount", Step::Remount),
    ] {
        let round: Vec<Step> = wheels.iter().copied().chain([extra]).collect();
        assert_flat(what, &round, false, false, Builds::Release);
    }
}

/// A round that jumps to rows no round visited before, wheels 10 steps
/// there and comes back.
fn afresh() -> Vec<Step> {
    [Step::JumpAfresh].into_iter().chain([Step::Wheel(100.0); 10]).collect()
}

/// Rows never visited before, every round: rows of one height, so the
/// extent tree adds a run or two a stretch (issue #1076, by design). The
/// bytes the tree added are all the heap may add beside [`SLACK`]; any
/// other store kept for each row visited is caught
/// ([`class13_the_heap_referee_catches_32_bytes_a_row`],
/// [`class13_the_heap_referee_catches_2_bits_a_new_row`]).
fn class13_jumps_to_rows_never_visited_grow_the_heap_by_the_extent_tree_alone() {
    assert_flat("jumps afresh", &afresh(), true, true, Builds::Release);
}

/// The extent tree's cap (#1076, D450): rows of two heights never visited
/// before, every round, 50 wheel steps of 100 px there and a jump back.
/// The tree holds at most 8,192 runs and 512 KiB at every round, and with
/// the tree no longer exempt, the live heap peaks no higher over rounds
/// 384-512 than over rounds 256-384.
fn class13_the_extent_tree_is_capped_on_rows_never_visited() {
    let round: Vec<Step> = [Step::JumpAfresh].into_iter().chain([Step::Wheel(100.0); 50]).collect();
    let r = judged_for(&round, false, NO_LEAK, Builds::Release, (256, 512));
    if !heap_judged(Builds::Release) {
        return;
    }
    let peak = |from: usize, to: usize| r.live.get(from..to).and_then(|v| v.iter().max().copied()).unwrap_or(0);
    let (early, late) = (peak(256, 384), peak(384, 512));
    let runs = r.runs.iter().max().copied().unwrap_or(0);
    let tree = r.tree.iter().max().copied().unwrap_or(0);
    eprintln!(
        "LIST-HEAP capped: runs max {runs}, tree bytes max {tree}, live peak rounds 256-384 {early}, 384-512 {late}; \
         runs at rounds 128/256/512 {:?}/{:?}/{:?}",
        r.runs.get(127),
        r.runs.get(255),
        r.runs.last()
    );
    assert!(runs <= 8_192, "the tree held {runs} runs");
    assert!(tree <= 512 * 1024, "the tree held {tree} bytes");
    assert!(
        late <= early,
        "the live heap peaked at {late} over rounds 384-512, {early} over 256-384"
    );
}

/// What the extent tree says it holds ([`ExtentTree::heap_bytes`]) is what
/// the allocator counts, to the byte, after every change: a tree alone,
/// given a measured stretch at each of [`AFRESH_ROUNDS`] places (one height, as
/// the rounds above measure them, then two heights in turn).
fn the_extent_trees_heap_bytes_are_what_the_allocator_counts() {
    let as_u64 = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    for two_heights in [false, true] {
        let base = live();
        let mut tree = ExtentTree::new(ROWS, units(36.0));
        let mut sets = 0_u64;
        for n in 0..=u64::try_from(AFRESH_ROUNDS).unwrap_or(u64::MAX) {
            let first = n.saturating_mul(STRIDE);
            for r in first..first.saturating_add(40) {
                let height = if two_heights && r.is_multiple_of(7) { 56.0 } else { 36.0 };
                tree.set(r, units(height));
                sets = sets.saturating_add(1);
                let held = live().saturating_sub(base);
                // The tree's own handle is inline: only its nodes are heap.
                assert_eq!(
                    held,
                    as_u64(tree.heap_bytes()),
                    "two heights {two_heights}: after {sets} sets, {} runs",
                    tree.runs()
                );
            }
        }
        eprintln!(
            "extent tree (two heights {two_heights}): {} bytes for {} runs",
            tree.heap_bytes(),
            tree.runs()
        );
        drop(tree);
    }
}

/// The referee catches the store issue 34 found: with every speed step
/// kept (the broken variant), the same rounds grow past [`SLACK`].
fn class13_the_heap_referee_catches_a_speed_history_kept_without_end() {
    if !heap_judged(Builds::All) {
        return;
    }
    let was = gui::compositor::set_unbounded_steps(true);
    let r = judged(&[Step::Wheel(100.0); 50], false, NO_LEAK, Builds::All);
    gui::compositor::set_unbounded_steps(was);
    let (grew, allowed, steps) = verdict(&r, false);
    assert!(grew > allowed, "the broken variant grew only {grew} bytes: {steps:?}");
}

/// The referee catches a leak of 32 bytes a round (a vector that doubles,
/// the slowest a linear store shows itself).
fn class13_the_heap_referee_catches_32_bytes_a_round() {
    assert_caught(
        "32 bytes a round",
        &[Step::Wheel(100.0); 50],
        false,
        false,
        LEAK_A_ROUND,
        Builds::Release,
    );
}

/// The referee catches a leak of 32 bytes for each row built, on rows never
/// visited before, beside the extent tree's allowance.
fn class13_the_heap_referee_catches_32_bytes_a_row() {
    assert_caught("32 bytes a row", &afresh(), true, true, LEAK_A_ROW, Builds::Release);
}

/// The referee catches 2 bits kept for each row never visited before (a
/// bitset of the rows seen, a byte for every fourth), beside the extent
/// tree's exact bytes.
fn class13_the_heap_referee_catches_2_bits_a_new_row() {
    assert_caught(
        "2 bits a new row",
        &afresh(),
        true,
        true,
        LEAK_2_BITS_A_NEW_ROW,
        Builds::Release,
    );
}

/// A seeded round's steps (xorshift64*: the test's own, as `gui::random` is
/// the app's).
fn seeded(seed: u64) -> Vec<Step> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = move |below: u64| {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D).checked_rem(below).unwrap_or(0)
    };
    let mut round = Vec::new();
    // At least 50 wheel steps, so a store of each step is judged.
    let mut wheels = 0_u32;
    while wheels < 50 {
        round.push(match next(20) {
            0 => Step::Jump(u16::try_from(next(1001)).unwrap_or(0)),
            1 => Step::Count(u16::try_from(next(1001)).unwrap_or(0)),
            2 => Step::Remount,
            _ => {
                wheels = wheels.saturating_add(1);
                // Mostly down, some back up, of wheel-notch sizes.
                let notch = f32::from(u8::try_from(next(4).saturating_add(1)).unwrap_or(1)) * 60.0;
                Step::Wheel(if next(4) == 0 { -notch } else { notch })
            }
        });
    }
    round
}

/// The list window's seeded heap case: random wheels, jumps, shrinks and
/// remounts, the same each round, hold a flat heap.
fn class13_seeded_list_rounds_hold_a_flat_heap() {
    for seed in 1..=4 {
        let round = seeded(seed);
        assert_flat(
            &format!("seed {seed}: {round:?}"),
            &round,
            false,
            false,
            Builds::Release,
        );
    }
}

/// Every case above, one after another in one test. The heap is the
/// process's, and the test harness allocates as each test of a binary
/// ends (it keeps each one's result and output), so a second test in this
/// binary would show in the first one's heap.
#[test]
fn class13_list_heap() {
    the_extent_trees_heap_bytes_are_what_the_allocator_counts();
    class13_a_list_scrolled_over_the_same_rows_holds_a_flat_heap();
    class13_the_heap_referee_catches_a_speed_history_kept_without_end();
    class13_the_heap_referee_catches_32_bytes_a_round();
    class13_a_shrink_a_far_jump_and_a_remount_hold_a_flat_heap();
    class13_jumps_to_rows_never_visited_grow_the_heap_by_the_extent_tree_alone();
    class13_the_heap_referee_catches_32_bytes_a_row();
    class13_the_heap_referee_catches_2_bits_a_new_row();
    class13_seeded_list_rounds_hold_a_flat_heap();
    class13_the_extent_tree_is_capped_on_rows_never_visited();
}
