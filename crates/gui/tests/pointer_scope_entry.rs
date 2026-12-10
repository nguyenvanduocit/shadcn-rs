//! Repros for two open edges of `pointer_focus_scope` (SCALE-HIT-FOLLOW, issues
//! "Claude r2 PLAUSIBLE" failure class 37 and class 7). Each fails on the current
//! tree and is ignored until the engine owner decides the rule it names; remove
//! the `ignore` with the fix.
//!
//! - A background press enters a scope with no focus change, so the entry is
//!   only cleared by a focus that leaves the scope *from inside it* (the
//!   `from` of `write_focus`, focus.rs); a user who left by moving focus from
//!   nowhere leaves the scope entered.
//! - Nested scopes are tracked by the nearest scope only (`keyboard_scope`
//!   inherited in layout/patch.rs): a Tab stop or window-key listener of the
//!   outer scope is excluded while focus is in the inner one, and a press in
//!   the inner scope does not enter the outer.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::app::Scenario;
use gui::prelude::*;
use gui::{FocusHandle, Modifiers, NamedKey, div};

/// The name of the focused handle, `"none"` when none of `handles` is.
fn focused(s: &mut Scenario, handles: &[(&'static str, FocusHandle)]) -> &'static str {
    let focused = s.read(gui::focus::focused);
    handles
        .iter()
        .find(|(_, h)| Some(h.id()) == focused)
        .map_or("none", |(n, _)| *n)
}

/// A preview (a pointer focus scope, `inside` in it) above a control outside it.
fn preview_and_control() -> (Scenario, [(&'static str, FocusHandle); 2]) {
    let (inside, other) = (FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .size(100.0)
                        .pointer_focus_scope()
                        .child(div().size(40.0).track_focus(inside)),
                )
                .child(div().size(40.0).track_focus(other))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    (s, [("inside", inside), ("other", other)])
}

#[test]
fn a_request_into_a_never_entered_preview_is_refused() {
    let (mut s, hs) = preview_and_control();
    s.act("request", || hs[0].1.focus());
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "none");
}

#[test]
#[ignore = "SCALE-HIT-FOLLOW class 37: a background press enters the scope and a focus move from nowhere does not leave it"]
fn a_preview_pressed_on_its_background_is_left_by_moving_focus_out() {
    let (mut s, hs) = preview_and_control();
    // Nothing is focused; the press lands on the preview's background.
    s.click(80.0, 80.0);
    s.settle().expect("settled");
    s.act("focus the control", || hs[1].1.focus());
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "other");
    s.act("a late request", || hs[0].1.focus());
    s.settle().expect("settled");
    assert_eq!(
        focused(&mut s, &hs),
        "other",
        "the user left the preview: a request does not enter it again"
    );
}

struct Nested {
    s: Scenario,
    hs: [(&'static str, FocusHandle); 2],
    keys: Rc<Cell<u32>>,
}

/// An outer scope with a window-key listener on it, holding an inner scope
/// (`inner`), then a control (`outer`) of the outer scope alone.
fn nested() -> Nested {
    let (inner, outer) = (FocusHandle::new(), FocusHandle::new());
    let keys = Rc::new(Cell::new(0_u32));
    let counted = Rc::clone(&keys);
    let mut s = Scenario::measuring(
        move || {
            let counted = Rc::clone(&counted);
            div()
                .size(300.0)
                .pointer_focus_scope()
                .on_window_key(move |e| {
                    if e.is(NamedKey::F2) {
                        counted.set(counted.get().saturating_add(1));
                        return true;
                    }
                    false
                })
                .child(
                    div()
                        .size(100.0)
                        .pointer_focus_scope()
                        .child(div().size(40.0).track_focus(inner)),
                )
                .child(div().size(40.0).track_focus(outer))
        },
        400,
        400,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    Nested {
        s,
        hs: [("inner", inner), ("outer", outer)],
        keys,
    }
}

#[test]
#[ignore = "SCALE-HIT-FOLLOW class 7: a window-key listener of the outer scope is excluded while focus is in the inner one"]
fn an_outer_scopes_window_key_listener_hears_focus_in_the_inner_scope() {
    let mut n = nested();
    n.s.click(20.0, 20.0);
    n.s.settle().expect("settled");
    assert_eq!(focused(&mut n.s, &n.hs), "inner");
    n.s.press(NamedKey::F2, Modifiers::default());
    n.s.settle().expect("settled");
    assert_eq!(n.keys.get(), 1, "focus in the inner scope is inside the outer scope");
}

#[test]
#[ignore = "SCALE-HIT-FOLLOW class 7: Tab skips the outer scope's stops while focus is in the inner one"]
fn tab_from_the_inner_scope_reaches_the_outer_scopes_next_stop() {
    let mut n = nested();
    n.s.click(20.0, 20.0);
    n.s.settle().expect("settled");
    n.s.press(NamedKey::Tab, Modifiers::default());
    n.s.settle().expect("settled");
    assert_eq!(focused(&mut n.s, &n.hs), "outer");
}

#[test]
#[ignore = "SCALE-HIT-FOLLOW class 7: a press in the inner scope enters only the inner scope"]
fn a_request_into_the_outer_scope_after_a_press_in_the_inner_one_is_accepted() {
    let mut n = nested();
    n.s.click(20.0, 20.0);
    n.s.settle().expect("settled");
    let outer = n.hs[1].1;
    n.s.act("request", || outer.focus());
    n.s.settle().expect("settled");
    assert_eq!(
        focused(&mut n.s, &n.hs),
        "outer",
        "the press was inside the outer scope too"
    );
}
