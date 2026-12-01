# LAY-ORACLE round 1: fix the Taffy oracle regressions (engine lane, cap 3)

Decision D161, issue 240. The source is the "K8 sweep triage" table in `docs/m10/k8-r1-report.md`.

Seven seeded GUI/Taffy oracle tests fail on master. The same tests passed in the Nov 30 11:06 binaries, which predate:
- LAY-OVERFLOW (`1b473264`, ADR-0042, D124/D127/D128);
- LAY-DIRTY (`3dae0ce5`, D127/D129).

K8 did not change the layout engine (same tree id `2a2c45ed…`).

First repros:

| Test file | Case | Seed / step |
|---|---|---|
| `block.rs` | — | seed 13, step 15 |
| `flex_columns.rs` | — | 31 / 4 |
| `flex_rows.rs` | absolute | 1 / 10 |
| `flex_rows.rs` | baseline | 1 / 10 |
| `flex_wrap.rs` | — | 9 / 13 |
| `grid_rows.rs` | absolute | 5 / 16 |
| `grid_rows.rs` | baseline | 5 / 16 |

## Do

1. **Reproduce.** Reproduce each case on the current tree.
2. **Bisect.** Find the culprit without checking out old trees, because the shared checkout forbids it:
   - read `git show 1b473264` and `git show 3dae0ce5` and the commits between them;
   - shrink each failing seed to its minimal step;
   - compare our layout output against Taffy's for the shrunk case.

   Then name the commit and the rule that broke.
3. **Find the root cause.**
   - Say which invariant broke: what the oracle expects versus what we produce, field by field.
   - Then decide who is wrong:
     - our engine;
     - the oracle's fixture translation, if ADR-0042 deliberately diverges from Taffy (for example, overflow being no longer a layout answer);
     - Taffy itself, against the CSS spec.

     Cite the spec section: CSS Flexbox 1, CSS Grid 1, CSS2 §10, or CSS Overflow 3.
   - **A deliberate divergence** (ADR-0042 or D124) needs a record in both places: the ADR or `better.tsv`, and the oracle's comparison. Give the exact rule and the spec citation. It must not be a blanket skip.
4. **Fix at the root, with red tests first.** For each of the 7, add a minimal named regression test that fails before the fix.
5. **Extend the layout generator** (seeded) with the step kinds that exposed this. The referee compares every step with a cold rebuild. Show that a broken variant of the fix fails it.
6. **Peer research.** A short note in `docs/research-2026-12-01-lay-oracle.md`. Cover how Taffy, Blink LayoutNG and Servo handle the exact rule, with file:line citations from `references/`. Use `refx peers layout`.

## Claims

You hold:
- `crates/gui/src/layout/engine`;
- `crates/gui/src/layout/referee` and `referee.rs`;
- `crates/gui/tests/{block,flex_columns,flex_rows,flex_wrap,grid_rows}.rs`.

Ask me for anything else. For example, `layout/patch.rs` is SNAPSHOT-READ's until it commits, and `taffy_fixtures.rs` and `tests/common` need a claim first.

## Run

- All five oracle test files, plain and with `GUI_COLD_CHECK=1`.
- `cargo test -p gui --lib layout`.
- `score.py --measure`: layout counts must not rise.
- `tools/check.sh` when the tree is settled.

Write `docs/m10/lay-oracle-r1-report.md`. Don't commit.
