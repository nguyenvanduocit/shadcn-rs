//! D137. Exercise sequential focus through input, including carrier lifetime.
#![expect(clippy::expect_used, reason = "a failed frame fails the scenario")]

use gui::prelude::*;
use gui::{FocusHandle, Layer, Modifiers, NamedKey, NodeRef, Positioning, Scenario, Signal, deferred, div};

fn next(s: &mut Scenario, from: FocusHandle, to: FocusHandle) {
    s.act("focus", || from.focus());
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle().expect("tab");
    assert!(s.read(|| to.is_focused()));
}

#[test]
fn gui_span_seeded_dispatch_follows_text_order_after_bound_edits() {
    use gui::testing::{Rng, run_seeded};
    use std::{cell::Cell, rc::Rc};

    run_seeded(4, &[], |seed| {
        let reset = FocusHandle::new();
        let handles: [FocusHandle; 5] = std::array::from_fn(|_| FocusHandle::new());
        let state = Signal::new(vec![0_usize, 1, 2]);
        let clicked = Rc::new(Cell::new(None));
        let seen = clicked.clone();
        let mut s = Scenario::measuring(
            move || {
                let seen = seen.clone();
                div()
                    .child(div().track_focus(reset).height(10.0))
                    .child(gui::text_spans(move || {
                        state
                            .get()
                            .into_iter()
                            .flat_map(|key| {
                                let seen = seen.clone();
                                [
                                    gui::span(format!("span {key} ends on another line")).acts(|a| {
                                        a.key(u64::try_from(key).expect("small key"))
                                            .track_focus(*handles.get(key).expect("span handle"))
                                            .on_click(move |_| seen.set(Some(key)))
                                    }),
                                    gui::span(" "),
                                ]
                            })
                            .collect()
                    }))
            },
            145,
            320,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("mount");
        let mut rng = Rng::new(seed);
        let mut expected = vec![0, 1, 2];
        for step in 0..24 {
            let key = usize::try_from(rng.below(5)).expect("small index");
            match expected.iter().position(|&old| old == key) {
                Some(i) if rng.chance(0.5) => expected.swap(0, i),
                Some(i) if expected.len() > 1 => {
                    expected.remove(i);
                }
                Some(_) => {}
                None => expected.insert(0, key),
            }
            s.act("edit spans", || state.set(expected.clone()));
            s.settle().expect("paragraph resolves");
            s.act("start at the sentinel", || reset.focus());
            for &key in &expected {
                s.press(NamedKey::Tab, Modifiers::default());
                s.settle().expect("tab");
                assert!(
                    s.read(|| handles.get(key).is_some_and(|handle| handle.is_focused())),
                    "seed {seed} at step {step}: {expected:?}"
                );
                s.press(NamedKey::Enter, Modifiers::default());
                assert_eq!(clicked.take(), Some(key));
            }
        }
    });
}

#[test]
fn external_target_last_write_wins_and_failed_read_keeps_last_good_target() {
    let [trigger, gap, owner, panel] = std::array::from_fn(|_| FocusHandle::new());
    let [outside, inside, missing] = std::array::from_fn(|_| NodeRef::new());
    let mode = Signal::new(0);
    let observed = Signal::new(0);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().track_focus(trigger).node_ref(outside))
                .child(div().track_focus(gap))
                .child(
                    div().track_focus(owner).child(
                        deferred(Positioning::Fill, div().track_focus(panel).node_ref(inside))
                            .tab_after(Some(inside))
                            .tab_after(move || {
                                let value = mode.get();
                                assert_ne!(value, 1, "failed target read");
                                observed.set(value);
                                match value {
                                    0 => Some(outside),
                                    2 => Some(inside),
                                    3 => Some(missing),
                                    _ => None,
                                }
                            }),
                    ),
                )
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("opened");
    let layer_id = |scene: &Scenario| {
        let frame = scene.last();
        let root = frame.layers.first().expect("layer").root;
        frame
            .walk()
            .find(|n| frame.index_of(n.id) == Some(root))
            .expect("layer root")
            .id
    };
    let id = layer_id(&s);
    next(&mut s, trigger, panel);
    s.act("panic", || mode.set(1));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.frame("failed"))).is_err());
    s.frame("held").expect("held");
    next(&mut s, trigger, panel);
    for value in [2, 3, 4] {
        s.act("fallback", || mode.set(value));
        s.settle().expect("updated");
        assert_eq!(s.read(|| observed.get()), value);
        next(&mut s, owner, panel);
        assert_eq!(layer_id(&s), id);
    }
}

#[test]
fn late_carrier_and_replacement_while_the_previous_carrier_leaves() {
    let name = NodeRef::new();
    let [before, trigger, gap, owner, panel] = std::array::from_fn(|_| FocusHandle::new());
    let version = Signal::new(0);
    let mut s = Scenario::measuring(
        move || {
            let carrier = move |slot| {
                gui::component::show(
                    move || version.get() == slot,
                    move || {
                        div()
                            .named("carrier")
                            .node_ref(name)
                            .track_focus(trigger)
                            .duration_ms(500.0)
                            .exit_animation(gui::Animation::exit().fade(0.0))
                    },
                )
            };
            div()
                .child(div().track_focus(before))
                .child(carrier(1))
                .child(div().track_focus(gap))
                .child(carrier(2))
                .child(
                    div()
                        .track_focus(owner)
                        .child(deferred(Positioning::Fill, div().track_focus(panel)).tab_after(Some(name))),
                )
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.play_motion();
    s.settle().expect("open");
    next(&mut s, owner, panel);
    for v in [1, 2] {
        s.act("replace", || version.set(v));
        s.settle().expect("attached");
        next(&mut s, trigger, panel);
        next(&mut s, panel, if v == 1 { gap } else { owner });
    }
    s.act("leave", || version.set(0));
    s.settle().expect("leaving");
    assert!(s.last().walk().any(|n| n.name == Some("carrier")), "exit still painted");
    next(&mut s, owner, panel);
}

#[test]
fn target_below_top_modal_falls_back_inside_modal() {
    let name = NodeRef::new();
    let [before, owner, panel] = std::array::from_fn(|_| FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().node_ref(name))
                .child(deferred(
                    Positioning::Fill,
                    div()
                        .layer(Layer::new().modal(true))
                        .child(div().track_focus(before))
                        .child(
                            div()
                                .track_focus(owner)
                                .child(deferred(Positioning::Fill, div().track_focus(panel)).tab_after(Some(name))),
                        ),
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("modal");
    next(&mut s, owner, panel);
}

#[test]
fn mutually_targeted_layers_keep_both_tab_stops_reachable() {
    let [left_ref, right_ref] = std::array::from_fn(|_| NodeRef::new());
    let [start, left, right] = std::array::from_fn(|_| FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().track_focus(start))
                .child(div().child(
                    deferred(Positioning::Fill, div().node_ref(left_ref).track_focus(left)).tab_after(right_ref),
                ))
                .child(div().child(
                    deferred(Positioning::Fill, div().node_ref(right_ref).track_focus(right)).tab_after(left_ref),
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("layers");
    s.act("focus start", || start.focus());
    let mut stops = Vec::new();
    for _ in 0..3 {
        s.press(NamedKey::Tab, Modifiers::default());
        s.settle().expect("tab");
        stops.push(s.read(gui::focus::focused));
    }
    for stop in [left, right, start] {
        assert!(stops.contains(&Some(stop.id())), "missing stop {stop:?}");
    }
}

/// Cold referee. Trace every chain from scratch, replace every cyclic
/// request simultaneously, and repeat on the resulting owner graph.
fn cold_targets(targets: &[Option<usize>], owners: &[Option<usize>]) -> Vec<Option<usize>> {
    let mut cold = targets.to_vec();
    loop {
        let graph: Vec<_> = cold.iter().zip(owners).map(|(&to, &owner)| to.or(owner)).collect();
        let mut changed = false;
        for (i, target) in cold.iter_mut().enumerate().filter(|(_, t)| t.is_some()) {
            let mut at = graph.get(i).copied().flatten();
            for _ in 0..graph.len() {
                if at == Some(i) {
                    *target = None;
                    changed = true;
                    break;
                }
                at = at.and_then(|k| graph.get(k).copied().flatten());
            }
        }
        if !changed {
            return cold;
        }
    }
}

#[test]
fn cycles_drop_every_member_and_preserve_incoming_targets() {
    // Each scene has three independently opened siblings plus a fourth
    // surface targeting item zero. Its four marker stops expose placement.
    let permutations = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    for declaration in permutations {
        for opening in permutations {
            let names: [NodeRef; 4] = std::array::from_fn(|_| NodeRef::new());
            let panels: [FocusHandle; 4] = std::array::from_fn(|_| FocusHandle::new());
            let owners: [FocusHandle; 4] = std::array::from_fn(|_| FocusHandle::new());
            let shown = Signal::new([false, false, false, true]);
            let targets: [Signal<Option<usize>>; 4] = std::array::from_fn(|_| Signal::new(None));
            let mut s = Scenario::measuring(
                move || {
                    let mut root = div();
                    for i in declaration.into_iter().chain([3]) {
                        let layer = gui::component::show(
                            move || shown.get()[i],
                            move || {
                                let panel = move || {
                                    deferred(Positioning::Fill, div().node_ref(names[i]).track_focus(panels[i]))
                                };
                                if i % 2 == 0 {
                                    panel()
                                        .tab_after(move || targets[i].get().map(|k| names[k]))
                                        .into_element()
                                } else {
                                    gui::component::dynamic_view(
                                        move || targets[i].get(),
                                        move |index| panel().tab_after(index.map(|k| names[k])),
                                    )
                                    .into_element()
                                }
                            },
                        );
                        root = root.child(div().track_focus(owners[i]).child(layer));
                    }
                    root.into_element()
                },
                200,
                200,
                1.0,
            )
            .expect("scenario");
            s.settle().expect("fourth surface open");
            for i in opening {
                s.act("open", || shown.update(|v| v[i] = true));
                s.settle().expect("opened");
            }
            let mut seed = 138_u32;
            for step in 0..6 {
                let mut edges = [Some(1), Some(0), None, Some(0)];
                if step == 1 {
                    edges = [Some(1), Some(2), Some(0), Some(0)];
                } else if step > 1 {
                    for edge in &mut edges {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        let to = usize::try_from(seed >> 29).expect("three bits");
                        *edge = (to < 4).then_some(to);
                    }
                }
                let cold = cold_targets(&edges, &[None; 4]);
                let mut order = Vec::new();
                for i in declaration.into_iter().chain([3]) {
                    order.push(owners[i]);
                    if cold[i].is_none() {
                        let mut walk = vec![i];
                        while let Some(node) = walk.pop() {
                            order.push(panels[node]);
                            // When multiple layers follow the same carrier,
                            // the earlier opened one comes first (3 opens first).
                            for k in opening.into_iter().rev().chain([3]) {
                                if cold[k] == Some(node) {
                                    walk.push(k);
                                }
                            }
                        }
                    }
                }
                assert_eq!(order.len(), 8);
                for writes in [[0, 1, 2, 3], [3, 2, 1, 0]] {
                    s.act("clear targets", || {
                        for target in targets {
                            target.set(None);
                        }
                    });
                    s.settle().expect("cleared");
                    s.act("target graph", || {
                        for i in writes {
                            targets[i].set(edges[i]);
                        }
                    });
                    s.settle().expect("graph updated");
                    for (&from, &to) in order.iter().zip(order.iter().cycle().skip(1)) {
                        next(&mut s, from, to);
                    }
                }
            }
        }
    }
}

#[test]
fn a_long_fallback_chain_exposes_a_second_cycle() {
    const DEPTH: usize = 16;
    let chain: [NodeRef; DEPTH] = std::array::from_fn(|_| NodeRef::new());
    let stops: [FocusHandle; DEPTH] = std::array::from_fn(|_| FocusHandle::new());
    let [a, b, x] = std::array::from_fn(|_| FocusHandle::new());
    let [b_ref, x_ref] = std::array::from_fn(|_| NodeRef::new());
    let mut s = Scenario::measuring(
        move || {
            let mut child: Option<gui::Deferred> = None;
            for (i, (&name, &stop)) in chain.iter().zip(&stops).enumerate().rev() {
                let target = i.checked_sub(1).and_then(|p| chain.get(p)).copied().unwrap_or(x_ref);
                child = Some(
                    deferred(Positioning::Fill, div().node_ref(name).track_focus(stop).child(child)).tab_after(target),
                );
            }
            let leaf = chain.last().copied();
            div()
                .child(div().child(deferred(Positioning::Fill, div().track_focus(a).child(child)).tab_after(b_ref)))
                .child(div().child(deferred(Positioning::Fill, div().track_focus(b).node_ref(b_ref)).tab_after(leaf)))
                .child(div().child(deferred(Positioning::Fill, div().track_focus(x).node_ref(x_ref)).tab_after(leaf)))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("open chain");
    // First the chain and X fall back. This connects B back to A through
    // the chain; the second removal restores all ordinary declaration edges.
    // Model indices are A, the chain in declaration order, B, X.
    let b_index = DEPTH + 1;
    let x_index = DEPTH + 2;
    let mut requests = vec![Some(b_index), Some(x_index)];
    requests.extend((1..DEPTH).map(Some));
    requests.extend([Some(DEPTH), Some(DEPTH)]);
    let mut owners = vec![None];
    owners.extend((0..DEPTH).map(Some));
    owners.extend([None, None]);
    assert!(cold_targets(&requests, &owners).iter().all(Option::is_none));
    let order: Vec<_> = [a].into_iter().chain(stops).chain([b, x]).collect();
    for (&from, &to) in order.iter().zip(order.iter().cycle().skip(1)) {
        next(&mut s, from, to);
    }
}

#[test]
fn invoker_can_live_in_a_later_sibling_layer() {
    let name = NodeRef::new();
    let [owner, trigger, panel, tail] = std::array::from_fn(|_| FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .track_focus(owner)
                        .child(deferred(Positioning::Fill, div().track_focus(panel)).tab_after(name)),
                )
                .child(deferred(
                    Positioning::Fill,
                    div()
                        .child(div().track_focus(trigger).node_ref(name))
                        .child(div().track_focus(tail)),
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("both layers");
    next(&mut s, trigger, panel);
    next(&mut s, panel, tail);
}

#[test]
fn external_panel_follows_invoker_in_both_directions_in_reversed_groups() {
    for nested in [true, false] {
        let [x1, x2, owner, panel] = std::array::from_fn(|_| FocusHandle::new());
        let name = NodeRef::new();
        let mut s = Scenario::measuring(
            move || {
                let layer = deferred(Positioning::Fill, div().track_focus(panel)).tab_after(name);
                if nested {
                    div()
                        .child(
                            div()
                                .tab_children_reversed(true)
                                .child(div().track_focus(x1).node_ref(name))
                                .child(div().track_focus(x2)),
                        )
                        .child(div().child(layer))
                        .child(div().track_focus(owner))
                } else {
                    div()
                        .tab_children_reversed(true)
                        .child(
                            div()
                                .child(div().track_focus(x1))
                                .child(div().track_focus(owner).child(layer)),
                        )
                        .child(div().child(div().track_focus(x2).node_ref(name)))
                }
                .into_element()
            },
            200,
            200,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("open");
        let order = if nested {
            [x2, x1, panel, owner]
        } else {
            [x2, panel, x1, owner]
        };
        for (&from, &to) in order.iter().zip(order.iter().cycle().skip(1)) {
            s.act("focus", || to.focus());
            s.press(NamedKey::Tab, Modifiers::default().shift(true));
            s.settle().expect("shift tab");
            assert!(s.read(|| from.is_focused()));
            next(&mut s, from, to);
        }
    }
}

#[test]
fn seeded_dispatch_follows_carriers_across_presence_edits() {
    let [a, b] = std::array::from_fn(|_| NodeRef::new());
    let [first, second, owner, panel] = std::array::from_fn(|_| FocusHandle::new());
    let swapped = Signal::new(false);
    let reverse = Signal::new(false);
    let target = Signal::new(Some(a));
    let mut s = Scenario::measuring(
        move || {
            let carrier = move |left, focus| {
                gui::component::dynamic_view(
                    move || swapped.get(),
                    move |&swap| div().node_ref(if swap == left { b } else { a }).track_focus(focus),
                )
            };
            div()
                .child(
                    div()
                        .tab_children_reversed(reverse)
                        .child(carrier(true, first))
                        .child(carrier(false, second)),
                )
                .child(
                    div()
                        .track_focus(owner)
                        .child(deferred(Positioning::Fill, div().track_focus(panel)).tab_after(target)),
                )
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("open");
    let mut seed = 137_u32;
    for _ in 0..48 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let swap = seed & (1 << 28) != 0;
        let reversed = seed & (1 << 27) != 0;
        let name = match seed >> 30 {
            0 => None,
            1 => Some(b),
            _ => Some(a),
        };
        s.act("edit carriers and request", || {
            swapped.set(swap);
            reverse.set(reversed);
            target.set(name);
        });
        s.settle().expect("edited");
        // Cold model: start from declaration order, splice the panel after the
        // current owner of the name, then drive a full cycle through real input.
        let mut order = Vec::new();
        let mut children = [(first, if swap { b } else { a }), (second, if swap { a } else { b })];
        if reversed {
            children.reverse();
        }
        for (child, carrier) in children {
            order.push(child);
            if name == Some(carrier) {
                order.push(panel);
            }
        }
        order.push(owner);
        if name.is_none() {
            order.push(panel);
        }
        for (&from, &to) in order.iter().zip(order.iter().cycle().skip(1)) {
            next(&mut s, from, to);
        }
    }
}

#[test]
fn seeded_dispatch_matches_the_keyboard_model() {
    use std::cell::{Cell, RefCell};
    use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
    use std::rc::Rc;

    use gui::events::{Key, KeyEvent};
    use gui::testing::{Rng, run_seeded};
    use gui::window::Input;

    run_seeded(4, &[], |seed| {
        let hits = Rc::new(RefCell::new(Vec::new()));
        let fail_repeat = Rc::new(Cell::new(false));
        let active = Signal::new(false);
        let mut s = Scenario::measuring(
            {
                let hits = hits.clone();
                let fail_repeat = fail_repeat.clone();
                move || {
                    let release = hits.clone();
                    div()
                        .on_key_down(move |ev| {
                            if ev.repeat && fail_repeat.replace(false) {
                                panic_any("generated repeat panic");
                            }
                            false
                        })
                        .on_key_up(move |ev| {
                            release
                                .borrow_mut()
                                .push((true, ev.key.clone(), ev.modifiers, ev.repeat));
                            true
                        })
                        .child(gui::component::dynamic_view(
                            move || active.get(),
                            move |&active| {
                                let hits = hits.clone();
                                let node = div();
                                if active {
                                    node.on_window_key(move |ev| {
                                        hits.borrow_mut().push((false, ev.key.clone(), ev.modifiers, ev.repeat));
                                        true
                                    })
                                } else {
                                    node
                                }
                            },
                        ))
                }
            },
            120,
            100,
            1.0,
        )
        .expect("scenario");
        s.settle().expect("initial frame");

        let mut rng = Rng::new(seed);
        let keys = [NamedKey::F1, NamedKey::F2];
        // Model each key as either absent or stamped with its first press.
        let mut pressed_at = [None; 2];
        let mut listening = false;
        let mut modifiers = Modifiers::default();
        for step in 0..48 {
            let [first, second] = &mut pressed_at;
            let [a, b] = keys;
            let (named, stamp) = if rng.below(2) == 1 { (b, second) } else { (a, first) };
            let key = Key::Named(named);
            let mut expected = Vec::new();
            let op = rng.below(8);
            match op {
                0 | 1 => {
                    let repeat = op == 1;
                    if !repeat {
                        stamp.get_or_insert(step);
                    }
                    if listening {
                        expected.push((false, key.clone(), modifiers, repeat));
                    }
                    let mut ev = KeyEvent::for_test(key, None, modifiers);
                    ev.repeat = repeat;
                    s.send(Input::Key(ev));
                }
                2 => {
                    if stamp.take().is_some() {
                        expected.push((true, key, modifiers, false));
                    }
                    s.key_up(named);
                }
                3 => {
                    let mut ordered: Vec<_> = pressed_at
                        .iter()
                        .zip(keys)
                        .filter_map(|(&stamp, k)| stamp.map(|stamp| (stamp, k)))
                        .collect();
                    ordered.sort_unstable_by_key(|&(stamp, _)| stamp);
                    expected.extend(
                        ordered
                            .into_iter()
                            .map(|(_, k)| (true, Key::Named(k), modifiers, false)),
                    );
                    pressed_at.fill(None);
                    s.send(Input::Blur);
                }
                4 | 5 => {
                    modifiers = Modifiers::default().shift(op == 4).control(op == 5);
                    s.send(Input::Modifiers(modifiers));
                }
                6 => {
                    listening = !listening;
                    s.act("toggle listener registration", || active.set(listening));
                }
                _ => {
                    let fail = rng.below(2) == 1;
                    fail_repeat.set(fail);
                    if listening {
                        expected.push((false, key.clone(), modifiers, false));
                        for _ in 0..if fail { 1 } else { 2 } {
                            expected.push((false, key.clone(), modifiers, true));
                        }
                    }
                    expected.push((true, key, modifiers, false));
                    stamp.take();
                    let result = catch_unwind(AssertUnwindSafe(|| s.hold(named, 2)));
                    assert_eq!(result.is_err(), fail, "step {step}, hold panic");
                }
            }
            s.settle().expect("frame after generated input");
            assert_eq!(
                std::mem::take(&mut *hits.borrow_mut()),
                expected,
                "step {step}, op {op}"
            );
        }
    });
}
