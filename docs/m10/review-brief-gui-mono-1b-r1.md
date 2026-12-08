You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates
gui ← primitives ← shadcn). You review the uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, do not change git
state, do not run cargo clean, and do not create extra target dirs. Prefix every cargo with
`SHADCN_RS_AGENT=GUI-MONO-1B-REVIEW-<your tag>`. The machine has 16 GB of RAM: run one build at a time, never build
chatcn, and never run cargo llvm-lines.

Other agents are editing FRAME-SLOT's files (focus.rs, access.rs, layout/*, inspect.rs, layer.rs, paint.rs,
engine/verify.rs, value/rebind_panic_tests.rs and others) and GUI-INTRINSIC's (element.rs, styled.rs, style.rs).
If the build breaks there, wait and retry. Failures in those files do not belong to this round.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step of the state transition or ordering that breaks the invariant.
2. A repro test: the full code, with inputs, the expected result and the actual result.
3. A run of it, with the observed output pasted. You may create ONE file `crates/gui/tests/repro_<your-tag>.rs`
   (an integration test using the public API), run only that target, paste the output, and DELETE the file before
   you finish. If the scenario needs crate-private API, give it as a unit test, name the module it belongs in, and
   mark it "not run: needs private API". It still needs the full code path.

A finding without a run repro is at most PLAUSIBLE. A performance finding needs a measured number from the
mono_cost harness or a counter. Drop any finding whose repro did not reproduce.

SCOPE. GUI-MONO cuts the compile cost of gui generics (closure monomorphization) and must not change runtime
behaviour or hot-path cost. This round is batches 1b and 1c, per D264's 1b/1c parts and D269 in
docs/decisions.tsv, and the handoff docs/m10/handoff-gui-mono.md:
- 1b: bound values (`value::set`, `setting`, `Mount<R,W>`) generic over the value type only, with the closure and
  setter held as one `Rc<Pair<F,W>>`. `Mount::rebind` still matches only the same closure and the same setter.
- 1c: the gate fns in engine/turn.rs.
- Rule: `dyn` at most once per user-code call, never per read.

Batch 1a (commit c9f95722) has already passed review; do not re-review it. A finding is IMPORTANT only if it is a
real bug, a behaviour change, or a real runtime cost or allocation inside this scope. Report real problems outside
the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. The verdict is PASS when there are no IMPORTANT
findings.

USER CODE (AGENTS.md "Threat model for user code"). App code that is wrong in ordinary ways is in scope: it
panics, calls back into the engine, is disposed while running, or answers late. Hostile code is out of scope:
mem::forget on an engine guard, checks inside PartialEq/Debug/Hash, hidden interior mutability. For hostile code,
check only that the engine raises a fault that names the cause.

CLASS. Tag every finding systemic, architectural, long-term or minor. Give a one-line root cause for each
systemic or architectural finding.

Review GUI-MONO-1B, first review. Use `git diff` (and `cat` for new files) on:
- crates/gui/src/value.rs
- crates/gui/src/value/source.rs
- crates/gui/src/engine/turn.rs
- crates/gui/src/reactive/runtime.rs and reactive/mod.rs (only the bind_getter → test-only change; the rest of
  their diff is 1a, already committed, so compare against HEAD)
- crates/gui/tests/mono_erasure.rs (the new tests after claim_9_*)
- crates/gui/tests/bound_setters_seeded.rs (new generator)

Claims:
1. `value::set`, `setting` and `Mount` are generic over the value type only. The closure and setter live in one
   `Rc<Pair<F,W>>`.
2. `Mount::rebind` reuses a cell only for the same closure and setter, so the bindings, setups and unmounts counts
   are identical.
3. The engine/turn.rs gate fns follow D269's hot/cold split. `Here::run` and the `Stored::run`/`call`/`call_once`/
   `run_once` family stay generic and reach the gate through `reach`.
4. `bind_getter` is now test-only.
5. mono_erasure has 7 new bound-setter tests (failure classes 1, 2, 3, plus three for class 6) and 3 new gate
   tests (classes 1, 2, 3/19). bound_setters_seeded.rs runs 64 seeds × 40 steps against a cold layout and a model.
6. Deliberately broken variants were caught:
   - `Mount::eval` clearing `last` before the read turned the class-1 test red;
   - `rebind` reusing for any definition turned the three class-6 tests and generator seed 0, step 11 red;
   - `reached` swallowing a handler panic turned the class-1 gate test red.
7. Pinned as is: a bound closure that writes a signal is allowed plain, and the cold check reports "a cold frame
   wrote live state".
8. mono-stats: size −14.3%, instantiations 2.40M → 2.04M.
9. MONO_COST: read −0.08%, recompute +0.14%, dispatch −0.09%, rebuild +0.18% to +0.47%. Counts are identical.
   Rebuild bytes rose by 40,008 (8 per mount, for the pointer).

Look for:
- Every class in docs/failure-classes.md this change touches; say which you probed. Panic or unwind inside a bound
  closure or setter, re-entry from a setter, disposal mid-rebind, and cold-check and replay determinism are the
  likely ones.
- Rc<Pair> identity. Can two different closures compare equal, which would wrongly reuse a cell? Can the same
  closure compare unequal, which would cause a spurious remount and break the counts? Think of zero-sized closures,
  clones, and closures moved through an Rc.
- Does the 8 bytes per mount scale with the number of bound values in long lists? Is that within the D265 budget,
  where only bytes may move by pointer width?
- Gate fns: is the order of panic propagation, owner restore and turn bookkeeping unchanged?
- Do the tests prove their claims?

You may run:
- `cargo test -p gui --test mono_erasure`
- `cargo test -p gui --test bound_setters_seeded`
- `cargo test -p gui --test dispatch_kinds`
- `cargo test -p gui --lib value::` and `cargo test -p gui --lib engine::`
- each of the above also with GUI_COLD_CHECK=1
- the release mono_cost line: `cargo test -q --release --locked -p gui --test mono_cost -- --ignored --nocapture --test-threads=1`
- your one repro target

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important
finding needs its class, code path, repro code and output. Confirm your repro file is deleted. Be concise.
