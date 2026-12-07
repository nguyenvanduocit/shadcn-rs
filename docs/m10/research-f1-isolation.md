# Research: why isolation by enumeration keeps reopening, and what closes the class (F1, after r19)

Architect, 2026-11-26. Inputs: ADR-0023, ADR-0028, ADR-0034; /tmp/m10/f1-{codex,opus}-r15..r19.md, f1-fix-r15..r18.md,
handoff-f1.md, f1-rootcause.md, research-f1.md; code at `crates/gui/src/engine/{world_cell,log_key}.rs`,
`engine.rs:3553` (`world()`), `chunk/series.rs:231-246`, `tests/obligations.rs`; references/leptos `reactive_graph`
(owner.rs:582-600, owner/arena.rs:160-180), references/androidx Compose `snapshots/Snapshot.kt`.

## 1. What the 19 rounds actually found

Sorted by the *channel* through which the check reached live state, not by site:

| Channel | Rounds (examples) | How ADR-0034 closed it | Status |
|---|---|---|---|
| C1. User hooks run by the switch (Drop/Hash/Eq/Clone of user values, payloads) | r9-r14 | S1-S3, S7 sealed keys and values, S9 per-element disposal | Closed by construction (type seals, switch is moves). No r15+ finding in this channel. |
| C2. Interior mutability reachable through `&` of live state | r16-1, r17-2/3/4, r18-2/3, r19 codex-2 | seal on `ForkValue`/`ForkData`, `WorldCell`, field lint | Closed for registry values and engine fields; reopened by r19-2 (a *public* `RwLock` lent out by a chart snapshot). |
| C3. A borrow (guard) that spans the switch | r19 codex-1, codex-3 | none | Open. A guard is a capability whose lifetime the mechanism does not bound. |
| C4. Identity of a world | S6, r19 codex-4 | per-thread serial | Open: the serial is unique per thread, not per process. |
| C5. A *live* value's cleanup runs in the check's world | r15-4, r16-2, r17-3/5, r18-1, V2's `Trackers`, r19 opus-I1 | S4: per-type `LiveDrop` token, live-drops table, owner registration | Open, and the only channel that has reopened in every one of the last five rounds. |

C1 converged after its fix moved from sites to a type rule. C2 converged except where state escaped the rule's
domain (a public field). C3 and C4 are new channels, each closed by one local mechanism change. **C5 is the
diverging one**, and it is the subject of this note.

## 2. Why C5 reopens: the routing decision sits on the wrong side

Every C5 finding has one shape: a value **made live** is **dropped while the check runs** (the app's render lets go
of it, or a test moves it into the check), and its `Drop`, or a field's `Drop` further down, performs engine work
(dispose reactive nodes, remove a registry row, close a window) **in the ambient world**, which is the check's. The
check's world is rolled back, so the work vanishes and the live resources leak (r19 I1: six flag signals per
interactive node, `hovered()` true forever).

ADR-0034 routes this per *type*: a drop that ends engine state must build a `LiveDrop` token and hand its job to
`engine::dropped`. Whether a type does so is its author's memory; the lint can only check that the types that *do*
build a token are listed, not that every type that *should* does (`NodeInteraction` is classed `Unique` and needs
no token). Each round adds the next type a reviewer exercises: `Root` (r15), standalone roots (r16), `Pipeline::close`
(r17), `Pipeline::drop` (r18), `Trackers` (V2, r18), `NodeInteraction` (r19). The remaining `Unique` entries
(`Leaving`, `Offscreen`, `Planner`, ...) and every future engine type with a cleanup are the next rounds.

Two deeper causes:

1. **The world is ambient.** Which store a mutation lands in is chosen by a thread-local mode (`cold.is_some()`),
   not by the data. Every C3/C4/C5 finding is a case where the ambient world differs from the world the data
   belongs to. `WorldCell` already carries its world, but uses it only to *refuse*, never to *route*.
2. **Rust ownership events are effects, not state.** A `Drop` runs wherever the last owner lets go, on the shared
   heap, regardless of any store's versioning. No versioned store can roll a destructor back or forward; it can only
   decide *in which world the destructor's engine work runs*. That decision must be made by something every value
   carries, not by something each type remembers.

## 3. What the references and literature show (failure modes, not recipes)

- **Compose snapshots (MVCC `StateRecord`s).** Isolation covers `StateObject` records only. Discard (`abandon()`,
  Snapshot.kt:1056) invalidates the records in `modified`; plain objects are outside the transaction. An object made
  in a discarded snapshot that escapes keeps the discarded record (research-f1 §1, Snapshot.kt:2362-2379), and the
  docs warn repeatedly that an undisposed snapshot "could cause hard to diagnose memory leaks" (:118, :336, :372,
  :875). There are no destructors on the JVM, so Compose never faces C5. Its lifecycle effects
  (`RememberObserver.onForgotten`/`onAbandoned`) are delivered by the *composition that owns them*, after
  apply/discard, never by whoever happened to let go of the object. **Lesson:** cleanup is routed by owner, not by
  the ambient snapshot. MVCC itself does not help with C5 and costs a version walk on every read.
- **React StrictMode / concurrent rendering.** Render may run 0..N times and be discarded in production; StrictMode
  double-invokes in development to *surface* impurity. It promises nothing about an impure render's effects. Escaped
  subscriptions made in render are the canonical leak (react.dev "Keeping Components Pure"). **Lesson:** the industry
  contract is purity plus detection; no toolkit promises equivalence for impure render. Our check is the same class
  of thing (a discarded re-render) and can adopt the same tiered contract, without inheriting its weakness for
  engine-owned values (below).
- **Salsa / Adapton.** Both verify or reuse memoised results against recorded dependency edges; neither isolates a
  speculative execution: queries must be pure, and side effects inside a query are declared unsupported (Salsa's
  "queries must be deterministic", Adapton's "articulation points" assume pure thunks). Salsa's well-known failure
  reports concern *cycles* and *untracked reads* (a query reading state not through the database is silently
  stale). **Lesson:** a verifier is only as good as the boundary of tracked state; what crosses it untracked must be
  either impossible by type or detected. That is our C2 channel, and the r19-2 chart lock is exactly an untracked
  write path.
- **STM (GHC `TVar`, Clojure refs).** GHC closes "effects inside a transaction" **by type**: `STM a` cannot perform
  `IO`; `unsafeIOToSTM` is the documented hole, and its reports are all of the form "the IO ran twice / ran in an
  aborted transaction". Clojure *detects at the effect site* (`io!` throws inside a transaction) and *defers*
  agent sends until commit. Neither can stop a reference escaping (a `TVar` read and stashed in an `IORef` via
  `unsafeIOToSTM`; a Clojure ref value captured in a closure): escaped values are values, harmless because they
  are immutable. **Lesson:** (a) the strongest closure is a capability the speculative code does not have; (b) the
  next best is detection at the effect site plus deferral of legitimate effects to their owner's commit point;
  (c) what is lent out of a transaction must be immutable.
- **Persistent data structures.** Sharing is safe exactly because nothing reachable from a shared root is written in
  place. The chart pages are append-only already: the prefix a snapshot holds never changes. The hole is only that
  the lock over the page is public, so the type does not say what the data structure guarantees.
- **Leptos `sandboxed-arenas`** (references/leptos/reactive_graph/src/owner.rs:582-600, owner/arena.rs:160-180). An
  owner records the arena it was made in (`self.arena`) and its `Drop` installs that arena (`RestoreArena`) before
  cleaning up, so a drop runs in **its own** arena whatever arena is current. Its failure report is in the comment at
  owner.rs:586: "Fields otherwise drop after the arena guard restores the caller", so it moves `contexts` out
  explicitly; and arena.rs:54 panics when a value outlives its arena. **Lesson:** route by the value's recorded
  world, and the routing must cover the *whole* value's drop (its fields), not a cleanup function beside it; a value
  that outlives its world needs a defined, non-panicking end.

## 4. Directions weighed

| | Ambition (replay, verifiable incrementality) | Hot path | Disturbance to K4a-K4f / SLICE / L2 | Closes the class? |
|---|---|---|---|---|
| **A. Enumeration, four gaps closed** (closure-only borrows, immutable lending, process-global ids, lint requires `LiveDrop` on any Unique/Private drop that disposes or writes) | Keeps the sampled check on the UI thread | none | small | C2-C4 yes. C5 no: the lint still reads text for "disposes or writes"; it moves the enumeration from types to call sites. |
| **B. One MVCC store for all engine state** | Strong for state | every read walks versions; layout, list, GPU state rewritten | very large: rewrites what K4a, K4c, L2 are building on | No for C5: ownership events are not state writes. Compose, the MVCC reference, has no destructors and still leaks escaped objects. |
| **C. Detect divergence and turn checks off** (V2 in production, or a hash of live state) | Honest, but a full live-state hash is O(state) per check, breaks the million-row budget unless maintained incrementally on every write | incremental hash on every engine write: a hot-path cost with no named payoff yet | small | Detects, does not prevent: a pure app's check could still perturb live before detection. Good as a backstop and as the impure-app contract. |
| **D. Cloned engine / other thread / no shared heap** | Best isolation; natural for offline deterministic replay | O(state) copy per check, or persistent structures everywhere | large | Does not remove C5 on the same thread (app heap still holds live handles); on another thread it needs `Send` sources, which is process isolation's problem. Right tool for M14's offline replay oracle, not for the sampled check. |
| **E. Route by the value's world (new)**: every engine value whose drop does engine work is held as `Owned<T: Ending>`; `Owned` records the world that made it; its one `Drop` ends the value in place when the running world is that world, hands the whole value to that world's release queue when it is live and another world runs, and drops memory only when that world has expired. Plain `impl Drop` may not do engine work (lint has no "Unique"/"Private" class left). Sinks refuse foreign-world mutation (arena disposal of a node of another world, as writes to live signals are already refused). Plus A's three local closures for C2-C4, and a tiered contract (C for impure apps). | Keeps the UI-thread check; makes "a live owner let go in a check ends live" true for every engine type, including future K4a instance types | one TLS read and compare per drop of an `Ending` value (teardown only, never steady frames); closure borrows are zero-cost; one atomic per check entry | moderate, mostly mechanical (about 20 drop impls convert; ~108 world-cell call sites move to closure borrows); K4a writes its cleanups as `Ending` from the start | Yes for C5: the default is routed; forgetting the wrapper means the type has no engine-effecting `Drop` at all (lint), so the failure mode is a compile/lint error, not a silent leak. Residual: a plain `Drop` that does engine work anyway is caught by sink refusals at runtime, and V2 drops a rich pipeline in a check. |

## 5. Conclusion

Adopt **E** (route by the value's world), with A's three local closures for C2-C4 and C as the stated contract for
impure apps. It inverts the one default that keeps reopening (opt-in routing per type) into a mechanism every
value carries, as Leptos's sandboxed owners and Compose's owner-delivered `onForgotten` do. GHC's capability rule
(the speculative code cannot reach the effect) is applied where Rust lets us: guards and writable views are never
handed out, so there is nothing to forget, hold across a switch, or write through.

The contract is stated in three tiers so reviewers can tell a bug from an impure app (ADR-0035):

- **T1, any code, by construction:** memory safety; the switch runs no app code; an engine value's cleanup runs
  in the world that made it, or not at all if that world expired; no borrow of world state spans a switch; nothing
  the engine lends app code is writable outside a store; a world's identity is unique in the process.
- **T2, pure app code:** no later live observation changes (V2 differential is the oracle).
- **T3, impure app code** (render writes or moves app heap other than through signals): T1 holds; anything else is
  the app's, as in React and Compose; the cold check surfaces the divergence.

Revisit: if V2 with rich pipelines finds a C5 leak through a plain `Drop` that the lint classed memory-only, add the
missing sink refusal; if F4 production sampling shows T3 divergences matter to users, add the incremental live-state
fingerprint (C) behind a measured budget; process isolation stays the answer for surviving arbitrary double panics.

