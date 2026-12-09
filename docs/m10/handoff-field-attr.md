# Handoff: FIELD-ATTR (engine lane, layout), round 1, in progress

On 2026-12-10 the first engineer (a Claude subagent) hit a usage limit partway through the implementation. Its
uncommitted work is in the tree. Continue from it and do not discard it. Nothing has been reviewed yet, and
probably no test has been run.

The previous engineer's transcript is
`~/.claude/projects/-Users-firegroup-projects-shadcn-rs/a9374fa0-d513-4622-84fa-70f76397ad1c/subagents/agent-afc5de727a47d3b66.jsonl`
(5.9 MB). Read it only with jq or grep. For example, its own notes in order:
`jq -r 'select(.type=="assistant") | .message.content[]? | select(.type=="text") | .text' <file>`. Do not resume or
message that agent.

Its last steps, in order: add a depth query to `Sites`; page switch, clear, and parked creation; page tests; the
engine attribution module (`layout/engine/attr.rs`); settle propagation; the marks type and its pushes; `Charged`
attribution on `FrameNode`; Extra's cause with pass validity; a `placing` field on LayoutTree; and it was writing
"the place_node wrapper" when it stopped. The tree may not compile: start with
`SHADCN_RS_AGENT=FIELD-ATTR cargo check -p gui --tests`.

Files it edited: layout/{binding,frame,mod,place,write}.rs, layout/engine/{api,mod}.rs, layout/engine/attr.rs (new),
profile.rs, profile/{site,span,wire}.rs, profile/wire/pages_tests.rs (new), reactive/runtime.rs, text/mod.rs.

## The brief (canonical)

Canonical:
- docs/adr/0051-field-data-explains-every-frame.md: §3 (site, cause, op, phase, outcome, spans, tally), §3.6 Pages
  (updated for D315), §4, §9 (D300), §10, §14 row 4.
- Decisions in docs/decisions.tsv: D300 (zero UI-thread allocation per steady frame, ≤ 50 µs added on App Data,
  field_alloc, idle_wakeups and dropped_blocks exactly 0), D308, D309, D315.
- The code is the source of truth (D304).

Goal: from field data alone, an agent can say, for every layout, text and paint op, which component (site) it ran
for, why (the cause that propagated to it), and whether it changed anything (unchanged = waste). diskcleaner's App
Data page had about 250 layout misses, 50 shaped and 290 chunks per frame, with no way to say why.

Scope:
1. Node sites.
2. Causes carried through layout propagation.
3. `LayoutRun`, `Shape` and `Record` spans with the `unchanged` outcome.
4. Chunk sites in paint.
5. Issue 839: the precise handler hook at engine/turn.rs.
6. Issue 840: binding sites and outcome in layout/binding.rs.
7. Issue 842 (architectural): the profile is per thread, so two windows on one UI thread share one tally. Make it
   per window.
8. D315, the gui half of the automatic page API:
   - `gui::profile::auto_page() -> AutoPage`. `AutoPage` is !Send, !Clone and Debug, and has `name(&'static str)`,
     `site(PageSite)` and `clear()`. Dropping it releases the claim; after the window is gone that is a no-op.
   - `page_site() -> PageSite`. `PageSite` is Copy, Eq, Debug and opaque.
   - `page()` and `page_clear()` set the current window's explicit page. Outside a window turn they do nothing and
     are counted.
   - Precedence, per window, recomputed on every change: the explicit page wins until `page_clear()`. Otherwise the
     live claim closest to the root wins, and the earliest claim breaks ties. When the winning claim is cleared
     there is no page; a nested claim never shows through. Otherwise there is no page.
   - A steady frame reads one Cell.
   - Tests, red first: the outer claim wins over a nested one; the explicit page wins, and clearing it falls back;
     dropping the outer claim lets the next live claim win; a cleared outer claim gives no page; two windows are
     independent; a remount keeps the right winner; a steady frame does not allocate.

Claimed paths (`python3 .claude/guard/guard.py status`):
- crates/gui/src/layout/engine/ (incl. attr.rs), layout/{patch,write,binding,mod,frame,place}.rs
- paint.rs, text/, scene.rs
- profile.rs, profile/wire.rs, profile/wire/, profile/{span,tally,site}.rs
- reactive/runtime.rs, engine/turn.rs
- docs/api/gui.txt: your lines only

FIELD-PRESENT runs in parallel. It owns compositor/, gpu/mod.rs, window.rs, observe.rs, inspect.rs,
profile/{record,pool,tests}.rs and chunk/timing.rs. Write down what you need there and report it; do not edit
those files. crates/gui/src/mailbox.rs, crates/shadcn/src/run.rs and refx.toml have uncommitted changes owned by
nobody; leave them alone.

Engine-lane rules:
- Failure-class tests first: conservation through repair and folding; class 37, a stale cause after a clean check;
  class 16, per-window accounting; plus any other class the change touches. Show each red before the code.
- Extend the layout area's seeded generator or referee. Every op the live path counts must be explained by a cause,
  and every cause must reach its op. Show that a deliberately broken variant is caught. Report the seeds.
- Keep D300. Run `cargo test -p gui --features testing --test field_obs_measure` plus `--ignored`. field_alloc,
  idle_wakeups and dropped_blocks stay 0. Report timed_ops, tally_touches and the µs added on app_data, before and
  after. If the added time passes D300's 50 µs, stop and report.
- Use filtered tests only, plain and with GUI_COLD_CHECK=1. Never run a whole crate or the workspace. Prefix every
  cargo command with SHADCN_RS_AGENT=FIELD-ATTR.
- Finish with `SHADCN_RS_AGENT=FIELD-ATTR tools/check.sh <claimed paths>`.
- Edit files with your apply_patch / file edit tool only: no sed, perl or python rewrites. No git writes, no commit,
  nothing in /tmp.

Report, briefly:
- what changed per concern;
- each test name, and whether it was red before (yes/no);
- the generator seeds and their result;
- the measure numbers before and after;
- the check.sh result;
- anything left open, filed with `guard.py issue`.

## Round 1 allocation and timing follow-up

The App Data allocation difference was in `layout::leaf::end_pass`. In a
failing measured refresh the UI counter recorded two allocations for the
Rayon cleanup broadcast with profiling off and three with it on. The pool
now registers its workers' idle cache slots during construction. The
regression `dispatched_cache_cleanup_allocates_nothing_on_the_ui_thread`
failed with three allocations before the fix and passed with zero.

Five fresh macOS release processes with the default worker count gave the
following App Data results. Every run measured 12,121 UI allocations both
off and on, zero idle wakeups and zero dropped blocks.

| Run | field_alloc | Timed ops | Tally touches | Added µs | Added share |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 0 | 920 | 1,840 | 44.160 | 1.57% |
| 2 | 0 | 919 | 1,838 | 41.355 | 0.72% |
| 3 | 0 | 920 | 1,840 | 41.400 | 2.41% |
| 4 | 0 | 919 | 1,838 | 41.355 | 0.87% |
| 5 | 0 | 921 | 1,842 | 41.445 | 1.39% |

The baseline had 609 timed ops and 1,218 touches at 27.405 µs. The tally
adds 38 LayoutRun, 6–8 Shape and 266 Record. Binding still contributes
570, Effect 38 and Handler 1. Count-only charging can preserve exact
site, cause and unchanged counts but loses per-site self and maximum time
for that kind. ADR-0051 times all four requested kinds. The timing policy
is with the performance-dx-lead under issue 868. All five runs crossed
the 40 µs revisit line, and run 3 exceeded the 2% UI-share budget.

The scoped check found FIELD-PRESENT's D316 public API snapshot difference
(issue 873). Regenerate `docs/api/gui.txt` once at the combined checkpoint.
The scoped command exited 1. Its workspace check, format, Clippy, motion,
doctests and scoreboard ratchets passed. The generic-edge scan initially
flagged worker checkout/return and the present callback. Its rerun on the
corrected sources exited 0 with zero violations. All 18 focused tests
passed plain and cold, including the attribution referee on seeds 1–16.

## D317 clock and acceptance

macOS site 20 binds the two functions in `mach/mach_time.h` in one documented
extern block. A safe `OnceLock` reads the timebase once. Spans and worker
records use raw ticks through tally aggregation. Writing a frame converts
each entry's self sum and maximum to wire nanoseconds. Binding siblings
still share the end/start reading. Frame phase times continue to use `Instant`.

Five fresh optimized macOS processes with debuginfo, one harness thread.
Start/end 1-minute loads ranged from 6.82 to 6.98 on ten CPUs. All five
met the 1.5× outlier criterion on their first run.

| Run | Span ns | App Data added ns | Added % | Timed ops | Tally touches | field_alloc |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 13 | 11,240 | 0.68 | 921 | 1,842 | 0 |
| 2 | 13 | 11,240 | 0.60 | 921 | 1,842 | 0 |
| 3 | 13 | 11,240 | 0.46 | 921 | 1,842 | 0 |
| 4 | 15 | 12,892 | 0.27 | 921 | 1,842 | 0 |
| 5 | 13 | 11,227 | 0.24 | 920 | 1,840 | 0 |

D308's prior standalone span cost was 45 ns. Here the 190 shared
boundaries cost 9–10 ns each. All five App Data frames published nine
entries at 3 ns per conversion (27 ns included in added time). Each had
38 LayoutRun, 7–8 Shape, 266 Record, 570 Binding, 38 Effect and one Handler.
Added time peaked at 0 ns for steady idle, 115 ns for one-row scroll,
54 ns for keystroke and 8,653 ns for 10k scroll. The highest 10k share
was 0.39%. All 25 case measurements reported zero added allocations,
idle wakeups and dropped blocks.

Red-first regressions: `d317_ticks_are_monotonic_across_two_threads`
(one million ordered reads), `d317_ticks_match_instant_over_ten_milliseconds`
and `d317_test_clock_converts_the_completed_tally_at_125_over_3`. All three
failed against the stopped clock / identity conversion. Two spans of one
and two ticks produced 3 and 2 instead of 125 ns total and 83 ns worst.

All 24 focused GUI tests passed plain and with `GUI_COLD_CHECK=1`, including
both sibling-boundary regressions, the panic, re-entry and out-of-order
self-time tests, two-window accounting, all seven page-claim tests, and
the allocation regression. The attribution referee accepted seeds 1–16 and
detected the deliberately dropped Record cause on every seed. Both live
frame-pool harness tests passed plain and cold. All eight ADR-0029 inventory
tests passed. Issues 839, 840, 842, 865, 866 and 868 are marked fixed.

The scoped `tools/check.sh` exited 1. The remaining failures are the
FIELD-PRESENT API snapshot (873, commit owner regenerates once) and 16
generic-edge findings in FIELD-PAGE's sidebar (877). The workspace build,
format, motion, doctests and scoreboard ratchets ran. The initial Clippy
errors in FIELD-PRESENT's shown-frame tests cleared on rerun with all GUI
targets and `-D warnings`. The display crate's Clippy check passed.

## Round 2 regressions and targeted reverts

Each test below failed before its fix. Restoring the indicated old behavior in isolation reproduced the failure.

| Concern | Regression | Observation with the fix reverted |
| --- | --- | --- |
| A1, window-owned layout recording | `nested_window_frame_preserves_outer_layout_counts` | Outer tally had 0 LayoutRuns for 1 miss. |
| A1, open spans | `nested_window_suspends_its_open_spans` | Inner window inherited one open span. The fixed outer span excludes 100 suspended ticks. |
| A2, current cause at build | `newly_visible_text_inherits_the_show_signals_cause` | Shape reported Mount for text revealed by the visible signal. |
| C1, charge consumed by paint | `repro_cl_record_cause_lost_when_an_input_lays_out_first` | Reading the reactive frame number lost the width write before Record. Added failure class 39. |
| A3, page claim depth | `outer_owner_wins_when_both_claims_share_a_component_site` | Ranking by component site selected the inner claim. |
| Equal layout answers | `equal_relayout_answers_are_unchanged_on_each_miss_path` | Compute, compute_missed and boundary each recorded 1 run and 0 unchanged for equal answers. |
| Closed window | `closing_current_windows_leaves_no_parked_slots` | Closing 32 current windows left 32 parked slots. |
| Repeated enable | `enabling_an_enabled_profile_keeps_the_page_claim` | Repeating enable(true) cleared the active page. |
| D262 edge | `compared_binding_uses_one_erased_edge_for_distinct_callers` | Restoring the generic callback failed compilation with E0308 at the second distinct caller. |
| Published child range | `nonreading_parent_inherits_the_changed_child_ranges_cause` | LayoutRun on the parent lost the reveal write. The control passes its write alongside the range, including an empty range. |
| Unchanged sibling | `unchanged_sibling_range_does_not_take_the_changed_ranges_cause` | Charging an unchanged control assigned its idle write to its sibling's reveal. The existing keyed diff supplies this decision once per commit. |

`structural_edits_preserve_causes_across_inputs_windows_and_scopes` exercises 12 edits per seed for seeds 1–16.
It checks the independent write label and kind for every recorded LayoutRun, Shape and Record, conserves their counts
against the scenario report, and checks the winning nested scope. The referee rejected each targeted revert of range
publication, Mount precedence and owner depth. Forcing the earlier dropped-Record fault also failed the referee
with Unknown in place of the visibility signal.

The 42 filtered tests passed plain and with `GUI_COLD_CHECK=1`. The nested-window regression also reproduced
the 0-for-1 failure with its fix reverted under cold checking.

### Round 2 measurements

Five fresh macOS release processes with line-table debuginfo, one-minute load 6.36–6.57 on 10 CPUs.
Minimum span cost was 13 ns. All five runs met the 1.5× outlier rule.

| Run | Span ns | App Data added ns | Added % | Timed ops | Tally touches | field_alloc |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 18 | 16,641 | 0.96 | 921 | 1,842 | 0 |
| 2 | 13 | 11,240 | 0.67 | 921 | 1,842 | 0 |
| 3 | 13 | 11,227 | 0.60 | 920 | 1,840 | 0 |
| 4 | 13 | 11,240 | 0.64 | 921 | 1,842 | 0 |
| 5 | 13 | 11,240 | 0.58 | 921 | 1,842 | 0 |

App Data recorded 38 LayoutRuns, 7–8 Shapes, 266 Records and 570 Bindings each run. Across all 25 case
measurements, field_alloc, idle_wakeups and dropped_blocks were zero. The other cases peaked at 0 ns steady idle,
161 ns one-row scroll, 75 ns keystroke and 10,512 ns (0.57%) for 10k scroll.

The final scoped `tools/check.sh` exited 1 on the FIELD-PRESENT API snapshot (873).
The commit owner regenerates `docs/api/gui.txt` once the tasks land together. Workspace check, formatting,
both crates' all-target Clippy, motion walks, doctests and scoreboard ratchets passed.
The generic-edge scan reported zero violations, including on the paths previously reported in 877.

### Scoreboard follow-up at 1161116c

The flow `reader_keeps_position_while_reply_grows_then_returns_to_tail` failed at
`flow_content.rs:57` both with FIELD-ATTR and with its changes to layout execution, placement, bindings,
workers and caching reverted. The reverted build retained the attribution module declaration and an inert
default charge on each frame node so that the unchanged paint and wire consumers compiled. The reverted
binary failed the same assertion plain and cold. The original layout edits were then restored exactly.

A diagnostic on the restored tree measured “hello” at y = 4,434 in unscrolled content space and y = 269 in
the 300 px window. The flow applies the viewport bounds to the former. Commit 72612c4c corrected the same
coordinate read in the MessageScroller helper with `gui::testing::window_bounds`. Issue 879 records the
flow repro under POST-RELEASE. The diagnostic was removed.

PERF-DX issue 827 already recorded command-filter binding counts of 132 and 129 at commit 5ab11413,
against baselines of 118 and 115. Both counts predate FIELD-ATTR. Issue 878 was superseded by 827 and 879.

On the restored tree, `python3 tools/score.py --measure --flows` exited 1. It reported 41/42 flows
both plain and cold, 379 measure cases, the same two command-filter binding regressions, and four failed
measure commands. The scoreboard reports that last count in aggregate.

D317 passed again in five fresh release processes with debuginfo, at one-minute loads of 6.18–6.28 on 10 CPUs.

| Run | Span ns | App Data added ns | Added % | Timed ops | field_alloc |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 18 | 16,831 | 0.83 | 921 | 0 |
| 2 | 13 | 11,227 | 0.68 | 920 | 0 |
| 3 | 13 | 11,227 | 0.54 | 920 | 0 |
| 4 | 13 | 11,214 | 0.69 | 919 | 0 |
| 5 | 13 | 11,227 | 0.68 | 920 | 0 |

All 25 measurements met the time budget and reported zero field allocations, idle wakeups and dropped blocks.
The 42 focused FIELD-ATTR tests passed again plain and cold. Scoped `tools/check.sh` exited 1 solely on the
FIELD-PRESENT API snapshot (873). Workspace check, formatting, Clippy, doctests and motion walks passed,
and edgescan reported zero violations.
