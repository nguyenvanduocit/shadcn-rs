You are an independent code reviewer. The repo is /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library with
crates gui ← primitives ← shadcn. You are reviewing the uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below).
- Do not edit any other file, change git state, run cargo clean or create extra target dirs.
- Prefix every cargo with `SHADCN_RS_AGENT=GUI-MONO-REVIEW-<your tag>`.
- The machine has 16 GB of RAM. Run one build at a time, and never build chatcn or run cargo llvm-lines.
- Other agents are editing focus.rs, access.rs, layout/ (mod.rs, changes.rs, place.rs, write.rs), element.rs,
  styled.rs, style.rs and FRAME-SLOT's files right now. If the build breaks there, wait and retry. Failures in
  those files are not this round's.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test: concrete test code in full, with its inputs, the expected result and the actual result.
3. A run of that repro test, with the observed output pasted. To run it, you may create ONE file
   `crates/gui/tests/repro_<your-tag>.rs` (an integration test on the public API), run only that target, paste
   the output, and DELETE the file before you finish. If the scenario needs crate-private API, give it as a unit
   test with the module it belongs in, and mark it "not run: needs private API". It still needs the full code
   path.

A finding without a repro run is at most PLAUSIBLE. Performance findings need a measured number (instructions
from the mono_cost harness, or a counter), not an estimate. Drop any finding whose repro did not reproduce.

SCOPE. GUI-MONO cuts the compile cost of gui generics: closure monomorphization through the engine-local access
chain. It must not change runtime behaviour or hot-path cost. Batch 1a-prime, per decision D269 in
docs/decisions.tsv and the "Revision D269" section of docs/m10/handoff-gui-mono.md:
- The access chain stays generic and inlinable.
- Cold and debug-only steps (faults, first touch, the debug resolve, gui-tls slot lookup) moved out of line.
- Closures handed into the chain from closure-generic fns moved into non-generic or per-T helpers.
- Closure-wrapped scopes became guard values (Allocating::enter, BindGetting, UserCode::enter, in_body).

Rank a finding IMPORTANT only if it is a real bug, a behaviour change, or a real runtime cost or allocation
problem inside that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues
are NIT. The verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it
panics, calls back into the engine, is disposed while running, or answers late. App code built to defeat the
engine is not: mem::forget on an engine guard, checks inside PartialEq/Debug/Hash, hidden interior mutability.
For those, check only that the engine reports a fault naming the cause.

CLASS. Tag every finding systemic, architectural, long-term or minor. Give a one-line root cause for each
systemic or architectural finding.

Review GUI-MONO, first review. Files:
- crates/gui/src/engine.rs
- crates/gui/src/reactive/runtime.rs
- crates/gui/src/reactive/mod.rs
- crates/gui/src/component.rs
- crates/gui-tls/src/lib.rs
- crates/gui/tests/mono_erasure.rs (new)
- crates/gui/tests/mono_cost.rs (new)
- crates/gui-pbt/tests/reactive_graph.rs (generator extended)

Use `git diff` on these paths to see the change.

Claims:
1. The generic FnOnce access chain was restored; the r1 dyn-based access_dyn, try_access_dyn and unanswered are
   deleted.
2. The unset, capacity and slot-type faults and first_touch are #[cold] #[inline(never)]. The debug-only
   per-type `resolve` does stand-in and registration. gui-tls slot lookup is a non-generic `slot_at`.
3. Closures handed to the chain from closure-generic fns now live in non-generic helpers in runtime.rs or in
   nested fns. The sites are Signal::with, Computed::new/with, Effect::new, register, Scope::run, Render::track,
   run_owned, body, track_render, trigger, rendering, in_phase, making_shared and commit.
4. The guard conversions keep the same unwind behaviour as the closure scopes they replace.
5. 10 tests in mono_erasure.rs pin panic-in-closure, reentry and disposal-mid-flight behaviour. In r1 they caught
   two deliberately broken variants: a busy flag not cleared on unwind, and a thunk that swallows the panic.
6. The reactive_graph generator reads through get, with and nested with, and adds ReadVia and Update ops,
   including re-entrant misuse.
7. MONO_COST instructions against pre-1a: read +0.00%, recompute +0.66%, dispatch +2.88%, rebuild +1.97%. The
   counts are identical. The engineer's own caveat: rebuild's alloc and bytes moved between runs because
   FRAME-SLOT edits landed, so the baseline is not the same tree.
8. Mono size dropped 18.0% and instantiations 16.0%.
9. A behaviour change: when no owner is running, `register` now drops the user's cleanup closure after the
   runtime borrow ends instead of inside it.

Look for:
- Every class in docs/failure-classes.md this change touches; say which ones you probed. The likely ones are
  panic/unwind in user code, reentry, disposal mid-flight, and replay/cold-check determinism.
- Guard values versus closure scopes: is drop order and unwind restoration identical? Does any early return,
  `?` or panic leave a busy flag, owner, phase or allocating state set? Can a guard be held across a user call
  where the closure version wasn't?
- Claim 9: can the cleanup closure's drop now run user code that re-enters the runtime at a point that used to
  be a fault, or the reverse?
- Debug-only `resolve` vs release: could release now skip a registration or check that debug does, changing
  behaviour or cold-check results between profiles?
- Whether the moved helpers changed the order of reads, tracking or notifications. Any order change is a
  determinism risk.
- Hot-path cost: any new allocation, Rc clone or indirect call per read. Measure with
  `SHADCN_RS_AGENT=GUI-MONO-REVIEW-<tag> cargo test -q --release --locked -p gui --test mono_cost -- --ignored --nocapture --test-threads=1`
  if you suspect one.
- Do the tests prove their claims? Would each still pass with the change removed?

You may run:
- `cargo test -p gui --test mono_erasure`
- `cargo test -p gui --lib engine::` and `cargo test -p gui --lib reactive::` (plain and with GUI_COLD_CHECK=1)
- `cargo test -p gui-pbt --test reactive_graph`
- the mono_cost line above
- your one repro target

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each
important finding needs its class, code path, repro code and output. Confirm your repro file is deleted. Be
concise.
