//! D135. Judge restoration by the history of open actions and the visible siblings.
#![expect(
    clippy::indexing_slicing,
    reason = "all scope indices are from the four fixture slots"
)]
use gui::app::Scenario;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::{FocusHandle, FocusScope, Layer, Modifiers, NamedKey, Positioning, ScenarioError, Signal, deferred, div};

fn restore_trace(scoped: bool, explicit_return: bool) -> Result<(), ScenarioError> {
    let open = Signal::new(false);
    let field = FocusHandle::new();
    let dialog = FocusHandle::new();
    let scope = FocusScope::new().trapped(true);
    let scope = if explicit_return { scope.return_to(field) } else { scope };
    let mut s = Scenario::measuring(
        move || {
            let preview = div().size(100.0).child(div().size(40.0).track_focus(field));
            div()
                .on_window_key(move |e| {
                    if e.is(NamedKey::F2) {
                        open.set(true);
                        return true;
                    }
                    false
                })
                .child(if scoped { preview.pointer_focus_scope() } else { preview })
                .child(show(
                    move || open.get(),
                    move || {
                        deferred(
                            Positioning::Fill,
                            div()
                                .layer(Layer::new().modal(true).focus_scope(scope))
                                .child(div().size(40.0).track_focus(dialog).on_click(move |_| open.set(false))),
                        )
                    },
                ))
        },
        200,
        200,
        1.0,
    )?;
    s.settle()?;
    s.click(20.0, 20.0);
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(field.id()));
    s.press(NamedKey::F2, Modifiers::default());
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(dialog.id()));
    if explicit_return {
        s.click(20.0, 20.0);
    } else {
        s.act("close the host dialog", || open.set(false));
    }
    s.settle()?;
    assert_eq!(
        s.read(gui::focus::focused),
        Some(field.id()),
        "scoped: {scoped}, explicit: {explicit_return}"
    );
    Ok(())
}

#[test]
fn host_dialog_restores_focus_into_an_entered_preview() -> Result<(), ScenarioError> {
    restore_trace(false, false)?;
    restore_trace(true, false)?;
    restore_trace(true, true)
}

#[test]
fn changed_restore_target_is_used_on_close() -> Result<(), ScenarioError> {
    let (open, swap) = (Signal::new(true), Signal::new(false));
    let (a, b, inside) = (FocusHandle::new(), FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            let panel = show(
                move || open.get(),
                move || {
                    deferred(
                        Positioning::Fill,
                        div()
                            .layer(move || {
                                Layer::new().focus_scope(FocusScope::new().trapped(true).return_to(if swap.get() {
                                    b
                                } else {
                                    a
                                }))
                            })
                            .child(div().track_focus(inside)),
                    )
                },
            );
            div()
                .child(div().track_focus(a))
                .child(div().track_focus(b))
                .child(panel)
                .into_element()
        },
        200,
        200,
        1.0,
    )?;
    s.settle()?;
    assert!(s.read(|| inside.is_focused()));
    s.act("replace restore target", || swap.set(true));
    s.settle()?;
    assert!(s.read(|| inside.is_focused()));
    s.act("close", || open.set(false));
    s.settle()?;
    assert_eq!(s.read(|| (a.is_focused(), b.is_focused())), (false, true));
    Ok(())
}

#[test]
fn removing_scope_preserves_region_focus() -> Result<(), ScenarioError> {
    let scoped = Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(deferred(
                    Positioning::Fill,
                    div().layer(move || {
                        if scoped.get() {
                            Layer::new().modal(true).focus_scope(FocusScope::new().trapped(true))
                        } else {
                            Layer::new()
                        }
                    }),
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )?;
    s.settle()?;
    let before = s.read(gui::focus::focused);
    assert!(before.is_some());
    s.act("release scope", || scoped.set(false));
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), before);
    Ok(())
}

fn sibling_trace(reverse: bool, focused_item: usize) -> Result<(), ScenarioError> {
    let open = Signal::new(false);
    let triggers = [(); 2].map(|_| FocusHandle::new());
    let items = [(); 2].map(|_| FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            let mut page = div();
            for i in if reverse { [1, 0] } else { [0, 1] } {
                page = page.child(div().child(div().track_focus(triggers[i])).child(show(
                    move || open.get(),
                    move || {
                        deferred(
                            Positioning::Fill,
                            div()
                                .layer(Layer::new().focus_scope(FocusScope::new().return_to(triggers[i])))
                                .child(div().track_focus(items[i])),
                        )
                    },
                )));
            }
            page.into_element()
        },
        320,
        240,
        1.0,
    )?;
    s.settle()?;
    s.act("open both", || open.set(true));
    s.settle()?;
    s.act("pick logical sibling", || items[focused_item].focus());
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(items[focused_item].id()));
    s.act("close both", || open.set(false));
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(triggers[focused_item].id()));
    Ok(())
}

#[test]
fn closing_siblings_restores_the_focused_scopes_trigger() -> Result<(), ScenarioError> {
    for item in 0..2 {
        for reverse in [false, true] {
            sibling_trace(reverse, item)?;
        }
    }
    Ok(())
}

fn nested_trace(outer_modal: bool, inner_modal: bool) -> Result<(), ScenarioError> {
    let (outer, inner) = (Signal::new(false), Signal::new(false));
    let [trigger, button, item] = [(); 3].map(|_| FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().track_focus(trigger))
                .child(show(
                    move || outer.get(),
                    move || {
                        deferred(
                            Positioning::Fill,
                            div()
                                .layer(Layer::new().modal(outer_modal).focus_scope(FocusScope::new()))
                                .child(div().track_focus(button))
                                .child(show(
                                    move || inner.get(),
                                    move || {
                                        deferred(
                                            Positioning::Fill,
                                            div()
                                                .layer(Layer::new().modal(inner_modal).focus_scope(FocusScope::new()))
                                                .child(div().track_focus(item)),
                                        )
                                    },
                                )),
                        )
                    },
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )?;
    s.settle()?;
    s.act("focus trigger", || trigger.focus());
    s.settle()?;
    s.act("open outer and inner", || {
        outer.set(true);
        inner.set(true);
    });
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(item.id()));
    s.act("close inner", || inner.set(false));
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(button.id()));
    s.act("close outer", || outer.set(false));
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(trigger.id()));
    Ok(())
}

#[test]
fn scopes_opening_together_capture_the_focus_taken_below() -> Result<(), ScenarioError> {
    for outer in [false, true] {
        for inner in [false, true] {
            nested_trace(outer, inner)?;
        }
    }
    Ok(())
}

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

#[test]
#[expect(
    clippy::print_stdout,
    reason = "record the two allocation windows for the round report"
)]
fn replacement_history_stays_flat_over_1200_swaps() -> Result<(), ScenarioError> {
    let generation = Signal::new(0u64);
    let trigger = FocusHandle::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(div().track_focus(trigger))
                .child(dynamic_view(
                    move || generation.get(),
                    move |&g| {
                        (g != 0).then(|| {
                            deferred(
                                Positioning::Fill,
                                div()
                                    .key(g)
                                    .layer(Layer::new().modal(true).focus_scope(FocusScope::new()))
                                    .child(div().focusable()),
                            )
                        })
                    },
                ))
                .into_element()
        },
        200,
        200,
        1.0,
    )?;
    s.settle()?;
    s.act("focus trigger", || trigger.focus());
    s.settle()?;
    let mut early = 0u64;
    let mut late = 0u64;
    for g in 1..=1200 {
        s.act("swap", || generation.set(g));
        let (result, heap) = gui::heap::measure(|| s.settle());
        result?;
        let bytes = heap.map_or(0, |h| h.allocated);
        match g {
            33..=64 => early = early.saturating_add(bytes),
            1169..=1200 => late = late.saturating_add(bytes),
            _ => {}
        }
    }
    println!("bytes over 32 swaps: early {early}, late {late}");
    assert!(
        early > 0 && late <= early.saturating_add(32 * 1024),
        "bytes over 32 swaps: early {early}, late {late}"
    );
    s.act("close", || generation.set(0));
    s.settle()?;
    assert_eq!(s.read(gui::focus::focused), Some(trigger.id()));
    Ok(())
}

fn trace(masks: &[u8], reverse: bool, replace_trigger: bool) -> Result<(), ScenarioError> {
    let visible = [(); 4].map(|_| Signal::new(false));
    let replaced = Signal::new(false);
    let backup = FocusHandle::new();
    let trigger = FocusHandle::new();
    let replacement = FocusHandle::new();
    let stops = [(); 4].map(|_| FocusHandle::new());
    let menu_action = FocusHandle::new();
    let mut s = Scenario::measuring(
        move || {
            let mut root = div().child(div().track_focus(backup)).child(dynamic_view(
                move || replaced.get(),
                move |&swap| div().track_focus(if swap { replacement } else { trigger }),
            ));
            for index in if reverse { [3, 2, 1, 0] } else { [0, 1, 2, 3] } {
                let scope = if index == 0 {
                    FocusScope::new().return_to(trigger)
                } else {
                    FocusScope::new()
                };
                let overlay = show(
                    move || visible[index].get(),
                    move || {
                        deferred(
                            Positioning::Fill,
                            div()
                                .layer(Layer::new().modal(true).focus_scope(scope))
                                .child(div().track_focus(stops[index]))
                                .child((index == 0).then(|| div().track_focus(menu_action))),
                        )
                    },
                );
                root = root.child(div().child(overlay));
            }
            root.into_element()
        },
        320,
        240,
        1.0,
    )?;
    s.settle()?;
    s.act("focus before menu", move || backup.focus());
    s.settle()?;
    let mut previous = 0;
    // Independent model: these traces open each scope once, from the most
    // recently opened live sibling. That sibling becomes its logical invoker.
    let mut history = Vec::new();
    for &next in masks {
        s.act("change scopes", || {
            if previous == 1 && next == 2 && reverse {
                menu_action.focus();
            }
            if replace_trigger && previous != 0 {
                replaced.set(true);
            }
            for i in if reverse { [3, 2, 1, 0] } else { [0, 1, 2, 3] } {
                visible[i].set(next & (1 << i) != 0);
            }
        });
        s.settle()?;
        for i in 0..4 {
            if next & !previous & (1 << i) != 0 {
                history.push(i);
            }
        }
        let expected = history
            .iter()
            .copied()
            .rev()
            .find(|i| next & (1 << i) != 0)
            .map(|i: usize| stops[i])
            .unwrap_or(if replaced.get_untracked() { backup } else { trigger });
        assert_eq!(
            s.read(gui::focus::focused),
            Some(expected.id()),
            "after {previous:b} -> {next:b}, {masks:?}"
        );
        previous = next;
    }
    Ok(())
}

#[test]
fn replacing_a_closing_menu_is_independent_of_declaration_order() -> Result<(), ScenarioError> {
    for reverse in [false, true] {
        trace(&[1, 2, 0], reverse, false)?;
    }
    Ok(())
}

#[test]
fn removed_invoker_and_replacement_in_its_slot_are_skipped() -> Result<(), ScenarioError> {
    trace(&[1, 2, 0], false, true)
}

#[test]
fn four_scopes_can_close_singly_or_together_after_a_handoff() -> Result<(), ScenarioError> {
    for masks in [
        &[1, 2, 6, 14, 6, 2, 0][..],
        &[1, 2, 6, 14, 0],
        &[1, 3, 0],
        &[1, 5, 7, 8, 0],
        &[1, 3, 7, 8, 0],
    ] {
        trace(masks, false, false)?;
    }
    Ok(())
}

#[test]
fn seeded_scope_handoffs_and_batch_closes_match_history() -> Result<(), ScenarioError> {
    for seed in 1u32..=24 {
        let mut state = seed;
        let mut mask = 1u8;
        let mut masks = vec![mask];
        for level in 1..4 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            // Close a subset as the action inside the current scope opens another.
            mask = (mask & state.to_be_bytes()[0]) | (1 << level);
            masks.push(mask);
        }
        while mask != 0 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            mask &= state.to_be_bytes()[0] >> 6;
            masks.push(mask);
            if mask != 0 {
                mask &= mask.saturating_sub(1);
                masks.push(mask);
            }
        }
        trace(&masks, seed & 1 == 0, seed & 2 == 0)?;
        if seed <= 8 {
            let item = usize::from(seed & 2 != 0);
            sibling_trace(seed & 1 == 0, item)?;
            nested_trace(seed & 1 == 0, seed & 4 == 0)?;
        }
    }
    Ok(())
}
