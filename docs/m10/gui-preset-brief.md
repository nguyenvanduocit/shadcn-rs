# GUI-PRESET: one style write that many nodes share (engine lane, D187, 2026-12-03)

**Why.** The style ports read live `Design` values on every row. `score.py --measure` now regresses:
- select options: 4002 → 10002 bindings, and 40002 → 100002;
- table `td`: +1 per cell (docs/sort 406 → 571, docs/filter 1197 → 1692);
- accordion panel: 3 → 4.

No current gui mechanism gets a mounted row to 0 bindings for design-derived style. The architect's decision,
with code citations, is `docs/m10/design-binding-decision.md`. Read it first; it is the spec.

**Goal.**
- `Preset::new(|s| s.padding(move || …))` runs its setters once, on its own `Group` hub tracker.
- `.preset(&p)` on a node is one `Op` (`Kind::Preset`). It costs 0 bindings and 0 trackers per mount: one
  wait on the hub and the current writes applied at resolve.
- A switch runs the preset's setters once (k bindings, whatever the row count). Each mounted user then
  re-resolves once, dirtying only the phases of the fields that changed. 0 renders, 0 remounts.
- Field ownership follows `value.rs:1149-1157`. A frozen (leaving) node keeps its last writes. A cold build
  reads the preset afresh and registers nothing.

## Deliver
1. **Research note** `docs/research-2026-12-03-gui-preset.md`. Read two peers at most, using refx: Compose
   `CompositionLocal` / shared `Modifier` instances, or Flutter `InheritedWidget` dependents. Cover how they
   share one value across many dependents and where that breaks: dependent leaks, stale dependents after
   dispose, and over-invalidation. Add a short ADR (next number) for the new gui contract and link it to D187.
2. **Red failure-class tests first**, in `crates/gui/tests/preset.rs`. Use the list in the decision file,
   classes 1, 2, 3/19, 6, 9, 11/12, 13, 15 and 28. Show each one fails before you write the code.
3. **Seeded generator.** Extend the reactive/style generator with preset ops: random nodes and positions,
   switches, mount/unmount and hide. Judge every step against a cold rebuild, and show that a broken variant
   which skips the wake is caught.
4. **The mechanism**, in `crates/gui/src/value.rs`, `value/source.rs`, `layout/binding.rs` and `styled.rs`.
5. **A `PRESET-MEASURE` harness** in `tools/measures.txt`: 10k rows, then mount, switch and scroll. Bindings
   per mount are 0, and a switch costs k.

The shadcn ports (select, table, accordion) are **not** in this task. The style tasks that hold those files
do them once this lands.

**Lane: engine, cap 3.** Claims:
- `crates/gui/src/value.rs`, `crates/gui/src/value`, `crates/gui/src/layout/binding.rs`, `crates/gui/src/styled.rs`;
- `crates/gui/tests/preset.rs`;
- `tools/measures.txt` is claimed by APP-DOCS. You may add your one harness line there in a small Edit hunk.
- this brief and the research note.

GUI-MOTION-END is editing other gui files at the same time. If you need a file outside your claim, ask the
orchestrator. Keep the tree compiling. Test narrowly (D106), plain and with `GUI_COLD_CHECK=1`. Don't commit.

## Round 1 engineering results

The debug and release 10,000-row virtual-list runs produced the same counts.
The fixed-row control measures the existing list machinery.

| Step | Mounted rows | Fixed-row bindings | Preset-row total bindings | Preset contribution | Setups | Unmounts |
|---|---:|---:|---:|---:|---:|---:|
| Mount | 61 | 192 | 192 | 0 | 1 | 0 |
| Switch two getters | 61 | 0 | 2 | 2 | 0 | 0 |
| Scroll to 75% | 25 | 78 | 78 | 0 | 0 | 61 |

The harness checks the tracker delta against the control at each step. Waiters
equal the number of mounted rows and fall to zero when the scenario drops.
Creating a preset separately for each of 16 rows counts 16 evaluations.

The initial test build failed on the missing Preset type and setter. That was
a compile-time red. Individual behavioural failures for every class were not
demonstrated before implementation. With registration deliberately removed,
seed 187 failed the independent cold comparison on frame 4: the row was
24×12 live and 24×29 cold. Restoring registration passed. The generator
checks switches, keyed window edits and visibility at every step.

Seven preset tests passed plain and with GUI_COLD_CHECK=1. The value unit
filter passed 13, the source integration target passed 15, and the restyle
target passed its 14 ordinary tests. The source suite caught a caller-location
regression during implementation and passed after track_caller was restored.
Targeted Clippy and the release gui build passed.

Changed files: crates/gui/src/value.rs, value/source.rs, styled.rs,
layout/binding.rs and lib.rs under crates/gui/src; crates/gui/tests/preset.rs;
tools/measures.txt; docs/research-2026-12-03-gui-preset.md;
docs/adr/0043-shared-style-presets.md; docs/adr/README.md; this brief.
Uncommitted engineering handoff for Codex and Claude review.

### Shared initializer blocker

The shared-default regression test aborted at engine.rs:3518 on the previous
constructor. Construction now captures the allocation owner and the definitions.
Mounted resolution performs the first tracked evaluation. For two getters the
test records zero bindings at construction, two on first use, zero for fifteen
additional mounts, and two on a switch. All eight preset tests pass plain and
with GUI_COLD_CHECK=1. The 10k-row harness measures first use separately, then
records the same 0/2/0 additional bindings for mount, switch, and scroll.
The full docs motion walk reached its final assertion after 256 seconds.
It reported missing interaction text on accordion, collapsible, hover-card,
navigation-menu, and tabs. The shared initializer abort was resolved.

## Round 2 engineering results

The four reviewer failures reproduced before their fixes in ordinary and cold
runs. The grouped corners produced Rounded, the nested row fell from 28 to 0
after disposal, the raw opacity write yielded 1 instead of 0.25, and the
external row stayed at 14 after its provider revived. The cold referee caught
the revival on frame 5. The focus-helper probe also read the default opacity
and background. A separate unchanged-value probe observed two row replays
where only the initial one was expected.

Whole shapes own the curve field. The representation of a preset keeps its
typed fixed writes for the element's base. The builder exposes typed setters
and rejects raw style mutation in a compile-fail test. Included presets
publish through their own hub, with one subscription from the enclosing preset.
A held provider queues one wake for release. The provider compares captured
setter values once per evaluation and retains the version on equality.

Fourteen scenario and ownership tests passed plain and cold. Generated edits
cover display:none, grouped and inline corners, and frozen-provider revival
followed by further switches. The applied nested and direct users together
evaluate one shared getter once. The debug and release 10k harnesses measured
zero additional bindings on mount, two on switch, and zero on scroll. Both
kept all 61 mounted rows through the switch, with zero setups or unmounts.
The builder compile-fail example passed plain and cold, along with the 13
value unit tests in the ordinary run. Targeted Clippy and the shadcn library
check passed.

The orchestrator assigned the full `score.py --measure` run to STY-LYRA for
all concurrent tasks. The GUI-PRESET duplicate stopped before producing a
score. D190 accepts the first-use cost of three bindings for the slice options.

Round 2 changed `crates/gui/src/{styled.rs,value.rs,value/source.rs}`,
`crates/gui/tests/preset.rs`, the setter trait import in
`crates/shadcn/src/design/handle.rs`, `docs/failure-classes.md`,
`docs/adr/0043-shared-style-presets.md`, and this brief.
