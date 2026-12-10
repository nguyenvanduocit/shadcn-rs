//! `pointer_focus_scope` entry and ancestry (POINTER-SCOPE, D332, issues 817 and
//! 818; failure classes 37 and 7; design: docs/m10/design-pointer-scope.md).
//!
//! - Entry (rules 1-3): the user's latest act of pointing at or selecting a
//!   node (a press, an assistive-technology `Focus`) sets `here` to that
//!   node's scope chain; every committed focus write to a node sets it to that
//!   node's chain; a blur keeps it. A user who left a scope by moving focus
//!   from nowhere has left it.
//! - Ancestry (rules 6-8): a request, a Tab stop and a window-key listener
//!   look at the whole chain of scopes above them, never only the nearest.
//!   Entry goes up, never down.
//!
//! [`seeded_pointer_scope_moves_match_the_entry_model`] judges each step of a
//! seeded script against [`Model`], which implements the rules from the note
//! and reads no engine state.
#![expect(clippy::expect_used, reason = "a scenario that cannot run is a failed test")]

use std::cell::Cell;
use std::rc::Rc;

use gui::app::Scenario;
use gui::prelude::*;
use gui::window::Input;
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
fn tab_from_the_inner_scope_reaches_the_outer_scopes_next_stop() {
    let mut n = nested();
    n.s.click(20.0, 20.0);
    n.s.settle().expect("settled");
    n.s.press(NamedKey::Tab, Modifiers::default());
    n.s.settle().expect("settled");
    assert_eq!(focused(&mut n.s, &n.hs), "outer");
}

#[test]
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

#[test]
fn a_preview_whose_field_blurs_can_focus_its_field_again() {
    let (mut s, hs) = preview_and_control();
    s.click(20.0, 20.0);
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "inside");
    s.act("blur", || gui::focus::set_focus(None, false));
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "none");
    s.act("the preview focuses its field again", || hs[0].1.focus());
    s.settle().expect("settled");
    assert_eq!(
        focused(&mut s, &hs),
        "inside",
        "a blur is no act of leaving: a field that unmounts can be replaced"
    );
}

#[test]
fn an_entered_outer_scope_does_not_open_an_inner_preview() {
    let mut n = nested();
    // The outer scope's background: the user is in the outer scope only.
    n.s.click(250.0, 250.0);
    n.s.settle().expect("settled");
    let inner = n.hs[0].1;
    n.s.act("request", || inner.focus());
    n.s.settle().expect("settled");
    assert_eq!(
        focused(&mut n.s, &n.hs),
        "none",
        "entry goes up to the outer scope, never down into a nested preview"
    );
}

#[test]
fn with_nothing_focused_a_pressed_preview_hears_its_key_and_tab_enters_it() {
    let (inside, other) = (FocusHandle::new(), FocusHandle::new());
    let keys = Rc::new(Cell::new(0_u32));
    let counted = Rc::clone(&keys);
    let mut s = Scenario::measuring(
        move || {
            let counted = Rc::clone(&counted);
            div()
                .child(
                    div()
                        .size(100.0)
                        .pointer_focus_scope()
                        .on_window_key(move |e| {
                            if e.is(NamedKey::F2) {
                                counted.set(counted.get().saturating_add(1));
                                return true;
                            }
                            false
                        })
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
    let hs = [("inside", inside), ("other", other)];
    s.press(NamedKey::F2, Modifiers::default());
    s.settle().expect("settled");
    assert_eq!(keys.get(), 0, "never entered: the preview's shortcut is not heard");
    s.click(80.0, 80.0);
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "none", "a press on a background focuses nothing");
    s.press(NamedKey::F2, Modifiers::default());
    s.settle().expect("settled");
    assert_eq!(
        keys.get(),
        1,
        "the user pointed into the preview: its shortcut is heard"
    );
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle().expect("settled");
    assert_eq!(
        focused(&mut s, &hs),
        "inside",
        "Tab starts in the preview the user pressed"
    );
}

/// Send assistive technology's `action` to the node labelled `label`.
fn assistive(s: &mut Scenario, action: accesskit::Action, label: &str) {
    let mut ts = gui::text::TextSystem::new();
    let focus = s.read(gui::focus::focused);
    let tree = gui::access::tree(s.last(), focus, 1.0, "t", &mut ts);
    let target_node = tree
        .nodes
        .iter()
        .find(|(_, n)| n.label() == Some(label))
        .map(|(id, _)| *id)
        .expect("a node by that label");
    drop(s.send(Input::Act(accesskit::ActionRequest {
        action,
        target_tree: accesskit::TreeId::ROOT,
        target_node,
        data: None,
    })));
}

#[test]
fn an_assistive_focus_action_enters_a_preview() {
    let (inside, other) = (FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .size(100.0)
                        .pointer_focus_scope()
                        .child(div().size(40.0).track_focus(inside).aria_label("inside")),
                )
                .child(div().size(40.0).track_focus(other))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    let hs = [("inside", inside), ("other", other)];
    assistive(&mut s, accesskit::Action::Focus, "inside");
    s.settle().expect("settled");
    assert_eq!(
        focused(&mut s, &hs),
        "inside",
        "a screen reader's Focus is the user locating the node, as a press is"
    );
}

#[test]
fn a_press_in_an_inner_preview_that_focuses_an_outer_control_enters_the_inner_one() {
    let (card, field) = (FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div().size(200.0).track_focus(card).child(
                div()
                    .size(100.0)
                    .pointer_focus_scope()
                    .child(div().size(40.0).track_focus(field)),
            )
        },
        300,
        300,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    let hs = [("card", card), ("field", field)];
    // The preview's background: the nearest focusable above it is the card,
    // outside the preview. The press's own focus write must not undo the entry.
    s.click(80.0, 80.0);
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "card");
    s.act("request", || field.focus());
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "field", "the press was in the preview");
}

#[test]
fn a_request_made_before_its_field_is_laid_out_is_judged_when_it_is() {
    let shown = gui::Signal::new(false);
    let (host, inside) = (FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .size(100.0)
                        .pointer_focus_scope()
                        .child(div().size(40.0).track_focus(inside)),
                )
                .child(gui::component::show(
                    move || shown.get(),
                    move || div().size(40.0).track_focus(host),
                ))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    let hs = [("inside", inside), ("host", host)];
    // Never entered: a request for the field of the preview is refused once
    // laid out, though its scope was not known when it was made.
    s.act("mount and focus", || inside.focus());
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "none");
    // The user is in the preview; then the app mounts a host field and focuses
    // it in one turn, before layout published it (rule 5): the user is there.
    s.click(80.0, 80.0);
    s.settle().expect("settled");
    s.act("mount a host field and focus it", || {
        shown.set(true);
        host.focus();
    });
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "host");
    s.act("blur", || gui::focus::set_focus(None, false));
    s.settle().expect("settled");
    s.act("a late request", || inside.focus());
    s.settle().expect("settled");
    assert_eq!(
        focused(&mut s, &hs),
        "none",
        "focus went to the host field: the user left the preview, though layout had not published that field"
    );
}

#[test]
fn a_request_made_before_its_field_is_laid_out_is_judged_by_the_focus_it_was_made_from() {
    // POINTER-SCOPE r1 (Codex 1): with a preview field focused, one callback
    // focuses the host, mounts another preview field and requests it. The
    // request was made from the host, outside the preview: the field the user
    // had left in an earlier settle does not authorize it.
    let (first, host, late) = (FocusHandle::new(), FocusHandle::new(), FocusHandle::new());
    let shown = gui::Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .size(120.0)
                        .pointer_focus_scope()
                        .child(div().size(40.0).track_focus(first))
                        .child(gui::component::show(
                            move || shown.get(),
                            move || div().size(40.0).track_focus(late),
                        )),
                )
                .child(div().size(40.0).track_focus(host))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    let hs = [("first", first), ("host", host), ("late", late)];
    s.click(20.0, 20.0);
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "first");
    s.act("leave, then request a preview field not yet laid out", || {
        host.focus();
        shown.set(true);
        late.focus();
    });
    s.settle().expect("settled");
    assert_eq!(
        focused(&mut s, &hs),
        "host",
        "the request came from the host: the field left in an earlier settle does not authorize it"
    );
}

#[test]
fn a_request_for_a_field_that_is_not_there_leaves_where_the_user_is() {
    // POINTER-SCOPE r1 (Codex 2): a request whose target is not in the frame
    // moves the user nowhere; the entry of an earlier press survives it.
    let (inside, gone) = (FocusHandle::new(), FocusHandle::new());
    let shown = gui::Signal::new(true);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .size(100.0)
                        .pointer_focus_scope()
                        .child(div().size(40.0).track_focus(inside)),
                )
                .child(gui::component::show(
                    move || shown.get(),
                    move || div().size(40.0).track_focus(gone),
                ))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    let hs = [("inside", inside), ("gone", gone)];
    s.act("unmount a field", || shown.set(false));
    s.settle().expect("settled");
    s.click(80.0, 80.0);
    s.settle().expect("settled");
    s.act("request the absent field", || gone.focus());
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "none");
    s.act("request the preview's field", || inside.focus());
    s.settle().expect("settled");
    assert_eq!(
        focused(&mut s, &hs),
        "inside",
        "the press entered the preview; an absent field changed nothing"
    );
}

#[test]
fn a_stale_request_for_an_unmounted_field_does_not_refuse_its_replacement() {
    // POINTER-SCOPE r1 (Claude 1): F1 unmounts, a stale request for it comes,
    // then one for F2, which replaced it.
    let second = gui::Signal::new(false);
    let (f1, f2) = (FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div().size(100.0).pointer_focus_scope().child(
                div()
                    .child(gui::component::show(
                        move || !second.get(),
                        move || div().size(40.0).track_focus(f1),
                    ))
                    .child(gui::component::show(
                        move || second.get(),
                        move || div().size(40.0).track_focus(f2),
                    )),
            )
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    let hs = [("f1", f1), ("f2", f2)];
    s.click(20.0, 20.0);
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "f1");
    s.act("swap the field", || second.set(true));
    s.settle().expect("settled");
    s.act("a stale request", || f1.focus());
    s.settle().expect("settled");
    s.act("the replacement", || f2.focus());
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "f2", "the user is still in the preview");
}

#[test]
fn tab_after_a_press_on_a_preview_background_goes_on_from_the_press() {
    // POINTER-SCOPE r1 (Codex 3, rule 7): the press is where Tab starts, not
    // the top of the page.
    let (host, inside) = (FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            div().child(div().size(40.0).track_focus(host)).child(
                div()
                    .size(100.0)
                    .pointer_focus_scope()
                    .child(div().size(40.0).track_focus(inside)),
            )
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    let hs = [("host", host), ("inside", inside)];
    s.click(80.0, 100.0);
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "none");
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle().expect("settled");
    assert_eq!(
        focused(&mut s, &hs),
        "inside",
        "Tab traverses from the press, not from the first stop"
    );
}

#[test]
fn two_unpublished_requests_in_one_turn_cannot_enter_a_preview() {
    // POINTER-SCOPE r2 (Codex 1): the first request, not yet laid out, is no
    // authority for the second; the pair is judged as one against the focus
    // before it, which is none.
    let (a, b) = (FocusHandle::new(), FocusHandle::new());
    let shown = gui::Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div().pointer_focus_scope().child(gui::component::show(
                move || shown.get(),
                move || {
                    div()
                        .child(div().size(40.0).track_focus(a))
                        .child(div().size(40.0).track_focus(b))
                },
            ))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    let hs = [("a", a), ("b", b)];
    s.act("mount both and request both", || {
        shown.set(true);
        a.focus();
        b.focus();
    });
    s.settle().expect("settled");
    assert_eq!(
        focused(&mut s, &hs),
        "none",
        "an untouched preview is not entered by requests"
    );
}

#[test]
fn a_blurred_request_for_an_absent_field_does_not_survive_its_mount() {
    // POINTER-SCOPE r2 (Codex 2): a request for a field not there, then a
    // blur, is over by the end of the frame; mounting the field later takes
    // nothing from the entry of a press.
    let (inside, later) = (FocusHandle::new(), FocusHandle::new());
    let shown = gui::Signal::new(false);
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    div()
                        .size(100.0)
                        .pointer_focus_scope()
                        .child(div().size(40.0).track_focus(inside)),
                )
                .child(gui::component::show(
                    move || shown.get(),
                    move || div().size(40.0).track_focus(later),
                ))
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    let hs = [("inside", inside), ("later", later)];
    s.click(80.0, 80.0);
    s.settle().expect("settled");
    s.act("request the absent field, then blur", || {
        later.focus();
        gui::focus::set_focus(None, false);
    });
    s.settle().expect("settled");
    s.act("mount it, asking nothing", || shown.set(true));
    s.settle().expect("settled");
    s.act("request the preview's field", || inside.focus());
    s.settle().expect("settled");
    assert_eq!(focused(&mut s, &hs), "inside", "the press entered the preview");
}

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

/// What a steady settle and a re-patch of a scope node and of what is inside
/// it allocate, with and without scopes in the tree (two nested here).
fn patch_allocations(scoped: bool) -> [(u64, u64); 3] {
    let grown = gui::Signal::new(false);
    let (a, b) = (FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(
        move || {
            let inner = div()
                .size(move || if grown.get() { 61.0 } else { 60.0 })
                .child(div().size(move || if grown.get() { 41.0 } else { 40.0 }).track_focus(b));
            let outer = div()
                .size(move || if grown.get() { 101.0 } else { 100.0 })
                .child(div().size(40.0).track_focus(a))
                .child(if scoped { inner.pointer_focus_scope() } else { inner });
            div().child(if scoped { outer.pointer_focus_scope() } else { outer })
        },
        200,
        200,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    // Warm: the first patch of each shape makes its buffers.
    for on in [true, false, true, false] {
        s.act("warm", || grown.set(on));
        s.settle().expect("settled");
    }
    let count = |s: &mut Scenario, f: &mut dyn FnMut(&mut Scenario)| {
        let ((), heap) = gui::heap::measure(|| f(s));
        let heap = heap.expect("counted");
        (heap.allocations, heap.allocated)
    };
    let steady = count(&mut s, &mut |s| s.settle().expect("settled"));
    let grow = count(&mut s, &mut |s| {
        s.act("grow", || grown.set(true));
        s.settle().expect("settled");
    });
    let shrink = count(&mut s, &mut |s| {
        s.act("shrink", || grown.set(false));
        s.settle().expect("settled");
    });
    [steady, grow, shrink]
}

#[test]
fn scopes_add_no_allocation_to_a_steady_frame_or_a_repatch() {
    let (plain, scoped) = (patch_allocations(false), patch_allocations(true));
    if std::env::var_os("GUI_COLD_CHECK").is_none() {
        assert_eq!(
            scoped, plain,
            "(allocations, bytes) of a steady settle, a grow and a shrink: a re-patch reuses a scope's chain"
        );
    } else {
        // A cold check builds each scope's chain again by design; what a
        // re-patch adds over a steady settle is still nothing.
        let extra = |at: usize| scoped[at].0.saturating_sub(plain[at].0);
        assert_eq!(
            (extra(1), extra(2)),
            (extra(0), extra(0)),
            "a re-patch adds allocations for scopes"
        );
    }
}

/// A field of the generator's fixture. `Slot` (in the outer scope) and `Free`
/// (outside every scope) are fields the app swaps for another handle each (an
/// unmount and a mount), so a request can name one that is not laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Host,
    Outer,
    Inner,
    Slot,
    Free,
}

/// Which swappable field a place is.
const fn swappable(p: Place) -> Option<usize> {
    match p {
        Place::Slot => Some(0),
        Place::Free => Some(1),
        _ => None,
    }
}

/// The scopes above a place, nearest first (`"O"` outer, `"I"` inner).
const fn chain(p: Place) -> &'static [&'static str] {
    match p {
        Place::Host | Place::Free => &[],
        Place::Outer | Place::Slot => &["O"],
        Place::Inner => &["I", "O"],
    }
}

/// What a press can land on and Tab can start from, in document order: the
/// page itself, a field, or the background of a scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Page,
    Field(Place),
    Background(Place),
}

const ORDER: [Spot; 8] = [
    Spot::Page,
    Spot::Field(Place::Host),
    Spot::Background(Place::Outer),
    Spot::Background(Place::Inner),
    Spot::Field(Place::Inner),
    Spot::Field(Place::Outer),
    Spot::Field(Place::Slot),
    Spot::Field(Place::Free),
];

/// What the app does in a callback. Several run before one settle (a batch),
/// so a request can be made before the field it names is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    /// A request for a field; for a swappable one, the handle mounted now.
    Request(Place),
    /// A request for the handle of a swappable field that is not mounted now.
    Stale(Place),
    Blur,
    /// Unmount a swappable field and mount the other handle's.
    Swap(Place),
}

/// A field as the app names it: a swappable one by the handle it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fld {
    place: Place,
    handle: u8,
}

/// Focus on a field that was requested before it was laid out and has not been
/// judged yet (D335): the last judged focus, and `here` as of the request.
#[derive(Clone)]
struct Pending {
    base: Option<Fld>,
    here: &'static [&'static str],
}

/// What one step of the generator does.
#[derive(Clone, Debug)]
enum Step {
    PressField(Place),
    PressBackground(Place),
    Tab,
    Key(Place),
    Batch(Vec<Act>),
}

/// D332 as a model: it holds what the user can see (the focused field, the
/// scopes of the user's latest locating act, where Tab starts) and the key
/// counters, and reads no engine state.
#[derive(Clone)]
struct Model {
    focused: Option<Fld>,
    /// Focus is on a field requested before it was laid out, not yet judged.
    pending: Option<Pending>,
    here: &'static [&'static str],
    start: Option<Spot>,
    start_handle: u8,
    /// The field Tab starts from was unmounted since: where it was is a gap
    /// between its neighbours, which the model does not follow.
    start_lost: bool,
    /// Which handle of each swappable field is mounted.
    mounted: [u8; 2],
    /// Within a batch: this field's swap has not been laid out yet.
    swapped: [bool; 2],
    keys: [u32; 3],
}

impl Model {
    fn new() -> Self {
        Self {
            focused: None,
            pending: None,
            here: &[],
            start: None,
            start_handle: 0,
            start_lost: false,
            mounted: [0; 2],
            swapped: [false; 2],
            keys: [0; 3],
        }
    }

    /// The field `p` as the app names it now.
    fn fld(&self, p: Place) -> Fld {
        Fld {
            place: p,
            handle: swappable(p).and_then(|i| self.mounted.get(i)).copied().unwrap_or(0),
        }
    }

    /// Whether the field is in the frame the app's last layout made: until
    /// the settle, a swapped-out handle is still there and its replacement is not.
    fn laid(&self, f: Fld) -> bool {
        match swappable(f.place) {
            Some(i) => {
                let now = self.mounted.get(i).copied().unwrap_or(0);
                if self.swapped.get(i).copied().unwrap_or(false) {
                    f.handle != now
                } else {
                    f.handle == now
                }
            }
            None => true,
        }
    }

    /// Whether the field is mounted once the batch is laid out.
    fn mounted_after(&self, f: Fld) -> bool {
        swappable(f.place).is_none_or(|i| self.mounted.get(i).copied() == Some(f.handle))
    }

    /// The scopes the user is in: the focused field's, or `here` with none.
    fn active(&self) -> &'static [&'static str] {
        self.focused.map_or(self.here, |f| chain(f.place))
    }

    /// The scopes of the focus a request is made from: the last judged one.
    fn base_chain(&self) -> &'static [&'static str] {
        let from = match &self.pending {
            Some(p) => p.base,
            None => self.focused,
        };
        from.map_or(&[], |f| chain(f.place))
    }

    /// Rule 2: judged focus on a field.
    fn focus_on(&mut self, f: Fld) {
        self.focused = Some(f);
        self.pending = None;
        self.here = chain(f.place);
        self.start = Some(Spot::Field(f.place));
        self.start_handle = f.handle;
        self.start_lost = false;
    }

    /// Whether Tab's start is known: a start on a field the app unmounted is
    /// where the neighbours' gap is, which the model does not follow.
    fn start_known(&self) -> bool {
        let gone = match self.start {
            Some(Spot::Field(p)) => {
                self.start_lost
                    || !self.mounted_after(Fld {
                        place: p,
                        handle: self.start_handle,
                    })
            }
            _ => false,
        };
        self.focused.is_some() || !gone
    }

    /// Rule 6: the nearest scope of the target is none, above the focus the
    /// request is made from, or among the scopes of the user's latest act.
    fn open(&self, p: Place) -> bool {
        chain(p)
            .first()
            .is_none_or(|t| self.base_chain().contains(t) || self.here.contains(t))
    }

    /// An app request for `t`.
    fn request(&mut self, t: Fld) {
        if self.laid(t) {
            if self.open(t.place) {
                self.focus_on(t);
            }
        } else {
            // Not laid out: focus goes there at once, unjudged (D335). The base
            // is the last judged focus, kept across a run of such requests.
            let base = match &self.pending {
                Some(p) => p.base,
                None => self.focused,
            };
            self.pending = Some(Pending { base, here: self.here });
            self.focused = Some(t);
        }
    }

    fn act(&mut self, act: Act) {
        match act {
            Act::Request(p) => self.request(self.fld(p)),
            Act::Stale(p) => {
                let other = self.fld(p).handle ^ 1;
                self.request(Fld {
                    place: p,
                    handle: other,
                });
            }
            // Rule 3: a blur keeps `here`; it ends unjudged focus.
            Act::Blur => {
                self.focused = None;
                self.pending = None;
            }
            Act::Swap(p) => {
                if self.start == Some(Spot::Field(p)) {
                    self.start_lost = true;
                }
                if let Some(i) = swappable(p) {
                    if let Some(m) = self.mounted.get_mut(i) {
                        *m ^= 1;
                    }
                    if let Some(s) = self.swapped.get_mut(i) {
                        *s = true;
                    }
                }
            }
        }
    }

    /// What layout and the settle do after a batch.
    fn settle(&mut self) {
        if let Some(p) = self.pending.take()
            && let Some(f) = self.focused
            && self.mounted_after(f)
        {
            // Judged once, now that it is laid out: by the focus before the run
            // of requests and the entry as of the last of them.
            let base_scopes = p.base.map_or(&[][..], |b| chain(b.place));
            let open = chain(f.place)
                .first()
                .is_none_or(|t| base_scopes.contains(t) || p.here.contains(t));
            if open {
                self.here = chain(f.place);
            } else {
                match p.base.filter(|b| self.mounted_after(*b)) {
                    Some(b) => {
                        self.focused = Some(b);
                        self.here = chain(b.place);
                    }
                    None => self.focused = None,
                }
            }
        }
        // Focus on a field that is not there goes at the frame's end.
        if self.focused.is_some_and(|f| !self.mounted_after(f)) {
            self.focused = None;
        }
        if let Some(f) = self.focused {
            self.start = Some(Spot::Field(f.place));
            self.start_handle = f.handle;
            self.start_lost = false;
        }
        self.swapped = [false; 2];
    }

    fn step(&mut self, step: &Step) {
        match step {
            Step::PressField(p) => {
                // Rule 1: the press locates the field, and its own focus write
                // does not override that.
                self.focus_on(self.fld(*p));
            }
            Step::PressBackground(p) => {
                self.focused = None;
                self.here = chain(*p);
                // Rule 7: Tab goes on from the press.
                self.start = Some(match p {
                    Place::Host | Place::Free => Spot::Page,
                    p => Spot::Background(*p),
                });
            }
            Step::Batch(acts) => {
                for act in acts {
                    self.act(*act);
                }
                self.settle();
            }
            Step::Tab => {
                // Rule 7: a stop is eligible when its nearest scope is none or
                // among the scopes the user is in; Tab goes on after where it
                // is (the focused field, or the press or field before it).
                let active = self.active();
                let from = self
                    .focused
                    .map(|f| Spot::Field(f.place))
                    .or(self.start)
                    .and_then(|c| ORDER.iter().position(|s| *s == c));
                let stop = |s: &Spot| match s {
                    Spot::Field(p) if chain(*p).first().is_none_or(|t| active.contains(t)) => Some(*p),
                    _ => None,
                };
                let after = from.map_or(0, |at| at.saturating_add(1));
                let next = ORDER
                    .iter()
                    .skip(after)
                    .find_map(stop)
                    .or_else(|| ORDER.iter().find_map(stop));
                if let Some(p) = next {
                    self.focus_on(self.fld(p));
                }
            }
            Step::Key(p) => {
                // Rule 8: a listener is eligible like a stop.
                let active = self.active();
                if chain(*p).first().is_none_or(|t| active.contains(t)) {
                    let slot = match p {
                        Place::Host | Place::Free => 0,
                        Place::Outer | Place::Slot => 1,
                        Place::Inner => 2,
                    };
                    if let Some(n) = self.keys.get_mut(slot) {
                        *n = n.saturating_add(1);
                    }
                }
            }
        }
    }
}

/// The fixture: a host field and key F2 on the page; an outer scope (key F3)
/// holding an inner scope (key F4, one field) and a field of its own.
struct Fixture {
    s: Scenario,
    fields: [(Place, FocusHandle); 3],
    /// The two handles each swappable field takes in turn, which is mounted,
    /// and the signal that mounts the second.
    swappable: [[FocusHandle; 2]; 2],
    mounted: [u8; 2],
    swapped: [gui::Signal<bool>; 2],
    keys: [Rc<Cell<u32>>; 3],
}

fn listener(count: &Rc<Cell<u32>>, key: NamedKey) -> impl Fn(&gui::KeyEvent) -> bool + 'static {
    let count = Rc::clone(count);
    move |e| {
        if e.is(key) {
            count.set(count.get().saturating_add(1));
            return true;
        }
        false
    }
}

fn fixture() -> Fixture {
    let (host, outer, inner) = (FocusHandle::new(), FocusHandle::new(), FocusHandle::new());
    let keys: [Rc<Cell<u32>>; 3] = std::array::from_fn(|_| Rc::new(Cell::new(0)));
    let shared = keys.clone();
    let slots: [[FocusHandle; 2]; 2] = std::array::from_fn(|_| [FocusHandle::new(), FocusHandle::new()]);
    let swaps: [gui::Signal<bool>; 2] = std::array::from_fn(|_| gui::Signal::new(false));
    let (slot, swapped) = (slots[0], swaps[0]);
    let (free, free_swapped) = (slots[1], swaps[1]);
    let mut s = Scenario::measuring(
        move || {
            div()
                .on_window_key(listener(&shared[0], NamedKey::F2))
                .child(div().size(40.0).track_focus(host))
                .child(
                    div()
                        .size(300.0)
                        .pointer_focus_scope()
                        .on_window_key(listener(&shared[1], NamedKey::F3))
                        .child(
                            div()
                                .size(100.0)
                                .pointer_focus_scope()
                                .on_window_key(listener(&shared[2], NamedKey::F4))
                                .child(div().size(40.0).track_focus(inner)),
                        )
                        .child(div().size(40.0).track_focus(outer))
                        .child(gui::component::show(
                            move || !swapped.get(),
                            move || div().size(40.0).track_focus(slot[0]),
                        ))
                        .child(gui::component::show(
                            move || swapped.get(),
                            move || div().size(40.0).track_focus(slot[1]),
                        )),
                )
                .child(gui::component::show(
                    move || !free_swapped.get(),
                    move || div().size(40.0).track_focus(free[0]),
                ))
                .child(gui::component::show(
                    move || free_swapped.get(),
                    move || div().size(40.0).track_focus(free[1]),
                ))
        },
        400,
        400,
        1.0,
    )
    .expect("scenario");
    s.settle().expect("settled");
    Fixture {
        s,
        fields: [(Place::Host, host), (Place::Outer, outer), (Place::Inner, inner)],
        swappable: slots,
        mounted: [0; 2],
        swapped: swaps,
        keys,
    }
}

/// What a batch does to the engine, in order.
enum Op {
    Focus(FocusHandle),
    Blur,
    Mount(gui::Signal<bool>, bool),
}

impl Fixture {
    /// The handle of swappable field `i` that is mounted now (or, with `other`,
    /// the one that is not).
    fn swappable_handle(&self, i: usize, other: bool) -> FocusHandle {
        let mounted = self.mounted.get(i).copied().unwrap_or(0);
        let which = usize::from(if other { mounted ^ 1 } else { mounted });
        self.swappable
            .get(i)
            .and_then(|pair| pair.get(which))
            .copied()
            .expect("two handles")
    }

    fn handle(&self, p: Place) -> FocusHandle {
        if let Some(i) = swappable(p) {
            return self.swappable_handle(i, false);
        }
        self.fields
            .iter()
            .find(|(q, _)| *q == p)
            .map(|(_, h)| *h)
            .expect("every place has a field")
    }

    /// Where a press points on the window.
    fn at(step: &Step) -> Option<(f32, f32)> {
        match step {
            Step::PressField(Place::Host) => Some((20.0, 20.0)),
            Step::PressField(Place::Inner) => Some((20.0, 60.0)),
            Step::PressField(Place::Outer) => Some((20.0, 160.0)),
            Step::PressField(Place::Slot) => Some((20.0, 200.0)),
            Step::PressField(Place::Free) => Some((20.0, 360.0)),
            Step::PressBackground(Place::Host | Place::Slot | Place::Free) => Some((300.0, 20.0)),
            Step::PressBackground(Place::Inner) => Some((80.0, 130.0)),
            Step::PressBackground(Place::Outer) => Some((250.0, 300.0)),
            _ => None,
        }
    }

    fn run(&mut self, step: &Step) {
        if let Some((x, y)) = Self::at(step) {
            self.s.click(x, y);
        } else {
            match step {
                Step::Batch(acts) => {
                    let mut ops = Vec::new();
                    for act in acts {
                        match act {
                            Act::Request(p) => ops.push(Op::Focus(self.handle(*p))),
                            Act::Stale(p) => {
                                if let Some(i) = swappable(*p) {
                                    ops.push(Op::Focus(self.swappable_handle(i, true)));
                                }
                            }
                            Act::Blur => ops.push(Op::Blur),
                            Act::Swap(p) => {
                                if let Some(i) = swappable(*p)
                                    && let Some(m) = self.mounted.get_mut(i)
                                    && let Some(signal) = self.swapped.get(i)
                                {
                                    *m ^= 1;
                                    ops.push(Op::Mount(*signal, *m == 1));
                                }
                            }
                        }
                    }
                    self.s.act("batch", move || {
                        for op in ops {
                            match op {
                                Op::Focus(h) => h.focus(),
                                Op::Blur => gui::focus::set_focus(None, false),
                                Op::Mount(signal, on) => signal.set(on),
                            }
                        }
                    });
                }
                Step::Tab => self.s.press(NamedKey::Tab, Modifiers::default()),
                Step::Key(p) => {
                    let key = match p {
                        Place::Host | Place::Free => NamedKey::F2,
                        Place::Outer | Place::Slot => NamedKey::F3,
                        Place::Inner => NamedKey::F4,
                    };
                    self.s.press(key, Modifiers::default());
                }
                Step::PressField(_) | Step::PressBackground(_) => {}
            }
        }
        self.s.settle().expect("settled");
    }

    fn seen(&mut self) -> (Option<Place>, [u32; 3]) {
        let focus = self.s.read(gui::focus::focused);
        let mut at = self.fields.iter().find(|(_, h)| Some(h.id()) == focus).map(|(p, _)| *p);
        for (place, i) in [(Place::Slot, 0), (Place::Free, 1)] {
            if self
                .swappable
                .get(i)
                .is_some_and(|pair| pair.iter().any(|h| Some(h.id()) == focus))
            {
                at = Some(place);
            }
        }
        (at, [self.keys[0].get(), self.keys[1].get(), self.keys[2].get()])
    }
}

/// A seeded source of choices.
struct Draw(u64);

impl Draw {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.checked_rem(n).unwrap_or(0)
    }

    /// A field: with `swappable_only`, one of the two the app swaps.
    fn place(&mut self, swappable_only: bool) -> Place {
        if swappable_only {
            return if self.below(2) == 0 { Place::Slot } else { Place::Free };
        }
        match self.below(5) {
            0 => Place::Host,
            1 => Place::Outer,
            2 => Place::Inner,
            3 => Place::Slot,
            _ => Place::Free,
        }
    }

    /// A place with a scope chain a press or a key can name (no swappable).
    fn spot(&mut self) -> Place {
        match self.below(3) {
            0 => Place::Host,
            1 => Place::Outer,
            _ => Place::Inner,
        }
    }

    /// The next step, drawn against what the model says is possible: at most
    /// one swap of a field in a batch, and Tab only where it starts somewhere
    /// the model follows. Any run of requests can come before one settle.
    fn step(&mut self, model: &Model) -> Step {
        match self.below(9) {
            0 => Step::PressField(self.place(false)),
            1 => Step::PressBackground(self.spot()),
            2 if model.start_known() => Step::Tab,
            2 | 3 => Step::Key(self.spot()),
            _ => {
                let mut scratch = model.clone();
                let mut acts = Vec::new();
                for _ in 0..=self.below(4) {
                    let act = match self.below(8) {
                        0..=2 => Act::Request(self.place(false)),
                        3 | 4 => Act::Stale(self.place(true)),
                        5 | 6 => {
                            let p = self.place(true);
                            if swappable(p).and_then(|i| scratch.swapped.get(i)).copied() == Some(false) {
                                Act::Swap(p)
                            } else {
                                Act::Blur
                            }
                        }
                        _ => Act::Blur,
                    };
                    scratch.act(act);
                    acts.push(act);
                }
                Step::Batch(acts)
            }
        }
    }
}

/// How many seeded scripts run: enough that each of the bugs found in review
/// (two unlaid requests in one turn; a blurred request that outlived its frame)
/// is red on the tree that had it.
const SEEDS: u64 = 96;

#[test]
fn seeded_pointer_scope_moves_match_the_entry_model() {
    // Every seed runs to its first mismatch, so the report names all that fail.
    let mut failed = Vec::new();
    for seed in 1_u64..=SEEDS {
        let mut f = fixture();
        let mut model = Model::new();
        let mut draw = Draw(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut script = Vec::new();
        for n in 0..16 {
            let step = draw.step(&model);
            f.run(&step);
            model.step(&step);
            script.push(format!("{step:?}"));
            let (seen, expected) = (f.seen(), (model.focused.map(|f| f.place), model.keys));
            if seen != expected {
                failed.push(format!(
                    "seed {seed} step {n}: engine {seen:?}, model {expected:?} (here {:?}); script {}",
                    model.here,
                    script.join(" ; ")
                ));
                break;
            }
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {SEEDS} seeds differ from the model of D332/D335:\n{}",
        failed.len(),
        failed.join("\n")
    );
}
