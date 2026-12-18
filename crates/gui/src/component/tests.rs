//! Instances (ADR-0013): setup once, tracked render, equal-props skip,
//! callbacks, unmount, keys, scoped context, lifecycle hooks.

use std::cell::Cell;
use std::rc::Rc;

use super::*;
use crate::element::{div, text};
use crate::styled::Styled;

#[test]
fn audit_r2_context_values_drop_in_type_order() {
    struct Mark(u8, Rc<RefCell<Vec<u8>>>);
    impl Drop for Mark {
        fn drop(&mut self) {
            self.1.borrow_mut().push(self.0);
        }
    }
    struct Kind<const I: u8>;
    let mut types = [
        (TypeId::of::<Kind<0>>(), 0),
        (TypeId::of::<Kind<1>>(), 1),
        (TypeId::of::<Kind<2>>(), 2),
        (TypeId::of::<Kind<3>>(), 3),
        (TypeId::of::<Kind<4>>(), 4),
        (TypeId::of::<Kind<5>>(), 5),
        (TypeId::of::<Kind<6>>(), 6),
        (TypeId::of::<Kind<7>>(), 7),
    ];
    types.sort_unstable();
    for seed in crate::testing::DRAIN_HASH_SEEDS {
        crate::testing::with_hash_seed(seed, || {
            let log = Rc::default();
            let mut values = ContextValues::default();
            for &(ty, id) in types.iter().rev() {
                values.0.insert(ty, Rc::new(Mark(id, Rc::clone(&log))));
            }
            drop(values);
            assert_eq!(log.take(), types.iter().map(|&(_, id)| id).collect::<Vec<_>>());
        });
    }
}

/// Write a live instance's slot for the first time, then let its check
/// copy own a destructor in a mounted hook that never ran.
#[cfg(debug_assertions)]
pub(crate) fn log_instance_drop(id: impl FnOnce() -> Box<dyn FnOnce()>, slot: usize) {
    with_tree(|t| {
        t.log(slot);
        t.slab[slot].as_mut().expect("a live instance").mounted.push(id());
    });
}

#[cfg(debug_assertions)]
pub(crate) fn live_instance_slot() -> usize {
    let at = mount_site(None, "drain-order fixture");
    create(None, Scope::detached(), "drain-order fixture", false, at).slot
}

/// A root owned by a scope of the test's own ([`Root::new`] needs an
/// owner): the scope lives as long as the test's thread, so the root ends
/// with its last handle, as these tests expect.
fn owned_root<E: IntoElement>(render: impl FnOnce() -> E + Clone + 'static) -> Root {
    Scope::detached().run(|| Root::new(render))
}

/// A root with no owner panics as it is made (debug), naming the fix.
#[cfg(debug_assertions)]
#[test]
fn a_root_with_no_owner_is_refused() {
    let made = std::panic::catch_unwind(|| drop(Root::new(|| Element::Empty)));
    let said = made.expect_err("no owner: refused");
    let said = said
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| said.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    assert!(said.contains("no scope running"), "{said}");
}

#[test]
fn callback_bind_follows_caller_and_ignores_expired_writes() {
    let parent = Scope::new();
    parent.run(|| {
        let source = Signal::new(20);
        let calls = Signal::new(0);
        let child = Scope::new();
        let model =
            child.run(|| once::use_model(Bind::<i32>::value(move || source.get()).on_change(move |v| calls.set(v))));
        model.set(99);
        assert_eq!(calls.get(), 99);
        assert_eq!(model.get(), Some(20));
        source.set(22);
        assert_eq!(model.get(), Some(22));
        child.dispose();
        source.set(23);
        model.set(100);
        assert_eq!(model.get(), None);
        assert_eq!(calls.get(), 99);
    });
    parent.dispose();
}

#[test]
fn callback_getter_recovers_after_unwind() {
    let scope = Scope::new();
    scope.run(|| {
        let fail = Signal::new(false);
        let model = once::use_model(Bind::<i32>::default_value(0).with_value(move || {
            assert!(!fail.get(), "getter failed");
            7
        }));
        fail.set(true);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| model.get())).is_err());
        fail.set(false);
        assert_eq!(model.get(), Some(7));
    });
    scope.dispose();
}

#[test]
fn callback_bind_disposed_during_getter_skips_reader_and_callback() {
    let owner = Scope::new();
    owner.run(|| {
        let remove = Signal::new(false);
        let child = Scope::new();
        let model = child.run(|| {
            once::use_model(
                Bind::<i32>::value(move || {
                    if remove.get() {
                        child.dispose();
                    }
                    3
                })
                .on_change(|_| panic!("late callback")),
            )
        });
        remove.set(true);
        assert_eq!(model.with(|_| panic!("expired reader")), None::<()>);
        model.set(4);
    });
    owner.dispose();
}

#[test]
fn callback_bind_changes_one_text_in_place() {
    let source = Signal::new(20);
    let mut s = crate::Scenario::measuring(
        move || {
            once::component(move || {
                let model = once::use_model(Bind::<i32>::value(move || source.get()));
                div()
                    .child(crate::text_bound(move || format!("n {:?}", model.get())))
                    .child(crate::text_bound(|| "sibling".to_owned()))
            })
            .into_element()
        },
        160,
        80,
        1.0,
    )
    .expect("scenario");
    s.check_cold(true);
    s.settle().expect("initial frame");
    s.act("caller changes", || source.set(22));
    let frame = s.frame("change").expect("matches cold rebuild");
    assert!(frame.setups.is_empty());
    assert_eq!(frame.bindings, 1);
    assert!(s.last().walk().any(|n| matches!(&n.content,
        crate::layout::Content::Text { content, .. } if content.as_ref() == "n Some(22)")));
    assert_eq!(s.frame("unchanged").expect("steady").bindings, 0);
}

fn counter() -> Rc<Cell<u32>> {
    Rc::new(Cell::new(0))
}

fn bump(c: &Cell<u32>) {
    c.set(c.get().saturating_add(1));
}

/// The texts of `el` in order.
fn texts(el: &Element) -> Vec<String> {
    let mut out = Vec::new();
    collect(el, &mut out);
    out
}

fn collect(el: &Element, out: &mut Vec<String>) {
    match el {
        Element::Text(t) => out.push(t.kind.bound.as_ref().map_or_else(
            || t.kind.content.clone(),
            |read| {
                crate::element::BoundText::from_spans(read(), t.kind.bound_owner)
                    .content
                    .to_string()
            },
        )),
        Element::Div(d) => d.kind.iter().for_each(|c| collect(c, out)),
        Element::Deferred(d) => collect(&d.child, out),
        _ => {}
    }
}

#[test]
fn setup_runs_once_and_its_binding_updates_when_the_value_it_read_changes() {
    let setups = counter();
    let renders = counter();
    let (s, r) = (Rc::clone(&setups), Rc::clone(&renders));
    let n = Signal::new(0_i32);
    let other = Signal::new(0_i32);
    let mut scene = crate::Scenario::measuring(
        move || {
            let (s, r) = (Rc::clone(&s), Rc::clone(&r));
            once::component(move || {
                bump(&s);
                crate::text_bound(move || {
                    if !crate::engine::is_cold() {
                        bump(&r);
                    }
                    n.get().to_string()
                })
            })
            .into_element()
        },
        160,
        80,
        1.0,
    )
    .expect("scenario");
    scene.frame("mount").expect("frame");
    assert!(
        scene
            .last()
            .walk()
            .find(|node| crate::inspect::find_text(std::slice::from_ref(*node), "0").is_some())
            .is_some()
    );
    other.set(1);
    assert!(!take_due());
    let frame = scene.frame("unrelated").expect("frame");
    assert_eq!(frame.bindings, 0);
    assert!(
        scene
            .last()
            .walk()
            .find(|node| crate::inspect::find_text(std::slice::from_ref(*node), "0").is_some())
            .is_some()
    );
    assert_eq!(renders.get(), 1);
    n.set(5);
    let frame = scene.frame("changed").expect("frame");
    assert_eq!(frame.bindings, 1);
    assert!(
        scene
            .last()
            .walk()
            .find(|node| crate::inspect::find_text(std::slice::from_ref(*node), "5").is_some())
            .is_some()
    );
    assert_eq!((setups.get(), renders.get()), (1, 2));
}

#[cfg(debug_assertions)]
#[test]
fn a_cold_re_render_leaves_what_is_due_to_render_due() {
    let n = Signal::new(0_i32);
    let root = owned_root(move || dynamic_view(move || n.get(), |n| text(n.to_string())));
    assert_eq!(texts(&root.resolve()), ["0"]);
    // Written after the frame's resolve: due in the next frame.
    n.set(1);
    let cold = root.cold(|frame| texts(&frame.resolve())).expect("kept");
    assert_eq!(cold, ["1"], "the cold render reads the state as it is");
    assert_eq!(texts(&root.resolve()), ["1"], "and the next frame still renders it");
}

#[test]
fn a_child_renders_alone_and_its_parent_keeps_its_output() {
    let parent_renders = counter();
    let child_renders = counter();
    let (p, c) = (Rc::clone(&parent_renders), Rc::clone(&child_renders));
    let n = Signal::new(0_i32);
    let root = owned_root(move || {
        bump(&p);
        let c = Rc::clone(&c);
        div()
            .child(text("head"))
            .child(dynamic_view(
                move || n.get(),
                move |value| {
                    bump(&c);
                    text(value.to_string()).into_element()
                },
            ))
            .into_element()
    });
    assert_eq!(texts(&root.resolve()), ["head", "0"]);
    n.set(1);
    assert_eq!(texts(&root.resolve()), ["head", "1"]);
    assert_eq!((parent_renders.get(), child_renders.get()), (1, 2));
}

#[test]
fn a_callback_is_always_the_latest_and_never_renders_the_child() {
    let child_renders = counter();
    let c = Rc::clone(&child_renders);
    let base = Signal::new(10_i32);
    let got = Rc::new(Cell::new(0_i32));
    let call: Rc<RefCell<Option<Callback<i32, i32>>>> = Rc::new(RefCell::new(None));
    let call_out = Rc::clone(&call);
    let root = owned_root(move || {
        let (c, call) = (Rc::clone(&c), Rc::clone(&call));
        div()
            .child(crate::text_bound(move || base.get().to_string()))
            .child(once::component(move || {
                *call.borrow_mut() = Some(Callback::new(move |x: i32| x + base.get_untracked()));
                bump(&c);
                text("child")
            }))
            .into_element()
    });
    root.resolve();
    let f = call_out.borrow().clone();
    let f = f.as_ref();
    got.set(f.and_then(|f| f.call(1)).unwrap_or(0));
    assert_eq!(got.get(), 11);
    base.set(20);
    root.resolve();
    assert_eq!(f.and_then(|f| f.call(1)).unwrap_or(0), 21, "the latest closure");
    assert_eq!(child_renders.get(), 1);
}

#[test]
fn a_child_that_leaves_unmounts_and_its_scope_is_disposed() {
    let show = Signal::new(true);
    let unmounted = counter();
    let u = Rc::clone(&unmounted);
    let inner: Rc<Cell<Option<Signal<i32>>>> = Rc::new(Cell::new(None));
    let inner_out = Rc::clone(&inner);
    let root = owned_root(move || {
        super::show(
            move || show.get(),
            move || {
                let u = Rc::clone(&u);
                inner.set(Some(Signal::new(1_i32)));
                on_unmounted(move || bump(&u));
                text("x")
            },
        )
    });
    root.resolve();
    let s = inner_out.get();
    assert!(s.is_some_and(|s| s.is_alive()));
    show.set(false);
    root.resolve();
    assert_eq!(unmounted.get(), 1);
    assert!(s.is_some_and(|s| !s.is_alive()));
}

#[test]
fn keyed_children_keep_their_state_when_reordered() {
    let order = Signal::new(vec![1_u64, 2, 3]);
    let setups = counter();
    let s = Rc::clone(&setups);
    let root = owned_root(move || {
        let s = Rc::clone(&s);
        div()
            .child(each(
                move || order.get(),
                |k| *k,
                move |row| {
                    let s = Rc::clone(&s);
                    once::component(move || {
                        bump(&s);
                        text(row.key().to_string())
                    })
                    .key(row.key())
                },
            ))
            .into_element()
    });
    assert_eq!(texts(&root.resolve()), ["1", "2", "3"]);
    order.set(vec![3, 1, 2]);
    assert_eq!(texts(&root.resolve()), ["3", "1", "2"]);
    assert_eq!(setups.get(), 3, "moved, not remade");
}

#[test]
fn another_component_type_at_one_place_is_a_new_instance() {
    let flip = Signal::new(false);
    let setups = counter();
    let s = Rc::clone(&setups);
    let root = owned_root(move || {
        let s = Rc::clone(&s);
        dynamic_view(
            move || flip.get(),
            move |flipped| {
                let s = Rc::clone(&s);
                if *flipped {
                    once::component(move || {
                        bump(&s);
                        text("b")
                    })
                    .into_element()
                } else {
                    once::component(move || {
                        bump(&s);
                        text("a")
                    })
                    .into_element()
                }
            },
        )
    });
    assert_eq!(texts(&root.resolve()), ["a"]);
    flip.set(true);
    assert_eq!(texts(&root.resolve()), ["b"]);
    assert_eq!(setups.get(), 2);
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Dark(bool);

fn shows_theme() -> Element {
    once::component(|| {
        let dark = use_context::<Dark>();
        text(format!("{dark:?}")).into_element()
    })
    .into_element()
}

#[test]
fn context_follows_the_tree() {
    let root = owned_root(|| {
        div()
            .child(once::component(|| {
                provide(Dark(true));
                div().child(shows_theme()).into_element()
            }))
            .child(once::component(|| {
                provide(Dark(false));
                div().child(shows_theme()).into_element()
            }))
            .into_element()
    });
    assert_eq!(texts(&root.resolve()), ["Some(Dark(true))", "Some(Dark(false))"]);
}

#[test]
fn mounted_runs_after_the_first_layout_and_only_once() {
    let n = Signal::new(0_i32);
    let mounted = counter();
    let m = Rc::clone(&mounted);
    let root = owned_root(move || {
        once::component(move || {
            on_mounted(move || bump(&m));
            crate::text_bound(move || n.get().to_string())
        })
        .into_element()
    });
    root.resolve();
    assert_eq!(mounted.get(), 0, "after the frame, not during it");
    assert!(run_post());
    assert_eq!(mounted.get(), 1);
    n.set(1);
    root.resolve();
    run_post();
    assert_eq!(mounted.get(), 1);
}

#[test]
fn a_model_writes_up_when_bound_and_keeps_it_when_not() {
    let parent = Signal::new(1_i32);
    let heard = counter();
    let h = Rc::clone(&heard);
    let bound = Model::bind(parent).on_change(move |_| bump(&h));
    bound.set(2);
    assert_eq!(parent.get(), 2);
    bound.set(2);
    assert_eq!(heard.get(), 1, "an equal write is not heard");
    let local = Model::local(5_i32);
    local.update(|v| *v += 1);
    assert_eq!(local.get(), 6);
}

#[test]
fn incremental_resolve_equals_a_cold_one() {
    let items = Signal::new(vec![1_u64, 2, 3, 4]);
    let flags: Vec<Signal<bool>> = (0..4).map(|_| Signal::new(false)).collect();
    let flags = Rc::new(flags);
    let make = {
        let flags = Rc::clone(&flags);
        move || {
            let flags = Rc::clone(&flags);
            div()
                .child(each(
                    move || items.get(),
                    |k| *k,
                    move |row| {
                        let k = row.key();
                        let f = flags.get(usize::try_from(k).unwrap_or(0) % 4).copied();
                        once::component(move || {
                            crate::text_bound(move || {
                                let on = f.is_some_and(|f| f.get());
                                format!("{k}:{on}")
                            })
                        })
                        .key(k)
                    },
                ))
                .into_element()
        }
    };
    let warm = owned_root(make.clone());
    warm.resolve();
    let steps: [&dyn Fn(); 4] = [
        &|| flags.first().iter().for_each(|s| s.set(true)),
        &|| items.set(vec![4, 3, 2, 1]),
        &|| flags.get(2).iter().for_each(|s| s.set(true)),
        &|| items.set(vec![2, 5]),
    ];
    for step in steps {
        step();
        let incremental = texts(&warm.resolve());
        let cold = owned_root(make.clone());
        assert_eq!(incremental, texts(&cold.resolve()));
    }
}

#[test]
fn a_write_from_a_handler_updates_only_the_reader() {
    let total = Signal::new(0_u32);
    let other = Signal::new(7_u32);
    let mut scenario = crate::Scenario::measuring(
        move || {
            div()
                .width(160.0)
                .height(80.0)
                .on_click(move |_| total.update(|n| *n = n.saturating_add(1)))
                .child(once::component(move || {
                    crate::text_bound(move || total.get().to_string())
                }))
                .child(once::component(move || {
                    crate::text_bound(move || other.get().to_string())
                }))
        },
        160,
        80,
        1.0,
    )
    .expect("scenario");
    scenario.settle().expect("mounted");
    scenario.click(40.0, 40.0);
    let report = scenario.frame("click").expect("updated");
    assert_eq!(report.bindings, 1);
    assert!(report.setups.is_empty());
    for label in ["1", "7"] {
        assert!(
            scenario
                .last()
                .walk()
                .find(|node| crate::inspect::find_text(std::slice::from_ref(*node), label).is_some())
                .is_some()
        );
    }
}

/// A child panicking in the cold check's render, the panic caught: the
/// live props are back (a held handle calls the live closure) and no
/// render is cold any more.
#[cfg(debug_assertions)]
#[test]
fn a_cold_render_that_panics_leaves_the_live_props_and_ends_the_cold_check() {
    let renders = counter();
    let r = Rc::clone(&renders);
    let kept: Rc<RefCell<Option<Callback<(), u32>>>> = Rc::default();
    let k = Rc::clone(&kept);
    let root = owned_root(move || {
        bump(&r);
        let made = r.get();
        let k = Rc::clone(&k);
        *k.borrow_mut() = Some(Callback::new(move |()| made));
        div().child(show(
            || {
                assert!(!crate::engine::is_cold(), "a cold source panics");
                true
            },
            div,
        ))
    });
    root.resolve();
    let handle = kept.borrow().clone().expect("kept");
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| root.cold(|f| f.resolve())));
    assert!(caught.is_err(), "the cold render panicked");
    assert!(!crate::engine::is_cold(), "the cold check is over");
    assert_eq!(handle.call(()), Some(1), "the live closure");
}

/// A child's props signal, kept by a test.
/// A value and a callback made with it, each render anew.
#[cfg(debug_assertions)]
type MadeProps = (u32, u32);
#[cfg(debug_assertions)]
type HeldCallback = Rc<RefCell<Option<Signal<MadeProps>>>>;

/// The cold check reads the props a fresh placeholder passes and writes
/// none: opened while the child's props are borrowed, it is refused
/// (ADR-0035, D4); run after, it leaves neither the live props nor anything
/// due to render changed.
#[cfg(debug_assertions)]
#[test]
fn a_cold_check_run_while_a_childs_props_are_borrowed_writes_none_of_them() {
    let held: HeldCallback = Rc::default();
    let (renders, cold_saw) = (counter(), Rc::new(Cell::new(0_u32)));
    let (h, r, saw) = (Rc::clone(&held), Rc::clone(&renders), Rc::clone(&cold_saw));
    let root = owned_root(move || {
        let (h, r, saw) = (Rc::clone(&h), Rc::clone(&r), Rc::clone(&saw));
        let props = Signal::new((1_u32, 2_u32));
        *h.borrow_mut() = Some(props);
        bump(&r);
        div().child(show(
            move || {
                if crate::engine::is_cold() {
                    saw.set(props.with(|p| p.1));
                }
                true
            },
            div,
        ))
    });
    root.resolve();
    let props = held.borrow().expect("the child's props");
    assert_eq!(renders.get(), 1);
    // A check opened inside a lend of live state is refused, its body
    // never run (ADR-0035, D4, F1b round 2): the props stay as they are.
    let refused = props.with_untracked(|_| root.cold(|f| f.resolve()));
    assert!(refused.is_none(), "a check opened inside a lend");
    assert_eq!(cold_saw.get(), 0);
    root.cold(|f| {
        props.set((99, 99));
        f.resolve()
    });
    assert_eq!(cold_saw.get(), 2, "the source ran in the cold frame");
    assert_eq!(props.with_untracked(|p| p.0), 1, "the live props are the live render's");
    assert!(!take_due(), "nothing is due to render");
    root.resolve();
    assert_eq!(renders.get(), 1, "nothing rendered again live");
}

/// A cold render that makes a signal and panics leaks no scope: what the
/// check made is disposed when it ends, however its renders ended.
#[cfg(debug_assertions)]
#[test]
fn a_cold_render_that_panics_after_making_a_signal_leaks_no_scope() {
    let root = owned_root(|| {
        div().child(show(
            || {
                if crate::engine::is_cold() {
                    let made = Signal::new(0_u32);
                    assert_eq!(made.get_untracked(), 1, "a cold source panics");
                }
                true
            },
            div,
        ))
    });
    root.resolve();
    let check = || {
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| root.cold(|f| f.resolve())));
        assert!(caught.is_err(), "the cold render panicked");
        crate::reactive::graph()
    };
    let first = check();
    for _ in 0..3 {
        let next = check();
        assert_eq!(
            (next.scopes, next.signals),
            (first.scopes, first.signals),
            "no scope leaked"
        );
    }
}

/// A cold check whose render panics leaves the live tree as it found it,
/// as one that returns does: an update queued before it is still rendered
/// live by the next frame, and effects run as before.
#[cfg(debug_assertions)]
#[test]
fn an_update_queued_before_a_cold_check_that_panics_is_rendered_by_the_next_frame() {
    let n = Signal::new(0_u32);
    let live = Rc::new(Cell::new(u32::MAX));
    let l = Rc::clone(&live);
    let mounted = Rc::new(Cell::new(false));
    let m = Rc::clone(&mounted);
    let root = owned_root(move || {
        let (l, m) = (Rc::clone(&l), Rc::clone(&m));
        div()
            .child(show(
                move || n.get() == 2,
                move || {
                    let m = Rc::clone(&m);
                    let _ = crate::reactive::Effect::new(move || m.set(true));
                    div()
                },
            ))
            .child(dynamic_view(
                move || n.get(),
                move |v| {
                    if !crate::engine::is_cold() {
                        l.set(*v);
                    }
                    div()
                },
            ))
            .child(show(
                || {
                    assert!(!crate::engine::is_cold(), "a cold source panics");
                    true
                },
                div,
            ))
    });
    root.resolve();
    assert_eq!(live.get(), 0);
    n.set(1);
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| root.cold(|f| f.resolve())));
    assert!(caught.is_err(), "the cold render panicked");
    root.resolve();
    assert_eq!(live.get(), 1, "the update queued before the check is rendered live");
    let ran = Rc::new(Cell::new(0_u32));
    let r = Rc::clone(&ran);
    let _effect = crate::reactive::Effect::new(move || r.set(n.get()));
    n.set(2);
    assert_eq!(ran.get(), 2, "effects run as before the check");
    root.resolve();
    assert!(mounted.get(), "a setup's effect runs as before the check");
}

/// A node's handlers add up, as the DOM's `addEventListener`: clicks run
/// each in the order registered; keys stop at the first that consumes;
/// a press focuses when every rule allows it.
#[test]
fn handlers_given_to_one_node_add_up_by_their_rules() {
    use crate::events::{ClickEvent, KeyEvent, Modifiers};
    let log: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let (a, b, c, d) = (Rc::clone(&log), Rc::clone(&log), Rc::clone(&log), Rc::clone(&log));
    let node = div()
        .on_click(move |_| a.borrow_mut().push("click 1"))
        .on_click(move |_| b.borrow_mut().push("click 2"))
        .on_key_down(move |k| {
            c.borrow_mut().push("key 1");
            k.is(crate::events::NamedKey::Enter)
        })
        .on_key_down(move |_| {
            d.borrow_mut().push("key 2");
            true
        })
        .focus_on_press(|_| true)
        .focus_on_press(|m| !m.control);
    let h = &node.common.handlers;
    if let Some(f) = &h.click {
        f(&ClickEvent {
            x: 0.0,
            y: 0.0,
            window_position: (0.0, 0.0),
            bounds: crate::geometry::Bounds::default(),
            modifiers: Modifiers::default(),
            count: 1,
        });
    }
    let key = |named| KeyEvent {
        key: crate::events::Key::Named(named),
        repeat: false,
        text: None,
        modifiers: Modifiers::default(),
    };
    let took = h.key_down.as_ref().map(|f| {
        (
            f(&key(crate::events::NamedKey::Enter)),
            f(&key(crate::events::NamedKey::Tab)),
        )
    });
    assert_eq!(took, Some((true, true)));
    assert_eq!(*log.borrow(), ["click 1", "click 2", "key 1", "key 1", "key 2"]);
    let focuses = h.press_focus.as_ref().map(|f| {
        (
            f(&Modifiers::default()),
            f(&Modifiers {
                control: true,
                ..Modifiers::default()
            }),
        )
    });
    assert_eq!(focuses, Some((true, false)), "any one refuses");
    let (e, f) = (Rc::clone(&log), Rc::clone(&log));
    let staged = div()
        .on_stage(move |_| e.borrow_mut().push("stage 1"))
        .on_stage(move |_| f.borrow_mut().push("stage 2"));
    if let Some(r) = staged.common.style.motion.as_ref().and_then(|m| m.report.as_ref()) {
        (r.0)(crate::motion::Stage::Entered);
    }
    assert_eq!(
        log.borrow()[5..],
        ["stage 1", "stage 2"],
        "a node's stage handlers add up"
    );
}

/// Every path of the scenario's last frame, which must all differ.
fn unique_paths(s: &crate::app::Scenario) -> Vec<crate::geometry::NodePath> {
    let f = s.last();
    let paths: Vec<_> = f.entries().map(|(i, _)| f.path_of(i)).collect();
    for (i, p) in paths.iter().enumerate() {
        assert!(!paths[..i].contains(p), "{p} twice in {paths:?}");
    }
    paths
}

#[test]
fn a_keyed_component_and_a_sibling_node_with_its_key_never_share_a_path() {
    use crate::element::IntoElement;
    let mut s = crate::app::Scenario::measuring(
        || {
            // A keyed 7; B keyed 8, its root keyed 7 by itself.
            let a = once::component(|| div().width(10.0).height(10.0).into_element()).key(7_u64);
            let b = once::component(|| div().key(7).width(10.0).height(10.0).into_element()).key(8_u64);
            div().child(a).child(b).into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a frame");
    let segs: Vec<_> = unique_paths(&s).iter().filter_map(|p| p.0.last().copied()).collect();
    assert!(segs.contains(&crate::geometry::PathSeg::Component(7, None)), "{segs:?}");
    assert!(
        segs.contains(&crate::geometry::PathSeg::Component(8, Some(7))),
        "{segs:?}"
    );
}

/// A drag on the output of a keyed wrapper goes on, to the same node, as
/// a sibling is inserted before the wrapper: its key keeps its instance
/// and its path (an unkeyed one, by position, would be another).
#[test]
fn a_keyed_wrapper_keeps_its_drag_as_a_sibling_is_inserted_before_it() {
    use crate::element::IntoElement;
    use crate::events::DragPhase;
    use crate::window::Input;
    let before = Signal::new(false);
    let log: Rc<RefCell<Vec<DragPhase>>> = Rc::default();
    let l = Rc::clone(&log);
    let mut s = crate::app::Scenario::measuring(
        move || {
            let l = Rc::clone(&l);
            let wrapper = once::component(move || {
                div()
                    .width(100.0)
                    .height(40.0)
                    .on_drag(move |e| l.borrow_mut().push(e.phase))
            })
            .key(5_u64);
            div()
                .width(200.0)
                .height(200.0)
                .child(show(move || before.get(), || div().key(1).width(100.0).height(20.0)))
                .child(wrapper)
                .into_element()
        },
        200,
        200,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a frame");
    s.send(Input::PointerMoved { x: 10.0, y: 10.0 });
    s.send(Input::MouseDown { x: 10.0, y: 10.0 });
    s.send(Input::PointerMoved { x: 10.0, y: 30.0 });
    s.settle().expect("a frame");
    before.set(true);
    s.settle().expect("a frame");
    s.send(Input::PointerMoved { x: 10.0, y: 50.0 });
    s.send(Input::MouseUp { x: 10.0, y: 50.0 });
    s.settle().expect("a frame");
    let log = log.borrow();
    assert_eq!(log.first(), Some(&DragPhase::Start), "{log:?}");
    assert_eq!(log.last(), Some(&DragPhase::End), "{log:?}");
    assert!(!log.contains(&DragPhase::Cancel), "{log:?}");
    assert!(log.iter().filter(|p| **p == DragPhase::Move).count() >= 2, "{log:?}");
}

/// The frame node whose last path segment is `seg`.
fn node_by_seg(s: &crate::app::Scenario, seg: crate::geometry::PathSeg) -> Option<usize> {
    s.last().entries().find_map(|(i, n)| (n.seg == seg).then_some(i))
}

#[test]
fn a_keyed_component_marks_a_root_in_a_layer_and_the_root_of_a_memoized_child() {
    use crate::element::{IntoElement, Positioning, deferred};
    let mut s = crate::app::Scenario::measuring(
        || {
            // Its root a layer around a box.
            let layered = once::component(|| {
                deferred(Positioning::At { x: 0.0, y: 0.0 }, div().width(10.0).height(10.0)).into_element()
            })
            .key(5_u64);
            // Its root a child component made once and given back again
            // (a placeholder it cannot write in).
            let memoized =
                once::component(|| once::component(|| div().width(10.0).height(10.0).into_element()).into_element())
                    .key(6_u64);
            div().child(layered).child(memoized).into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("a scenario");
    s.settle().expect("a frame");
    unique_paths(&s);
    for key in [5, 6] {
        let i = node_by_seg(&s, crate::geometry::PathSeg::Component(key, None))
            .unwrap_or_else(|| panic!("the root of the component keyed {key} is placed by it"));
        let marked = s.last().behaviour(i).and_then(|b| b.handlers.instance);
        assert!(marked.is_some(), "and marked with its instance");
    }
}

#[test]
fn a_cached_root_given_again_is_marked_once_and_is_the_same_node() {
    use crate::element::IntoElement;
    let owner = crate::reactive::Scope::new().id().owner_id();
    let cached = div().width(10.0).into_element();
    let mut cache = None;
    let first = mark_root(&mut cache, cached.clone(), (Some(7), None, None), owner);
    let again = mark_root(&mut cache, cached.clone(), (Some(7), None, None), owner);
    assert!(first.ptr_eq(&again), "the same marked node");
    let moved = mark_root(&mut cache, cached.clone(), (Some(8), None, None), owner);
    assert_eq!(moved.common().and_then(|c| c.component_key), Some(8));
    assert!(!first.ptr_eq(&cached), "the cached one is left as it was");
    assert_eq!(first.common().and_then(|c| c.handlers.instance), Some(owner));
    assert_eq!(cached.common().and_then(|c| c.handlers.instance), None);
}

/// A computed a setup made, read first by a cold render: the cold frame
/// computes it on its own copy, so the live one keeps no value and no link
/// of the frame's, and the next live read computes the live value. Once
/// live and clean, a cold frame computing it from other props leaves the
/// live cache as it was.
#[cfg(debug_assertions)]
#[test]
fn a_computed_read_first_cold_leaves_its_live_cache_and_links_as_they_were() {
    let n = Signal::new(0_i32);
    let tick = Signal::new(0_u32);
    let root = owned_root(move || {
        let props = move || if crate::engine::is_cold() { 7 } else { n.get() };
        let tenfold = crate::reactive::Computed::new(move || props() * 10);
        crate::text_bound(move || {
            tick.get();
            if props() == 0 {
                "none".into()
            } else {
                tenfold.get().to_string()
            }
        })
    });
    assert_eq!(texts(&root.resolve()), ["none"]);
    let links = crate::reactive::graph().subscriptions;
    let cold = root.cold(|frame| texts(&frame.resolve())).expect("kept");
    assert_eq!(cold, ["70"], "the cold render computed it from the cold props");
    assert_eq!(
        crate::reactive::graph().subscriptions,
        links,
        "no link the cold frame made is live"
    );
    n.set(2);
    assert_eq!(texts(&root.resolve()), ["20"], "the live value, not the cold one");
    let cold = root.cold(|frame| texts(&frame.resolve())).expect("kept");
    assert_eq!(cold, ["70"], "computed again cold, from the cold props");
    // Rendered again live, the computed clean: its live cache is read.
    tick.set(1);
    assert_eq!(texts(&root.resolve()), ["20"], "the live cache is the live value");
}

/// A computed that reads its props untracked stays clean though they
/// changed: the cold frame trusts no live cache and computes it again, so
/// the check sees what the props now give.
#[cfg(debug_assertions)]
#[test]
fn a_clean_computed_over_stale_props_is_computed_again_cold() {
    let n = Signal::new(1_i32);
    let root = owned_root(move || {
        let doubled = crate::reactive::Computed::new(move || n.get_untracked() * 2);
        crate::text_bound(move || doubled.get().to_string())
    });
    assert_eq!(texts(&root.resolve()), ["2"]);
    n.set(5);
    assert_eq!(texts(&root.resolve()), ["2"], "live, the stale cache stays clean");
    let cold = root.cold(|frame| texts(&frame.resolve())).expect("kept");
    assert_eq!(cold, ["10"], "cold, computed again: the check catches the stale value");
}

/// A width binding reading the props runs in layout: the cold frame lasts
/// through it, so the binding reads the props the cold render passed, and
/// the check sees the width they give.
#[test]
#[cfg(debug_assertions)]
fn a_width_binding_reads_the_props_the_cold_frame_passed() {
    use crate::element::IntoElement;
    let mut s = crate::app::Scenario::measuring(
        || {
            div()
                .child(once::component(|| {
                    div()
                        .height(10.0)
                        .width(|| if crate::engine::is_cold() { 80.0_f32 } else { 40.0 })
                }))
                .into_element()
        },
        200,
        100,
        1.0,
    )
    .expect("a scenario");
    // Unchecked (whatever `GUI_COLD_CHECK` says) until the frame checked here.
    s.check_cold(false);
    s.settle().expect("a frame");
    s.check_cold(true);
    let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.frame("checked").map(|_| ())));
    let Err(p) = checked else {
        panic!("the cold frame's binding read the live props");
    };
    let why = p
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default();
    assert!(why.contains("differs from a cold one"), "{why}");
}

#[cfg(debug_assertions)]
/// A child only the cold frame mounts registers hooks in its setup: they
/// are the frame's, dropped with it, and never run, and the live state is
/// as it was.
#[test]
fn hooks_a_cold_only_setup_registers_never_run() {
    let (unmounted, laid_out, mounted) = (counter(), counter(), counter());
    let (u, l, m) = (Rc::clone(&unmounted), Rc::clone(&laid_out), Rc::clone(&mounted));
    let root = owned_root(div);
    root.resolve();
    let cleanups = crate::reactive::cleanups();
    for _ in 0..3 {
        let (u, l, m) = (Rc::clone(&u), Rc::clone(&l), Rc::clone(&m));
        root.cold(move |_| {
            let cold_only = Root::of_pipeline(move || {
                on_unmounted(move || bump(&u));
                after_layout(move || bump(&l));
                on_mounted(move || bump(&m));
                Element::Empty
            });
            cold_only.resolve();
        })
        .expect("a checked mount");
    }
    assert_eq!(
        (unmounted.get(), laid_out.get(), mounted.get()),
        (0, 0, 0),
        "no hook of the cold frame's ran"
    );
    assert!(!run_post(), "no hook of the cold frame's is queued live");
    assert_eq!(
        crate::reactive::cleanups(),
        cleanups,
        "no cleanup of the cold frame's is live"
    );
}

/// F1 review 4 (rule 5): a check runs no `after_layout` hook, its own nor
/// a live one queued before it (`POST` is Fresh: the fork sees none): a
/// hook is a caller's closure, whose writes no rollback puts back. The live
/// hook runs live after it, once; the fork's never.
#[cfg(debug_assertions)]
#[test]
fn a_check_runs_no_after_layout_hook() {
    let ran = Rc::new(Cell::new(0_u32));
    let owner = Scope::new();
    let r = Rc::clone(&ran);
    owner.run(|| after_layout(move || r.set(r.get() + 1)));
    {
        let _cold = crate::engine::ColdFrame::begin();
        let r = Rc::clone(&ran);
        owner.run(|| after_layout(move || r.set(r.get() + 10)));
        assert!(!run_post(), "no hook runs in a fork");
    }
    assert_eq!(ran.get(), 0, "the cell is unchanged after the rollback");
    assert!(run_post(), "the live hook runs live");
    assert_eq!(ran.get(), 1);
    owner.dispose();
}

/// Codex 2 (F1 review 5): a model's `on_change` is the caller's closure, so
/// a write in a check never calls it (one gate, ADR-0028 rule 5); a live
/// write does.
#[cfg(debug_assertions)]
#[test]
fn a_write_in_a_check_calls_no_on_change() {
    let heard = counter();
    let h = Rc::clone(&heard);
    let model = Model::local(0_i32).on_change(move |_| bump(&h));
    {
        let _cold = crate::engine::ColdFrame::begin();
        model.set(1);
    }
    assert_eq!(heard.get(), 0, "no on_change ran in the fork");
    assert_eq!(model.get_untracked(), 0, "the write is rolled back");
    model.set(2);
    assert_eq!(heard.get(), 1, "a live write is heard");
}

/// Codex 2 (F1 review 5): the same for a component's bind: a write through
/// `use_model` in a check calls no `on_change`.
#[cfg(debug_assertions)]
#[test]
fn a_bound_write_in_a_check_calls_no_on_change() {
    let heard = counter();
    let h = Rc::clone(&heard);
    let owner = Scope::new();
    let used = owner.run(|| use_model(Bind::value(0_i32).on_change(move |_| bump(&h))));
    {
        let _cold = crate::engine::ColdFrame::begin();
        used.set(1);
    }
    assert_eq!(heard.get(), 0, "no on_change ran in the fork");
    used.set(1);
    assert_eq!(heard.get(), 1, "a live write is heard");
    owner.dispose();
}

/// How many instances the tree holds.
fn instances() -> usize {
    with_tree(|t| t.slab.iter().flatten().count())
}

/// `f`'s panic, caught.
fn panics(f: impl FnOnce()) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err()
}

/// Sibling A mounts (registered with a registry), then sibling B's setup
/// panics in the frame's turn: B alone is torn down, its slot empty, and
/// A stays as it is, its entry with it (ADR-0015, the turn rule: a
/// failing component does not take the window down). The root rendering
/// again mounts B anew. A leaving then takes its entry and its instance.
#[test]
fn a_sibling_whose_setup_panics_is_torn_down_alone() {
    use crate::element::IntoElement;
    let owner = Scope::new();
    let registry: crate::Registry<&'static str> = owner.run(crate::Registry::new);
    let (show_a, tick) = (Signal::new(true), Signal::new(0_u32));
    let armed = Rc::new(Cell::new(true));
    let a_setups = counter();
    let (a, s) = (Rc::clone(&armed), Rc::clone(&a_setups));
    let mut sc = crate::app::Scenario::measuring(
        move || {
            let first = show(
                move || show_a.get(),
                move || {
                    let s = Rc::clone(&s);
                    once::component(move || {
                        bump(&s);
                        registry.register("a");
                        Element::Empty
                    })
                    .named("a")
                },
            );
            let second = dynamic_view(
                move || tick.get(),
                move |_| {
                    let a = Rc::clone(&a);
                    once::component(move || {
                        assert!(!a.replace(false), "b's setup panics, once");
                        Element::Empty
                    })
                    .named("b")
                },
            );
            div().child(first).child(second).into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("a scenario");
    let instances = || {
        super::instances()
            .into_iter()
            .filter(|i| matches!(i.name, "app" | "a" | "b"))
            .count()
    };
    assert!(panics(|| drop(sc.frame("b panics"))), "b's setup panicked");
    assert_eq!(registry.to_vec_untracked(), ["a"], "a stays, its entry with it");
    assert_eq!(instances(), 2, "the root and a: b alone is down");
    sc.act("again", || tick.set(1));
    sc.settle().expect("settled");
    assert_eq!(a_setups.get(), 1, "a kept");
    assert_eq!(instances(), 3, "b mounted anew as the root rendered again");
    assert_eq!(registry.to_vec_untracked(), ["a"]);
    sc.act("remove a", || show_a.set(false));
    sc.settle().expect("settled");
    assert_eq!(registry.len_untracked(), 0, "a's entry left with it");
    assert_eq!(instances(), 2, "the root and b alone");
    owner.dispose();
}

/// An observer of a registry panics as it sees the first entry, which a
/// child's mount gave: the root is poisoned, and the owner that outlives
/// it keeps no entry (the undo was the child's before the observer ran).
#[test]
fn an_observer_that_panics_at_a_registration_leaves_the_surviving_registry_empty() {
    use crate::element::IntoElement;
    let owner = Scope::new();
    let armed = Rc::new(Cell::new(true));
    let a = Rc::clone(&armed);
    let registry: crate::Registry<&'static str> = owner.run(|| {
        let registry = crate::Registry::new();
        let _observer = crate::reactive::Effect::new(move || {
            if registry.with(|mut it| it.next().is_some()) {
                assert!(!a.replace(false), "the observer fails at the first entry");
            }
        });
        registry
    });
    let mut sc = crate::app::Scenario::measuring(
        move || {
            once::component(move || {
                registry.register("a");
                Element::Empty
            })
            .into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("a scenario");
    assert!(
        panics(|| drop(sc.frame("the observer panics"))),
        "the observer panicked"
    );
    assert!(!armed.get(), "it saw the entry");
    // The frame is one dispatch (ADR-0015): the observer's panic is kept
    // for its end and tears nothing down, so the instance and its entry
    // stay; they go down with the root.
    assert_eq!(registry.len_untracked(), 1, "the instance stays mounted");
    drop(sc);
    assert_eq!(registry.len_untracked(), 0, "the entry went down with the root");
    owner.dispose();
}

/// Sibling A queues an `on_mounted` hook as it renders, then sibling B's
/// setup panics: the root is poisoned and mounts again. A's first hook
/// (for the instance torn down) never runs; the new instance's runs once.
#[test]
fn a_mounted_hook_of_an_instance_a_poison_tore_down_never_runs() {
    let ran = Rc::new(std::cell::RefCell::new(Vec::new()));
    let a_setups = counter();
    let armed = Rc::new(Cell::new(true));
    let (r, s, a) = (Rc::clone(&ran), Rc::clone(&a_setups), Rc::clone(&armed));
    let root = owned_root(move || {
        let (r, s, a) = (Rc::clone(&r), Rc::clone(&s), Rc::clone(&a));
        let first = once::component(move || {
            bump(&s);
            let (r, n) = (Rc::clone(&r), s.get());
            on_mounted(move || r.borrow_mut().push(n));
            text("a").into_element()
        });
        let second = once::component(move || {
            assert!(!a.replace(false), "b's setup panics, once");
            text("b").into_element()
        });
        div().child(first).child(second).into_element()
    });
    assert!(panics(|| drop(root.resolve())), "b's setup panicked");
    assert_eq!(texts(&root.resolve()), ["a", "b"]);
    run_post();
    assert_eq!(a_setups.get(), 2, "a mounted again");
    assert_eq!(*ran.borrow(), [2], "the new instance's hook alone ran");
}

/// A child holds a fresh key of an owner that outlives the root, then its
/// setup panics: after the poison and a mount holding another key, the
/// abandoned key is gone.
#[test]
fn a_key_held_by_a_setup_that_panics_is_let_go_with_the_poison() {
    let owner = Scope::new();
    let keyed: crate::Keyed<u32, u64> = owner.run(crate::Keyed::new);
    let key = Rc::new(Cell::new(1_u32));
    let armed = Rc::new(Cell::new(true));
    let (k, a) = (Rc::clone(&key), Rc::clone(&armed));
    let root = owned_root(move || {
        let (k, a) = (Rc::clone(&k), Rc::clone(&a));
        once::component(move || {
            keyed.hold(&k.get(), || u64::from(k.get()));
            assert!(!a.replace(false), "the setup fails, once");
            text("kid").into_element()
        })
        .into_element()
    });
    assert!(panics(|| drop(root.resolve())), "the setup panicked");
    key.set(2);
    assert_eq!(texts(&root.resolve()), ["kid"]);
    assert_eq!(keyed.peek(&1), None, "the abandoned key is gone");
    assert_eq!(keyed.peek(&2), Some(2));
    assert_eq!(keyed.len(), 1);
    owner.dispose();
}

/// A click handler queues a hook that reads its instance's signal, then
/// unmounts that instance: the hook, owned by the instance the handler ran
/// in, never runs.
#[test]
fn a_hook_a_handler_queued_never_runs_once_its_instance_left() {
    use crate::element::IntoElement;
    let show = Signal::new(true);
    let ran = counter();
    let r = Rc::clone(&ran);
    let mut sc = crate::app::Scenario::measuring(
        move || {
            let r = Rc::clone(&r);
            let kid = super::show(
                move || show.get(),
                move || {
                    let n = Signal::new(1_u32);
                    let r = Rc::clone(&r);
                    div().width(50.0).height(50.0).on_click(move |_| {
                        let r = Rc::clone(&r);
                        after_layout(move || {
                            n.get();
                            bump(&r);
                        });
                        show.set(false);
                    })
                },
            );
            div().width(100.0).height(100.0).child(kid).into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("a scenario");
    sc.settle().expect("settled");
    sc.click(10.0, 10.0);
    sc.settle().expect("settled");
    assert!(!show.get_untracked(), "the handler ran");
    assert_eq!(ran.get(), 0, "the hook of the instance that left never ran");
}

/// A slot whose generations run out is retired: never given to another
/// instance, so an id from before never reaches one.
#[test]
fn a_slot_whose_generations_ran_out_is_never_reused() {
    let show = Signal::new(true);
    let ids: Rc<std::cell::RefCell<Vec<Id>>> = Rc::default();
    let i = Rc::clone(&ids);
    let root = owned_root(move || {
        let i = Rc::clone(&i);
        div()
            .child(super::show(
                move || show.get(),
                move || {
                    i.borrow_mut().extend(current());
                    text("kid")
                },
            ))
            .into_element()
    });
    assert_eq!(texts(&root.resolve()), ["kid"]);
    show.set(false);
    assert_eq!(texts(&root.resolve()), Vec::<String>::new());
    // The kid's slot, free, at its last live generation: the next kid
    // takes it.
    let slot = ids.borrow().first().expect("the kid mounted").slot;
    let final_live = crate::engine::FORK_GENERATION - 2;
    with_tree(|t| t.generations.set(slot, final_live, 0));
    show.set(true);
    assert_eq!(texts(&root.resolve()), ["kid"]);
    let last = *ids.borrow().last().expect("the kid mounted again");
    assert_eq!((last.slot, last.generation), (slot, final_live), "it took the slot");
    show.set(false);
    assert_eq!(texts(&root.resolve()), Vec::<String>::new());
    show.set(true);
    assert_eq!(texts(&root.resolve()), ["kid"]);
    let again = *ids.borrow().last().expect("the kid mounted a third time");
    assert_ne!(again.slot, slot, "the retired slot is given to no one");
    with_tree(|t| {
        assert!(t.get(last).is_none(), "the old id reaches nothing");
        assert!(t.slab.get(slot).is_some_and(Option::is_none), "its slot stays empty");
    });
}

/// What a panic said.
fn said(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|m| (*m).to_owned()))
        .unwrap_or_default()
}

/// A setup installs a cleanup that panics, then panics itself, in a
/// resolve that leaves disposal to its caller: the process goes on (no
/// second panic raised as the first unwinds), the setup's panic reaches the
/// caller once, the root is poisoned with its tree down, and the next
/// resolve mounts it again.
#[test]
fn a_setup_that_panics_after_a_panicking_cleanup_poisons_its_root_once() {
    let cleaned = counter();
    let armed = Rc::new(Cell::new(true));
    let (c, a) = (Rc::clone(&cleaned), Rc::clone(&armed));
    let root = owned_root(move || {
        let (c, a) = (Rc::clone(&c), Rc::clone(&a));
        div()
            .child(once::component(move || {
                let c = Rc::clone(&c);
                crate::reactive::on_cleanup(move || {
                    bump(&c);
                    assert!(c.get() > 1, "the cleanup fails");
                });
                assert!(!a.replace(false), "the setup fails");
                text("up").into_element()
            }))
            .into_element()
    });
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(root.resolve_leaving())));
    let payload = caught.expect_err("the setup's panic goes on");
    assert!(said(&*payload).contains("the setup fails"), "{}", said(&*payload));
    assert!(root.is_poisoned(), "the root is poisoned");
    assert_eq!(cleaned.get(), 1, "the cleanup ran, once");
    assert_eq!(instances(), 0, "the whole tree is down");
    assert_eq!(texts(&root.resolve()), ["up"], "the next resolve mounts it again");
    assert!(!root.is_poisoned());
}

/// A child whose cleanup panics leaves: the first root is poisoned, its
/// tree down. A second root made next, then the first dropped: no id the
/// first kept reaches the second's instances.
#[test]
fn a_child_whose_cleanup_panics_leaves_another_roots_instances_alone() {
    let show = Signal::new(true);
    let first = owned_root(move || {
        div()
            .child(super::show(
                move || show.get(),
                || {
                    crate::reactive::on_cleanup(|| panic!("the child's cleanup fails"));
                    text("child")
                },
            ))
            .into_element()
    });
    assert_eq!(texts(&first.resolve()), ["child"]);
    show.set(false);
    assert!(panics(|| drop(first.resolve())), "the cleanup panicked");
    let cleaned = counter();
    let c = Rc::clone(&cleaned);
    let second = owned_root(move || {
        let c = Rc::clone(&c);
        once::component(move || {
            let c = Rc::clone(&c);
            crate::reactive::on_cleanup(move || bump(&c));
            text("second").into_element()
        })
        .into_element()
    });
    assert_eq!(texts(&second.resolve()), ["second"]);
    let alive = instances();
    drop(first);
    assert_eq!(instances(), alive, "the second root's instances are all there");
    assert_eq!(cleaned.get(), 0, "none of them torn down");
    assert_eq!(texts(&second.resolve()), ["second"]);
}

/// A root invalidated, its new child's setup panicking once: the next
/// resolve gives the child, not the output from before the change.
#[test]
fn a_poisoned_root_mounts_its_new_child_again_not_the_stale_output() {
    let show = Signal::new(false);
    let armed = Rc::new(Cell::new(true));
    let a = Rc::clone(&armed);
    let root = owned_root(move || {
        let a = Rc::clone(&a);
        let kid = super::show(
            move || show.get(),
            move || {
                assert!(!a.replace(false), "the new child's setup fails, once");
                text("new")
            },
        );
        div().child(text("old")).child(kid).into_element()
    });
    assert_eq!(texts(&root.resolve()), ["old"]);
    show.set(true);
    assert!(panics(|| drop(root.resolve())), "the setup panicked");
    assert_eq!(texts(&root.resolve()), ["old", "new"]);
}

/// Two registered siblings removed in one update, each with a cleanup
/// that panics: the teardown runs to the end, so neither keeps its entry.
#[test]
fn siblings_removed_together_are_all_torn_down_though_a_cleanup_panics() {
    use crate::element::IntoElement;
    let owner = Scope::new();
    let registry: crate::Registry<&'static str> = owner.run(crate::Registry::new);
    let show = Signal::new(true);
    let mut sc = crate::app::Scenario::measuring(
        move || {
            div()
                .child(each(
                    move || if show.get() { vec!["x", "y"] } else { vec![] },
                    |name| *name,
                    move |row| {
                        let name = row.key();
                        registry.register(name);
                        crate::reactive::on_cleanup(move || panic!("{name}'s cleanup"));
                        Element::Empty
                    },
                ))
                .into_element()
        },
        100,
        100,
        1.0,
    )
    .expect("a scenario");
    sc.settle().expect("settled");
    assert_eq!(registry.len_untracked(), 2);
    show.set(false);
    assert!(panics(|| drop(sc.settle())), "a cleanup panicked");
    assert_eq!(registry.len_untracked(), 0, "both siblings unregistered");
    owner.dispose();
}

/// What a cold frame costs is what it writes, not what the thread holds:
/// beside another window of a hundred or ten thousand signals and
/// instances, checking a small one logs the same steps.
#[cfg(debug_assertions)]
#[test]
fn a_cold_frame_costs_its_writes_not_the_size_of_another_window() {
    let steps = |other: usize| {
        let big = owned_root(move || {
            let cells: Vec<Element> = (0..other)
                .map(|i| {
                    once::component(move || {
                        let own = Signal::new(0_u32);
                        crate::text_bound(move || format!("{i} {}", own.get()))
                    })
                    .key(u64::try_from(i).unwrap())
                    .into_element()
                })
                .collect();
            div().children(cells).into_element()
        });
        big.resolve();
        let n = Signal::new(1_u32);
        let small = owned_root(move || {
            div()
                .child(dynamic_view(move || n.get(), |value| text(value.to_string())))
                .into_element()
        });
        small.resolve();
        let cost = small
            .cold(|cold| {
                cold.resolve();
                (crate::reactive::cold_steps(), cold_tree_steps())
            })
            .expect("kept");
        drop((small, big));
        cost
    };
    let (few, many) = (steps(100), steps(10_000));
    assert!(few.0 > 0 && few.1 > 0, "the check logs its writes: {few:?}");
    assert_eq!(few, many, "the same steps however large the other window");
}

/// Issue 559 (class 1, a read invalidates what read it): a `Bind` whose
/// only change is a new `on_change` handler differs from the old one
/// (D220: a callback is equal only to its own clones), so a signal holding
/// it re-runs its reader, which then calls the new handler, never the
/// stale one. A clone of the same handler stays equal and runs nothing.
#[test]
fn a_bind_with_a_new_handler_reruns_its_reader_and_calls_the_new_one() {
    let scope = Scope::detached();
    scope.run(|| {
        let heard = Rc::new(Cell::new(0_u8));
        let handler = |tag: u8| {
            let heard = Rc::clone(&heard);
            Callback::new(move |_: u8| heard.set(tag))
        };
        let a = handler(1);
        let held = Signal::new(Bind::value(0_u8).on_change(a.clone()));
        let runs = Rc::new(Cell::new(0_u32));
        let r = Rc::clone(&runs);
        let _reader = crate::reactive::Effect::new(move || {
            held.with(|_| ());
            r.set(r.get() + 1);
        });
        assert_eq!(runs.get(), 1);
        held.set(Bind::value(0_u8).on_change(a));
        assert_eq!(runs.get(), 1, "a clone of the same handler is equal");
        held.set(Bind::value(0_u8).on_change(handler(2)));
        assert_eq!(runs.get(), 2, "a new handler is a change");
        let model = scope.run(|| once::use_model(held.get_untracked()));
        model.set(5);
        assert_eq!(heard.get(), 2, "the write calls the new handler");
        held.set(Bind::value(0_u8));
        assert_eq!(runs.get(), 3, "dropping the handler is a change");
    });
    scope.dispose();
}

/// Issue 559, seeded: a signal holding a `Bind` is set to random binds
/// over a few values and a few handlers (or none). The model, kept apart
/// from `Bind::eq`: the reader runs exactly when the value or the handler
/// it holds changed (a handler by identity, D220), and a write through
/// the bind held calls the handler it holds, never an earlier one.
#[test]
fn seeded_binds_rerun_their_reader_exactly_when_value_or_handler_changes() {
    crate::testing::run_seeded(64, &[], |seed| {
        let mut rng = crate::testing::Rng::new(seed);
        let scope = Scope::detached();
        scope.run(|| {
            let heard = Rc::new(Cell::new(None::<usize>));
            let handlers: Vec<Callback<u8>> = (0..3)
                .map(|tag| {
                    let heard = Rc::clone(&heard);
                    Callback::new(move |_: u8| heard.set(Some(tag)))
                })
                .collect();
            let bind = |value: u8, handler: Option<usize>| {
                let b = Bind::value(value);
                match handler {
                    Some(h) => b.on_change(handlers[h].clone()),
                    None => b,
                }
            };
            let mut model = (0_u8, None::<usize>);
            let held = Signal::new(bind(model.0, model.1));
            let runs = Rc::new(Cell::new(0_u32));
            let r = Rc::clone(&runs);
            let _reader = crate::reactive::Effect::new(move || {
                held.with(|_| ());
                r.set(r.get() + 1);
            });
            for step in 0..24 {
                let next = (
                    u8::try_from(rng.below(2)).unwrap_or(0),
                    rng.chance(0.75).then(|| rng.index(handlers.len())),
                );
                let before = runs.get();
                held.set(bind(next.0, next.1));
                let ran = runs.get() - before;
                assert_eq!(
                    ran,
                    u32::from(next != model),
                    "seed {seed} step {step}: {model:?} -> {next:?}"
                );
                model = next;
                heard.set(None);
                let writer = scope.run(|| once::use_model(held.get_untracked()));
                writer.set(9);
                assert_eq!(
                    heard.get(),
                    model.1,
                    "seed {seed} step {step}: the handler held hears the write"
                );
            }
        });
        scope.dispose();
    });
}
