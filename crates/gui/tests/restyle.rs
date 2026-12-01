//! GUI-RESTYLE (D143): a parent restyle is a tracked write on the child style.

#![expect(clippy::expect_used, reason = "a missing scenario node fails the test")]

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn scene(build: impl Fn() -> Element + Clone + 'static) -> Result<Scenario, ScenarioError> {
    Scenario::measuring(move || div().child(build()).into_element(), 200, 120, 1.0)
}

fn height(s: &Scenario) -> f32 {
    s.last()
        .nodes
        .iter()
        .find(|n| n.name == Some("viewport"))
        .expect("mounted viewport")
        .bounds(gui::inspect::OUTSIDE)
        .height
}

#[test]
fn static_restyles_keep_no_trackers_and_changed_ops_can_subscribe() -> Result<(), ScenarioError> {
    let mode = Signal::new(0);
    let height = Signal::new(4.0);
    let mut s = scene(move || {
        div()
            .children((0..64).map(|i| {
                gui::component::dynamic_view(
                    move || mode.get(),
                    move |mode| {
                        let child = div().height(4.0).into_element();
                        match mode {
                            0 => child,
                            2 if i == 0 => child.restyle(move |s| s.height(height.get())),
                            _ => child.restyle(|s| s.height(4.0)),
                        }
                    },
                )
            }))
            .into_element()
    })?;
    s.settle()?;
    let baseline = s.read(|| gui::reactive::graph().renders);
    s.act("place 64 static restyles", || mode.set(1));
    s.settle()?;
    assert_eq!(s.read(|| gui::reactive::graph().renders), baseline);
    s.act("replace one with a reactive restyle", || mode.set(2));
    s.settle()?;
    s.act("resize", || height.set(8.0));
    assert_eq!(s.frame("one binding")?.bindings, 1);
    assert_eq!(s.frame("steady")?.bindings, 0);
    Ok(())
}

#[test]
fn a_dependency_free_restyle_can_subscribe_when_a_child_write_changes() -> Result<(), ScenarioError> {
    let caller = Signal::new(4.0);
    let parent = Signal::new(24.0);
    let mut s = scene(move || {
        div()
            .named("viewport")
            .height(move || caller.get())
            .into_element()
            .restyle(move |style| {
                if style.height == Length::Px(8.0) {
                    style.height(parent.get())
                } else {
                    style
                }
            })
    })?;
    s.settle()?;
    assert_eq!(height(&s), 4.0);
    s.act("child enables override", || caller.set(8.0));
    s.settle()?;
    assert_eq!(height(&s), 24.0);
    s.act("parent changes override", || parent.set(32.0));
    assert_eq!(s.frame("one binding")?.bindings, 1);
    assert_eq!(height(&s), 32.0);
    Ok(())
}

#[test]
fn conditional_height_restores_the_latest_caller_height() -> Result<(), ScenarioError> {
    for bound in [false, true] {
        let auto = Signal::new(false);
        let caller = Signal::new(42.0);
        let mut s = scene(move || {
            component(move || {
                let viewport = div().named("viewport").height(42.0);
                let viewport = if bound {
                    viewport.height(move || caller.get())
                } else {
                    viewport
                };
                viewport
                    .into_element()
                    .restyle(move |style| if auto.get() { style.height(18.0) } else { style })
            })
            .into_element()
        })?;
        s.settle()?;
        assert_eq!(height(&s), 42.0);
        s.act("auto", || auto.set(true));
        s.settle()?;
        assert_eq!(height(&s), 18.0);
        s.act("child writes", || caller.set(64.0));
        s.settle()?;
        assert_eq!(height(&s), 18.0);
        s.act("caller", || auto.set(false));
        s.settle()?;
        assert_eq!(height(&s), if bound { 64.0 } else { 42.0 });
    }
    Ok(())
}

#[test]
#[expect(clippy::print_stdout, reason = "score consumes the measure")]
fn toggle_measure() -> Result<(), ScenarioError> {
    let active = Signal::new(false);
    let mut s = scene(move || {
        component(move || div().height(20.0))
            .into_element()
            .restyle(move |s| if active.get() { s.height(10.0) } else { s })
    })?;
    s.settle()?;
    let before = gui::component::stats();
    s.act("toggle", || active.set(true));
    let frame = s.frame("toggle")?;
    let after = gui::component::stats();
    assert_eq!((after.setups, after.unmounts), (before.setups, before.unmounts));
    assert_eq!((frame.bindings, frame.visits.resolved), (1, 1));
    assert!(frame.setups.is_empty());
    println!(
        "RESTYLE-MEASURE toggle: setups 0 unmounts 0 bindings {}",
        frame.bindings
    );
    assert_eq!(s.frame("steady")?.bindings, 0);
    Ok(())
}

#[test]
fn nested_text_root_keeps_inner_and_outer_order() -> Result<(), ScenarioError> {
    let layer = gui::deferred(gui::Positioning::Fill, div().layer(gui::Layer::new()))
        .into_element()
        .restyle(|_| unreachable!("a layer has no style root"));
    assert!(matches!(layer, Element::Deferred(_)));
    let active = Signal::new(false);
    let mut s = scene(move || {
        component(|| {
            component(|| gui::text("x").named("viewport"))
                .into_element()
                .restyle(|s| s.height(20.0))
        })
        .into_element()
        .restyle(move |s| if active.get() { s.height(40.0) } else { s })
    })?;
    s.settle()?;
    assert_eq!(height(&s), 20.0);
    s.act("override", || active.set(true));
    assert_eq!(s.frame("parent only")?.bindings, 1);
    assert_eq!(height(&s), 40.0);
    Ok(())
}

#[test]
#[cfg(debug_assertions)]
fn cold_replay_cannot_subscribe_the_live_node() -> Result<(), ScenarioError> {
    let live = Signal::new(false);
    let cold = Signal::new(false);
    let mut s = scene(move || {
        component(move || {
            let mounted_world = gui::engine::WorldCell::new("restyle mount", ());
            div().into_element().restyle(move |style| {
                if mounted_world.is_here() {
                    live.get()
                } else {
                    cold.get()
                };
                style
            })
        })
        .into_element()
    })?;
    s.check_cold(true);
    s.settle()?;
    s.act("cold dependency", || cold.set(true));
    assert_eq!(s.frame("no live resolve")?.bindings, 0);
    s.act("live dependency", || live.set(true));
    assert_eq!(s.frame("live resolve")?.bindings, 1);
    Ok(())
}

#[test]
fn first_replay_panic_leaves_the_child_height() -> Result<(), ScenarioError> {
    let shown = Signal::new(false);
    let valid = Signal::new(false);
    let mut s = scene(move || {
        gui::component::show(
            move || shown.get(),
            move || {
                div().named("viewport").height(12.0).into_element().restyle(move |s| {
                    assert!(valid.get(), "first replay");
                    s.height(24.0)
                })
            },
        )
        .into_element()
    })?;
    s.settle()?;
    s.act("mount", || shown.set(true));
    assert!(catch_unwind(AssertUnwindSafe(|| s.settle())).is_err());
    assert_eq!(height(&s), 12.0);
    s.act("recover", || valid.set(true));
    s.settle()?;
    assert_eq!(height(&s), 24.0);
    Ok(())
}

#[test]
fn late_restyle_replaces_the_dependencies_of_the_live_node() -> Result<(), ScenarioError> {
    let placed = Signal::new(false);
    let enabled = Signal::new(false);
    let child = Signal::new(42.0);
    let mut s = scene(move || {
        let node = div().named("viewport").height(10.0).into_element();
        node.restyle(move |s| {
            if placed.get() && enabled.get() {
                s.height(child.get())
            } else {
                s
            }
        })
    })?;
    s.check_cold(true);
    s.settle()?;
    s.act("place", || placed.set(true));
    s.settle()?;
    s.act("read child", || enabled.set(true));
    let f = s.frame("read child")?;
    assert!(f.setups.is_empty());
    assert_eq!(f.bindings, 1);
    assert_eq!(height(&s), 42.0);
    s.act("release child", || enabled.set(false));
    s.settle()?;
    s.act("unobserved", || child.set(70.0));
    assert_eq!(s.frame("steady")?.bindings, 0);
    Ok(())
}

#[test]
fn panicking_replay_holds_the_last_style_then_recovers() -> Result<(), ScenarioError> {
    let n = Signal::new(20.0);
    let mut s = scene(move || {
        component(move || {
            div().named("viewport").height(12.0).into_element().restyle(move |s| {
                let h = n.get();
                assert!(h > 0.0, "restyle height");
                s.height(h)
            })
        })
        .into_element()
    })?;
    s.settle()?;
    s.act("bad height", || n.set(0.0));
    assert!(catch_unwind(AssertUnwindSafe(|| s.settle())).is_err());
    assert_eq!(height(&s), 20.0);
    s.act("recover", || n.set(30.0));
    s.settle()?;
    assert_eq!(height(&s), 30.0);
    Ok(())
}

#[test]
#[cfg(debug_assertions)]
fn writing_in_a_restyle_faults_at_resolve() -> Result<(), ScenarioError> {
    let trigger = Signal::new(false);
    let target = Signal::new(false);
    let mut s = scene(move || {
        component(move || {
            div().into_element().restyle(move |s| {
                if trigger.get() {
                    target.set(true);
                }
                s
            })
        })
        .into_element()
    })?;
    s.settle()?;
    s.act("illegal write", || trigger.set(true));
    assert!(catch_unwind(AssertUnwindSafe(|| s.settle())).is_err());
    assert!(!s.read(|| target.get_untracked()));
    Ok(())
}

#[test]
fn disposal_cancels_a_queued_restyle() -> Result<(), ScenarioError> {
    let shown = Signal::new(true);
    let active = Signal::new(false);
    let mut s = scene(move || {
        gui::component::show(
            move || shown.get(),
            move || {
                div()
                    .named("viewport")
                    .height(10.0)
                    .into_element()
                    .restyle(move |s| if active.get() { s.height(20.0) } else { s })
            },
        )
        .into_element()
    })?;
    s.settle()?;
    s.act("live", || active.set(true));
    assert_eq!(s.frame("live")?.bindings, 1);
    s.act("toggle and dispose", || {
        active.set(false);
        shown.set(false);
    });
    assert_eq!(s.frame("removed")?.bindings, 0);
    assert!(s.last().nodes.iter().all(|n| n.name != Some("viewport")));
    Ok(())
}

#[test]
fn a_frozen_restyle_only_row_keeps_its_height() -> Result<(), ScenarioError> {
    let shown = Signal::new(true);
    let h = Signal::new(18.0);
    let mut s = scene(move || {
        gui::component::show(
            move || shown.get(),
            move || {
                div()
                    .named("viewport")
                    .duration_ms(2000.0)
                    .exit_animation(gui::Animation::exit().fade(0.0))
                    .into_element()
                    .restyle(move |s| s.height(h.get()))
            },
        )
        .into_element()
    })?;
    s.play_motion();
    s.settle()?;
    s.act("leave", || shown.set(false));
    s.settle()?;
    s.act("frozen", || h.set(36.0));
    assert_eq!(s.frame("held")?.bindings, 0);
    assert_eq!(height(&s), 18.0);
    s.act("revive", || shown.set(true));
    s.settle()?;
    assert_eq!(height(&s), 36.0);
    Ok(())
}

#[test]
fn mixed_child_writes_precede_both_parent_restyles() -> Result<(), ScenarioError> {
    let h = Signal::new(25.0);
    let active = Signal::new(true);
    let mut s = scene(move || {
        component(move || {
            let mut node = div()
                .named("viewport")
                .height(8.0)
                .height(move || h.get())
                .into_element();
            node.style_mut().expect("box").height = Length::Px(12.0);
            node.restyle(|s| s.height(30.0))
                .restyle(move |s| if active.get() { s.height(40.0) } else { s })
        })
        .into_element()
    })?;
    s.settle()?;
    assert_eq!(height(&s), 40.0);
    s.act("release", || active.set(false));
    assert_eq!(s.frame("inner wins")?.bindings, 1);
    assert_eq!(height(&s), 30.0);
    Ok(())
}
