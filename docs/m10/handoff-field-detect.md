# FIELD-DETECT brief (engine lane, cap 3)

Canonical: ADR-0051 §3.7 (detectors), §4.1 (`detectors` u32 at offset 256), §4.3 and D316 (present join),
§5 (what an incident carries; gui-telemetry sends it, FIELD-SEND-B), §9 and D300/D317 (budget), §11 item 3
(class 20, 24, 26 and the new class), §14 row 6. Decisions: D298 (track, log, measure only; no replay),
D300, D316, D317.

## Goal

Each frame record says which principle the frame broke. The detector bit is set on the UI thread at frame end and
again after the frame's present is joined, so latency and missed-vblank rules see shown time. The bit drives one
perf incident per signature per session minute (FIELD-SEND-B sends it). Ordinary operation stays silent.

## Built already (FIELD-TYPES)

`crates/gui/src/profile/detect.rs` has the six rules, `History` (8 records), `Context`, `Verdict` and
`evaluate`, all `pub(crate)` and unit-tested in isolation. Nothing calls `evaluate`, so `detectors` is 0 in every
record.

## To build

1. Call `evaluate` at frame end. The ADR names `crates/gui/src/app.rs` as the call site; `profile/wire.rs`
   `end_frame` (around line 1077) is where the record is finished. Pick the one place that sees the finished record
   and its attribution entries. The per-window `History` lives with the window's profile slot (class 24: find
   frames by number and time, never by position). Zero allocation per frame (D300).
2. Re-run after the present join. Over-budget needs `missed_vblanks` and `jank`; input-latency needs
   `input_to_shown`. Both are known only once the present that shows the frame is joined (D316). Decide where the
   join happens today, then re-evaluate those rules and OR in the bits there. Stay inside D316's
   per-present member list. If the join is only on the consumer (gui-telemetry), stop and report: it is an
   architect call whether gui or gui-telemetry owns the second pass.
3. Issue 841, `Count::Remounts`. Count an instance unmounted and mounted again at the same site in one frame.
   Use a fixed, bounded per-frame set; allocation past the bound counts as a fold. The remount detector needs this.
4. Issue 853. A keystroke that reaches no app handler (the engine's own text edit in a focused text_input)
   leaves `cause_bits` 0, so steady-redraw would fire. The engine's input step must set the Input cause and open an
   op for it.
5. Gesture latency: a scroll gesture's p95 above 2 intervals + 8 ms. `ScrollGesture::latency_p95_us` is on the
   observer (FIELD-PRESENT). Set the bit on the frame that ends the gesture.
6. Failure classes in docs/failure-classes.md:
   - Class 20, detector below the noise floor: tests that every detector stays silent over the docs demos you can
     drive headless and over the layout, structure and reactive generators.
   - The new class from §11, "work charged where it was paid rather than where it was caused". Add it as class 40,
     with one red-first test showing a detector would blame the paying site.
   - Class 24 and class 26 tests per §11.
7. A seeded test per detector: drive a real window (`gui::testing`) into the condition, then check the bit. Also
   drive just below the floor and check it is silent. Steady-redraw must fire on a deliberately broken variant (a
   layout invalidation with no cause) and be silent otherwise.
8. Budget. Rerun `FIELD-OBS-MEASURE` (crates/gui/tests/field_obs_measure.rs) in release, 5 fresh processes. D300
   and D317 must still hold: field_alloc 0, App Data ≤ 25 µs and ≤ 1.5%.

## Paths

crates/gui/src/profile/detect.rs, crates/gui/src/profile/wire.rs, crates/gui/src/profile/wire/,
crates/gui/src/profile/record.rs, crates/gui/src/app.rs, crates/gui/src/component.rs (remount count only),
crates/gui/src/text/ (issue 853 only, if the input step is there), crates/gui/tests/field_obs_measure.rs,
docs/failure-classes.md, docs/adr/0051-field-data-explains-every-frame.md (as-built notes only), docs/api/gui.txt.

## Not yours

crates/gui/src/mailbox.rs and crates/shadcn/src/run.rs carry another agent's uncommitted diff. Leave them alone.
FIELD-SEND-B runs in parallel in crates/gui-telemetry.

## Rules

AGENTS.md engine lane:
- Write the failure-class tests red first.
- Prove each fix with a targeted revert of your own lines.
- Filter every test run to your own tests; no full suites.
- Edit with Edit/Write only.
- Run `SHADCN_RS_AGENT=FIELD-DETECT` on every cargo call.
- Finish with `tools/check.sh <your paths>`.

The report goes at the end of this file. Per item, give:
- what changed;
- the test name, and whether it fails without the fix;
- the files touched;
- the commands you ran and their results;
- anything left over.

## Round 1 report — stopped at item 2

Item 1 has a frame-end insertion point in `profile/wire.rs::end_frame`. It finishes the
record and has the attribution entries immediately before copying the record to the frame
and publishing the block to the pool.

For item 2, `profile/pool.rs::Feed::drain` hands the consumer the serialized frame.
`Feed::presents` separately supplies each present with its exact D316 members.
Searching the crates for `set_joined` and `set_missed` found only test callers.
In gui-telemetry, `window.rs::frames_log` passes an empty present list to
`encode::frames_blob`. There is no production joined frame here on which to run the second pass.

Only this brief was edited. Items 1–8 remain pending the decision. No implementation,
red-first test, targeted revert or budget measurement was performed.

`SHADCN_RS_AGENT=FIELD-DETECT tools/check.sh docs/m10/handoff-field-detect.md`
passed (exit 0, no touched crates). The scoreboard warned that engine debt rose from 20 to 29.

**Question for the architect.** Which crate owns joining frames to presents and updating
the over-budget and input-latency bits before incident selection? If gui owns the pass,
where should it receive the joined data after frame publication? If gui-telemetry owns
it, what detector API and task boundary should FIELD-DETECT and FIELD-SEND-B share?

## D318 signature checkpoint

D318 resolves the earlier ownership question. The worker calls the public
`gui::profile::Joiner` export. The documented signatures, Debug and Default
are in `profile/detect.rs`, `profile.rs` and `docs/api/gui.txt`.
`SHADCN_RS_AGENT=FIELD-DETECT cargo check --locked -p gui --lib` passed.
This checkpoint is for caller compilation only. `join` always returns None.
No detector integration test or budget measurement has run.

The gui-only pinned rustdoc snapshot check passed. Running
`SHADCN_RS_AGENT=FIELD-DETECT tools/check.sh crates/gui/src/profile.rs crates/gui/src/profile/detect.rs docs/api/gui.txt docs/m10/handoff-field-detect.md`
exited 1 during concurrent FIELD-SEND-B work. The workspace check reported
E0308 in `gui-telemetry/src/window.rs::take`. Filed with FIELD-SEND-B via the guard.

### Questions for the architect before implementing the joined rules

- Which field supplies the actual refresh interval? The v2 present encodes a
  vblank and a target, but `compositor/thread.rs::frame` can advance the target
  to the next vblank after an already-reserved blank. Their difference can span
  multiple intervals. For example a 32 ms difference can represent one 32 ms
  interval or two 16 ms intervals, giving different missed counts and latency floors.
- How should gui identify the click, key and text members eligible for bit 16?
  `observe::PresentInput` carries only identity and arrival. `wire::input` counts
  every routed kind and stores only the first ID. A UI key and a UI wheel with
  the same ID and timing can give identical join inputs for different required verdicts.
- What identifies the gesture-ending record, especially for compositor-only scroll?
  `compositor/present.rs::end_gesture` reports the p95 after pending work is shown.
  The resulting `Gesture` has the first input ID but no ending present or frame ID.
  `app.rs::scroll_gesture` delivers it to the observer, outside the worker join.
  Assigning bit 16 to the next UI frame could blame another interaction.

### Remount identity at a keyed control

The Tabs gallery reproduces a false remount when two distinct panels build a Card at the same named site. The instance namespace distinguishes those panels, but includes a fresh placement serial every time `show` recreates its true branch. The seeded same-frame remount then misses a genuine recurrence. May FIELD-DETECT also edit `crates/gui/src/component/control.rs` to pass the logical `(row key, occurrence)` from `Rows::mount` into the remount identity? It is the one place that has both values. The placement serial would continue to serve layout.

## Round 1 implementation report

D318 and D319 settle ownership. The worker calls gui's join rules. The ledger holds the final gesture present through latch expiry and flushes on window close. The remount identity uses the logical row key and its occurrence, as approved in this round.

| Brief item | Change and evidence | Files |
| --- | --- | --- |
| 1. Before publication | The four UI rules run on the finished record and attribution entries. Each window keeps its own fixed history. Removing publication of the bits made the seeded steady-redraw, scroll and waste tests fail. The steady-redraw test strips the cause of a real layout invalidation and compares the counter with the layout report. | `profile/wire.rs`, `profile/wire/detectors.rs`, `profile/detect.rs`, `app.rs` |
| 2. Joined rules | `Joiner` matches by commit, writes the timings and missed-vblank class, and preserves frame-end bits. An unmatched frame stays byte-identical. The oldest matching member determines the recorded latency. Only matching Click, Key and Text members can trigger bit 16. The tests cover all jank classes, mixed input kinds, an older present, an unshown frame and both sides of the latency floor. Disabling the joined bits made the join tests fail. | `profile/detect.rs`, `profile.rs`, `profile/pool.rs`, `observe.rs`, `compositor/thread.rs`, `window.rs`, `docs/api/gui.txt` |
| 3. Remounts, issue 841 | Each window remembers 32 removed logical places until frame end, consumes a match once and folds overflow at OTHER. The keyed-control step uses the logical key and occurrence across mounts. A placement serial missed the returning-key case. Matching the name alone reported a false hit on the Tabs page. The seeded branch test, returning and different row keys, and 40 removals exercise matching, reset and overflow. | `component.rs`, `component/control.rs`, `profile/wire/detectors.rs`, `profile/wire/tests.rs` |
| 4. Engine text edits, issue 853 | Key editing, IME preedit and IME commit open an Input handler op at the focused node. The filter `field_detect_engine_text_edit_has_an_input_op` checks the cause, exact op count and detector word. Removing the edit scopes failed it. | `interact.rs`, `profile/wire/tests.rs` |
| 5. Gesture latency | The feed carries the original draw interval, typed members and completed gesture in process. Present v2 stays 64 bytes. A late gesture sets flag 64 on its present. The observer receives the gesture too. Removing the hold failed `an_unphased_gesture_ends_when_the_latch_expires`. Removing flag 64 failed the threshold test. | `compositor/present.rs`, `compositor/present/tests.rs`, `compositor/thread.rs`, `profile/record.rs`, `profile/detect.rs`, `observe.rs`, `tests/shown_frames.rs`, ADR-0051 §3.7 |
| 6. Failure classes | Class 20 checks the five gui workloads, three real gallery pages, and the structure, layout and reactive generators. Class 24 checks frame numbers and timestamps across missing frames and interleaved windows. Class 26 compares published counters with the engine report. Class 40 holds the paying site constant and changes the cause. | `docs/failure-classes.md`, `profile/wire/tests.rs`, `tests/field_obs_measure.rs`, `crates/shadcn/examples/docs/motion_check.rs` |
| 7. Detector coverage | Seeded real-window edits cover uncaused layout, keyed remounts and 63/64 unchanged bindings. Two windows exercise the three-frame scroll streak. Virtual rows produce ENTERING/RESIDENT on binding, layout and paint, using a compact epoch carried with the node. Real text-input frames joined to controlled present timings exercise over-budget and input latency independently. Removing row flags failed the real-list test. | `profile/wire/tests.rs`, `layout/{mod,frame,patch,place}.rs`, `layout/engine/{mod,attr}.rs`, `paint.rs`, `profile/span.rs` |
| 8. Budget | Five fresh release+debuginfo processes passed D300 and D317 on macOS with 10 CPUs. Every process measured a 13 ns span. All 25 workload results had zero field allocations, idle wakeups and dropped blocks. The largest non-App-Data share was 0.37% on the 10k scroll workload. | `tests/field_obs_measure.rs` |

### App Data measurements

| Process | 1 min load | Timed ops | Modeled added, ns | Added share |
| --- | ---: | ---: | ---: | ---: |
| 1 | 7.23 | 919 | 11,214 | 0.26% |
| 2 | 7.29 | 920 | 11,227 | 0.68% |
| 3 | 7.29 | 920 | 11,227 | 0.62% |
| 4 | 7.29 | 921 | 11,240 | 0.62% |
| 5 | 7.29 | 920 | 11,227 | 0.61% |

### Commands and results

All cargo commands used `SHADCN_RS_AGENT=FIELD-DETECT`. Paths in the table without a crate prefix belong to gui.

- Built with `cargo test --release --locked -p gui --features testing --test field_obs_measure field_obs_measure --no-run` and ran the emitted release binary five times with `--ignored --exact field_obs_measure --nocapture --test-threads=1`. All five exited 0 and all five met the span acceptance range.
- Ran `cargo test --locked -p gui --lib <filter> -- --test-threads=1` plain and with `GUI_COLD_CHECK=1` for `field_detect_`, `class24_repeats_by_frame_and_time_not_position`, `class26_the_record_counts_what_the_report_counts`, `structural_edits_preserve_causes_across_inputs_windows_and_scopes` (seeds 1–16), `field_attr_seeded_layout_and_paint_conserve_the_edit` and `generated_reactive_steps_charge_each_effect_once_for_the_root_write`.
- The same commands passed plain and cold for `an_unphased_gesture_ends_when_the_latch_expires`, `seeded_exact_input_membership_from_the_wire`, `interleaved_ui_and_compositor_inputs_keep_their_own_present`, `a_resize_fallback_only_shows_inputs_already_in_its_canvas` and `mixed_route_bursts_allocate_nothing_on_the_render_thread`. The last-draw tests flush a closing window before checking its complete delivery stream.
- `cargo test --locked -p gui --features testing --test field_obs_measure field_detect_class20_docs_workloads` passed plain and cold. The docs example filter is `cargo test --locked -p shadcn --example docs field_detect_class20_gallery_interactions`. It exercises Tabs, Select and Accordion.
- Targeted reversions disabled frame-end bits, joined bits, the remount increment, engine edit scopes, row flags, flag 64 and the gesture hold for the unit-test build. All 12 `field_detect_` tests and the separate latch-expiry test failed their assertions (exit 101). The reversions were removed before final verification.
- Issue 881 uses a saturating multiply for physical window area in `app.rs`. Issue 882 adds `Shows::new` for worker-owned retained presents, preserving the non-exhaustive struct. The caller uses the constructor in FIELD-SEND-B's `worker/join.rs`.

The remount tests are `field_detect_seeded_remount_counts_same_frame_only`, `field_detect_keyed_rows_with_the_same_name_match_only_the_returning_key` and `field_detect_remount_overflow_is_counted_as_folded`. The other frame-end filters are `field_detect_seeded_steady_redraw_checks_real_layout`, `field_detect_class40_scroll_uses_the_cause_and_frame_number`, `field_detect_real_row_age_survives_layout_and_paint` and `field_detect_seeded_waste_uses_unchanged_outcomes`.

The join tests are `field_detect_join_classifies_misses_and_uses_window_history`, `field_detect_join_matches_commit_and_only_eligible_members`, `field_detect_unshown_and_gesture_thresholds_are_independent` and `field_detect_seeded_shown_rules_finish_real_input_frames`. After restoring the targeted reversions, all 12 detector tests and the gesture-latch filter passed plain and cold. The gallery filter passed in 1.97 s plain and 1.14 s cold. The command `cargo test --locked -p gui --features testing --test shown_frames diverted_click_is_shown_after_recovery` passed in both modes, verifying the input IDs, Click kind and draw interval across render recovery.

The guard lists issues 841, 853, 881 and 882 as fixed. FIELD-SEND-B verified its early-present retention with the new constructor. Review and commit belong to the orchestrator.

### D319 pressure question

A successful gesture present can be followed by failed draws before latch expiry. Those failures have no shown time. Publishing the held present on the first failed draw loses the gesture's final shown record. The ordered ledger can keep that record across failures up to its existing eight-slot capacity. At capacity, should it discard subsequent failed draw records with a counted drop while preserving the held record, or release the held record under D316's existing forced-eviction rule?

**Resolved by the architect.** Keep the held present and count each excess failed draw in `Feed::presents_dropped()`. The ledger remembers the sequence of the latest successful draw. The bounded queue keeps the earlier failed headers in order, and the existing whole-record drop counter accounts for each incoming failed header that has no slot.

Before the fix, `a_failed_draw_leaves_the_last_shown_gesture_present_held` delivered the successful present without its gesture, and `failed_draw_pressure_preserves_the_held_gesture_and_counts_drops` reported 0 drops instead of 3. After the fix, the public feed delivered eight records in order at latch expiry, with the gesture on sequence 1 and exactly three failures counted as dropped. Both filters passed plain and cold, as did `pending_records_stay_bounded_when_shown_never_comes`, the existing latch-expiry test and the seeded wire membership referee. The implementation and tests are in `compositor/present.rs` and `compositor/present/tests.rs`. ADR-0051 §3.7 records the pressure rule.

After the pressure change, the release binary was rebuilt and five more fresh processes passed. Loads were 6.33, 6.33, 6.33, 6.33 and 6.31 on 10 CPUs. Each span measured 13 ns. App Data added 11,227, 11,227, 11,227, 11,240 and 11,240 ns respectively (0.23%, 0.26%, 0.49%, 0.65%, 0.69%), with 920–921 timed ops. The highest share on any other workload was 0.39%. All cases had zero field allocations, idle wakeups and dropped blocks.

### Scoped verification command

```sh
SHADCN_RS_AGENT=FIELD-DETECT tools/check.sh \
  crates/gui/src/app.rs crates/gui/src/component.rs crates/gui/src/component/control.rs \
  crates/gui/src/compositor/present.rs crates/gui/src/compositor/present/tests.rs crates/gui/src/compositor/thread.rs \
  crates/gui/src/interact.rs crates/gui/src/layout/engine/attr.rs crates/gui/src/layout/engine/mod.rs \
  crates/gui/src/layout/frame.rs crates/gui/src/layout/mod.rs crates/gui/src/layout/patch.rs \
  crates/gui/src/layout/place.rs crates/gui/src/observe.rs crates/gui/src/paint.rs \
  crates/gui/src/profile.rs crates/gui/src/profile/detect.rs crates/gui/src/profile/pool.rs \
  crates/gui/src/profile/record.rs crates/gui/src/profile/span.rs crates/gui/src/profile/wire.rs \
  crates/gui/src/profile/wire/detectors.rs crates/gui/src/profile/wire/tests.rs crates/gui/src/window.rs \
  crates/gui/tests/field_obs_measure.rs crates/gui/tests/shown_frames.rs crates/shadcn/examples/docs/motion_check.rs \
  docs/api/gui.txt docs/adr/0051-field-data-explains-every-frame.md docs/failure-classes.md \
  docs/m10/handoff-field-detect.md docs/issues.tsv
```

The final scoped check passed (exit 0), including workspace compilation, gui and shadcn Clippy across all targets, formatting, API snapshots, motion and doctest checks, and scoreboard ratchets. The scoreboard reported the workspace engine-debt warning (20 to 28). FIELD-DETECT has no open guard issues. The changes are ready for review and remain uncommitted.

## Round 2

**Two wire questions.** The gui join receives only the 384-byte frame and the present's exact list. May the frame use its 56 reserved bytes for an exact bounded UI sequence representation, and how should an unrepresentable input be counted? The final flush can also have an observed gesture but no pending draw. What should identify the delivery in that case, given D319's present_seq rule and D316's prohibition against inventing a shown time?

D320 settles both questions. `Feed::drain` lends the worker the retained UI sequences alongside the forwarded record. A gesture left at window close drains through `Feed::gestures` and keeps its first input sequence. The worker-facing signatures and snapshot are in place.

| Review item | What changed | Regression test | Fails without the fix | Files |
| --- | --- | --- | --- | --- |
| 1. Sparse input membership (885) | The UI stores 128 exact IDs in a fixed array. A 516-byte trailer travels in the pool block. The forwarded bytes stop after attribution. The join checks exact membership and eligible input kind, and counts omitted IDs on joined and unshown frames. | `field_detect_r2_sparse_inputs_use_exact_ids`, `field_detect_r2_unretained_inputs_are_counted_without_guessing` | Yes. Range matching missed the 67 ms click at ID 3 and raised bit 16 for omitted ID 129. | `profile/{wire,pool,detect}.rs`, `profile.rs`, `profile/wire/tests.rs`, `tests/field_obs_measure.rs`, `shadcn/tests/field_page.rs`, `docs/api/gui.txt` |
| 2. Binding self-time | The UI work total sums disjoint outer phases. Binding, effect and shape self-times remain available for attribution. | `field_detect_r2_class26_nested_binding_time` | Yes. The original 28 ms binding produced 60,866,458 ns of counted work against the engine’s 30,527,667 ns. Restoring the duplicate charge failed the independent total again. | `profile/record.rs`, `profile/wire/tests.rs` |
| 3. Motion and timers (844) | Sampling a moving node records Animation. A due timer enters its Timer scope inside its owning window. The original timer regression now runs. | `field_detect_r2_class20_transition_ticks`, `field_detect_r2_class20_focused_caret_blink`, `a_due_timer_sets_its_frame_cause` | Yes. Removing the cause hooks produced bit 1 during a transition and while the focused caret blinked. | `layout/patch.rs`, `clock.rs`, `profile/wire.rs`, `profile/wire/tests.rs` |
| 4. Logical row identity | A control saves the removed key, occurrence and logical placement and only reuses the placement after an equality match. Each window admits up to 32 removals and clears the controls’ buffers at frame end. | `field_detect_r2_dynamic_view_pages_are_distinct`, `field_detect_r2_distinct_keys_with_shared_hash_are_distinct_places`, `field_detect_keyed_rows_with_the_same_name_match_only_the_returning_key` | Yes. Restoring the key hash set bit 4 on distinct pages and keys. The seeded collision cases check both returning and replacement keys. | `component/control.rs`, `profile/wire{.rs,/detectors.rs,/tests.rs}` |
| 5. Unmount overflow | Exhausting remount memory stops admitting identities. Each unmount is still charged at its original site. Added failure class 41. | `field_detect_r2_class41_unmount_overflow_preserves_attribution`, `field_detect_remount_overflow_preserves_main_record` | Yes. On removal of 40 Cards the reverted encoder input produced 48 folded ops in the delivered header. | `profile/wire/detectors.rs`, `profile/wire/tests.rs`, `docs/failure-classes.md` |
| 6. Vblank wait | The 50 ms rule checks measured UI, render and GPU work intervals. Waiting for display does not extend these intervals. | `field_detect_r2_on_time_24hz_frame_only_counts_work` | Yes. An on-time 24 Hz frame with 2 ms layout work returned bit 8 with the elapsed-time rule. | `profile/detect.rs`, `profile/wire/tests.rs` |
| 7. Gesture on close | The ledger returns the remaining completed gesture after the final present flush. The compositor sends it to the window’s gesture channel. The worker can test the same latency threshold with `Joiner::gesture`. | `field_detect_r2_close_reports_a_gesture_without_pending_draws`, `field_detect_unshown_and_gesture_thresholds_are_independent` | Yes. Suppressing the final event delivered zero gestures while the observer had one. The fixed case also checks exactly once and zero synthetic presents. | `compositor/{present,thread}.rs`, `compositor/present/tests.rs`, `profile/{pool,detect}.rs`, `docs/api/gui.txt` |
| 8. Epoch and wheel coverage | Clearing a window advances its row epoch. A real wheel drives a 10,000-row virtual list with a sticky header. | `field_detect_r2_frame_clear_does_not_reenter_rows`, `field_detect_r2_class20_wheel_with_sticky_header` | Yes for the epoch reset. The wheel workload was already green on the original code. Removing its Scroll cause made the test fail. | `profile/wire.rs`, `profile/wire/detectors.rs`, `profile/wire/tests.rs` |

Before production changes, the filtered red run had ten failures and one pass (the wheel workload). The targeted test-build reversions subsequently failed all twelve Round 2 tests, including the D320 overflow boundary and the wheel positive control. All reversions were removed. An additional unshown-frame assertion first reported zero truncated inputs for 129 routed keys. Counting the discarded ID at finalization corrected it.

### Round 2 verification

The `field_detect_` filter passed all 24 gui unit tests plain and with `GUI_COLD_CHECK=1`. The due-timer regression, classes 25 and 26, structural cause generator (seeds 1–16), five measure workloads' detector-silence check, latch expiry and held-present pressure filters also passed in both modes. The class-20 gallery filter passed on Tabs, Select and Accordion in both modes. The ten named `field_page` tests passed with exact filters. Its only change is the callback's ignored second argument. Guard issues 844 and 885 are resolved.

The release+debuginfo build used the Round 1 build command above. Six fresh processes ran on the 10-CPU macOS machine. D317 excluded the first (21 ns against a 13 ns minimum). The five accepted processes had zero field allocations, idle wakes and dropped blocks on all 25 workload results. Steady idle had zero timed operations and tally touches. The highest added share outside App Data was 0.43% on the 10k scroll workload.

| Process | Load | Span ns | App Data timed ops | App Data added ns | Added share |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 5.56 | 13 | 920 | 11,227 | 0.55% |
| 3 | 5.56 | 14 | 921 | 11,971 | 0.74% |
| 4 | 5.56 | 13 | 920 | 11,227 | 0.57% |
| 5 | 5.56 | 13 | 921 | 11,240 | 0.57% |
| 6 | 5.59 | 13 | 921 | 11,240 | 0.27% |

The architect accepted the final repeat below. The variation in shaped text is tracked by [FIELD-OBS issue 852](../issues.tsv#L853). Every process timed 913 other operations, including all 570 bindings. The first process had five shapes and 918 timed operations. The architect confirmed that this variation does not block sign-off. Each run met the added-time, share and allocation budgets.

| Final process | Load | Span ns | Shapes | Other timed ops | Total timed ops | App Data added ns | Added share | Field alloc / idle wakes / drops |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 1 | 5.82 | 13 | 5 | 913 | **918** | 11,201 | 0.68% | 0 / 0 / 0 |
| 2 | 5.82 | 13 | 7 | 913 | 920 | 11,227 | 0.56% | 0 / 0 / 0 |
| 3 | 5.75 | 13 | 6 | 913 | 919 | 11,214 | 0.67% | 0 / 0 / 0 |
| 4 | 5.75 | 13 | 8 | 913 | 921 | 11,240 | 0.58% | 0 / 0 / 0 |
| 5 | 5.75 | 13 | 6 | 913 | 919 | 11,214 | 0.68% | 0 / 0 / 0 |

Across the 25 final workload measurements there were zero field allocations, idle wakes and dropped blocks. The largest added share outside App Data was 0.46% (10k scroll).

The final scoped `SHADCN_RS_AGENT=FIELD-DETECT tools/check.sh` used the paths in the Round 1 command plus `crates/gui/src/clock.rs` and `crates/shadcn/tests/field_page.rs`. It passed (exit 0), including the API snapshots, workspace check, formatting and all-target Clippy. The generic-edge scan reported zero violations. The scoreboard retained its workspace engine-debt warning (20 to 29). FIELD-DETECT has no open guard issues. The changes are uncommitted for review.



