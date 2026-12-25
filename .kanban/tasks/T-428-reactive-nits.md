# T-428: REACTIVE-NITS
> Small precision and bookkeeping faults in the reactive core.

- **priority**: low
- **effort**: M

## Criteria
- [ ] Small precision and bookkeeping faults in the reactive core.

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #31 (open, minor) · 2026-11-27 · orchestrator · from K4b · owner REACTIVE-NITS: On a node's first mount, bind_flags writes disabled=false then true in the same resolve (patch.rs resolve_own); sources registered on that handle's disabled flag may wake one extra time. Harmless for cold parity. | 2026-12-07 orchestrator: re-homed M13->POST-RELEASE: user-approved triage 2026-12-07: owner milestone has no ledger task (old M-plan, BACKLOG, F3/F4, text/a11y); field data ranks it after release | 2026-12-26 triage: re-homed POST-RELEASE->REACTIVE-NITS; kept open, needs a run or a closer read to confirm
- #38 (open, minor) · 2026-11-27 · orchestrator · from K4g · owner REACTIVE-NITS: on_release has no way to take a registration back: a finished spawn (and any mailbox whose senders all went) keeps its ~16 B retire closure in its owner's cleanups until the owner ends (port.rs spawn, mailbox.rs closed_by). Long-lived scopes that spawn many jobs grow linearly. Fix: a release handle that can be cancelled in reactive/effect.rs. | 2026-11-29 re-homed K4d->K4GREEN (class 13 growth; fix or re-home with reason). | 2026-11-29 engineer: re-homed K4GREEN->V12: Class-13 growth bounded by the owner's life (~16 B per finished spawn/ended mailbox until its scope ends); a take-back needs per-owner cleanup storage with order keys (cleanups run last-first, interleaved with user cleanups), a reactive-core storage change that fits the hot/cold node split; no CI red | 2026-12-26 triage: re-homed V12->REACTIVE-NITS; read in the code at a96aefa3, still there
- #54 (open, minor) · 2026-11-27 · orchestrator · from K4e · owner REACTIVE-NITS: patch.rs:1161 nit routed by architect D046 (not part of K4e r4 acceptance) | 2026-11-29 re-homed K4g (done)->K4GREEN. | 2026-11-29 engineer: re-homed K4GREEN->K5: patch.rs homes.old indexed by declared index sets 'structure' more often than needed; the result is correct (architect D046); it is a precision issue of the structural change log that K5 (Write::All fix, Inserted/Removed/Moved log) rebuilds | 2026-12-26 triage: re-homed K5->REACTIVE-NITS; kept open, needs a run or a closer read to confirm
- #560 (open, minor) · 2026-12-05 · orchestrator · from GUI-SHOW-DEDUP · owner REACTIVE-NITS: D037 hold hole, pre-existing: an Effect made directly in a show branch (run-once or legacy) that reads the same signal as the show's condition runs once with the new state in the write that closes the branch (outer show true->false, cond direct or via Computed); it is not held for the outer commit that tears it down. Repro (review r1, deleted): show(cond, || component(|| { Effect::new(log st.2); div() })), st.set((false,..,1)) -> effect logs 'inner 1'. A nested show with a direct condition between them hides it (its own pending holds the effect). Since GUI-SHOW-DEDUP, an inner show over an equal Computed no longer hides it (its stuck pending used to), so that shape now behaves like the plain one. Root cause unknown: pending_over from the row effect seems not to reach the outer show's PENDING scope. | 2026-12-07 orchestrator: re-homed BACKLOG->POST-RELEASE: user-approved triage 2026-12-07: owner milestone has no ledger task (old M-plan, BACKLOG, F3/F4, text/a11y); field data ranks it after release | 2026-12-26 triage: re-homed POST-RELEASE->REACTIVE-NITS; kept open, needs a run or a closer read to confirm
- #606 (open, minor) · 2026-12-06 · owner · from FOCUS-SELECTOR · owner REACTIVE-NITS: FOCUS-SELECTOR review NITs: (1) Selector::labeled (reactive/selector.rs:135) passes owned=false without wrapping itself in detached; a future crate caller inside a running scope would leave its flags unreleased - add a debug_assert that no owner runs, or make it detached itself. (2) the_focus_referees_catch_a_set_that_leaves_the_old_flag_on never shows the cold referee catching alone; add a cold-only run. (3) the focus generator covers one window; add window close / second window steps. | 2026-12-26 triage: re-homed POST-RELEASE->REACTIVE-NITS; read in the code at a96aefa3, still there
