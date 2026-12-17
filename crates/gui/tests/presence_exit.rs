//! Public stage delivery for retained control rows (D131).
#![expect(clippy::expect_used, reason = "scenario failures fail the test")]

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

use Stage::{Entered, Entering, Exited, Exiting};
use gui::app::Scenario;
use gui::component::{dynamic_view, each, show};
use gui::prelude::*;
use gui::{Animation, Div, Effect, Element, Scope, Signal, Stage, div};

type Log = Rc<RefCell<Vec<Stage>>>;

fn leaf(f: impl Fn(Stage) + 'static) -> Div {
    div()
        .size(8.0)
        .duration_ms(200.0)
        .exit_animation(Animation::exit().fade(0.0))
        .on_stage(f)
}

fn scenario(build: impl Fn() -> Element + Clone + 'static) -> Scenario {
    let mut s = Scenario::measuring(build, 80, 80, 1.0).expect("scenario");
    s.play_motion();
    frame(&mut s);
    s
}

fn frame(s: &mut Scenario) {
    s.settle().expect("frame");
}

fn wait(s: &mut Scenario, ms: u64) {
    s.wait(Duration::from_millis(ms));
    frame(s);
}

fn take(log: &Log) -> Vec<Stage> {
    std::mem::take(&mut *log.borrow_mut())
}

#[derive(Clone, Copy)]
enum Kind {
    Show,
    Dynamic,
    Each,
    Nested,
}

fn close(kind: Kind) {
    let open = Signal::new(true);
    let log = Log::default();
    let seen = log.clone();
    let mut s = scenario(move || {
        let seen = seen.clone();
        let node = move || {
            let seen = seen.clone();
            leaf(move |stage| seen.borrow_mut().push(stage))
        };
        let branch = match kind {
            Kind::Show => show(move || open.get(), node).into_element(),
            Kind::Dynamic => dynamic_view(move || open.get(), move |k| if *k { node() } else { div() }).into_element(),
            Kind::Each | Kind::Nested => each(
                move || if open.get() { vec![0] } else { vec![] },
                |k| *k,
                move |_| match kind {
                    Kind::Nested => div().child(show(|| true, node.clone())),
                    _ => node(),
                },
            )
            .into_element(),
        };
        div().child(branch).into_element()
    });
    assert_eq!(take(&log), [Entering, Entered]);
    open.set(false);
    frame(&mut s);
    if matches!(kind, Kind::Nested) {
        // An exit is local to its block (D486): the nested `show`'s leaf
        // does not hold the row, and leaves with it at once.
        assert_eq!(take(&log), [Exiting, Exited]);
        return;
    }
    assert_eq!(take(&log), [Exiting]);
    wait(&mut s, 100);
    assert!(take(&log).is_empty());
    wait(&mut s, 101);
    assert_eq!(take(&log), [Exited]);
}

#[test]
fn show_exit() {
    close(Kind::Show);
}
#[test]
fn key_change() {
    close(Kind::Dynamic);
}

fn replacement_hooks(listen: bool) -> Vec<&'static str> {
    let key = Signal::new("A");
    let events = Rc::new(RefCell::new(Vec::new()));
    let log = events.clone();
    let mut s = scenario(move || {
        let log = log.clone();
        div()
            .child(dynamic_view(
                move || key.get(),
                move |key| {
                    let log = log.clone();
                    if *key == "A" {
                        gui::on_unmounted(move || log.borrow_mut().push("A cleanup"));
                        if listen {
                            div().size(8.).on_stage(|_| {})
                        } else {
                            div().size(8.)
                        }
                    } else {
                        gui::on_mounted(move || log.borrow_mut().push("B mounted"));
                        div().size(8.)
                    }
                },
            ))
            .into_element()
    });
    key.set("B");
    frame(&mut s);
    events.take()
}

#[test]
fn retirement_precedes_replacement_mount() {
    for listen in [false, true] {
        assert_eq!(replacement_hooks(listen), ["A cleanup", "B mounted"]);
    }
}

fn rows_cleared(keys: Vec<u8>, listener: Option<u8>) -> Vec<String> {
    let rows = Signal::new(keys);
    let events = Rc::new(RefCell::new(Vec::new()));
    let log = events.clone();
    let mut s = scenario(move || {
        let log = log.clone();
        div()
            .child(each(
                move || rows.get(),
                |k| *k,
                move |row| {
                    let key = row.key();
                    let log = log.clone();
                    gui::on_cleanup(move || log.borrow_mut().push(format!("row {key} cleanup")));
                    if listener == Some(key) {
                        div().size(8.).on_stage(|_| {})
                    } else {
                        div().size(8.)
                    }
                },
            ))
            .into_element()
    });
    rows.set(vec![]);
    frame(&mut s);
    events.take()
}

#[test]
fn retirement_order_with_mixed_listeners() {
    for listener in [None, Some(1)] {
        assert_eq!(rows_cleared(vec![0, 1], listener), ["row 1 cleanup", "row 0 cleanup"]);
    }
}

#[test]
fn retirement_of_listening_second_sibling() {
    assert_eq!(rows_cleared(vec![1, 2], Some(2)), ["row 2 cleanup", "row 1 cleanup"]);
}

#[test]
fn retirement_drops_a_listener_disposed_by_sibling_cleanup() {
    let owner = Scope::new();
    let seen = Log::default();
    let log = seen.clone();
    let node = owner.run(|| div().size(8.).on_stage(move |st| log.borrow_mut().push(st)));
    let rows = Signal::new(vec![0, 1]);
    let mut s = scenario(move || {
        let node = node.clone();
        div()
            .child(each(
                move || rows.get(),
                |k| *k,
                move |row| {
                    if row.key() == 1 {
                        gui::on_cleanup(move || owner.dispose());
                        div().size(8.)
                    } else {
                        node.clone()
                    }
                },
            ))
            .into_element()
    });
    assert_eq!(take(&seen), [Entering, Entered]);
    rows.set(vec![]);
    frame(&mut s);
    assert!(!owner.is_alive());
    assert!(take(&seen).is_empty());
}

#[test]
fn retirement_with_zero_duration() {
    let open = Signal::new(true);
    let seen = Log::default();
    let log = seen.clone();
    let mut s = scenario(move || {
        let log = log.clone();
        div()
            .child(show(
                move || open.get(),
                move || {
                    let log = log.clone();
                    leaf(move |stage| log.borrow_mut().push(stage)).duration_ms(0.)
                },
            ))
            .into_element()
    });
    take(&seen);
    open.set(false);
    frame(&mut s);
    assert_eq!(take(&seen), [Exiting, Exited]);
    wait(&mut s, 1);
    assert!(take(&seen).is_empty());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Branch {
    Key(u8),
    Row(u8),
}

#[derive(Clone, Default)]
struct History {
    stages: Rc<RefCell<Vec<(Branch, Stage)>>>,
    cleanup: Rc<RefCell<Vec<Branch>>>,
}

impl History {
    fn node(&self, branch: Branch) -> Div {
        let log = self.clone();
        gui::on_cleanup(move || log.cleanup.borrow_mut().push(branch));
        let log = self.clone();
        div()
            .size(8.)
            .on_stage(move |stage| log.stages.borrow_mut().push((branch, stage)))
    }
}

/// Predict cleanup from the previous visible order and stage changes from
/// set membership. Per-owner ordering is observable even across a reorder.
fn check_edits(reverse_cleanup: bool) {
    for mut seed in [31_u32, 89, 347] {
        let key = Signal::new(0_u8);
        let rows = Signal::new(vec![0_u8, 1, 2]);
        let history = History::default();
        let log = history.clone();
        let mut s = scenario(move || {
            let (a, b) = (log.clone(), log.clone());
            div()
                .child(dynamic_view(move || key.get(), move |k| a.node(Branch::Key(*k))))
                .child(each(move || rows.get(), |k| *k, move |r| b.node(Branch::Row(r.key()))))
                .into_element()
        });
        let mut old_key = 0;
        let mut old_rows = vec![0, 1, 2];
        history.stages.borrow_mut().clear();
        for step in 0..48 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let mut inserted = Vec::new();
            let mut removed = Vec::new();
            if step % 3 == 1 {
                let next = seed.to_le_bytes()[2] % 4;
                if old_key != next {
                    removed.push(Branch::Key(old_key));
                    inserted.push(Branch::Key(next));
                }
                key.set(next);
                old_key = next;
            } else {
                let mut next: Vec<u8> = (0..6).filter(|k| step != 0 && seed & (1 << k) != 0).collect();
                if seed & 256 != 0 {
                    next.reverse();
                }
                removed.extend(
                    old_rows
                        .iter()
                        .rev()
                        .filter(|k| !next.contains(k))
                        .copied()
                        .map(Branch::Row),
                );
                inserted.extend(next.iter().filter(|k| !old_rows.contains(k)).copied().map(Branch::Row));
                rows.set(next.clone());
                old_rows = next;
            }
            frame(&mut s);
            let mut actual = history.cleanup.take();
            if reverse_cleanup {
                actual.reverse();
            }
            assert_eq!(actual, removed, "model cleanup order at step {step}");
            let mut wanted: Vec<_> = removed
                .iter()
                .flat_map(|&b| [(b, Exiting), (b, Exited)])
                .chain(inserted.iter().flat_map(|&b| [(b, Entering), (b, Entered)]))
                .collect();
            let mut actual = history.stages.take();
            actual.sort_by_key(|&(b, _)| b);
            wanted.sort_by_key(|&(b, _)| b);
            assert_eq!(actual, wanted, "stage sequence at step {step}");
        }
    }
}

#[test]
fn seeded_key_and_list_edits() {
    check_edits(false);
}

#[test]
#[should_panic(expected = "model cleanup order at step 0")]
fn seeded_referee_detects_reversed_cleanup() {
    check_edits(true);
}
#[test]
fn row_removal() {
    close(Kind::Each);
}
#[test]
fn nested_show_in_leaving_row() {
    close(Kind::Nested);
}

/// A row that plays its own exit lives as long as that exit, not as long
/// as a longer one inside a nested `show`, whose leaf stays as it was and
/// leaves with the row (D486).
#[test]
fn a_nested_branch_neither_plays_nor_extends_its_leaving_row() {
    let open = Signal::new(true);
    let (row, inner) = (Log::default(), Log::default());
    let (row_seen, inner_seen) = (row.clone(), inner.clone());
    let mut s = scenario(move || {
        let (row_seen, inner_seen) = (row_seen.clone(), inner_seen.clone());
        let branch = each(
            move || if open.get() { vec![0] } else { vec![] },
            |k| *k,
            move |_| {
                let (row_seen, inner_seen) = (row_seen.clone(), inner_seen.clone());
                leaf(move |stage| row_seen.borrow_mut().push(stage)).child(show(
                    || true,
                    move || {
                        let inner_seen = inner_seen.clone();
                        leaf(move |stage| inner_seen.borrow_mut().push(stage)).duration_ms(400.0)
                    },
                ))
            },
        );
        div().child(branch).into_element()
    });
    assert_eq!(take(&row), [Entering, Entered]);
    assert_eq!(take(&inner), [Entering, Entered]);
    open.set(false);
    frame(&mut s);
    assert_eq!(take(&row), [Exiting]);
    assert!(take(&inner).is_empty(), "the nested leaf played its exit");
    wait(&mut s, 201);
    assert_eq!(take(&row), [Exited]);
    assert_eq!(take(&inner), [Exiting, Exited]);
}

#[test]
fn immediate_exit_reports_both_stages() {
    let open = Signal::new(true);
    let seen = Log::default();
    let log = seen.clone();
    let mut s = scenario(move || {
        let log = log.clone();
        div()
            .child(show(
                move || open.get(),
                move || {
                    let log = log.clone();
                    div().size(8.0).on_stage(move |stage| log.borrow_mut().push(stage))
                },
            ))
            .into_element()
    });
    assert_eq!(take(&seen), [Entering, Entered]);
    open.set(false);
    frame(&mut s);
    assert_eq!(take(&seen), [Exiting, Exited]);
}

#[test]
fn each_listener_observes_its_own_exit_duration() {
    let open = Signal::new(true);
    let short = Log::default();
    let instant = Log::default();
    let (a, b) = (short.clone(), instant.clone());
    let mut s = scenario(move || {
        let (a, b) = (a.clone(), b.clone());
        div()
            .child(show(
                move || open.get(),
                move || {
                    let (a, b) = (a.clone(), b.clone());
                    leaf(|_| {})
                        .child(leaf(move |st| a.borrow_mut().push(st)).duration_ms(50.0))
                        .child(
                            div()
                                .size(5.0)
                                .animation(Animation::enter().fade(0.0))
                                .on_stage(move |st| b.borrow_mut().push(st)),
                        )
                },
            ))
            .into_element()
    });
    take(&short);
    take(&instant);
    open.set(false);
    frame(&mut s);
    assert_eq!(take(&instant), [Exiting, Exited]);
    assert_eq!(take(&short), [Exiting]);
    wait(&mut s, 60);
    assert_eq!(take(&short), [Exited]);
    wait(&mut s, 150);
    assert!(take(&short).is_empty() && take(&instant).is_empty());
}

#[test]
fn revival_keeps_row_and_only_stage_runs_while_frozen() {
    let open = Signal::new(true);
    let tick = Signal::new(0);
    let setups = Rc::new(Cell::new(0_u32));
    let effects = Rc::new(Cell::new(0));
    let seen = Log::default();
    let (mounts, ran, log) = (setups.clone(), effects.clone(), seen.clone());
    let mut s = scenario(move || {
        let (mounts, ran, log) = (mounts.clone(), ran.clone(), log.clone());
        div()
            .child(show(
                move || open.get(),
                move || {
                    mounts.set(mounts.get().saturating_add(1));
                    let ran = ran.clone();
                    let _effect = Effect::new(move || ran.set(tick.get()));
                    let log = log.clone();
                    leaf(move |stage| log.borrow_mut().push(stage))
                },
            ))
            .into_element()
    });
    take(&seen);
    open.set(false);
    frame(&mut s);
    tick.set(9);
    wait(&mut s, 40);
    assert_eq!(effects.get(), 0);
    assert_eq!(take(&seen), [Exiting]);
    open.set(true);
    frame(&mut s);
    wait(&mut s, 250);
    assert_eq!(take(&seen), [Entering, Entered]);
    assert_eq!((setups.get(), effects.get()), (1, 9));
}

#[test]
fn stage_panic_leaves_exit_and_next_mount_consistent() {
    let seen = Log::default();
    let log = seen.clone();
    let open = Signal::new(true);
    let mut s = scenario(move || {
        let log = log.clone();
        div()
            .child(show(
                move || open.get(),
                move || {
                    let log = log.clone();
                    leaf(move |stage| {
                        log.borrow_mut().push(stage);
                        assert_ne!(stage, Exiting, "stage listener panicked");
                    })
                },
            ))
            .into_element()
    });
    take(&seen);
    drop(catch_unwind(AssertUnwindSafe(|| {
        open.set(false);
        frame(&mut s);
    })));
    wait(&mut s, 240);
    open.set(true);
    frame(&mut s);
    assert_eq!(take(&seen), [Exiting, Exited, Entering, Entered]);
}

// The listener has a separately disposable owner, as when a surviving parent
// builds the description and a control returns it from its row.
fn owned_show(suppress_exiting: bool, delayed_step: bool) -> (Scenario, Signal<bool>, Scope, Log) {
    let owner = Scope::new();
    let seen = Log::default();
    let log = seen.clone();
    let node = owner.run(|| {
        leaf(move |stage| {
            if !(suppress_exiting && stage == Exiting) {
                log.borrow_mut().push(stage);
            }
        })
    });
    let open = Signal::new(true);
    let s = scenario(move || {
        let node = node.clone();
        div()
            .background(gui::Color::WHITE)
            .child(show(
                move || open.get(),
                move || {
                    div().child(node.clone()).child(
                        div()
                            .size(16.0)
                            .position(gui::Position::Absolute)
                            .inset(0.0)
                            .background(gui::Color::BLACK)
                            .backdrop(gui::Backdrop::new(3.0))
                            .duration_ms(if delayed_step { 0.0 } else { 64.0 })
                            .ease(gui::Easing::Linear)
                            .exit_animation(
                                Animation::exit()
                                    .fade(0.0)
                                    .delay(if delayed_step { 0.025 } else { 0.0 }),
                            ),
                    )
                },
            ))
            .into_element()
    });
    (s, open, owner, seen)
}

#[test]
fn disposed_listener_gets_no_completion() {
    let (mut s, open, owner, seen) = owned_show(false, false);
    open.set(false);
    frame(&mut s);
    owner.dispose();
    wait(&mut s, 250);
    assert_eq!(take(&seen), [Entering, Entered, Exiting]);
}

#[test]
fn disposal_in_exiting_cancels_already_queued_exited() {
    let owner = Scope::new();
    let seen = Log::default();
    let log = seen.clone();
    let node = owner.run(|| {
        div().size(8.0).on_stage(move |stage| {
            log.borrow_mut().push(stage);
            if stage == Exiting {
                owner.dispose();
            }
        })
    });
    let open = Signal::new(true);
    let mut s = scenario(move || {
        let node = node.clone();
        div()
            .child(show(move || open.get(), move || node.clone()))
            .into_element()
    });
    open.set(false);
    frame(&mut s);
    assert_eq!(take(&seen), [Entering, Entered, Exiting]);
}

#[test]
fn seeded_exit_sequences() {
    run_sequences(false);
}

#[test]
#[cfg(debug_assertions)]
fn check_every_tick_of_retained_scrim() {
    let (mut s, open, _owner, _log) = owned_show(false, false);
    open.set(false);
    frame(&mut s);
    let start = gui::clock::current_nanos();
    let mut check = gui::testing::MotionCheck::new("scrim", "close", 17);
    for ms in [
        0_u64, 16, 32, 48, 64, 80, 96, 112, 128, 144, 150, 160, 176, 192, 200, 208, 224,
    ] {
        s.check_motion_tick(&mut check, start.saturating_add(ms.saturating_mul(1_000_000)))
            .expect("UI and compositor exit frames");
    }
}

#[test]
fn delayed_zero_duration_exit_steps_on_its_deadline() {
    use gui::compositor::{Commit, Compositor};
    use gui::scene::Renderer;
    let (mut s, open, _, _) = owned_show(false, true);
    open.set(false);
    frame(&mut s);
    let start = gui::clock::current_nanos();
    let mut compositor = Compositor::new(gui::text::Glyphs::for_os());
    let mut commit = Commit::default();
    commit.between(compositor.committed(), s.compositor().committed());
    compositor.apply(&mut commit);
    let mut gpu = gui::gpu::GpuRenderer::headless().expect("GPU");
    let mut glyphs = gui::text::Glyphs::for_os();
    let mut samples = Vec::new();
    for nanos in [0, 24_999_999, 25_000_000, 25_000_001, 80_000_000] {
        let at = start.saturating_add(nanos);
        let scene = compositor.compose(at);
        let composed = gpu.capture(scene, None, &mut glyphs).expect("composed frame");
        s.at(at);
        frame(&mut s);
        let ui = s.shot(false).expect("UI frame");
        samples.push((composed.pixel(4, 4), ui.pixel(4, 4)));
    }
    let want = [0, 0, 255, 255, 255].map(|v| {
        let pixel = Some([v, v, v, 255]);
        (pixel, pixel)
    });
    assert_eq!(samples, want);
}

#[test]
#[should_panic(expected = "step 0, seed 1042201148")]
fn referee_detects_suppressed_exit_start() {
    run_sequences(true);
}

fn run_sequences(suppress_exiting: bool) {
    use gui::scene::Renderer;
    let mut gpu = gui::gpu::GpuRenderer::headless().expect("GPU");
    let mut glyphs = gui::text::Glyphs::for_os();
    for mut seed in [17_u32, 73, 191, 997] {
        #[cfg(debug_assertions)]
        {
            check_single_transform_text(seed);
            check_fractional_retirement(seed, &mut gpu);
        }
        let delayed_step = matches!(seed, 73 | 997);
        let (mut s, open, owner, seen) = owned_show(suppress_exiting, delayed_step);
        let mut compositor = gui::compositor::Compositor::new(gui::text::Glyphs::for_os());
        let mut commit = gui::compositor::Commit::default();
        s.check_cold(true);
        assert_eq!(take(&seen), [Entering, Entered], "initial stage sequence");
        let mut present = true;
        let mut remaining = 0_u64;
        for step in 0..36 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let mut expected = vec![];
            if step == 35 {
                // Always dispose mid-exit, including seeds that ended absent.
                open.set(true);
                frame(&mut s);
                if !present {
                    expected.extend([Entering, Entered]);
                }
                open.set(false);
                frame(&mut s);
                expected.push(Exiting);
                owner.dispose();
                wait(&mut s, 300);
            } else if seed >> 30 < 2 {
                open.set(!present);
                frame(&mut s);
                if present {
                    remaining = 200;
                    expected.push(Exiting);
                } else {
                    remaining = 0;
                    expected.extend([Entering, Entered]);
                }
                present = !present;
            } else {
                let elapsed = u64::from(seed % 256).saturating_add(1);
                if remaining > 0 && elapsed >= remaining {
                    expected.push(Exited);
                }
                remaining = remaining.saturating_sub(elapsed);
                wait(&mut s, elapsed);
            }
            assert_eq!(take(&seen), expected, "step {step}, seed {seed}");
            // The row stays for 200 ms. Its shorter scrim must stay clear
            // after the fade or delayed step, even on render-only frames.
            let present = present && step != 35;
            let remaining = if step == 35 { 0 } else { remaining };
            commit.between(compositor.committed(), s.compositor().committed());
            compositor.apply(&mut commit);
            let mut check = gui::testing::MotionCheck::new("presence", &format!("step-{step}"), u64::from(seed));
            let age = 200_u64.saturating_sub(remaining).saturating_mul(1_000_000);
            let deadline = if delayed_step { 25_000_000_u64 } else { 64_000_000 };
            for ahead in
                gui::testing::MotionCheck::sample_times(250_000_000, deadline.saturating_sub(age), u64::from(seed))
            {
                let at = gui::clock::current_nanos().saturating_add(ahead);
                let scene = compositor.compose(at);
                let pixels = gpu.capture(scene, None, &mut glyphs).expect("compositor pixels");
                let elapsed = age.saturating_add(ahead);
                let white = if present {
                    0
                } else if delayed_step {
                    u64::from(elapsed >= 25_000_000).saturating_mul(255)
                } else {
                    elapsed.min(64_000_000).saturating_mul(255) / 64_000_000
                };
                // Cold raster of the declared frame: white canvas and one
                // square. It consumes neither the live display list nor its curves.
                let mut reference = gui::Pixels::new(80, 80).expect("reference raster");
                reference.fill([255; 4]);
                let shade = u8::try_from(white).expect("opacity in byte range");
                let mut square = gui::Pixels::new(16, 16).expect("scrim");
                square.fill([shade, shade, shade, 255]);
                reference.draw(&square, 0, 0, 1.0);
                let resting = present || elapsed >= 200_000_000;
                check
                    .frame(
                        at,
                        &pixels,
                        &pixels,
                        resting.then_some(&reference),
                        (!resting).then_some(&reference),
                    )
                    .expect("declared exit pose");
            }
        }
    }
}

#[cfg(debug_assertions)]
fn check_single_transform_text(seed: u32) {
    let target = Signal::new((0.0, 1.0, 0.0));
    let easing = Signal::new(gui::Easing::STANDARD);
    let mut s = scenario(move || {
        div()
            .background(gui::Color::WHITE)
            .child(
                div()
                    .position(gui::Position::Absolute)
                    .left(8.49)
                    .top(8.25)
                    .size(60.5)
                    .radius(8.0)
                    .overflow(gui::Overflow::Hidden)
                    .background(gui::Color::BLACK)
                    .duration_ms(150.0)
                    .ease(move || easing.get())
                    .transition(gui::Properties::TRANSFORM)
                    .rotate(move || target.get().0)
                    .scale(move || target.get().1)
                    .translate_x(move || gui::Calc::px(target.get().2))
                    .child(div().size(31.49).background(gui::Color::WHITE).child(gui::text("Abc"))),
            )
            .into_element()
    });
    let mut rng = gui::testing::Rng::new(u64::from(seed));
    let mut draw = || u8::try_from(rng.index(32)).expect("bounded sample");
    let zoom = 0.75 + f32::from(draw()) / 64.0;
    let travel = f32::from(draw()) + 0.375;
    for pose in [(360.0, 1.0, 0.0), (360.0, zoom, 0.0), (360.0, zoom, travel)] {
        target.set(pose);
        frame(&mut s);
        let start = gui::clock::current_nanos();
        let mut check = gui::testing::MotionCheck::new("presence", "single-transform-text", u64::from(seed));
        for ms in [35, 64 + u64::from(draw()), 105 + u64::from(draw()), 151] {
            s.check_motion_tick(&mut check, start.saturating_add(ms.saturating_mul(1_000_000)))
                .expect("transformed glyphs");
        }
    }
    let mut curves = [
        gui::Easing::CubicBezier(1.0, 0.0, 0.0, 1.0),
        gui::Easing::CubicBezier(0.9, 0.0, 0.1, 1.0),
        gui::Easing::CubicBezier(f32::from(draw()) / 32.0, -0.25, f32::from(draw()) / 32.0, 1.25),
    ];
    curves.rotate_left(rng.index(3));
    let mut angle = 360.0;
    for curve in curves {
        easing.set(curve);
        let turns = 100.0 + f32::from(u8::try_from(rng.index(64)).expect("turns"));
        angle += 360.0 * turns;
        target.set((angle, zoom, travel));
        frame(&mut s);
        let start = gui::clock::current_nanos();
        let mut check = gui::testing::MotionCheck::new("presence", "large-rotation", u64::from(seed));
        for ms in [75_u64, 151] {
            s.check_motion_tick(&mut check, start.saturating_add(ms.saturating_mul(1_000_000)))
                .expect("large rotation");
        }
    }
}

#[cfg(debug_assertions)]
fn check_fractional_retirement(seed: u32, gpu: &mut gui::gpu::GpuRenderer) {
    use gui::scene::Renderer;
    fn transform(rng: &mut gui::testing::Rng) -> (f32, f32, f32) {
        let mut draw = |n| u8::try_from(rng.index(n)).expect("bounded transform");
        let y = f32::from(draw(48)) * 0.25 - 4.0;
        match draw(6) {
            0 => return (y, 1.0, 360.0),
            1 => return (y, 1.0000001, 0.0),
            _ => {}
        }
        let scale = if draw(2) == 0 {
            1.0
        } else {
            0.75 + f32::from(draw(8)) / 16.0
        };
        let angle = if draw(2) == 0 { 0.0 } else { f32::from(draw(32)) - 16.0 };
        (y, scale, angle)
    }
    let open = Signal::new(false);
    let transitions = Signal::new(true);
    let mut rng = gui::testing::Rng::new(u64::from(seed));
    let position = 8.25 + f32::from(u8::try_from(rng.index(8)).expect("bounded position")) * 0.5;
    let target = Signal::new(transform(&mut rng));
    let child_ms = 70.0 + f32::from(u8::try_from(rng.index(60)).expect("bounded duration"));
    let shape = move |enter| {
        let child = div().size(14.5).child(gui::text("M").text_color(gui::Color::WHITE));
        let child = if enter {
            child.duration_ms(child_ms).animation(Animation::enter().zoom(0.9))
        } else {
            child
        };
        div()
            .position(gui::Position::Absolute)
            .left(position)
            .top(position)
            .size(17.5)
            .radius(4.5)
            .overflow(gui::Overflow::Hidden)
            .child(child)
            .background(gui::Color::BLACK)
    };
    let build = move || {
        div()
            .background(gui::Color::WHITE)
            .child(show(
                move || open.get(),
                move || {
                    let shape = shape(true).duration_ms(150.0);
                    if seed == 73 {
                        shape
                            .scale(0.9)
                            .translate_y(gui::Calc::px(1.5))
                            .animation(Animation::enter().fade(0.0))
                    } else {
                        shape
                            .transition(move || {
                                if transitions.get() {
                                    gui::Properties::TRANSFORM
                                } else {
                                    gui::Properties::OPACITY
                                }
                            })
                            .translate_y(move || gui::Calc::px(target.get().0))
                            .scale(move || target.get().1)
                            .rotate(move || target.get().2)
                            .animation(Animation::enter().zoom(0.8))
                    }
                },
            ))
            .into_element()
    };
    let dpr = if seed == 191 { 1.5 } else { 1.0 };
    let mut s = Scenario::measuring(build, 80, 80, dpr).expect("scenario");
    s.play_motion();
    frame(&mut s);
    open.set(true);
    frame(&mut s);
    let start = gui::clock::current_nanos();
    let mut check = gui::testing::MotionCheck::new("presence", "fractional-zoom", u64::from(seed));
    for offset in gui::testing::MotionCheck::sample_times(180_000_000, 150_000_000, u64::from(seed)) {
        s.check_motion_tick(&mut check, start.saturating_add(offset))
            .expect("retirement matches resting paint");
    }
    if seed != 73 {
        for step in 0..6 {
            let start = gui::clock::current_nanos();
            let mut check = gui::testing::MotionCheck::new("presence", &format!("retarget-{step}"), u64::from(seed));
            check.expect_start(start, s.shot(false).expect("before retarget"));
            transitions.set(true);
            target.set(transform(&mut rng));
            frame(&mut s);
            s.check_motion_tick(&mut check, start).expect("continuous retarget");
            let ms = u8::try_from(rng.index(60)).expect("bounded switch time");
            let switch = u64::from(ms.saturating_add(1)).saturating_mul(1_000_000);
            s.check_motion_tick(&mut check, start.saturating_add(switch))
                .expect("before list change");
            transitions.set(false);
            frame(&mut s);
            let end = if step % 2 == 0 {
                switch.saturating_add(9_000_000)
            } else {
                150_000_001
            };
            s.check_motion_tick(&mut check, start.saturating_add(end))
                .expect("continued track or retirement");
        }
        // Every seed exercises a nonzero destination phase together with a
        // scale change. A cold mount supplies the pivot independently.
        target.set((0.0, 1.0, 0.0));
        frame(&mut s);
        let phase = (32.0 + f32::from(u8::try_from(rng.index(17)).expect("fraction"))) / 100.0;
        let travel = phase / dpr;
        let zoom = 1.5 + f32::from(u8::try_from(rng.index(12)).expect("scale")) / 16.0;
        transitions.set(true);
        target.set((travel, zoom, 0.0));
        frame(&mut s);
        let end = s.motion_deadline().expect("generated transform run");
        let mut scene = s.compositor().compose(end).clone();
        let shown = gpu
            .capture(&scene, None, s.compositor().glyphs())
            .expect("generated deadline");
        let mut rest = Scenario::measuring(
            move || {
                div()
                    .background(gui::Color::WHITE)
                    .child(shape(false).translate_y(gui::Calc::px(travel)).scale(zoom))
            },
            80,
            80,
            dpr,
        )
        .expect("independent resting mount");
        frame(&mut rest);
        let expected = rest.shot(false).expect("resting pixels");
        assert!(shown.data() == expected.data(), "destination pivot, seed {seed}");

        let id = scene
            .compositing
            .moving
            .iter()
            .find_map(|m| m.transform)
            .expect("moving transform");
        let matrix = scene
            .properties
            .transforms
            .get_mut(usize::try_from(id).expect("transform index"))
            .and_then(|t| t.matrix.as_mut())
            .expect("scale matrix");
        matrix.origin.1 -= phase;
        let broken = gpu
            .capture(&scene, None, s.compositor().glyphs())
            .expect("flight pivot at deadline");
        assert!(broken.data() != expected.data(), "detect the stale pivot, seed {seed}");
    }
}

#[test]
fn batch_stage_work_is_once_per_row_and_stable_between_deadlines() {
    let mut small_work = None;
    for count in [16_u32, 64] {
        let rows = Signal::new((0..count).collect::<Vec<_>>());
        let events = Rc::new(RefCell::new(vec![]));
        let log = events.clone();
        let mut s = scenario(move || {
            let log = log.clone();
            div()
                .child(each(
                    move || rows.get(),
                    |k| *k,
                    move |row| {
                        let log = log.clone();
                        let key = row.key();
                        leaf(move |stage| log.borrow_mut().push((key, stage)))
                    },
                ))
                .into_element()
        });
        events.borrow_mut().clear();
        rows.set(vec![]);
        let close = s.frame("clear rows").expect("frame");
        let work: u64 = [
            close.visits.resolved,
            close.visits.walked,
            close.visits.placed,
            close.bindings,
        ]
        .into_iter()
        .sum();
        if let Some(base) = small_work {
            assert!(
                work <= u64::saturating_mul(4, base),
                "4x the rows took {work} visits and bindings, up from {base}"
            );
        } else {
            small_work = Some(work);
        }
        for _ in 0..4 {
            wait(&mut s, 25);
            assert_eq!(events.borrow().len(), usize::try_from(count).expect("batch size"));
            assert_eq!(s.frame("steady").expect("frame").bindings, 0);
        }
        wait(&mut s, 105);
        let mut actual = events.take();
        actual.sort_by_key(|&(key, _)| key);
        let expected: Vec<_> = (0..count).flat_map(|key| [(key, Exiting), (key, Exited)]).collect();
        assert_eq!(actual, expected);
    }
}
