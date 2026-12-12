# SCROLL-OVERFLOW-RANGE round 2: Claude verify

Saved by the orchestrator, because the reviewer agent cannot write files.

**Verdict: PASS.** All three round-1 findings are FIXED. Both requested checks hold. There are no new IMPORTANT findings.

The reviewer departed from the brief in two ways:
- Its repro file was `crates/gui/tests/repro_sor_claude.rs`, not `poc_*.rs`. The file has been deleted.
- It built in the task's own dir, `SHADCN_RS_AGENT=SCROLL-OVERFLOW-RANGE`, which was already warm.

## 1. Round-1 findings

### F1: a hidden axis took wheel input. FIXED

**Repro.** A vertical-only scroller with 100 px rows holds a 500 px label. The test sends a 120 px sideways wheel, a diagonal wheel, a render-thread wheel, and then a handle jump.

**Code path.**
- Placement computes the per-axis permission with `Scroll::user_axes` (`layout/place.rs:704`, `layout/frame.rs:637`).
- User input reads `user_range()` (`frame.rs:672`).
- Programmatic scrolls read `program_range()` (`frame.rs:676`).

Results, plain and with `GUI_COLD_CHECK=1`:

| Step | Offset |
|---|---|
| Range | (300, 200) |
| Sideways wheel | (0, 0); round 1 gave (120, 0) |
| Diagonal wheel | (0, 40) |
| Compositor wheel | (0, 60) |
| Jump | (300, 0) |

### F2: in-flow geometry. FIXED

| Shape | r1 | now | Chrome 145 |
|---|---|---|---|
| Block child, relative inset 30/30 | (30, 40) | (20, 30) | (20, 30) |
| Same child, flex scroller | (30, 40) | (20, 30) | (20, 30) |
| Grid with 300×300 tracks | (0, 0) | (120, 220) | (120, 220) |
| Margin collapsing through a grandchild | (0, 0) | (0, 30) | (0, 30) |

- These shapes are now rows 1–4 of `chrome_layout/scroll_inflow.chrome`.
- The round-1 seeded edit check ran 4 shapes × 40 edits, LTR and RTL. The live range equals a fresh build at every step.

### Class 35 (the referee shared the engine rule). FIXED

The model in `tests/common/scrollable_overflow.rs` derives each input independently of the engine:

| Input | Source |
|---|---|
| Position before the inset | A second Taffy tree with relative insets removed |
| End margin | Its own CSS 2 §8.3.1 margin-collapse walk |
| Grid bounds | Taffy's track positions |

`judge_scroll_shapes` asserts that the model equals Chrome on every golden before it judges the engine.

## 2. Checks

### a. Is the permission table from the spec and Chrome? Yes.

- **Spec.** `PERMISSIONS` in `tests/common/scroll_permissions.rs` is a literal table. All 16 rows were checked by hand against CSS Overflow 3 §3.1.
- **Chrome.** The table is checked against the `# permission` rows that `verdict/layout.mjs` writes. The reviewer measured Chrome 145 itself (16 boxes, `scrollTo(50,50)`) and got the golden rows exactly.
- **`user_axes` in tests.** It appears only at `compositor/tests.rs:106`, where it is asserted equal to the table.
- **Broken variant.** The variant that grants permission wherever a range exists is caught on 9 rows.

### b. Is the meta-test real? Yes, for its 15 terms.

- `scroll_inflow_model_matches_chrome_and_judges_seeded_edits` (`taffy_fixtures.rs:770`) drops each `Omit` term in turn and asserts that no term survives.
- It cannot pass vacuously. It asserts the shape count, asserts the full model equals Chrome, and its broken variant must be caught by at least 5 shapes.

## NIT

Some model terms have no `Omit` switch:
- the RTL absolute mapping;
- the cut of unreachable boxes;
- excluding absolute children from the padded in-flow bounds;
- grid's exclusion from per-item bounds.

Goldens still pin them. Adding switches would make the meta-test complete.

## Failure classes probed

| Class | Topic | Result |
|---|---|---|
| 11, 35 | Referee independence | Fixed |
| 26 | Second path to one judgement | Fixed |
| 49 | Permission read from a magnitude | Holds |
| 9 | Edits after mount | Holds |
| 7 | Nesting | Holds |
