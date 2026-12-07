# ADR-0026 / ADR-0028 final revision (after review round 3, the last)

Both reviewers failed round 3: Codex with 8 important findings, Fable with 6. Nearly all of them (Codex 1–5, Fable 1–5) are about one thing, the `Trial`:
- there is no shared start point;
- clock and randomness are not recorded inputs;
- engine cleanups do not run in a fork;
- the comparison domain and the answers are undefined;
- in-place writes fall outside the log;
- a latch or a `watch` hides history;
- `FnOnce` hooks are consumed;
- payload equality is undefined.

Three rounds have not settled the trial's contract. It is a genuinely open problem, which fits M17's frontier problems, so it is split off. No more review rounds will run: I will verify your edits myself.

## Decision F: the trial moves to its own ADR
1. **Create `docs/adr/0030-a-trial-previews-an-input.md`, status "proposed (M17)".** It holds:
   - the goal: agent previews and replay checks;
   - the design so far: no commit; apply by replaying live; opt-in per root; the double run;
   - **every open problem** from rounds 2 and 3 (Codex r3 1–5, Fable r3 1–5, Codex r2's watch, latch and hook items), each with its failure scenario and the direction it points to: recorded clock and randomness, logged engine cleanups that run in a fork, an epoch and stale rule, a comparison that ends at posts or simulated answers, a log over value writes or a detached trial tree, and payload equality.
   - Keep it concise. It is a problem statement plus constraints, not a design.
   - Add a row to the README.
2. **ADR-0028 keeps only what is settled:**
   - the fork (rollback only), and `Check`: cold and sampled, on a **detached tree** as today (`app.rs:708-735`), so no in-place writes need a log;
   - the outbox (always dropped in a fork);
   - the registry and policies, the lint, panics, and sampling.
   - Remove `Trial`, `App::trials()`, the double run, replay and `Observation` from 0028. Replace them with a pointer to ADR-0030.
   - Re-check every sentence that depended on a trial: the transaction boundary, signal undo, queue and timers Fork(log), the clipboard overlay. Keep only what a `Check` needs. If a check never runs handlers, say what that removes.
3. **The component-visible API still lands at K4a,** so S8 is written once and ADR-0030 later needs no component change:
   - `Port`, `spawn` and `Sender` (final shapes);
   - `clipboard::write(text, ctx: C, answer: Port<(Wrote, C)>)`, or an equivalent that carries the cut's (`NodeId`, revision, range) context;
   - `Callback::call -> Option<R>`;
   - `Signal::new` with `T: Clone`;
   - the `Signal<Cell|RefCell|Rc…>` lint;
   - **new:** components read time and randomness only through `gui::clock` and a `gui::random`. Lint `SystemTime::now`, `Instant::now` and `rand` in primitives and shadcn (`date/mod.rs:52`, `:366`, `:378` move to `clock`, listed in M15).
   - **new:** a lint on captured `Rc<Cell|RefCell>` in closures in primitives and shadcn, with the 9 existing sites moved into signals during S8 per family.

   Say plainly that these are kept because ADR-0030 will need them, and that each is also right on its own.
4. **Update the plan:**
   - M13: F3 and F4 cover check, sampling and the outbox only. Delete the trial gate.
   - M17: add ADR-0030.
   - K4a row: the API and lints above. Make the placement of the process-wide-state lint consistent between the plan and the ADR, at F1.
   - Line ~903: the interner is Shared with deferred sweeps.

## ADR-0026 fixes (non-trial)
5. **Correspondence.** The key is (physical parent's correspondent, the full nested path of (range id, row or branch key, occurrence), static child position). This removes the ambiguity of a multi-root row with a boxless `show` or `each`.
6. **Synthetic ids.** Text runs and other synthetic children get their own slots in the synthetic domain, allocated and retired like nodes. There is no sub-index. Published id = domain 2 bits | slot 30 bits | generation 32 bits truncated to fit, or redo the split. The rule is that a run count is unbounded and collisions are impossible by construction.
7. **K4c placement in both directions.** A size change between the origin and the viewport moves the rows on the viewport side of the change, by its delta, signed by the side: −delta for rows before the origin. Rows on the far side do not move. State what is visited.

## ADR-0028 nits to apply (for check)
- Classify all 17 Fresh/Fork pieces for a `Check`. These include `ANSWERS` (`layer.rs:284`), `BELLS`, `LEAVING`, `FRAME_DUE`, `STRANDED`, `PROBES` and `SWEEP_AT`.
- `begin` eligibility: say what applies to `Check` alone.
- Remove the phrase "with written through".

When you finish, report the sections you changed and anything you could not decide. Report back briefly.
