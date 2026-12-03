# STY-API: component gaps against shadcn React, found by the style and docs tasks (port lane, cap 2, 2026-12-03)

**Why.** The nova, maia, lyra, DOCS-REACT and STY-SHAPE tasks found gaps where a component, not a style value or a
demo, differs from the pinned React example (D185). They are filed against STY-API in `docs/issues.tsv`. The remaining
styles (mira, luma, rhea, sera) will hit the same gaps, so fix them once, in the component, for all styles.

**Read first.** `docs/m10/styles-brief.md` (rules for shared component edits), `docs/m10/styles-fields.md`,
`crates/shadcn/src/design/residual.tsv` and its shape test (D186: a new `Design` field needs the orchestrator's OK, its
eight upstream values and a residual row), and the issues below.

## Work list, in priority order (issue numbers = `docs/issues.tsv` line − 1)
1. **359, verdict crops.** 30 Lyra references cannot be scored (Card, 9 Formisch, 9 TanStack Form, 10 VeeValidate,
   NativeSelectInvalid), because their exterior samples alternate (e.g. RGB 230/255). Find why the React capture's
   surroundings alternate there, and fix the capture or fixture so that every reference crop scores. Do not
   loosen the comparator's 3-of-4 background rule. The other rows below floor in 359 come next.
2. **330, table columns.** `Track::Auto` sizes each row on its own; React shares column widths across the table. If
   this needs a gui layout contract (a shared column track), stop and file it with `guard.py issue`; it is engine
   lane (it is also POST-RELEASE 290). Do the shadcn side only.
3. **Combobox** inline input and editable chips; **chart** independent axes, tick margins and rounded bars (D185
   gaps from STY-LYRA).
4. 323 calendar MonthAndYear 310 vs 250; 324 native select 113 vs 117; 327 markdown leading inherited from its
   container; 331 InputOTP card intrinsic width; 333 ButtonGroupWithSelect intrinsic select trigger.
5. 325 and 329, message scroller opening position and content inset. First re-decide #325 against the BETTER rows it
   carries (issue 350), then fix.
6. 356 vega drift (code-block actions 8/6 vs React 12/8; NumberField shadow). Correct vega to React and re-check its
   floors (they may rise; they never fall without an orchestrator ruling). 357 and 360, the unread style
   differences: wire each into its component with a read field and a residual row. 361: fix the switch demo's
   stale debug snapshot.

At the cap, open items stay as issues with their current scores and causes.

## Acceptance
- Each fixed demo: vega and the four built styles (vega, nova, maia, lyra) at or above their floors on the touched
  pages; raise floors from verified scores; never lower them.
- Fixtures state only what the React example states: no Chrome-measured widths.
- Component tests plain and with `GUI_COLD_CHECK=1`. A run-time style switch still does 0 renders.
- `score.py --measure` exits 0: run it once, at the end, after asking the orchestrator for the window.
- `tools/public_api.py` snapshot updated for any API change. No backward compatibility.

**Lane: port, cap 2, one Codex review.** Claims: the component files and tests you need under `crates/shadcn/src`,
`crates/shadcn/tests`, `crates/shadcn/examples/docs` and `crates/shadcn/verdict` (ask the orchestrator to claim
each one; STY-MIRA runs at the same time and may hold some). Use `VERDICT_PORT=5730`. A gui change goes to
`guard.py issue`, not into a patch. Keep the tree compiling. Test narrowly (D106). Don't commit.

## Round 1 verification

- Issue 359. Lyra's square card and invalid-control rings painted into the specimen margin. Clipping at the specimen border box preserves the page background for the existing four exterior samples. All 30 formerly rejected reference interiors have identical ImageMagick pixel signatures before and after. The 34-demo Lyra capture on port 5730 scored every row. Three radio-group forms exposed the same nine-pixel native height deficit and scored 26.2. Their field titles used 1.375 leading where Lyra specifies 1.625.
- Issue 361. The coloured switch tracks now read their signals in a tracked restyle. The debug switch script completed all 14 frames plain and cold. The issue is marked fixed.
- Issue 333. All eight React sheets specify a 6 px select-trigger gap. The old native gap was 8 px. Maia's intrinsic currency trigger now yields a 292×36 group against 291×36 in React and scores 98 (previously 76). The fourteen-demo Maia button-group/select run passed its floors.
- Issue 327. Markdown inherits the enclosing line height. In Nova the bubble variants now measure 384×764 on both sides and score 99.7 or better (rounded verdict 100).
- Mira is enabled in the gallery. The locked docs example check passed, and the shadcn public API snapshot includes MIRA and the icon_sm_size setter.
- The calendar heading focus tests passed plain and cold, including keyboard navigation after a year range change. The React caption now sizes from its selected label. The Vue custom heading uses the native selector's intrinsic size.
- Issue 330 is superseded by engine issue 290. InputOTP's card-header containment dependency is already filed as 311. GPU plot bars currently expose a fixed radius on their far corners. The all-corner, tracked radius contract is filed under POST-RELEASE.
- Issue 356 is open. After the Vega shadow change, all five NumberField boxes retained their dimensions. Demo and Disabled decreased by 0.1, Currency by 0.3, Decimal by 0.2 and Percentage by 0.1. CodeBlockAnsi scored 97.6 against 97.7 as before. The committed floors still apply.

### Follow-up verification

- The three Lyra radio-group forms now have matching 449×401 boxes and all meet their individual floors. The slider fixture also reads the preset's description size. Lyra FieldSlider scores 99.7 with matching 320×57 boxes.
- The editable combobox keeps its editor mounted during selection. The single-selection demo scored 91.2, 91.1, 91.9 and 81.1 in Vega, Nova, Maia and Lyra. The multiple-selection demo scored 93.0, 92.6, 93.1 and 92.8. Removing a chip updates the model, returns focus to the editor and allows keyboard reselection. The scenario passed plain and cold. The cold gallery script completed 26 frames.
- Issues 323, 324, 327 and 333 are marked fixed. The Vue CalendarSystems heading retained its intrinsic height in each style. The Vega invalid native select now paints 116×36 against 117×36 in Chrome. BubbleVariants scored 99.7 in Vega, Nova and Maia with matching 384×764 boxes, and 99.6 in Lyra with matching 384×716 boxes.
- Chart callers now select the x tick margin, y axis and horizontal grid independently. The locked docs example compiles. The chart geometry and mounted hover tests passed plain and cold. All-corner GPU bar radii are recorded in engine issue 362.
- For D191 the default opening honours an explicit peek on an overflowing transcript. A short transcript remains fully visible and the default without a peek opens at the end. Eight message-scroller tests passed plain and cold. The Vega PreviousContext image still wraps its reply differently: native lacks the stable thin scrollbar gutter recorded in issue 172. Scrolled content insets need virtual-list support for extents, offsets, prepend anchors and visibility, recorded in issue 363 for issue 329.
- Issues 357 and 360 have component readers for the registered style values. The dropdown's minimum width is scoped to its main content. Small switches and open alert-dialog media follow live preset changes in the focused tests. The shape check reports 473 leaves, 217 residuals and zero unread leaves. The theme-switch scenario passed plain and cold.
- The Lyra CodeBlockHighlighting capture and native drawing both measure 448×186. The dark glyph pixels on the `"unit": "celsius"` line begin one physical pixel lower in native at 2×. The next line starts at the same pixel in both. The Vega NumberFieldCurrency control measures 188×54 on both sides. Its numeric glyphs start two physical pixels higher in native. The original floors are retained.
- Lyra ButtonGroupDemo and ButtonGroupWithPopover now score 100.0 each. The menu and popover wrappers previously received the joined-border style, leaving a second border on their actual trigger. Their fixtures now put the decorated trigger directly inside its button group. The Lyra interaction script passed plain and cold. All four pinned Chrome capture tests passed on port 5730.

The scoped verdict scored all 154 demos in each preset. The reports are in `target/sty-api-verify-{vega,nova,maia,lyra}/verdict.json`. The aggregate scores were 96, 95, 96 and 93 respectively. The remaining per-demo floor misses were eight in Vega, two in Nova, one in Maia and two in Lyra. Vega, Nova and Maia all measured BubbleAlignment at 99.9 against 100.0. Vega and Nova PreviousContext measured 64.6 and 65.2 against 69.5 and 70.4. The remaining misses were Vega NumberField and ANSI, and Lyra CodeBlockHeight and CodeBlockHighlighting.

| Demo | Vega | Nova | Maia | Lyra |
|---|---:|---:|---:|---:|
| BubbleVariants | 99.7 | 99.7 | 99.7 | 99.6 |
| ButtonGroupWithSelect | 98.2 | 98.2 | 98.4 | 87.2 |
| CalendarDemo | 88.7 | 91.7 | 86.3 | 90.5 |
| CalendarYearAndMonthSelector | 88.8 | 87.5 | 86.2 | 92.8 |
| CalendarPersian | 72.3 | 70.6 | 72.1 | 80.5 |
| ChartBarDemoAxis | 47.3 | 47.3 | 47.3 | 47.4 |
| ChartBarDemoLegend | 64.2 | 64.2 | 64.2 | 64.3 |
| ChartBarDemoTooltip | 68.0 | 68.0 | 68.0 | 67.9 |
| ComboboxDemo | 91.2 | 91.1 | 91.9 | 81.1 |
| ComboboxMultiple | 93.0 | 92.6 | 93.1 | 92.8 |
| NativeSelectInvalid | 92.2 | 94.4 | 96.8 | 87.4 |
| MessageScrollerPreviousContext | 64.6 | 65.2 | 65.8 | 89.8 |

The code-block and number-field pages contributed 30 scored rows per style. Vega, Maia and Lyra had no increases on these pages. Nova CodeBlockMarkdown scored 99.6 above its existing floor.

The final dropdown-menu, select and command rerun scored all five demos in each style and passed every per-demo floor. The shadcn API snapshot, locked docs check, crate clippy and ordinary scoreboard passed. The full shared check encountered formatting and clippy failures in `crates/chatcn`. Raised per-demo floors and the single measurement run await the orchestrator's baseline claim and measurement window. Paseo timed out on the requests. No floor was lowered.

The explicit round-one handoff used `notifyOnFinish: false`. Paseo timed out after 300 seconds, so delivery is unconfirmed.

### Resumed round 1

The pinned Vega React trace supersedes the earlier opening-position interpretation. In PreviousContext, React calls `scrollTo({top: 83, behavior: "auto"})` once. At that moment each message has its authored 160 px intrinsic placeholder height. Two rows, a 32 px gap and 48 px content padding give a 400 px scroll height in a 317 px viewport. With the fallback font the message heights become 109 and 238 px, then 132 and 260 px with Inter. The final scroll height is 472 px. The viewport stays at 83, exactly 72 px above the new end of 155. The peek spacer has zero height throughout. Disabling only the intrinsic placeholders in a diagnostic capture moved the initial offset to 110, leaving the 45 px difference caused by the font change.

OpeningPosition follows a different sequence. The four initial placeholders give a scroll height of 784 px in a 378 px viewport. React opens at 406, then its effect requests the third message with a 64 px margin and scrolls to 320. When the content shrinks to 640 px, Chrome clamps that offset to 262. With placeholders disabled, the same two commands land at 262 and 111. Neither demo requests a default jump to the last message with a previous-turn peek.

The native scroller measures its visible rows on its first layout. Its default is End, and a free reader keeps their offset on subsequent growth. A new regression opens a transcript with explicit margin and peek, grows the last reply by 72 px, and checks both the preserved position and the newly scrollable end. All eight scroller scenarios passed plain and cold. D192 supersedes D191 and accepts this behavior. Issue 325 is fixed, and both BETTER rows cite D192. The native content inset for #329 is tracked by #363. InputOTP containment for #331 is tracked by #311. Both originating issue rows link their engine owner.

On the unchanged Chrome captures, the corrected PreviousContext scores are 63.8, 70.4, 64.3 and 89.8 in Vega, Nova, Maia and Lyra. OpeningPosition scores 64.7, 66.3, 62.7 and 67.8. The reports are in `target/sty-api-opening-{vega,nova,maia,lyra}/verdict.json`. These results supersede the message-scroller rows above.

All 65 native Vega specimen PNGs on the 14 style-reader pages matched the pre-task release executable byte for byte. The paired raw outputs are in `target/sty-api-before-raw-vega` and `target/sty-api-residual-raw-vega`. All 65 demos meet their per-demo floors in Nova, Maia and Lyra. The shadcn API snapshot was regenerated after the reader and scroller changes. The locked docs example check passed.

The four per-demo baselines have 106 verified raises: 14 Vega, 37 Nova, 12 Maia and 43 Lyra. Each changed value equals the score in the final scoped reports. The two D192 rows retain their numeric floors. Aggregate floors require a full verdict for the style.

For #356, the pinned Vue input computes a 36 px control, 14 px Inter with 20 px leading, 4/10 px padding and a single black 5% shadow at (0, 1) with 2 px blur. That matches Vega's Xs shadow. A comparison against the pre-task binary on the same reference shows that the shadow correction changes the verdict's denominator. All five controls keep exactly the same mismatch mask after accounting for crop origin. In Currency the differing pixels stay at 482 while the number of pixels classed as ink falls from 5,516 to 5,362. The score consequently moves from 91.3 to 91.0. Disabled, Decimal, Percentage and Demo retain 49, 166, 120 and 74 differing pixels respectively. The one-logical-pixel text offset is tracked by #187. Issue 356 remains open against its existing numeric floors.

The pre-task and current renderers both score Lyra CodeBlockHeight at 99.4 and CodeBlockHighlighting at 99.2 against the same Chrome references. Issue 321 records their dependence on the specimen's fractional page origin. Vega CodeBlockAnsi scores 97.6 on both renderers. The same paired check for BubbleAlignment yields 100.0 before and 99.9 after in Vega, Nova and Maia. Reports are in `target/sty-api-pre-task-{vega,nova,maia,lyra}`.

The provisional shared measure exposed an extra binding on dropdown open. The root dropdown now tracks its minimum width and panel padding together. The release menu harness reports 14 bindings on open, 2 on highlight and 14 on submenu, with zero setups and unmounts on every step. Opening previously took 16 in the provisional run against a limit of 15. The mounted tests exercise the 12 approved fields, including command and combobox items in the same dialog, with a live preset switch. The scroller verdict grades both D192 demos BETTER in all four styles. Source edits have stopped for the orchestrator's final shared measurement and Codex review.

### Mira follow-up

The Mira full report at `target/shadcn-verdict/mira/all/verdict.json` recorded the following scores below 99 on the six pages requested for follow-up. These scores date from the full capture before D192.

| Page | Demo and score |
|---|---|
| Calendar | CalendarDemo 0.0, CalendarYearAndMonthSelector 0.0, CalendarPersianDemo 78.0, CalendarSystems 0.0, CalendarDateAndTimePicker 98.0 |
| Chart | ChartDemo 0.0, ChartBarDemo 0.0, ChartBarDemoAxis 47.4, ChartBarDemoLegend 64.3, ChartBarDemoTooltip 67.9 |
| Table | DataTableDemo 61.1, TableDemo 0.0 |
| Combobox | ComboboxDemo 0.0, ComboboxMultipleDemo 93.0 |
| Bubble | BubbleDemo 92.1, BubbleVariantsDemo 0.0 |
| MessageScroller | PreviousContext 64.6, Animation 0.0, Commands 75.1, LoadHistory 94.0, OpeningPosition 61.9, Scrollable 74.2, Visibility 69.3, GroupChat 93.1 |

All eight pinned `cn-code-block-title` rules specify a text-size step with its default leading. Vega, Nova, Maia, Luma, Rhea and Sera use `text-sm` on a regular block and `text-xs` on a small block. Lyra and Mira use `text-xs` at both sizes. The declarations are at lines 1713/1713/1710/1688/1715/1709/1709/1700 in registry order. The mounted regression reproduced a 19.5 px Mira title line against the 16 px step before the fix. The shadcn API snapshot now includes both the extra-small input-group icon corner and its setter.

The release gallery scored 25 code-block demos in each of the five built styles. Mira's page score rose from 57 to 98 against the same Chrome capture. Nineteen demos improved and six held their scores. The header now measures 448×141 on both sides and rose from 41.2 to 96.8. Streaming rose from 6.5 to 99.9. STY-MIRA can raise the 19 Mira baselines from `target/sty-api-code-mira/verdict.json`. All 100 scores for Vega, Nova, Maia and Lyra matched their pre-fix values. The existing Vega ANSI and two Lyra misses remain recorded above.

All 28 command, dropdown-menu and combobox verdicts met their floors in Vega, Nova, Maia and Lyra. All 65 Vega specimen PNGs for the approved style readers matched the pre-task release byte for byte. The five mounted style tests passed plain and cold, including the title test's zero-render switch across all five presets. The locked release gallery build, focused clippy and formatting checks passed. The regenerated shadcn snapshot includes the fields and setters for `InputGroupParts::icon_xs_corner` and `ToggleParts::small_text`.

### Table line height

All eight pinned `cn-table` and `cn-table-caption` rules use the size step's default leading. Mira and Lyra use 12/16 px and the other six use 14/20 px. Before the change the mounted Mira invoice text measured 12/19.5 px. The table root and empty state now resolve the step in their existing content binding, and the caption resolves the same step in its existing text metrics. The mounted regression checks a regular cell, the empty state and the caption while switching Mira and Vega. It passed plain and cold with zero additional component renders.

The initial React DataTable capture failed because Vite could no longer resolve `@tanstack/react-table`. The verdict directory's entire `node_modules` was missing. The cause of its removal is unknown. With captures idle, the harness's `npm ci` restored 564 packages from the lockfile. Restarting the Vite server on port 5730 restored module resolution, and all ten React table captures succeeded.

| Style | TableDemo before → after | DataTableDemo before → after |
|---|---:|---:|
| Vega | 100.0 → 100.0 | 57.6 → 57.6 |
| Nova | 100.0 → 100.0 | 57.0 → 57.0 |
| Maia | 88.5 → 88.5 | 59.6 → 59.6 |
| Lyra | 90.9 → 90.9 | 61.6 → 61.6 |
| Mira | 0.0 → 90.9 | 61.1 → 61.3 |

Mira TableDemo shrank from 768×350 to Chrome's 768×320. The reports in `target/sty-api-table-pin-{vega,nova,maia,lyra,mira}/verdict.json` use the same captures as their paired pre-fix reports. The Nova and Lyra DataTable floors rose from 0.0 to 57.0 and 61.6, bringing this task to 108 verified per-demo raises in the four established styles. STY-MIRA owns the two Mira raises. Maia DataTable's existing 59.6 against its 74.8 floor remains with issues 359 and 290. The table run covers two demos per style, so it supplies no full-gallery score for `floor.tsv`.

## Round 2

Both editable-combobox repros failed before the fix. Clearing the selected Next.js text left `Some("Next.js")` in the model. Backspace in the already empty multiple-selection editor left both Alpha and Beta selected. The inline editor now opts into selection editing through the primitive. Its existing text watcher distinguishes user edits from programmatic resets and composition. A user edit to empty clears the single selection. Backspace on an empty chips field removes only the final value and clears the list highlight. Deleting the final character of a nonempty search preserves the chips. Three mounted shadcn tests, twelve primitive combobox tests and the autocomplete scenario passed plain and cold. The direct primitive tests cover programmatic clear and reset, popup search retaining a selection after an empty edit, and Backspace during IME preedit versus after commit. The locked chatcn check and all-targets shadcn clippy with denied warnings passed. The primitives API snapshot includes the new option and its setter.

Each native specimen mounts alone at (32,32) logical px, matching the reference canvas. The comparison includes 16 logical px of real exterior paint on each side. It samples the page background 32 px from the border box using the existing three-of-four agreement rule. In Lyra NativeSelectInvalid, the physical strip (50,63) through (309,63) contains 212 pixels of RGB(250,204,206) and 48 white pixels again. The left and bottom probes at (63,94) and (100,128) are pink too. The invalid select scores 90.7 against its former 87.4 floor. All 30 formerly rejected Lyra specimens have numeric scores.

The origin regression prepends a spacer with 0, ¼, ½ or ¾ extra logical px to the real BubbleAlignment, CodeBlockHeight and CodeBlockHighlighting pages. Each set of four native captures has identical pixels. Issue 321 is fixed. At the common origin the 14 px BubbleAlignment variants score 99.9 and CodeBlockHeight/Highlighting score 99.4/99.2 in the four established presets. The remaining glyph scanline discrepancy is tracked separately as minor GUI text issue 378. The second Vega bubble's first line matches Chrome best one physical pixel above it, and its second line one below. Both line boxes have the pinned 22.75 px leading.

The final Lyra invalid-select comparison retains 1,104 ring-coloured pixels in the 244×100 reference crop and 1,096 in native. In both scored images the top (20,16), left (16,36) and bottom (30,82) samples are RGB(250,204,206). The selector regression compares actual screenshots of a badge's exterior frame. A neighbouring badge's green shadow leaves that frame byte-identical while masked. Adding the selected badge's red ring changes it, and deliberately unmasking the neighbour changes it again. A native test paints an overlapping sibling on the gallery page and verifies that the isolated crop removes its ink while retaining the selected ring. All ten Rust verdict tests and five browser capture tests passed.


### Scoped floors after issue 321

The fixed-origin run scored all 249 requested specimens on port 5730. The table records the one-time **harness 321 (fixed origin), old → new** per-demo floors in the four established styles. ComboBox rows record verified raises under the regular component rule. An empty cell means that style’s floor held or the demo was outside its scoped run. Reports are in `target/sty-api-r2-{vega,nova,maia,lyra,mira}/verdict.json`.

| Demo | Vega | Nova | Maia | Lyra |
|---|---:|---:|---:|---:|
| BubbleAlignmentDemo | 100.0 → 99.9 | 100.0 → 99.9 | 100.0 → 99.9 |  |
| BubbleVariantsDemo | 99.7 → 99.6 | 99.7 → 99.6 |  |  |
| CodeBlockActionsDemo | 97.8 → 97.9 | 93.0 → 93.1 | 97.8 → 97.9 | 94.2 → 93.6 |
| CodeBlockAnsiDemo |  |  |  | 98.6 → 98.5 |
| CodeBlockChatDemo | 100.0 → 99.6 | 100.0 → 99.6 | 100.0 → 99.6 |  |
| CodeBlockDemo | 99.1 → 99.0 | 99.1 → 99.0 | 99.1 → 99.0 |  |
| CodeBlockDestructiveDemo | 100.0 → 99.3 | 100.0 → 99.3 | 100.0 → 99.3 | 100.0 → 99.3 |
| CodeBlockHeightDemo | 100.0 → 99.4 | 100.0 → 99.4 | 100.0 → 99.4 | 100.0 → 99.4 |
| CodeBlockHighlightedLinesDemo | 100.0 → 99.8 | 100.0 → 99.8 | 100.0 → 99.8 | 100.0 → 99.8 |
| CodeBlockHighlightingDemo | 100.0 → 99.2 | 100.0 → 99.2 | 100.0 → 99.2 | 100.0 → 99.2 |
| CodeBlockLanguagesDemo | 100.0 → 98.7 | 100.0 → 98.7 | 100.0 → 98.7 |  |
| CodeBlockMarkdownDemo |  | 99.6 → 99.9 |  |  |
| CodeBlockRTLDemo | 96.9 → 97.1 | 96.9 → 97.1 | 96.9 → 97.1 | 96.5 → 98.0 |
| CodeBlockSizeDemo | 97.3 → 96.8 | 97.3 → 96.7 | 97.3 → 96.8 | 98.0 → 97.4 |
| CodeBlockStreamingDemo |  |  |  | 100.0 → 99.9 |
| CodeBlockWrapDemo | 100.0 → 99.2 | 100.0 → 99.2 | 100.0 → 99.2 | 100.0 → 99.2 |
| ComboboxDemo | 91.2 → 91.8 |  |  |  |
| ComboboxMultipleDemo | 93.0 → 93.4 |  |  |  |
| ComboboxTimezoneDemo | 89.8 → 90.2 |  |  |  |
| FormischCheckbox |  |  |  | 97.8 → 98.1 |
| FormischDemo |  |  |  | 98.3 → 98.5 |
| FormischRadioGroup |  |  |  | 93.7 → 100.0 |
| FormischTextarea |  |  |  | 99.8 → 99.9 |
| TanStackFormCheckbox |  |  |  | 97.8 → 98.1 |
| TanStackFormDemo |  |  |  | 98.3 → 98.5 |
| TanStackFormRadioGroup |  |  |  | 93.7 → 100.0 |
| TanStackFormTextarea |  |  |  | 99.8 → 99.9 |
| VeeValidateCheckboxDemo |  |  |  | 97.8 → 98.1 |
| VeeValidateDemo |  |  |  | 98.3 → 98.5 |
| VeeValidateRadioGroupDemo |  |  |  | 93.7 → 100.0 |
| VeeValidateTextareaDemo |  |  |  | 99.8 → 99.9 |
| NativeSelectInvalidDemo |  |  |  | 87.4 → 90.7 |

This updates 65 floors (16 Vega, 14 Nova, 12 Maia and 23 Lyra). Vega CodeBlockAnsi scored 97.6 before and after isolation. Its existing 97.7 floor and issue 356 stay in place. All 30 formerly rejected Lyra demos meet their new and prior floors. Secondary, Destructive and Outline badges all score 100 in all five styles. The unmasked provisional Mira run had scored those three 0, 0 and 25. Their final reference/native ink widths match at 70, 73 and 52 px respectively.

STY-MIRA owns the Mira baseline and aggregate. The table below records each difference between the incoming Mira floor and our scoped final measurement. The earlier code-block title and Markdown changes also contribute to these scores. The third column shows the round-one code-block score where available.

| Mira demo | Incoming floor → final score | Round-one code-block score |
|---|---:|---:|
| BubbleVariantsDemo | 0.0 → 99.5 |  |
| CodeBlockHeaderDemo | 41.2 → 96.8 | 96.8 |
| CodeBlockDiffDemo | 76.9 → 99.9 | 99.9 |
| CodeBlockDestructiveDemo | 31.9 → 99.0 | 99.6 |
| CodeBlockSizeDemo | 44.6 → 97.0 | 97.6 |
| CodeBlockWrapDemo | 100.0 → 99.2 | 100.0 |
| CodeBlockHighlightedLinesDemo | 100.0 → 99.8 | 100.0 |
| CodeBlockStartLineDemo | 37.7 → 100.0 | 100.0 |
| CodeBlockDemo | 77.2 → 99.1 | 99.1 |
| CodeBlockActionsDemo | 34.3 → 93.2 | 93.7 |
| CodeBlockAnsiDemo | 43.3 → 98.2 | 98.4 |
| CodeBlockHeightDemo | 38.7 → 99.2 | 99.2 |
| CodeBlockHighlightingDemo | 43.7 → 99.2 | 99.2 |
| CodeBlockLanguagesDemo | 7.7 → 98.7 | 98.7 |
| CodeBlockChatDemo | 55.7 → 99.7 | 99.7 |
| CodeBlockShowMoreDemo | 43.2 → 99.6 | 99.6 |
| CodeBlockShowMoreScrollDemo | 43.2 → 99.6 | 99.6 |
| CodeBlockTabsDemo | 52.4 → 98.1 | 98.1 |
| CodeBlockRTLDemo | 56.5 → 97.4 | 95.8 |
| CodeBlockTypesetDemo | 55.4 → 98.1 | 98.1 |
| CodeBlockStreamingDemo | 6.5 → 99.8 | 99.9 |
| CodeBlockMarkdownDemo | 46.3 → 80.1 | 82.6 |
| ComboboxDemo | 0.0 → 87.6 |  |
| ComboboxMultipleDemo | 93.0 → 92.0 |  |

Mira ComboboxMultiple scored 91.8 in both the pre-round-two binary and the initial isolated build. STY-MIRA's correction to the chip fill brought it to 92.0 against the incoming 93.0 floor. Issue 380 records the remaining chips-container inset with its eight pinned values. STY-MIRA owns that correction after this claim is released.

## Round 3 · same-executable floor audit

The old fractional-page harness reproduced the original floor on 57 of the 65 rows. On those 57, switching harnesses reproduced the round-two movement with identical component code. Three Lyra radio-group forms already scored 100.0 under the old harness and held 100.0 in isolation. Their raises from 93.7 stand as ordinary verified improvements.

Five rows missed their original floors under **both** harnesses. Their 100.0 floors are restored. The baseline comparator reports exactly those five misses across the four styles. Round one's pre-task comparison found that BubbleAlignment went from 100.0 to 99.9 on the fractional page in Vega, Nova and Maia. Lyra CodeBlockHeight and CodeBlockHighlighting already scored 99.4 and 99.2 before this task. Issue #378 tracks the residual text placement. All 65 isolated scores reproduced their round-two values.

**Method.** One locked release build from the shared checkout at `f7e07737` included both capture paths and the verdict harness's four optional icon libraries. The retained executable is `target/sty-api-r3-verdict-bin`. Its SHA-256 before and after all eight runs was `dd2c8ea0ce771ea0c7f276498a40768bd54d62a11356e2d60bc9e0c842fa54d0`. Each pair used the same style defaults, tolerance, 2× scale and pinned clock (1795176000000, UTC). On port 5730, Chrome took both references from a single settled page, first with the exterior visible, then with the former specimen clip. Across all 65 pairs, 55 reference interiors matched byte for byte. In the other ten pairs, at most 16 pixels per specimen differed by at most two RGB levels.

The old path rendered the full native gallery page, cropped both border boxes and sampled the adjacent background. The new path rendered the single native specimen at (32,32), compared 16 logical px of exterior on both sides and sampled background 32 px away. The eight reports and their input and scored PNGs are under `target/sty-api-r3-{old,new}-{vega,nova,maia,lyra}/`. The temporary switches were removed after capture and the restored docs example passed its locked Cargo check.

**CodeBlockDestructive.** All four styles scored 100.0 on the old path and 99.3 on the isolated path. In each style the two Chrome reference interiors were byte-identical. The new crop exposed one more logical pixel of vertical reference ink. Native ink height held steady, and differing ink rose from 0.00% to 0.68%. The former body role already used step leading in these four presets. Applying `Leading::Step` therefore preserves the title line height in each. The four 99.3 resets stand.

| Style | React title box (CSS px) | Native title box (logical px, inspection display) | Title leading before → after (px) | Chrome ink height old → isolated (px) | Native ink height in both (px) |
|---|---:|---:|---:|---:|---:|
| Vega | 33.0625 × 20 | 33 × 20 | 20 → 20 | 198 → 199 | 198 |
| Nova | 33.0625 × 20 | 33 × 20 | 20 → 20 | 190 → 191 | 190 |
| Maia | 33.0625 × 20 | 33 × 20 | 20 → 20 | 198 → 199 | 198 |
| Lyra | 28.34375 × 16 | 28 × 16 | 16 → 16 | 186 → 187 | 186 |

The following table supersedes the round-two floor table. Demo names omit the common `.vue` extension. A cause of “Harness 321” means the old harness on this executable reproduced the original floor and the isolated harness on the same executable reproduced the new floor.

| Style | Page/demo | Old harness | Isolated harness | Old floor | Final floor | Cause |
|---|---|---:|---:|---:|---:|---|
| Vega | `bubble/BubbleVariantsDemo` | 99.7 | 99.6 | 99.7 | 99.6 | Harness 321 |
| Vega | `bubble/BubbleAlignmentDemo` | 99.9 | 99.9 | 100.0 | 100.0 | Bubble regression · #378 |
| Vega | `code-block/CodeBlockDestructiveDemo` | 100.0 | 99.3 | 100.0 | 99.3 | Harness 321 · exterior paint |
| Vega | `code-block/CodeBlockSizeDemo` | 97.3 | 96.8 | 97.3 | 96.8 | Harness 321 |
| Vega | `code-block/CodeBlockWrapDemo` | 100.0 | 99.2 | 100.0 | 99.2 | Harness 321 |
| Vega | `code-block/CodeBlockHighlightedLinesDemo` | 100.0 | 99.8 | 100.0 | 99.8 | Harness 321 |
| Vega | `code-block/CodeBlockDemo` | 99.1 | 99.0 | 99.1 | 99.0 | Harness 321 |
| Vega | `code-block/CodeBlockActionsDemo` | 97.8 | 97.9 | 97.8 | 97.9 | Harness 321 |
| Vega | `code-block/CodeBlockHeightDemo` | 100.0 | 99.4 | 100.0 | 99.4 | Harness 321 |
| Vega | `code-block/CodeBlockHighlightingDemo` | 100.0 | 99.2 | 100.0 | 99.2 | Harness 321 |
| Vega | `code-block/CodeBlockLanguagesDemo` | 100.0 | 98.7 | 100.0 | 98.7 | Harness 321 |
| Vega | `code-block/CodeBlockChatDemo` | 100.0 | 99.6 | 100.0 | 99.6 | Harness 321 |
| Vega | `code-block/CodeBlockRTLDemo` | 96.9 | 97.1 | 96.9 | 97.1 | Harness 321 |
| Vega | `combobox/ComboboxDemo` | 91.2 | 91.8 | 91.2 | 91.8 | Harness 321 · verified raise |
| Vega | `combobox/ComboboxMultipleDemo` | 93.0 | 93.4 | 93.0 | 93.4 | Harness 321 · verified raise |
| Vega | `combobox/ComboboxTimezoneDemo` | 89.8 | 90.2 | 89.8 | 90.2 | Harness 321 · verified raise |
| Nova | `bubble/BubbleVariantsDemo` | 99.7 | 99.6 | 99.7 | 99.6 | Harness 321 |
| Nova | `bubble/BubbleAlignmentDemo` | 99.9 | 99.9 | 100.0 | 100.0 | Bubble regression · #378 |
| Nova | `code-block/CodeBlockDestructiveDemo` | 100.0 | 99.3 | 100.0 | 99.3 | Harness 321 · exterior paint |
| Nova | `code-block/CodeBlockSizeDemo` | 97.3 | 96.7 | 97.3 | 96.7 | Harness 321 |
| Nova | `code-block/CodeBlockWrapDemo` | 100.0 | 99.2 | 100.0 | 99.2 | Harness 321 |
| Nova | `code-block/CodeBlockHighlightedLinesDemo` | 100.0 | 99.8 | 100.0 | 99.8 | Harness 321 |
| Nova | `code-block/CodeBlockDemo` | 99.1 | 99.0 | 99.1 | 99.0 | Harness 321 |
| Nova | `code-block/CodeBlockActionsDemo` | 93.0 | 93.1 | 93.0 | 93.1 | Harness 321 |
| Nova | `code-block/CodeBlockHeightDemo` | 100.0 | 99.4 | 100.0 | 99.4 | Harness 321 |
| Nova | `code-block/CodeBlockHighlightingDemo` | 100.0 | 99.2 | 100.0 | 99.2 | Harness 321 |
| Nova | `code-block/CodeBlockLanguagesDemo` | 100.0 | 98.7 | 100.0 | 98.7 | Harness 321 |
| Nova | `code-block/CodeBlockChatDemo` | 100.0 | 99.6 | 100.0 | 99.6 | Harness 321 |
| Nova | `code-block/CodeBlockRTLDemo` | 96.9 | 97.1 | 96.9 | 97.1 | Harness 321 |
| Nova | `code-block/CodeBlockMarkdownDemo` | 99.6 | 99.9 | 99.6 | 99.9 | Harness 321 |
| Maia | `bubble/BubbleAlignmentDemo` | 99.9 | 99.9 | 100.0 | 100.0 | Bubble regression · #378 |
| Maia | `code-block/CodeBlockActionsDemo` | 97.8 | 97.9 | 97.8 | 97.9 | Harness 321 |
| Maia | `code-block/CodeBlockChatDemo` | 100.0 | 99.6 | 100.0 | 99.6 | Harness 321 |
| Maia | `code-block/CodeBlockDemo` | 99.1 | 99.0 | 99.1 | 99.0 | Harness 321 |
| Maia | `code-block/CodeBlockDestructiveDemo` | 100.0 | 99.3 | 100.0 | 99.3 | Harness 321 · exterior paint |
| Maia | `code-block/CodeBlockHeightDemo` | 100.0 | 99.4 | 100.0 | 99.4 | Harness 321 |
| Maia | `code-block/CodeBlockHighlightedLinesDemo` | 100.0 | 99.8 | 100.0 | 99.8 | Harness 321 |
| Maia | `code-block/CodeBlockHighlightingDemo` | 100.0 | 99.2 | 100.0 | 99.2 | Harness 321 |
| Maia | `code-block/CodeBlockLanguagesDemo` | 100.0 | 98.7 | 100.0 | 98.7 | Harness 321 |
| Maia | `code-block/CodeBlockRTLDemo` | 96.9 | 97.1 | 96.9 | 97.1 | Harness 321 |
| Maia | `code-block/CodeBlockSizeDemo` | 97.3 | 96.8 | 97.3 | 96.8 | Harness 321 |
| Maia | `code-block/CodeBlockWrapDemo` | 100.0 | 99.2 | 100.0 | 99.2 | Harness 321 |
| Lyra | `code-block/CodeBlockDestructiveDemo` | 100.0 | 99.3 | 100.0 | 99.3 | Harness 321 · exterior paint |
| Lyra | `code-block/CodeBlockSizeDemo` | 98.0 | 97.4 | 98.0 | 97.4 | Harness 321 |
| Lyra | `code-block/CodeBlockWrapDemo` | 100.0 | 99.2 | 100.0 | 99.2 | Harness 321 |
| Lyra | `code-block/CodeBlockHighlightedLinesDemo` | 100.0 | 99.8 | 100.0 | 99.8 | Harness 321 |
| Lyra | `code-block/CodeBlockActionsDemo` | 94.2 | 93.6 | 94.2 | 93.6 | Harness 321 |
| Lyra | `code-block/CodeBlockAnsiDemo` | 98.6 | 98.5 | 98.6 | 98.5 | Harness 321 |
| Lyra | `code-block/CodeBlockHeightDemo` | 99.4 | 99.4 | 100.0 | 100.0 | Pre-existing Lyra regression · #378 |
| Lyra | `code-block/CodeBlockHighlightingDemo` | 99.2 | 99.2 | 100.0 | 100.0 | Pre-existing Lyra regression · #378 |
| Lyra | `code-block/CodeBlockRTLDemo` | 96.5 | 98.0 | 96.5 | 98.0 | Harness 321 |
| Lyra | `code-block/CodeBlockStreamingDemo` | 100.0 | 99.9 | 100.0 | 99.9 | Harness 321 |
| Lyra | `form_formisch/FormischDemo` | 98.3 | 98.5 | 98.3 | 98.5 | Harness 321 |
| Lyra | `form_formisch/FormischTextarea` | 99.8 | 99.9 | 99.8 | 99.9 | Harness 321 |
| Lyra | `form_formisch/FormischRadioGroup` | 100.0 | 100.0 | 93.7 | 100.0 | Raise present in both runs |
| Lyra | `form_formisch/FormischCheckbox` | 97.8 | 98.1 | 97.8 | 98.1 | Harness 321 |
| Lyra | `form_tanstack/TanStackFormDemo` | 98.3 | 98.5 | 98.3 | 98.5 | Harness 321 |
| Lyra | `form_tanstack/TanStackFormTextarea` | 99.8 | 99.9 | 99.8 | 99.9 | Harness 321 |
| Lyra | `form_tanstack/TanStackFormRadioGroup` | 100.0 | 100.0 | 93.7 | 100.0 | Raise present in both runs |
| Lyra | `form_tanstack/TanStackFormCheckbox` | 97.8 | 98.1 | 97.8 | 98.1 | Harness 321 |
| Lyra | `form_vee/VeeValidateDemo` | 98.3 | 98.5 | 98.3 | 98.5 | Harness 321 |
| Lyra | `form_vee/VeeValidateTextareaDemo` | 99.8 | 99.9 | 99.8 | 99.9 | Harness 321 |
| Lyra | `form_vee/VeeValidateRadioGroupDemo` | 100.0 | 100.0 | 93.7 | 100.0 | Raise present in both runs |
| Lyra | `form_vee/VeeValidateCheckboxDemo` | 97.8 | 98.1 | 97.8 | 98.1 | Harness 321 |
| Lyra | `native-select/NativeSelectInvalidDemo` | 87.4 | 90.7 | 87.4 | 90.7 | Harness 321 · invalid ring |
