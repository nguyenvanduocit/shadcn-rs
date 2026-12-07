# F1 research: lazy shared init and effects inside a discardable run

The question: in round 9 (/tmp/m10/f1-fix-r9.md), is doom-and-rerun the right model for a Shared piece a fork touches
first, or does a reference system have a simpler rule that removes the whole class of bug?

Answer: the sources point to a simpler rule than the brief. **Drop `Doom::Rerun`, the `due` list, live-making at
rollback and the rerun loops.** What a fork makes is the fork's: a Shared piece's stand-in, and a registered piece
first made in a fork, are both deleted when the fork ends. Live code makes the piece at its own first live touch, as a
run with no check does. The fork's result is kept. `Doom::Dropped` stays (a site that cannot answer inside a fork).

Paths below are relative to `references/`. Compose paths are relative to
`androidx/compose/runtime/runtime/src/commonMain/kotlin/androidx/compose/runtime/`.

## 1. Sources: the problem each hit, the fix, and what still breaks

### Jetpack Compose (snapshots and composition)

**A state object made inside a snapshot.**
- Inside a non-global snapshot it gets two records:
  - one stamped with the snapshot's id;
  - one stamped `PreexistingSnapshotId`, so code outside the snapshot "can access the object with its initial state"
    (`snapshots/Snapshot.kt:317-322`; `SnapshotState.kt:154`; `SnapshotFloatState.kt:129-137`).
- Writes to it before `notifyObjectsInitialized` are not tracked (`Snapshot.kt:245-248, 692-698, :2570`; `TODO(b/143755743)` at
  `Recomposer.kt:1255-1258`).
- On discard, `abandon()` invalidates only the records in the `modified` set (`Snapshot.kt:1056-1077`).
- **What still breaks:** an object made in a discarded snapshot that escapes it (a lazy singleton) keeps the
  discarded snapshot's record, which `readable` then picks (`Snapshot.kt:2362-2379`). No guard or comment covers it.
  This is our Codex 2 (`cached_stand_in`) in Compose.

**Ids.**
- One counter, `nextSnapshotId++`, under a lock (`Snapshot.kt:2213-2214, 845-846`). Ids are never handed back; their
  records are made `INVALID_SNAPSHOT` "so the snapshot id can be forgotten" (`Snapshot.kt:1063-1065`).
- So an identity source is not transactional.

**Globals and singletons.**
- Compose has no rule. Plain objects are outside the transaction; only `StateObject` records are versioned
  (`Snapshot.kt:1446-1450`).
- `currentSnapshot()` falls back to the global snapshot (`Snapshot.kt:1381`).

**Effects.**
- `onRemembered` and `SideEffect` run only once changes are applied (`Composition.kt:1304-1308`). Otherwise
  `onAbandoned` runs, and exactly one of the two is called (`RememberObserver.kt:43-65`; `Effects.kt:263-280,
  508-522`).
- The composition snapshot itself is always applied, even on failure (`Recomposer.kt:1519-1549`). What is discarded is
  the change list (`Composition.kt:1381-1397`).
- **Lesson:** Compose never discards state. It sidesteps our problem, and where it meets it (an escaped object), it
  is unsolved.

### React (concurrent rendering)

**Discarded renders.**
- A render may be thrown away partway through (`ReactFiberWorkLoop.js:1925-1945`).
- The Suspense caveat on react.dev: "React does not preserve any state for renders that got suspended before they
  were able to mount for the first time." **State first made in a discarded render goes with it, and the next attempt
  makes it again.**

**Lazy singletons.**
- They are never rolled back.
- The rule is to initialise at module level or behind a `didInit` flag ("You Might Not Need an Effect", *Initializing
  the application*), or with the `useRef` lazy-init idiom, which is idempotent and local (`useRef` docs).
- Impure inits are caught only by StrictMode's double run in development (`ReactFiberHooks.js:1908-1925,
  2932-2970`). **What still breaks:** mutating globals in render is declared a bug, and nothing more.

**Tearing.**
- `useSyncExternalStore` checks consistency before commit. If the store changed, React discards the render and renders
  again synchronously (`ReactFiberWorkLoop.js:1170-1195`; `ReactFiberHooks.js:1823-1900`).
- **This is the only rerun in the reference systems.** It is for inconsistent reads of state outside the render, not
  for initialising anything.

**`useId`.**
- From tree position when hydrating (`ReactFiberTreeContext.js:10-61`; `ReactFiberHooks.js:3511-3537`).
- From a global counter on the client (`ReactFiberHooks.js:287, 3540`), which leaves gaps after discarded renders:
  ids are unique but not deterministic.

### Vue, Leptos, Dioxus, Xilem, Flutter

**Vue.**
- A pending Suspense branch renders off-DOM. Its effects are buffered (`queueEffectWithSuspense`,
  `vuejs/packages/runtime-core/src/components/Suspense.ts:1106-1119`).
- On restart the branch is unmounted and `discardEffects` runs (`Suspense.ts:370-384, 1095-1103`). Each attempt is an
  epoch (`pendingId`, `Suspense.ts:370, 652`).
- **Lesson:** what the attempt made is deleted with it.

**Leptos.**
- What an owner made is cleaned up with it (`leptos/reactive_graph/src/owner.rs:285-299`).
- Hydration ids count per request, and are explicitly not a global unique id
  (`leptos/hydration_context/src/lib.rs:118-126`; `ssr.rs:52, 124-131`).

**Dioxus.**
- Suspense promotes scopes rather than discarding them (`dioxus/packages/vdom/src/suspense/component.rs:474-522`).
- Its one thread-local lazy singleton has a pure, context-free init (`dioxus/packages/vdom/src/nodes.rs:190-200`):
  the safe shape.

**Xilem.**
- `measure` is speculative and must commit nothing (`xilem/masonry_core/src/core/widget.rs:282-295`).

**Flutter.**
- `computeDryLayout` must not change internal state (`flutter/packages/flutter/lib/src/rendering/box.dart:2045-2062`).
- What cannot answer dry returns a dummy and is flagged (`box.dart:2063-2080, 2204-2240`). `LayoutBuilder` refuses dry
  layout because running its callback could mutate the live tree (`widgets/layout_builder.dart:420-440`).
- While the debug intrinsics check runs, results are not cached, so the check leaves no dependency edges
  (`box.dart:1596-1602`).
- **Lesson:** this is our `Doom::Dropped` and `InFork::Refuse`. Flutter's answer is to refuse or drop, never to rerun.

### STM and databases

**Harris, Marlow, Peyton Jones and Herlihy (PPoPP'05).**
- §2.1, p.2: no irrevocable effect in a transaction, enforced by types (`STM a`, no IO lift).
- §3.5, pp.4-5: an exception aborts the transaction with its write effects discarded, but **its allocation effects
  are kept**. A `TVar` it made stays valid "in the state it had when it was allocated", so nothing dangles.
- §6.2, p.9: a zombie is validated before its exception is trusted.
- Lazy globals: a pure CAF has the same value whichever transaction forces it first. An effectful global needs
  `newTVarIO` under `unsafePerformIO`, outside any transaction. `atomically` inside such a thunk forced in a
  transaction fails ("nested atomically").

**Clojure.**
- `io!` rejects side effects inside `dosync`.
- Agent sends inside a transaction are held until commit and dropped on retry (clojure.org/reference/agents). This is
  an outbox (our F3).

**PostgreSQL.**
- `nextval` is "not reclaimed … if the calling transaction later aborts", "to avoid blocking concurrent transactions"
  (docs, functions-sequence). Ids have gaps.
- A relation created in a transaction is remembered "so that we can delete the file again if the current transaction
  is aborted"; on subtransaction abort this happens at once (`src/backend/catalog/storage.c`).
- Caches filled by the transaction are invalidated on abort, not undone entry by entry
  (`src/backend/utils/cache/inval.c`).

**ARIES (Mohan et al. 1992).**
- Undo is logged before the change (pp.96-97), and compensation log records (CLRs) mean an action is never undone
  twice (p.110).
- Nested top actions (§9, pp.134-135) are structural work, such as extending a file, that survives the enclosing
  transaction's rollback: a dummy CLR skips their undo.
- Their condition: the work must be atomic on its own, and its effects outside the database must be durable first.

**STM.NET (Duffy, 2010).**
- Finalizers race with the transaction's outcome, which matches our destructors in the drain.
- Console output went through an on-commit action. Static checking "only marginally improved matters".

## 2. The pattern across sources

| Case | Every source that meets it does | Nobody does |
|---|---|---|
| (b) state made in a discarded run | Deletes it with the run (React Suspense, Vue unmount, Leptos owner, PostgreSQL storage.c), or keeps only the allocation, never the writes (Harris §3.5) | Make it live, then rerun |
| (a) lazy singleton first touched in a run | A pure init, so whoever forces it gets the same value (GHC CAF, Dioxus `nodes.rs:190`); or init outside any run (React module level, GHC `newTVarIO`) | Roll a singleton back; rerun the run because of it |
| (c) ids | Not transactional, with gaps accepted (PostgreSQL, Compose, React client `useId`) | Give ids back |
| (d) effects | Outbox released at commit (Clojure agents, Vue `discardEffects`, Compose `onRemembered`), or refuse (Flutter dry layout, `io!`) | Run them in the run |
| (e) destructors | Treated as effects (STM.NET; `unsafeIOToSTM` skips handlers on abort) | n/a |
| (f) verdict | Validate before trusting (Harris §6.2); classify (ScalaSTM); **rerun only on inconsistent reads of outside state** (React tearing) | Rerun because something was initialised |

## 3. Checking the round-9 brief against this

### The rules that the research confirms

- **Rule 1** (`begin` is exception-safe): this is plain transaction hygiene.
- **Rule 3** (the verdict is read after the drain; a doomed result is dropped inside the fork): Harris §6.2 validates
  before trusting, and STM.NET's finalizer race is the same hazard as ours. This stays valid for `Dropped`.
- **Rule 4** (a piece first made in a fork is "never made" after it): PostgreSQL's pending delete of a relation
  created in the transaction. Compose has exactly this gap unsolved (`Snapshot.kt:1056-1077` with `:2362-2379`).
  - It must be limited to values that depend on forked state, i.e. whose init read engine state. A value made by a
    constant init is the same in or out of the fork (GHC CAF), and its identity sources must not be reset: the arena's
    generations are a sequence.
  - The round-9 code already does this, using `gui_tls::noting`.
- **Rule 6** (Shared is immutable, and written state is `[Fork]`): Dioxus's pure-init singleton, Compose's "only
  versioned objects are in the transaction", and the process_state lint.
- **Ids are not transactional** (`unique_id`, fork cursors): PostgreSQL, Compose, React.

### The rules that the research does not support

- **Rules 2 and 5**: doom at the start of a stand-in's init, `due` in start order, making `due` live after rollback,
  stopping at the first failure. No reference system reruns a discardable run because it initialised something. The
  one rerun in the literature, React tearing, exists because reads of outside state were inconsistent.
- **A stand-in is not inconsistent.** It is made by the same init from the fork's own state, so it is consistent with
  the fork (snapshot isolation). Live code is consistent with live state.
- **Making the piece live at rollback is a second write path to live state.** It is neither "never made" nor "made
  where live code makes it":
  - it makes the piece earlier than a run with no check would (Opus plausible 2);
  - it needs the `due` order to imitate a run with no check (Codex 4);
  - it needs doom-before-init to survive caught panics (Codex 5);
  - it needs stop-at-first-failure to avoid running an init twice (Codex 6);
  - it needs verdict-after-drain to keep a rerun result out of live (Codex 1).
  Four of the six round-9 bugs are ordering bugs in this path. It also imposes the ADR consequence that "F2 and M17
  forks must be rerunnable from captured input".
- **A nested top action, i.e. making the piece live inside the fork** (ARIES §9; Harris "allocation retained"), is the
  suspend/swap design of rounds 6-8. ARIES requires the action to be atomic on its own; ours ran live code over
  forked state, and that is where the suspension bugs came from. The rounds 6-8 history is the evidence against it.

## 4. Proposal (a simpler rule than the brief)

**What a fork makes is the fork's (PostgreSQL storage.c; React Suspense caveat; Vue `discardEffects`).**

1. **A Shared piece first touched in a fork** gets a stand-in made by its init inside the fork. The stand-in is the
   same one for every touch in that fork and is dropped with the fork (already built).
   - **No doom:** the fork's result stands.
   - **No `due` list:** the piece is made live at its first live touch, exactly as with no check, so ids, keys and
     order equal a run with no check by construction. That resolves Opus plausible 2 and Codex 4 by construction.
2. **A registered piece first made in a fork by an init that read engine state** is "never made" after the fork, and
   made again where it is next touched (rule 4, already built with `noting`). A constant init's value stands.
3. **`Doom` becomes `Kept | Dropped`.** `Dropped` is the Flutter refusal for a site that cannot answer inside a fork.
   - The verdict is read after the drain, and a dropped result is dropped inside the fork (rule 3, built).
   - `in_cold_frame` and `check_cold` have no rerun loop and no `CAPACITY` cap.
   - A build panic is never swallowed (built).
4. **Shared pieces hold no cells** (rule 6, lint built). Making a Shared piece is not observable by a fork beyond its
   value: stand-in and live value are each consistent with their own world (snapshot isolation).
5. **Removed:**
   - `Doom::Rerun`, `Registry::due`, `Touch::touch` and live-making at rollback;
   - the rerun loops in `in_cold_frame` and `Pipeline::check_cold`;
   - "raise once at rollback";
   - the ADR consequence "F2/M17 forks must be rerunnable from captured input".

**Each round-9 finding under the proposal:**

| Item | Under the proposal |
|---|---|
| Codex 1 (late doom) | Gone: no doom is made by a drain, since only `Refuse` dooms and drops dispatch no handler. The regression test stays and passes: the result is kept and not dropped live. Verdict-after-drain stays. |
| Codex 2 (cached stand-in) | Rule 4 (kept). |
| Codex 3 (failed enter) | Rule 1 (kept). |
| Codex 4 (nested order) | Gone by construction: live makes the pieces at first live touch. |
| Codex 5 (caught stand-in panic) | The PoC asserts that the fork's answer equals live's, but its Shared init reads a `[Fork]` cell (`FAIL`), so the stand-in's panic is the fork's own outcome (Harris §3.5: abort semantics, the exception is the result). The proposal answers it as a forbidden declaration: a Shared init must not read forked state. This is caught by the lint (it may hold no cells) and by a debug check that a Shared init reads no registered piece (`noting`, except the arena it allocates in). The PoC becomes a test that such an init is rejected. |
| Codex 6 (nested failure) | Gone: nothing is made at rollback. The PoC's `CHILD` reads `forking()` in its init, which is also a forbidden declaration. |
| Codex 7 (window options) | Rule 6 (built). |

**What still breaks or costs under the proposal, said plainly:**

- **A handle out of a kept fork.** A Shared piece's handle carried out of a kept fork names nothing live, like any
  handle the fork made. Tests asserting `cold == live` for a provider made first in a fork change to assert that it
  names nothing.
- **Identity in the compared content.** If a fork-only path is the first to touch a Shared piece whose identity
  reaches compared content, the check sees a difference. Two things limit this:
  - the cold check rebuilds a frame that live code just built, so every Shared piece it reaches was made live in that
    frame;
  - compared content goes by value (`comparing_content`).
  F2 and F4 forks may reach new pieces; their results are predictions, and handles in them name nothing live.
- **Repeated stand-ins.** A piece first touched in each of many forks before any live touch gets a stand-in each time.
  The work is bounded by the number of pieces per fork.
- **Distinguishing reads from allocation.** For a debug check that a Shared init reads no forked state, the
  `noting` mechanism must tell reading from allocating, since a stand-in that makes a `Signal` touches the runtime.
  The check is therefore narrower: no registered piece other than the reactive arena and the id cursors.
  Alternatively, it is left to the lint and the review.

## 5. The release request (coordinator, the same round)

- ADR-0028 §"F2 turns it on in release" (docs/adr/0028-a-frame-can-fork-in-release.md:135-138) and plan row F2
  (docs/plan-2026-11-21.md:924) put turning forks on in release **after K8**, "so that nothing about to be deleted is
  ported" (`TreeLog`, `cold_copy`). Its gates are:
  - 0 added allocations or undo records per ordinary frame;
  - instructions within B0.
- Pulling F2 into F1 round 9 contradicts the accepted ADR and the plan. It needs a decision.
- **Within F1:**
  - the release dead-code warnings: `EngineKey::shared`, `forks` and `FORK_LINK`;
  - making the release lib tests compile (gate the fork tests that exercise a debug-only mechanism, or ungate the test
    API).
