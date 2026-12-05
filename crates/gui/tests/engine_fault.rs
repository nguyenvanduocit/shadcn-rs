//! ENGINE-FAULT (D219): the fault and recovery tail. Each test is the
//! reproducer of one issue in `docs/issues.tsv`, kept as a regression test.

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use gui::app::Scenario;
use gui::prelude::*;
use gui::{Color, Role, Signal, div};

/// Issue 27 (class 1, a panic in app code): a bound text, bound style
/// value or bound attribute whose run panicked (its first, or a later one)
/// runs again only when what it read before the panic changes, not at
/// every resolve of its node for another binding's sake (here a bound
/// background on the same node).
#[test]
fn issue_27_a_panicked_binding_does_not_rerun_for_an_unrelated_binding() {
    for kind in ["text", "width", "attribute"] {
        for first_ok in [false, true] {
            let calls = Rc::new(Cell::new(0_u32));
            let lit = Signal::new(false);
            let boom = Signal::new(!first_ok);
            let c = Rc::clone(&calls);
            let mut s = Scenario::measuring(
                move || {
                    let c = Rc::clone(&c);
                    let bg = move || if lit.get() { Color::BLACK } else { Color::WHITE };
                    let run = move || {
                        c.set(c.get() + 1);
                        if boom.get() {
                            panic!("{kind}");
                        }
                    };
                    match kind {
                        "text" => gui::element::text_bound(move || -> String {
                            run();
                            "ok".to_owned()
                        })
                        .background(bg)
                        .into_element(),
                        "width" => div()
                            .height(10.0)
                            .width(move || -> f32 {
                                run();
                                10.0
                            })
                            .background(bg)
                            .into_element(),
                        _ => div()
                            .height(10.0)
                            .role(Role::Tab)
                            .aria_expanded(move || -> bool {
                                run();
                                true
                            })
                            .background(bg)
                            .into_element(),
                    }
                },
                100,
                100,
                1.,
            )
            .expect("scenario");
            let first = catch_unwind(AssertUnwindSafe(|| s.settle()));
            assert_eq!(
                first.is_err(),
                !first_ok,
                "{kind}: the first run panicked: {}",
                !first_ok
            );
            if first_ok {
                // Its next run panics (the read it made changed).
                boom.set(true);
                assert!(catch_unwind(AssertUnwindSafe(|| s.settle())).is_err(), "{kind}");
            }
            let ran = calls.get();
            lit.set(true);
            let again = catch_unwind(AssertUnwindSafe(|| s.settle()));
            assert!(
                again.is_ok(),
                "{kind} (first ok {first_ok}): an unrelated binding's change does not rerun the panicked one"
            );
            assert_eq!(calls.get(), ran, "{kind} (first ok {first_ok}): it did not run again");
            // What it read changes: it runs again, and gives. (Under
            // GUI_COLD_CHECK=1 the cold build runs it too.)
            boom.set(false);
            s.settle().expect("frame");
            assert!(calls.get() > ran, "{kind}: it ran again when what it read changed");
        }
    }
}

/// Rescheduled by its own drop (hostile code, AGAINST the threat model):
/// a check's disposal of it runs away.
struct Again(Option<Rc<gui::Root>>);

impl gui::engine::FreshValue for Again {}

impl Drop for Again {
    fn drop(&mut self) {
        let carried = self.0.take();
        AGAIN.with_borrow_mut(|a| a.push(Again(carried)));
    }
}

gui::engine_local! {
    [Fresh] static AGAIN: RefCell<Vec<Again>> = RefCell::default();
}

/// Issue 21 (class 1, a fault that misstates what it left): a runaway
/// sets aside what the check still held, a live value it carried among
/// it, so that value never ends live (ADR-0035, T1's carve-out). The
/// fault names the runaway and says so, not that the live state is whole.
#[cfg(debug_assertions)]
#[test]
fn issue_21_a_runaway_says_a_live_value_it_set_aside_never_ends() {
    let scope = gui::Scope::new();
    let root = Rc::new(scope.run(|| gui::Root::new(|| div().into_element())));
    AGAIN.with(|_| ());
    let held = Rc::clone(&root);
    let fault = catch_unwind(AssertUnwindSafe(move || {
        gui::testing::in_check(move || AGAIN.with_borrow_mut(|a| a.push(Again(Some(held)))));
    }));
    let said = fault.expect_err("the runaway faults the check");
    let said = said.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(said.contains("Runaway"), "{said}");
    assert!(said.contains("a live value among them never ends"), "{said}");
    assert!(!said.contains("the live state is whole"), "{said}");
    drop(root);
    scope.dispose();
    gui::engine::shutdown();
}
