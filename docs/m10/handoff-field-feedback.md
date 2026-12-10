# FIELD-FEEDBACK — brief (engine lane, cap 3)

Canonical decision: **D325** (docs/decisions.tsv) and its note in ADR-0051 §3.7 ("As built (D318)" list, D325
bullet). Builds on D316, D318 (join pass on the gui-telemetry worker via `gui::profile::Joiner`), D319
(`Shows`, present flags) and D320. Issue 892 (docs/issues.tsv row 893) is the field symptom.

## Goal (user-visible)

A field frame's render-side counts (encoded, uploaded_bytes, atlas_bytes, damage_px, damage_rects, layers,
layers_kept) describe the draw of **that frame's commit**, exactly once. Today `end_profile` copies
`target.drawn()` at UI frame end. That copy is the previous draw's counts, so the work is charged to whichever
frame ends next (class 40: charged where paid, not caused). Symptom: at native startup, frame 2 has no writes,
bindings, layout or chunks, yet it reports 173 encoded, 52.1 KB uploaded, full damage and cause_bits 0, so
steady-redraw fires on a healthy app.

## Decision (D325, do not redesign)

- One owner: the compositor's draw. `end_profile` (crates/gui/src/app.rs:1485) stops copying `target.drawn()`.
  Those FrameRecord fields stay 0 at frame end.
- The render thread copies the draw's counts into the present ledger's preallocated pending entry. That entry
  is a `Copy` struct, with no allocation on the render thread. `Shows` gains `pub drawn: Option<DrawnCounts>`,
  which is `None` for a renewed or unchanged present.
- `Joiner::join` writes them into the frame only when `present.commit == frame.commit` and the present is not
  WITHOUT_UI.
- A commit superseded before drawing, or a frame never shown, keeps 0. Its work is charged once, to the commit
  that drew it.
- A compositor-only draw charges no UI frame.
- The FrameRecord wire layout is unchanged.
- Detectors:
  - steady-redraw runs at frame end on UI work only (LayoutRan or ChunksRecorded with cause_bits 0). Drop its
    Encoded clause.
  - waste's upload clause (uploaded_bytes, damage_px) moves to the join pass, after the counts are written.
  - No other detector reads these counts. Verify with grep and say so.

## Engine-lane steps (AGENTS.md)

1. Research note `docs/research-2026-12-10-field-feedback.md`. Read only the two or three closest peers on
   attributing GPU and draw cost to the frame or commit that caused it. Examples: Chromium's frame reporter /
   FrameSequenceTracker if present in references/, and Perfetto- or Tracy-style frame joins. Use `refx peers`
   first. Include file:line citations and the failure each peer hit. Keep it short.
2. Red tests first (class 40, and class 20 silence). Each must fail on the current tree:
   - Startup: frame 2 at startup is silent. It has no steady-redraw, and encoded/uploaded are not charged to a
     frame whose commit was not drawn.
   - A superseded commit (UI publishes N and then N+1 before the draw takes one) is charged once, to the
     commit actually drawn. Its counts never appear on both frames, nor on the dropped one.
   - A renewed or unchanged present (`drawn: None`) adds nothing.
   - A compositor-only draw (scroll or motion with no UI commit) charges no UI frame.
   - waste's upload clause fires in the join pass on a frame that uploads while nothing changed. It does not
     fire at frame end.
3. Extend the area's seeded generator. Use the profile or present join generator if one exists (find it).
   Otherwise extend the FIELD-DETECT join tests' seeded workload. Cover random interleavings of UI commits,
   draws, supersedes and renewals. Add a referee that sums the drawn counts per commit independently and
   checks each one lands exactly once, on the frame with that commit. Show the referee catches a deliberately
   broken variant: one that charges the counts to the frame-end frame.
4. Implement. No allocation on the render thread or the UI thread. Prove it with the existing zero-alloc field
   checks. The D300 overhead measure must still pass. Re-run it, on a quiet machine, if the present path
   changed.
5. A native live check is not required. Re-run `field_defects --resize-check` with `GUI_TELEMETRY=off`
   (the issue 892 repro) and record that frame 2 is now silent. The native observer prints the startup report.

## Rules

- Claimed for FIELD-FEEDBACK: crates/gui/src/compositor, crates/gui/src/app.rs, crates/gui/src/profile,
  crates/gui/src/window.rs, crates/gui/src/gpu, crates/gui-telemetry/src, crates/gui-telemetry/tests,
  docs/failure-classes.md, ADR-0051, docs/api. Ask the orchestrator before touching anything else.
- Edit only with file edit tools. No stash, restore, reset, branches, `/tmp` or hand-set target dirs. Prefix
  every cargo command with `SHADCN_RS_AGENT=FIELD-FEEDBACK`.
- Test only what you wrote, filtered. Run the field_detect_, field_accept_ and join tests plain and with
  `GUI_COLD_CHECK=1`. Run the FIELD-ATTR structural seeds 1–16. Never run a full suite.
- Make every fix red first, and prove it with a targeted revert of your own lines.
- No Datadog send.
- Finish with `tools/check.sh <claimed paths>` exit 0. Do not commit; the orchestrator reviews and commits.

## Report (append to this file, section "Round 1 report")

For each item, list:
- what changed;
- the test name;
- whether it fails without the fix (yes/no);
- the files touched.

Also include the research note path, the generator seeds and steps with their result, the D300 numbers, the
startup repro result, the check.sh result, and anything left open.

## Round 1 report

The field record now takes its seven render counters from the successful draw of its own commit.
The UI frame-end path records UI work. The existing frame and present wire layouts are unchanged.
The research note is `docs/research-2026-12-10-field-feedback.md`.

| Change | Test | Fails without fix | Files touched |
|---|---|---|---|
| Removed the previous draw from the field record. | `field_detect_feedback_startup_frame_two_ignores_previous_draw` | Yes. Restoring the two original assignments made frame 2 report (173, 52100) instead of (0, 0). | `gui/src/app.rs` |
| Kept steady-redraw on UI layout and recording. Moved upload waste to the exact draw join, using the physical area of that draw. A search of the production detectors found only upload waste reads any of these counters after assignment. | `steady_redraw_fires_on_work_without_cause`, `waste_fires_at_three_frames_within_a_second_or_on_a_wasted_upload`, `field_detect_feedback_charges_only_the_drawn_commit` | Yes. The original detector fired on encoded-only work and returned waste bit 32 at frame end. | `gui/src/profile/{detect.rs,tests.rs,wire.rs,wire/detectors.rs}` |
| Carried counts in the preallocated ledger entry and channel header, through the worker's retained present and into the exact commit. Renewals, unchanged presents, compositor-only draws and superseded UI commits contribute zero. | `steady_present_bookkeeping_allocates_nothing`, `field_send_b_joins_a_present_drained_before_its_ui_record`, `field_detect_feedback_charges_only_the_drawn_commit` | Yes for ownership. Replacing the exact match with coverage charged 173 to the superseded commit. | `gui/src/{profile.rs,compositor/thread.rs,compositor/present.rs,compositor/present/tests.rs}`, `gui-telemetry/src/{encode.rs,worker/join.rs,window.rs}`, `docs/api/gui.txt` |
| Counted the bytes written by glyph and icon texture uploads separately from GPU buffer uploads. Each draw starts with an empty counter. | `glyph_atlas_bytes_belong_to_the_first_draw` | Yes. Removing the glyph write's increment left the first draw at zero. | `gui/src/{scene.rs,gpu/atlas.rs,gpu/mod.rs,gpu/tests.rs,profile/record.rs}` |
| Extended FIELD-DETECT's seeded join workload with batches of UI commits, successful UI draws, compositor-only draws, renewals and unchanged presents. | `field_detect_seeded_draw_feedback_conserves_counts_by_commit` | Yes. Seed 1, commit 9 caught 1,930 encodes on each of commits 7, 8 and 9 when the equality guard was weakened. The embedded previous-draw variant is checked against the same per-commit oracle. | `gui/src/profile/wire/tests.rs` |

Rust paths in the table are relative to `crates/`. The join referee passed seeds 1–16 for 64 draw steps each and rejected previous-draw charging for every seed. The present ledger generator also checks the counter payload delivered through the channel against each draw's outcome and renewal state.

The filtered plain and `GUI_COLD_CHECK=1` runs each passed 44 GUI library tests, three worker join tests, the five-workload detector test and the gallery interaction test. These include the FIELD-ATTR structural seeds 1–16, the glyph upload test and 512 ledger sends with distinct draw counts and zero render-thread allocations.

Five fresh release processes passed D300 on 10 CPUs at one-minute loads of 4.98–5.07. App Data added 11,227–18,523 ns (0.63–1.05%). Scrolling 10k rows added 7,464–10,566 ns (0.39–0.54%). Span cost was 13–18 ns. All 25 workload measurements had zero field allocations, idle wakeups and dropped blocks. Steady idle timed zero operations and had zero tally touches.

The issue 892 repro ran on macOS with a fresh acceptance directory and telemetry off:

```sh
export SHADCN_RS_AGENT=FIELD-FEEDBACK
FIELD_ACCEPT_DIR="$(tools/bin/target-dir)/startup-$(date +%s)" GUI_DECORATIONS=server GUI_TELEMETRY=off \
  cargo run --locked -p shadcn --example field_defects -- --resize-check
```

Exit 0 on both runs. Frame 2 produced no startup steady-redraw diagnostic on either run. Both drivers observed detector bits 39 and a completed 672 px scroll (387 and 409 frames). The present-ledger referee `seeded_every_input_is_shown_by_exactly_one_present` also passed plain and cold on seeds 0–255, with 40–119 generated events per seed. Issue 892 stays open for the orchestrator's review.

The final `SHADCN_RS_AGENT=FIELD-FEEDBACK tools/check.sh` on the claimed paths and the two task documents passed (exit 0), including the public API snapshot comparison and Clippy on both touched crates. The scoreboard reported its workspace-wide engine-debt warning (20 to 30). Round 1 is uncommitted.

## Round 2 brief (orchestrator, after r1 review)

r1 review: Codex PASS (one plausible), Claude FAIL (one IMPORTANT with a run repro). Merged: FAIL. Both reviews
point at one root cause: **the counts are sampled from one draw attempt instead of being owned by the commit
until that commit is shown.** Decision (within D325, not a redesign):

> The render thread accumulates a commit's draw counts across every attempt that draws it (a failed present
> and its retry; a draw that submits nothing yet writes atlas bytes) and samples them only after the attempt's
> last GPU submission (after `end_frame`, so the final blit/overlay uploads count). The accumulated counts ride
> on the **first `Presented` present of that commit**, exactly once, and the accumulator resets. If a later
> commit is drawn before commit N is ever presented, N's accumulated counts are dropped (N is never shown, so per
> D325 it keeps 0) — count the drop in the existing dropped/telemetry counters if one fits, otherwise not at all.
> Renewals and unchanged presents still carry `None`. This mirrors how the ledger already carries a failed draw's
> inputs (`self.carried`, present.rs:513-516): inputs and counts are facts of the same attempt and move together.

Items (each red first, then a targeted revert of your own lines):

1. **IMPORTANT (Claude, class 40/20).** A commit whose first draw fails to present (VirtualFault::Timeout,
   acquire timeout, occlusion, resize-sync stale surface) is shown by the retry, but its counts reach no frame.
   Path: thread.rs:2271 (`applied.take()` consumed on the failed draw) → thread.rs:2351-2380 (Failed outcome) →
   present.rs:529 (filter drops counts) → retry has `drew = None` → join.rs:75-90 joins the retry with
   `drawn: None`. Add the reviewer's repro as a regression test (full code: Claude review below, `repro_cl` —
   public API: `VirtualWindow`, `VirtualFault::Timeout`, resize, `Feed::presents`, `Joiner`); it prints
   `frame 2: joined (present commit, encoded) = (Some(2), 0)` today and must show encoded > 0.
2. **PLAUSIBLE → run it (Codex).** Counts sampled at thread.rs:2272 before `end_frame()`; the overlay-removal blit
   (gpu/mod.rs:2235, uploads accounted at gpu/frame.rs:3432) submits after the sample. Run Codex's unit test in
   `gpu::tests` first:
   ```rust
   #[test]
   fn overlay_removal_samples_all_submitted_uploads() {
       let mut gpu = GpuRenderer::with_virtual_window((64, 64)).unwrap();
       let mut text = Glyphs::for_os();
       let scene = Scene::new((64, 64), 1.0, Some(Color::BLACK));
       let overlay = Scene::new((64, 64), 1.0, None);
       gpu.acquire(); gpu.render(&scene, &Changed::all(), &mut text);
       gpu.overlay_as_of(&overlay, 1, &mut text); gpu.end_frame();
       gpu.acquire(); gpu.render(&scene, &Changed::all(), &mut text);
       let sampled = gpu.drawn(); let presents = gpu.presents(); gpu.end_frame();
       assert_eq!(gpu.presents(), presents + 1);
       let finished = gpu.drawn();
       assert!(finished.uploaded > 0);
       assert_eq!(sampled.uploaded, finished.uploaded);
   }
   ```
   If it fails, fix by the decision above (sample after `end_frame`); if it passes, report that and keep it as a
   test only if it guards the new sampling point.
3. **PLAUSIBLE (Claude).** A UI commit applied while a grant is still owed (thread.rs:1622) is drawn in a
   WITHOUT_UI draw with `drew = Some(N)`, and detect.rs:68-71 drops its counts. Determine whether this happens
   (test). If it can: the counts follow `drew`, not the flag — a draw that drew commit N charges N. If it cannot,
   say why with the code path.
4. **Referee independence (class 11, Claude).** The ledger generator's referee at present/tests.rs:727 restates
   the implementation's filter. Rewrite its oracle to model attempts on its own (per-commit sum of counts of
   every attempt, charged to the first Presented present of that commit, dropped when a later commit presents
   first). Extend `field_detect_seeded_draw_feedback_conserves_counts_by_commit` (or a sibling) to drive the
   worker's real `Frames` queue path: several frames per present, a failed present then its retry, a present
   drained before its record, and a charged draw followed by a renewal of the **same** commit (Codex NIT —
   today `first` always advances). Show each referee catches a deliberately broken variant (drop the carried
   counts; charge both attempts separately).
5. **NIT (Claude).** Atlas bytes written in a draw that submits nothing are reset by the next `render_scene`
   (frame.rs:1997, :2177). Covered by the accumulate-until-presented rule; add the assertion to the atlas test.
6. **Issue 895 (re-homed here).** tools/field_profile.py:1336 and :1442 still count `encoded` as steady-redraw
   work. Make the tool's rule match D325's detector (UI work only). Add/adjust the tool's own test.
7. **New failure class 42** in docs/failure-classes.md: "A retry that carries only part of a failed attempt's
   facts" — question: when an attempt fails and is retried, do all the facts it produced (inputs, counts,
   timings) move to the retry? Example: this finding (inputs carried, counts dropped).

Leave as is: `DrawnCounts::window_px` pub(crate) (NIT, note only); issue 896 (image texture uploads) stays filed
for FIELD-DETECT.

Same rules as the round-1 brief (claims, Edit/Write only, `SHADCN_RS_AGENT=FIELD-FEEDBACK`, filtered tests plain
and `GUI_COLD_CHECK=1`, seeds 1–16 for every seeded referee raised to 1–64 for the new attempt model, D300 if the
render-thread path changed, zero render-thread allocation, issue-892 native repro again, `tools/check.sh` on the
claimed paths, no commit, no Datadog send). Append "Round 2 report" with the same columns.

## Round 2 report

The producer attaches a commit's accumulated work to its first showing present, either `Presented` or `Same`.
A new commit replaces an unshown predecessor's accumulator. A retry after the device is lost uses the same
accumulator. Later renewals and compositor-only draws have no UI owner. Accounting adds seven counters with
saturation and uses the window area of the latest contributing attempt. No existing loss counter describes
an unshown commit's discarded work.

| Change | Test | Fails without fix | Files touched |
|---|---|---|---|
| Retain the work of a timed-out draw through its resize retry. | `field_detect_failed_draw_charges_its_retry` | Yes. Frame 2 joined with 0 encodes on round 1 and on a targeted carry revert. It joined with 2 after the fix. | `gui/src/compositor/{thread,present}.rs`, `gui/src/profile.rs`, `gui/tests/field_feedback_retry.rs` |
| Preserve an interrupted draw across device recreation. The test draws, destroys the real GPU device at the post-draw check, then drives the normal recovery loop. | `field_detect_recovered_draw_includes_lost_device_attempt` | Yes. Omitting the early-return accumulation left 4,096 of the expected 8,192 damaged pixels. | `gui/src/compositor/{thread,present}.rs` |
| Sample after the final submission on both normal and resize-synchronized draws. | `overlay_removal_samples_all_submitted_uploads` | Yes. The supplied empty overlay presented with zero upload bytes on this Mac. Making one float dirty for the removal blit gave a measurable 4-byte upload. Moving the sample back before finish returned 0. | `gui/src/gpu/{mod,tests}.rs`, `gui/src/compositor/thread.rs` |
| Join counts for an exact commit even when a later grant is owed. | `field_detect_older_answer_draws_while_new_grant_is_owed`, `field_detect_feedback_charges_only_the_drawn_commit` | Yes for the join. The render-thread test observed commit 1 drawn with grant 2 owed and WITHOUT_UI set. Restoring the flag veto returned 0 instead of 173. | `gui/src/compositor/thread.rs`, `gui/src/profile/{detect.rs,wire/tests.rs}` |
| Build the ledger oracle from the attempt history. Exercise real worker queue ordering with several covered frames, failed attempts, early/late UI records and same-commit renewals. | `seeded_every_input_is_shown_by_exactly_one_present`, `field_detect_seeded_attempts_join_queued_frames_once` | Yes. Clearing the carry on failure lost 72,565,577 encodes on ledger seed 0. Splitting the charge across failed and showing headers left 77 of 1,011 encodes on worker seed 1. | `gui/src/compositor/present/tests.rs`, `gui-telemetry/src/worker/join.rs` |
| Include work from attempts without a command submission and attach it on the first showing Same. | `glyph_atlas_bytes_belong_to_the_first_draw`, `field_detect_same_shows_atlas_bytes_once` | Yes. An offscreen glyph wrote 300 atlas bytes. Requiring a submission lost them. An offscreen rectangle also encoded without a submission or atlas write. Restricting delivery to Presented changed joined atlas counts from [64, 0] to [0, 0]. | `gui/src/{gpu/tests.rs,profile.rs,compositor/present.rs,compositor/present/tests.rs}` |
| Use layout runs and recorded chunks for UI redraw work in both field explanations (issue 895). | `Feedback.test_encoded_only_frame` | Yes. Restoring the encoded clause reported steady redraw on the encoded-only fixture. | `tools/field_profile.py`, `tools/fixtures/field/test_feedback.py` |
| Document failure class 42, a retry carrying only part of a failed attempt's facts. | Timeout, device-loss and Same regressions above. | Documentation only. The executable regressions fail on the targeted reversions above. | `docs/failure-classes.md` |

Rust paths in the table are relative to `crates/`. Peer research is in `docs/research-2026-12-10-field-feedback.md`.
The only production detector that reads the joined counters is upload waste, which reads uploaded bytes and damage
pixels. Issue 896 remains with FIELD-DETECT. The orchestrator retains issues 892 and 895 for the verify pass.

The offline tool check `python3 tools/fixtures/field/test_feedback.py` exited 0. Its encoded-only frames produced
zero steady-redraw findings and zero records classified as UI work with zero damage.

The filtered macOS runs passed both plain and with `GUI_COLD_CHECK=1`. Each covered 31 GUI detector tests,
11 GUI acceptance tests, the public retry regression, four worker queue tests, the detector workload and gallery
interaction, both GPU regressions, and the 512-send zero-allocation ledger check. FIELD-ATTR ran structural
seeds 1–16. The attempt-history ledger referee ran seeds 1–64 with 40–119 generated events per seed and compared
all seven counters. The worker referee ran seeds 1–64 with 64 batches per seed.

The issue 892 native repro used this command on macOS:

```sh
export SHADCN_RS_AGENT=FIELD-FEEDBACK
FIELD_ACCEPT_DIR="$(tools/bin/target-dir)/startup-r2-$(date +%s)" GUI_DECORATIONS=server GUI_TELEMETRY=off \
  cargo run --locked -p shadcn --example field_defects -- --resize-check
```

Exit 0. Frame 2 emitted no startup steady-redraw diagnostic. The native driver reported detector bits 39 and a
completed 672 px scroll over 391 frames.

Five fresh release processes ran the filtered D300 measure with the one-minute load at 5.42–5.71 on 10 CPUs:

```sh
SHADCN_RS_AGENT=FIELD-FEEDBACK GUI_TELEMETRY=off cargo test -q --release --locked -p gui --features testing \
  --test field_obs_measure field_obs_measure -- --ignored --nocapture --test-threads=1
```

All five exited 0. Across 25 workloads, field allocations, idle wakes and dropped blocks were zero. Idle timed
zero operations and touched no tallies. Span cost was 13–18 ns. Scrolling 10k rows added 7,464–10,454 ns
(0.18–0.56%). App Data added 11,227–16,641 ns (0.58–1.02%).

The scoped `tools/check.sh` exited 0, including Clippy on gui and gui-telemetry and the public API snapshot
comparison. The scoreboard repeated the workspace engine-debt warning (20 to 30). The feature-enabled Clippy
check for the new integration test also passed. Round 2 is uncommitted.
