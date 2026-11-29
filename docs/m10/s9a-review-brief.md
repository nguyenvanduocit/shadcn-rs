You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs (Rust GPU GUI library; crates gui ← primitives ← shadcn), uncommitted working tree.

STRICTLY READ-ONLY, with one exception for repro tests (below). Do not edit any other file, change git state, run cargo clean, or create extra target dirs. Disk is tight, so build only what you need. Other agents are editing right now: task K4GREEN (most of crates/gui/src, crates/gui/tests, crates/primitives, the rest of crates/shadcn/src) and task L2 (crates/gui/src/layout/engine, crates/gui/tests/chrome_one_pass and the chrome_layout/flex_*/grid_rows/block tests). If the build breaks briefly, wait and retry. Failures in their areas are not this round's. In crates/gui/src/paint.rs only the record_box hunk (around line 2536, background_clip_padding) is S9A; a hunk near lines 1255-1265 (gone.sort_unstable_by_key, K4GREEN comment) belongs to K4GREEN.

EVIDENCE. No finding may rest on reasoning alone. Every IMPORTANT finding must carry:
1. The code path: file:line for each step that breaks the invariant.
2. A repro test, given in full as a code block, with its inputs, the expected result and the actual result.
3. A run of that repro, with the observed output pasted. To run it, you may create ONE file `crates/<crate>/tests/repro_<your-tag>.rs` (an integration test using the public API), run only that target (`cargo test -p <crate> --test repro_<your-tag>`), paste the output, and DELETE the file before you finish. Touch nothing else. If the scenario needs crate-private API, give the repro as a unit test (with the module it belongs in) and mark it "repro not run: needs private API"; it still needs the full code path.
A finding without a repro is at most PLAUSIBLE, never IMPORTANT. Performance findings need a measured number. Say so plainly when a repro did not reproduce; drop that finding.

SCOPE. This task's original scope is: the vega style ratchet — shadcn components restyled to match shadcn-vue vega (button, button_group, card, code_block, empty, input_group, progress, questionnaire, alert_dialog, design/{handle,parts,vega}.rs), the verdict ratchet script (crates/shadcn/verdict/ratchet.mjs) with floor.tsv 64->85 and baseline/vega.tsv raised, and the gui paint field BackgroundClip (padding-box background clip) in value.rs / paint.rs (record_box) / shape.rs / styled.rs with its tests in tests/decoration.rs. Rank a finding IMPORTANT only if it is a real bug or real performance/allocation problem INSIDE that scope. Report real problems outside the scope as OUT-OF-SCOPE, one line each. Minor issues are NIT. Verdict is PASS when there are no IMPORTANT findings.

USER CODE (AGENTS.md "Threat model for user code"). App code wrong in ordinary ways is in scope; app code built to defeat the engine only needs a fault that names the cause (NIT otherwise).

TEMPORARY CODE (AGENTS.md "Bridge rule"). A defect only on the legacy render path or where legacy and run-once meet is OUT-OF-SCOPE "bridge, K8", unless it blocks a migrated component, corrupts state the run-once path reads, or fails a CI test.

CLASS. Tag every finding: systemic / architectural / long-term / minor. For systemic or architectural, name the root cause in one line.

TINY NUMERIC DIFFERENCES. Sub-visible differences are NIT unless they accumulate, break determinism (live vs replay, incremental vs cold) or flip a discrete outcome.

Review S9A round 1 (first review). Files: crates/shadcn/verdict/ratchet.mjs, crates/shadcn/verdict/floor.tsv, crates/shadcn/verdict/baseline/vega.tsv, crates/shadcn/src/{alert_dialog,button,button_group,card,code_block,empty,input_group,progress,questionnaire}.rs, crates/shadcn/src/design/{handle,parts,vega}.rs, crates/gui/src/{value,paint (record_box hunk),shape,styled}.rs, crates/gui/tests/decoration.rs. See `git diff HEAD -- <path>`.

Claims:
1. ratchet.mjs reads a full run's verdict.json/verdict.txt, raises each baseline/vega.tsv row to the run's score (one decimal), never lowers a row, raises floor.tsv's vega line to the overall score when higher, fails when a baseline row was not scored or demo counts differ, keeps comments and row order. 194 of 389 rows raised, none lowered; floor 64 -> 85.
2. A fresh full verdict run (vega, light, Chrome vs shadcn-vue) scores 85/100 over 389 demos; every baseline row holds except attachment/AttachmentDemo.vue at 99.9 vs 100.0, which the engineer attributes to image sampling inside photos (not S9A) and filed as an issue — not proven by A/B.
3. Big per-demo gains: button (all 13 at 100), button-group, alert-dialog, card 52.5->78.7, code-block, empty, input-group, progress, questionnaire.
4. Field::BackgroundClip: Decoration::background_clip_padding, a Field bit, a Styled setter, the paint fill reusing border_inner. Test a_background_clipped_to_the_padding_box_leaves_a_clear_border fails with the paint condition disabled, passes with it; a_background_clip_coming_and_going_records_as_a_cold_frame_does compares value/closure/toggle frames with a cold rebuild; the clip binding added to writing_shape_and_decoration_allocates_nothing. 18 decoration tests pass plain and GUI_COLD_CHECK=1.
5. Button API: Button::child(icon) no longer narrows padding; new Button::icon_start / icon_end do (upstream data-icon). No workspace caller uses them yet.
6. clippy -p gui -p shadcn clean; cargo test -p shadcn plain and cold pass.

Look for:
- Every class in docs/failure-classes.md this change touches; say which you probed.
- BackgroundClip: does the padding-box clip match Chrome for rounded corners with unequal border widths, zero border, inset shadows, and does toggling it invalidate paint only (not layout) and match a cold frame? Is the new Field bit wired through every place other decoration fields are (diffing, binding, cold check, devtools/inspect dumps)?
- Button: did removing child(icon) padding narrowing change any existing demo or caller layout (icon-only buttons, size variants)? Is anything now unreachable?
- ratchet.mjs: can it ever lower a row, corrupt the TSV (comments, ordering, missing rows), or raise the floor from a partial run (subset of pages)?
- Whether the attachment 99.9 drop could come from an S9A change (e.g. ghost close button, design tokens shared by attachment).
- Steady-frame allocation in the restyled components; whether the tests would still pass with the fix removed.

You may run: cargo test -p gui --test decoration; cargo test -p gui --test chrome_decoration; cargo test -p gui --lib value::; cargo test -p shadcn; with and without GUI_COLD_CHECK=1. Do NOT run crates/shadcn/verdict/run.sh (a full run takes ~20 min and uses the shared Chrome); you may read target/shadcn-verdict/vega/all/verdict.txt and verdict.json from the engineer's run.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding: class, code path (file:line), repro code, repro output (or "not run: needs private API"). Confirm your repro_ file is deleted. Be concise.
