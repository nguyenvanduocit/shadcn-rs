# TIMER-SPAN r2 — verify only (D334; review skill §2b)

Task: TIMER-SPAN (D334 R1+R2). The r1 brief `docs/m10/review-timer-span-r1.md` and its scope still apply.
The r1 findings and the fix decisions D1–D4 are in `docs/m10/review-timer-span-r1-findings.md`.

This round is **verify only**: no new hunt (AGENTS.md: review hunts once, later rounds only verify).

For each r1 finding listed for your family:
1. Rerun your own repro test against the current tree. Put it in `crates/gui/tests/poc_timer_span_r2_<you>.rs`
   and delete it when you are done.
2. Read the fix's code path.
3. Answer FIXED, or NOT FIXED with the repro output.

Also answer these three questions:
- **(a) Did the fix add a regression inside the same scope?** Only one you hit while verifying counts; this is not a new hunt.
- **(b) Does the timed-ops rise come only from the new delivery spans?** FIELD-OBS-MEASURE (release) now reads
  steady_idle 0/0/0, which is unchanged. Changes against the last measures.tsv row:
  - timed_ops: scroll_one_row 4→7, keystroke 0→4, scroll_10k 157→568, app_data 609→921
  - tally_touches: 8→14, 0→8, 365→1187, 1218→1842
  - field_alloc, idle_wakeups and dropped_blocks are 0; bindings are unchanged.

  Answer whether these are only the timer, mail and input delivery spans that R1 adds (expected), or double counting.
  Name the code path either way.
- **(c) The engineer's D1 remaining risk.** Redraws known only to `app.rs` are invisible to the profile: rehover,
  held scroll and motion. Is that a real lost or misdated record inside this task's scope (IMPORTANT, with a repro), or
  a follow-up (OUT-OF-SCOPE)?

Rules:
- Read only, except the PoC file.
- Filter every cargo command to your PoC, and prefix it with `SHADCN_RS_AGENT=REVIEW-TIMER-SPAN-<you>`.
- No full suites. No git writes.

Verdict: PASS when every IMPORTANT is FIXED and no new IMPORTANT finding has a run repro. Keep the report to 25 lines
or fewer.
