# POPFIX r1: Claude review (reviewer subagent, 2026-11-30)

**PASS.** There are no IMPORTANT findings.

## Runs

All of these are green, plain and with `GUI_COLD_CHECK=1`:
- `gui --test k4green_identity`: 3 tests.
- `shadcn --test slice`: 26 tests.
- `primitives --test select_lists`: 77 tests.
- `shadcn --lib select::`: 3 tests.
- `gui --lib layout::referee`: 11 tests and 1 ignored (the known K4GREEN red).

## Hunts (all passed)

1. Untracked moves of the anchor part and of the layer part.
2. An `each` reorder of the anchor (three rows, five orders), and a `show` that hides and shows them.
3. The part as an `each` row inside the layer.
4. An anchor hidden by `display: none`.
5. An item-aligned select is aligned on its first frame, three opens in a row.

## NITs

1. **Class 11.** The generator judges `Over` live against cold, and both sides call the same `bounds_by_ref` and `frame_bounds_by_ref`. No deliberately broken variant of the lookup is shown to be caught.
2. **Layer reuse.** The new `Over` reuse condition in `layout/write.rs` has no test shown to need it.
3. **The ADR wording.** "Each mount issues its own reference" is up to the caller. A `NodeRef` made in an outer setup and attached inside `show` resolves to the replacement. The select's `value_part` relies on this on purpose.
4. **Noise.** `layers.rs` writes "Over alignment target missing" to stderr on every frame where the target is missing, which is now an ordinary case.

## Out of scope

`Deferred::anchor_part(ElementKey)` (popover, through `frame_bounds_by_key`) is still a key lookup. ADR-0037 §3 keeps it until S8, and K8 deletes it.

The repro files are deleted.
