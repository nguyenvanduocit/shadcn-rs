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
