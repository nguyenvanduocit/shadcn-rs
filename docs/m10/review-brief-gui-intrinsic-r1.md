# Review brief: GUI-INTRINSIC r1 (engine lane)

The canonical design is D261, `docs/m10/design-2026-12-09-intrinsic.md`, with these parts:
- `Text::width_rounds_up()` ceils the shaped intrinsic width in both measure paths (`measure_pair` and
  `measure_inline`).
- `Div::width_ignores_content()` is a `BoxStyle` field. `Node::asked` answers intrinsic width as an empty box
  before the cache lookup.
- NativeSelect labels and CardHeader use them.

The task covers issues 311, 397, 711, 712 and 716. The brief and the r1 report are in
`docs/m10/handoff-gui-intrinsic.md`. The research note is `docs/research-2026-12-09-intrinsic.md`.

## Scope

The scope is the uncommitted diff of the claimed paths only:
- gui: `crates/gui/src/{element.rs,style.rs,styled.rs}`, `crates/gui/src/layout/{boxstyle.rs,leaf.rs,patch.rs,tests.rs}`, `crates/gui/src/layout/engine/`
- gui tests: `crates/gui/tests/chrome_layout.rs`, `crates/gui/src/list/virtual_list/windowed/tests.rs` (lint-only)
- shadcn: `crates/shadcn/src/{card.rs,native_select.rs}`, `crates/shadcn/examples/docs/pages/{input_otp,message_scroller}.rs`, `crates/shadcn/verdict/better.tsv`
- API snapshots: `docs/api/{gui,shadcn}.txt`, only the lines for `width_rounds_up`, `width_ignores_content` and `Leaf::Text`

Ignore the FRAME-SLOT work in progress, which is under `layout/{frame,changes,write,identity}.rs` and other files.

## Hunt for

1. **Cache correctness.**
   - Can an exact-width and an available-width query collide for a rounded leaf?
   - Does toggling `width_rounds_up` or `width_ignores_content` invalidate every ancestor that cached an intrinsic
     size? This is failure class "missed write".
   - Does the atomic-inline query normalisation change results for unmarked nodes?
2. **The relayout boundary.** A contained width supplied by layout must not create a parent-fixed boundary.
   Check whether a resize of the parent still reaches the child.
3. **Ceil semantics.**
   - Is the ceil done once, not compounded through nested measures?
   - Is it deterministic: no float drift, and the same in a cold rebuild?
4. **Referees.** Does the seeded text referee and the emptied-twin referee catch a broken variant? Show that a
   mutant fails.
5. **Performance.** Do the setups, unmounts or bindings counts rise, and does a steady frame do any extra
   measure? Check with `score.py --measure` for the harnesses that the touched code runs.

## Rules

- Source is read-only. You may write only a PoC test, `crates/gui/tests/poc_gi_<you>.rs` or
  `crates/shadcn/tests/poc_gi_<you>.rs`, and you delete it afterwards.
- An IMPORTANT finding needs a code path and a repro that you ran. A finding without both is PLAUSIBLE.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-GI-<you>`. Run only filtered tests, plain and with
  `GUI_COLD_CHECK=1`. Never run a full suite.
- The verdict is PASS or FAIL. List the findings as IMPORTANT, NIT or PLAUSIBLE, each with file:line.
