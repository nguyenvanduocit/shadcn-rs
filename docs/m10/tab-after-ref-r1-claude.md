# TAB-AFTER-REF round 1 · Claude · FAIL

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repro file `crates/gui/tests/repro_claude.rs`.

## IMPORTANT 1: a layer lands in the wrong place under `tab_children_reversed` (classes 4 and 7)

**Setup.** A layer's target is in a different child of a reversed container from the one that declares it.

**Result.** Tab reaches the layer after its declarer, not after the live target.

**Code path.**
- `focus.rs` `tab_order_in` (about lines 1325–1352) places the layer after its resolved target.
- Then `reverse_children` calls `child_holding` (about lines 1390–1405), which maps the layer's stops to a child through `stack.owners`, the declarer.
- D137's "resolve anywhere in the frame" rule opened this gap. Before it, the target was always under the declarer.

**Fix direction.** `child_holding` and `reverse_children` follow the same resolved Tab parent as `tab_order_in`, after cycle-breaking.

**Repro.**
```rust
div().tab_children_reversed(true)
    .child(div().child(div().track_focus(x1)).child(div().track_focus(owner)
        .child(deferred(Positioning::Fill, div().track_focus(panel)).tab_after(Some(name)))))
    .child(div().child(div().track_focus(x2).node_ref(name)))
// Focus x2, press Tab 4 times. Expected: x2, panel, x1, owner.
```

**Output** (plain and cold): `Tab from x2: ["x2", "x1", "owner", "panel", "x2"]`.

## NIT

- `late_carrier_and_replacement_while_the_previous_carrier_leaves` cannot tell the leaving carrier from the new one. A separate check, with a stop between carriers A and B, passed: the panel follows live B. So there is no defect, but that test is weak.
- `layers_alloc` has no case with a closure-based `tab_after`. Nothing was measured.

## Runs

All passed plain and cold:
- `tab_after` 8/8;
- `layers` 12/12;
- `layers_alloc` 1/1;
- `focus_chain` 9/9;
- the acceptance test.

Classes probed: 1, 3/8/19, 4, 10, 11, 13, and the modal floor.
