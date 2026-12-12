# STEADY-LIST-HOOK r1, review brief (engine lane: Codex + Claude hunt; later rounds verify only)

**Task:** STEADY-LIST-HOOK.
- Issue 923 is fixed.
- Issue 922 is partly fixed. The owner's after-layout callback still runs every steady frame and is filed for the
  architect, because skipping it is unsound under the current API.
- Canonical: `docs/m10/steady-list-hook-handoff.md` (the brief and "Round 1 (engineer)"),
  `docs/research-2026-12-12-steady-list-hook.md`, and AGENTS.md's invariant "no redraw, no per-row work in a steady
  frame".

**Scope:** the uncommitted diff of the 14 merge paths listed in the handoff:
- `app.rs`
- `compositor/{compose,mod,tests}.rs`
- `interact.rs`
- `list/virtual_list.rs`, `virtual_list/windowed.rs`, `virtual_list/windowed/tests.rs`
- `scroll.rs`
- `tests/steady_instr_measure.rs`
- `tools/measures.txt`, `docs/m10/measures.tsv`
- the handoff and the research note

## What changed
**923, hover.**
- The compositor certifies runs of unchanged property trees from its write delta.
- Before reusing hover, the UI checks the presentation tables, the pointer and the live tree revision.
- The UI still publishes the current snapshot for the cursor and for later input.
- Result: 0 `hover_at` calls on unchanged presentations.

**922, list geometry.**
- A settled list reuses its geometry until something invalidates it. Invalidators: a list write, a plan, the
  scroll layout version, pending input, reach, scrollbar mode, or another checked input.
- A fresh mount and a fork start without a cached result.

**Steady-frame measures (release):**

| Workload | Before | After |
|---|---|---|
| message-scroller instructions | 335,720 | 270,342 |
| message-scroller allocations | 25 | 9 |
| 1,000 rows, list measurement | 17,716 | 0 |
| resting-pointer rehover | 15,194 | 0 |

**Tests:**
- `steady_list_hook_counts`.
- `steady_list_hook_seeded_geometry_and_owner_reads`, with a broken variant: "a stamp exists" in place of stamp
  equality is caught.
- Two hover/presentation tests.

## Hunt for
1. **A stale skip (class 9 and class 37).** Find an input the geometry reuse or the hover reuse does not check:
   - a row's content changes size without a list write (text reflow, a font load, a theme change);
   - the viewport resizes;
   - the scale factor changes;
   - a sticky header;
   - a nested list;
   - the window moves between displays;
   - an a11y focus scroll;
   - a programmatic `scroll_to` in the same frame;
   - the pointer leaves the window;
   - content changes under a resting pointer through a compositor-only animation, or through a layer opening above.
   Each step must equal a cold rebuild.
2. **Certification from the write delta.** Can a property-tree write be missed? Check transforms, clips, opacity
   and the scroll offset. Is the certificate reset on a new frame, a fork, a device loss or replay?
3. **Determinism.** Does replay or fork produce the same hover and hook calls? Nothing may read the wall clock.
4. **The partial-922 boundary.** Is it honest that the owner callback still runs? Is anything skipped that an owner
   could observe? Do the message-scroller benchmark failures, which the engineer reports exist before and after,
   really pre-exist? Check against HEAD numbers if you can.
5. **Measure ratchets.** Check the new rows in `tools/measures.txt` and `measures.tsv`. Is each a real gate (a rise
   is a REGRESS)? Are setups, unmounts and bindings unchanged?

## Rules
- Read-only.
- Repro tests only in your own file, and delete it afterwards:
  - Codex: `crates/gui/tests/poc_slh_codex.rs`
  - Claude: `crates/gui/tests/repro_slh_claude.rs`
- No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=STEADY-LIST-HOOK`.
- Filtered tests only.
- Another engineer (SCROLL-OVERFLOW-RANGE: the layout engine, `place.rs`, `compositor/scroll.rs`) is editing. Ignore
  their files.
- An IMPORTANT finding needs a code path and a repro that was run; without a run repro it is PLAUSIBLE.
- Verdict: PASS or FAIL, with findings.
