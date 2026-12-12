# L2F-GATES r2: Claude verify

**Verdict: PASS.** Nothing is NOT FIXED and nothing regressed.

## Runs
- The 17 contract tests pass, plain in 184 s and cold in 180 s.
- The tests for #1084 and #1085 are still red with `--ignored`, as filed.
- `layout_bench 5000` gives 170,007 misses on both schedules.

## Checks
- **The waiver is scoped exactly.**
  - It applies to the 31 seeds only, through `Judge::Waive1084`.
  - On those seeds it covers only nodes below a CSS baseline row. The row itself and the root are not waived.
  - It drops only the layout count and rules (a)/(b).
  - The cold check, the model, the slots, the cross-schedule boxes, G4 and the root check all still run there.
  - `set_boundary_size_only` is still caught, on seed 3000000.
- **Leaving (a) off for CSS under CSS is justified.** The handoff's probe example (`<=30` vs `=30`) is right. Its H
  example (`H(U x U)` vs `H(U x min)`) is merged by rule (b)'s cell, not by (a), so the wording needs fixing (new NIT
  below).
- **No regression.**

## Round 1 findings
| Finding | Status |
|---|---|
| NIT 1, 1084 skip | FIXED |
| NIT 2, (b) proven by an engine variant | FIXED; (c) stays hand-fed, which is fine for a tripwire |
| NIT 3a, root | FIXED |
| NIT 3b, (a) for CSS under CSS | ACCEPTED |
| NIT 3c, typed-first chain | FIXED |
| NIT 4, ADR wording | FIXED |
| NIT 5, KEPT cap | ACCEPTED |
| P1, average vs marginal | ACCEPTED as #1086 |
| P2, reads-height variant | ACCEPTED (L2F-BASELINE removes it) |

## New NIT
The `walk` comment (typed.rs ~690) and ADR-0027 (~541) give the H pair as an example of rule (a)'s merge. Rule (b)
is what merges it.
