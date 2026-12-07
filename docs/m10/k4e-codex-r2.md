# K4e round-two verification

All eleven original tests passed. Two of four new variants failed. One stale AccessKit ID still resolves to a child of a replacement component. A deferred layer also changes identity when its anchor hides and returns.

| Round-one finding | Status | Original fixture output | Variant output |
|---|---|---|---|
| 1. Parked replacement ID · systemic | CHANGED | `different_component_while_hidden ... ok`, `replacement_at_parked_key ... ok`, `stale_access_action_after_parked_replacement ... ok` | `parked_child_of_replaced_component ... FAILED`. Parent `n1.1 -> n3.1`, child `n2.1 -> n2.1`, stale target `Some(2)`. |
| 2. Replacement after panic · systemic | FIXED | `panic_then_replacement ... ok`. It caught the intended `binding` panic and the replacement received a fresh ID. | The permanent `a_hidden_subtree_keeps_its_ids_through_a_panic ... ok` also passed. |
| 3. Animated replacement without exit · systemic | FIXED | `replace_animated_child ... ok`, `stale_motion_id_returns ... ok` | `replacing_parent_of_animated_child ... ok`. It released the old animated descendant and mounted a fresh one, `n2.1 -> n1.2`. |
| 4. Nested parking · systemic | FIXED | `nested_hidden ... ok`, `remove_hidden_parent ... ok` | `nested_hidden_staggered_reveal ... ok`. Three levels hid inside-out and returned outside-in. The descendant remained held in each intermediate frame, then returned as `Some(n3.1)`. |
| 5. Hidden window and layer roots · systemic | CHANGED | `hidden_root ... ok`, `layer_root_hidden ... ok` | `layer_under_temporarily_hidden_anchor ... FAILED`. The same deferred element returned as `Some(n2.2)`; expected `Some(n2.1)`. |

The eleventh original test, the control `key_moved_to_different_parent ... ok`, confirmed that a move between distinct parents releases the old identity.

## Remaining failures

1. **IMPORTANT · systemic · finding 1 variant NOT FIXED.** A hides an ordinary keyed child. B, a different component at A's key, immediately builds a child of the same kind and key. B's root correctly gets a fresh ID. While building B at `crates/gui/src/layout/patch.rs:1101`, the child's lookup at `crates/gui/src/layout/identity.rs:141–145` compares path and evidence. The instance recorded at `identity.rs:51` belongs to component output roots. Both ordinary children have no such instance. The lookup takes the record without checking its `Holder::Parent` against B's root. This happens before `patch.rs:1110` releases A. `crates/gui/src/access.rs:162` then resolves A's stale child ID to B's frame index 2. The expected target is `None`.
2. **IMPORTANT · systemic · finding 5 variant NOT FIXED.** The test retains one deferred element and changes only its anchor's display from block to none and back. The anchor's early return at `crates/gui/src/layout/patch.rs:542` skips collecting the child layer into the work queue at `patch.rs:990`. The unmatched old layer is released at `crates/gui/src/layout/write.rs:379–380`. The hidden-root parking branch at `patch.rs:82` is never reached for that layer. Its generation advances on reappearance. The ADR's root-declaration rule accounts for a removed declaration. This test keeps the declaration in the element tree throughout; the hidden anchor prevents layout from visiting it.

## Verification scope

The normal command was `CARGO_BUILD_JOBS=4 cargo test -p gui --locked --test repro_k4e2_codex`. The current source build stopped before the tests with E0277 (`mailbox::Boxes: Parts`) and E0308 (`expected u64, found Gather` at `mailbox.rs:553`). As permitted by the brief, I compiled the fixture with `rustc --edition=2024 --test` against cached debug `libgui-2744576e3e830daf.rlib` (Nov 27 06:30 local) and `libaccesskit-3076370b6232a844.rlib`. The serial fixture run reported `13 passed; 2 failed`. The results apply to that binary. File references above were checked against the working tree.

Additional checks used cached unit-test binary `gui-43eb850b2b4f8764` with `GUI_COLD_CHECK=1`. The deliberate wrong-kind adoption test, growing-range exit-ghost test, and slot-limit helper test each printed `ok`. The wrong-kind test exercises a different case from the same-kind descendant in finding 1. No fresh benchmark was run.

The temporary fixture was removed. The original eleven tests are preserved in the round-one report. Append the four variants below to reproduce this run.

<details><summary>Four new variants</summary>

```rust
#[test]
fn parked_child_of_replaced_component() {
    let stage = gui::reactive::Signal::new(0);
    let scope = gui::Scope::new();
    let root = scope.run(|| gui::Root::new(move || {
        let component = if stage.get() < 2 {
            gui::component((), move |_| move || div().named("parent").child(div().key(7).named("x").display(display(stage.get()==0))).into_element())
        } else {
            gui::component((), |_| || div().named("parent").child(div().key(7).named("x")).into_element())
        };
        div().child(component.key(99u64)).into_element()
    }));
    let (mut t, mut m, mut ts) = (LayoutTree::new(), Motion::default(), TextSystem::new());
    let child = frame(&mut t,&mut m,&mut ts,root.resolve()).unwrap();
    let parent = |t: &LayoutTree| t.frame().nodes.iter().find(|n| n.name==Some("parent")).unwrap().id;
    let first_parent=parent(&t);
    stage.set(1);
    assert_eq!(frame(&mut t,&mut m,&mut ts,root.resolve()),None);
    stage.set(2);
    let next_child=frame(&mut t,&mut m,&mut ts,root.resolve()).unwrap();
    println!("parent {first_parent} -> {}, child {child} -> {next_child}, stale target {:?}",parent(&t),gui::access::target(t.frame(),accesskit::NodeId(child.published())));
    assert_ne!(parent(&t),first_parent);
    assert_ne!(next_child,child);
}
#[test]
fn replacing_parent_of_animated_child() {
    let (mut t,mut m,mut ts)=(LayoutTree::new(),Motion::default(),TextSystem::new());
    let el=|animated| {
        if animated {
            div().child(div().key(99).child(div().animation(gui::motion::Animation::pulse()).key(7).named("x"))).into_element()
        } else {
            div().child(text("other").key(99)).into_element()
        }
    };
    let first=frame(&mut t,&mut m,&mut ts,el(true)).unwrap();
    frame(&mut t,&mut m,&mut ts,el(false));
    assert!(!t.holds_id(first));
    let next=frame(&mut t,&mut m,&mut ts,el(true)).unwrap();
    println!("fresh animated descendant {first} -> {next}");
    assert_ne!(first,next);
}
#[test]
fn nested_hidden_staggered_reveal() {
    let (mut t,mut m,mut ts)=(LayoutTree::new(),Motion::default(),TextSystem::new());
    let el=|a,b,c| div().child(div().display(display(a)).child(div().display(display(b)).child(div().display(display(c)).named("x")))).into_element();
    let first=frame(&mut t,&mut m,&mut ts,el(true,true,true)).unwrap();
    for (a,b,c) in [(true,true,false),(true,false,false),(false,false,false),(false,false,false),(true,false,false),(true,true,false)] {
        assert_eq!(frame(&mut t,&mut m,&mut ts,el(a,b,c)),None);
        assert!(t.holds_id(first),"lost {first} at {a}/{b}/{c}");
    }
    let last=frame(&mut t,&mut m,&mut ts,el(true,true,true));
    println!("reappearing descendant {first} -> {last:?}");
    assert_eq!(last,Some(first));
}
#[test]
fn layer_under_temporarily_hidden_anchor() {
    let (mut t,mut m,mut ts)=(LayoutTree::new(),Motion::default(),TextSystem::new());
    let layer=gui::deferred(gui::Positioning::At{x:0.,y:0.},div().named("x")).into_element();
    let el=|shown| div().child(div().display(display(shown)).child(layer.clone())).into_element();
    let first=frame(&mut t,&mut m,&mut ts,el(true)).unwrap();
    assert_eq!(frame(&mut t,&mut m,&mut ts,el(false)),None);
    let last=frame(&mut t,&mut m,&mut ts,el(true));
    println!("same layer declaration under reappearing anchor {first} -> {last:?}");
    assert_eq!(last,Some(first));
}

```

</details>

FAIL

