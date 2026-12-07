# ADR-0026 / ADR-0028 revision, round 2 → 3 (the last review round)

Both reviewers failed round 2: Codex Astra with 13 important findings, Fable with 11. I merged and checked them; the code references hold:
- drawer `Signal<RefCell<…>>`
- the 17 non-Clone `State`s in primitives
- `TextDecorations` compared by address
- `watch` `FnMut`

Most remaining findings cluster on one root cause: **a trial that commits**. Commit forces the trial to be exactly a live frame: cleanups at commit, cancels, the queue order, panics mid-commit, cut answers. Decision A below removes it. Apply every decision as decided text, fix every passage it touches, and keep the ADRs concise.

## A. A fork never commits (ADR-0028, systemic fix)
- **Every fork is discarded.** `Check` runs bodies and bindings only. `Trial` also runs input handlers, effects, watches and timers, and exists to observe ("what would this input do": agent previews, replay checks).
- **Applying a trial's input means replaying the input live.** The trial's observation is compared with the live result. A divergence is reported (debug and devtools) and names the first differing node or signal. Replay is ADR-0023's referee applied to inputs.
- **Removed, rewritten as follows:**
  - commit, pending-dispose-until-commit, delivery at commit, `Trial::commit` and every commit-order rule;
  - cleanups never run in a fork: a scope removed in a fork is just marked, and rollback unmarks it;
  - cancels are posts: dropped on rollback, so a revived scope's job lives;
  - the outbox is always dropped;
  - "same after commit" becomes "replay equals the trial, checked".
- **The fork's queue and timers start as a fork of the live ones** (Fork(log)), not empty: pending live work runs first, as it would live.
- **Clipboard:**
  - Reads inside a fork see the fork's own pending clipboard write (the outbox overlays the resource), so copy-then-paste inside a trial reads the copy.
  - Live cut is confirm-then-act. The answer carries (field `NodeId`, text revision, range). It deletes only if the field still has that revision; otherwise nothing is deleted, and the copy stands.

## B. Hidden state in app closures (systemic)
1. **Trials are per app root, opt-in:** `App::trials()`.
   - Opting in accepts a contract: state read by app closures lives in signals.
   - **Delete `Callback::trial_safe`**: no per-handler declaration. This removes the 257 `on_*` sites from S8's work.
2. **The contract is checked by a double run.** In debug, and in the sampled path, a trial is run twice from the same start, rolled back in between. A differing outcome means hidden state (a `watch`'s `RefCell`, an `FnMut` counter, `Rc<Cell>` captures, mutation through `with`).
   - It is reported, naming the closure's `track_caller` location where known.
   - Trials are then refused for that root until restart.
3. **Lint (lands at K4a):** no `Signal<Cell|RefCell|Rc<…Cell…>|Mutex…>` in gui, primitives or shadcn.
   - M15 fixes the existing ones: `drawer.rs:729`, `:731`, `holder.rs:661`, and toast `swallow`.
   - Captured `Rc<Cell>` in components move into signals in S8 per family. This is part of each family's port, done once.
4. **`Signal::new` requires `T: Clone`, and the bound lands at K4a.**
   - The primitives `State`s and the gui types derive `Clone`. `Collection` and `Holder` get logged structural undo (insert, remove, move), not a clone.
   - `each<T>` requires `T: Clone + PartialEq + 'static`; its `K: Clone + Eq + Hash + Debug`. `dynamic_view`'s `K: Clone + PartialEq + Debug + 'static`.
   - Cost: a clone happens only on the first mutation of a signal inside a fork. A live frame never clones. State this against rule 1, "zero cost when closed".
   - Remove `Signal::opaque`, unless a real non-Clone type remains after the derive pass; then list it.

## C. S8 is written once
Land the final signatures and lints at K4a, before any family port:
- `spawn`, `Port`, `Sender`;
- `clipboard::write(text) -> Port answer`;
- `Callback::call -> Option<R>` (`None` when the owner is disposed; veto callers treat `None` as no veto);
- the `Signal` bound;
- the signal-type lint and the clippy bans.

Say explicitly that F2/F3 change no component code.

## D. ADR-0026 fixes
1. **K4c vocabulary.**
   - The *scroll anchor* (today's) and the *placement origin* are two different things.
   - The origin is a sticky (row key, in-row offset `f64`). It re-bases to the scroll anchor's row when the distance passes 2^16 px or when the origin row is disposed.
   - A re-base visits the window's rows once: O(window), counted, and allowed.
   - A pinned row far away has its own origin and never triggers a re-base.
   - A row taller than 2^16 px is placed by an in-row `f64` offset.
   - Measurements between the origin and the viewport move rows after them by one shared offset, applied to the window range. Say what is visited.
   - Keep the 2^16 arithmetic. Note that 1/64 px stays exact to 2^18.
2. **Frozen subtrees, ordered parent-first.** A control node's structure step runs before the effects and bindings of its descendants in the same flush. A branch about to leave is frozen before any descendant effect runs, so a child effect never sees `sel == None` while its parent is still showing it. The cold definition excludes sources inside frozen subtrees, in both ADRs identically.
3. **Correspondence.** Map (physical parent correspondent, control-range id, key, occurrence index) to the live `NodeId`. This handles adjacent boxless ranges and duplicate keys.
4. **Ids.** Internally `NodeId` = slot 32 + generation 32. The published AccessKit and scroll-ack id = domain 2 bits | slot 30 | generation 24 | sub-index 8 (synthetic text runs). Hash-based run ids go. Collisions are impossible by construction, and a stale generation is dropped.
5. **Handle bindings are per domain.** A cold or fork mount binds `FocusHandle` and `NodeRef` in its own domain and never reports "mounted twice" against the live one.
6. **Settle loops.** A settle that moves focus or opens or closes a layer marks work, and the frame loops back to step 3 under the same cap. Fix the invariants table row 3 to match the at-cap rule.
7. **Revive.** A revived leaving branch reopens its layers and focus scopes. Auto-focus does not re-run.
8. **Migration with `legacy(…)`.**
   - In a cold or fork build, a legacy subtree is built fresh by the old path inside the detached tree, with `NodePath` relative to the legacy node.
   - Context: `use_context` and `theme()` walk the scope chain, a single table on the scope. `Instance.context` moves into the scope at K4a, so a legacy component reads what a run-once ancestor provided.
   - Require `GUI_COLD_CHECK=1` green on the slice, docs page included.
9. **Slice acceptance.** Kept panels (`keep_mounted`) must have zero mounts on switch. The default (not kept) mounts the newly opened panel and disposes the old one: count both, separately.
10. **Boxless `each` layout params.** L1 (ADR-0027) settles the API, and the slice exercises it before the S8 family ports start. Add the same line to the plan.
11. **Nits:**
    - Fix the contexts count. The table and the text must agree.
    - `Port`: a `post` during `deliver` is queued, not re-entered.
    - The plan's K3 text must accept runtime checks where the ADR says so.
    - The plan K4d line covers all control nodes.

## E. ADR-0028 fixes
1. **The style interner is Shared.**
   - Remove the Cache fallback.
   - Reword rule 3: `LinkKey` holds the parent address. Equality is by address, which the Shared policy preserves.
   - A fork may intern. `held()` is diagnostic and excluded from the "no counter moved" proof.
   - Sweeps are deferred while a fork is open.
2. **Sampling.**
   - Drop the 4 ms claim.
   - Rollback drops are deferred to the next idle.
   - Paint and accessibility are chunked at island boundaries.
   - Gate, measured: first-input latency p99 after idle with sampling on ≤ the same with it off + 2 ms. If it fails on a machine class, sampling defaults to off there.
3. **`panic = "abort"`** also disables `GUI_COLD_CHECK`. Say so.
4. **Lint scope.** Statics in primitives and shadcn too (`primitives/src/filter.rs:55`).
5. **The plan:**
   - line ~902: F3 accessibility actions are inputs;
   - line ~901: the cfg site count matches the ADR (count them).

When you finish, report the sections you changed and anything you could not decide. Report back briefly.
