# API round 3: fix brief (engine lane, cap 3, final round)

The round 2 verify failed both reviews:
- Codex: `docs/m10/api-r2-codex.md`;
- Claude: quoted below.

All four round 1 findings are FIXED. Two new IMPORTANT findings remain, plus NITs. This is the last round under the cap. If it fails, the finding goes to the architect, not to another round.

## 1. Restyling a bare control child panics (Claude, systemic; decided as D169)

**Repro.** A Field whose children are `text("Email")` and `show(|| hint.get(), || text("conditional hint"))` panics with "gui: restyle requires a box root; control `show` produces a range". The orientation is `Responsive` or bound. Before the issue 236 fix it rendered.
- `field.rs:176-189` restyles every child.
- `button_group.rs:167` (join) does the same, and possibly `input_group.rs:530`.
- The round 2 FieldError exemption (`field.rs:140-144`) is a per-wrapper special case.

**Ruling D169** (architect; read the row in `docs/decisions.tsv`):
- `Element::restyle(f)` means CSS `& > *`: `f` applies to every box the element places directly in its parent.
- A bare control (show, each, dynamic_view) applies `f` to each box it produces.
  - The control holds `f` through the same path components already use to pass down a restyle.
  - Each produced box gets `f` when it is built.
  - Nested controls and components pass it on.
  - A box that leaves the range drops it.

**Do:**
- Remove the `expand_control` fault at `component.rs:~2351-2359`, and the "restyle on a range component is a fault" clause. Keep the "placed twice" fault.
- Delete the FieldError exemption.
- Add no new API: no `is_box()` and no skip variant.
- The limitation stays: a position-dependent restyle such as join treats a whole control as one child. Document it on `restyle`; don't patch it per wrapper.

**Cost.** Each row runs `f` once when it is built, and is never revisited. A row gets a binding only if `f` reads a signal. Steady frames do zero work. Prove it with a `<NAME>-MEASURE` case: an each of N rows under a restyling wrapper, then append one row. Setups, unmounts and bindings must grow only for the new row, and allocations must be flat in N. Add the case to `tools/measures.txt`.

**Failure classes.** Write red tests first:
- Claude's Field + `show` repro;
- button_group and input_group with a show or each child;
- an each whose rows are added and removed: a new row gets `f`, a removed row drops it;
- a nested show inside each inside a component;
- a restyle `f` that reads a signal: one binding per produced box, updated in place with no remount;
- run plain and with `GUI_COLD_CHECK=1`. The cold rebuild must agree.

Extend the structure generator with a restyled bare control.

The 236 tests that asserted the fault must change to assert the new semantics. Say which ones in the report.

## 2. Time, DateEntry and DateRange are invariant-bearing literals (Codex)

`tools/api_closed_values.tsv` approves them, so callers bypass the constructor checks. Downstream repros:
- an hour-precision `Time` literal keeps 59:59 (`time_field.rs:95` `at` enforces the precision);
- a `DateEntry` with `hour: Some(99)` serializes as `2026-12-01T99:00` (`date_field.rs:210` checks the range, `iso` at line 321);
- a `DateRange` literal with start after end compiles, although the type documents `start <= end` (`range_calendar.rs:61`).

Under D167's rule (private fields that carry an invariant make a type opaque), make the fields private and give each type checked constructors and readable accessors. Remove all three from the allowlist, and update the release-shape fixture that requires a literal `DateRange`.

Sweep the other closed values for documented ranges or orderings, for example `SystemDate`'s month and day starting at 1 and `SliderValues` being "ordered". Any type whose readers rely on such a rule becomes opaque too. List each decision.

Add a downstream compile-fail doctest that tries literal construction and field assignment on these types.

## NITs (fix)

- **Setter collisions with getters.** `shadcn::theme::Fonts::heading`, and `primitives::calendar::CalendarOptions::first_weekday` and `::strings`, have no same-name setter because a getter holds the name. The fields are `pub` for reading (D165), so remove the redundant getters, add the setters, and port callers (`calendar.rs:203,223`). Sweep for others.
- **`Popper::arrow(self)` takes no value,** while the field is `Option<(f32, f32)>`. Make it a D165 setter.

## Run

- The new failure-class tests, plain and cold.
- The narrow tests of the touched modules.
- The new MEASURE case, and `score.py --measure` with no gated rise.
- Snapshot regeneration plus `tools/check.sh`.
- `score.py --release` R8.
- Verdict on field and button_group.

Add a "Round 3" section to `docs/m10/api-r1-report.md`. Don't commit.

## Claude's finding, quoted

> Restyling arbitrary children now faults on a conditional child. The shadcn wrappers restyle whatever children the app passes, and since the issue 236 fix the engine faults a restyle on a bare control. Path: `crates/shadcn/src/field.rs:63` makes any `IntoElement` child a `Kind::Other`. `field.rs:176-189` restyles every child when the orientation is fixed to `Responsive`, and whenever the orientation is bound, whatever its value. `crates/gui/src/component.rs:~2335` (`expand_control`) then faults "restyle requires a box root". Output, identical plain and with `GUI_COLD_CHECK=1`: Vertical settles normally; Responsive and a bound orientation both PANIC "gui: restyle requires a box root; control `show` produces a range".
