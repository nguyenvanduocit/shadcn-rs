# POINTER-SCOPE r1: Codex review (FAIL, three IMPORTANT)

Repros run with `GUI_COLD_CHECK=1 SHADCN_RS_AGENT=REVIEW-PS-CODEX cargo test -p gui --test repro_pointer_scope` (exit 101;
file deleted; recreate as regression tests in crates/gui/tests/pointer_scope_entry.rs). The 12 existing scenarios passed.

## 1. A late request can take focus back into a preview the user just left (class 37, rules 2, 5, 6)

With a preview field focused, one callback focuses the host, mounts another preview field and requests it. The host write
succeeds; after settle the new preview field holds focus. Root cause: the deferred request remembers its target, but the
guard uses the focus from the previous settle (`self.last`) as its source, and that earlier field still authorizes the
preview. Path: may_focus admits the unpublished target focus.rs:1117; write_focus records only its id :1083; the guard
consults self.last :1903; last advances :2112.

## 2. Requesting an unmounted field erases a valid background entry (classes 3, 37, rules 3, 5)

After a background press enters the preview, requesting an unmounted handle correctly leaves focus empty, but then a
request for the preview's live field is refused. Root cause: the guard treats a target still missing at settle as a
published target outside every scope. Path: lookup defaults to an empty chain focus.rs:1473; the late branch writes it
into `here` :1913; drop_lost clears focus :1812; the live field's request fails the gate :1120.

## 3. Tab after a preview-background press jumps to a host control before the preview (class 7, rule 7)

No prior focus, a host stop before the preview: the first Tab focuses the host; rule 7 specifies traversal from the press
point. Root cause: the press updates scope eligibility but records no navigation start for a background hit. Path:
interact.rs:2381 records the chain; the navigation start update sits inside the `Some(id)` branch focus.rs:1090; Tab finds
no marker :2149 and selects index 0 :2190.

## Generator gaps (why the three escaped)

The seeded model settles after every step, has a fixed topology, and keeps its old Tab start on a background press; the
fixture has no RTL and no layers. Not exercised: allocation counts, recorded replay, live reparenting, middle-scope
removal, touch, cross-layer Tab.

## Repro

```rust
use gui::app::Scenario;
use gui::prelude::*;
use gui::{FocusHandle, Modifiers, NamedKey, div};

#[test]
fn previous_settle_cannot_authorize_late_request() {
    let (first, host, late) = (FocusHandle::new(), FocusHandle::new(), FocusHandle::new());
    let shown = gui::Signal::new(false);
    let mut s = Scenario::measuring(move || div()
        .child(div().size(120.).pointer_focus_scope()
            .child(div().size(40.).track_focus(first))
            .child(gui::component::show(move || shown.get(),
                move || div().size(40.).track_focus(late))))
        .child(div().size(40.).track_focus(host)), 200, 200, 1.).unwrap();
    s.settle().unwrap();
    s.click(20., 20.);
    s.settle().unwrap();
    assert_eq!(s.read(gui::focus::focused), Some(first.id()));
    s.act("leave, then request an unpublished preview field", || {
        host.focus();
        assert_eq!(gui::focus::focused(), Some(host.id()));
        shown.set(true);
        late.focus();
    });
    s.settle().unwrap();
    assert_eq!(s.read(gui::focus::focused), Some(host.id()), "late = {:?}", late.id());
}

#[test]
fn nonexistent_target_preserves_entry() {
    let (inside, gone) = (FocusHandle::new(), FocusHandle::new());
    let shown = gui::Signal::new(true);
    let mut s = Scenario::measuring(move || div()
        .child(div().size(100.).pointer_focus_scope().child(div().size(40.).track_focus(inside)))
        .child(gui::component::show(move || shown.get(), move || div().size(40.).track_focus(gone))),
        200, 200, 1.).unwrap();
    s.settle().unwrap();
    s.act("unmount target", || shown.set(false));
    s.settle().unwrap();
    s.click(80., 80.);
    s.settle().unwrap();
    s.act("request absent target", || gone.focus());
    s.settle().unwrap();
    assert_eq!(s.read(gui::focus::focused), None);
    s.act("request entered field", || inside.focus());
    s.settle().unwrap();
    assert_eq!(s.read(gui::focus::focused), Some(inside.id()));
}

#[test]
fn tab_from_pressed_background() {
    let (host, inside) = (FocusHandle::new(), FocusHandle::new());
    let mut s = Scenario::measuring(move || div()
        .child(div().size(40.).track_focus(host))
        .child(div().size(100.).pointer_focus_scope()
            .child(div().size(40.).track_focus(inside))), 200, 200, 1.).unwrap();
    s.settle().unwrap();
    s.click(80., 100.);
    s.settle().unwrap();
    assert_eq!(s.read(gui::focus::focused), None);
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle().unwrap();
    assert_eq!(s.read(gui::focus::focused), Some(inside.id()), "host = {:?}", host.id());
}
```

Observed (before any fix):

```text
previous_settle_cannot_authorize_late_request: left Some(FocusId(196610)) right Some(FocusId(196609))   (late took focus; host expected)
nonexistent_target_preserves_entry: left None right Some(FocusId(65536))
tab_from_pressed_background: left Some(FocusId(131072)) right Some(FocusId(131073))   (host got Tab; inside expected)
```
