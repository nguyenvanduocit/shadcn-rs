# GUI-RESTYLE: brief (orchestrator, 2026-11-30)

## The task

This is engine-lane work, cap 3. It closes issue 208, which came from PORT-form.

**Goal.** A parent's `restyle(Fn(Style) -> Style)` follows the signals it reads on a mounted node, with no remount and no focus loss. That covers:
- a fixed node;
- a bound node;
- a component root.

**Repro.** `flow_form::field_parts_follow_validation_text_and_orientation_in_place` (crates/shadcn/tests/flow_form.rs, a PORT-form file, ignored as blocked on GUI-RESTYLE). The width stays at 67.29px when it should drop below 35px.

**Also issue 209 (from PORT-data).** Carousel auto-height must override the caller's fixed or bound viewport height when it is on, and restore the caller's height when it turns off. This uses the same mechanism: the restyle stops writing, and the child's own write shows through. Read the full text with `guard.py issues GUI-RESTYLE`. Add a red test for "turning the override off restores the caller's value". If PORT-data has a repro for this, ask me for its name.

**Design.** D143 by the architect. Follow `docs/m10/gui-restyle-architect.md` exactly:
- the rule, points 1 to 6;
- red failure-class tests for classes 1, 2, 3/19, 6, 7, 9, 12, 15 and 18;
- the measure: one toggle costs 1 binding, 0 setups and 0 unmounts, and a steady frame costs 0;
- the generator edit in the structure area: `RandomTree` in `testing.rs` and `tests/seeded.rs`, with the old eager restyle as the broken variant.

## Order

1. Write the research note `docs/research-2026-11-30-gui-restyle.md`. The architect's peer section may be enough; cite it and add only what is missing.
2. Write the red tests in `crates/gui/tests/restyle.rs`, and show each one failing.
3. Implement the rule.
4. Extend the generator and show that the broken variant fails it.
5. Add a measure harness line to `tools/measures.txt` if one is needed. PORT-data holds that file, so ask me for the hunk.
6. Mount counts of static-restyle pages (carousel, button_group, sonner) must not rise. Check with `score.py --measure`.

## Claims

- `crates/gui/src/element.rs`
- `crates/gui/src/value.rs`
- `crates/gui/src/component.rs`
- `crates/gui/src/layout/binding.rs`
- `crates/gui/src/testing.rs`
- `crates/gui/tests/seeded.rs`
- `crates/gui/tests/restyle.rs`
- the research note and the report

## Rules

- Edit only with Edit/Write. Run `cargo check` after each edit. Leave the tree compiling.
- Ports are editing many primitives and shadcn files; don't touch them. If a caller needs a change, ask me.
- Run only these tests, plain and cold:
  - `restyle`;
  - `seeded`;
  - `--lib binding component`;
  - the PORT-form flow repro, with `--include-ignored --exact`.
- Write the report to `docs/m10/gui-restyle-r1-report.md`, with the hunks listed. Don't commit.
