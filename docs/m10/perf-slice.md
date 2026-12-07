# SLICE: performance and DX answers (D1–D3)

Owner: performance-dx-lead (budget; api-dx jointly with the architect). Answers questions D1–D3 of
[slice-plan.md](slice-plan.md) §8. Sources: ADR-0026 ("Inputs", "Migration", "Acceptance scenarios"), plan K6 row,
[baseline B0](../baseline-2026-11-24.md), `crates/shadcn/bench.sh`, `crates/shadcn/examples/docs/bench.rs`.

## What the current bench does and does not measure

`docs --bench` gates **steady frames**: frames drawn at rest after the script (`bench.rs:508-523`, `steady_round`
calls `settle` only). A tab change, a select open and an option-list rebuild never appear in those numbers. So the B0
rows (`tabs` 48 464 instr / 3 alloc / 111 B; `select` 167 125 / 51 / 2 820 B; `command` 57 625 / 6 / 592 B;
`combobox` 42 695 / 1 / 96 B; `tags-input` 63 128 / 7 / 2 496 B) stay the gate for rest frames, but they cannot be
the budget for an interaction. "A tab change allocates no more than B0's steady frame" (slice-plan §6) compares
two different workloads and is withdrawn. The interaction budgets below use a like-for-like "before" on the legacy
path instead.

## D1. API shape: go straight to the closure form

Decision: the slice writes shadcn `tabs` and `select` in the closure-slot form K6 will type, once:
`tabs(bind, |cx| …)`, `select(bind, |cx| …)`. No interim builder.

- Required inputs are positional: the `Bind<T>` (controlled, uncontrolled or callback form, fixed at the call) and
  the content closure. Anything that may change is `impl IntoValue<T, M>` (`disabled`, `required`, `orientation`,
  an option's label). Fixed-for-life options are plain values, chained on the returned root (`.keep_mounted(true)`,
  default `false`, as reka).
- Parts are reached only through the `cx` the parent hands over (`cx.list(|l| l.trigger(…))`, `cx.item(value, …)`).
  A trigger outside a list, or an option outside a select, does not compile. This is K6's contract arriving early
  on two families; K6 then adds the compile-fail tests, the required-parameter sweep and the `trait Parts` thin
  generic shell, and rolls the pattern out.
- Closures given as slots are boxed once at the shell (`Rc<dyn Fn>`) and handed to a non-generic core, so the two
  families do not monomorphise the core per call site.

Why: a builder written now is rewritten at K6 together with every demo and test that calls it (`D/pages/tabs.rs`,
`D/pages/select.rs`, the docs wrapper `D/docs/component.rs:237-245`, `S/tabs.rs` and `S/select.rs` tests,
`PT/structure.rs`, `PT/select_lists.rs`). The builder also keeps the misuse K6 exists to remove: a part placed
outside its parent fails at mount, not at compile time. The plan already says K6 is done on the slice first.

Cost watched (early read, not a gate): the release docs binary is nearly deterministic (0.02 % spread, B0 §4-5),
so the slice reports its size delta (`ls -l`, `size -m` of `target/release/examples/docs`) against the pre-slice
tree built the same way. Build CPU time is too noisy (10–20 %) to read at two families. If the shadcn part of the
delta, divided by 2 and multiplied by 85 pages, would exceed K6's 5 % binary limit, the shell is revised before S8.

Revisit if: the architect's A1–A6 answers need a part API the closure form cannot type, or the size read above
trips.

## D2. Budgets

All runs: release unless stated, Apple M4 (B0 machine), light scheme, 1-minute load below 10. Allocation and
binding counts are deterministic and are the hard gates. Instruction counts carry B0's noise rule
(|after − before| > 8 % of before + 3 000 is a change).

**"Before" is measured first.** In step 1 (tests red), the engineer measures each interaction below on the legacy
path with the same harness (`Scenario::measuring`, the counting allocator as in `PT/laid_out_alloc.rs`,
`gui::testing::both_passes`), and records the numbers in this file's table, with commit and command. "Not more
than before" means against those rows.

| Interaction | Hard gates (deterministic) | Instructions / time |
| --- | --- | --- |
| Tab change, kept panels | 0 mounts, 0 unmounts. Bindings per D3. UI-thread allocations of the frame equal at 5 and 500 tabs, and not more than before | Not more than before; report median of 100 changes |
| Tab change, panels not kept | 1 panel mount, 1 panel cleanup, nothing else mounts. Allocations equal at 5 and 500 tabs (the panel's own mount excluded by using the same panel body), and not more than before | Not more than before |
| Select open, then close | 0 option mounts or unmounts (same instances). One layer entry, one focus scope. Bindings, layout visits and allocations of the open frame and of the close frame equal at 10 and 1 000 options (paint may grow only with options inside the viewport). Not more than before | Not more than before |
| `known` rebuild | Exactly 1 rebuild in a layout pass where membership or order changed, 0 in any other pass (tab change, hover, open, close, value change). A rebuild allocates nothing once the buffer has reached its size (growth only). Mounting N options: rebuilds per commit = 1 at 1 000 and 10 000 | One rebuild over 10 000 options ≤ 1 ms (an eighth of a 120 Hz frame) |
| Value change (tab or option chosen) | M11 goal: no map cloned, no `HashMap` made, no path hashed: checked as allocations flat in N above | — |

Page-level gates (existing, unchanged):
- **Docs bench: the full 85 pages, not the subset.** The docs wrapper puts every demo in run-once tabs, so every
  page's rest frame can move. `crates/shadcn/bench.sh` against `bench.baseline.json`: 0 SLOWER. Where a page gets
  cheaper (expected on `select`, whose rest frame allocates 51 times today), the slice lowers its row in the same
  change so the gain is locked.
- **Stress:** CI form (`--run --cold --cycles=0 --monkey=0`) and the same without `--cold`: no scene goes PASS to
  FAIL (`toasts` is red at B0). `list` and `list1m` steady alloc and costliest action within B0 §3.
- **Virtual page scroll:** acceptance 5 of slice-plan §4 is the gate (equal counts at 10 000 and 10 000 000 rows,
  0 unchanged siblings visited).

Where the gates live: interaction gates in `crates/shadcn/tests/slice.rs` (allocations, bindings, mounts, flat-in-N)
and `crates/primitives/tests/laid_out_alloc.rs` (ported, plus select open/close and value change). Instruction
before/after per interaction is reported, not yet gated in CI; if a second slice round shows drift there, the
perf-DX lead adds an interaction mode to `docs --bench`.

Why not tighter: run-once should land well under the legacy numbers, but no user-visible goal needs a specific
fraction yet. The after numbers become the rows S8 families are compared against.

### Before (filled in step 1)

| Interaction | Allocations | Bytes | Bindings | Instructions (median) | Commit, command |
| --- | --- | --- | --- | --- | --- |
| Tab change, kept, 5 / 500 tabs | | | | | |
| Tab change, not kept, 5 / 500 tabs | | | | | |
| Select open, 10 / 1 000 options | | | | | |
| Select close, 10 / 1 000 options | | | | | |
| Option list rebuild, 1 000 / 10 000 | | | | | |

## D3. Acceptance 1 pins the set of nodes, and a bound per node

Not an exact global count. The test asserts:
1. **Which nodes ran bindings:** exactly {trigger a, trigger b, panel a, panel b}, plus the indicator if the look
   has one. Exact, because "only those nodes ran" is the guarantee; a look edit does not change it.
2. **No binding ran twice** in the frame.
3. **A bound per touched node:** at most 8 binding runs per touched node (a trigger's look binds about 4 colour
   properties plus `aria_selected` and its member value; a panel binds `invisible` and `inert`).
4. **Flat in N:** the total equals between 3 and 30 tabs, and between a change to the neighbour and to the last tab.

Until K4f lands per-node binding-run events, (1) and (2) are read from the probes and the a11y delta (which nodes
changed), and the test asserts (3) as `report.bindings <= 8 * touched` plus (4) on `FrameReport::bindings`. When
K4f lands, (1) and (2) switch to its events. Why: an exact pin breaks on every style edit and teaches people to
re-record it; a loose total alone hides a binding run twice or a sibling that ran. The node set plus flatness keeps
the guarantee and survives look changes. Revisit the 8 if a reviewed look needs more bound properties on one node.
