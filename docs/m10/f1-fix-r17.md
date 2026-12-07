# F1 — fix round 17. Reviews r17:
- Verify: Opus I1 (r16) FIXED in all 3 scenarios, with a NIT on the S2 runaway text. Codex r16: 1a/1b RESOLVED for the exact types; variants through Rc<dyn Any> and Rc<dyn Fn()> still take a live root (= hunt Codex 2 / Opus I2); finding 2 CHANGED (Root::new refuses no owner).
- Hunt: Codex FAIL 5 (/tmp/m10/f1-codex-r17.md; full repro target: paseo get_agent_activity b422479a-c819-43c7-b391-fe263654b05e limit 1). Opus FAIL 3 (/tmp/m10/f1-opus-r17.md; full code in /private/tmp/claude-502/-Users-firegroup-projects-shadcn-rs/39db7698-b1de-49e7-ab38-ae5d702e2229/tasks/a132013360fad2b5b.output, last assistant message). Codex 4 = Opus I1; Codex 2 = Opus I2.
FIRST STEP: every repro as a regression test, shown failing. separate_logged_jobs runs in a subprocess (it aborts).

## Why round 16 did not close the class
The registry isolates what lives in registry pieces. Three kinds of state still sit outside it and are reachable through `&` in a check:
1. **Interior state of engine handles.** Root's `poisoned`, `life.id`, `down` and `ended`; FocusRoot's work table and close state; Views' fields. These are plain Cells on the handle object. A check writes them live, and the watch cannot see them (Codex 3, 4; Opus I1). Each type guards itself per method (Views::spawn checks forking(); Root::resolve does not). This is the same class as the statics that process_state already closed, one level down: fields instead of statics.
2. **Sealed values that are not data.** `dyn Any` as a pointee admits any concrete type, RefCell included. `Copied<T: Copy>` admits `&'static Cell<_>`. A read lends the live value (Codex 2; Opus I2, I3).
3. **Lifecycle work issued by an explicit operation inside a check** reaches the live release queue (Codex 3: a speculative Pipeline::close queues a live release that drops the live work table).
Plus two gaps from round 16: drains still box some values whole (Codex 1: a Vec of callbacks under one catch → abort), and a constructor that ignores its owner registration result (Codex 5: Views).

## Decisions
1. **Engine-owned mutable state lives in the registry, never in handle fields.**
   - An engine handle type (Root, FocusRoot/window, Views, ListState, ScrollHandle, Sender/mailbox, Scope, and any other gui type an app can hold) carries only immutable data and a stable id.
   - All its mutable state lives in a registry piece keyed by that id: e.g. `[Fork] ROOTS: ForkSlab<RootState>` with `poisoned`, the instance id, `down` and `ended`. A check's writes then go to the overlay by construction, the switch restores them, and the watch covers them.
   - Remove the per-method `forking()` guards that this replaces, and list each one removed.
   - **Lint** (extend process_state from statics to fields): every `Cell`, `RefCell`, `OnceCell`, `Rc<Cell..>` or atomic field in a gui src type reachable from a public handle fails the test, unless an allowlist names it with a reason. Valid reasons: immutable after construction; per-world-routed; thread-confined plumbing not observable by checks. Stale entries fail.
   - Tests: Codex 4 / Opus I1 (poisoned root resolved in a check, then live remount renders); Opus's poison()-in-check path made reproducible with a render that panics inside the check; V2 compares handle state through the registry.
2. **A sealed value is data; app objects are a separate, declared kind.**
   - Replace `Copied<T: Copy>` with a derive: `#[derive(ForkData)]`, a sealed trait implemented for integers, floats, bool, char, arrays, tuples, Option and engine ids. The derive requires every field to be ForkData, the way bytemuck's Pod derive works. References, Cell, RefCell, Rc and raw pointers are never ForkData. Compile-fail fixtures: `&'static Cell<u32>`, a struct with a Cell field, and a struct with a reference field.
   - Remove `dyn Any` and `Rc<T>` from ForkPointee. App objects stored by the engine (GLOBAL provide/inject `Rc<dyn Any>`, the tooltip closers, the sonner store if it is not data) go into a separate kind, `AppHandle`. Its contract is stated in ADR-0034: the engine forks only its own map structure (which handles exist under which keys). The app object behind a handle is app heap, outside the check's isolation, exactly like an Rc captured by a component closure.
   - **The boundary, stated honestly in ADR-0034 S7 (new subsection "What a check isolates"):**
     - Engine-owned state is isolated: the registry, signals, engine handles (after decision 1), ids and the tree.
     - App-owned heap reachable through closures, captured Rc and AppHandle is not, and cannot be. No engine can snapshot arbitrary app memory.
     - Render and setup must not mutate app heap except through signals. That is the same contract as React's render purity (StrictMode double-invokes render to surface violations) and Compose's (snapshot isolation covers only state objects).
     - Precedents: cite React docs on StrictMode/purity and the Compose snapshot system docs.
     - A violation is an app bug the cold check helps surface (an impure render makes later frames diverge). It is not a hole in engine isolation.
     - Taking a live Root out of app heap in a check therefore really removes it from the live world, and its unmount is consistent.
   - Tests: Opus I3 as a compile-fail fixture; Opus I2 / Codex 2 rewritten against AppHandle, with the documented behaviour asserted, and a doc example of the contract.
3. **Only a live Drop reaches the live release queue during a check.**
   - Inside a check, an explicit lifecycle operation (Pipeline::close, Root::close, Scope::dispose, FocusRoot close, mailbox retire) acts on the check's world only. With decision 1 that means overlay writes.
   - Queueing to the live release queue during a check needs a `LiveDrop` token. Only the engine's drop helper builds it, and the helper is called only from the Drop impls in the S4 table. The obligations lint checks that this token is built in exactly those Drop impls.
   - Test: Codex 3 (speculative close, then live close unmounts the window-owned root), plus a speculative Scope::dispose.
4. **Every drain splits values through Parts.**
   - Make `ForkValue: Parts` (and AppHandle: Parts, one box per handle). ForkMap/ForkSlab overlay drains and fork_drain always split; there is no whole-box path left.
   - Test: Codex 1, in a subprocess, with two faults reported and no abort. Add a lint or test that no drain path calls `Box::new` on an unsplit value.
5. **No obligation-bearing constructor ignores its owner registration.**
   - Views::new and mailbox Sender creation behave like Root::new: register with the scope, else the window, else debug panic (documented).
   - Their registration results are used, not ignored. The obligations lint gains a check that each obligation constructor calls the owner registration and acts on its result.
   - Tests: Codex 5 (ownerless Views under a runaway), and an ownerless Sender.
6. **ADR S2 runaway text** (Opus verify NIT): after a runaway, live values reachable from what was set aside, including engine copies, may stay in memory, and their non-obligation destructors may never run. Only obligations are guaranteed to end.
7. **Oracles.**
   - V2 compares handle state (now in the registry), runs a speculative close followed by a live close, remounts a poisoned root, and covers ownerless constructors, which must panic.
   - Deliberately broken variants that must be caught:
     - a Root field moved back to a Cell;
     - ForkData accepting references;
     - an explicit close queueing live during a check;
     - a drain boxing a value whole.

Files others edit:
- Clip/dispatch (agent ab68d3cec00aadf73, now in review r17): engine/turn.rs, focus.rs (FocusRoot work table, owned_by_window), app.rs Pipeline close, component.rs Holds/contain, list/view.rs owned_by_window. Decisions 1 and 3 touch FocusRoot, Pipeline::close and Root, so coordinate: re-read before each edit and keep edits targeted. Tell me if the reviews of clip r17 change those files under you.
- Scroll (agent aa21c065995515c55): compositor/*, window.rs, edit.rs, scroll.rs input path. ScrollHandle's fields fall under decision 1: coordinate on scroll.rs.

Reference: /tmp/m10/prior-agents.md (F1 section) for history; do not resume old agents.
Checks: fail-without for each decision (revert only your own lines); fmt own lines; clippy -p gui -p primitives -p shadcn --all-targets -D warnings; gui lib plain + GUI_COLD_CHECK=1; fork_owns_only_its_own, fork_doom, obligations, process_state, window_owns_work; primitives; shadcn lib; gui doctests. CARGO_BUILD_JOBS=4, one cargo at a time.
Report as before, including the field-lint allowlist with reasons, the list of removed forking() guards, and the ADR-0034 diffs.
