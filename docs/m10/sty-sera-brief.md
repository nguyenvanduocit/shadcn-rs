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

The same-reference controls judged 48 demos on nine pages for each established preset. They cover alert, checkbox, radio, field, label, table, and the three form adapters. Twelve scores rose by 0.1 and three fell by 0.1. The new crossings keep round one open under #517. [Floor audit](../../target/shadcn-verdict/sty-sera-r1/scope/same-reference-floor-audit.json)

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
