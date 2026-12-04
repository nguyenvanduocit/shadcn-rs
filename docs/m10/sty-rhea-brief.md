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

Codex passed round-one review after 33 focused tests in each mode and comparison of all 389 baseline rows. The canonical measurement appended 342 counters across 75 cases with zero gated regressions and zero failed commands. The shared workspace check failed on an unresolved ChatCN `REVIEW_END`, formatting differences and two denied indexing operations in the GUI reactive runtime. Its design shape and scoreboard checks passed.
