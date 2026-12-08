You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). Review the uncommitted working tree.

## Read-only rules

STRICTLY READ-ONLY, with one exception for repro tests (below).
- Do not edit any other file, change git state, run cargo clean or create extra target dirs.
- Prefix every cargo with `SHADCN_RS_AGENT=GUI-MONO-2A-REVIEW-<your tag>`.
- The machine has 16 GB of RAM. Run one build at a time, never build chatcn, and never use llvm-lines.
- Other agents are editing FRAME-SLOT's, LIST-COORDS's and GUI-INTRINSIC's files (layout/*, list/*, focus.rs, access.rs, element.rs, styled.rs and others). If the build breaks there, wait and retry; failures in their files are not this round's.

## Evidence

No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test: concrete code in full, with its inputs, the expected result and the actual result.
3. A run of it, with the observed output pasted. You may create ONE file `crates/gui/tests/repro_<your-tag>.rs` (an integration test on the public API), run only that target, paste the output, and DELETE the file before you finish. If the case needs crate-private API, give it as a unit test, name the module it belongs in, and mark it "not run: needs private API"; it still needs the full code path.

A finding without a run repro is at most PLAUSIBLE. Performance findings need a measured number from mono_cost or a counter. Drop any finding whose repro did not reproduce.

## Scope

GUI-MONO cuts the compile cost of gui generics and must not change runtime behaviour or hot-path cost. This round is batch 2a: Signal, Computed, Effect::new, watch and run_owned. The governing documents are D264, D265 and D269 in docs/decisions.tsv, and docs/m10/handoff-gui-mono.md, sections "Revision D269" and "Status (2a)".
- A read runs a per-T prologue, takes the batch guard and the lend guard (UserCode::enter()), then calls `f` directly. There is no `dyn` and no closure per `f`.
- Computed::new keeps one Update closure, which calls f() and passes the value to a per-T `store`.
- Rule: `dyn` at most once per user-code call, never per read.

Batches 1a (c9f95722) and 1b/1c (c0b56911) were already reviewed; do not re-review them.

Rank a finding IMPORTANT only if it is a real bug, a behaviour change, or a real runtime cost or allocation problem inside that scope. Report real problems outside it as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT findings.

## User code

This follows AGENTS.md "Threat model for user code".
- In scope: ordinary wrong app code, which panics, calls back into the engine, is disposed while running, or answers late.
- Out of scope: hostile code, such as mem::forget on an engine guard, checks inside PartialEq/Debug/Hash, or hidden interior mutability. For those, check only that the engine raises a fault naming the cause. Note: a getter whose `T::eq` panics is ordinary.

## Class

Tag every finding systemic, architectural, long-term or minor. Give a one-line root cause for each systemic or architectural finding.

## Review GUI-MONO-2A, first review

Use `git diff` on:
- crates/gui/src/reactive/signal.rs
- crates/gui/src/reactive/computed.rs
- crates/gui/src/reactive/effect.rs
- crates/gui/src/reactive/mod.rs
- crates/gui/src/reactive/runtime.rs
- crates/gui/tests/mono_erasure.rs (the new tests after the 1B ones)
- crates/gui-pbt/tests/reactive_graph.rs

## Claims

1. The read path order is unchanged: the per-T prologue, then the batch guard, then the lend guard, then `f` called directly, then the guards drop in the same order the closure scopes did.
2. Computed::new's Update closure calls f() and passes the result to a per-T `store`. Equality, the changed flag and notification order are unchanged.
3. Per-T closures that were passed to runtime::with now live in non-generic helpers in runtime.rs.
4. The 7 new failure-class tests:
   - class 1: a panicking Computed reader, a panicking with_untracked reader, and a getter whose T::eq panics;
   - class 2: every reader is a lend (a check inside it gets Skipped(InUserCode)), a write inside a computed's reader waits for the read, and a self-reading getter gets the misuse fault;
   - class 3: a signal or a computed disposed inside its own reader.
   The ReadVia generator op gains panicking readers.
5. Broken variants were caught: dropping the lend guard before f, dropping the batch guard before f, and `store` keeping an equal value (the generator went red at steps 2 and 3). The new panicking-reader ReadVia cases were NOT shown to catch a broken variant.
6. mono-stats size −10.5% (29.21M → 26.13M); instantiations 2.04M → 1.83M.
7. MONO_COST: read +1.42%, recompute +1.56%, dispatch +0.09%, rebuild +0.23/+0.29%. Counts identical.

## Look for

- Every class in docs/failure-classes.md that this change touches; say which ones you probed. Likely: panic/unwind in a reader or getter (guard drop order, batch flush on unwind, the owner and lend restore), re-entry from readers, disposal mid-read and mid-recompute, glitch/diamond ordering, and cold-check and replay determinism.
- Unwind: if `f` or `T::eq` panics, does every guard restore exactly what the closure scope restored? Is a batch flushed, or not, exactly as before?
- A computed's `store`: are dependency tracking, equality, and the changed/notify decision identical, including when the old value is absent and on the first run?
- Read +1.42% and recompute +1.56% are under the gate. Is there a cheap remaining cause (an extra guard, a non-inlined prologue) that should be fixed now? Report it only with a measurement.
- Do the tests prove their claims (would each still pass with the change removed)?

## You may run

- `cargo test -p gui --test mono_erasure`
- `cargo test -p gui --lib reactive::`
- `cargo test -p gui-pbt --test reactive_graph`
- each of the above with GUI_COLD_CHECK=1
- the release line `cargo test -q --release --locked -p gui --test mono_cost -- --ignored --nocapture --test-threads=1`
- your one repro target

## Final answer

Give verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding needs its class, code path, repro code and output. Confirm your repro file is deleted. Be concise.
