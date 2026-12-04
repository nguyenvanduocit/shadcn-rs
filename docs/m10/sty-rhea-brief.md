# STY-RHEA

Implement the Rhea preset following [stage 2](styles-brief.md) and the [preset checklist](styles-fields.md). Use the pinned React Rhea sheet and D185 Vue fallbacks. Verify the Rhea column against the existing typed roles, geometry, and residual registry before requesting new fields. Check the mounted control heights, field fill, toggle and button padding, modal corners, 20 px card padding, transitions and thumb shadows.

Register the preset and docs selector, exercise the mounted preset switch plain and cold, and run the production shape gate with Rhea included. Capture the light verdict and derive the baseline and floor from one final report. Recheck affected established floors if shared readers change. Target 99 with the existing three-round cap. Coordinate measurement and the pre-commit workspace check with the orchestrator so concurrent tasks can share a run on the same revision.

## Round 1 preset

Rhea reuses the existing design roles and residual fields. The React sheet at `45bbf9ba` gives the following values. The verdict uses Vue `d1bf1b3a` for the D185 fallbacks.

| Treatment | Rhea value | React hook |
| --- | --- | --- |
| Buttons and toggles | 24/28/32/36 px control heights, 10/12/12/16 px button padding, 10 px toggle padding at all three sizes and 8 px joined toggle padding | `cn-button-size-*`, `cn-toggle-size-*`, `cn-toggle-group-item` |
| Fields and select | input/50 fill, transparent resting border, 10 px horizontal field padding, 12 px select trigger padding and 3 px focus ring at 30% | `cn-input`, `cn-textarea`, `cn-select-trigger` |
| Card, modals and drawer | 4xl radius capped at 24 px, 20 px card padding, small card shadow and floating drawer inset by 8 px | `cn-card`, `cn-dialog-content`, `cn-alert-dialog-content`, `cn-drawer-content` |
| Navigation and sidebar | 2xl navigation viewport and detached content, 6 px panel inset, 10 × 6 px top-level link padding and 28/32/48 px sidebar buttons | `cn-navigation-menu-*`, `cn-sidebar-menu-button-size-*` |
| Slider and switch | Slider track 4 px, 16 × 16 px thumb with md shadow and black/10 resting ring. Switch track 32 × 20 px, 16 × 16 px thumb with sm shadow, and 12 px checked travel. Small switch track 24 × 16 px with a 12 × 12 px thumb | `cn-slider-*`, `cn-switch-*` |
| Transitions | Rhea specifies 200 ms on the slider thumb, input, textarea, select trigger, native select, input group and combobox chips. The other seven sheets use their inherited 150 ms timing on those hooks | `cn-slider-thumb`, `cn-input`, `cn-textarea`, `cn-select-trigger`, `cn-native-select`, `cn-input-group`, `cn-combobox-chips` |

React's single inline combobox uses InputGroup, so its 200 ms timing comes from the enclosing input-group hook. The multiple inline variant uses the chips hook. The questionnaire input has its own `duration-200` utility and uses the same native field styling. The drawer keeps the shared overlay fade.

The seventh preset exposed a registry decoder bug. The navigation link's cell declares both the top-level `px-2.5 py-1.5` and a conditional panel `p-2`. The generic pair decoder took the latter first and rejected the preset's [10, 6]. The navigation link decoder now compares the unqualified utilities with the stored top-level value. The panel still reads the shared 8 px inset.

## Verification

All 52 targeted tests passed plain and with `GUI_COLD_CHECK=1`. The production shape gate checks all seven built presets. The mounted scenarios check the button and toggle sizes and padding, field fill, card insets, capped corners and both thumb shadows. The field and slider complete a 150 → 200 → 150 ms transition sequence through Vega → Rhea → Vega with the same node identities and zero setups or unmounts.

The final light D185 run recorded **95.1787/100** across **389** judged demos, with 348 PASS, 21 WARN, 2 BETTER and 18 FAIL. The capture used 351 React examples and 38 mapped Vue fallbacks. Buttons, toggles, slider, switch and navigation menu each scored 100 on every captured fixture on their pages. Seventy-seven demos scored below 99. The coverage check passed for all 389 baseline entries. The rounded style floor is 95. Both files come from [one final report](../../target/shadcn-verdict/rhea/all/verdict.json), SHA-256 `d1c9ba9bc8d948249881d6c149211e81b1bd9c465e3ed204328c385dc46a3132`.

The two zero-scoring default calendar fixtures use 28 px native day cells where the pinned Rhea sheet requires 32 px. All three zero-scoring textarea adapter fixtures gain one 20 px line in the card description. The textarea itself matches in size. Existing chart, intrinsic card width and code-block issues also show up in the lowest scores. The two new findings and the separate OTP and sidebar timing readers are recorded in the [issue ledger](../issues.tsv).

The shared reader check judged 172 demos on 32 affected pages for each of the six established presets. Mira and Luma met every scoped floor. Vega missed 6, Nova 2, Maia 7 and Lyra 29. All 44 misses reproduced at the same score with byte-identical native images from the pre-timing executable against the same references. The [control reports](../../target/shadcn-verdict/rhea/regression/) retain the scores and image hashes. Existing floors stay as recorded.

The orchestrator started one default precommit check and one canonical measurement from `dd61b63d` after the Rhea code, baseline and floor settled. The shared logs are `docs/m10/sty-rhea-r1-check.log` and `docs/m10/sty-rhea-r1-measure.log`.

## Round 2

The card header has one explicit grid track. The action slot places a mounted action in the implicit second track. On the 448 px Rhea adapter card, the native description grows from 402 × 40 to 408 × 20 px and the textarea stays 408 × 120 px. In `CardDemo` the 78 × 32 px Sign Up action and 260 × 40 px description keep their bounds.

D207 gives the single calendar its own default day cell metric. The eight pinned values are 32/28/32/28/24/32/32/32 px in registry order. The production gate decodes all eight registry cells and compares the seven built presets. The explicit `.cell_size(...)` path and the separately constructed range calendar retain their sizing behavior.

The same-reference, light sweep of 76 demos on 12 pages rose from **85.6526** to **92.2118**. Exactly five demo scores changed. `CalendarDemo` rose from 0 to 98.6 and `CalendarYearAndMonthSelector` from 0 to 99.9. Both now match the 250 × 293 px reference bounds. The three form-adapter textarea demos rose from 0 to 100.0 and match the 450 × 365 px reference bounds. The focused sweep meets all 76 Rhea demo floors. The [r1 control](../../target/shadcn-verdict/sty-rhea-r2/rhea/before/verdict.json) and [scoped r2 report](../../target/shadcn-verdict/sty-rhea-r2/rhea/candidate/verdict.json) share the same reference specimens.

The Rhea `CardDemo`, `CalendarCustomCellSize` and `CalendarRangeDemo` native images match r1 byte for byte. The other six presets each judged the same 76 fixtures. Mira and Luma met every scoped floor. All 42 misses in Vega (5), Nova (2), Maia (7) and Lyra (28) reproduced at the same scores with byte-identical native images from the r1 executable and the same references. The [control comparisons](../../target/shadcn-verdict/sty-rhea-r2/) retain their image hashes and scores.

Nine targeted tests passed plain and cold. Both mounted filters ran in each mode. The card test inserts and removes a real action and checks the description's dimensions and node identity. The calendar test switches from Nova to Rhea on the same day cells and checks the explicit override and the unchanged range default. The existing title and role textcase scenarios pass. No workspace check or canonical measure was launched for this round.

### Full checkpoint verdict

One full light candidate report from the retained r2 release executable judged **389 of 389** demos against React `45bbf9ba` and Vue `d1bf1b3a`. The mean is **96.4835/100**, with 354 PASS, 20 WARN, 2 BETTER and 13 FAIL. Every baseline row matches that report exactly and the rounded floor rises from 95 to **96**. Five of the six gains match the scoped fix comparison. `MessageScrollerGroupChatDemo` also rose from 85.5 in the r1 full report to 94.6 on the new specimen. Both scoped binaries already scored 94.6 on the same references, so this gain is outside the R2 fixes. [Full report](../../target/shadcn-verdict/sty-rhea-r2-checkpoint/verdict.json)

The full report SHA-256 is `f571936fd5abd83c035655eb122dac4ca505a590088bf630e874655d02c4fb13`. The coverage audit records issue links for the **73** remaining sub-99 rows, following the shared Luma audit. The standalone spinner received a direct issue link in the round-three audit. [Per-demo issue coverage](../../target/shadcn-verdict/sty-rhea-r2-checkpoint/sub99-issues.tsv)

Codex passed round-one review after 33 focused tests in each mode and comparison of all 389 baseline rows. The canonical measurement appended 342 counters across 75 cases with zero gated regressions and zero failed commands. The shared workspace check failed on an unresolved ChatCN `REVIEW_END`, formatting differences and two denied indexing operations in the GUI reactive runtime. Its design shape and scoreboard checks passed.

Round-two independent review passed both mounted regressions, with nine tests each plain and cold. The round-two canonical measurement recorded 342 counters across 75 cases with zero gated regressions or failed commands. The shared precommit check finished with a formatting difference in ChatCN's playground and two denied indexing operations in gui. The workspace build, shape gate and scoreboard completed. See `sty-rhea-r2-check.log` and `sty-rhea-r2-measure.log`.

## Round 3

D209 uses one CodeBlock surface selector. Six pinned presets reserve a 1 px border. Luma and Rhea use a muted fill and an exterior 1 px foreground ring at light/dark 5%/10%. Their destructive surface uses destructive at 5%/10% for the fill and 15%/20% for the ring. D210 uses foreground at 5% for added and highlighted lines on that surface. The bordered presets use muted bands, and every preset uses destructive at 10% for removed lines. When the direct code viewport has keyboard focus, the shared focus ring replaces the resting ring. The bordered default variant also changes its border to the ring color as specified by the pinned hook.

The mounted reproduction failed on the old Rhea reader because the frame still reserved 1 px on every edge. The scenario switches one mounted pair of default and destructive blocks through Vega → Rhea → Luma → Vega, checks both schemes and the three marked-line fills, and exercises focus transfer between the two code viewports.

The same-reference sweep judged 56 fixtures across Code Block, Message, Terminal, Test Results, Tool and Trace. Rhea improved from **89.5571** to **99.5679**, and Luma improved from **89.6429** to **99.5732**. Exactly 32 scores rose in each preset. Every Code Block demo scored at least 99.5. In Rhea, `CodeBlockDiffDemo` rose from 90.6 to 100, `CodeBlockDestructiveDemo` from 89.8 to 99.9 and `CodeBlockHighlightedLinesDemo` from 92.3 to 100. `TerminalDemo` rose from 0 to 99.9 and `TraceDemo` from 0 to 100. Their native ink heights dropped from 487 to 468 px and from 410 to 388 px against 467 px and 388 px references. The exterior ring changes paint bounds and removes the old layout border from the code viewport. The shared wrapping implementation stays under #314. `TestResultsDemo` still scores 98.9, with native wrapping after `(src/` and Chrome wrapping before it. [Scoped Rhea control](../../target/shadcn-verdict/sty-rhea-r3/scope/rhea/before/verdict.json) · [Scoped Rhea candidate](../../target/shadcn-verdict/sty-rhea-r3/scope/rhea/candidate/verdict.json)

Rhea, Luma and Mira met all 56 scoped floors. Scores stayed identical on all 56 demos in each of the five bordered presets. The 13 existing per-demo floor misses in Vega (3), Nova (7), Maia (1) and Lyra (2) reproduced at the same scores with byte-identical native images against identical references. No established floor was lowered. [Same-reference floor audit](../../target/shadcn-verdict/sty-rhea-r3/scope/same-reference-floor-audit.json)

The 99 raw target depends on shared work. The five Chart demos (#362, #389) and `InputOTPFormDemo` (#311, #397) lose 420.4 summed points in the retained round-two report. Holding those six at their observed scores caps the raw mean at **98.9193** across 389 demos even if every other demo reaches 100. The rounded verdict uses whole points and can display 99 under that ceiling.

### Full checkpoint verdict

The retained round-three release executable judged **389 of 389** light demos at the default theme and tolerance against pinned React `45bbf9ba` (351) and Vue `d1bf1b3a` (38). The mean rose from **96.4835** to **97.9247/100**, with 370 PASS, 7 WARN, 2 BETTER and 10 FAIL. The full verdict matches all 56 Rhea scoped scores. All 389 baseline rows match the full report, with exactly 32 increases and zero decreases. The rounded floor rises from 96 to **98**. Report SHA-256 `0acebf4e4a269ea69db40681789d8e913647b71f42b06b38f645f4e5cc126796`. [Full report](../../target/shadcn-verdict/sty-rhea-r3/rhea/verdict.json) · [Run metadata](../../target/shadcn-verdict/sty-rhea-r3/rhea/run.json)

The **43** remaining sub-99 scores have open issue coverage. Issue #510 records the standalone `SpinnerDemo` at 98.6, with 284 × 16 px of native ink against 284 × 15 px in the pinned React example. The cause remains open. The remaining `MessagePatternDemo` mask is on action glyphs and the final response text, covered by #399. The six Chart and OTP scores are identical to round two, so the conditional raw ceiling still holds. [Per-demo issue coverage](../../target/shadcn-verdict/sty-rhea-r3/rhea/sub99-issues.tsv)

All nine targeted tests passed plain and with `GUI_COLD_CHECK=1`. They include the mounted surface and focus regression, the production seven-preset Design shape gate and three decoder rejection cases, and focused coverage of code truncation, body padding, title leading and caller overrides on floating actions. Formatting and `git diff --check` passed on the claimed changes. The orchestrator's single canonical measurement appended 342 counters across 75 cases with zero gated regressions and zero failed commands. The shared precommit and measurement logs are `sty-rhea-r3-check.log` and `sty-rhea-r3-measure.log`.
Independent round-three review passed the surface, marked-line and viewport focus checks. The canonical measurement exited 0. The default workspace check exited 1 on ChatCN build and formatting failures and two denied GUI indexing operations. The production shape gate and scoreboard completed.
