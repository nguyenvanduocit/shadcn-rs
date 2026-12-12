# SCROLL-OUTPUTS r1 review brief (engine lane, cap 3; r1 hunts, later rounds only verify)

**Canonical sources:**
- ADR-0054 §2.6, "The whole surface of the hooks, and its timing"
  (`docs/adr/0054-a-list-publishes-what-it-laid-out-and-calls-no-owner.md`).
- D428: lists and scrollers publish only inside the post-layout feedback step. A write from an effect in that step asks
  for another pass, which replaces the hook's "return true". Every getter subscribes to the publication it reads.
  `take_wheeled` is deleted and `reach` is crate-only.
- D429: `ScrollHandle::wheels()` is a tracked counter that includes steps clamped at an edge. `reveal_child(key, align)`
  is a request.
- Issues #1113 and #1114.
- The engineer's evidence is in `docs/m10/scroll-outputs-handoff.md`; its merge paths and contract-tests line are at the
  end.
- The `on_layout` hooks stay on purpose until ON-LAYOUT-REMOVE r2. Do not report them as findings.

**Note on the shared tree:** L2F-BASELINE has uncommitted changes in the layout engine files (`crates/gui/src/layout/engine/*`).
They are not part of this review. #1116, the `overflow_measure` budget, belongs to L2F-BASELINE.

**Rules:**
- Read-only. The only files you may write are your own repros, `crates/gui/tests/poc_<tag>.rs` or
  `crates/primitives/tests/poc_<tag>.rs`; delete them when you are done.
- No git writes, no `/tmp`, no full suites.
- Run filtered tests only, using `SHADCN_RS_AGENT=SCROLL-OUTPUTS-REVIEW-<you>`.
- An IMPORTANT finding needs a code path plus a repro you ran, plain and with `GUI_COLD_CHECK=1`. Without a run repro it
  is PLAUSIBLE.
- Sub-visible numeric differences are NIT.
- Mark out-of-scope findings "file as issue".

**Hunt for:**
1. **Timing.** Find any publication still made during placement or outside the feedback step, for lists and plain
   scrollers. Check that a watcher's request lands in the same presented frame, under cold checks and on a fork or
   check frame.
2. **The pass limit.** Check that an effect write in the feedback step asks for exactly one more pass, that a cycle is
   named, and that an effect that writes an unread signal costs no extra pass (the HANDLE-WORKLIST note).
3. **`wheels()`.** It must count every accepted step, edge-clamped ones included, on both the UI and the compositor
   paths and for trackpads. It must not count rejected input on an axis the user may not scroll (D405-D409 permission).
   Check that a held end stays held.
4. **`reveal_child`.** Test a late key, a removed key, a repeat request, and a request made before the first layout.
5. **Getters subscribe.** Every public getter must be tracked. Find anything left that reads untracked state
   (class 57).
6. **Callers.** model_compare stays in sync at the edge, document_viewer's counter is right, and message-scroller and
   Select behave as before. Look closely at the cold mismatch on Select's first open with mixed heights that the
   engineer saw.
7. **Referee independence (class 35).** The three broken variants must really fail, and the referees must judge from the
   presented frame and the test's own model.
8. **Cost.** 0 owner runs at rest. #1117 reports first-open allocations on Select up 23%; check whether this task causes
   it.

**Verdict:** PASS or FAIL. Classify each finding as IMPORTANT, NIT or file-as-issue, and give its file:line and repro
command.
