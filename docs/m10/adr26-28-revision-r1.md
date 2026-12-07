# ADR-0026 / ADR-0028 revision, round 1 → 2

Both reviewers (Codex Astra high, Fable) returned FAIL. I merged the two reports and checked the key claims against the code. All of them hold:
- `interact.rs:3614`: cut deletes only when the copy succeeded.
- `effect.rs:86`: cleanups are `FnOnce`.
- `motion.rs:1292`: `leaving` is a Vec.
- `scroll.rs:60`: `ScrollHandle` uses `Cell` and `RefCell`.
- `docs/component.rs:240`: every demo sits inside `tabs`.

Approval is delegated to me. Below are **my decisions**. Write them into the ADRs as decided, not as open questions. For each one, also fix every other passage of the ADR that it touches. Keep the ADRs concise. Edit only with Edit/Write, as before.

## ADR-0026

1. **Migration.** There is an explicit boundary node, `legacy(element)`, that mounts an old-path subtree (a `Component` or `Part`) inside a run-once tree until K8. It is one node, opaque to the referee, re-rendered by the old path. K8 deletes it, and the K8 gate is zero uses. With it, the slice (tabs first) can move while `code_block`, `input` and the rest are still old.

2. **Leaving, for any number of branches and for rows.**
   - Every control node (`show`, `dynamic_view`, `each`) keeps a *list* of leaving entries.
   - With `dynamic_view` A→B→C, both A and B leave. With toasts, clear-all lets every toast leave.
   - An `each` row that leaves stays in the retained child order at its old position until its exit ends. It is excluded from `index()`, from `Members` (roving and typeahead), from focus and from hit testing.
   - When its key comes back mid-exit, the same instance is revived: it enters from its current progress and is not mounted anew.
   - Exits are owned by the control node that removed them. A toast's exit is owned by the toaster's `each`.

3. **A leaving branch is frozen.**
   - Its bindings and effects stop: trackers are disposed, and their last values are kept.
   - Only the exit animation runs. It is motion-driven and reads no app state.
   - This keeps `primitives/src/presence.rs:8-9` ("nothing in it runs while it plays out"), so `show(|| sel.get().is_some(), || text(move || sel.get().unwrap().name))` cannot panic during the exit.
   - Teardown (scope dispose and cleanups) runs when the exit ends, or at once with no exit.

4. **The cold frame includes leaving entries.**
   - Leaving entries are engine state carried by the live frame, like scroll and motion.
   - The cold build replays the live leaving ledger into its tree, with frozen content. Today's splice does the same.
   - The referee compares the leaving set with the ledger, by key and position.
   - State this in both ADRs identically.

5. **K4c windowed `each`.**
   - Placement is window-local, relative to an anchor row: key plus offset inside that row. It does not use an absolute extent offset minus one origin.
   - Source extents are `f64`. Placed coordinates are `f32` relative to the anchor.
   - Re-anchor when the local offset passes a threshold: pick 2^16 px and justify it against the 1/64 px grid.
   - An estimate change or a new measurement moves only rows on the far side of the anchor. Rows already visible do not move, so "unchanged siblings visited = 0" holds.
   - Pinned rows (focused, or held by a scroll-into-view) keep their own anchor-relative offset.
   - Duplicate keys outside the window are a debug-time report when the source reports keys, which `each` sources must.

6. **Commit invariants: be honest about what is a type and what is a check.**
   - Commit-once by type stays.
   - The rest are runtime checks: a debug assert plus a K4a test. They are not type properties.
   - At the `LAYOUT_PASSES` cap, the frame paints what it has. Stranded work is a debug-time error report, and it schedules the next frame at once. The cold check counts this as a diff.
   - Until K8 the old `LayoutTree::renew` is exempt. Say so, and say that its structural mutators become private to the commit at K8.

7. **`NodeId` domains and the cold tree.**
   - There are three identity domains: live, cold, and synthetic (AccessKit and scroll acks).
   - A cold mount issues ids in the cold domain. It reaches live per-node state (scroll offset, motion, hover, focus, leaving) through a *correspondence*: (parent's correspondent, key or static slot position) gives the live `NodeId`. This is computed while the cold tree mounts.
   - The referee checks that the correspondence is total and injective. Its observation points are the physical retained child order (not the control node's own key list), removed owners, the exit ledger, and the correspondence itself.
   - Publication contract: compositor scroll acks and AccessKit ids carry the live `NodeId` with its generation, and a stale generation is dropped. Reconcile this with ADR-0015.

8. **Elements are descriptions, and the scope is made at mount.**
   - An `Element` holds no owner. Its owner, effects, `while_mounted` registrations, `FocusHandle` binding and `NodeRef` binding are created when it mounts and disposed when it unmounts.
   - A value-passed element under a receiver's `show` is therefore not mounted while hidden, and a hidden tab trigger is not in `Members`.
   - Mounting one description twice gives two independent mounts.
   - A `FocusHandle` or `NodeRef` attached to a description mounted twice at once is a debug-time report. The last mount wins in release.
   - `Keyed::hold` is exact for both value and closure slots.

9. **Typed parts update behavioural registrations.** A part's bindings (tabs `Item::active`, handlers, roving membership) are registered by the mount, so a moved or re-keyed part moves its registrations with it.

10. **Teardown order and focus.**
    - Close the scope first and record whether the focused node went with it. Then run ADR-0024's focus return, to what the scope recorded. Steps 2 and 3 merge into one step, scopes first.
    - Add an explicit "settle" step after commit and layout: auto-focus on open, focus-outside, `drop_lost`, and the layer stack derived from the committed frame.
    - Inert and invisible are bindings resolved at layout. Say where they are read.

11. **The read diagnostic has explicit execution contexts:** body, binding, effect, source, `untracked`, and handler.
    - Only a tracked read in *body* context is reported.
    - `untracked(|| …)` and everything called inside it are exempt.
    - A body run inside an effect is reported.
    - Owners run parent-first. A reschedule loop has a cap, and hitting it is a report.

12. **Nits to apply:**
    - `provide` writes the current scope, and a second `provide` of one type in one scope is a debug report.
    - The restyle of a boxless root (`show`/`each`) applies to each mounted child root.
    - `@PATH` uses `K: Debug`, or a `KeySegment` trait for the printed key.
    - Slots take `impl Fn`, never `FnOnce`.
    - Fix the `spawn` and `Port` signatures at K4a, as their final shapes in ADR-0028, so that S8 code is written once.
    - Define the `Row<T>` key type.

## ADR-0028

13. **Undo for arbitrary mutation.**
    - `Signal::update(&mut T)` in a fork snapshots the slot value before its first mutation in that fork. Each signal stores a clone function captured at creation.
    - A signal whose `T` is not `Clone` makes a trial that touches it refuse and fall back, and the refusal is reported. A sampled check never mutates signals.

14. **Cleanups and closure state under a trial.**
    - A trial does not run disposal: scopes removed in a trial are *pending-dispose*, and their cleanups run at commit. Rollback revives them untouched.
    - Engine-owned cleanups (mailbox close and the like) become typed and logged, not opaque `FnOnce`.
    - `FnMut` state inside handlers is app state. A trial runs a handler only if the handler declares itself trial-safe; otherwise the trial refuses.
    - The trial frame differs from a live frame only in pending disposals. List what that changes (`Members`) and why it is acceptable.

15. **The transaction boundary lists all engine state:**
    - `Pipeline.input_state`
    - motion and leaving
    - the scene
    - mailbox close
    - the pending-work queue order
    - timers, which become `Fork(log)`; a commit applies cancels and removals, not append only
    - focus
    - the layer stack
    - `ScrollHandle` and `Columns` (registered, as `ListState` is)
    - the pool-thread state below

16. **Pool threads.** A forked frame lays out inline, with the pool disabled inside a fork. Pool `engine_local` state is never touched by a fork. State that as the reason the counters hold.

17. **The registry lint is an allowlist.**
    - A `static` or `thread_local` in `gui` (and `gui-tls`) must have a type from an allowlist of immutable types, or be registered.
    - `OnceLock`/`Once` holding immutable data is allowed and listed: icons, fonts and heap init.
    - A `gui` handle type with `Rc<…Cell|RefCell…>` fields must be registered with a fork policy. Make that a test that enumerates them.
    - Dependencies are out of scope, by stated reason.
    - Interner, thread ordinals and first-use registration: decide the policy for each and its cost guarantee.

18. **The outbox has one rule.**
    - Outside any fork, effects are delivered at once. Inside a fork, every effect, including `Sender::send`, posts to the outbox. A trial's outbox is delivered at its commit and dropped on rollback. A check's outbox is always dropped.
    - Drop the "live turn and trial behave the same" claim. Say that they are the same *after commit*.
    - Ports, mailboxes and `spawn` may be made inside a fork. They are created lazily and started at commit, and dropped on rollback.
    - `Sender::send` returns `Result<(), Closed>`, and posting counts as `Ok`.
    - Sender ordering: posts are delivered in post order, after any earlier live sends.

19. **Clipboard and accessibility.**
    - Effects with an outcome use confirm-then-act: `clipboard::write(text)` returns an answer through a port.
    - Cut deletes the selection in the answer handler, on success.
    - The "copied" feedback of `code_block` shows on the answer.
    - Paste stays a synchronous input read.
    - AccessKit actions are inputs, not effects.

20. **Release sampling.**
    - A sampled check is a `Check`. Check and `Trial` are distinct types, and a `Check` has no commit.
    - It runs with the frame time and input captured from the live frame it checks.
    - Bindings and bodies have no side effects by contract. An effect posted inside a check is dropped, and in debug it is reported as a side effect from a binding.
    - The sample can be abandoned between steps. A whole cold layout may delay the first input after idle: bound it, or abandon mid-layout at the step boundary, and state the cost.
    - An app built with `panic = "abort"` gets no sampled check or trial.

21. **Panics.**
    - The rollback guard is disarmed only after the commit completes.
    - A destructor that panics during rollback aborts the fork, and the root is poisoned.
    - A panic in a check discards the check and is reported, and the live root is untouched.

22. **Nits:**
    - Zero-cost gate: add instructions per frame against B0 (the `ListState` indirection, the fork flag read in `send`).
    - F4 covers merging the three incremental/cold pairs and the §6.5 paths.
    - F2 covers wave C §2.7 and §2.12.
    - A copy then a paste in one fork turn reads the old clipboard: state this.

## Plan
- `docs/plan-2026-11-21.md` lines ~693, ~719 and ~803 still say that ADR-0026 waits for the user. Change them to "accepted under delegation".

When you finish, report the sections you changed and anything you could not decide. Report back briefly.
