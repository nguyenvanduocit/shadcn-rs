You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). You are reviewing the uncommitted working tree.

## Read-only rules

STRICTLY READ-ONLY, with one exception for repro tests (below).
- Do not edit any other file, do not change git state, do not run cargo clean, and do not create extra target dirs.
- Prefix every cargo with `SHADCN_RS_AGENT=GUI-MONO-ROWS-REVIEW-<your tag>`.
- The machine has 16 GB of RAM. Run one build at a time, never build chatcn, and never use llvm-lines.
- Other agents are editing SCROLL-SPACE's and LIST-COORDS's files (paint.rs, scene.rs, layout/*, list/*, compositor/*, gui-pbt/tests/keyed_each.rs, gui-pbt/tests/reactive_graph.rs, tools/measures.txt). If the build breaks in those files, wait and retry. Failures in those files are not this round's.
- `component::slice_tests::a_sleeping_layer_woken_after_another_opened_paints_above_it` is known to fail with and without this change. It is filed to SCROLL-SPACE.

## Evidence

No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test: concrete code in full, with inputs, the expected result and the actual result.
3. A run of it, with the observed output pasted. You may create ONE file `crates/gui/tests/repro_<your-tag>.rs` (an integration test on the public API), run only that target, paste the output, and DELETE the file before you finish. If the case needs crate-private API, give it as a unit test with its module and mark it "not run: needs private API". It still needs the full code path.

A finding without a run repro is at most PLAUSIBLE. A performance finding needs a number measured with the mono_cost harness or a counter. Drop any finding whose repro did not reproduce.

## Scope

GUI-MONO cuts the compile cost of gui generics. It must not change runtime behaviour or the hot-path cost.

This round is batch 2b: the keyed `Rows<T,K>` split in crates/gui/src/component/control.rs, governed by D264, D265 and D269 in docs/decisions.tsv and by docs/m10/handoff-gui-mono.md ("Revision D269", 2b, Budget). After the split:
- `Rows<T,K>` keeps only what reads items or keys: records, diff, writes, mount, cold listing, and the referee's own listing.
- A non-generic `Core` does teardown, exits, revival, order and all referee checks.
- There is no dyn per commit or per mounted row (D265 allows one per commit plus one per mounted row, and zero per kept row).

Batches 1a, 1b/1c, 2a and 1d are committed and reviewed; do not re-review them.

Rank a finding IMPORTANT only if it is a real bug, a behaviour change, or a real runtime cost or allocation inside that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT findings.

## User code

Follow AGENTS.md "Threat model for user code".
- In scope: ordinary wrong app code, which panics, calls back in, is disposed while running, or answers late.
- Out of scope: hostile code, such as mem::forget on a guard, checks inside PartialEq/Debug/Hash, or hidden interior mutability. For hostile code, only check that the engine reports a fault naming it.
- A key fn that panics, and duplicate keys, are ordinary.

## Class

Tag every finding systemic, architectural, long-term or minor. Give a one-line root cause for systemic and architectural findings.

## Files

This is the first review of GUI-MONO-ROWS. Use `git diff` (and `cat` for new files) on:
- crates/gui/src/component/control.rs (the split)
- crates/gui/src/engine/turn.rs (only the rename `lent` → `run_lent`)
- crates/gui/tests/mono_cost.rs (new rows_* cases and a write case)
- crates/gui/tests/mono_erasure.rs (6 new class tests, plus the strengthened disposal and re-entry tests)
- crates/gui/tests/rows_seeded.rs (new seeded generator)

## Claims

1. The split keeps behaviour identical: keyed diffing, moves (LIS), exits and presence, revival of a leaving row, and the order of teardown and effects.
2. The 10k-keyed-row harness (same, append 1, move 1, remove 1, reverse) shows instr +0.4% to +1.6% against a before taken on the same tree. `store_calls` equals 1 + rows mounted. Setups, unmounts, bindings, alloc and frame_alloc are identical. `bytes` grows by about 110 in remove and rebuild, with the same allocation count. All other MONO_COST cases are flat.
3. Class tests: 1 (two of them), 2, 3, 8 and 11. rows_seeded is checked against a cold rebuild. All pass plain and cold, as do the existing presence, duplicate-key and gui-pbt keyed_each tests.
4. Deliberately broken variants:
   - "held rows never retried" was caught by class 1, class 2 and the generator;
   - "no item/index write on revival" was caught by the generator only;
   - "leaving row's record dropped" was caught by class 8 and the generator.
5. mono-stats size went from 25.72M to 17.69M (−31.2%), instantiations from 1.79M to 1.33M, and the chatcn debug rlib from 2.35 GB to 1.72 GB.
6. Process note: to retake the "before" numbers and to attribute the slice test, the engineer temporarily wrote HEAD's control.rs code back in place and then restored the split, reporting that the sha1 matches. Check that the working tree has no leftover from that.

## Look for

- Every class in docs/failure-classes.md that this change touches. Say which ones you probed. The likely ones are keyed identity and structure (moves, duplicates, key collision after removal), presence and exit ghosts (revival while leaving, an exit that finishes during a commit), panic in a builder or key fn mid-commit, re-entry from a row's setup, disposal mid-commit, and cold-check and replay determinism.
- Whether moving teardown, exits and order into the non-generic Core changed when anything happens relative to user code: drops, effects, `on_cleanup` order, or exit start.
- Whether `Core` can now see a row whose T or K record is gone, or the reverse. Look for mismatched indexes between the generic records and the Core's arrays.
- Whether the +110 bytes is per commit or per row. Would it grow with list size?
- Do the tests prove their claims? The revival write is caught only by the generator; is a class test missing?

## You may run

- `cargo test -p gui --test mono_erasure`
- `cargo test -p gui --test rows_seeded`
- `cargo test -p gui-pbt --test keyed_each` (read-only use)
- `cargo test -p gui --lib component::` (filtered further if it is slow)
- each of the above with GUI_COLD_CHECK=1
- the release mono_cost line `cargo test -q --release --locked -p gui --test mono_cost -- --ignored --nocapture --test-threads=1`
- your one repro target

## Final answer

Verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding needs its class, code path, repro code and output. Confirm your repro file is deleted. Be concise.
