# STY-SERA

Port Sera from the pinned React sheet with the D185 Vue fallbacks. Target a raw light mean of at least 99 across all 389 demos. Use the existing typed design, inherited text case, and D186 evidence rules. Verify live preset switching, typography and the eight-preset shape gate plain and cold. Compare changed shared readers against the established presets on the affected pages. Derive the baseline and rounded floor from one complete final report. Coordinate the shared precommit check and canonical measurement after the code settles.

## Round 1 preset

The preset reads the React sheet at `45bbf9ba` and the D185 Vue fallbacks at `d1bf1b3a`. The default theme radius is zero. The controls are 28/36/40/44 px tall with 12/16/24/32 px button padding. Buttons, text-only badges, and card titles apply uppercase through inherited text case. The alert title uses sentence case at 14 px and weight 600. The registered inline label role matches the sentence-case peer rules for checkbox, radio, and switch.

Fields use an underline, zero horizontal inset, and the 150 ms text-and-border transition. OTP slots are separate with a 4 px gap. The modal and menus use square corners and medium shadows. Card insets are 32 px, field-group gaps are 40 px, and both the progress and slider tracks are 2 px. Menu rows are 12 × 8 px. The Sera column for `cn-empty-title` includes the pinned uppercase utility.

D211 adds `parts.alert.kind`. The Sera accent uses the renderer's edge bar above the existing border. It spans the outer left edge at 2 px and reads foreground for the default variant and destructive for the destructive variant in both schemes. D212 extends `parts.check.size` to checkbox and radio. Their outer size is 18 px in Sera and 16 px in the other seven presets. The checkbox glyph remains 14 px and the Sera radio dot is 8 px. The checkbox also reads its existing registered corner.

Thirteen targeted tests passed plain and with `GUI_COLD_CHECK=1`. The production shape gate checked 224 residual and 28 role rows across all eight presets. The mounted regressions sampled the two stripe columns at both ends of both alerts in light and dark, checked 16 → 18 → 16 px controls and their 14 px and 8 px indicators, and exercised inherited case on button, badge, and card text. Setup and unmount counts stayed constant through the preset switches.

### Full checkpoint

One complete light verdict from the retained release executable judged **389 of 389** demos. It used 351 pinned React specimens and 38 mapped Vue specimens. The mean is **85.6969/100**, with 275 PASS, 35 WARN, 2 BETTER and 77 FAIL. The **389** baseline rows match the report exactly. The rounded Sera floor is **86**. There are 163 scores below 99. The five Chart demos (#362, #389) and `InputOTPFormDemo.vue` (#311, #397) lose 420.4 summed score points and cap the raw mean at 98.9193 if those six scores hold. [Full report](../../target/shadcn-verdict/sty-sera-r1/sera/verdict.json) · [Run metadata](../../target/shadcn-verdict/sty-sera-r1/sera/run.json)

### Established-style controls

The same-reference controls judged 48 demos on nine pages for each established preset. They cover alert, checkbox, radio, field, label, table, and the three form adapters. Twelve scores rose by 0.1 and three fell by 0.1. The crossings required a checkpoint decision under #517. [Floor audit](../../target/shadcn-verdict/sty-sera-r1/scope/same-reference-floor-audit.json)

| `DataTableDemo.vue` | Retained control | Candidate | Established floor |
| --- | ---: | ---: | ---: |
| Maia | 59.6 | 59.5 | 74.8 |
| Lyra | 61.6 | 61.5 | 61.6 |
| Rhea | 71.6 | 71.5 | 71.6 |

Maia's retained control already misses its historical floor by 15.2 points. The 0.1-point candidate loss is additional. In all three styles the only changed pixels lie in the six selection-checkbox regions. The pinned DataTable passes checked state and labels without a corner override. Native selection cells set cell padding and alignment without overriding the checkbox. The retained and candidate mounts keep identical 16 × 16 px bounds and show radius 4 px in the control, then 6 px in Maia, zero in Lyra and 5 px in Rhea. Those candidate radii match the pinned `cn-checkbox` hooks. The paired 2× native and reference crops, pixel coordinates and mounted node dumps are retained. [DataTable evidence](../../target/shadcn-verdict/sty-sera-r1/scope/table-corner-evidence/crops-and-coordinates.json)

### Round 1 checkpoint decision

D214 authorizes the round-one checkpoint for the retained Maia, Lyra and Rhea DataTable pairs. The independent review and numeric comparator both returned FAIL. For each pair, the mismatch mask stayed identical and the corrected corners reduced RGB error within the six changed checkbox regions (Maia 72%, Lyra 52%, Rhea 24%). Issue #517 tracks the numeric misses, including Maia's earlier deficit. The original scores and floors apply to future captures and release.

The shared measurement recorded 342 counters over 75 cases, with zero gated regressions or failed commands. The default workspace check failed on the missing ChatCN test method `ChartSpec::scatter` and two denied indexing operations in the GUI reactive runtime. Clippy stopped before analyzing shadcn. Formatting, motion, API checks, doctests, dependency bans, Design shape and scoreboard ratchets passed. See `sty-sera-r1-check.log` and `sty-sera-r1-measure.log`.

### Round 2 candidates

- `FormischTextarea.vue`, `TanStackFormTextarea.vue` and `VeeValidateTextareaDemo.vue` each score 44.7, with 450 × 450 px of native ink against 450 × 456 px in Chrome. Both descriptions wrap onto two lines. Sera alone declares `leading-relaxed` on `cn-card-description`. The other seven inherit their current leading. The shared `text.description` role also feeds alert and field text, so changing it for Sera would affect those readers. The existing `trace.body_leading` residual has a different eight-sheet vector. A card-specific override would preserve the seven inherited treatments. The queued reader is `card.rs` under #518.
- `AlertDemo.vue` scores 55.0 at 448 × 192 px against 448 × 196 px. `AlertDestructive.vue` scores 67.8 at 448 × 88 px against 448 × 90 px. The pinned alert row gap is 2/2/2/2/2/2/2/4 px in registry order. The native row gap is 2 px. `space.s0_5` is 1 px in Lyra and 2 px in Sera, and `space.s1` is 4 px in Vega. Neither spacing role matches the alert vector. The stripe governs paint independently of row spacing. Tracked in #519.
- The eight Marker demos lose 756.5 summed points and the six Breadcrumb demos lose 588.9. React `cn-marker` and `cn-breadcrumb-list` have identical typography across all eight sheets. They use normal-weight sans text with normal tracking as written in the first seven presets. The size is 14 px in Vega, Nova, Maia, Luma and Rhea, and 12 px in Lyra and Mira. Only Mira uses relaxed leading. Sera uses 12 px with standard leading, uppercase and wide tracking. `text.body` and `text.field` agree in the first seven and differ only in Sera, where both are 14 px with normal tracking as written. No existing full role matches across all eight. The pinned Vue `cn-breadcrumb-list` has the same vector. Its mapped `BreadcrumbResponsiveDemo.vue` uses that list role through the base ReKa component and scores 0 at 410 × 14 px against 428 × 10 px. Tracked in #520. [Typography comparison](../../target/shadcn-verdict/sty-sera-r1/r2-typography-vectors.tsv)
- `LabelDemo.vue` and `CheckboxDisabled.vue` each score 0. Their ink dimensions are 236 × 18 vs 216 × 19 px and 178 × 18 vs 160 × 18 px, respectively. The saved label comparison shows uppercase in the native view and sentence case in Chrome. Peer composition and the mounted label behavior need a separate reproduction before assigning a cause.

## Round 2

D213 applies the shared `text.metadata` role through inherited text styling to markers and breadcrumb lists. Sera uses 12 px normal-weight sans text with uppercase and wide tracking. The other seven retain their pinned font sizes and leading. The mapped Vue responsive breadcrumb uses the same list role.

D215 adds an optional card description leading override. Sera resolves it as relaxed. The other presets inherit leading from `text.description`, including caller-supplied roles and the relaxed defaults in Lyra and Mira. The override leaves the description's size, weight, tracking and font intact.

D216 gives the alert grid a 4 px row gap in Sera and 2 px in the other seven presets. The paragraph gap and contrast stripe keep their existing settings.

### First scoped comparison

The first same-reference pass covers 113 demos per preset. All 791 scores in the seven established presets match their retained controls, including 47 rows already below their committed floors. Sera gains 52 scores, retains 54 and loses seven. Both alerts and the three textarea form adapters reach 100. All eight marker demos reach at least 98.8. The mapped Vue responsive breadcrumb reaches 100.

- The Radix breadcrumb dropdown renders `Components` in an actual button. Chrome resolves the button as written while the list, links and current page stay uppercase. They all use 12 px type, 16 px leading and 0.3 px tracking. The uppercase native trigger was 107 px wide against 93.34 px in Chrome. The demo now resets case on that trigger and inherits the list's tracking.
- In the three Array and two Complex form adapters, Chrome uses 22.75 px leading on the card description. The candidate matches the description height and the content's starting position within a pixel. The first internal divergence is the explicit label variant of the field legend. It measures 20 px high in the original native candidate and 16 px in Chrome. The following descriptions and controls start 4 px too low in both representative forms. D217 gives that variant its own role, including 12/16 px, weight 600 and uppercase in Sera. The ordinary legend still reads its original role.
- `MessageScrollerOpeningPositionDemo.vue` falls from 69.5 to 68.7 with 386 × 608 px ink bounds throughout. The candidate header and viewport match Chrome to within a pixel, and the header text region's absolute RGB error falls 88.5%. The remaining changes are inside the transcript viewport, where Chrome and the native scroller apply different opening offsets. Both captures retain the D192 BETTER grade. The floor stays at 69.5.

Both native mounts keep a 119 px scroll offset and place the requested turn 96 px below the viewport top, comprising the 32 px inset and the 64 px requested margin. The taller header moves the viewport and that turn together. Chrome places the corresponding turn 105 px above its viewport top. The two existing anchor and opening tests pass plain and cold.

The seven paired crops and their coordinates are retained. Chrome layout includes one Array and one Complex with their full slot bounds, the dropdown, and Opening Position. Computed typography for the other three form adapters is saved separately. [Paired crops](../../target/shadcn-verdict/sty-sera-r2/diagnostics/paired-losses.json) · [Chrome layout](../../target/shadcn-verdict/sty-sera-r2/diagnostics/chrome-layout.json) · [Other form adapters](../../target/shadcn-verdict/sty-sera-r2/diagnostics/chrome-form-adapters.json)

### Dropdown and legend repair

The repair judged 46 breadcrumb, field and form demos per preset. All 322 established-style scores match the retained controls. In Sera, both the Radix dropdown and the mapped Vue responsive breadcrumb score 100. All three Array forms score 100 and both Complex forms score 99.8. The shared Field choice-card demo rises from 70.3 to 97.9. [Scoped repair audit](../../target/shadcn-verdict/sty-sera-r2/repair-scope/same-reference-audit.json)

Twenty targeted tests pass plain and with `GUI_COLD_CHECK=1`. The eight-preset shape gate checks the legend label's full pinned vector. The mounted test reads 12/16 px, weight 600 and uppercase from the Sera text node, preserves its source and identity, and checks the explicit legend and default variant separately.

The three checkbox form adapters score 27.9 against the committed floor of 58.5. They scored 66.3 in the first scoped pass. After both legends adopt 16 px leading, the first mismatch is the three checkbox label line boxes. Native labels still read the standalone role at 12/19.5 px with weight 400 and uppercase. Chrome's checkbox peers use 14/22.75 px at weight 400 as written. The 3.25 px difference on each of the three rows accounts for the 9.75 px content-height deficit. Native and reference crops and the measured Chrome composition are retained. [Checkbox crop pairs](../../target/shadcn-verdict/sty-sera-r2/diagnostics/checkbox-floor-pairs.json) · [Checkbox Chrome layout](../../target/shadcn-verdict/sty-sera-r2/diagnostics/chrome-checkbox-form.json)

### Checkbox form repair

The shared checkbox form fixture now applies its existing inline label role to the two checkbox label call sites and keeps each explicit weight of 400. All three checkbox form adapters score 97.8 with matching 450 × 527 px ink bounds. Mounted label text reads 14 px with 22.75 px leading. Activating the enabled label toggles its associated checkbox, and pressing the disabled checkbox leaves it checked. Both the mounted inspection and the existing label-role test pass plain and cold. [Sera form report](../../target/shadcn-verdict/sty-sera-r2/checkbox-scope/sera/verdict.json) · [Mounted inspection](../../target/shadcn-verdict/sty-sera-r2/diagnostics/checkbox-inline-cold.txt)

The 28 form rows in each of the seven established presets retain all 196 control scores. The one Nova, two Maia and 28 Lyra rows already below their committed floors retain those results. [Form comparison audit](../../target/shadcn-verdict/sty-sera-r2/checkbox-scope/same-reference-audit.json)

Across the 113 scoped Sera rows, 60 scores rise, 52 hold, and Opening Position remains at 68.7 against the 69.5 floor. The final executable reproduces its earlier native and Chrome crops byte for byte. [Scoped Opening Position report](../../target/shadcn-verdict/sty-sera-r2/checkbox-scope/opening-sera/verdict.json)

### Round 2 full checkpoint

The settled release executable judged **389 of 389** light demos at the default theme and tolerance, using 351 pinned React examples and 38 mapped Vue fallbacks. The mean rose from **85.6969 to 92.1494/100**, with 325 PASS, 28 WARN, 2 BETTER and 34 FAIL. All 113 scoped scores reproduced. Sixty per-demo floors rise and the whole-style floor rises from 86 to **92**. [Full verdict](../../target/shadcn-verdict/sty-sera-r2/sera/verdict.json) · [Run metadata](../../target/shadcn-verdict/sty-sera-r2/sera/run.json)

Opening Position is the sole numeric miss. Its full checkpoint native and Chrome crops match the approved D218 pair byte for byte, and its mounted turn still sits 96 px below the viewport top at scroll offset 119 px. The score is **68.7**, the D192 grade is **BETTER**, and the retained floor is **69.5**. The comparator records the **0.8-point miss**. D218 authorizes this checkpoint for that pair. The ordinary release gate still applies. [Pair and hashes](../../target/shadcn-verdict/sty-sera-r2/sera/d218-opening-position.json) · [All 389 floor comparisons](../../target/shadcn-verdict/sty-sera-r2/sera/floor-audit.tsv)

All **124** demos below 99 map to open issues. Of the 35 rows triaged from the retained crops, four reuse #187 for the one-pixel input-text offset, and the natural-language calendar picker reuses #312 for the verified Lucide path difference. Issues #532–#549 cover the remaining 30 rows. The toggle glyph issue also gives `ToggleSmallDemo.vue` a direct link for its retained 51.9 result. The new issue notes record the observed symptoms and identify causes still to be determined. [Sub-99 audit](../../target/shadcn-verdict/sty-sera-r2/sera/sub99-issues.tsv) · [Coverage and hashes](../../target/shadcn-verdict/sty-sera-r2/sera/residual-audit.json)

The five Chart demos and `InputOTPFormDemo.vue` still cost 420.4 points, capping the raw mean at 98.9193 while those six scores hold. The eight-preset production shape gate checked all 226 registered residuals and 30 role rows.

### Round 2 shared check

`tools/check.sh` passed the motion referee, the pinned API snapshots and fixtures, the doctests, the locked all-target workspace build, and changed-file fmt. Its clippy step stopped on the two EPHYRA-FIX debug indexing sites at `crates/gui/src/reactive/runtime.rs:2164` and `:2166` (#500, outside this claim). `cargo clippy -p shadcn --all-targets --locked -- -D warnings -A clippy::indexing_slicing` then passed, and the round-2 diff adds no indexing in `crates/shadcn`. The canonical measurement ran 75 cases with 0 regressions and 0 failed commands. [Check log](sty-sera-r2-check.log) · [Clippy log](sty-sera-r2-clippy.log) · [Measure log](sty-sera-r2-measure.log)
