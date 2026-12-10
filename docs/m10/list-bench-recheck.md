# LIST-BENCH-RECHECK: message-scroller script p95 (issue 734)

Date 2026-12-10. Port lane, measurement only. No engine code touched.
Command, three times in a row on the current tree (HEAD 97e3d60f, dirty files are others'):
`SHADCN_RS_AGENT=LIST-BENCH-RECHECK crates/shadcn/bench.sh message-scroller`
(Darwin default: compared with `crates/shadcn/bench.baseline.json`, the D172 release row at cfdb4d27.)
Machine: Apple silicon, 10 CPUs. Load is the 1-minute average from `uptime` before and after each run.

## Three runs

| run | load before / after | script p95 (ms) | best instructions | steady p95 (ms) | allocations / frame | commit allocations (peak, cap 24) | grade vs baseline |
|---|---|---|---|---|---|---|---|
| 1 | 5.06 / 6.36 | 22.003 | 373,184 | 0.007 | 25 | 660 | FAIL (commit cap), SLOWER instr +11.1% |
| 2 | 6.26 / 6.15 | 25.003 | 372,131 | 0.007 | 25 | 660 | FAIL, SLOWER instr +10.8% |
| 3 | 6.15 / 6.15 | 22.620 | 372,334 | 0.007 | 25 | 660 | FAIL, SLOWER instr +10.9% |

Load was 5 to 6.4 (below the CPU count of 10, not below the preferred 5). Other agents were running.

Noise band over the 3 runs:
- script p95: 22.0 to 25.0 ms (spread 3.0 ms, about 13% of the median 22.6). The bench's own A/B spread in the
  baseline file for this page is 1.7 ms.
- instructions: 372,131 to 373,184 (spread 1,053, 0.3%). Deterministic.
- steady p95, allocations, commit allocations: identical in all three runs.

## Does the +37% hold?

No. The recorded rise was 48.85 to 67.13 ms. Now the page's script p95 is 22.0 to 25.0 ms, below the D172 baseline
row (28.621 ms; its run A was 26.884 ms). Neither 48.85 nor 67.13 reproduces on the current tree, so those two numbers
were load or concurrent-build noise on a shared checkout (the issue text already says the checkout advanced
FRAME-SLOT to GUI-MONO-1B during that run). The script-p95 rise is noise. Issue 734 is resolved on that basis.

## What did change (not script p95)

Two things differ from the committed baseline, and both are real and deterministic:

1. Instructions: baseline 335,872 (D172); LIST-COORDS' own before/after reported 0.30M; now 0.372M (+10.9% over
   baseline, about +24% over the 0.30M reading). The bench's SLOWER tolerance is 8% + 3000, so the bench itself flags it.
   Steady p95 (0.007 ms) and allocations per frame (25 vs baseline 28) did not move.
2. Commit allocations: peak 660 against the cap of 24 (baseline row: 24). This is not new. Issue 724 (FRAME-SLOT)
   measured 653 on the binaries before FRAME-SLOT (SELECT-ALIGN, GUI-INTRINSIC) and 657 after; now 660. Issue 646
   (ENGINE-COMMIT) tracks it. It is the "both runs exceeded the pre-existing commit budget" in issue 734.

## Most likely commit range for the instruction rise

LIST-COORDS is 7487dba7 (12-09 05:41). Its own reading, 0.30M, is the last low point. Candidates after it that touch
the message-scroller path or the per-frame path (`git log --since`, no tree change):
- 6c7ac438 SCROLL-SPACE (07:46): boxes under a scroller kept in the scroller's content space.
- e505ce06 GUI-STICKY (09:01), 72612c4c MSG-ANCHOR (15:22), e1a75e88 MSG-SCROLL (17:45).
- 6c165d4c SCALE-HIT (19:24), c07bee81 RESIZE-SYNC (19:58), ccc7fb8a RESIZE-SYNC-FOLLOW (21:06).
- ef64df68 FIELD-WIRE (23:06) and the FIELD-* chain to 5de46583 (record every frame's profile, attribution): these add
  per-frame work in the release path, and the bench counts instructions for the whole process.

I could not attribute further: this is an inference from the commit list and the "instructions per process" counting,
not a measurement. The most likely range is SCROLL-SPACE (07:46) to FIELD-WIRE (23:06), with FIELD-WIRE/FIELD-ATTR first
suspects for a whole-process instruction count (the process also runs the init and walk phases).

## Cheapest way to attribute (needs an owner OK, not done here)

No old `docs` binary exists in any agent's target dir (`/Volumes/Build/shadcn-rs/agents/*/release/examples/docs`: only
this task's). Building an old revision needs its sources, and the guard forbids checkout, stash and worktree.
Cheapest method: one-time exception to extract `git archive <rev> | tar -x` of 4 revisions into a directory on the
build volume (outside the repo, read from git only, working tree untouched), build `-p shadcn --example docs --release`
there with its own target dir, and run the same bench command (instructions are deterministic, so one run per revision
is enough). Revisions: 7487dba7 (expect 0.30M), 6c7ac438, e1a75e88, ef64df68, HEAD. That bisects the range in about three
builds (Forge's store shares compiled crates).

## Result

- Script p95 +37%: not reproduced; noise. Issue 734 resolved.
- Instructions +24% over LIST-COORDS' reading, +11% over baseline: real, filed as a new issue (not fixed here).
- Commit allocations 660 over cap 24: pre-existing, already filed (issues 724, 646).

# LIST-INSTR-BISECT: which commit raised the instruction count (2026-12-10)

Method (user-approved exception, 2026-12-10): `git archive <rev> | tar -x` into a new directory on the build volume,
the copy's own `tools/bin/cargo` (on PATH), its own target dir (`SHADCN_RS_AGENT_ROOT`), then
`crates/shadcn/bench.sh message-scroller` there and read `best_instructions` from bench.json. One run per revision
(instructions are deterministic, 0.3% spread). One build at a time; 1-minute load 5.3 to 9.9 (10 CPUs). Every copy and
the target dir are deleted. The main tree was not touched. Counts are whole-process (macOS), same as the baseline.

## Table

| revision | what | best instructions | steady p95 (ms) | allocs / frame | commit allocs (cap 24) |
|---|---|---|---|---|---|
| bench.baseline.json (cfdb4d27, D172) | baseline row | 335,872 | | 28 | 24 |
| 7487dba7 | LIST-COORDS (start) | 303,459 | 0.007 | 25 | 657 |
| d6fff50c | GUI-MONO-1D, parent of SCROLL-SPACE | 302,020 | 0.007 | 25 | 657 |
| 6c7ac438 | SCROLL-SPACE | 354,925 | 0.008 | 25 | 660 |
| e505ce06 | GUI-STICKY | 354,317 | 0.030 | 25 | 660 |
| 971eb64b | TELEMETRY-ON | 354,111 | 0.007 | 25 | 660 |
| fb645505 | SCALE-DELIVER, parent of FIELD-WIRE | 355,167 | 0.008 | 25 | 660 |
| ef64df68 | FIELD-WIRE | 368,064 | 0.015 | 25 | 660 |
| 97e3d60f + working-tree mailbox.rs (HEAD) | FIELD-DELTA | 373,010 | 0.043 | 25 | 660 |
| same, `GUI_TELEMETRY=off` | | 372,223 | 0.007 | 25 | 660 |
| same, `gui::profile::enable(false)` at the top of `bench()` (scratch copy only) | | 359,329 | 0.008 | 25 | 660 |

Steady p95 is a 0.007 to 0.04 ms reading that moves with machine load; it is not a signal here. Script p95 is not
listed (23 to 75 ms, load noise, see the first part of this note).

Committed HEAD 97e3d60f does not build on its own: `gui` calls `mailbox::end_can_release` and
`mailbox::order_sender_ends`, which exist only in the uncommitted `crates/gui/src/mailbox.rs` (somebody committed
app.rs, window.rs and field/replay.rs without it). The HEAD row therefore overlays the working tree's mailbox.rs, which
is also what the three runs earlier in this note measured (372 to 373K). Filed as an issue.

## Attribution

1. SCROLL-SPACE 6c7ac438: 302,020 to 354,925, +52,905 (+17.5%). The only step over 5% in the range 7487dba7..97e3d60f
   (a rev-by-rev bisect: 971eb64b, e505ce06 and 6c7ac438 are all 354 to 355K; its parent d6fff50c is 302K, equal to
   LIST-COORDS' 0.30M). Commit allocations 657 to 660 in the same commit. Between 6c7ac438 and fb645505 the count
   stays at 354.1 to 355.2K, so none of GUI-STICKY, TELEMETRY-ON, MSG-ANCHOR/MSG-SCROLL, SCALE-HIT, RESIZE-SYNC moved it.
   Why (inference, not profiled): SCROLL-SPACE resolves the moved scroller's subtree on the render thread at commit apply
   and the count is for the whole process, so the compositor's per-commit resolve is in it, while the UI-side
   steady-frame numbers (p95, allocations) do not move. The commit's own message measures the scroll path (1 node placed
   instead of 53), not this page's whole-process count.
2. FIELD-WIRE ef64df68: 355,167 (fb645505) to 368,064, +12,897 (+3.6%). Per-frame profile record and op tally in release.
3. The rest of the FIELD chain (f56ae71c .. 97e3d60f): 368,064 to 373,010, +4,946 (+1.3%).
   FIELD steps together: +17,843 (+5.0%), each under 5%.

## Is it the field recording cost?

Partly, 3.7%: the bench does not go through `shadcn::run`, so `GUI_TELEMETRY=off` changes nothing (373,010 to 372,223,
within the 0.3% spread). The engine's profile is on by default per thread; switching it off in a scratch copy
(`gui::profile::enable(false)` in `bench()`) gives 359,329, so the FIELD recording costs 13,681 instructions (3.7%) on
this page. With it off, HEAD is still 359,329 against 302,020 before SCROLL-SPACE: 57K of the 71K rise (80%) is
SCROLL-SPACE, 14K (19%) is field recording, the remaining 4K is smaller commits.

## Budget (D114)

Recorded, not gated before RELEASE; a change over +20% is filed. Per step: SCROLL-SPACE +17.5%, FIELD chain +5.0%,
neither alone is over 20%. Cumulative +23.5% over 302,020 (LIST-COORDS), +11% over the D172 baseline 335,872. The bench's
own SLOWER mark (8% + 3000) fires. So the cumulative rise is over the filing threshold and is filed; steady p95 and
allocations per frame did not rise (25, baseline 28), so no frame-time budget is hit. Whether the whole-process count is
a cost anyone feels is the owner's call (field data, not this bench).

# SCROLL-COST: budget decision on issues 909 and 910 (performance-dx-lead, 2026-12-10)

Tree: HEAD 4fe8b217 (mailbox.rs committed in 0b802d57), release `docs` example built in the SCROLL-COST target dir.
Machine: Apple silicon, 10 CPUs, 1-minute load 4.95 to 7.5 during this work (not quiet: no timing below is a baseline).
No source, test or baseline file was edited.

## What the counted number is

`best_instructions` is not a cost per scroll-script run. `bench.rs` `page()` and `steady_round()` read the process
instruction counter around `frames` steady frames and divide by `frames`: it is **instructions per steady frame** of
the page at rest (each frame `wait(REFRESH)` then `settle()`, so a UI `draw_frame`, a commit, a compositor apply and a
compose), best of 3 rounds, whole process on macOS. The script frames (where the scroller moves) are timed only.

What a steady frame does on message-scroller at HEAD (`docs --inspect message-scroller -e "bench 30" -e "counters 3"`):
0 setups, 0 bindings, layout calls/miss/measure/placed 0/0/0/0, 0 shaped, 255 chunks held / 0 recorded / 0 moved,
GPU encoded 0, uploaded 0 B, damage 0, 32 allocations (inspector) and 25 (bench), UI total p50 0.01 ms, p95 0.02 ms.
The bench at HEAD: 0.37M instructions per steady frame, steady p95 0.01 ms, commit at most 660 (cap 24, issue 646).

So the +52,905 instructions SCROLL-SPACE added are paid on a frame where no scroll offset changes. ADR-0048 s3 resolves
only "every entry whose own fields changed" and "the transform subtree of every entry whose `scroll` changed";
`CommittedSpaces::apply` (compositor/compose.rs) builds its roots only from transforms whose `scroll` differs from
`raw`, so on a steady commit its walk is empty and its cost is O(patch), about a hundred instructions, not 53K.
The ADR states its cost only per scroll commit (O(entries under the scroller), `resolve_visits`); it names no
per-frame cost at rest. **The 53K per steady frame is not the cost ADR-0048 says it buys**, and no measured number
ties it to the guarantee (1 node placed per wheel, D273 exact gates, 67 us per 10,000 resolved transforms).

## Which function

Not measured. Every sampler on this machine is unavailable: `sample <pid>` and lldb attach hang because Developer
mode is off (`DevToolsSecurity -status`: disabled; enabling it needs an admin, the owner); `xctrace` needs full Xcode
(only CommandLineTools is installed); `dtrace` needs root. Source instrumentation is out of this task's scope. So no
function is named as a measured fact. From the diff of 6c7ac438 the per-steady-frame suspects, in the order an
attribution should check them:

1. Interest band (ADR-0048 s4): chunks are recorded within 4000 px of the scroller's interest instead of culled to the
   scrollport, so the scene holds more chunks at rest (255 now; the count before is unknown) and every per-frame pass
   over held chunks or hit tables (compose, `Presented::of` table copy, damage) grows with it. This one would be the
   ADR's deliberate trade (a scroll records nothing inside the band).
2. `Pipeline::rehover_shown` (app.rs) on every new presented frame: `on_screen`, `input_state.show`, then `rehover`
   through `Frame::with_current` and hit mapping by `Frame::to_window` (layout/frame.rs), which walks scroller
   ancestors per candidate (and every ancestor when sticky entries exist).
3. `CommittedSpaces::apply` on a commit that carries transform entries every frame (thumb or moving entries): then the
   steady commit is not empty and resolves them. Check `PropertiesDelta` size on steady commits.

## Verdict on SCROLL-SPACE (+52,905, issue 909): CUT, attribution first; not blocking

- Not blocking under D114/D116: setups, unmounts and bindings per interaction did not rise; steady p95 0.01 ms against
  the 16 ms budget; allocations per frame 25 (baseline 28). 53K instructions is about 13 to 18 us at IPC 1 and 3 to
  5 us at IPC 3.5 on a 3.2 to 4 GHz core: under 0.1% of a 60 Hz frame. Nobody sees it in one frame.
- Not ACCEPT: an accept must name the payoff the cost buys, and the ADR's payoff is a per-scroll cost, not a per-frame
  cost at rest. Raising `bench.baseline.json` now would launder an unexplained steady-frame cost, and the machine was
  not quiet (load 4.95 to 7.5 against the rule of below 5). The baseline is not raised.
- Why it is worth a task: the invariant "no redraw in a steady frame, no per-row work in a long list" is a
  deterministic-count rule, and a fixed 17.5% rise in at-rest work on a list page is the shape of per-row or per-chunk
  work in a steady frame. If it scales with rows or held chunks, it is an invariant breach and blocks at RELEASE; if it
  is constant, it is energy on every animating frame (any frame that runs while a spinner or caret moves pays it).

Issue 909 is re-homed to the proposed task **STEADY-INSTR** (owner RELEASE: at RELEASE timings become the baseline,
so this must be settled first).

### Engineer brief: STEADY-INSTR

Goal: name the function that holds the +52.9K whole-process instructions per steady frame on message-scroller that
6c7ac438 added, then either remove it or prove it is the ADR-0048 s4 band and accept it with that payoff.
Lane: measurement first (port-lane review, cap 2). If the fix changes a compositor, paint or hit contract, stop and
file it as an engine-lane task (ADR-0048 owner, cap 3) with the measured function.

1. Attribution, deterministic, release build. A harness `crates/gui/tests/steady_instr_measure.rs` (`#[ignore]`,
   `--features testing`) that runs a list scroller of 10, 1,000 and 100,000 rows at rest at 960x640x2 like
   `bench.rs` `steady_round` (warm frames, then N frames one refresh apart) and reads
   `gui::instructions::Instructions` around each of: the UI `draw_frame` up to the commit, `Compositor::apply_at`,
   compose (`sources` and present), and `converge`/`rehover_shown`. Print
   `STEADY_INSTR-MEASURE <case>: draw ... apply ... compose ... converge ... chunks_held ... resolve_visits ...
   prop_entries_in_commit ...` and add the line to `tools/measures.txt`. A second case with a scroller-free page of the
   same node count shows what the scroller adds. Expected readout: the phase that holds about 50K at the docs page's
   size, and whether it grows with rows (per-row work) or with held chunks (band).
   An alternative for attribution only: the owner enables Developer mode once (`sudo DevToolsSecurity -enable`), then
   `sample` on `docs --bench message-scroller --frames=100000` names the function in a minute.
2. Fix by what step 1 finds:
   - per-row or per-ancestor walk in `rehover_shown`/`to_window` on an unchanged pointer and an unchanged committed
     scroll: skip it when the hover key differs only in frame number and the committed scroll sums are unchanged
     (keep a per-commit sum cache, as `CommittedSpaces::sums` already holds on the render thread);
   - a non-empty steady commit: do not write unchanged transform entries into `PropertiesDelta` (the cheaper
     mechanism is the existing per-entry equality check before the write), so `CommittedSpaces::apply` sees an empty
     patch;
   - the band: if the extra is per held chunk and the chunk count is bounded by the 4000 px band (independent of rows),
     ACCEPT with ADR-0048 s4 as the named payoff (a scroll inside the band records 0 chunks) and say so in a
     `decide` row.
3. Proof: `steady_instr` per frame independent of row count (10 vs 100,000 within 1%); the SCROLL-SPACE gates
   unchanged (`scroll_space_measure`, `scroll_space_resolve_measure`, `frame_slot_measure`: placed 1, offset_writes 1,
   resolve_visits as recorded); `bench.sh message-scroller` best instructions at most 320K (302,020 before
   SCROLL-SPACE, plus 13.7K field recording, plus bench noise 8% + 3000 not used up) on a quiet machine, or the ACCEPT
   row above. Raise `bench.baseline.json` then, with the bench's own fields, in the same commit.
4. Files: `crates/gui/tests/steady_instr_measure.rs` (new), `tools/measures.txt`; fix candidates
   `crates/gui/src/app.rs` (`rehover_shown`), `crates/gui/src/layout/frame.rs` (`to_window`),
   `crates/gui/src/paint.rs` (property writes), `crates/gui/src/compositor/compose.rs` (`CommittedSpaces::apply`).
   Also fix the stale `bench.rs` module comment that says each steady frame "builds, lays out and paints the whole
   page": at rest it lays out 0 nodes and records 0 chunks (DX: the reader takes the number for a full rebuild).

## Verdict on the FIELD chain (+17,843; profile recording 13,681 per frame): ACCEPT

Budget: ADR-0051 s9 (D300) and D310. D310 requires a record for every UI frame. D300 limits the UI thread to
max(2% of the frame's UI work, 3 us) added per frame, 0 allocations and 0 locks, and on a steady idle frame 0 timed ops
and 0 tally touches.
- The bench forces a UI frame each refresh, so each one writes its record, as D310 requires. 13,681 instructions per
  frame (whole process, so the off-thread worker's drain is in it) is 3.4 to 4.3 us at IPC 1 and 1.0 to 1.2 us at IPC
  3.5 on a 3.2 to 4 GHz core. The UI-thread share is under that. At the IPC such straight-line record writes run at
  (2 or more) it is within the 3 us floor.
- The exact counts hold: `field-obs/steady_idle` at fb645505 (docs/m10/measures.tsv): field_alloc 0, idle_wakeups 0,
  dropped_blocks 0, timed_ops 0, tally_touches 0, records 0. An idle window draws no frame, so it records nothing. The
  bench allocations per frame did not move (25) across ef64df68..97e3d60f.
- Payoff: D310, every frame explained in the field (the owner's choice, more detail over cost).
FIELD is accepted inside the D300 budget. Its time is enforced by `FIELD-OBS-MEASURE` (`span_cost`, App Data at or
under 25 us), not by this bench. No baseline raise for FIELD alone: the baseline moves once, with STEADY-INSTR.

## Issue 910 (HEAD did not compile alone)

Fixed by 0b802d57, which commits `crates/gui/src/mailbox.rs` with `end_can_release` (line 703) and
`order_sender_ends` (line 119). The release `docs` example built clean from HEAD 4fe8b217 with no working-tree overlay
for mailbox.rs. Resolved as fixed. This is a fact about the build, not a budget accept.

# STEADY-INSTR: attribution of issue 909 (engineer, 2026-12-10)

Method: `gui::testing::phase` (testing feature): each phase of a frame marks itself and the counter's own read cost is
taken off; `docs --bench message-scroller --phases` prints a `PHASES` line, `steady_instr_measure` prints
`STEADY_INSTR-MEASURE` lines at 10, 1,000 and 100,000 rows. HEAD 4fe8b217 + working tree.

message-scroller, instructions per steady frame (whole process, marked run 402K, unmarked bench 373K):
drop_lost 52,961 | list hook family 202K (list_user 90K, list_settle 44K, list_measure 32K, list_hook 19K, handle 13K)
| layout 47K | report 22.7K | report_late 12.2K (FIELD profile record, D333 accepted) | hook_settle 6.2K | rest < 6K each.

Named function: `focus::node_of` (called by `focus::drop_lost` once per frame). `focus::publish` stores the focusables
under `(epoch, focus_revision)` since SCROLL-SPACE 6c7ac438; `node_of` still looks them up under
`(epoch, slot_changes.end())`, never equal (measured 0 vs 43 / 803), so it walks `frame.entries()` up to the focused node
every steady frame: 82,194 vs 23,431 instr at 800 vs 40 nodes in the red test, 52,961 on the page = the +52,905 of
issue 909. Not rows: it scales with the nodes before the focused one (bounded by the realised window, 189 at any row
count).

Rows: list_1000 111,381 vs list_100000 110,759 total (0.6%, same 190 nodes, 0 recorded, 0 placed, 0 resolved): no
per-row work in a steady frame. 10 rows realise 36 nodes: 89,886.

Not the suspects: (a) the 4000 px band holds 126 chunks at 190 nodes, compose 3.9K; (b) rehover 2.6K with no pointer;
(c) apply 1.5K, resolve_visits 0 on a steady commit.

Fix: `node_of` frame_version = `(frame.epoch(), frame.focus_revision)` in focus.rs (held by POINTER-SCOPE: filed, issue
on STEADY-INSTR -> POINTER-SCOPE). Red test `crates/gui/tests/steady_instr_focus.rs`. Expected after: 373K - 53K = 320K.
Other costs filed as issues (list after-layout hook, per-frame rehover with a pointer).
