# LIST-OUTPUTS round 2 · Codex verification

I reran the three round-one scenarios using their named regression tests, plus both seeded tests. On macOS, all five passed plain and all five passed with `GUI_COLD_CHECK=1`. Each invocation used `SHADCN_RS_AGENT=LIST-OUTPUTS` and filtered out 2,335 tests.

| Round-one finding | Result | Evidence from the rerun |
|---|---|---|
| IMPORTANT · Free release keeps the reader | FIXED | Row 99 remained at the top, at 1980 px with 80 px of end space. A subsequent 20 px upward wheel consumed 20 px of that space. |
| IMPORTANT · Exact fit followed by shrink keeps the hold | FIXED | At an 80 px reply height the row hold survived exact fit. After shrinking the reply to 40 px, row 6 stayed at the top, at 120 px with 40 px of end space. |
| IMPORTANT · The pass-limit message identifies the cycling effect | FIXED | The actual four-pass diagnostic printed both writer sites in `list_outputs.rs`: the telemetry watcher at `399:19` and the watcher that scrolls at `400:17`. This satisfies the brief's all-writers rule. |
| MINOR · The active row is asserted from the model | FIXED | At steps 13 and 23 the fixture requests row 5. The referee reads the requested index from `model.active` and checks it against row labels in the presented tree. Omission from both the tree and publication would fail that assertion. |

## Ownership and referee independence

The list stores placement support in `State::end_space`. Both release and growth use `EndSpace::at`: exact fit yields `Held(0)`, and strict overflow yields `Natural`. Releasing to Free preserves the held space. On subsequent layouts, `resolve_space` updates it against the presented anchor as the reader or data moves. Feedback attribution belongs to the reactive runtime, which captures writer sites, and the pipeline reports the distinct sites accumulated across passes. [EndSpace](../../crates/gui/src/list/virtual_list/outputs.rs#L69) · [List placement](../../crates/gui/src/list/virtual_list.rs#L1334) · [Pass-limit reporting](../../crates/gui/src/app.rs#L1142)

The tail generator computes its target from the fixture's row pitch, count and reply height. Its expected policy stays on the row through exact fit and shrink, then switches to End at one pixel of overflow. Each step checks presented row positions, the spacer's frame bounds and published outputs. The feedback case checks the diagnostic against the creation sites of the two watchers the fixture installed. The active-row check uses the requested index independently of the engine's pin set. [Referee](../../crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs#L573) · [Tail generator](../../crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs#L890)

The handoff records pre-fix failures for release, exact fit and feedback on seeds 0, 1 and 2 respectively. It also records a mutation in the engine's `EndSpace::at` that returned `Natural` at equality. Seed 1, growing step 2, rejected the engine's End against the model's row 8 when 28 + 72 px exactly filled the viewport. I verified the assertion and reran the seeded test on the repaired engine. The mutation run itself is the engineer's recorded evidence. [Round-two handoff](list-outputs-handoff.md#red-before-the-fixes)

PASS
