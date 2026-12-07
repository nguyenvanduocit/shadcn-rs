# F1 — converged design after the root-cause committee (2026-11-25)
Inputs: my analysis /tmp/m10/f1-rootcause.md; Opus red-team (reviewer r14); Codex xhigh red-team (paseo 2739ffef-3ffc-4e8a-be7c-eea37fa15755, get_agent_activity limit 1 — READ IT IN FULL, it has file:line for every point). Both agree on the points below.

## Root cause (agreed)
- Fourteen rounds failed for one reason: **switching back to the live world requires running open-ended application code** (drains, destructors, releases, payload drops), **and the engine promises to recover when that code fails**.
- Every policy (Fresh, Fork, log, Shared, stand-in) and every moment (enter, drain, restore, release) must therefore reason about what arbitrary code can do. Another round can always find a new path to the same transition.
- Sealing the generic API alone does not close it: the Check body runs the app's components, and those hold user values (signals Rc<RefCell<T>>, closures, cleanups, Keyed memos).
- Criterion for the design: **the switch between worlds is a structural operation that cannot call application code**, and speculative garbage has an explicit disposal policy. Live obligations never depend on speculative destruction.

Alternatives compared, both red-teams agreeing:
- a separate thread: impossible, because Rc and closures are !Send;
- OS fork(): forbidden by the unsafe rule, unsound with threads, and the GPU device is not inherited;
- a separate engine instance on the same thread: still needs live inputs and copy-on-write, and does not remove the disposal problem;
- Compose MVCC: only worth it with several readers.

Decision: keep the one discard-only Check on the UI thread, and enforce the criterion. Revisit with process isolation if we must survive arbitrary double panics.

## Decisions (new ADR-0034, superseding the affected parts of ADR-0028; ADR-0028 gets a pointer)
S1. **Structural switch.** Restore is moves only. No exit hook may drop, hash, compare, clone or call user values. Speculative values are disposed of INSIDE the fork world before the switch (the body's world, where they are legitimate). A post-switch tripwire (gui_tls watch from the start of restore to the return) asserts that nothing speculative runs after the switch, in every debug Check.
S2. **Fail-stop, not recovery, for teardown faults.**
   - On the first fault in a disposal (a panicking Drop, or a runaway beyond the round bound), the engine stops running user code for that fork. It quarantines (forgets) the rest, including the result, and finishes the switch by moves.
   - It reports the Check as `Faulted { phase, piece, message }`, and poisons sampling for that engine (ADR-0028 already asks for poison).
   - A fault-free run never leaks.
   - Only the body's own panic is "recovered", meaning reported with rollback.
S3. **Payloads normalised at the Check and release boundaries only.** At catch time, move a String, copy a &'static str, and otherwise use a fixed opaque diagnostic and forget the payload. Live dispatch keeps typed payloads (clip's area).
S4. **Live obligations have a live owner.**
   - Mandatory engine transitions (close a list worker and notify it, return height loans, wake waiters, focus-root entries, scope and root release) are triggered by the live lifecycle. They are never triggered by a speculative value's Drop or by a refcount reaching zero through a speculative clone.
   - Split each release into its mandatory transition (exactly-once, idempotent) and optional callback delivery.
   - A test: a fork that clones the last live handle and then faults leaves no obligation pending.
S5. **One release queue.**
   - Engine-private.
   - Jobs are enqueued while draining.
   - The queue borrow is released before each job runs.
   - There is one active drainer; a nested drain returns at once.
   - FIFO of job starts.
   - Explicit `engine::shutdown()` is called by the owner (App, Scenario, Window, Offscreen drop) while services are accessible. Never a TLS destructor.
   - Covers `dropped()` callers: Root::drop, FocusRoot::drop, scope dispose, list views.
S6. **Identity is per world.**
   - Allocation is routed by the active world before any slot is touched.
   - Fork ids come from a fork-only domain.
   - Lookups reject ids from an expired world.
   - Live id sequences are identical with and without sampling: a test runs the same inputs in two engines, one sampling, and compares the id streams.
S7. **Sealed storage.**
   - `ForkKey`: sealed, Copy + Eq + Hash, implemented in gui for the integers, TypeId and canonical engine ids. Keys are copied by deref.
   - Values come in three kinds:
     - Copy (bit-copy by deref, never `.clone()`);
     - an engine-sealed `ForkClone` with first-write-only materialisation and a stated cost;
     - replace-only entries (lookup, replace, tombstone; no owned previous V, no entry_mut, no Default).
   - `entry_mut` checks the overlay first (r14#7).
   - Overlay overwrites inside a fork must not drop displaced values during the caller's borrow; they go to the fork's disposal list.
   - Close the back doors: the macro's custom-policy arm, public `Entry` fields and `EngineKey` constructors become crate-private.
   - primitives and shadcn get a narrow copy-cell / handle-map API.
   - Per-piece fixes:
     - MemoBox / Keyed: keep the layered memo's sharing; add an explicit memo overlay; user K operations happen only in the body.
     - OpenTooltip close callback: callback identity backed by a live owner.
     - WindowFocus: split the frequent hand_on mutation from the published focusable set.
     - List, scroll and columns State: field-specific first-write (share immutable roots, overlay mutable observations, resolve callbacks by identity).
S8. **Initialisers.** A reading init is a debug panic at first touch, distinguishing handle allocation from value reads. Run the workspace tests to inventory any real ones. If there are none, delete NEW_READ, UNSET, made_in_fork and Unset (the biggest simplification).
S9. **Per-element disposal.** The drains of the arena, the tree and the overlays return one box per element. No container of user values is dropped whole, which removes the double-panic abort.
S10. **Closed public boundary.**
   - The production operation is "check this frame", returning a closed report: Ok, Mismatch, Skipped(reason), Cancelled, Faulted.
   - Raw closure entry is crate-private, plus a `#[doc(hidden)] gui::testing` hook for downstream tests.
   - Compile-fail fixtures with positive controls cover raw entry, custom Entry, policy arms, unapproved keys and bypass constructors.
S11. **Delete what S1–S9 make unnecessary**, only after their preconditions hold: lose/plain/drop_payload arbitration, and the stand-in rounds if first touch no longer relies on stand-in teardown order. Report production-path transitions and line counts before and after (excluding tests).

## Verification (two independent oracles; must find what we did not imagine)
V1. Collection model test. A random sequence of operations runs both on a ForkMap/ForkSlab inside a fork and on a plain std model:
- operations: insert, overwrite, remove, get, entry/write, iter as a set, len, is_empty, contains, tombstones, free-slot reuse, escaped handles;
- assert the same observations;
- assert live is untouched after the fork.
V2. Whole-engine differential. Run the same deterministic app inputs in two independently initialised engines: one never checks; the other checks or cancels at generated boundaries. Compare:
- the sampled frame AND the subsequent live turns;
- id streams;
- effect and release traces;
- worker closure and wake counts;
- persistent allocation growth.
Record skipped-sample reasons with a coverage floor, so that skipping every hard sample fails.
V3. Transition generator. Generate short sequences of: first registration, body return, doom, cancel, disposal, re-entrant enqueue, settle, shutdown. Include:
- two faults in one run;
- a successful destructor that schedules work;
- a fault after a partial release;
- runaway disposal.
Assert the exact winning fault and phase. Use subprocess tests for abort and thread exit.
V4. Seeded implementation mutants the suite must detect: a live write instead of an overlay write, a reused generation, a premature world switch, a stale cold cache, a missing notification, a reversed release order. Use cargo-mutants over the fork code if it is available offline; otherwise apply them by hand and record the results.
V5. Vertical slice first, as AGENTS.md requires. Take a real virtual-list Check, interrupt it after its first write, and switch back with no destructor. The next input, the next live id, the worker and a waiting view must behave exactly as in a run that never checked. Then tabs and select, through primitives, shadcn and the demos.
V6. Gates, in optimized builds with the real Check:
- sampling-off overhead;
- first input after idle: p99 ≤ +2 ms (ADR-0028);
- cancel and reclamation, allocations, and retention across repeated samples;
- at: a million-key memo, a million-row list with a small viewport, a large focusable window with repeated writes to one key, and a worker with a waiting height claimant.
Report the touched records against the data size.

## Order
1. Write ADR-0034 (decisions S1–S11, alternatives, revisit conditions) and update the plan.
2. S6 and S5 with S4, plus their tests (identity; release ownership).
3. S1, S2, S3 and S9: the switch, fail-stop, payloads and per-element disposal, plus the tripwire.
4. The V5 vertical slice.
5. S7, S8 and S10: storage, inits and boundary.
6. V1–V4 and V6.
7. S11: deletions with line counts.
Each step: tests fail without it; commands from AGENTS.md.
