# FIELD-DELTA-MEASURE handoff (issues 925, 927, 928; D310 send cap, D300, ADR-0051; engine lane, telemetry)

## 925 (systemic): the send measure is over its cap and nondeterministic
`crates/gui-telemetry/src/measure.rs:239 a_busy_120_hz_minute_stays_within_the_cap` (run with --release) fails on
the current tree: AppData sent 5736/5934 of 7200 frames (unsent 1464/1266), and bytes vary between identical runs
(Scrolling 363,254 vs 404,104). A deterministic workload must give the same bytes every run; commit 97e3d60f claimed
every frame sent. Suspects: concurrent edits of crates/gui/src/profile/wire.rs (TIMER-SPAN), or a wall-clock / usage
field reaching the window log. Bisect by reading `git log -p` on those paths (no checkouts); then prove the cause
with a test that runs the measure twice and asserts identical bytes (red first), fix it, and judge against D310
(the share cap) and D300. If the fix is to move a budget, ask performance-dx-lead through the orchestrator.

## 927 (minor): FrameRecord.window is u16 but window ids exceed it
A window id (focus::window_id, engine unique_id) reaches 262,145 in lib tests, so app::end_profile (app.rs:1553) and
TIMER-SPAN's no-frame record write u16::MAX and two windows' records cannot be told apart. Repro:
profile/wire/turn_tests.rs `timer_span_class16_*` reads b_id = 262145. Fix: map ids to a dense per-session u16 (or
widen the field if the wire format allows; the formats are fixed by D316/D319/D320 and tools/fixtures/field/README.md,
so a format change needs the architect: ask through the orchestrator).

## 928 (minor): class 26, two paths for UI time
gui-telemetry `Head::ui_ns` (encode.rs:526) sums every UI time except shape and forgiven, so effects and bindings,
which run nested inside build/layout/timers-mail, are counted twice for the RUM LONG_TASK (window.rs:562), while gui's
`FrameRecord::ui_work_ns` (record.rs:405, `UiTime::is_work`) sums outer phases only. Make one judgement (one function
both use) with a test showing the two agree, red first.

Rules: engine lane, cap 3; red tests first; failure classes from docs/failure-classes.md that apply (26, 13, time
through gui::clock); one writer (D340); Edit/Write only; no git writes, no /tmp, no checkouts; filtered tests only;
prefix cargo with SHADCN_RS_AGENT=FIELD-DELTA-MEASURE; `tools/check.sh <paths>`; report merge paths and a
`contract-tests:` line.

## Results
(engineer appends here)

### r1, part 1 (paused on layout/engine/mod.rs, 2026-12-11)

**925, cause proven.** Two captures of the same case differ in these bytes only: the record's UI times (offsets
40..80), the attribution entries' self/max ns (@20, @24), and the window log's `cpu_us`, `resident_bytes` and
`date`. `t0_ns` also differs, but the replay overwrites it. Nothing from TIMER-SPAN or the wall-anchor commit
reaches the bytes. Times make up about 87% of a deflated blob: App Data sends 455 KB/min on real times and
62 KB/min with times zeroed. One more bit of timing noise per value adds about 78 KB/min, so a loaded host
pushes App Data past the 512 KB share (5,736/7,200 frames sent). Failure class 25: the measure's budget verdict
depended on host load.

A record read three clocks:
- the span clock (profiler);
- `Instant` in app.rs for build, layout, paint and commit;
- `clock::ticks()` in `layout/engine/attr.rs` for LayoutRun and Shape, pool threads included.

**Fix so far (D388):**
- One clock. `profile::wire::Stamp` reads the span clock, and app.rs times its phases with it. `attr`'s recording
  reads the pass's span clock, and `Carry` hands that clock to pool threads.
- Testing-only `gui::profile::set_span_clock`.
- gui-telemetry pins the window log's machine facts on the test thread (`pinned`): a 13-digit date, 4 GiB
  resident, a day of CPU.
- The measure draws times from `gui::testing::Rng` (seed 925): each clock read advances `base + below(jitter)`
  ticks. CALIBRATED is {2, 48}; FULL_ENTROPY is {1, 2^16}.
- Tests:
  - `measure::a_scripted_minute_sends_the_same_bytes_every_run`: red on the tree as found (UI times, `cpu_us`,
    `date` differed). It now passes for Idle and Scrolling.
  - `measure::a_full_entropy_minute_keeps_the_share_and_the_frames_of_interest` (new, green). The referee decoder
    reads back the sent frames. Scrolling sends 6,532 and counts 668; App Data sends 5,160 and counts 2,040. Each
    window stays within its share and keeps its window log, its profile and every detector or jank frame.
  - `a_busy_120_hz_minute_stays_within_the_cap` on CALIBRATED gives Idle 71 KB, Scrolling 310 KB and App Data
    391 KB, with 7,200/7,200 sent in each case.
- Still open:
  - The App Data determinism test fails while layout jobs run on the pool. Pool threads read the scripted clock in
    work-stealing order, and each has its own shape cache, so `Shaped` (164) and the entry counts (@12) vary. The
    count part is filed as an issue for performance-dx-lead.
  - The fix is two lines in `layout/engine/mod.rs` (`|| attr::scripted()` in the two `here` tests, testing only).
    It waits for L2-COUNTS-B's merge.
  - CALIBRATED must then be recalibrated to give App Data at least 455 KB (D388), and the quiet real-clock run
    (`FIELD_DELTA_REAL=1`) recorded in docs/m10/measures.tsv.

**927, done.** A record's `window` is the session's dense number for its window, starting at 1. `profile::pool`'s
`Out` hands the numbers out, and an entry is dropped at `window_gone`. 0 means no window. Past 65,534 windows every
later one is `u16::MAX`, flagged saturated. Resize causes use the same number. `FrameEnd` carries the salt.
Test: `profile::wire::turn_tests::a_record_names_its_window_by_its_dense_session_number`. It was red on the tree
as found ([65535, 65535]) and is now green. The class-16 test now asserts the two windows' numbers.
Note for the architect: tools/fixtures/field/README.md:59 calls `FrameRecord.window` "the OS window id". It is now
the session's number for that OS window. The bytes are unchanged.

**928, done (D389).**
- gui owns one private `outer_sum`. It backs `FrameRecord::ui_work_ns` and the new public
  `gui::profile::ui_work_ns(&[u8]) -> Option<u64>` (docs/api/gui.txt +1).
- `Head` stores `ui_work_ns`, and the `ui_ns` name filter is deleted. Window summaries and LONG_TASK read the
  stored value.
- `RULES_VERSION` 2 -> 3. field_profile.py has `UI_WORK` and `ui_total`; the turn span (`ui_total + forgiven`)
  still means the whole turn.
- field.py's conformance checks `UI_WORK` against `is_work`. It catches a broken variant: `UI_WORK + effects` makes
  it False.
- README and ADR-0051 lines updated. Fixtures regenerated; selftest-obs passes 154/154.
- Tests:
  - `encode::tests::ui_time_is_the_outer_phases_as_gui_judges_it_class_26`: red on the old `Head::ui_ns`
    (447 vs 427), now green.
  - `profile::tests::a_records_ui_time_is_one_judgement_in_memory_and_encoded` (256 seeded records).

FIELD-OBS-MEASURE is unchanged (D385 numbers): scroll_one_row 7/14, scroll_10k 568/1187, app_data 920/1840,
keystroke 4/8, steady_idle 0/0, field_alloc 0.

### r1, part 2 (after L2-COUNTS-B merged, 00b6144d)

**925, done.**
- Testing-only scripted flag. `Profiler::set_clock(Option<fn>)` marks the clock scripted, and
  `gui::profile::set_span_clock` now takes `Option<fn() -> u64>` (None means the real clock). `attr::scripted()`
  reads the flag. The two `here` tests in `layout/engine/mod.rs` (`plan_parallel`, `parallel`) keep a scripted
  pass on its own thread, as a cold frame already does. A build without `testing` never sets the flag.
- Test `layout::engine::retained::attr::tests::a_pass_leaves_the_pool_only_while_its_clock_is_scripted`: on the
  real clock the pool takes the tree; on a script it takes nothing; back on the real clock it takes the tree again.
- The App Data run-twice test is now green. It is red on the tree as found and on the pool path.
- CALIBRATED recalibrated to {base 4, jitter 256}, seed 925. The numbers are in the doc comment.

| Run (bytes per active minute) | Idle | Scrolling | App Data | Frames |
|---|---|---|---|---|
| Scripted gate, CALIBRATED | 89,174 | 386,361 | 469,082 | 7,200/7,200 sent in each case |
| Full-entropy (worst case) | — | 503,483 | 503,319 | Scrolling 6,520 sent / 680 counted; App Data 5,069 / 2,131 |
| Real clock (release, load 6.2 on 10 cores) | 32,092 | 231,176 | 453,193 | recorded, not gated |

- The calibrated App Data (469,082) is at or above the real-clock App Data (453,193), as D388 requires.
- In the full-entropy run each window stays within its share and keeps its window log, profile and detector/jank
  frames.
- The real-clock rows and the scripted rows are in docs/m10/measures.tsv.

**Issue 1018 evidence (filed, owner performance-dx-lead).** On the real clock, FIELD-OBS-MEASURE app_data run alone
three times gave timed_ops 919, 920 and 919 and shapes 7 or 8. This is the pool shape-cache placement, not this
change: that harness does not script the clock, so the new flag is false there. Every other case equals D385, and
field_alloc is 0.

**927 wording.** The README now says `FrameRecord.window` names the OS window by the session's dense number. The
present section says the same.

### r2 (review r1: Codex FAIL, Claude FAIL; findings in review-field-delta-measure-r1-findings.md)

Each IMPORTANT has a kept test that was run red on the r1 tree first.

**F1, done (D300).** The session's `Windows` table (`Vec<(salt, number)>`, pushed at a window's first record) is
gone. `Out` keeps only a counter (`last_window`, `next_window()`). The number lives with the window's own gathering:
`Field::number` for the live window and `Parked::number` for the others, swapped in `switch` like the rest. 0 means
not numbered in this session yet. `attach` and the profile turned off then on (`clear`) forget every number, so a
new session numbers its windows again. Off, or with no session, a number is not given (the id clipped, as before),
so the write.rs resize cause assigns nothing while the profile is off. `window_gone` drops the number with the
parked slot, which makes N5 moot.
- Test `profile::wire::turn_tests::a_window_first_numbered_by_its_session_allocates_nothing`: three warm windows, then
  a pool attaches. Numbering a (attach after mount) and b (a later window's first record) allocates 0 and keeps the
  number. Asked while off, c's number allocates 0 and is given to no one: on again, c is 3. Red on r1: a's first
  number allocated 1.
- Codex's whole-frame repro, run as a lib probe (not kept): first frames after attach [13, 12, 14, 13] on r1, now
  [12, 12, 14, 13, 12, 12, 12, 12]. The first frame now equals the steady one. The later 13 and 14 do not come from
  numbering, which the kept test shows allocates 0. Their source is not traced here. FIELD-OBS-MEASURE judges the
  telemetry share per interaction (on minus off), and it is 0.

**F2, done.** `field_profile.to_trace` lays out only the outer phases (UI_WORK) and the forgiven wait in sequence
(asserted against UI_WORK at import). Effects, bindings and shape take no time of their own on the UI track. Their
ops are drawn inside the phase that ran them: a binding or shape in its phase's box, a timer run or mail answer in
timers and mail, an effect in the first of build, input, timers and mail with time (its entry does not say which).
The frame slice carries `nested_us` for effects, bindings and shape.
- selftest-obs `trace: every UI box ends inside its frame slice, and render starts at its end` runs on the fixture
  trace. `trace: nested effects, bindings and shape take no time of their own on the UI track` runs on Codex's
  record (build 10 us, bindings 4, commit 1) plus effects and shape. Both checks were red on r1. Codex's repro now
  prints `frame ends 11.0 us, commit ends 11.0 us`.

**F3, done.** make.py charges each simulated op's self time once to the outer phase that ran it (`UI_BOX`, an
effect to build; timer runs and mail answers to timers and mail), and again to its nested metric (Effect, Binding,
Shape). The fixtures were regenerated with `python3 tools/field.py make-fixtures`; they are deterministic.
- selftest-obs `each frame's outer phases and nested metrics hold at least their ops' self time (F3)` reads the
  decoded records alone. It was red on r1: A frame 14 had build 24,778,162 < 24,783,346, and frames 460 and 462 had
  effects outside build, input and timers. Codex's repro now passes.

**F4, done.** The run-twice judgement is `runs_differ`. It compares the complete `sent_logs` vectors and the bytes.
`differing` and a per-key listing (blobs shown as "(a blob)") only name where runs differ. Test
`measure::the_run_twice_judgement_catches_one_changed_character_of_a_blob` is Codex's mutation (one character, same
length, same blocks). It was red on the r1 judgement.

**Nits.**
- N1: the attr pool test sets the span clock through a drop guard (`Scripted`).
- N2: `Attr::swap_window` stamps the park on the leaving recording's clock and the resume on the parked recording's
  clock. Test `attr::tests::a_parked_recording_resumes_on_its_own_clock` gives 5 ticks; on the r1 code it gave 990.
- N3: the CALIBRATED doc comment and the three scripted measures.tsv rows now say these are release numbers (debug
  Scrolling 385,652).
- N4: `span_ns` gives 0 on a timebase with no denominator and saturates only on overflow. It is used by
  `Stamp::since` and `Field::charge`. Test `profile::wire::tests::a_span_on_an_unknown_timebase_is_zero_not_the_maximum`.
- N5: moot after F1 (no table to leave behind).
- N6: `full_entropy_faults` returns faults instead of asserting. Test
  `measure::the_full_entropy_referee_catches_a_sender_that_drops_detector_frames` uses a cfg(test) broken sender
  (`window::broken::drop_detector_frames`, which leaves detector frames out but counts them unsent, so the counts
  still add up). The referee names the frames it missed. This also showed that the App Data full-entropy minute holds
  no frame of interest, so its r1 check was empty for that case. The gate now asserts the minutes hold frames of
  interest; Scrolling's do.

**Checks, r2 tree.**
- gui lib `profile::` + `layout::engine`: 222/222 plain and cold.
- gui-telemetry `measure::`: 6/6 release, plain and cold. The scripted numbers are unchanged: 89,174 / 386,361 /
  469,082.
- gui-telemetry encode/window/rum/incidents: 31/31 plain and cold.
- field_obs_measure: 6/6. The ignored measure run alone gives field_alloc 0 everywhere. app_data timed_ops is 921
  with shapes 8, which is issue 1018's pool shape-cache spread.
- selftest-obs: 157/157.
- clippy -D warnings on gui and gui-telemetry: clean.
- check.sh on the claimed paths: PASS.
- docs/api/gui.txt is not touched in r2.

### r3 (review r2: Claude PASS; Codex F1–F4 FIXED, one new IMPORTANT from the F1 fix)

**A pause renumbered a live window, done.** In r2, `Field::clear` forgot the window numbers on
`profile::enable(false)` then `enable(true)`, while the pool kept its counter, so one live window got two numbers in
one feed ([1, 2]). The r2 off path also set `window` without moving the gathering, so after a switch made while off
the live gathering (and its number) belonged to another window.

The fix:
- `clear` keeps the numbers. Only `attach` forgets them, so a new session numbers its windows again.
- Off, `Field::switch` now moves nothing: no allocation, no clock, `window` unchanged. The live gathering stays its
  window's.
- `set_on(true)` switches to the window whose code runs then (`focus::window_id`), on the normal on path.
- `window_gone` while off, on the live window, leaves the gathering to window 0 with number 0.
- Forks keep their shortcut.
- This also fixes the same mislabelling for the record numbers (`acc.last_frame`, D4) after a switch while off.

Tests:
- `profile::wire::turn_tests::a_pause_keeps_the_same_window_in_the_same_feed` (Codex's repro, with two windows):
  - a plain pause keeps [1, 2];
  - turns of b, a, b while off, then on, keep [1, 2];
  - a newly attached pool numbers b then a as [1, 2].
  It was red on the r2 tree ([3, 4] after the pause). It is green plain and cold.
- `windows_mounted_and_switched_while_off_get_no_slot`: with the profile off from the start, two windows mount and
  take turns. Five switches allocate 0 and no window gets a parked slot, so the off path allocates nothing it did
  not before.
- F1's `a_window_first_numbered_by_its_session_allocates_nothing` and `a_record_names_its_window_by_its_dense_
  session_number` are still green plain and cold.

**D300.**
- FIELD-OBS-MEASURE (ignored measure, run alone): field_alloc 0 in all five cases.
- alloc_off is identical before and after this change: steady_idle [11, 10, 10, 11], scroll_one_row
  [183, 182, 182, 183], keystroke [171, 192, 164, 195], scroll_10k [4589, 4588, 4587, 4588], app_data
  [2840, 2853, 3815, 2841].
- alloc_on equals alloc_off in every case.

**Checks.**
- gui lib `profile::`: 184/184 plain and cold.
- field_obs_measure: 6/6.
- check.sh on the claimed paths, now including docs/api/gui.txt: PASS.
- No public API change in r3.
