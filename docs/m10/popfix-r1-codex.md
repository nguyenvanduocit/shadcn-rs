# POPFIX round 1 · Codex

**FAIL.** A stale alignment reference can resolve to the replacement of a removed node.

## IMPORTANT · architectural · classes 3, 7, 8, 9 and 19

A parent can create a reference once, give it to a child inside `show`, and keep an open popup pointing at it. Hiding the child moves the popup to the declarer as specified. Showing the child again lets the original placement request align to the new child. The observed horizontal offsets were 20, 0, 20 px. ADR-0037 §3's mount-identity rule requires 20, 0, 0 until the placement requests the new mount.

`crates/gui/src/access.rs:82` represents the reference as a copyable name. `crates/gui/src/element.rs:1930` attaches that name verbatim. `crates/gui/src/layout/write.rs:387` resolves the request in the current frame, where `crates/gui/src/layout/layers.rs:197` compares only the name. Neither attachment nor lookup distinguishes its first mount from its second. This ownership pattern also occurs in the changed caller. `crates/primitives/src/select.rs:230` allocates the trigger value reference on the select and `crates/shadcn/src/select.rs:345` attaches the select's reference to the value node. The submitted scenario supplies a fresh reference on remount, which rules out this case by construction.

### Reproduction

```rust
use gui::app::Scenario;
use gui::component::{show};
use gui::prelude::*;
use gui::{div, NodeRef, Positioning, Direction, Signal};

fn x(s: &Scenario, name: &str) -> f32 {
    s.last().nodes.iter().find(|n| n.name == Some(name)).unwrap().bounds(gui::inspect::OUTSIDE).x
}

#[test]
fn owner_issued_reference_across_child_mounts() {
    let present = Signal::new(true);
    let anchor = NodeRef::new();
    let part = NodeRef::new();
    let mut s = Scenario::measuring(move || div().padding_left(40.0).child(
        div().named("owner").width(100.0).padding_left(20.0)
            .child(show(move || present.get(), move || div().key(gui::key_of("v")).node_ref(anchor).size(8.0)))
            .child(gui::deferred(Positioning::Over { part, anchor_part: anchor, direction: Direction::Ltr, min_height: 0.0 },
                div().named("popup").width(100.0).node_ref(part)))
    ).into_element(),320,180,1.0).unwrap();
    for (visible, expected) in [(true,20.0),(false,0.0),(true,0.0)] {
        s.act("show value", || present.set(visible));
        s.settle().unwrap();
        assert_eq!(x(&s,"popup") - x(&s,"owner"), expected);
    }
}
```

Observed from `cargo test --locked -p gui --test poc_popfix_codex_mount`:

```text
owner_issued_reference_across_child_mounts --- FAILED
assertion `left == right` failed
  left: 20.0
 right: 0.0
```

## IMPORTANT · systemic · class 18

Changing only the signal that selects the anchor of an open layer leaves the window idle. Both target nodes are mounted, 20 px apart. After the write the window reports no frame due. Forcing a frame moves the popup the full 20 px, demonstrating that resolution and placement work once layout runs.

`crates/gui/src/element.rs:2302` stores the closure. `crates/gui/src/layout/write.rs:382` calls it under `reactive::untracked`. The window checks `component::take_due()` to schedule a redraw after input (`crates/gui/src/app.rs:852`) and at idle (`app.rs:1576`). The placement read supplies no dependency to wake either path. This predates the field-type change, but directly affects the new bound `Over` targets and contradicts ADR-0037 §3's layout-phase binding contract.

With the imports and `x` helper above, the second reproducer is:

```rust
#[test]
fn switching_only_the_alignment_reference_schedules_a_frame() {
    let first = NodeRef::new();
    let second = NodeRef::new();
    let part = NodeRef::new();
    let which = Signal::new(first);
    let mut s = Scenario::measuring(move || div().padding_left(40.0)
        .child(div().width(160.0)
            .child(div().node_ref(first).size(8.0))
            .child(div().padding_left(20.0).child(div().node_ref(second).size(8.0)))
            .child(gui::deferred_at(move || Positioning::Over {
                part, anchor_part: which.get(), direction: Direction::Ltr, min_height: 0.0
            }, div().width(100.0).node_ref(part).named("popup"))))
        .into_element(), 320, 180, 1.0).unwrap();
    s.settle().unwrap();
    let old_x = x(&s, "popup");
    s.read(gui::component::take_due);
    s.act("target only", || which.set(second));
    let due = s.read(gui::component::take_due);
    s.settle().unwrap();
    assert_eq!(x(&s, "popup") - old_x, 20.0);
    assert!(due, "switch moved popup only after forcing a frame");
}
```

Plain and cold output:

```text
switching_only_the_alignment_reference_schedules_a_frame --- FAILED
switch moved popup only after forcing a frame
test result: FAILED. 1 passed; 2 failed
```

## Other checks

- The submitted identity scenario passed in both modes. It covers removal under `show`, a fresh same-key replacement, late requests, and a missing layer part. The independent expected-offset assertion in the first reproducer failed identically in both modes. A cold layout alone therefore cannot establish mount identity (class 11).
- An independent `each` with a nested `dynamic_view` kept its open popup aligned as rows reordered and bound padding moved the target from 12 to 24 px. Replacing that dynamic child dropped alignment back to the declarer, 0 px. Passed plain and cold (classes 7–10 and 18).
- The two primitive geometry tests, the styled selected-text test, and all 26 shadcn slice tests passed in both modes. ADR-0037 §3 explicitly keeps the popup open when a part disappears. ADR-0024's dismiss reasons are consistent with that rule.
- Both `Over` fields require `NodeRef`. The separate `Deferred::anchor_part` and `tab_after` key APIs have an explicit migration decision in ADR-0037 §3. Neither supplies a key compatibility form of `Over`.
- All three seeded identity tests passed plain and cold, including both deliberately broken variants. The temporary reviewer test file was deleted.

## r2 verify

**PASS** under D132. Four targeted tests passed in each mode, plain and `GUI_COLD_CHECK=1`.

- **IMPORTANT 1 — FIXED by contract clarification.** The recreated owner-issued reference repro measured 20, 0, 20 px as the child appeared, left and returned carrying the same name. This matches D132. The permanent `owner_issued_reference_across_child_mounts` regression asserts the same sequence.
- **IMPORTANT 2 — FIXED.** The original anchor-only signal write made a frame due before the next settle. The popup then moved 20 px. The permanent `switching_only_the_alignment_reference_schedules_a_frame` regression checks both observations.
- **D132 edges verified.** With two live carriers, popup geometry and the accessibility label selected the first. During its painted exit, both followed the entering carrier. Each run emitted one duplicate diagnostic. The separate frame-index test also verified that a continuous conflict is reported once across frames and rebuilds.

Both independent repros ran against the locally built round-two GUI library (`libgui-2744576e3e830daf.rlib`). The edge checks ran from the existing round-two integration and unit test binaries. Concurrent `component.rs` changes prevented a fresh Cargo build (`LeavingScope` lacked `Parts`). The temporary test source and its executable were deleted.
