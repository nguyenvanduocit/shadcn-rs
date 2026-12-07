# K4a fix, round 2 (cap 3)

Both round-1 reviews FAILED. The sources:
- Codex: /tmp/m10/k4a-codex-r1.md. Full repro code is in paseo b24366cc-ad62-49e5-a8f9-acc0157a0a0a, readable with get_agent_activity limit 1.
- Opus: its report is quoted below. Its repro is inlined in point B.

FIRST STEP: add every failing repro below as a permanent test, and show it failing.

## Root causes and decisions

### A. The referee checks the commit against the commit's own records, not the tree (Codex 1, Opus plausible 2)
Repro (Codex): `div().child(show(|| true, || each(|| vec![1,2], |i| *i, |r| text(..))))`. Row "2" is never shown, and the cold check still passes.
- expand (component.rs:2304) keeps only the first element of a range placed where one element goes.
- The referee reads the inner node's cached range (control.rs:935).
- The cold expand repeats the same truncation, so the referee and the cold expand agree on the wrong answer.

ADR-0026 ("What a cold frame runs", and :427) says to observe the physical child order and the owners removed, not the control node's own key list.

Decision:
1. A range must reach its parent's real children through any number of nested control nodes and branch boundaries: show { each }, a row whose view returns an each, a component root, and a layer.
   - Splice recursively wherever there is a box parent.
   - Where there truly is no box (a component's root, a layer), choose one rule and enforce it the same way in the live path and the cold path. Either wrap the range in an implicit box, or make a multi-element range there a typed error at build time, not only a stderr message.
   - Record the choice in ADR-0026.
2. The referee observes the tree, not the commit's records:
   - the parent's laid-out children, in order, with the root key and ident of each row;
   - the set of live row instances and scopes, so that a row dropped from `rows` but not unmounted fails, and a row with empty output is still counted;
   - for each Kept entry, place.key equal to its key, and ident equal to its root key.
   It must share no code with the diff, order() or the range cache.
3. Deliberately break the commit in each of the following ways. Each break must make the referee fail, and must pass again once the break is reverted:
   - drop a row from `rows` without unmounting it;
   - pair a Kept entry with another row's instance;
   - truncate a nested range;
   - skip an insert;
   - skip a move.

### B. Teardown order depends on the hash seed (Opus 1, systemic; ADR-0026:364 "Teardown has one order")
Instance children are a std HashMap (component.rs:910). `unmount` walks `children.values()` (component.rs:2103), so the order of row cleanups changes from run to run. That breaks deterministic replay.

The existing test sorts its log before comparing, which hides this. Fix the test so it compares the exact order.

Repro: a show { div { each 0..16 with on_unmounted logging the key } }; close the show. Two runs give different orders, neither of them list order.

Decision:
- Children are kept in insertion order (a Vec plus an index, or an ordered map). This applies to the old path too, because it has the same flaw.
- Teardown runs in one documented order: reverse mount order, or list order, as ADR-0026 states.
- The test asserts the exact sequence, across two runs and under GUI_COLD_CHECK=1.

### C. Items that do not equal themselves (Codex 2)
- An unchanged `f32::NAN` item fails the referee on the first mount: `v != item` at control.rs:648.
- `Chosen` declares Eq over a type that is only PartialEq (control.rs:255).

Decision (pick one and record it in ADR-0026):
- either each and dynamic_view require `T: Eq` / `K: Eq` where equality decides a write;
- or the referee and the commit compare with a reflexive notion of equality, for example "the source position or version changed", not `!=`.
Never let a non-reflexive `==` fail a correct mount, or skip a needed write.

### D. A sibling's identity follows its spliced index (Codex 3; Opus OOS, filed against K4e)
Repro: `div[show(open, row), text("tail")]`. Opening the show changes tail's path from Index(0) to Index(1). With `div[each(1,2), A, B]`, inserting a row makes A take B's old path, along with its scroll, motion and a11y id.

ADR-0026's design says each node keeps its static child position. So within K4a:
- a node's path segment is its static position in the parent's element list, not its index after splicing;
- rows are identified by their unique key, as they are today.
Unkeyed siblings must keep their path, scroll and a11y id when a range before them grows or shrinks. If this truly needs K4e's identity work, stop and say so with evidence. Otherwise fix it here.

## Nits, fix if cheap
- ADR-0026 says the index signal is made on first `index()`, but the code always makes it. Make the ADR and the code agree: either update the ADR (the measured cost is about 5%), or make it lazy.
- The type-level invariant `Structure::finish -> Committed` from the ADR table is not built. Build it, or amend the ADR.

## Out of scope this round
- Performance: 10k full-list reorders take 9.5–20 ms, over a 120 Hz frame. The O(n) commit plus resolving every row dominates. This is judged at K4c, which hands the commit only the visible window. Record the measurement and the revisit condition in ADR-0026: a source that reports its own changes (K5).
- The signatures and lints part. The engineering-manager decides whether it becomes its own task.

## Checks
- fmt;
- clippy --workspace --all-targets -D warnings;
- gui lib component:: plain and with GUI_COLD_CHECK=1;
- process_state; kept_closures;
- the new tests, with revert proof;
- the release k4a_timing test, before and after.
