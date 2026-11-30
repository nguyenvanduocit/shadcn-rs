# Orchestration progress (plan docs/plan-2026-11-21.md, "Sắp xếp lại ngày 2026-11-23")

The user, 2026-11-24: "làm toàn bộ đi, chỉ dừng khi xong hết". Do every milestone M10–M17, and stop only when everything is done.

## Rules
- Shared agent rules are in /tmp/m10/rules.md.
- Two-family review per task (Codex + Claude), with models tiered by the task. Merge the two reports and verify findings against the code. At most 3 rounds.
- Commit locally at checkpoints. Do not push unless asked.
- At most about 3 Opus-class agents at once. Sonnet is extra.

## Done
- Wave 0: V0 (layout split) and B0 (baselines). Commit 1010dd0.

## Running (wave 1)
- K1 binding allocations (Opus): agent a2f4f2db4ca32d776
- ADR-0026 + ADR-0028 written (Fable ae323d9e40890b4ed, done). Review r1: Codex Astra b12426a7 FAIL (13), Fable ac37589c6893fcf7c FAIL (15). Merged decisions /tmp/m10/adr26-28-revision-r1.md, sent to author ae323d9e40890b4ed (revising). Then r2 (Codex Astra high + Fable). Author's open questions: counters, interner, focus on removal, Members after move, each+typed layout params, each source type, root poison, names, plan F2/F3 (fixed).
- M15 frame/timing bugs 1–6 (Opus): agent a7b52410c4b3049da
- V4 dist profile, Inter static, irosashi trim (Sonnet): agent abaf6c40a638d44a2

## Queue, wave 1 remainder
- K2 enum sources (after K1)
- L0 (count child measures) + L1 Chrome fixtures, then ADR-0027
- F1 registry (after the M15 list bugs)
- D1 OS boundary crate ADR-0029
- V1 AGENTS.md status, V2 cold check in CI, V3 naga shader test
- K6a: classify the 42 `use_context`
- M15:
  - list/data bugs (virtual_list: set_estimate, stale estimate, heights after sort, View sort order, layout cache key collision)
  - text-wrap pretty
  - B0 reds (toasts, shuffle, message-scroller)
  - wave C debt (§2 except 2.7/2.9/2.12, §3.3/3.4/3.7/3.8/3.13, §4, §5, §7 rest)
  - re-review of the 4 hardening branches on surviving files

## 2026-11-24 update
- V4 done (release 59.08→50.72 MB, dist 35.3 MB; build.rs runs cargo metadata — reviewer to judge). Review: Codex Sol medium 981d52ea, Sonnet aefb3627c56576855.
- K6a started (Sonnet a26a9e62dc75416b8). V1 started (Sonnet ad5ab7bb0932f5219).
- Held: V3 (gpu/ busy with M15), L0 (layout/ busy with K1).
- ADR r1 revision applied by author (Signal::new gains T: Clone + Signal::opaque; Callback::trial_safe; sample gate 4ms p99). Review r2: Codex Astra b9f170a3, Fable a59b7821f294dbbac.
- V4 r1: Codex FAIL / Sonnet PASS → fix: vendor assets + PROVENANCE test, drop build.rs, pin scss/c plain goldens (agent abaf6c40a638d44a2 fixing).
- V1 done (AGENTS.md status table). Review: Sonnet a058edaf49b91d321, Codex Sol low 6d2fb700.
- V1 done: both reviews merged (Sonnet PASS nits, Codex FAIL 5 important) — all fixed by me in AGENTS.md. Closed.
- V4 closed: r1 fixes verified by me (build.rs gone, assets vendored w/ PROVENANCE, 6 highlighter tests pass). Agent broke rule once (cat >> on own new file) — no damage.
- ADR r2: Codex Astra FAIL (13 important: signal mutation via reads, watch/effect state in trial, commit cleanup point, trial queue start, cut answer identity, frozen subtree effect order, distant pins, each-range correspondence + AccessKit bits, interner, sample bound, Callback disposed return, boxless layout, slice keep_mounted). Waiting Fable r2 (a59b7821, blocked on Bash permission).
- K6a r1: Codex FAIL / Sonnet PASS → fix sent (sidebar_menu_button → (a), user call-site, take_missing_roots, menu names, exact tests).
- M15 timing done (6 fixes, tests revert-proved; shuffle still red; toasts now pass). Review: Codex Astra 3305a72d, Opus ad9710e0107bfead7. ADR-0011/0015/0016 text update owed.
- K1 done (1 alloc/definition, per-mount cell; bench 0 SLOWER; toasts green). Review: Codex Astra 40c6b82a, Opus a1b9cf68ac149822f. Combined tree gui lib: 746 pass (checked by me). Scratch /tmp/k1-before + /Volumes/Build/k1-before-target can be deleted later.
- K1 r1: Codex FAIL / Opus PASS → fix sent (last setter unsubscribe, retained-tree panic, rebind test, cutoff contract doc, into_setting off IntoValue).
- M15 timing r1: Codex FAIL / Opus FAIL → fix sent (surface = window size + viewport, pending present retry, Lost vs Outdated, sample timing, target vblank, overlay generation, Wayland callbacks, OTP caret, follow_caret revision, ADR-0011/15/16 text).
- ADR r2 Fable FAIL (11). Merged decisions r2 → /tmp/m10/adr26-28-revision-r2.md (A: fork never commits; trial = observe, apply = live replay checked; B: trials opt-in per root, double-run detects hidden state, Signal lint, T: Clone at K4a; C: final signatures at K4a; D/E fixes). Sent to author. Next = r3 (last).
- M15 add: fix Signal<RefCell> sites (drawer 729/731, holder 661, toast swallow).
- V2 started (Sonnet a3d2fd16c17ce908f).
- 09:46 All 5 agents (ADR author, K1, M15 timing, K6a, V2) hit 429 rate limit; resumed via SendMessage with 'restore revert-proofs first'.
- K1 r1 fixes done (catch_unwind+forget() in layout pass; default into_setting; scratch deleted). Review r2: Codex Astra medium 247d6061, Sonnet a3c67195e5752ee46.
- K1 r2: Sonnet PASS / Codex FAIL (forget() loses motion paths, layer order, leaves measured_due/fields; flaky panic test). Fix sent; r3 = my own verification.
- ADR r2 revision applied (no-commit fork model). Author choices accepted (24-bit gen retire, clipboard::write(text, Port<Wrote>), Trial::run->Observation, parked drops, cfg 22/44/61). Review r3 (LAST): Codex Astra f7aa9adc, Fable a58c59e49faa0c2cd.
- ADR r3: Codex FAIL (8), Fable FAIL (6) — mostly Trial. Decision F: Trial split to ADR-0030 (proposed, M17, open problems); 0028 = fork + Check (detached) + outbox + registry; K4a API incl. clock/random lint, captured-cell lint. Final revision sent to author; I verify myself (no more review rounds).
- K6a r1 fixes done (track_caller user site, MenuFamily, exact tests, 3 more revert proofs). Review r2: Codex Sol 024364a9, Sonnet af0eb887592398b2f.
- K6a r2: Codex FAIL (menu family nesting → K6 doc; unbounded dedup → &'static), Sonnet FAIL (combobox wrappers track_caller). Final fix sent; I verify.
- ADRs FINAL (verified by me: no stale trial refs; statuses accepted/proposed). Author choices accepted: no structural undo log at K4a, queues Fresh, captured-cell lint per S8 family, parked drops. Commit 3de98e2 (ADRs+plan+README, V1 AGENTS.md, V4). Unblocked: K4a (Opus) once K1 closes; L0/L1 after K1.
- L1 (Chrome flexbox fixtures + ADR-0027) started: Fable abe148ddb96e3c423.
- K6a CLOSED: r2 fixes verified by me (cargo test -p shadcn -p primitives all green, parts_need_roots 80). Wrong-family menu nesting → K6 note.
- K1 CLOSED (verified: layout tests 70 pass isolated, fixes in place). Commit acffa19 = K1 + K6a. NOTE: don't use git stash while agents run (did once, popped clean).
- K2 started (Opus a8c5bbf33233f6959). L0 started (Sonnet a680876636de8e7ed). Running: M15 timing (Opus), L1+ADR-0027 (Fable), V2 (Sonnet).
- L1 done: 17 Chrome fixtures (crates/gui/tests/chrome_one_pass, one-pass.mjs), ADR-0027 (fill min 0; one pass for row/column; each scope API). 2 engine≠Chrome diffs: fill_in_hug_row, percent_indefinite → M15/L3. Review r1 starting.
- M15 timing r1 fixes done (11 items, all revert-proved; shuffle now 12.8KB/cycle → passes; bench 0 SLOWER). Agent used sed -i once (rule slip). Review r2 starting.
- V2 done (CI cold steps, --cold stress flag, ITERATIONS knob, oracle dyn deps + dispose, mutation-proved). Cold check finds tags_input repaint diff in callbacks.rs (2 tests) — PRE-EXISTING at 3de98e2 (verified by me) → fix in M15 before CI step lands green.
- M15 timing r2: Codex FAIL (8). Waiting Opus a9441113fbc980d9f.
- M15 timing r2: Codex FAIL 8, Opus FAIL 1 (Wayland interval locks to present cadence). Final fix sent (9 items); I verify r3.
- V2 r1: Codex FAIL (cold step red on tags_input; check_cold(false) scenarios escape), Sonnet PASS. Fix sent to V2 agent incl. root-causing tags_input.
- ADR-0027 r1: Codex FAIL 6, Fable FAIL 8. Decisions → /tmp/m10/adr27-revision-r1.md (fit slot, AtMost fills = fit, hug column memo, honest grid/stack/wrap, overlay/spacer/reverse, slot wins, component root is a box, Lay builder name, L3 per-box expectations). Sent to author abe148ddb96e3c423.
- 10:56 2nd 429 wave: M15 timing, K2, ADR-0027 author, V2, L0 all cut; resumed.
- L0 done (leaf measures -1/3 on text rows, bit-identical, bench 0 SLOWER, verdict OK). Review: starting.
- L0 r1: Codex FAIL (inline asks uncounted, prime counts dishonest, mode-change loses pair), Sonnet PASS. Final fix sent; I verify.
- ADR-0027 r1 revision applied (21 fixtures, .typed/.bugs per-box, Lay API, fit). Accepted deliberate Chrome differences (tab list 200 shared vs Chrome overflow 245). Review r2 starting.
- ADR-0027 r2: Codex FAIL 8, Fable FAIL 4. Decisions → /tmp/m10/adr27-revision-r2.md (2 measures+1 layout bound, fit freeze loop, AtMost continuous, own px = content under hug/fit, L3 format, item params leave Style, each saves slot list, spacer gapless). Sent to author. Next r3 = last.
- ADR-0027 r2 revision applied (23 fixtures, 7 .typed). Review r3 (LAST) starting.
- ADR-0027 r3: Codex FAIL 4, Fable PASS (3 text gaps). Final decisions → /tmp/m10/adr27-revision-r3.md. Author applying; I verify (no more reviews).
- M15 timing CLOSED (r3 verified by me: 151 targeted lib tests). Committed 269f8cd.
- L0 CLOSED, committed a7643a1 (hunks split from K2 in layout/mod.rs+tests.rs). V2 fix round done: tags_input cause = cold focus_within path (patch.rs ~799), regression test cold_focus_within.rs; 9 check_cold(false) sites in held files left (phases.rs 8, component/tests.rs:1134).
- 11:30 V3 started (Sonnet aa89882e). M15 list/data bugs started (Opus a31aa934). V2 commit held until cold focus_within engine fix (patch.rs, after K2).
- ADR-0027 + L1 CLOSED, committed b3485e0. Accepted author choices: column item with px>content stays hug (Chrome shrinks; recorded difference); min/max content slot costs 1 width measure.
- 11:33 D1 (ADR-0029 + OS boundary crate) started (Fable a8e815ad). K2 agent blocked on a Bash permission prompt (needs user).
- 11:37 K2 done (Opus): Run sources hover/flag, Signal, Group; theme 3 groups; converted button+StateLook (accepted, S8 rewrites anyway). Review r1: Codex Astra high ca32ee08, Fable a05f7b67. NOTE K2 saw 'gui chunk composite' shader validation panic under GUI_COLD_CHECK — check after V3 (gpu/).
- 11:40 K2 r1 Codex FAIL 6 (flag mask ignored in keep; moved handle loses reader; early table cap/global wake; group stale after panic; waiter slots never shrink; Corner::Full/ShadowStep::None subscribe). Verified #1 #3 #5 in code. Draft decision: source registrations keyed on the HANDLE (per-handle waiter list in HANDLES), not node flags. Waiting Fable.
- 11:46 Session restart: resumed V3, M15 list, Fable K2 review, D1 (429).
- 11:47 K2 r1 merged: Fable FAIL 1 (= Codex #1) + nits. Fix brief /tmp/m10/k2-fix-r1.md (A handle-owned waiter lists ... J) sent to K2 agent. USER: limit Fable in reviews (cost) → reviews use Opus at most for Claude side; skill + memory updated.
- 11:48 V3 done (contract.rs single-source consts, naga =30.0.2 dev-dep, 4 tests). Review r1: Codex Sol medium b56cf377, Sonnet a0239704. Workspace manifest broken by D1 mid-creation (gui-display tests/live.rs missing).
- 11:50 USER: out of tokens — let running agents finish (K2 fix, M15 list, D1, V3 reviews), then write a summary; launch nothing new.
- 11:51 V3 r1 Codex FAIL 5 (uniform sizes vs uploaded bytes unchecked; m4_merge PARTIAL unchecked; TILE_FIX/F_STROKE packing deps; F16 capability assumed; duplicate Slot). Fix round NOT launched (user out of tokens). Waiting Sonnet.
- 11:51 V3 r1 Sonnet PASS (nits overlap Codex: F16 cap, uniform writer literal (no repr(C) Globals), circular const check, PCLIP_VEC4S twice). Merged: FAIL — open fix list = Codex 5 + Sonnet 2,3,4. Not launched.
- 12:24 K2 r1 fixes A–J done (lib 801, bench 0 SLOWER; agent used sed -i once). Committed 56ab699; r2 review NOT run (user out of tokens).

## PAUSED 2026-11-24 (user out of tokens) — state for next session
Committed: 269f8cd+b5c50f4 M15 timing (closed) · a7643a1 L0 (closed) · b3485e0 ADR-0027+L1 (closed) · 56ab699 K2 (r1 fixes, r2 review owed) · ffe2c58 M15 list bugs (review owed) · f8ad924 V3 (r1 FAIL: Codex 5 + Sonnet nits 2-4 → fix round owed) · 964ba97 D1 gui-display + ADR-0029 proposed (review owed; open: Presented stamps, Wayland/Windows, X11 unrun, colour/headroom unused).
Uncommitted: V2 (ci.yml, testing.rs both_passes, *_alloc tests, interaction.rs, seeded.rs, reactive/tests.rs, stress --cold, ADR-0012, laid_out_alloc.rs clippy-red, untracked cold_focus_within.rs). Blocked on engine fix: cold frame focus_within (layout/patch.rs ~focused path) → also fixes 2 shadcn callbacks tags_input cold tests. 9 check_cold(false) sites left (layout/phases.rs 8, component/tests.rs:1134).
Known: shuffle stress red 77.6 KB (B0); closure owner-rebuilt handle limit (K2 A); app.rs:19 unused import on Windows.
Next: V2 engine fix+commit; reviews for K2 r2, M15 list, D1 (Codex + Opus/Sonnet, NO Fable); V3 fix round; then F1, text-wrap pretty, Signal<RefCell>/SystemTime sites, wave C debt, K3/K4a...
- 12:37 USER: 'tiếp tục toàn bộ'. Resumed: V2 finish (Opus a1e528fb: focus_within resolved before descent + 9 cold twins + laid_out_alloc clippy); V3 fix r1 sent (/tmp/m10/v3-fix-r1.md); reviews K2 r2 (Codex Astra 91239609 + Opus a25abf04), M15 list r1 (Codex Sol high a4930ca6 + Sonnet a30a6aa7), D1 r1 (Codex Astra f352d053 + Opus).
- 12:37 M15 list r1 Sonnet PASS (nits: superseded sorts not cancelled; moved_to stale-snapshot guard; -0.0/NaN key miss only). Waiting Codex.
- 12:38 D1 r1 Codex FAIL 8 (macOS26 selector at startup; wake under FEEDS lock; failed link start recorded ok; link leak per reconnect; X11 failed probe = removals + RandR1.3; X11 ignores given handle; output change keeps old deadlines; synthesized ticks keep old interval). Waiting Opus.
- 12:39 M15 list r1 merged: Codex FAIL 4 (anchor lost on reorder, focus dropped, superseded sorts unbounded, UI stall on apply) + moved_to across splices. Fix brief /tmp/m10/m15list-fix-r1.md — send to a31aa934 when an Opus slot frees.
- 12:39 K2 r2 Codex FAIL 3 (hidden child own-hover registration → wake loop on release; 2 mounts = 2 trackers (first private + hub); Convert reading signals differs by mount order). Waiting Opus r2.
- 12:42 K2 r2 merged: Codex FAIL 3 (verified #1 path), Opus PASS nits. Fix r2 (last) /tmp/m10/k2-fix-r2.md sent to K2 agent.
- 12:42 D1 r1 merged: Codex FAIL 8, Opus PASS (nits = Codex 2,3,4,8-ish). Fix r1 /tmp/m10/d1-fix-r1.md → fresh Opus agent (not Fable: cost).
- 13:10 V3 fix r1 done (8 items, revert-proved, bench 0 SLOWER; verdict not run: build broken by D1 fix in window.rs). Review r2: Codex Sol medium + Sonnet.
- 13:12 V3 r2 Sonnet PASS (nits: texture sample type/sampler not reflected; storage min_binding_size None; literal word indices). Waiting Codex.
- 13:12 V3 r2: Codex FAIL 5 (M4 stride expr, flag pair OR, member types, dynamic offset, features from source), Sonnet PASS. Fix r2 (LAST) /tmp/m10/v3-fix-r2.md sent.
- 13:22 D1 fix r1 done (9 items; 11 unsafe blocks + 1 decl; macOS 11 min; X11 unrun). Review r2: Codex Astra high + Sonnet (Opus slots full). M15 list fix r1 sent to a31aa934.
- 13:26 D1 r2 Codex FAIL 7 (in-flight frame keeps old deadline; X11 no-listener never re-probes; generation stamped at publish not read; failed set_callback leaks link; no NSScreenColorSpaceDidChange; X11 default conn drops screen no.; Script::change closure under mutex) + nit (display wake test bypasses dispatch). Waiting Sonnet.
- 13:26 D1 r2 merged: Codex FAIL 7, Sonnet PASS. Fix r2 (LAST) /tmp/m10/d1-fix-r2.md sent to a5188471.
- 13:33 K2 CLOSED: r2 fixes verified by me; committed de6df25 (patch.rs hunks 1-2 only; V2's focus hunks left).
  NOTE: de6df25 also carries V2's focus_at edits in interact.rs (mixed in the same file); V2's commit completes them.
- 13:36 V3 CLOSED: r2 fixes verified (97 pass), verdict at baseline; committed a1b57aa incl. Cargo.lock (has D1 x11-dl too).
- 13:37 V2 finish done: focus_at resolved once in sync_focus; 8 phases.rs twins; cold ws green except doctest artifact. Committed 1c176f5. Review of focus fix next (r2).
- 13:37 V2 r2 review: Codex Astra a7a19d4c + Opus af2c472f. M15 K4a-lint sites (Signal<RefCell>, SystemTime) started: Sonnet a9127f31.
- 13:39 V2 r2 Codex FAIL 2 (moved focused field: path change not a settle reason → stale highlight first frame; place.rs scroll focus child cache ignores focus_at). Waiting Opus.
- 13:44 V2 r2 merged: Codex FAIL 2 + Opus FAIL 1 (place uses pre-pass path → virtual list loses focus on unkeyed insert). Fix r2 /tmp/m10/v2-fix-r2.md sent to a1e528fb.
- 13:53 D1 last fix round verified; committed 0dae810. ADR-0029 still 'proposed' pending a Codex check of the unsafe diff (plan: every unsafe change gets Codex).
- 13:55 D1 CLOSED: unsafe check fix by me (payload forget + sites pin); ADR-0029 accepted under delegation. K4a lint sites done (Sonnet): gui::wall new module, Signal::update_quiet for Keyed (CHECK), verdict at baseline.
- 13:56 K4a-lint review r1: Codex Sol high 964bc3fb + Sonnet a7f0f00a (questions: update_quiet escape hatch, wall vs clock). text-wrap pretty fix started (Opus ab552754).
- 13:58 K4a-lint r1 Sonnet PASS (nits: 2 overlay tests not real fail-without; update_quiet hole; wall vs clock; Keyed memo better as engine_local). Waiting Codex.
- 14:00 K4a-lint r1 merged: Codex FAIL 3 (update_quiet leaks cold mutations; Keyed lost batching; wall escapes scripted clock/cold snapshot). Fix r1 /tmp/m10/k4alint-fix-r1.md sent.
- 14:00 M15 list fix r1 committed. Review r2: Codex Sol high + Sonnet.
- 14:03 M15 list r2 Codex FAIL 5 (splice during sort fallback by position; loan id = shape → stale loan restores old height; cancellation skips id sort+height remap, Views drop; rejected result freed on UI thread; reorder drops bottom alignment). Waiting Sonnet.
- 14:04 M15 list r2 merged: Codex FAIL 5, Sonnet PASS nits. Fix r2 (LAST) /tmp/m10/m15list-fix-r2.md sent.
- 14:23 K4a-lint fix r1 committed 9f3a03e. Review r2: Codex Sol high + Sonnet.
- 14:23 pretty fix done & committed 2918434. Review r1: Codex Sol high + Sonnet.
- 14:23 Codex Astra re-review of the 4 wave C hardening branches started (7b8d07f5).
- 14:24 K4a-lint r2 Sonnet PASS (nits: MEMOS Shared skip keyed to cold not any fork → Trial/M17; wall_time can step back; Keyed without owner leaks). Waiting Codex.
- 14:25 K4a-lint r2 merged: Codex FAIL 4 (wall frozen between frames; Scenario inherits date; memo Shared cold-skip diverges; drop under MEMOS borrow). Fix r2 (LAST) sent.
- 14:25 pretty r1 Sonnet FAIL 1 (search re-breaks whole paragraph per step; fix via BreakLines revert_to at line from) + nits (pin parley =0.13.0, RTL/balance/clamp tests, ADR balance note). Waiting Codex.
- 14:26 Wave C re-review: all 4 FAIL, 7 new + nearly all §2–§5 still open → /tmp/m10/wavec-rereview.md. (b) holder items added to K4a agent; (a)(c)(d) queued as wave C debt agents.
- 14:27 Wave C debt (d) GPU clip tree started (Opus acd16658). Queue: (a) cold/scroll after V2; (c) text field after pretty.
- 14:27 pretty r1 merged: Codex FAIL 2 (shared suffix width can't express 3/3/2/2; O(steps×lines)), Sonnet FAIL 1 (same perf). Fix r1 /tmp/m10/pretty-fix-r1.md: window DP + per-line widths + revert_to + parley pin.
- 14:32 V2 fix r2 done & committed 1b5983b; 2 of 3 tests pass without their fix (covered by existing code); my verification pending (pretty mid-edit breaks build). Agent used sed once.
- 14:32 Wave C debt (a) cold check & scroll started (Opus acad7826).
- 14:36 M15 list CLOSED (verified list:: 47, extent_alloc 5) 606e893. V2 CLOSED (verified cold_focus_within 4 + interaction under cold).
  correction: V2 cold-mode rerun blocked by in-progress clip edits; non-cold cold_focus_within 4/4 pass; cold verify still owed.
- 14:59 K4a-lint CLOSED (verified) d3e4e0f. (b) holder re-review items included.
  note: K4a's app.rs edits (end_frame, script_fresh) landed inside 1b5983b (V2 commit, same file).
- 16:35 3rd 429 wave: pretty, clip tree, cold/scroll cut; resumed.
- 16:38 Clip tree (d): root alloc fix + §5.1,5.2,5.4,5.5,5.6,5.9,5.10 done (verdict at baseline, bench 0 SLOWER); §5.3/§5.7 sent back to same agent. Commit after cold/scroll (shared files).
- 16:39 pretty fix r1 committed. Review r2: Codex Sol high + Sonnet.
- 16:39 F1 registry started (Opus ada43bf8).
- 16:42 pretty r2: Codex FAIL 3 (forced-break segments; hanging-space width mismatch; quadratic candidates), Sonnet PASS nits. Fix r2 (LAST) sent.
- 17:04 wave C (a) cold/scroll: agent done (§2 minus 2.7/2.9/2.12 + 2 new). Reviews r1 launched (Codex + Opus).
- 17:04 wave C (d) clip tree: §5.3 (depth stop) + §5.7 done; declined depends (reasoned). Reviews r1 launched (Codex Astra + Opus).
- 17:07 Codex r1: (a) FAIL 7, (d) FAIL 6 — saved wavec-{a,d}-codex-r1.md; waiting Opus reviews.
- 17:09 (a) Opus r1 FAIL 2 (fling dies at re-window — regression; depends drops output clip). Fix r1 sent (A jump/rebase split, B one holder, C one edge rule, D delta cost, E structure in depends, F culling space, G nits).
- NOTE for F1 review: ScrollHandle changed Rc→Copy id owned by its scope (scroll.rs, engine.rs ForkSlab) — a handle made in a short-lived scope and passed out becomes inert silently (Opus OOS on (a)).
- 17:13 (d) Opus r1 FAIL 2 (§5.7 partial: moving layer re-keys per frame w/ allocs; no hit-vs-paint readback test). Fix r1 sent (1 contract, 2 O in content key, 3 one coverage space, 4 exact elision, 5 layer-relative keys).
- 18:10 pretty r2 CLOSED: verified text:: 174 + cold 174; committed. Open: message-scroller bench +12.4% instr/steady frame — re-bench after (a)/(d)/F1 land (agent instrumented: not pretty's path). RTL Latin keeps greedy (ADR-0005).
- 18:33 (a) fix r1 done (A–G, tests). bench message-scroller +12% persists in tree (both agents point at F1 ScrollHandle/ForkSlab). Reviews r2 launched.
- 18:38 (a) r2: Codex FAIL 5, Opus FAIL 2 (jump/rebase by call site wrong both ways; G partial). Fix r2 (LAST) sent: explicit Move kind, gesture-long generation w/ input sequence, precise edge intent at decision time, one owner all builds, empty intersection.
- 18:43 (d) fix r1 done (1–5; 6 skipped w/ reason; bench 0 SLOWER — note clip agent's full bench clean). Reviews r2 launched.
- 18:49 (d) r2: Codex FAIL 5, Opus FAIL 2 (own-grid layer invalidation not from key_in's read set). Fix r2 (LAST) sent: read-set invalidation, contract on every change, analytic scale, hit via layer texel grid, nits.
- 19:25 F1 done (unique_id, ForkSlab handles, mailbox fork-silent, process_state lint; msg-scroller regression was F1's, fixed; loud dead handles). Menus test fail → sent to (a) agent (layer.rs owners/tab_owners). F1 reviews r1 launched (Codex Astra + Opus).
- 19:31 F1 r1: Codex FAIL 9, Opus FAIL 3. Fix r1 sent (!Send handles, retire fork ids, select scope-owned/no cycle, Views fork-silent + drop order, no closure under borrow, O(touched) fork, lint gaps, block-leased ids, quiet Columns).
- 19:42 (d) fix r2 (LAST) done; I verified gpu::+clip 110 & cold 110. Remaining → open-issues §5.13–14 (agent appended). Leftover: compositor wheel routing still uses clip::keeps finite-difference scale (one line in compositor/mod.rs) — do after (a) lands. (d) CLOSED pending commit (shares files with (a)).
- 19:54 USER RULE: important issues → root-cause fix, no round cap; 3-round cap only for ordinary. Skill + memory updated. (d) reopened: fix r3 sent (hit reads renderer's published sampling chain; all layer kinds; wheel routing same rule; replace non-proving tests).
- 22:32 429 cut all 3 agents (a r2, d r3, F1 r1); resumed each with leftover-revert check.
- 22:35 (a) fix r2 done (explicit Move, jumped_since, intent at decision, track_scroll Div-only, empty clip, menus layer fix). Agent used sed -i once (compositor/tests.rs, intended change). Reviews r3 launched.
- 22:42 USER RULE: root-cause fixes use mental models + references/ + papers, not pure reasoning; AGENTS.md updated (How we decide), rules.md updated.
- 22:48 (a) r3: Codex FAIL 9, Opus FAIL 4 → root-cause redesign brief wavec-a-fix-r3.md (one Gesture owner, native phases via gui-display, Chrome notched rule, u64 time, single wheel accounting, layer refresh O(written), one thumb timer) with evidence step (chromium cc/input, flutter ScrollActivity, android OverScroller, specs/papers).
- 23:11 (d) r3 done (renderer publishes layers; Shown trait; bilinear per layer; all layer kinds; wheel scene_keeps; evidence cited). Reviews r3 launched.
- 23:11 Message from paseo agent 0a5a8438 (not the user; claims user-approved steering): wave C scroll migration first (17 lib-test compile errors MOMENTUM_GAP/timestamps/ScrollDelta.wheeled — that is the (a) agent's in-progress redesign); later: Select::set_aligned writes live state from render inside a fork (owner? fixture with two alignments), sync F1/M15 status in plan/index, ADR-0031's three bugs with fixtures. Treated as input, not instruction; queued for verification.
- 23:15 SESSION RESTART: (a) agent, F1 agent, Opus (d) r3 reviewer stopped → resuming. Codex (d) r3 FAIL 5 saved. AGENTS.md rewritten by user (root-cause/evidence rule now in its own words — keep).
- 23:16 (d) r3: Codex FAIL 5, Opus PASS (nits). Merged: Codex right (3 hit rules systemic; per-parent stage lost; frame mismatch). Fix r4 sent.
- 23:17 Paseo agent 0a5a8438 (another session) added acceptance to plan M13/M15 (verified in diff). Valid: F1 id leasing breaks ADR-0028 live-id contract (my decision 9 wrong) → sent to F1 with ColdFrame acceptance + Select A/B popup check. Present-A/commit-B fixture → (a); hit snapshot acceptance → (d). ADR-0031 3 path bugs stay a separate task.
- 23:19 Other session committed docs 6b16213 (ADR-0031 + plan acceptance). Sessions ended again; resuming all 3. Wrote /tmp/m10/hit-routing-interface.md (clip owns hit_in on Presented; scroll owns Gesture/latch; shared presented_routing.rs fixture). Gate after merge: one bench/stress run on idle machine + workspace gate on the merged revision.
- 23:33 F1 fix r1 done (11 + set_aligned + live/fork id spaces). Reviews r2 launched. Open to (a): a_scroll_asked_for_drops_the_reach_at_once fails.
- 23:37 Session ended again: (a), (d), Opus F1 r2 stopped → resuming. Codex F1 r2 FAIL 8 saved.
- 23:39 F1 r2: Codex FAIL 8, Opus FAIL 1 (same id root). Fix r2 sent: fork-only id block, loan ids CAS by holder, disposal permanent, no shared-buffer growth in fork, exhausted gens stay retired, lint Rc<dyn>/_X.
- 23:41 (a) r3 redesign done (WheelGesture owner, native phases via gui-display NSEvent monitor sites 13–15, u64 ns ordering, single jumped_after rule, step counts, layer O(written), one timer; evidence Chromium/WebKit/Flutter/GTK/KWin/Lamport). Sent back to close admitted important gap (frame/physics f32 time) before review r4.
- 00:00 F1 fix r2 done. Reviews r3 launched.
- 00:01 (a) redesign + u64 time complete. Reviews r4 launched (incl. gui-display unsafe sites 13–15).
- 00:03 F1 r3 Codex FAIL 7 saved; waiting Opus.
- 00:04 SESSION RESTART again: resuming clip agent, Opus F1 r3, Opus (a) r4. Codex (a) r4 FAIL 8 saved.
- 00:05 F1 r3: Codex FAIL 7, Opus FAIL 1. Fix r3 sent (reorder_with one transaction + notes per loan + bound; one id source for holdable ids; Fork entries holding Rc<Cell>; lint by path + policy texts; Views lifetimes).
- 00:06 (a) r4: Codex FAIL 8, Opus PASS (partial). Fix r4 sent (build non-macOS, jump rule both sides of commit, raw intent clamp at apply, ack-cleared steps, native pairing by identity, begin w/o target stops fling, replay = live dispatch, indexed target lookup). compositor/tests.rs:1017 compile break first.
- 00:30 F1 fix r3 done (A–E). Reviews r4 launched. Two failing scroll/list tests flagged to scroll agent.
- 00:33 F1 r4 Codex FAIL 6 saved; waiting Opus.
- 00:36 F1 r4: Codex FAIL 6, Opus FAIL 2. Fix r4 sent (cursors outside fork registry; one generation rule; loan belongs to holder; commit validates all read state; no callbacks in a fork).
- 00:38 (d) fix r4 + snapshot gaps done. Reviews r4 launched.
- 00:41 Session ended again: resuming scroll, F1, Opus (d) r4. Codex (d) r4 FAIL 6 saved.
- 00:45 (d) r4: Codex FAIL 6, Opus PASS (nits N1 two hit rules, N2 property copy). Fix r5 sent (identity through dispatch; snapshot on presentation feedback, never evicted by failed presents; delete chain_keeps; O(changed) properties; bottom-up sampling).
- 00:46 (a) fix r4 done (9 decisions). Reviews r5 launched.
- 00:50 Session ended again: resuming clip (r5), F1 (r4), Opus (a) r5. Codex (a) r5 FAIL 8 saved.
- 00:51 (a) r5: Codex FAIL 8, Opus FAIL 1. Fix r5 sent (origin stamp end-to-end via current-input context; one HLC for generations and stamps; targetless Began keeps identity; render-thread held lookup + running-sum owed; native pairing exact or direct capture).
- 08:17 F1 fix r4 done (RC1–5 + Held + GONE). Review r5 launched. Note: list wheel hang + message_scroller fail attributed to scroll WIP.
- 08:20 (d) fix r5 done (identity key+owner, kept/OnScreen at vblank, one hit rule incl frame 0, PropDelta catch_up, texel cache, devtools timeout). Review r5 launched.
- 08:24 F1 r5 review: Codex FAIL 4, Opus FAIL 1. Fix r5 sent (one slot rule + forking() for all arenas; one callback gate; reorder takes Seen first; no outside effect in Drop during fork; app cold-check signal-id test).
- 08:27 (d) r5 review: Codex FAIL 6, Opus FAIL 1. Fix r6 sent (append-only presentation timeline + Seen type; rehover on presentation; named devtools positive match + scheduled timeout; NodeIndex for click/hover).
- 08:48 (a) fix r5 done (A–E + hang root cause: HLC ns stamps → speed guard MIN_DELTA; LOGICAL rolled back with fork — accepted). Review r6 launched.
- 08:58 (a) r6 review: Codex FAIL 9, Opus FAIL 1. Fix r6 sent (stamp in the input type, held things keep cause; LWW register by HLC; clock never backward; direct native capture; compose-kept held index + bounded owed).
- 08:59 F1 fix r5 done (Generations two spaces; call_out gate; ReadSet first; when_live drop). Review r6 launched.
- 09:13 F1 r6 review: Codex FAIL 7, Opus PASS (nits = same holes). Fix r6 sent (gate at dispatch + lint; suspension = no fork, fork-only slot region; live Drop in fork → when_live; per-action catch_unwind; focus in ReadSet; memo overlay).
- 09:19 (d) fix r6 done (timeline, typed Shown/Seen, rehover on present, devtools positive match + timer, NodeIndex). Review r6 launched.
- 09:39 (d) r6 review: Codex FAIL 7, Opus FAIL 1 (=Codex 3). Fix r7 sent (hit-only commits reach timeline; one Presented builder; hover timer at present_at; id notifications + true memory bound; per-frame precompute + spatial pre-reject; Gone never a hit + time retention; identity at publish).
- 09:57 F1 fix r6 done (dispatch gate + lint; fork-only regions + shadows; dropped(); per-action catch_unwind; focus ReadSet; Layered memo). Review r7 launched.
- 09:58 (a) fix r6 done (input time in API, lww, script physical-only, tap_scrolls direct capture, compose index, owed cap 64). Conflict: clock set-back test vs clip timeline assert → decided present_at in HLC domain (clip agent). Review r7 launched.
- 10:57 Claude agents rate-limited until 13:30. Committee (Codex) answered: switch scroll ordering to causal (UI observation cut via grant protocol), saved /tmp/m10/committee-scroll-codex.md; Opus member pending. F1 r7 Codex FAIL 6 saved; Opus pending. Clip fork RC5/N1/N4 done; clip main agent stopped mid RC1 revert-proof. Cron 13:33 resumes all.
- 11:02 Committee converged (Codex + Opus): scroll ordering → causal (cc synced offset) + platform-sequence cut; decision C accepted under delegation; redesign brief /tmp/m10/wavec-a-fix-r7.md + ADR-0032 sent to scroll agent.
- 11:09 F1 r7 review: Codex FAIL 6, Opus FAIL 1. Fix r7 sent (one engine-owned suspension depth for every piece; handles !Send or runtime id; panic guards for mailbox/loan; explicit fork answers per dispatch site; lint widened).
- 11:58 (d) fix r7 done (admission !owed, Presented::of, converge timer, Seen ids + bound, hit index, Gone dropped + RETAIN 250ms, identity at publish). Review r7 launched.
- 12:56 F1 fix r7 done (engine-owned suspension depth with Entry suspend/resume; !Send handles + OwnerId with ThreadId; mailbox/loan unwind guards; InFork per site; closure lint across crates). Clip r7 Codex FAIL 5. Claude agents rate-limited until 13:00 (scroll agent mid redesign, clip Opus review mid).
- 12:59 F1 r8 Codex FAIL 4 (3 are suspension). Idea to weigh after Opus: remove suspension entirely — first touch of a Shared piece in a fork aborts the fork, init runs live after rollback, check reruns.
- 13:11 F1 r8: Codex FAIL 4, Opus FAIL 2; both support deleting suspension → fix r8 sent (doom-and-rerun on first Shared touch; Interaction ids via unique_id; reorder refusal returns tree; lint widened).
- 13:17 (d) r7: Codex FAIL 5, Opus FAIL 2. Fix r8 sent (hover pure f(position, shown frame) + render-thread change signal; map events in the routed frame's trees; R-tree/STR per space + space index; nits).
- 13:25 (a) redesign r7 done (ADR-0032, outbox, cut, I1–I7, slice passes; -1926/+1772). Review r8 launched.
- 13:35 (a) r8 review: Codex FAIL 6, Opus FAIL 2 (design sound). Fix r8 sent (grant cuts; UI merges input by platform seq; log takes/grants/aborts; anchor absorbs added at every list write; provenance per kind + clamp-accepted prediction; keyed runs).

## 2026-11-25 ~07:10
- Archived 73 finished paseo Codex agents (kept this session de7481cc).
- Disk freed (46G on /). Resumed scroll acad782, F1 ada43bf, clip acd1665 to finish round 8; then review round 9 with PoC brief.
- F1 round 8 done: cold gui lib 1092 pass. Review r9 launched (Codex bb96dd6b + Opus), brief f1-review-r9-brief.md (PoC rule).
- F1 r9 FAIL: Codex 6 run PoCs (fork txn ordering: begin not panic-safe, doom marked after init, verdict before drain, undo not to uninit, live-init retry, mutable Shared WINDOW_OPTIONS) + Opus process_state staleness. Fix r9 sent (f1-fix-r9.md).
- Clip r8 done (387 pass plain+cold; hover wakes 120→12). Review r9 launched: Codex 92a7e042 + Opus.
- Scroll r8 done (433 pass plain+cold). Review r9 launched: Codex f82e9219 + Opus. Tap address-reuse fix kept without PoC (defensive in unsafe boundary).
- F1 fix r9 running.
- Scroll r9 FAIL: remount takes old wheel (PoC), commit quadratic in sparse runs (measured), replay Follow pairs by count (both reviewers). Fix r9 sent (wavec-a-fix-r9.md).
- Clip r9 FAIL: hover wake fixed at admission (both, PoCs), text hit via live layout, cursor rolled back by shared shown field, space tree membership/refit quality (161x). Fix r9 sent (wavec-d-fix-r9.md). Release --lib build broken → told F1.
- RULE (user): long-stuck issues → research phase. Sent to F1, scroll, clip agents: research-{f1,scroll,clip}.md first, stop & propose if design changes.
- Scroll research → decision A: one producer (platform→render→UI), render thread no longer blocks in acquire (remedy a); new ADR supersedes 0032 I1/I2 + replay; delete cut/Through/InOrder/Follow. Latency evidence after. Clip agent told.
- F1 research → decision: no rerun; stand-in dies with fork; live makes piece at first live touch; Shared init may not read forked state (lint+debug check). Release lib tests: gate, no F2. 
- Scroll one-producer built (ADR-0033): gui lib 1102/1103 (1 clip test), cold 336; click-after-wheel p99 @60Hz 21-27→7.6-10.9 ms, hop <0.5 ms. Review r10 launched: Codex a1cfbf3f + Opus.
- Clip r9 done (research confirmed design; 396 lib plain+cold; all PoCs fixed). Review r10 launched: Codex 5bd306e0 + Opus. Pending small: process_state CLOSURES stale Observer.0 (scroll), process_state.rs:1863 clippy (F1).
- F1 r9 done (no-rerun; gui lib 1104 plain+cold, release 1014). Review r10 launched: Codex 6ac0cf1b + Opus.
- r10 reviews merged. F1: 4+1 PoCs → fix r10 (R1 everything fork-made dies in fork; R2 panic→drop result inside; R3 MADE after init; R4 Shared init reads no reactive). Clip: caret offset map, cursor presented value, span identity, viewport-weighted repack, unwind guard → fix r10. Scroll: recovery switch follows full commit, ordered clamp, log every nondeterministic input, real-surface latency → fix r10.
- F1 r10 done (fork_doom 11/11, lib 1113 cold, release 1024). Review r11 launched: Codex b4132779 + Opus.
- F1 r11 FAIL (Codex 4 + Opus 1, teardown ordering again). Structural fix r11: single teardown T0-T5, closure-scoped forks (no guard), R4 at read source.
- Scroll r10 done (real-surface hop p99 0.056 ms; all PoCs fixed). Review r11 launched: Codex 666dd94a + Opus.
- Clip r10 done (502 lib plain+cold; repack 610ms→0.41ms/1000 misses). Review r11 launched: Codex 9baae05c + Opus.
- Scroll r11 FAIL (Codex 4, Opus 3). Fix r11: one producer for ALL messages, lossless log, accepted-input record survives recovery (no divert on device loss), O(S^2) compose thumbs + after_layout O(H^2).
- Clip r11 FAIL (Codex 4, Opus 1; same class again). Structural fix r11: one Shown reader type, geometry-free Behaviours view, lint; hover+key atomic.
- F1 r11 done (teardown T0-T5, closure-scoped forks, R4 at source; fork_doom 18). Review r12 launched: Codex ff681e05 + Opus. Pending small: primitives hover.rs:458 test needs cfg(debug_assertions) gate.
- F1 r12 FAIL (Codex 5, Opus 1). Fix r12: entry/exit run no user code (E1 pure all-or-nothing entry, lazy Fresh; E2 one drain loop w/ checks inside; E3 one R4 gate at runtime::with).
- Clip r11 done (Shown type + shown_reads lint; Behaviours split not done — privacy+lint). Review r12 launched: Codex 108fbd60 + Opus. compose_alloc 2 fails → told scroll agent.
- Clip r12 FAIL (Codex 2, Opus 1). Fix r12: field scroll relative to field box; hover bookkeeping before user code at all entries; type-private geometry + stronger lint.
- User asked why so slow (2026-11-25 ~20:30); offered option 2 (cap F1 at r13). Continuing option 1 until told.
- F1 fix r12 done (fork_doom 24/24; E1 entry check+lazy Fresh, E2 one drain loop, E3 gate in runtime::with, ADR r12). Agent broke rule once (heredoc append to fork_doom.rs). Leftover: hover.rs:458 release gate. Launched F1 review r13: Codex 5ff12e0f, Opus ac6b593e.
- F1 r13 Codex FAIL 4 (/tmp/m10/f1-codex-r13.md). Waiting Opus r13.
- F1 r13 Opus PASS (3 nits). Merged: FAIL (Codex 4 PoCs). Fix r13 sent: exit rule exact (no user value after loop), ForkMap move-restore, when_live to live queue, payload losers dropped in loop, unforgeable ALLOCATING, Effect gate symmetry, clippy 1938 + hover.rs gate.
- Clip fix r12 done (3 PoCs fixed; commit_hover; field scroll vs box; lint stronger, fields not type-private; IME via ui_loop follow). Review r13 launched: Codex 03fc2207, Opus a894ac9f.
- Clip r13 Codex FAIL 3 (/tmp/m10/wavec-d-codex-r13.md). Waiting Opus.
- Clip r13 Opus FAIL 2 (= Codex 2,3). Fix r13 sent: hover commit in reactive::batch, tell all via each_to_completion, IME target keyed/from shown record, lint nits, HoverHandler process_state.
- Scroll fix r11 done (A-E; 20k compose at rest 2.2us, hop p99 0.021ms; property test live==replay). Told F1: release build select_lists.rs in_cold_frame + 3 fork tests in focus/list view. Scroll review r12 launched: Codex 64d3edfd, Opus a1855d58.
- Scroll r12 Opus FAIL 1 (latch not round-tripped on restore). Waiting Codex.
- Scroll r12 Codex FAIL 3 (latch one-way = Opus; device rebuild blocks input p99 221ms; Dead(-) log). Fix r12 sent.
## 2026-11-27 07:40 handover (previous coordinator session closed; its subagents died)
- K4g r4: fixes mostly in (BTreeMap boxes, port wakes, per-field allowlist; lints 16 ok); linear-time mailbox test red (maybe load). Fresh engineer finishing r4 → then verify-only pass, close.
- K4e r2: fix done, lib 1376/2 fail (K4g's + reactive timing), cold run cut. Fresh engineer finishing verification → review r3.
- K4d: reactive part done (D037); wiring staged until K4g closes. Resume after K4g close.
- Architect D039 (K4e): keep r2 rule; before r3 build cross-frame identity referee (independent of take_id/seg) + seeded structural generator + cold build stops adopting live records; probe H1–H4; one more Waiting hole → switch to peer shape. Sent to K4e engineer a4a9243c.

## RESTORE NOTE 2026-11-27 09:05
Machine rebooted ~08:28; /tmp/m10 wiped. Restored from transcripts (Write/Edit/Read replay) into work/m10 (repo); /tmp/m10 is now a symlink there (re-create after reboot: ln -sfn work/m10 (repo) /tmp/m10). Lines appended by shell after the last Read are lost; the gist (2026-11-26 → 11-27 07:40) is:
- CLIP, F1, SCROLL, F1b, K4a, K4b, K4c done and committed (e7c9e49, e9bbed4, 7952135, 38e0cf4, 7067ef0).
- K4g: r1–r3 reviews; EM D038 granted last round 4 (items: completion beats cancel, zero-send last-sender not logged as mail, O(1) mailbox retirement, per-field allowlist). r4 finisher a8865c9d. After r4: verify-only pass, then close + commit.
- K4e: r2 fix done; architect D039 (arch-k4e-identity.md): keep rule, add cross-frame identity referee + seeded structural generator + cold build stops adopting live records, probe H1–H4; one more Waiting hole → peer shape. Finisher a4a9243c.
- K4d: reactive freeze/thaw (D037) done; wiring staged until K4g closes (k4d-progress.txt, k4d-design.md).
- Lost files: k4g/ logs, k4e-*.log, k4g-codex*-r3.md (Codex 777c6472 and r3 Codex verifiers — fetch with paseo get_agent_activity), backlog.md, prior-agents.md (rewritten below from memory).
- 2026-11-27 ~10:15 K4g r4 DONE (finisher a8865c9d): 4 items fixed + revert proofs; cost tests now step-count based; fmt/clippy clean; all suites green except process_state on K4e's referee.rs FORCED (sent to K4e). Verify-only pass: Codex 777c6472 (items 1,2,4 + lint) and 78d42f78 (CHANGED-1). Then close K4g + commit K4g paths to master, then resume K4d.
- Repo now trunk-based: on master (ff from m10-style), no worktrees/branches; notes in docs/m10.
- K4g verify-only PASS (Codex 78d42f78: CHANGED-1 FIXED; Codex 777c6472: 4/4 FIXED). guard done K4g. Commit deferred to a whole-tree checkpoint: app.rs holds K4e's D039 lines and partial-path commits can't be checked without a copy (rule: no copies).
- K4d resumed: fresh engineer ab34a879 (wiring in component.rs/control.rs/app.rs; K4e paths stay staged).
- K4e D039 work done (finisher a4a9243c): referee (A/B/C + injective, independent of take_id/seg/Waiting), 4 broken-variant proofs, generator 24 seeds x 40 steps, H1–H4 pass, cold build no longer adopts live records. Found one more Waiting hole (hidden child wrapped in layer keeps id; 10/24 seeds) → D039 revisit met: switch to peer shape. Also found 2 pre-existing layout bugs (walk break drops layer; layer counter off by one) + seeds 5,8,10,20 untriaged. Architect ad19a98a writing docs/m10/arch-k4e-peer-shape.md.
- Architect D043 peer shape (docs/m10/arch-k4e-peer-shape.md). K4e r3 engineer a03824fe launched (step 0 two old bugs, step 1 seed triage, then redesign). Behaviour change: hiding no longer plays exit; exits only via Presence (K4d boundary).
- K4d control-node side done (ab34a879): 8 class tests, referee proofs, checks green (cold 2 fails attributed K4e/load); staged parts in K4e paths filed as issue. Review r1: Codex 097da751 + Opus reviewer a4896146 (brief docs/m10/k4d-review-r1-brief.md).
- K4d r1 review FAIL: Codex 3 (global structure flag, deadline+source panic strands row, quadratic revival), Opus 1 (timers run in frozen row; per-queue gating) + plausibles (referee placement, mail/port). Merged decisions A-F sent to K4d engineer ab34a879 (fix r1). Added failure classes 15 (state gated per mechanism) and 16 (shared flag across owners).
- 13:24 K4d (ab34a879) and K4e r3 (a03824fe) stopped on the 5-hour rate limit (resets 14:00). Resume both via SendMessage at 14:02. K4e was adding counting_tree3 (referee off) to the two cost tests; K4d was running suites after fix r1 (known reds: kept_closures HELD/RELEASED in reactive/mod.rs, compositor replay sender-dropped test).
- K4d fix r1 done (A–F, revert proofs; gui lib 1425 / cold 1426 ok). Open: holds called per queue (not in Stored); revival re-runs effects cancelling jobs (architect); replay sender-dropped test races first frame (issue K4g). Review r2: verify Codex 097da751 + Opus a4896146; hunt Codex 9637f222 + Opus a2764e16 (brief docs/m10/k4d-review-r2-brief.md).
- K4d review r2 FAIL (merged docs/m10/k4d-review-r2-merged.md): old findings all FIXED; class 15 repeats (scroll/members layout hooks, held post after re-freeze, first effect run under pending parent, cross-row release order) → architect design step a4c8b9c9 (docs/m10/arch-k4d-one-gate.md).
- K4e r3 built (a03824fe): peer shape, 200 seeds ok, 5 broken variants caught, gui lib 1426 plain+cold. Gaps: hide/reveal allocate 12-13 (not 0); hiding stops animations (spec, deviates D043); +7 allocs/frame on all bench pages (attributed outside K4e); stress dashboard click, bigtable/feed cold "made with no scope", toasts 2133/2100. Review r3: fresh Codex 82f8e3f5 + Opus a5899b57; verify Codex df5d0a02.
- Architect D044 (ADR-0036, supersedes D037): one gate engine::turn::reach(site, owner, f); Stored carries owner; release once per commit; freeze keeps deps linked, revival re-runs only changed effects. +7 allocs/frame likely not K4d (baseline predates K4a–K4g). K4d r3 engineer ae010b2e launched (fresh); perf-dx sign-off ab00382c.
- K4e r3 hunt Codex FAIL 2 identity holes (layer content under hidden declarer not reconciled; root key change keeps ids) → docs/m10/k4e-codex-hunt-r3.md; verify Codex df5d0a02 PASS (all r2 fixed). Waiting Opus hunt a5899b57, then architect (D043: any new hole → architect).
- K4e r3 engineer a03824fe, K4d r3 engineer ae010b2e added to prior-agents.
- K4e r3 review merged: verify PASS, Opus hunt PASS (plausible: referee skips unpaired nodes; exit plays for node removed while hidden), Codex hunt FAIL 2 holes. Sent to architect a8c336ba (docs/m10/arch-k4e-r3-holes.md) per D043; K4e at cap 3/3.
- Architect D046: peer shape stands; hole fixes local (hold_layers sole owner of held layer fate; fits incl. root key, root_path derived); referee check D for unpaired; 3 faults + generator edits; hiding stops animations YES; 12-13 hide/reveal allocs accepted w/ size-independence test; hidden nodes' exits dropped (K4d too). EM D047: K4e cap 4. K4e r4 sent to a03824fe; K4d r3 got the hidden-exit rule.
- 15:50 narrow-test rule sent to K4d/K4e, added to AGENTS.md; launched in parallel: test-speed (adhoc), K4f research+test plan, SLICE research+plan.
- 2026-11-27 (later, from records): K4d r4 (D058 mixed visibility) and r5; K4e r4 (D046); research notes for K4f and SLICE, arch-k4f/arch-slice/perf-k4f/perf-slice, ADR-0037, D048-D059; sup moved to docs/m10/sup-removed; checkpoint 496487e (K4d, K4e, ADR-0036/0037). Ship review: round findings PASS, joint workspace not green.

## 2026-11-29 re-plan (D060, D061, D062)
- K4d, K4e closed (D060). New debt task K4GREEN (cap 2): workspace plain+cold green, D045 A/B, 25 issues re-homed to it.
- Order (D061): K4GREEN ∥ L2 now; then K4f ∥ SLICE; K6 ← L2. Added K7 (w4), P12, RTRACE (w3 side), S9A (vega ratchet already running outside the ledger). K6a was already done (acffa19), recorded as done (D062).
- issues.tsv: 20 rows closed/fixed with evidence, the rest re-homed to live tasks. backlog.md deduplicated, finished items dropped. ADR-0026/0036 status lines and plan section "Sắp xếp lại ngày 2026-11-29" updated.
- Goals with prompts, in order: docs/m10/goals-2026-11-29.md.
- Git: origin/master had a1d3d8d (Remit pipeline: 496487e squashed + layout fix for fill_in_hug_row and percent_indefinite, 11 files). Local master moved to it with a mixed reset, working tree untouched; old commit at refs/backup/local-master-2026-11-29. L2 engineer takes the 11 files into the tree.
- User approved (D063–D065): task GATE before K7/S8; bridge rule; threat model for user code; seeded generator per engine area; one review hunt per task. In AGENTS.md and .claude/skills/review/SKILL.md.
- Running under session shadcn-rs-35: S9A, K4GREEN, L2 (one engineer each).

## 2026-11-30 (orchestrator: session shadcn-rs-99, user mandate)
- Done: S9A (25f5c213, vega floor 64 -> 85), K4GREEN (24985d1b, local workspace 92/92 plain + cold). D102: local runs are the source of truth, CI is not a gate.
- SLICE started (D103), engineer r1 running; claim excludes shadcn select.rs (held by S9B, vega batch 2, Remit pipeline) and every L2 path. K4f held until SLICE's gui step is done.
- D104 MVP first (perf and deep tasks parked, APP added); D106 minimal testing.
- SLICE r1 engineer (part 1 done): run-once tabs (shadcn tabs(bind, |cx| ...)), command list on virtual_each, primitives select parts, sleeping-layer wake order fix; class tests 1/2/3/7/8 in primitives + shadcn tests/slice.rs; verdict 98 on tabs/select demos; SLICE issues 33/35/37 re-homed to K8. Part 2 running: shadcn select port (select.rs moved from S9B to SLICE, D108).
- L2 r4/5 stays with shadcn-rs-35. Asked for an architect step before r5: the measure-counting class has repeated since r2 (D084-D095); proposal is a scaling test plus pixel parity in place of exact bridge-region constants.
- S9A done, 25f5c21: vega ratchet (floor 64 -> 85, 194 baseline rows raised, ratchet validates before writing), vega restyle of 9 components, gui padding-box background clip for fill and image layers. Review: Codex r1 FAIL (3), fixed; Codex verify r2 PASS; Claude r1 PASS. Re-homed to S9: elliptical inner corners (D074), AttachmentDemo 99.9.
- Checkpoint (K4GREEN r2 + L2 r3), workspace plain and GUI_COLD_CHECK=1 green (92/92 each), fmt, clippy clean (docs/m10/runs/CKPT/):
  - K4GREEN reviewed: Codex + Opus r1 FAIL (window-close work escape), D083 one admission (engine::admit) fixed, both verify r2 FIXED. 25 issues resolved or re-homed. Open: CI green on origin + fresh bench baseline (needs a push).
  - L2 r1-r3: typed engine, Lay on elements via patch.rs, each/show/dynamic_view, 9 review findings fixed; r3 review left the bridge-region work bound open (no wrong box) -> architect D091/ADR-0039, perf gate D092, cap 5, fresh engineer r4. Item fields split to L2F (D090).
- L2 done (r5, cap 5; D105 under D104 MVP-first): typed one-pass layout (ADR-0027), Lay on elements, each/show/dynamic_view; speculate() deleted, parents batch only their own questions (D091/ADR-0039), parallel planning (D097-D099). Closed on correctness: chrome_layout parity, live == cold generators, a scaling test (factor 1.5; 10 vs 1000 nodes, depth 2 vs 20; caught the old guessing at x66-x78). Exact 2 measures + 1 layout kept for pure typed subtrees; bridge-region constants report-only. Count findings from the r4 reviews, and the D092/D096-D099 perf gates, filed to L2F.
- D109: the all-page bench baseline moves to GATE (quiet machine) and APP. AttachmentDemo 99.9 is with GATE; the list::view flake (issue 103) is pre-existing and goes to K8.
- SLICE r1 engineer done (part 2): shadcn select is run-once, `select(bind, |cx| ...)` (single or multiple from the bind type, one sleeping list layer, in-place highlight, check and trigger); callers migrated; 4 select scenarios in shadcn tests/slice.rs; verdict select demos 98/98/99. Two gaps go to K8: no open/close animation on wake/sleep, and item-aligned re-placement one pass late. Review r1 running: Codex astra high + Claude opus (brief docs/m10/slice-r1-brief.md).
- D111–D114 (the user, 2026-11-30, a lighter path to the MVP): `tools/score.py` scoreboard, one row per checkpoint in `docs/m10/score.tsv` (baseline: legacy 769, run-once 31, vega 85/85, critical 10/28); engine and port lanes; K7+S8 merged into PORT-<family>, which run in parallel after base, plus PORT-rest; GATE is a measurement, cap 1; perf is recorded, not gated. The goals file is now one page; the old prompts are in `goals-backlog.md`.
- D115–D117 (the user: get the toolkit up to standard, then build real apps whose data drives improvement; "làm toàn bộ"):
  - `docs/release-standard.md` defines R1–R8 for the release, C1–C10 per component and the invariants E. `score.py` gains `--release`, `--flows`, `--measure` (`tools/measures.txt`, `docs/m10/measures.tsv`, baseline of 8 slice cases) and a test-count ratchet, and exits non-zero on RATCHET/REGRESS.
  - APP is parked. Flows are owned by the families.
  - Principles: an audit (`docs/m10/principles-audit.md`: 57 rules, 18 unenforced, 6 contradictions) leads to a canonical Principles section in AGENTS.md, `tools/check.sh` (the pre-commit set), the alien-signals ban in `deny.toml`, and `rules.md` retired.
  - ADR-0040 (field reports → replay → tests → triage) adds the FIELD-REC and FIELD-REPLAY tasks. API and RELEASE tasks are added too.
- ENGFIX done (r1, Codex astra high + Claude opus both PASS): issue 113, a key no focused chain takes goes to the floor (the page root, or the top modal root), and a non-modal layer holding no focus (a toaster) takes none (ADR-0024 "Keys"). Issue 114 root cause: Metal grants a process about 32 timestamp counter buffers and wgpu silently loses the device when they run out. Fixed with an untimed cold runtime plus a process lease of 8 timed runtimes; new failure class 17. APP's GPU mutex in examples/app/tests.rs is no longer needed: delete it when APP resumes (issue re-homed to APP). Notes: docs/research-2026-11-30-engfix.md.
- SLICE done (e6f5305b, r2; Codex + Claude verify both PASS). Fixed: a late UseModel write after unmount is dropped (class 19); theme reads bound in select, command and the combobox demo (class 18), caught by the D118 fresh-Scenario comparator. ADR-0041 is deferred to K8. Score: legacy 769, slice 13, tests 2739. APP's GPU mutex is removed (issue 120). Wave 3: K6 is started (Codex astra engineer).
- FIELD-REC done (a4d8d30c, r2; Codex and Claude verify both PASS): field log v3, incidents with signatures, frame digest. Four NITs and three startup/shutdown items are filed to FIELD-REPLAY, which is now started (Codex sol engineer). K6 r1 is in review (Codex + Claude).
- LAYFIX done (ca565277; Codex and Claude both PASS). Issue 143: a typed relayout boundary is set only together with the fixed input it rests on (Flutter's rule); the typed layout generator gained a restyle-then-edit step. Filed to M12 (pre-existing): a boundary's overflow move makes its parent revisit every child.
- K6 done (c4617317, r3; Codex r1–r3 and Claude r2 verify PASS). Typed parts on tabs and select: a part is placed only in its parent's slot (branded lifetimes, 10 trybuild fixtures); labels are value-or-closure; a bound focus ring; select groups take exactly one label. Slice legacy 13; measures 8/8.
- FIELD-REPLAY is in r3 (N1: the replay deadline counted lock waits, new class 25). GATE has started (measurement only).
- GATE done (cap 1, measurement): no-go on Lay (issue 145: a width-changing rename in 1 of 1,000 rows makes 1,005 layout calls). Go on run-once, typed parts, list window and cold check. PM: D120 lets PORT-base and PORT-rest start; the other families wait for LAY-OVERFLOW plus GATE-LAY (D122). The bench rise (issue 146) goes to perf-dx-lead and does not block (D121). Wave 4.
- Started: PORT-rest (Codex astra engineer). S9B was stale (its runner had stopped, 290 lines uncommitted, overlapping PORT-base): a Codex engineer finishes it, and PORT-base starts after it is committed. The architect is designing LAY-OVERFLOW and the FIELD-REPLAY watchdog.
- S9B done (355d34bd; Codex r1 FAIL on calendar chevron focus, r2 PASS): vega batch 2 finished within its diff; 116 of 117 demos at baseline. PORT-base started (Codex astra). Decisions: D123 (replay watchdog), D124 and D127 (overflow is not a layout answer; sibling scans go to a new LAY-DIRTY task), D125 (layout counts exact), D126 (GATE-LAY quiet bench), D128 (in-box rename budget 4/2, constant in N).
