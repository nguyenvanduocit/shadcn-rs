# T-428: REACTIVE-NITS
> Small precision and bookkeeping faults in the reactive core.

- **priority**: low
- **effort**: M

## Criteria
- [ ] Small precision and bookkeeping faults in the reactive core.

```gherkin
Scenario: Issue #1210
  Given 20 dynamic_view rows, each with with_interaction, the pointer resting on the first
  When their data changes ten times
  Then the count of signals in the graph is the same after each change

Scenario: Issue #1202
  Given effect A is queued in a batch and then disposed, and a new effect takes its slot
  When the batch ends
  Then the queue entry of A runs nothing and marks nothing, also when a panic ends the flush

Scenario: Issue #1203
  Given a computed that no effect reads has panicked once
  When an effect sets n to n + 1 and reads that computed untracked, which computes cleanly
  Then the effect has run once and n is 1

Scenario: Issue #1204
  Given effect R reads x, which is 0
  When a batch makes an effect that reads x and sets it to 1, disposes it, and sets x to 0
  Then R does not run again

Scenario: Issue #1205
  Given app code run by an effect's check, cleanup or body disposes that effect, and a new node takes its slot
  When the check, the rerun or the run goes on
  Then nothing is run, marked or linked on the new node in the old effect's name
```

Tests for #1205 (`reactive/tests.rs`). They come from a review that traced the code. They were not run, so each "predicted" is a trace.

```rust
// 1. Expected 7, predicted 0.
#[test]
fn a_getter_that_disposes_the_effect_checked_leaves_the_computed_in_its_slot_whole() {
    let go = Signal::new(false);
    let src = Signal::new(0_u32);
    let me = Rc::new(Cell::new(None::<Effect>));
    let made = Rc::new(Cell::new(None::<Computed<u32>>));
    let (m, out) = (Rc::clone(&me), Rc::clone(&made));
    let c = Computed::new(move || {
        if go.get() {
            m.get().unwrap().dispose();
            let k = Computed::new(move || src.get());
            k.get_untracked();
            out.set(Some(k));
        }
        0_u32
    });
    me.set(Some(Effect::new(move || { c.get(); })));
    go.set(true);
    let k = made.get().unwrap();
    let seen = counter();
    let s = Rc::clone(&seen);
    Effect::new(move || s.set(k.get()));
    src.set(7);
    assert_eq!(seen.get(), 7);
}

// 2. Expected 1, predicted 2.
#[test]
fn a_cleanup_that_replaces_its_effect_runs_the_new_one_once() {
    let go = Signal::new(false);
    let me = Rc::new(Cell::new(None::<Effect>));
    let runs = counter();
    let (m, r) = (Rc::clone(&me), Rc::clone(&runs));
    me.set(Some(Effect::new(move || {
        go.get();
        let (m, r) = (Rc::clone(&m), Rc::clone(&r));
        on_cleanup(move || {
            m.get().unwrap().dispose();
            Effect::new(move || bump(&r));
        });
    })));
    go.set(true);
    assert_eq!(runs.get(), 1);
}

// 3. Expected 1, predicted 2.
#[test]
fn what_a_disposed_run_reads_is_not_read_by_what_takes_its_slot() {
    let go = Signal::new(false);
    let z = Signal::new(0_i32);
    let me = Rc::new(Cell::new(None::<Effect>));
    let runs = counter();
    let (m, r) = (Rc::clone(&me), Rc::clone(&runs));
    me.set(Some(Effect::new(move || {
        if go.get() {
            m.get().unwrap().dispose();
            let r = Rc::clone(&r);
            Effect::new(move || bump(&r));
            z.get();
        }
    })));
    go.set(true);
    z.set(1);
    assert_eq!(runs.get(), 1);
}
```

**Warning, a worse form of 3:** run it only under a time and memory limit. It may loop without end and grow `rt.stack`. Take
`an_effect_disposed_by_its_own_run_settles_nothing_of_what_takes_its_slot`, change `c.get_untracked()` to `c.get()` and drop its
`source.set(1)`: `c` is then linked to itself. After `go.set(true)`, do `batch(|| { source.set(1); source.set(0); })` and read `c`.
`source` did not change, so `check_dirty` goes on to the self link, finds `c` pending and descends into it again.

## Notes

- lane: normal
- status: parked
- round: 0

### Open issues

- #1210 (open, minor) · 2026-12-26 · engineer · from #187 · owner REACTIVE-NITS: interaction.rs a_render_makes_no_signal_for_its_handles fails: with 20 dynamic_view rows the graph holds 216 signals after one change of data and 236 after a later one, one more per row. Whether it goes on growing with each render (a leak) or settles is not known; the commit that brought it is not known.
- #528 (open, minor) · 2026-12-05 · orchestrator · from CHATCN-B17 · owner REACTIVE-NITS: Uptime strip exposes a stale keyed each on a mounted signal update. Reproduced in uptime_strip_keeps_the_active_day_by_date_when_a_day_arrives using the retained 19-test observability executable. Changing day count from 10 to 12 updates the summary to 99.62 percent but keeps 10 rows. GUI_COLD_CHECK=1 reports two missing rows and ten stale row widths on frame 5. Re-run cargo test -p chatcn --test observability uptime_strip_keeps_the_active_day_by_date_when_a_day_arrives plain and cold. | 2026-12-26 triage: re-homed POST-RELEASE->EFFECT-LOST-WRITES; kept open, needs a run or a closer read to confirm | 2026-12-26 engineer: re-homed EFFECT-LOST-WRITES->REACTIVE-NITS: its test is in the chatcn crate, which is not in this repo (no crates/chatcn), so it cannot be run here
- #1202 (open, minor) · 2026-12-26 · codex · from EFFECT-LOST-WRITES · owner REACTIVE-NITS: Runtime.queued holds bare slots, not ids with a generation. run() skips a slot that holds no effect or render (D526), but an entry of a disposed effect whose slot a new effect took still reaches the new one, and FlushGuard sets WATCHING and RECURSED on whatever holds a queued slot when a panic ends a flush. Read in the code, not run. Fix: queue NodeId (notify, flush, FlushGuard, the cold log). The change for #1205 closes this one too.
- #1205 (open, systemic) · 2026-12-26 · reviewer · from EFFECT-LOST-WRITES · owner REACTIVE-NITS: A bare slot is used after app code ran, so what was made in a disposed effect's slot is taken for that effect. Older than D526; read in the code, not run. (1) run(i) after check_dirty_of(i): a getter run by the check disposes the effect and makes a computed in its slot; the else branch sets that computed's flags to WATCHING, it loses MUTABLE, and its readers lose writes. (2) run(i) after settle(): a cleanup disposes the effect and makes another in its slot, and run_effect_body(i) runs the new one a second time. (3) active_sub is a bare slot: an effect disposes itself mid-run, something takes its slot, and later tracked reads of the old run link to the new node; RunGuard.node and prev_sub have the same shape. Fix: run takes the id on entry and checks rt.live(id) after check_dirty_of and after settle(); active_sub, prev_sub and RunGuard.node hold NodeId, and the queue too, which closes #1202. Tests in Criteria, with a warning about one that may not end.
- #1203 (open, minor) · 2026-12-26 · codex · from EFFECT-LOST-WRITES · owner REACTIVE-NITS: Runtime.recoveries counts every recovery, so an effect that writes what it read runs once more when an unrelated computed recovered during its run. Read in the code, not run; it was so before D526. Test: a computed `unrelated` that panics the first time and then gives 42, read once under catch_unwind; n = Signal::new(0_u32); Effect::new(move || { n.set(n.get().saturating_add(1)); unrelated.get_untracked(); }); n should be 1, 2 predicted.
- #1204 (open, minor) · 2026-12-26 · codex · from EFFECT-LOST-WRITES · owner REACTIVE-NITS: The first run of an effect made in a batch settles what it wrote (D526), which spends the signal's value from before the batch, so a later write back of that value wakes its other readers once for nothing. Their values are right, and ADR-0012 says so. Read in the code, not run. Test: x = Signal::new(0); an effect reads x and counts its runs; batch(|| { Effect::new(move || { x.get(); x.set(1); }).dispose(); x.set(0); }); the count should be 1, 2 predicted.
- #31 (open, minor) · 2026-11-27 · orchestrator · from K4b · owner REACTIVE-NITS: On a node's first mount, bind_flags writes disabled=false then true in the same resolve (patch.rs resolve_own); sources registered on that handle's disabled flag may wake one extra time. Harmless for cold parity. | 2026-12-07 orchestrator: re-homed M13->POST-RELEASE: user-approved triage 2026-12-07: owner milestone has no ledger task (old M-plan, BACKLOG, F3/F4, text/a11y); field data ranks it after release | 2026-12-26 triage: re-homed POST-RELEASE->REACTIVE-NITS; kept open, needs a run or a closer read to confirm
- #38 (open, minor) · 2026-11-27 · orchestrator · from K4g · owner REACTIVE-NITS: on_release has no way to take a registration back: a finished spawn (and any mailbox whose senders all went) keeps its ~16 B retire closure in its owner's cleanups until the owner ends (port.rs spawn, mailbox.rs closed_by). Long-lived scopes that spawn many jobs grow linearly. Fix: a release handle that can be cancelled in reactive/effect.rs. | 2026-11-29 re-homed K4d->K4GREEN (class 13 growth; fix or re-home with reason). | 2026-11-29 engineer: re-homed K4GREEN->V12: Class-13 growth bounded by the owner's life (~16 B per finished spawn/ended mailbox until its scope ends); a take-back needs per-owner cleanup storage with order keys (cleanups run last-first, interleaved with user cleanups), a reactive-core storage change that fits the hot/cold node split; no CI red | 2026-12-26 triage: re-homed V12->REACTIVE-NITS; read in the code at a96aefa3, still there
- #54 (open, minor) · 2026-11-27 · orchestrator · from K4e · owner REACTIVE-NITS: patch.rs:1161 nit routed by architect D046 (not part of K4e r4 acceptance) | 2026-11-29 re-homed K4g (done)->K4GREEN. | 2026-11-29 engineer: re-homed K4GREEN->K5: patch.rs homes.old indexed by declared index sets 'structure' more often than needed; the result is correct (architect D046); it is a precision issue of the structural change log that K5 (Write::All fix, Inserted/Removed/Moved log) rebuilds | 2026-12-26 triage: re-homed K5->REACTIVE-NITS; kept open, needs a run or a closer read to confirm
- #560 (open, minor) · 2026-12-05 · orchestrator · from GUI-SHOW-DEDUP · owner REACTIVE-NITS: D037 hold hole, pre-existing: an Effect made directly in a show branch (run-once or legacy) that reads the same signal as the show's condition runs once with the new state in the write that closes the branch (outer show true->false, cond direct or via Computed); it is not held for the outer commit that tears it down. Repro (review r1, deleted): show(cond, || component(|| { Effect::new(log st.2); div() })), st.set((false,..,1)) -> effect logs 'inner 1'. A nested show with a direct condition between them hides it (its own pending holds the effect). Since GUI-SHOW-DEDUP, an inner show over an equal Computed no longer hides it (its stuck pending used to), so that shape now behaves like the plain one. Root cause unknown: pending_over from the row effect seems not to reach the outer show's PENDING scope. | 2026-12-07 orchestrator: re-homed BACKLOG->POST-RELEASE: user-approved triage 2026-12-07: owner milestone has no ledger task (old M-plan, BACKLOG, F3/F4, text/a11y); field data ranks it after release | 2026-12-26 triage: re-homed POST-RELEASE->REACTIVE-NITS; kept open, needs a run or a closer read to confirm
- #606 (open, minor) · 2026-12-06 · owner · from FOCUS-SELECTOR · owner REACTIVE-NITS: FOCUS-SELECTOR review NITs: (1) Selector::labeled (reactive/selector.rs:135) passes owned=false without wrapping itself in detached; a future crate caller inside a running scope would leave its flags unreleased - add a debug_assert that no owner runs, or make it detached itself. (2) the_focus_referees_catch_a_set_that_leaves_the_old_flag_on never shows the cold referee catching alone; add a cold-only run. (3) the focus generator covers one window; add window close / second window steps. | 2026-12-26 triage: re-homed POST-RELEASE->REACTIVE-NITS; read in the code at a96aefa3, still there
