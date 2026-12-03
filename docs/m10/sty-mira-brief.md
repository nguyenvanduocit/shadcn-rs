# STY-MIRA: the mira style (port lane, cap 3, 2026-12-03)

Follow `docs/m10/styles-brief.md` stage 2 and its 2026-12-03 update, now that STY-SHAPE has landed (commit 4cdbe4f0):
- `Design` holds a `Space` ladder, spacing and density steps, structural switches, and part fields registered in
  `crates/shadcn/src/design/residual.tsv`. `design::tests::shape` gates the built presets. Read
  `docs/m10/styles-fields.md` and the residual table first. The mira column of every residual row already holds
  mira's upstream values: use them.
- Add `crates/shadcn/src/design/mira.rs` with `MIRA`, export it, add it to the built presets, and make the shape
  test pass with mira included.
- A value mira needs that `Design` cannot express: ask the orchestrator before adding a field (D186: eight upstream
  values, a role or ladder it does not fit, a residual row). Mira is a compact-tier style with nova and lyra, so
  reuse their tier values where all three agree.
- A component that ignores a style difference is a component fix. Ask the orchestrator to claim the file. STY-API
  runs at the same time and may hold it; then send the gap to the orchestrator.
- Run `crates/shadcn/verdict/run.sh --style mira` over every page, light, with `VERDICT_PORT=5740`. Fix the largest
  gaps first. Write `baseline/mira.tsv` and mira's `floor.tsv` line. Target ≥ 99; at the cap, a demo below 99 gets an
  issue with its score and cause.
- vega, nova, maia and lyra stay at or above their floors on any touched demo's page. A run-time switch from vega
  to mira does 0 renders, plain and cold.
- `score.py --measure` once at the end, after asking the orchestrator for the window. Check disk before full runs;
  delete your PNG output afterwards.

Claims: `crates/shadcn/src/design`, `crates/shadcn/src/design.rs`, `crates/shadcn/src/lib.rs`,
`crates/shadcn/verdict/baseline`, `crates/shadcn/verdict/floor.tsv` (your line only), `crates/shadcn/verdict/better.tsv`
(your rows only), plus component files the orchestrator claims for you. Keep the tree compiling. Test narrowly (D106).
Don't commit.

## Round 1 implementation

Mira is the fifth registered preset. Its mounted default button changes from 36 px in Vega to 28 px in Mira with the same node ID and component counters.

The input-group scenario reproduced a 32 px Lyra small icon button where React specifies 28 px. The extra-small icon button is 24 px in all eight sheets. The small icon side is a registered residual, 32/32/32/28/28/32/32/32 px in registry order. After the fix all 22 design tests passed plain and cold, including the mounted five-preset size check.

The orchestrator assigned the design side of issues 356, 357, 359 and 360 to STY-MIRA. Vega's code-block action insets are now 12 and 8 px, and its number-field shadow is Xs. The registry records the eight values and source lines for the twelve new alert, checkbox, sheet, command, dialog, menu, switch, choice-card and field-title settings. STY-API owns their component readers and the public API snapshot.

| Residual under `parts` | Vega / Nova / Maia / Lyra / Mira / Luma / Rhea / Sera |
|---|---|
| `input_group.icon_sm_size` | 32 / 32 / 32 / 28 / 28 / 32 / 32 / 32 |
| `alert.paragraph_gap` | 16 / 16 / 16 / 8 / 16 / 16 / 16 / 16 |
| `check.off` | dark:bg-input/30 / dark:bg-input/30 / dark:bg-input/30 / dark:bg-input/30 / dark:bg-input/30 / dark:bg-input/90 / dark:bg-input/90 / transparent |
| `sheet.close_offset` | 16 / 12 / 16 / 12 / 16 / 16 / 16 / 16 |
| `command.item_in_dialog` | lg / lg / 2xl / none / md / 3xl / 2xl / none |
| `dialog.alert_media` | 64 / 40 / 64 / 40 / 32 / 64 / 64 / 64 |
| `dialog.alert_glyph` | 32 / 24 / 32 / 24 / 16 / 32 / 32 / 32 |
| `menu.min_width` | 128 / 128 / 192 / 128 / 128 / 192 / 128 / 192 |
| `switch.track_small` | 24x14 / 24x14 / 24x14 / 24x14 / 24x14 / 28x16 / 24x16 / 25x14 |
| `switch.thumb_small` | 12x12 / 12x12 / 12x12 / 12x12 / 12x12 / 16x12 / 12x12 / 10x10 |
| `menu.separator` | border / border / border/50 / border / border/50 / border/50 / border/50 / border/50 |
| `choice_card.checked_fill` | primary/5 dark:primary/10 / primary/5 dark:primary/10 / primary/5 dark:primary/10 / primary/5 dark:primary/10 / primary/5 dark:primary/10 / input/30 / input/30 / primary/5 dark:primary/10 |
| `field_layout.title` | sm medium snug / sm medium snug / sm medium snug / xs medium relaxed / xs medium relaxed / sm medium snug / sm medium snug / xs semibold normal uppercase |

## Round 1 verdict

The full light run on port 5740 scored 89/100. Two Select reference captures timed out and succeeded on a targeted retry before scoring. All 389 demos were judged. The original run metadata counts the 387 first-attempt captures.

Mira alert titles now inherit relaxed body leading. With the same 389 reference captures, the final native run scored **90/100**; 120 demos remained below 99 and 53 below 75. AlertDemo rose from 22.2 to 66.4 (native height 158 to 165 px, matching React). Both the preset change and concurrent STY-API changes are present in the final binary.

The per-demo baseline retains each demo's best observed score. Three final scores fell below the first capture's baseline on the shared checkout. CalendarSystems fell from 99.7 to 0 (native/reference height 436/424), FieldSliderDemo from 63.6 to 42.0 (60/57) and MessageScrollerPreviousContextDemo from 89.2 to 64.6 (both 385 × 591). Those component and fixture files belong to STY-API. The remaining zero scores include the Bubble and Message markdown examples, Calendar, Chart, Combobox, InputOTPForm, MessageScrollerAnimation and Table. The native code-block title also reads the body's relaxed leading where the Mira sheet declares plain text-xs.

The input-group page checks judged 11 demos for each existing style. Vega, Nova and Maia scored 97; Lyra scored 95. All 44 individual scores met their committed baselines. The shared pinned reference checkout had a concurrent fetch lock, so these checks called the gallery's capture, scoring and comparison commands directly against the verified React and Vue pins. The reference checkouts were left alone on retry.

The scoreboard reported 473 design leaves, 217 residuals and zero unread fields. Both local test modes passed all 22 design tests. Formatting passed on the claimed Rust files. The shared workspace check failed on concurrent changes, including ChatCN formatting and Clippy findings. The pinned API snapshot now includes the new fields and setters.

The dedicated Mira PNGs and four-style verification PNGs were removed after scoring. The verdict reports remain under `target/shadcn-verdict/mira/all` and `target/sty-mira-input-group`.

## Shared STY-MIRA and STY-API measurement

The orchestrator granted the measurement window after Paseo reconnected. The interrupted attempt wrote no rows. The completed run recorded 342 counter values over 75 cases, with zero failed harness commands. The scoreboard exited 1 because opening a dropdown menu took 16 bindings against the previous 15. The fixture mounts dropdown content without a separator. Its content now binds minimum width to the menu design. This is a candidate explanation for the extra binding. The orchestrator received all increases with completion notifications disabled.

| Component and interaction | Counter | Previous | Current |
|---|---|---:|---:|
| Dropdown menu open | bindings | 15 | 16 |
| Select mount, 1,000 options | instructions | 508,016,000 | 534,929,000 |
| Select mount, 10,000 options | instructions | 4,825,450,000 | 4,947,520,000 |
| Tabs change, inactive content unmounted, n=5 | allocations | 354 | 356 |
| Tabs change, inactive content unmounted, n=5 | bytes | 133,612 | 134,196 |
| Tabs change, inactive content unmounted, n=5 | instructions | 1,679,160 | 1,848,410 |
| Tabs change, inactive content unmounted, n=500 | instructions | 24,814,900 | 24,891,200 |
| Docs filter | allocations | 29,895 | 29,899 |
| Docs dialog | allocations | 3,760 | 3,763 |

## Round 2

The public input-group button test resolves the mounted Mira style bindings. It checks a 4 px gap for small text buttons and an 8 px radius for both icon sizes. Mira's small button reuses its default control height, horizontal padding and corner. The icon-xs side is 24 px in all eight sheets. Its corner has six different values across the sheets, including the inherited group radius in Mira, Maia and Sera. The per-demo floor comparison passed all 55 input-group demos across the five built styles.

The shape test decodes each built preset's residual cells and fails on an unknown value. The mutation test runs the same check with Mira's small icon side changed from `size-7` to `size-9`. It reports that the cell requires 36 px and the preset supplies 28 px. The unchecked checkbox cells for Luma and Rhea now say `bg-input/90` for both schemes. Lyra's field title inherits weight 400. The radio indicator and floating drawer rows now include the upstream dimensions needed to check the entire native value.

The table below compares the mean of the committed per-demo floors with a fresh mean on the affected pages. All individual floors held. The dialog and drawer demos show closed triggers, so these scores do not measure the open panels.

| Preset and page | Changed value | Floor mean | Round 2 mean |
|---|---|---:|---:|
| Vega dialog | Maximum width 512 → 448 px | 100 | 100 |
| Vega alert-dialog | Gap 16 → 24 px | 100 | 100 |
| Vega drawer | Handle height 8 → 6 px, fixed 10 px corner → theme xl | 100 | 100 |
| Vega navigation-menu | Link gap 4 → 6 px | 100 | 100 |
| Vega card | Title leading uses the theme's normal line height | 99.50 | 99.50 |
| Maia questionnaire | Unchecked fill input/20 → transparent | 99.62 | 99.63 |
| Lyra field | Field-title weight 500 → 400, zero choice-card radius uses the none variant | 98.82 | 98.92 |

Lyra's related scores were 100 for radio-group, 90.92 for form, 99.53 for Formisch and TanStack, 99.58 for Vee and 49.50 for the stepper form. The page reports and browser inputs are under `target/sty-mira-input-group/r2-pages`.

Mira ToggleDemo rose from 28.5 to 99.9 after applying the small toggle's 10 px label. Its width fell from 92 to React's 82 px. Default and large toggles share the large control glyph in all eight sheets and use the text size's standard leading. With those roles, ToggleOutlineDemo rose from 54.2 to 100 (137 × 28 px) and ToggleTextDemo from 45.3 to 100 (44 × 12 px). All 60 toggle and toggle-group demos met their per-demo floors. Each style's combined score rounded to 100.

All 219 registered paths were decoded in every built preset (1,095 cells, **zero skipped rows**). The 24 design tests, four input-group tests and two toggle tests passed plain and cold. Clippy passed for the shadcn library and tests with warnings denied. The API snapshot includes both new fields and setters.

With STY-API's table change in the shared release binary, Mira TableDemo rose from 0 to 90.9 and matched React at 768 × 320 px. DataTableDemo rose from 61.1 to 61.3 (native 768 × 311 px, React 768 × 312 px). Both passed the per-demo floor comparison.

The final shared `score.py --measure` ran once and exited **0**. It recorded 342 counter values over 75 cases, with zero failed commands and zero regressions. The scoreboard found 480 design leaves, 219 residuals and zero unread fields. The following five counters rose relative to the preceding measurement. Setup, unmount and binding counts held or fell.

| Component and interaction | Counter | Previous | Final |
|---|---|---:|---:|
| Select, mount 10,000 options | Instructions | 4,947,520,000 | 5,071,920,000 |
| Select, close with 10 options | Instructions | 2,323,270 | 2,385,290 |
| Select, open with 1,000 options | Allocations | 31,780 | 31,781 |
| Select, open with 1,000 options | Instructions | 208,878,000 | 211,259,000 |
| Tabs, change with inactive content kept, n=500 | Instructions | 18,804,900 | 18,867,900 |

The first round-2 full verdict scored 94/100 over all 389 demos, with 29 graded FAIL. The orchestrator marked this capture provisional while STY-API corrected the verdict harness. Three badge variants exposed why the capture matters. For example, BadgeSecondary's selected React element was 69.8 × 20 px and the native badge was 70 × 20 px, but the judge included neighboring ink and reported a 102 px reference width. These results were reported to STY-API and excluded from the baseline rebuild.

The combobox chip reads a shared color role outside the component residual registry. Its eight sheet values are in `design/roles.tsv`, and the same decoder checks them for all five built presets. On the old Mira preset, the shape test failed because both schemes used Muted where the sheet requires MutedForeground at 10%. Correcting the fill raised ComboboxMultiple from 91.8 to 92.0 against the same Chrome capture, with both sides 320 × 28 px. This remained below its previous 93.0 floor and was reported to STY-API. All 24 design tests passed again plain and cold.

### Final Mira light verdict

The settled harness captured and judged all **389** demos on port 5740. Their mean was **94.7473**, which sets Mira's floor at **95/100**. The three selector-based badge variants each scored 100. The review's three baseline examples now record CalendarSystems 99.7, FieldSliderDemo 100 and MessageScrollerPreviousContext 89.4.

Every per-demo minimum comes from `target/shadcn-verdict/mira/all/verdict.json` (SHA-256 `891d980272436a4e5cb4df8d504ca04c6af035973ec69284da73ca310091bba8`). Against the uncommitted round-1 baseline, 54 entries rose, 331 held and four fell. Those four were CalendarPersian 78.0 → 77.9, CodeBlockWrap 100 → 99.2, CodeBlockHighlightedLines 100 → 99.8 and ComboboxMultiple 93.0 → 92.0. The full manifest comparison against the rebuilt file exited 0, and an independent regeneration produced no difference in either the 389 rows or the aggregate floor.

The full verdict command exited 1. Grades were 345 PASS, 16 WARN, two BETTER and 26 FAIL. **104** scores were below 99, so the target remains open. Seven demos scored zero: CalendarDemo, CalendarYearAndMonthSelector, ChartDemo, ChartBarDemo, InputOTPFormDemo, MessagePatternDemo and MessageScrollerAnimationDemo. The residual combobox chip-container padding is filed to STY-MIRA as issue 380 for its next round. The final shadcn library-and-test Clippy run passed with warnings denied. The shared measurement precedes the chip paint and scorer corrections; the orchestrator ruled out a second run this round.
