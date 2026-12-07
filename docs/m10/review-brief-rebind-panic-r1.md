# Review brief: REBIND-PANIC r1

Engine lane, round 1 of 3. This round hunts for findings; later rounds only verify the fixes.

**Canonical design:** decision **D251** in docs/decisions.tsv and the note
docs/m10/design-2026-12-07-rebind-panic.md. The issue is 635 (`grep -n REBIND-PANIC docs/issues.tsv`).

## Claim

The rule: a bound property holds what its current closure last gave.

- **Rebind.** Rebinding to another closure clears the old closure's value and its panic hold.
- **First-run panic.** If the first run panics (on first bind or after a rebind), the closure writes nothing. The
  earlier setter, or else the default, stays in effect.
- **Later panic.** If a later re-run panics, the property keeps that closure's last successful value.

Evidence:

- The fix was red before: the live node showed width 80 while a cold build gave 25.
- 7 tests pass plain and with GUI_COLD_CHECK=1, including a structural-generator seed.

## Changed lines (review only these)

- `crates/gui/src/value.rs` lines 40–42, 937–941, 1036
- `crates/gui/src/layout/binding.rs` lines 519–524, 536–539
- `crates/gui/src/value/rebind_panic_tests.rs` (new)
- `crates/gui/src/layout/referee/tests.rs` line 569

GUI-SPAN is editing gui (text, layout, interact, access and more) at the same time. Its changes are out of scope.
If its in-progress edits break the build, report that as a blocker and do not count it as a finding.

## Look hardest at

- Equivalence with a cold rebuild across these cases:
  - bind → panic → recover;
  - rebind → panic → rebind back;
  - two rebinds in one turn;
  - a panic during the cold check itself.
- Every bound setter kind that goes through `Mounted::rebind`. Does the clear reach all of them, including
  layout, paint, and a11y bindings?
- Whether the earlier setter's value is still available to fall back to, or was overwritten at mount.
- Re-entry: a getter that rebinds its own mount.
- Disposal while a getter is panicking.

## Rules

- Read-only. Do not edit source.
- PoCs go in `crates/gui/tests/poc_rp_<tag>.rs`, all in one file. Delete the file when done.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-RP-<cx|cl>`.
- Run only filtered tests, plain and with GUI_COLD_CHECK=1.
- An IMPORTANT finding needs a code path and a PoC you actually ran. Without a run PoC, mark it PLAUSIBLE.
- Report: a PASS or FAIL verdict, then each finding with severity, CONFIRMED or PLAUSIBLE, file:line,
  scenario, and the PoC command with its output. Keep it short.
