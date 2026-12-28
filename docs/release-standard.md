# Release standard (D115)

The user's direction (2026-11-30): bring the toolkit up to the standard first. The user then builds real apps on
it, data from those apps comes back to improve it, and after the first release it improves step by step. **The
mechanisms and principles must be right.** This document defines what "up to standard" means. Every criterion
has a machine check, and each check is a ratchet: once it passes, later changes keep it passing.

`python3 tools/score.py --release` prints criteria R1–R7. The RELEASE task checks R8.

D185 sets the visual reference for R5 and the component checks. Chrome renders the pinned shadcn React
Radix example for each gallery demo, with the Vue fallbacks recorded in `crates/shadcn/verdict/react/demos.tsv`.

## R. Release criteria (the toolkit as a whole)

| # | Criterion | Machine check | Why it is a release criterion |
|---|---|---|---|
| R1 | The legacy path is gone: no call sites of the K8 deletion list | `score.py`: `legacy_total` = 0, then K8 deletes the definitions | One component model for app authors; the bridge's defects (bridge rule) go with it |
| R2 | The critical path is done (SLICE, K6, GATE, PORT-*, K8, FIELD-REC, FIELD-REPLAY, API, RELEASE) | `score.py`: `critical_left` is empty (ledger) | Nothing half-built ships |
| R3 | No assertion was dropped by a port | `score.py`: the `tests` count never goes down between rows | A port that deletes a test makes the count look better while hiding a regression |
| R4 | Cross-component flows work, live and cold | `score.py --flows`: every `crates/shadcn/tests/flow_*.rs` passes plain and with `GUI_COLD_CHECK=1` | App bugs show up where components meet: focus, layers, identity |
| R5 | Visuals at or above the floor | `verdict/run.sh` per demo against `baseline/vega.tsv`; `score.py` compares the full run with `floor.tsv` | Looks are part of the product (shadcn parity) |
| R6 | The three app-visible faults never come back: a remount that loses state, per-row work in a long list, a steady frame that redraws | `score.py --measure`: `setups`, `unmounts` and `bindings` per interaction never rise (REGRESS); a steady frame has 0 bindings | Counts are deterministic, so they gate even on a busy machine; timings do not |
| R7 | No open issue on the critical path | `score.py`: `issues_on_path` = 0 (guard `done` refuses open issues too) | Findings are settled, not forgotten |
| R8 | Build, format, lints, docs, API | the RELEASE task runs `tools/release-check.sh --flows` (with `--measure` at a major version): the workspace build of all targets, format, clippy `-D warnings`, the public API snapshot unchanged or deliberately updated (API task), doctests, the motion referee, the dependency bans, the source scans and the scoreboard; and `cargo doc` with no broken links | Users build on the public API; a change to it is a decision, not a side effect |

Performance timings (bench p95, frame times) are **recorded, not gated** before release (D114). Each row of
`docs/m10/score.tsv` keeps them, so the post-release perf work starts from a measured baseline.

## C. Component standard (each component, checked when its PORT-<family> task closes)

| # | Standard | Check |
|---|---|---|
| C1 | Run-once body, values through bindings, structure through `show`/`each`/`dynamic_view`; no legacy API. Theme/Design reads and every input that can change are read in bindings, never captured at setup (failure class 18); a handle used after unmount is dropped, never panics (class 19) | `score.py --family <f>` = 0; a scheme-switch scenario per family checked cold (the cold check rebuilds run-once bodies, SLICE r2) |
| C2 | Typed layout (`row`/`column`/`stack` + `Lay`); CSS only where an item needs it | review checklist (port lane) |
| C3 | Typed parts: a part can only be built from the scope its parent hands over; required things are required parameters | compile-fail tests (K6 pattern) |
| C4 | Behaviour: keyboard table, controlled and uncontrolled, disabled, focus return | primitives behaviour tests of the family |
| C5 | Accessibility: what a screen reader is told | a11y snapshot tests |
| C6 | Live equals cold rebuild at every scenario step | the family's scenarios with `GUI_COLD_CHECK=1` |
| C7 | User code that fails in ordinary ways (panic part-way, re-entry, disposal mid-flight, late answer) leaves the engine correct | the failure-class tests the family touches (docs/failure-classes.md) |
| C8 | Measured interactions: the family's main interaction prints `<FAMILY>-MEASURE` lines | `crates/shadcn/tests/<family>_measure.rs`, registered in `tools/measures.txt` |
| C9 | Visuals: the family's demos score at or above `baseline/vega.tsv` | `verdict/run.sh <pages>` |
| C10 | Style from Design/Theme only; no `Color` constructor, no `Rc<Cell>` captured by a closure, time and random only through `gui::clock`/`gui::random` | clippy.toml bans + component lints (K4g) |

## E. Engineering invariants (hold at all times; machine-enforced)

- No unsafe code outside `crates/gui-display` (ADR-0029) [`forbid(unsafe_code)` in the workspace lints].
- Library code cannot panic or silently change a value: unwrap, expect, panic, indexing, unchecked arithmetic and
  `as` are denied outside tests [workspace clippy lints, `Cargo.toml`].
- Layering is `shadcn` → `primitives` → `gui`, and dependencies never point back up [crate dependency graph].
- Deterministic: time and randomness only go through the engine [component lints].
- Incremental work equals a cold rebuild [`GUI_COLD_CHECK=1` on scenarios, seeded generators per engine area].

## After the first release: the improvement loop

1. **Field data.** An app built on the toolkit records faults, hangs, slow input and failed checks into a local
   field report (opt-in, typed text redacted, nothing leaves the machine). ADR-0040 defines what the report holds
   and how recording works; `docs/field.md` tells app authors how to turn it on.
2. **Replay.** `GUI_REPLAY` replays a report deterministically and answers "reproduced", or names the first
   frame that diverged. `GUI_REPLAY_TO=min|test|seed|bench` turns it into a minimized regression test, a seed
   for a generator, or a bench case, so the machine catches that class from then on.
3. **Rank by data.** `tools/field.py triage` ranks incident signatures in `docs/field-issues.tsv` by sessions hit
   × severity. The post-release backlog (`docs/m10/goals-backlog.md`: K5, P12, L2F, V5–V8, V12, S9…) is ordered by
   that ranking, then by budget misses in `score.tsv`.
4. **Ratchet.** Each improvement raises a floor: verdict, measure counts, bench baselines. A release never
   lowers one without a recorded decision.

## Revisit conditions

- A criterion that a real app shows to be wrong or missing (a field report class with no criterion behind it)
  gets a new row here, through a new decision.
- If the port lane's light review lets through an app-breaking bug that R4/R6/C-checks did not catch, the
  check that should have caught it is added (a generator edit, a flow, a measure case), not another review round.
