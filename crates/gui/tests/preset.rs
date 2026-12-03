//! GUI-PRESET failure-class tests (D187). See docs/m10/gui-preset-brief.md.

use gui::prelude::*;
use gui::value::Preset;
use gui::{Scenario, ScenarioError, Signal, div};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn heights(s: &Scenario) -> Vec<f32> {
    s.last()
        .nodes
        .iter()
        .filter(|n| n.name == Some("row"))
        .map(|n| n.bounds(gui::inspect::OUTSIDE).height)
        .collect()
}

#[test]
fn nested_preset_holds_the_version_it_published() -> Result<(), ScenarioError> {
    let owner = gui::reactive::Scope::new();
    let h = Signal::new(14.0);
    let w = Signal::new(50.0);
    let inner = owner.run(|| Preset::new(|s| s.height(move || h.get())));
    let outer = Preset::new(|s| s.preset(&inner).width(move || w.get()));
    let mut s = Scenario::measuring(move || div().child(div().named("row").preset(&outer)), 120, 120, 1.0)?;
    s.settle()?;
    s.act("resize", || h.set(28.0));
    s.settle()?;
    assert_eq!(heights(&s), [28.0]);
    s.act("dispose inner and change outer width", || {
        owner.dispose();
        w.set(60.0);
    });
    s.settle()?;
    assert_eq!(heights(&s), [28.0]);
    Ok(())
}

#[test]
fn nested_and_direct_users_share_one_evaluation() -> Result<(), ScenarioError> {
    let height = Signal::new(14.0);
    let inner = Preset::new(|s| s.height(move || height.get()));
    let outer = Preset::new(|s| s.preset(&inner).width(50.0));
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().named("row").preset(&outer))
                .child(div().named("row").preset(&inner))
        },
        120,
        120,
        1.0,
    )?;
    assert_eq!(s.frame("first use")?.bindings, 1);
    s.act("change both", || height.set(28.0));
    assert_eq!(s.frame("switch")?.bindings, 1);
    assert_eq!(heights(&s), [28.0; 2]);
    Ok(())
}

#[test]
fn equal_preset_output_skips_row_replay() -> Result<(), ScenarioError> {
    let input = Signal::new(1_u8);
    let p = Preset::new(|s| s.height(move || if input.get() > 0 { 20.0 } else { 9.0 }));
    let count = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let runs = count.clone();
    let mut s = Scenario::measuring(
        move || {
            div().child(div().named("row").preset(&p).into_element().restyle(move |s| {
                if !gui::engine::forking() {
                    runs.set(runs.get().saturating_add(1));
                }
                s
            }))
        },
        100,
        100,
        1.0,
    )?;
    s.settle()?;
    let before = count.get();
    assert!(before > 0);
    s.act("same projection", || input.set(2));
    assert_eq!(s.frame("unchanged style")?.bindings, 1);
    assert_eq!(count.get(), before);
    assert_eq!(heights(&s), [20.0]);
    Ok(())
}

#[test]
fn grouped_corner_setters_match_inline_for_generated_shapes() {
    for seed in gui::testing::seeds(4, &[187]) {
        let mut rng = gui::testing::Rng::new(seed);
        for _ in 0..16 {
            let a = 2.0 + rng.unit();
            let b = 3.0 + rng.unit();
            let shape = gui::Shape::Superellipse {
                radii: gui::Corners::all(a),
                k: 2.0 + rng.unit(),
            };
            let p = Preset::new(|s| s.radius_top(a).radius_bottom(b));
            let mut inline = div().shape(move || shape).radius_top(a).radius_bottom(b);
            let mut grouped = div().shape(move || shape).preset(&p);
            let resolve = |node: &mut gui::Div| {
                let (fixed, bindings) = node.style_and_bindings();
                let mut result = fixed.clone();
                if let Some(bindings) = bindings {
                    bindings.apply_to(&mut result);
                }
                result.shape
            };
            assert_eq!(resolve(&mut grouped), resolve(&mut inline));
        }
    }
}

#[test]
fn fixed_preset_values_are_available_to_following_helpers() {
    let inner = Preset::new(|s| s.opacity(0.25));
    let p = Preset::new(|s| s.preset(&inner).background(gui::Color::BLACK));
    let mut row = div().preset(&p);
    let base = row.style_mut();
    assert_eq!((base.opacity, base.background), (0.25, Some(gui::Color::BLACK)));
}

#[test]
fn external_row_follows_a_revived_preset_owner() -> Result<(), ScenarioError> {
    use std::{cell::OnceCell, rc::Rc};
    for seed in gui::testing::seeds(2, &[187]) {
        let mut rng = gui::testing::Rng::new(seed);
        let slot = Rc::new(OnceCell::<Preset>::new());
        let shown = Signal::new(true);
        let consumer = Signal::new(false);
        let h = Signal::new(14.0);
        let mut s = Scenario::measuring(
            move || {
                let provider = slot.clone();
                div()
                    .child(gui::component::show(
                        move || shown.get(),
                        move || {
                            provider.get_or_init(|| Preset::new(|s| s.height(move || h.get())));
                            div()
                                .height(4.0)
                                .duration_ms(2000.0)
                                .exit_animation(gui::Animation::exit().fade(0.0))
                        },
                    ))
                    .child(gui::component::show(
                        move || consumer.get(),
                        move || div().named("row").when_some(slot.get(), |row, p| row.preset(p)),
                    ))
            },
            200,
            200,
            1.0,
        )?;
        s.play_motion();
        s.settle()?;
        s.act("mount external consumer", || consumer.set(true));
        s.settle()?;
        assert_eq!(heights(&s), [14.0]);
        let mut last = 14.0;
        for _ in 0..3 {
            s.act("leave", || shown.set(false));
            s.settle()?;
            let next = 20.0 + f32::from(u8::try_from(rng.below(9)).unwrap_or_default());
            s.act("edit frozen provider", || h.set(next));
            s.settle()?;
            assert_eq!(heights(&s), [last]);
            s.act("revive", || shown.set(true));
            s.settle()?;
            assert_eq!(heights(&s), [next]);
            for _ in 0..2 {
                last = 30.0 + f32::from(u8::try_from(rng.below(19)).unwrap_or_default());
                s.act("edit revived provider", || h.set(last));
                s.settle()?;
                assert_eq!(heights(&s), [last]);
            }
        }
    }
    Ok(())
}

gui::engine_local! {
    [Shared("the default preset and its design signal are owned by this thread")]
    static DEFAULT_PRESET: (Signal<f32>, Preset) = {
        let height = Signal::new(10.0);
        (height, Preset::new(|s| s.height(move || height.get()).width(move || height.get())))
    };
}

#[test]
fn shared_initializer_defers_setters_until_first_use() -> Result<(), ScenarioError> {
    let _previous = gui::component::take_bindings();
    let (height, preset) = DEFAULT_PRESET.with(Clone::clone);
    assert_eq!(gui::component::take_bindings(), 0);
    let more = Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            let first = div().named("row").preset(&preset);
            div().child(first).child(gui::component::show(
                move || more.get(),
                move || div().children((0..15).map(|_| div().named("row").preset(&preset))),
            ))
        },
        200,
        300,
        1.0,
    )?;
    assert_eq!(s.frame("first use")?.bindings, 2);
    assert_eq!(heights(&s), [10.0]);
    s.act("mount fifteen more rows", || more.set(true));
    assert_eq!(s.frame("mount")?.bindings, 0);
    s.act("switch", || height.set(14.0));
    assert_eq!(s.frame("switch")?.bindings, 2);
    assert_eq!(heights(&s), [14.0; 16]);
    Ok(())
}

#[test]
fn faults_hold_the_previous_version_and_recover() -> Result<(), ScenarioError> {
    let mode = Signal::new(0);
    let target = Signal::new(0);
    let mut s = Scenario::measuring(
        move || {
            let p = Preset::new(|s| {
                s.height(move || match mode.get() {
                    1 => panic!("failed preset"),
                    2 => {
                        target.set(1);
                        32.0
                    }
                    3 => 30.0,
                    _ => 20.0,
                })
            });
            div()
                .child(div().named("row").preset(&p))
                .child(div().named("row").preset(&p))
                .into_element()
        },
        240,
        200,
        1.0,
    )?;
    s.settle()?;
    for bad in [1, 2] {
        s.act("fault", || mode.set(bad));
        assert!(catch_unwind(AssertUnwindSafe(|| s.settle())).is_err());
        assert_eq!(heights(&s), [20.0; 2]);
        assert_eq!(s.read(|| target.get_untracked()), 0);
    }
    s.act("recover", || mode.set(3));
    s.settle()?;
    assert_eq!(heights(&s), [30.0; 2]);
    Ok(())
}

#[test]
fn disposed_provider_retains_its_last_version() -> Result<(), ScenarioError> {
    let scope = gui::reactive::Scope::new();
    let h = Signal::new(14.0);
    let p = scope.run(|| Preset::new(|s| s.height(move || h.get())));
    let mut s = Scenario::measuring(move || div().child(div().named("row").preset(&p)), 100, 100, 1.0)?;
    s.settle()?;
    s.act("dispose and switch", || {
        scope.dispose();
        h.set(28.0);
    });
    s.settle()?;
    assert_eq!(heights(&s), [14.0]);
    Ok(())
}

#[test]
fn leaving_row_holds_then_reads_current_version() -> Result<(), ScenarioError> {
    let shown = Signal::new(true);
    let h = Signal::new(14.0);
    let mut s = Scenario::measuring(
        move || {
            let p = Preset::new(|s| s.height(move || h.get()));
            div()
                .child(gui::component::show(
                    move || shown.get(),
                    move || {
                        div()
                            .named("row")
                            .duration_ms(2000.0)
                            .exit_animation(gui::Animation::exit().fade(0.0))
                            .preset(&p)
                    },
                ))
                .into_element()
        },
        100,
        100,
        1.0,
    )?;
    s.play_motion();
    s.settle()?;
    s.act("leave", || shown.set(false));
    s.settle()?;
    s.act("switch", || h.set(28.0));
    s.settle()?;
    assert_eq!(heights(&s), [14.0]);
    s.act("revive", || shown.set(true));
    s.settle()?;
    assert_eq!(heights(&s), [28.0]);
    Ok(())
}

#[test]
fn field_ownership_in_every_setter_order() -> Result<(), ScenarioError> {
    let h = Signal::new(12.0);
    let p = Preset::new(|s| s.width(21.0).height(move || h.get()));
    let waits = p.clone();
    let mut s = Scenario::measuring(
        move || {
            div()
                .children(
                    [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]].map(|order| {
                        order.into_iter().fold(div().named("row"), |row, op| match op {
                            0 => row.preset(&p),
                            1 => row.height(8.0),
                            _ => row.height(move || h.get() + 1.0),
                        })
                    }),
                )
                .child(div().named("row").preset(&p).size(5.0))
        },
        120,
        240,
        1.0,
    )?;
    s.settle()?;
    assert_eq!(heights(&s), [13.0, 8.0, 13.0, 12.0, 8.0, 12.0, 5.0]);
    assert_eq!(waits.waiters(), 6);
    s.act("switch", || h.set(17.0));
    s.settle()?;
    assert_eq!(heights(&s), [18.0, 8.0, 18.0, 17.0, 8.0, 17.0, 5.0]);
    Ok(())
}

#[test]
fn constructing_a_preset_per_row_counts_every_setter() -> Result<(), ScenarioError> {
    let h = Signal::new(4.0);
    let _previous = gui::component::take_bindings();
    let rows: Vec<_> = (0..16).map(|_| Preset::new(|s| s.height(move || h.get()))).collect();
    assert_eq!(gui::component::take_bindings(), 0);
    let mut s = Scenario::measuring(
        move || div().children(rows.iter().map(|p| div().preset(p))),
        160,
        160,
        1.0,
    )?;
    assert_eq!(s.frame("first use of each row's preset")?.bindings, 16);
    Ok(())
}

#[test]
fn seeded_switches_and_window_edits_match_cold() -> Result<(), ScenarioError> {
    for seed in gui::testing::seeds(4, &[187]) {
        check_window(seed)?;
    }
    Ok(())
}

fn check_window(seed: u64) -> Result<(), ScenarioError> {
    let mut rng = gui::testing::Rng::new(seed);
    let h = Signal::new(12.0);
    let keys = Signal::new(vec![0_u8, 1, 2]);
    let shown = Signal::new(true);
    let displayed = Signal::new(true);
    let curve = Signal::new(3.0);
    let top = rng.unit() * 5.0;
    let bottom = rng.unit() * 5.0;
    let shape = move || gui::Shape::Superellipse {
        radii: gui::Corners::all(1.0),
        k: curve.get(),
    };
    let p = Preset::new(|s| {
        s.width(24.0)
            .height(move || h.get())
            .radius_top(top)
            .radius_bottom(bottom)
    });
    let mut s = Scenario::measuring(
        move || {
            div()
                .display(move || {
                    if displayed.get() {
                        gui::Display::Block
                    } else {
                        gui::Display::None
                    }
                })
                .child(gui::component::each(
                    move || keys.get(),
                    |k| *k,
                    move |k| {
                        let p = p.clone();
                        gui::component::show(
                            move || shown.get(),
                            move || {
                                let row = div().named("row").shape(shape);
                                match k.key() % 3 {
                                    0 => row.height(7.0).preset(&p),
                                    1 => row.preset(&p).height(9.0),
                                    _ => row.preset(&p).height(move || h.get() + 1.0),
                                }
                            },
                        )
                    },
                ))
                .into_element()
        },
        200,
        240,
        1.0,
    )?;
    s.check_cold(true);
    s.settle()?;
    for _ in 0..48 {
        match rng.below(5) {
            0 => s.act("switch", || {
                h.set(10.0 + f32::from(u8::try_from(rng.below(20)).unwrap_or_default()))
            }),
            1 => s.act("window", || keys.set((0..8).filter(|_| rng.below(2) == 1).collect())),
            2 => s.act("visibility", || shown.set(!shown.get_untracked())),
            3 => s.act("display", || displayed.set(!displayed.get_untracked())),
            _ => s.act("change curve", || curve.set(2.0 + rng.unit())),
        }
        s.settle()?;
        let expected = s.read(|| {
            keys.get_untracked()
                .into_iter()
                .filter(|_| shown.get_untracked() && displayed.get_untracked())
                .map(|k| match k % 3 {
                    0 => h.get_untracked(),
                    1 => 9.0,
                    _ => h.get_untracked() + 1.0,
                })
                .collect::<Vec<_>>()
        });
        assert_eq!(heights(&s), expected);
        let inline = s.read(|| {
            gui::Style::default()
                .shape(shape())
                .radius_top(top)
                .radius_bottom(bottom)
        });
        for row in s.last().nodes.iter().filter(|n| n.name == Some("row")) {
            assert_eq!(row.look.shape, inline.shape, "seed {seed}");
        }
    }
    Ok(())
}

#[test]
#[expect(clippy::print_stdout, reason = "score reads the deterministic counts")]
fn preset_measure() -> Result<(), ScenarioError> {
    let control = window_measure(false)?;
    let preset = window_measure(true)?;
    for ((step, baseline), (_, shared)) in control.into_iter().zip(preset) {
        let extra = shared.bindings.abs_diff(baseline.bindings);
        assert!(shared.bindings >= baseline.bindings);
        assert_eq!(extra, if step == "switch" { 2 } else { 0 });
        assert_eq!(shared.trackers, baseline.trackers);
        println!(
            "PRESET-MEASURE {step}: bindings {extra} total_bindings {} fixed_row_bindings {} setups {} unmounts {} mounted {}",
            shared.bindings, baseline.bindings, shared.setups, shared.unmounts, shared.mounted
        );
    }
    Ok(())
}

struct WindowCounts {
    bindings: u64,
    setups: u64,
    unmounts: u64,
    trackers: usize,
    mounted: usize,
}

fn window_measure(shared: bool) -> Result<Vec<(&'static str, WindowCounts)>, ScenarioError> {
    use gui::list::{ListState, virtual_each};
    let state = ListState::new(20.0);
    let design = Signal::new(0.5_f32);
    let _prior = gui::component::take_bindings();
    let p = Preset::new(|s| {
        s.height(20.0)
            .opacity(move || design.get())
            .width(move || design.get() * 100.0)
    });
    assert_eq!(gui::component::take_bindings(), 0);
    // Measure the shared cost once, before measuring the cost to add a window of users.
    let first = p.clone();
    let mut first_use = Scenario::measuring(move || div().preset(&first), 160, 160, 1.0)?;
    assert_eq!(first_use.frame("first use")?.bindings, 2);
    drop(first_use);
    assert_eq!(p.waiters(), 0);
    let rows = p.clone();
    let mut s = Scenario::measuring(
        move || {
            virtual_each(
                &state,
                || 10_000,
                |i| i,
                move |_| {
                    let row = div().named("row");
                    if shared {
                        row.preset(&rows)
                    } else {
                        row.height(20.0).opacity(0.5).width(50.0)
                    }
                },
            )
            .size(160.0)
        },
        160,
        160,
        1.0,
    )?;
    let mut counts = Vec::new();
    let initial_trackers = s.read(|| gui::reactive::graph().renders);
    for step in ["mount", "switch", "scroll"] {
        let before = gui::component::stats();
        match step {
            "switch" => s.act(step, || design.set(0.75)),
            "scroll" => s.act(step, || state.scroll_to_fraction(0.75)),
            _ => (),
        }
        let frame = s.frame(step)?;
        let after = gui::component::stats();
        let setups = after.setups.abs_diff(before.setups);
        let unmounts = after.unmounts.abs_diff(before.unmounts);
        if step == "switch" {
            assert_eq!((setups, unmounts), (0, 0));
        }
        let mounted = heights(&s).len();
        assert!(mounted > 0 && mounted < 100);
        assert_eq!(p.waiters(), if shared { mounted } else { 0 });
        let trackers = s.read(|| gui::reactive::graph().renders).abs_diff(initial_trackers);
        counts.push((
            step,
            WindowCounts {
                bindings: frame.bindings,
                setups,
                unmounts,
                trackers,
                mounted,
            },
        ));
    }
    drop(s);
    assert_eq!(p.waiters(), 0);
    Ok(counts)
}
